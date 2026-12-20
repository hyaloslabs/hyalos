//! A hyalOS task an agent starts (ADR-0156; `docs/plans/hyalos-kernel-agent`, design.md §2.3,
//! §2.4). `hyalos run --mcp-start <nonce>` comes here for a start document of the hyalOS kind: the
//! runner checks the setup directory, writes the agent's input lines, has the install's
//! `hyalos-task-start` fetch and read the task, records `task.created` under `os-start.lock`, renames
//! its start files after the task, prints `task <id>`, and waits, open, until the agent stops it or
//! the operator cancels it. `hyalos run --resume <id>` waits the same way.

use std::time::{Duration, Instant};
use std::{ffi::OsStr, fs::File, io::Write, path::Path, process::Stdio};

use hyalos_engine::{Admission, Engine, State, TaskStatus};
use hyalos_types::{Clock, Digest, Event, JobOutcome, Origin, ReasonCode, TaskId, reason::code};
use serde::{Deserialize, Serialize};

use crate::clock::SystemClock;
use crate::interrupt::Interrupt;
use crate::os_launch::{self, FETCH_LIMIT, HELPER_LIMIT};
use crate::os_settings::{LEDGER_DIR, OS_DIR, OsSettings, Refused, install_safe};
use crate::paths::{self, Env};
use crate::run_cmd::os::{self as run, Facts, Stop, os_request};
use crate::runs::{Runs, lock, write_private};

/// The lock every agent start holds from before `task.created` until its start files are renamed.
pub const START_LOCK: &str = "os-start.lock";

/// How long a start waits for [`START_LOCK`] before it is refused `os.busy: lock`.
const LOCK_WAIT: Duration = Duration::from_secs(30);

/// How often the wait reads the log and the cancel file, and a start retries [`START_LOCK`].
const POLL: Duration = Duration::from_millis(500);

/// The reason codes the helper may answer with instead of the task (design.md §2.5), one space
/// apart.
const HELPER_CODES: &str = "os.task_unknown os.task_unusable os.fetch_failed os.fetch_empty \
    os.facts_unreadable os.helper_timeout os.binary_missing os.install_unsafe";

/// A start document of the hyalOS kind (design.md §2.3): the setup's name, the agent's input lines,
/// the server's nonce and, once the helper has answered, the task identity and the program.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OsStart {
    pub os_start: u8,
    pub name: String,
    pub inputs: Vec<String>,
    pub nonce: String,
    pub hyalos_task: Option<String>,
    pub program: Option<String>,
}

impl OsStart {
    /// The document at `path`, if it is one of the hyalOS kind.
    pub fn read(path: &std::path::Path) -> Option<Self> {
        let doc: Self = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        (doc.os_start == 1).then_some(doc)
    }

    /// The request its `task.created` records, once the helper has answered.
    pub fn request(&self) -> Option<Digest> {
        let digest = |hex: &Option<String>| Digest::parse(hex.as_deref()?);
        Some(os_request(
            digest(&self.hyalos_task)?,
            digest(&self.program)?,
        ))
    }
}

/// `hyalos run --mcp-start <nonce>` for `doc`, whose start lock the caller holds. A refusal before
/// `task.created` removes the start document and the waiting directory; the server removes the rest.
pub fn start(runs: &Runs, nonce: &str, mut doc: OsStart, env: Env<'_>) -> Result<bool, String> {
    let (task, start_lock) = record(runs, nonce, &mut doc, env).inspect_err(|_| {
        let _ = std::fs::remove_file(runs.starting(nonce, "json"));
        let _ = std::fs::remove_dir_all(runs.starting(nonce, "os"));
    })?;
    // `task.created` is written: nothing is removed from here, and a rename left undone is finished
    // under the start lock by the next start or the server (`Runs::tidy_starts`). The lock first, so
    // the document never stands under its task's name unlocked, and the document last.
    for ext in ["lock", "log", "os", "json"] {
        std::fs::rename(runs.starting(nonce, ext), runs.file(task, ext)).map_err(text)?;
    }
    drop(start_lock);
    // Standard output is line-buffered, so the line reaches the server as it is written. From then
    // on it is the run's log, as a resumed runner's is: the server's pipe closes when the server
    // exits, and the monitor, which inherits it, prints once it has committed the record.
    writeln!(std::io::stdout(), "task {}", task.seq()).map_err(text)?;
    rustix::stdio::dup2_stdout(std::io::stderr()).map_err(text)?;
    wait_and_run(runs, task, env).map(|()| true)
}

