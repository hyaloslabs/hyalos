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

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use hyalos_engine::{Admission, RecordLink};
use rustix::fs::{Mode, OFlags};
use rustix::process::geteuid;

use super::*;
use crate::os_launch::{self, HELPER_LIMIT};
use crate::os_settings::{self, OsSettings, Refused, refused};

const USAGE: &str = "usage: hyalos os run <guest> <inputs> --authorisation <id> [--minutes <n>]";

/// The effect kinds the engine knows, the monitor's `KINDS` (`NOTIFY` and `CHAT`), kept here since
/// no `core/` crate depends on hyalOS (C10); a test holds the two lists equal.
pub const KINDS: [u32; 2] = [0, 1];

/// The device a hyalOS machine needs. [`run`] takes it as a parameter, so a test can name another.
pub const KVM: &str = "/dev/kvm";

/// The most a guest, an inputs file or a record may hold (C3, ADR-013 of the plan pack).
const MAX_FILE: u64 = 64 << 20;

/// How a job ends: its outcome, its reason, and the record it links.
type JobEnd = (JobOutcome, ReasonCode, Option<RecordLink>);

/// A run past preflight: the install's `task-kernel`, C8's variables, the staging directory holding
/// the copies, and their facts.
type Prepared = (PathBuf, Vec<(&'static str, OsString)>, PathBuf, Facts);

/// What `hyalos os run` was asked (C3), or `None` for bad usage: the guest and inputs files, an
/// authorisation of 64 letters and digits, and minutes from 1 to 1440 (Slice 7 keeps the deadline).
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

/// Runs `hyalos os run` (C3): what it prints, as `Ok` when the job succeeded and exit 1 otherwise,
/// a group A reason code with nothing written, or exit 2 for bad usage. `kvm` is the device the
/// machine needs ([`KVM`]).
pub fn run(args: &[String], env: Env<'_>, kvm: &Path) -> Result<String, (u8, String)> {
    let (files, id, _minutes) = parse_args(args).ok_or_else(|| (2, USAGE.to_string()))?;
    let prepared = prepare(&files, &id, env, kvm).map_err(|r| (1, format!("{}: {}", r.0, r.1)))?;
    let (kernel, vars, staging, facts) = prepared;
    let Facts(task, program, may_touch, questions) = facts;
    let mut engine = crate::policy_cmd::open(env).map_err(|e| (1, e))?;
    engine.stamp_forward();
    let started = engine.start_os_job(SystemClock.now(), os_request(task, program));
    let job = started.map_err(|e| (1, e.to_string()))?;
    // The copies become the run directory before the monitor can start (C3).
    let runs = staging.with_file_name("runs");
    let dir = runs.join(job.seq().to_string());
    let moved = paths::make_private_dir(&runs).is_ok() && std::fs::rename(&staging, &dir).is_ok();
    let (outcome, reason, link) = match engine.admit_program(program, may_touch.as_slice()) {
        _ if !moved => failed("os.run_dir_failed"),
        Admission::Unsigned => (JobOutcome::Held, code("os.program_unsigned"), None),
        Admission::Forbidden(reason) => (JobOutcome::Failed, reason, None),
        // No credential is handed over yet (Slice 8), so a program that needs one fails closed.
        Admission::Admitted if may_touch.is_some() => failed("os.effect_credential_missing"),
        Admission::Admitted if questions > 0 => failed("os.model_credential_missing"),
        Admission::Admitted => monitor(&kernel, &vars, facts, &dir),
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
            let (gate, stakes) = (hyalos_types::Gate::Manifest, Stakes::irreversible());
            let request = GateRequest {
                gate,
                inputs: program,
                stakes,
            };
            let why = HoldReason::Unknown;
            let held = GateOutcome::Hold { reason, why };
            let ruled = engine.rule_gate(at, Origin::Engine, job, &request, held);
            ruled.map(drop)
        }
        _ => engine.end_os_job(at, job, outcome, reason, link).map(drop),
    };
    written.map_err(|e| (1, e.to_string()))?;
    match outcome {
        JobOutcome::Succeeded => Ok(said),
        _ => Err((1, said)),
    }
}

/// A job that ends `failed` for `reason`, with no link.
fn failed(reason: &str) -> JobEnd {
    (JobOutcome::Failed, code(reason), None)
}

/// C18's group A, in Flow 3's order, before anything is written: the settings, the install's
/// binaries and kernel image, `kvm`, the ledger key; then the guest and inputs copied, mode 600,
/// into a fresh `<data>/hyalos-os/staging`, and the facts `task-kernel task` prints about the
/// copies.
fn prepare(files: &[PathBuf; 2], id: &str, env: Env<'_>, kvm: &Path) -> Result<Prepared, Refused> {
    let not_set_up = |_: String| refused("os.not_set_up", "config");
    let config = paths::config_dir(env).map_err(not_set_up)?;
    let data = paths::data_dir(env).map_err(not_set_up)?;
    let (settings, user) = (OsSettings::load(&config)?, geteuid().as_raw());
    let kernel = settings.binary("task-kernel", user)?;
    let attest = settings.binary("attest", user)?;
    let here = |p: &Path, code| {
        p.exists()
            .then_some(())
            .ok_or_else(|| refused(code, "host"))
    };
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
    let args = [OsStr::new("task"), guest.as_os_str(), inputs.as_os_str()];
    let (status, out) = os_launch::helper(&kernel, &args, HELPER_LIMIT)?;
    let text = String::from_utf8(out).ok().filter(|_| status == Some(0));
    let facts = text.and_then(|text| Facts::parse(&text));
    let facts = facts.ok_or_else(|| refused("os.facts_unreadable", "task-kernel"))?;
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

/// Starts the monitor on the run directory's copies (C8) and waits for it. How the job ends comes
/// from its exit alone, and a record it left is linked by its hash if the engine can read it.
fn monitor(kernel: &Path, vars: &[(&str, OsString)], facts: Facts, dir: &Path) -> JobEnd {
    let Facts(task, program, may_touch, _) = facts;
    let kind = may_touch.map_or_else(|| "none".into(), |k| k.to_string());
    let started = os_launch::live(kernel, dir, &kind, vars);
    let (outcome, reason) = match started.and_then(|mut child| child.wait()).map(|s| s.code()) {
        Err(_) => return failed("os.monitor_start_failed"),
        Ok(Some(0)) => (JobOutcome::Succeeded, code("os.ok")),
        Ok(Some(_)) => (JobOutcome::Failed, code("os.monitor_failed")),
        Ok(None) => (JobOutcome::Failed, code("os.monitor_signalled")),
    };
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
        outcome: reason.clone(),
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
