//! `hyalos os run <guest> <inputs> --authorisation <id> [--minutes <n>]`: a hyalOS task run by the
//! engine as a v1 task of one job (C3 of `docs/plans/hyalos-kernel-engine`; ADR-0148, ADR-0149,
//! ADR-0150).
//!
//! A host that is not set up is refused before anything is written, with a reason code and no
//! event. Otherwise the guest and inputs are copied into `<data>/hyalos-os/staging`, and the
//! install directory's `task-kernel task` prints five facts about those copies, which the engine
//! parses and nothing else of hyalOS's (ADR-008 of the plan pack). The engine then writes
//! `task.created` and the job's `job.started` (substrate `hyalos`, tier `descriptor_held`), renames
//! `staging` to the run directory, and asks whether the program may run: an unsigned one is held
//! through the manifest gate with its digest as the hold's inputs, a forbidden one ends the job
//! `failed`, and an admitted one's monitor runs on the copies the facts were read from. The engine
//! reads only the monitor's exit and the record file's hash, never its output (ADR-004, ADR-013 of
//! the plan pack), and ends the job, links the record and completes the task in one write.
//!
//! A step always ends (Slice 7). One run at a time holds the ledger directory's lock; under it, a
//! job a killed engine left is ended `failed engine.restarted` before preflight (R8), and the
//! monitor is stopped at the deadline, read from the monotonic clock alone, or on the operator's
//! interrupt, and every process of its session is killed however it ended (Flow 4).
//!
//! The step's credentials come from v1's store, `<config>/hyalos-os/`, by descriptor (Slice 8;
//! ADR-0151). For an admitted program the engine opens only what its contract needs: with an effect
//! kind, that kind's one bindings line, copied unchanged into a sealed memfd, and the credential file
//! the line names; with questions, the model credential, which `attest pinned` checks first on an
//! open of its own, and the transport key. It never reads a credential, only `fstat`s it. The
//! monitor inherits the open descriptors, named by the `HYALOS_*_FD` variables, and the engine
//! closes its copies once the monitor is started. A credential that is missing, unusable or refused
//! ends the job `failed` with its reason code before the monitor starts.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path};
use std::process::Stdio;
use std::time::Instant;

use hyalos_engine::{Admission, RecordLink};
use rustix::fs::{MemfdFlags, Mode, OFlags, SealFlags, fchmod, fcntl_add_seals, memfd_create};
use rustix::process::geteuid;

use super::*;
use crate::os_launch::{self, HELPER_LIMIT, Vars};
use crate::os_settings::{self, OsSettings, Refused, refused};

const USAGE: &str = "usage: hyalos os run <guest> <inputs> --authorisation <id> [--minutes <n>]";

/// The effect kinds the engine knows, the monitor's `KINDS` (`NOTIFY` and `CHAT`), kept here since
/// no `core/` crate depends on hyalOS (C10); a test holds the two lists equal.
pub const KINDS: [u32; 2] = [0, 1];

/// The device a hyalOS machine needs. [`run`] takes it as a parameter, so a test can name another.
pub const KVM: &str = "/dev/kvm";

/// The most a guest, an inputs file or a record may hold (C3, ADR-013 of the plan pack).
const MAX_FILE: u64 = 64 << 20;

/// How long a stopped monitor gets to exit, and a leftover job's processes to go (Flow 4, R8).
pub const WAIT: Duration = Duration::from_secs(5);

/// How a run stops (Flow 4, R8): the operator's interrupt, the monotonic clock, the deadline read
/// from it, and the waits ([`WAIT`]). Tests pass a short deadline and waits, or a clock that stands.
pub type Stop<'a> = (&'a Interrupt, fn() -> Instant, Duration, Duration);

/// How a job ends: its outcome, its reason, and the record it links.
pub(crate) type JobEnd = (JobOutcome, ReasonCode, Option<RecordLink>);
/// A marker's job, and its monitor's pid, start time and boot id once written.
type Marker<'a> = (u64, Option<(i32, u64, &'a str)>);