/// [`drive`] as `hyalos run` starts it: the agent's stop interrupts a running job through the cancel
/// file, the job has a fixed 30 minutes from its start (GT6), and nothing runs between its start and
/// the second admission.
pub fn wait_and_run(runs: &Runs, task: TaskId, env: Env<'_>) -> Result<(), String> {
    let mut interrupt = Interrupt::none();
    interrupt.watch(runs.file(task, "cancel"));
    let deadline = Duration::from_secs(30 * 60);
    let stop: Stop = (&interrupt, Instant::now, deadline, run::WAIT);
    drive(runs, task, env, Path::new(run::KVM), &stop, || ())
}

/// Everything up to `task.created`: the setup directory, the helper, then under [`START_LOCK`],
/// which it returns held, the finishing of interrupted renames, the sweep, the duplicate check and
/// the write.
fn record(
    runs: &Runs,
    nonce: &str,
    doc: &mut OsStart,
    env: Env<'_>,
) -> Result<(TaskId, File), String> {
    let say = |r: Refused| format!("{}: {}", r.0, r.1);
    let (config, user) = (paths::config_dir(env)?, rustix::process::geteuid().as_raw());
    let helper = OsSettings::load(&config).and_then(|s| s.binary("hyalos-task-start", user));
    let (helper, tasks) = (helper.map_err(say)?, config.join("hyalos-os/tasks"));
    // The operator has set up nothing, or not safely (design.md §2.3, *Task setup file*).
    if !tasks.exists() || !install_safe(&tasks, true, user) {
        let how = ["unknown", "unusable"][usize::from(tasks.exists())];
        return Err(format!("os.task_{how}: tasks"));
    }
    let (waiting, lines) = (runs.starting(nonce, "os"), doc.inputs.join("\n") + "\n");
    paths::make_private_dir(&waiting)?;
    write_private(&waiting.join("packages"), lines.as_bytes())?;
    let packages = waiting.join("packages");
    let args = [
        tasks.as_os_str(),
        OsStr::new(&doc.name),
        packages.as_os_str(),
        waiting.as_os_str(),
    ];
    let wait = FETCH_LIMIT + HELPER_LIMIT;
    let (code, out) = os_launch::helper(&helper, &args, Stdio::null(), wait).map_err(say)?;
    let (identity, program) = answer(code, &String::from_utf8(out).unwrap_or_default())?;
    (doc.hyalos_task, doc.program) = (Some(identity.to_string()), Some(program.to_string()));
    let fresh = runs.starting(nonce, "json.tmp");
    write_private(&fresh, &serde_json::to_vec(doc).map_err(text)?)?;
    std::fs::rename(&fresh, runs.starting(nonce, "json")).map_err(text)?;
    let held = start_lock(runs)?;
    let mut engine = caught_up(env)?;
    let state = engine.state();
    runs.tidy_starts(state, true);
    let same =
        |id| runs.os_start(state, id).map(|d| d.hyalos_task) == Some(doc.hyalos_task.clone());
    for (id, t) in state.tasks() {
        if t.status() == TaskStatus::Open && same(*id) {
            return Err(format!("os.task_waiting: task {}", id.seq()));
        }
    }
    let request = os_request(identity, program);
    let seq = submit(&mut engine, Event::TaskCreated { request })?;
    Ok((TaskId::from_seq(seq), held))
}

/// The helper's answer: exit 0 and its `task` and `program` lines, or exit 1 and one of
/// [`HELPER_CODES`]. Anything else is `os.helper_failed`.
fn answer(code: Option<i32>, text: &str) -> Result<(Digest, Digest), String> {
    let mut lines = text.lines();
    let mut hex = |key: &str| Digest::parse(lines.next()?.strip_prefix(key)?);
    let known = || HELPER_CODES.split(' ').any(|c| text == format!("{c}\n"));
    match (code, hex("task "), hex("program ")) {
        (Some(0), Some(t), Some(p)) if text == format!("task {t}\nprogram {p}\n") => Ok((t, p)),
        (Some(1), ..) if known() => Err(format!("{}: hyalos-task-start", text.trim_end())),
        _ => Err("os.helper_failed: hyalos-task-start".into()),
    }
}

