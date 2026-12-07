//! A hyalOS task an agent starts (ADR-0156; `docs/plans/hyalos-kernel-agent`, design.md §2.3,
//! §2.4). `hyalos run --mcp-start <nonce>` comes here for a start document of the hyalOS kind: the
//! runner checks the setup directory, writes the agent's input lines, has the install's
//! `hyalos-task-start` fetch and read the task, records `task.created` under `os-start.lock`, renames
//! its start files after the task, prints `task <id>`, and waits, open, until the agent stops it or
//! the operator cancels it. `hyalos run --resume <id>` waits the same way.

use std::{ffi::OsStr, fs::File, io::Write, process::Stdio, time::Duration, time::Instant};

use hyalos_engine::{Engine, State, TaskStatus};
use hyalos_types::{Clock, Digest, Event, Origin, TaskId};
use serde::{Deserialize, Serialize};

use crate::clock::SystemClock;
use crate::os_launch::{self, FETCH_LIMIT, HELPER_LIMIT};
use crate::os_settings::{OsSettings, Refused, install_safe};
use crate::paths::{self, Env};
use crate::run_cmd::os::os_request;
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
    // Standard output is line-buffered, so the line reaches the server as it is written.
    writeln!(std::io::stdout(), "task {}", task.seq()).map_err(text)?;
    drive(runs, task, env).map(|()| true)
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

/// The wait (ADR-0156), its runner holding `task-<id>.lock`: every [`POLL`] it catches up with the
/// log and reads the cancel file. The agent's cancel ends the task with `task.completed` and no job.
/// Once the task is no longer open, the operator's `task.cancelled` included, it removes the waiting
/// directory and returns.
pub fn drive(runs: &Runs, task: TaskId, env: Env<'_>) -> Result<(), String> {
    let mut engine = caught_up(env)?;
    if runs.os_start(engine.state(), task).is_none() {
        return Err(format!("task {task} is not a hyalOS task an agent started"));
    }
    let open =
        |e: &Engine| e.state().tasks().get(&task).map(|t| t.status()) == Some(TaskStatus::Open);
    while open(&engine) {
        if runs.file(task, "cancel").exists() {
            submit(&mut engine, Event::TaskCompleted { task })?;
        } else {
            std::thread::sleep(POLL);
        }
        engine.catch_up().map_err(text)?;
    }
    let _ = std::fs::remove_dir_all(runs.file(task, "os"));
    Ok(())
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

/// What a waiting agent-started task waits on, as design.md §2.2 words it.
/// `stopped` says whether its runner had stopped before the read resumed it.
pub fn waiting(state: &State, runs: &Runs, task: TaskId, doc: &OsStart, stopped: bool) -> String {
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
        (false, false) => format!("waits for {sign}, and for {authorise}"),
        (false, true) => format!("waits for {sign}"),
        (true, false) => format!("waits for {authorise}"),
        (true, true) if runs.file(task, "busy").exists() => "waits on a leftover job".into(),
        (true, true) => "waits for the hyalOS ledger, then runs".into(),
    }
}