/// The descriptors the monitor inherits, each with the `HYALOS_*_FD` variable that names it (C8).
pub(crate) type Handed = Vec<(&'static str, File)>;

/// A run past preflight: the install's `task-kernel`, C8's variables, the staging directory holding
/// the copies, and their facts.
pub(crate) type Prepared = (PathBuf, Vec<(&'static str, OsString)>, PathBuf, Facts);

/// What `hyalos os run` was asked (C3), or `None` for bad usage: the guest and inputs files, an
/// authorisation of 64 letters and digits, and minutes from 1 to 1440, the deadline.
pub fn parse_args(args: &[String]) -> Option<([PathBuf; 2], String, u64)> {
    let (mut minutes, mut authorisation, mut files): (&str, _, Vec<PathBuf>) = ("30", None, vec![]);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--authorisation" => authorisation = Some(args.next()?.clone()),
            "--minutes" => minutes = args.next()?.as_str(),
            _ if arg.starts_with("--") => return None,
            _ => files.push(arg.into()),
        }
    }
    let minutes = minutes.parse::<u64>().ok();
    let minutes = minutes.filter(|m| (1..=1440).contains(m))?;
    let id = |a: &String| a.len() == 64 && a.bytes().all(|b| b.is_ascii_alphanumeric());
    Some((files.try_into().ok()?, authorisation.filter(id)?, minutes))
}

/// The facts `task-kernel task` prints (C10): the hyalOS task identity, which the customer
/// authorises, the program digest, the one effect kind the contract may touch, and how many
/// questions it may ask. The guest's hash is checked for its form and not kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts(pub Digest, pub Digest, pub Option<u32>, pub u32);

impl Facts {
    /// Exactly C10's five lines, each in its fixed form with lowercase hex and canonical numbers,
    /// and a kind in [`KINDS`], or `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let lines: Vec<&str> = text.strip_suffix('\n')?.split('\n').collect();
        let [task, guest, program, may_touch, questions] = lines[..] else {
            return None;
        };
        let hex = |h: &str| Digest::parse(h).filter(|_| !h.bytes().any(|b| b.is_ascii_uppercase()));
        let number = |n: &str| n.parse::<u32>().ok().filter(|v| v.to_string() == n);
        hex(guest.strip_prefix("guest ")?)?;
        let may_touch = match may_touch.strip_prefix("may_touch ")? {
            "none" => None,
            kind => Some(number(kind).filter(|k| KINDS.contains(k))?),
        };
        let (task, program) = (hex(task)?, hex(program.strip_prefix("program ")?)?);
        let questions = number(questions.strip_prefix("questions ")?)?;
        Some(Self(task, program, may_touch, questions))
    }
}

/// The v1 task's `request` for a hyalOS run (design §3): SHA-256 over the tag
/// `hyalos.os-request/1`, then the task identity's and the program digest's raw bytes.
pub fn os_request(task: Digest, program: Digest) -> Digest {
    let mut bytes = b"hyalos.os-request/1".to_vec();
    bytes.extend(task.as_bytes().iter().chain(program.as_bytes()));
    request_digest_of(&bytes)
}

/// `hyalos os run` as the operator starts it: the first Ctrl-C or `SIGTERM` stops the step and a
/// second exits at once (the next run ends that job, R8). `--minutes` is the deadline, read from
/// `Instant::now`.
pub fn operator(args: &[String], env: Env<'_>) -> Result<String, (u8, String)> {
    let interrupt = Interrupt::on_signals(|_| std::process::exit(130));
    let interrupt = interrupt.map_err(|e| (1, format!("cannot take Ctrl-C and SIGTERM: {e}")))?;
    let deadline = Duration::from_secs(parse_args(args).map_or(0, |a| a.2) * 60);
    let stop: Stop = (&interrupt, Instant::now, deadline, WAIT);
    run(args, env, Path::new(KVM), &stop)
}