/// [`START_LOCK`], retried every [`POLL`] while another start holds it, for at most [`LOCK_WAIT`].
fn start_lock(runs: &Runs) -> Result<File, String> {
    let began = Instant::now();
    loop {
        match lock(&runs.dir().join(START_LOCK))? {
            Some(held) => return Ok(held),
            None if began.elapsed() >= LOCK_WAIT => return Err("os.busy: lock".into()),
            None => std::thread::sleep(POLL),
        }
    }
}

/// The wait and the run (ADR-0156; design.md §2.4, §4), its runner holding `task-<id>.lock`. Every
/// [`POLL`] it catches up with the log and reads the cancel and authorisation files. The agent's
/// cancel ends a task with no job with `task.completed`. Once the program stands and an identifier is
/// kept, or the task has a job a killed runner left, it waits for the ledger lock and [`attempt`]s
/// the run under it, never answering `os.busy`. `after_start` is called once, between the job's start
/// and the second admission: `hyalos run` passes a no-op, and a test acts there. Once the task is no
/// longer open, the operator's `task.cancelled` included, it removes the waiting directory and the
/// busy file and returns. Its error is the runner's, never the job's, whose end is in the log.
pub fn drive(
    runs: &Runs,
    task: TaskId,
    env: Env<'_>,
    kvm: &Path,
    stop: &Stop,
    after_start: impl FnOnce(),
) -> Result<(), String> {
    let mut engine = caught_up(env)?;
    let Some(doc) = runs.os_start(engine.state(), task) else {
        return Err(format!("task {task} is not a hyalOS task an agent started"));
    };
    let open =
        |e: &Engine| e.state().tasks().get(&task).map(|t| t.status()) == Some(TaskStatus::Open);
    // Left by a runner that stopped: they count only once the task has ended.
    for ext in ["refused", "busy"].iter().filter(|_| open(&engine)) {
        let _ = std::fs::remove_file(runs.file(task, ext));
    }
    let (mut after_start, how) = (Some(after_start), (env, kvm, stop));
    while open(&engine) {
        let state = engine.state();
        let job = state.jobs().values().any(|j| j.task == task);
        let ready = job || (stands(state, &doc) && authorisation(runs, task).is_some());
        if !job && runs.file(task, "cancel").exists() {
            submit(&mut engine, Event::TaskCompleted { task })?;
        } else if !ready || !attempt(&mut engine, runs, task, how, &mut after_start)? {
            std::thread::sleep(POLL);
        }
        engine.catch_up().map_err(text)?;
    }
    let _ = std::fs::remove_dir_all(runs.file(task, "os"));
    let _ = std::fs::remove_file(runs.file(task, "busy"));
    Ok(())
}