/// Runs `hyalos os run` (C3): what it prints, as `Ok` when the job succeeded and exit 1 otherwise,
/// a group A reason code with nothing written, or exit 2 for bad usage. `kvm` is the device the
/// machine needs ([`KVM`]), and `stop` says when the monitor is stopped.
pub fn run(args: &[String], env: Env<'_>, kvm: &Path, stop: &Stop) -> Result<String, (u8, String)> {
    let (files, id, _minutes) = parse_args(args).ok_or_else(|| (2, USAGE.to_string()))?;
    let config = paths::config_dir(env).map_err(|e| (1, e))?;
    // One run at a time, by a lock on the ledger directory's own descriptor (C3, R9).
    let l = File::open(config.join(os_settings::LEDGER_DIR));
    let l = l.map_err(|_| (1, "os.ledger_missing: ledger".to_string()))?;
    l.try_lock().map_err(|_| (1, "os.busy: lock".to_string()))?;
    restart(env, stop.3)?;
    let prepared = prepare(&files, &id, env, kvm).map_err(|r| (1, format!("{}: {}", r.0, r.1)))?;
    let (kernel, vars, staging, facts) = prepared;
    let Facts(task, program, may_touch, _) = facts;
    let mut engine = crate::policy_cmd::open(env).map_err(|e| (1, e))?;
    engine.stamp_forward();
    let started = engine.start_os_job(SystemClock.now(), os_request(task, program));
    let job = started.map_err(|e| (1, e.to_string()))?;
    let (marker, (dir, moved)) = (staging.with_file_name("job"), begin(&staging, job));
    let (outcome, reason, link) = match engine.admit_program(program, may_touch.as_slice()) {
        _ if !moved => failed("os.run_dir_failed"),
        Admission::Unsigned => (JobOutcome::Held, code("os.program_unsigned"), None),
        Admission::Forbidden(reason) => (JobOutcome::Failed, reason, None),
        Admission::Admitted => match credentials(&config, &kernel, facts) {
            Ok(handed) => monitor(&kernel, &vars, handed, facts, &dir, stop),
            Err(reason) => failed(&reason),
        },
    };
    let (v1, n, record) = (job.seq() - 1, job.seq(), dir.join("record"));
    let record = record.display();
    let said = format!(
        "task {v1}\njob {n}\noutcome {outcome:?}\nreason {reason}\nhyalos task {task}\nprogram {program}\nrecord {record}\n"
    );
    let at = SystemClock.now();
    let written = match outcome {
        // Held for the operator's decision on this exact program (ADR-010 of the plan pack).
        JobOutcome::Held => {
            let request = GateRequest {
                gate: hyalos_types::Gate::Manifest,
                inputs: program,
                stakes: Stakes::irreversible(),
            };
            let why = HoldReason::Unknown;
            let held = GateOutcome::Hold { reason, why };
            let ruled = engine.rule_gate(at, Origin::Engine, job, &request, held);
            ruled.map(drop)
        }
        _ => engine.end_os_job(at, job, outcome, reason, link).map(drop),
    };
    written.map_err(|e| (1, e.to_string()))?;
    let _ = std::fs::remove_file(&marker);
    match outcome {
        JobOutcome::Succeeded => Ok(said),
        _ => Err((1, said)),
    }
}

/// Job `job`'s first steps (C3): the copies in `staging` become its run directory before the monitor
/// can start, and the marker names the job. The run directory, and whether both were done.
pub(crate) fn begin(staging: &Path, job: JobId) -> (PathBuf, bool) {
    let (runs, marker) = (
        staging.with_file_name("runs"),
        staging.with_file_name("job"),
    );
    let dir = runs.join(job.seq().to_string());
    let moved = paths::make_private_dir(&runs).is_ok()
        && std::fs::rename(staging, &dir).is_ok()
        && std::fs::write(marker, format!("job {}\n", job.seq())).is_ok();
    (dir, moved)
}

/// R8, under the lock and before preflight: the jobs a killed engine left without an end. Unless
/// the host has rebooted since, what is left of the marker's monitor is killed, for at most `wait`
/// (`os.busy` while a process remains, the marker kept); then each such job's monitor, found by its
/// working directory, is killed with its session, and the job ends `failed engine.restarted`.
pub(crate) fn restart(env: Env<'_>, wait: Duration) -> Result<(), (u8, String)> {
    let data = paths::data_dir(env).map_err(|e| (1, e))?;
    let path = data.join("hyalos-os/job");
    let text = std::fs::read_to_string(&path);
    let marker = text.as_deref().ok().and_then(parse_marker);
    if marker.is_none() && path.exists() {
        return Err((1, "os.marker_unreadable: job".into()));
    }
    // With no log there is no job to end, and no log is made: a refused run writes nothing.
    if !paths::log_file(env).map_err(|e| (1, e))?.exists() {
        return Ok(());
    }
    let mut engine = crate::policy_cmd::open(env).map_err(|e| (1, e))?;
    engine.stamp_forward();
    let (jobs, os_jobs) = (engine.state().jobs(), engine.state().os_jobs());
    let running = |j: &&JobId| jobs.get(*j).is_some_and(|j| j.is_running());
    let left: Vec<JobId> = os_jobs.iter().filter(running).copied().collect();
    if let Some((job, Some((pid, start, boot)))) = marker
        && left.iter().any(|j| j.seq() == job)
        && std::fs::read_to_string(BOOT).is_ok_and(|today| today.trim() == boot)
        && !os_launch::kill_session(pid, start, wait)
    {
        return Err((1, "os.busy: job".into()));
    }
    for job in left {
        os_launch::kill_leaders(&data.join("hyalos-os/runs").join(job.seq().to_string()));
        let why = code("engine.restarted");
        let ended = engine.end_os_job(SystemClock.now(), job, JobOutcome::Failed, why, None);
        ended.map_err(|e| (1, e.to_string()))?;
    }
    let _ = std::fs::remove_file(path);
    Ok(())
}

/// Where the kernel says which boot this is.
const BOOT: &str = "/proc/sys/kernel/random/boot_id";

/// The marker's `key value` lines (C3): its job, and once the monitor started, its pid, start time
/// and boot.
fn parse_marker(text: &str) -> Option<Marker<'_>> {
    match text.split_whitespace().collect::<Vec<_>>()[..] {
        ["job", job] => Some((job.parse().ok()?, None)),
        ["job", job, "pid", pid, "start", start, "boot", boot] => {
            let monitor: (i32, u64, &str) = (pid.parse().ok()?, start.parse().ok()?, boot);
            Some((job.parse().ok()?, Some(monitor)))
        }
        _ => None,
    }
}

/// A job that ends `failed` for `reason`, with no link.
pub(crate) fn failed(reason: &str) -> JobEnd {
    (JobOutcome::Failed, code(reason), None)
}

/// What an admitted program's step needs from v1's store, `<config>/hyalos-os/` (C7, C8), opened and
/// never read: with a kind, its bindings line in a sealed memfd and the credential file the line
/// names; with questions, the model credential, opened once for the install's `attest pinned` (C19)
/// and once for the monitor, and the transport key. A refusal is a reason code alone.
pub(crate) fn credentials(config: &Path, kernel: &Path, facts: Facts) -> Result<Handed, String> {
    let store = config.join(os_settings::OS_DIR);
    let attest = kernel.with_file_name("attest");
    let mut handed = Handed::new();
    if let Some(kind) = facts.2 {
        let (line, path) = binding(&store, kind).ok_or("os.bindings_unusable")?;
        let line = sealed(&line).ok_or("os.bindings_unusable")?;
        handed.push(("HYALOS_BINDINGS_FD", line));
        handed.push(("HYALOS_EFFECT_FD", credential(&path, "effect_credential")?));
    }
    if facts.3 > 0 {
        let model = store.join("model.key");
        let own = Stdio::from(credential(&model, "model_credential")?);
        let pinned = os_launch::helper(&attest, &[OsStr::new("pinned")], own, HELPER_LIMIT);
        match pinned.map_err(|r| r.0.as_str().to_string())?.0 {
            Some(0) => {}
            Some(1) => return Err("os.model_credential_refused".into()),
            _ => return Err("os.helper_failed".into()),
        }
        handed.push(("HYALOS_MODEL_FD", credential(&model, "model_credential")?));
        let transport = credential(&store.join("transport.key"), "transport_key")?;
        handed.push(("HYALOS_TRANSPORT_FD", transport));
    }
    Ok(handed)
}

/// `kind`'s line of `<store>/bindings`, with its newline, and the credential path it names, if the
/// file passes [`credential`]'s rule and has C7's structure, as the monitor's parser checks it but
/// for the place, and the path is in `store` with no `..`.
fn binding(store: &Path, kind: u32) -> Option<(String, PathBuf)> {
    let mut text = String::new();
    let file = credential(&store.join("bindings"), "bindings").ok();
    file?.read_to_string(&mut text).ok()?;
    let (mut seen, mut found) = (Vec::new(), None);
    for line in text.strip_suffix('\n')?.split('\n') {
        let [k, _, path] = line.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        let number = k.parse::<u32>().ok();
        let k = number.filter(|v| v.to_string() == k && KINDS.contains(v))?;
        (Path::new(path).is_absolute() && !seen.contains(&k)).then_some(())?;
        seen.push(k);
        if k == kind {
            found = Some((format!("{line}\n"), PathBuf::from(path)));
        }
    }
    let (line, path) = found?;
    let inside = path.starts_with(store) && !path.components().any(|c| c == Component::ParentDir);
    inside.then_some((line, path))
}