/// One try at the run, if the ledger lock is free (design.md §2.4, wait-and-run row): `restart`, then
/// `prepare` on the waiting directory's files, the check that their facts still make `task.created`'s
/// request, the first admission, the job's start, `after_start`, the second admission against the log
/// as it now stands, the step's credentials and its monitor. `Ok(false)` while the task waits on.
fn attempt(
    engine: &mut Engine,
    runs: &Runs,
    task: TaskId,
    (env, kvm, stop): (Env<'_>, &Path, &Stop),
    after_start: &mut Option<impl FnOnce()>,
) -> Result<bool, String> {
    let (config, data) = (paths::config_dir(env)?, paths::data_dir(env)?);
    let staging = data.join(OS_DIR).join("staging");
    let Ok(ledger) = File::open(config.join(LEDGER_DIR)) else {
        return refuse(engine, runs, task, code("os.ledger_missing"));
    };
    if ledger.try_lock().is_err() {
        return Ok(false);
    }
    // A status hint alone, never read to decide (design.md §2.3).
    let busy = runs.file(task, "busy");
    match run::restart(env, stop.3) {
        Err((_, e)) if e == "os.busy: job" => {
            let _ = busy.exists() || write_private(&busy, b"os.busy\n").is_ok();
            return Ok(false);
        }
        restarted => restarted.map_err(|e| e.1)?,
    }
    let _ = std::fs::remove_file(&busy);
    engine.catch_up().map_err(text)?;
    let state = engine.state();
    let open = state
        .tasks()
        .get(&task)
        .filter(|t| t.status() == TaskStatus::Open);
    let Some(t) = open else { return Ok(true) };
    if state.jobs().values().any(|j| j.task == task) {
        return Err(format!("task {task} is open with a job"));
    }
    let request = t.request;
    let files = ["guest", "inputs"].map(|f| runs.file(task, "os").join(f));
    let Some(id) = authorisation(runs, task) else {
        return Ok(false);
    };
    let prepared = run::prepare(&files, &id, env, kvm);
    engine.catch_up().map_err(text)?;
    let first = match &prepared {
        Err(r) => Next::End(r.0.clone()),
        Ok(p) if os_request(p.3.0, p.3.1) != request => Next::End(code("os.inputs_changed")),
        Ok(p) => next(false, engine.admit_program(p.3.1, p.3.2.as_slice())),
    };
    let (Next::Go, Ok((kernel, vars, _, facts))) = (&first, prepared) else {
        release(ledger, &staging);
        return match first {
            Next::End(reason) => refuse(engine, runs, task, reason),
            _ => Ok(false),
        };
    };
    let Facts(_, program, may_touch, _) = facts;
    let job = engine.start_os_job_on(SystemClock.now(), task);
    let job = job.map_err(text)?;
    let (dir, moved) = run::begin(&staging, job);
    after_start.take().into_iter().for_each(|after| after());
    let caught = engine.catch_up().is_ok();
    let (outcome, reason, link) =
        match next(true, engine.admit_program(program, may_touch.as_slice())) {
            _ if !moved => run::failed("os.run_dir_failed"),
            _ if !caught => run::failed("os.policy_unavailable"),
            Next::End(reason) => (JobOutcome::Failed, reason, None),
            _ => match run::credentials(&config, &kernel, facts) {
                Ok(handed) => run::monitor(&kernel, &vars, handed, facts, &dir, stop),
                Err(reason) => run::failed(&reason),
            },
        };
    let ended = engine.end_os_job(SystemClock.now(), job, outcome, reason, link);
    ended.map_err(text)?;
    let _ = std::fs::remove_file(staging.with_file_name("job"));
    Ok(true)
}

/// What an admission means for an agent-started task (design.md §2.4), before its job or after:
/// [`Next::Go`] when admitted; `Unsigned` before the job waits again on the signature, and after it
/// ends the job `failed os.program_unsigned`; `Forbidden` ends the task with no job, or the job
/// `failed`, with its reason. Never `Held`, unlike the operator's `hyalos os run`.
pub fn next(after_job: bool, admission: Admission) -> Next {
    match admission {
        Admission::Admitted => Next::Go,
        Admission::Unsigned if !after_job => Next::Wait,
        Admission::Unsigned => Next::End(code("os.program_unsigned")),
        Admission::Forbidden(reason) => Next::End(reason),
    }
}

/// What [`next`] answers.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Go,
    Wait,
    End(ReasonCode),
}

/// A run that does not start a job (design.md §2.4): the staged copy is removed and the ledger lock
/// released.
pub fn release(ledger: File, staging: &Path) {
    let _ = std::fs::remove_dir_all(staging);
    drop(ledger);
}

/// Ends `task` with no job for `reason` (design.md §2.5): `task-<id>.refused` holds the code alone,
/// synced, before `task.completed` is written.
fn refuse(e: &mut Engine, runs: &Runs, task: TaskId, reason: ReasonCode) -> Result<bool, String> {
    let path = runs.file(task, "refused");
    let _ = std::fs::remove_file(&path);
    write_private(&path, format!("{}\n", reason.as_str()).as_bytes())?;
    File::open(&path).and_then(|f| f.sync_all()).map_err(text)?;
    submit(e, Event::TaskCompleted { task }).map(|_| true)
}

/// The reason code in `task-<id>.refused`, if it holds one and a newline.
pub fn refused(runs: &Runs, task: TaskId) -> Option<String> {
    let text = std::fs::read_to_string(runs.file(task, "refused")).ok()?;
    let reason = text
        .strip_suffix('\n')
        .filter(|r| ReasonCode::new(r).is_some());
    reason.map(String::from)
}

/// The engine, caught up with the log, stamping each write no earlier than the last (ADR-0069).
fn caught_up(env: Env<'_>) -> Result<Engine, String> {
    let mut engine = crate::policy_cmd::open(env)?;
    engine.stamp_forward();
    engine.catch_up().map_err(text)?;
    Ok(engine)
}

/// Writes `event` as the engine's own, answering its sequence number.
fn submit(engine: &mut Engine, event: Event) -> Result<u64, String> {
    let head = engine.submit(SystemClock.now(), Origin::Engine, event);
    head.map(|head| head.seq).map_err(text)
}

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The customer's identifier `task` keeps (ADR-0158): `task-<id>.authorisation`, a regular file of
/// mode 600 holding 64 ASCII letters and digits and a newline. A file in any other form is absent.
pub fn authorisation(runs: &Runs, task: TaskId) -> Option<String> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let path = runs.file(task, "authorisation");
    let meta = std::fs::symlink_metadata(&path).ok()?;
    let private = meta.is_file() && meta.permissions().mode() & 0o777 == 0o600 && meta.size() == 65;
    let text = std::fs::read_to_string(&path).ok().filter(|_| private)?;
    let id = text.strip_suffix('\n').filter(|id| well_formed(id))?;
    Some(id.to_string())
}

/// The identifier's form, as `hyalos os run --authorisation` checks it: 64 ASCII letters and digits.
pub fn well_formed(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Keeps `id` for `task` once (ADR-0158): through `task-<id>.authorisation.tmp` and a hard link, so
/// the final name never holds a partial file. A final file not in the form is replaced.
pub fn keep(runs: &Runs, task: TaskId, id: &str) -> Result<(), &'static str> {
    let path = runs.file(task, "authorisation");
    let tmp = path.with_extension("authorisation.tmp");
    if authorisation(runs, task).is_some() {
        return Err("os.authorisation_given");
    }
    let _ = std::fs::remove_file(&tmp);
    let written = write_private(&tmp, format!("{id}\n").as_bytes());
    let synced = written.is_ok() && File::open(&tmp).and_then(|f| f.sync_all()).is_ok();
    let link = || std::fs::hard_link(&tmp, &path);
    let malformed = || authorisation(runs, task).is_none() && std::fs::remove_file(&path).is_ok();
    let kept = synced && (link().is_ok() || (malformed() && link().is_ok()));
    let _ = std::fs::remove_file(&tmp);
    match (kept, authorisation(runs, task)) {
        (true, _) => Ok(()),
        (false, Some(_)) => Err("os.authorisation_given"),
        (false, None) => Err("os.authorisation_unwritable"),
    }
}

/// Whether the program `doc` names stands: signed, and not revoked since.
pub fn stands(state: &State, doc: &OsStart) -> bool {
    let program = doc.program.as_deref().unwrap_or_default();
    let mut programs = state.programs().iter();
    programs.any(|p| p.stands && p.program.to_string() == program)
}

/// What an open agent-started task waits on, or its running job, as design.md §2.2 words it.
/// `stopped` says whether its runner had stopped before the read resumed it, and `running` is the
/// job it runs, if any.
pub fn waiting(
    state: &State,
    runs: &Runs,
    task: TaskId,
    doc: &OsStart,
    how: (bool, Option<u64>),
) -> String {
    let (stopped, running) = how;
    let (program, identity) = (doc.program.as_deref(), doc.hyalos_task.as_deref());
    let (program, identity) = (program.unwrap_or_default(), identity.unwrap_or_default());
    let signed = stands(state, doc);
    let sign = format!(
        "the operator to sign program {program} (hyalos os sign {program}, in their own terminal)"
    );
    let authorise =
        format!("the customer's authorisation of hyalOS task {identity} (pass_authorisation)");
    match (signed, authorisation(runs, task).is_some()) {
        _ if runs.has_failed(task) => format!(
            "its runner stopped with an error, so it waits for the operator (hyalos run --resume {})",
            task.seq()
        ),
        _ if stopped => "its runner stopped, so it is resuming".into(),
        _ if running.is_some() => format!("running job {}", running.unwrap_or_default()),
        (false, false) => format!("waits for {sign}, and for {authorise}"),
        (false, true) => format!("waits for {sign}"),
        (true, false) => format!("waits for {authorise}"),
        (true, true) if runs.file(task, "busy").exists() => "waits on a leftover job".into(),
        (true, true) => "waits for the hyalOS ledger, then runs".into(),
    }
}