/// `line` alone in a memfd of mode 600, which the monitor's owner and mode check passes, sealed
/// against any change (C8).
fn sealed(line: &str) -> Option<File> {
    let fd = memfd_create("bindings", MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING);
    let mut file = File::from(fd.ok()?);
    fchmod(&file, Mode::from_raw_mode(0o600)).ok()?;
    file.write_all(line.as_bytes()).ok()?;
    let seals = SealFlags::SEAL | SealFlags::SHRINK | SealFlags::GROW | SealFlags::WRITE;
    fcntl_add_seals(&file, seals).ok().map(|()| file)
}

/// `what`'s file at `path`, opened close-on-exec without following a link or blocking, if `fstat`
/// alone finds it usable (C18): a regular file of the engine's user, closed to group and others, of
/// 1 to 4,096 bytes. One that does not exist is `os.<what>_missing`, else `os.<what>_unusable`.
fn credential(path: &Path, what: &str) -> Result<File, String> {
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    let file = match rustix::fs::open(path, flags, Mode::empty()) {
        Err(e) if e == rustix::io::Errno::NOENT => return Err(format!("os.{what}_missing")),
        opened => opened.ok().map(File::from),
    };
    let user = geteuid().as_raw();
    let usable = |m: std::fs::Metadata| {
        m.is_file() && m.uid() == user && m.mode() & 0o077 == 0 && (1..=4096).contains(&m.len())
    };
    let file = file.filter(|f| f.metadata().is_ok_and(usable));
    file.ok_or_else(|| format!("os.{what}_unusable"))
}

/// C18's group A, in Flow 3's order, before anything is written: the settings, the install's
/// binaries and kernel image, `kvm`, the ledger key; then the guest and inputs copied, mode 600,
/// into a fresh `<data>/hyalos-os/staging`, and the facts `task-kernel task` prints about the
/// copies.
pub(crate) fn prepare(
    files: &[PathBuf; 2],
    id: &str,
    env: Env<'_>,
    kvm: &Path,
) -> Result<Prepared, Refused> {
    let not_set_up = |_: String| refused("os.not_set_up", "config");
    let config = paths::config_dir(env).map_err(not_set_up)?;
    let data = paths::data_dir(env).map_err(not_set_up)?;
    let (settings, user) = (OsSettings::load(&config)?, geteuid().as_raw());
    let kernel = settings.binary("task-kernel", user)?;
    let attest = settings.binary("attest", user)?;
    let here = |p: &Path, code| p.metadata().map(drop).map_err(|_| refused(code, "host"));
    here(&settings.install.join("hyalos-kernel"), "os.kernel_missing")?;
    let image = settings.binary("hyalos-kernel", user)?;
    here(kvm, "os.no_kvm")?;
    let ledger = config.join(os_settings::LEDGER_DIR);
    os_settings::ledger_key_safe(&ledger, user)?;
    let staging = data.join(os_settings::OS_DIR).join("staging");
    let unwritable = || refused("os.inputs_unreadable", "staging");
    let _ = std::fs::remove_dir_all(&staging);
    paths::make_private_dir(&staging).map_err(|_| unwritable())?;
    let mut options = File::options();
    options.write(true).create_new(true).mode(0o600);
    let copies = ["guest", "inputs"].map(|name| staging.join(name));
    for ((from, to), name) in files.iter().zip(&copies).zip(["guest", "inputs"]) {
        let bytes = read_regular(from, OFlags::empty());
        let bytes = bytes.ok_or_else(|| refused("os.inputs_unreadable", name))?;
        let copied = options.open(to).and_then(|mut f| f.write_all(&bytes));
        copied.map_err(|_| unwritable())?;
    }
    let [guest, inputs] = copies;
    let facts = read_facts(&kernel, &guest, &inputs)?;
    let [address, transport, signer] = settings.notary.map(OsString::from);
    let vars = vec![
        ("HYALOS_KERNEL", image.into_os_string()),
        ("HYALOS_ATTEST", attest.into_os_string()),
        ("HYALOS_LEDGER_DIR", ledger.into_os_string()),
        ("HYALOS_NOTARY_ADDRESS", address),
        ("HYALOS_NOTARY_TRANSPORT_PUBLIC", transport),
        ("HYALOS_NOTARY_SIGNER_PUBLIC", signer),
        ("HYALOS_NOTARY_AUTHORISATION", id.into()),
    ];
    Ok((kernel, vars, staging, facts))
}

/// The facts the install's `task-kernel task` prints about `guest` and `inputs` (C10), under
/// `hyalos os run` and `hyalos os fetch` alike: it is killed after the helper limit, and any exit
/// but 0 or lines out of their forms are `os.facts_unreadable`.
pub fn read_facts(kernel: &Path, guest: &Path, inputs: &Path) -> Result<Facts, Refused> {
    let args = [OsStr::new("task"), guest.as_os_str(), inputs.as_os_str()];
    let (status, out) = os_launch::helper(kernel, &args, Stdio::null(), HELPER_LIMIT)?;
    let text = String::from_utf8(out).ok().filter(|_| status == Some(0));
    let facts = text.and_then(|text| Facts::parse(&text));
    facts.ok_or_else(|| refused("os.facts_unreadable", "task-kernel"))
}

/// Starts the monitor on the run directory's copies (C8), handing it `fds`, whose copies the engine
/// closes once it is started (R6), adds it to the marker, and waits for it, polling every 100 ms: at the deadline or on an interrupt it is stopped (Flow 4), and however it
/// ended every process left in its session is killed. How the job ends comes from its exit alone,
/// and a record it left is linked by its hash if the engine can read it.
pub(crate) fn monitor(
    bin: &Path,
    vars: &Vars,
    fds: Handed,
    facts: Facts,
    dir: &Path,
    stop: &Stop,
) -> JobEnd {
    let Facts(task, program, may_touch, _) = facts;
    let kind = may_touch.map_or_else(|| "none".into(), |k| k.to_string());
    let spawned = os_launch::live(bin, dir, &kind, vars, &fds);
    drop(fds);
    let Ok(mut child) = spawned else {
        return failed("os.monitor_start_failed");
    };
    let (pid, began) = (child.id() as i32, (stop.1)());
    let start = os_launch::stat(pid).map_or(0, |s| s.2);
    let marker = File::options().append(true).open(dir.join("../../job"));
    let boot = std::fs::read_to_string(BOOT).unwrap_or_default();
    let _ = marker.and_then(|mut f| write!(f, "pid {pid}\nstart {start}\nboot {}\n", boot.trim()));
    let (outcome, reason) = loop {
        // The deadline is read from `stop`'s monotonic clock alone (S-01.9).
        let past = (stop.1)().duration_since(began) >= stop.2;
        match child.try_wait().map(|s| s.map(|s| s.code())) {
            Ok(None) if stop.0.signal().is_some() => break (JobOutcome::Failed, "run.interrupted"),
            Ok(None) if past => break (JobOutcome::DeadlineExceeded, "os.deadline"),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Ok(Some(Some(0))) => break (JobOutcome::Succeeded, "os.ok"),
            Ok(Some(Some(_))) => break (JobOutcome::Failed, "os.monitor_failed"),
            _ => break (JobOutcome::Failed, "os.monitor_signalled"),
        }
    };
    // A monitor the engine stopped is linked as signalled (C13).
    os_launch::stop(&mut child, stop.3);
    os_launch::kill_session(pid, start, Duration::ZERO);
    let _ = child.wait();
    let ours = matches!(reason, "run.interrupted" | "os.deadline");
    let linked = if ours { "os.monitor_signalled" } else { reason };
    let reason = code(reason);
    // No record, no link. One the engine cannot read fails the job, whatever the exit (ADR-013).
    let path = dir.join("record");
    let bytes = match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return (outcome, reason, None),
        _ => read_regular(&path, OFlags::NOFOLLOW),
    };
    let Some(record) = bytes.map(|bytes| request_digest_of(&bytes)) else {
        return failed("os.record_unreadable");
    };
    let link = RecordLink {
        task,
        program,
        record,
        outcome: code(linked),
    };
    (outcome, reason, Some(link))
}

/// The bytes of `path`, opened without blocking (and with `flags`), if it is a regular file of at
/// most 64 MiB that reads to the end.
fn read_regular(path: &Path, flags: OFlags) -> Option<Vec<u8>> {
    let open = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | flags;
    let file = File::from(rustix::fs::open(path, open, Mode::empty()).ok()?);
    let metadata = file.metadata().ok()?;
    (metadata.is_file() && metadata.len() <= MAX_FILE).then_some(())?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FILE).then_some(bytes)
}
