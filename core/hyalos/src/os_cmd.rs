//! `hyalos os sign|revoke <program>`: the operator's decision that a hyalOS program may run
//! (ADR-0148).
//!
//! A program is a guest, its contract and the contract's code records; its digest covers those bytes
//! and no data record, so a fresh fetch of the same program needs no new signature. Signing writes
//! `program.decided`, signed with the operator's key, and it stands until a later revoke. Neither has
//! an MCP tool, and no agent runs them (`tools_cmd::DECISIONS`).
//!
//! `hyalos os ledger init|public` set up the hyalOS ledger key (ADR-0150). They are setup, not
//! decisions: they write no event and are not MCP tools.
//!
//! `hyalos os run` runs a hyalOS task as a v1 task of one job (`run_cmd::os`). It is not an MCP
//! tool either: only the operator starts one.
//!
//! `hyalos os fetch` runs the install's source connector and prints the task identity the customer
//! authorises and the program digest the operator signs; it writes no event and opens no
//! credential. `hyalos os show <task>` prints what the log holds of a hyalOS task, from the state
//! alone. Neither is an MCP tool (C1, C4 of `docs/plans/hyalos-kernel-engine`).

use std::ffi::OsStr;
use std::path::Path;
use std::process::{ExitCode, Stdio};
use std::time::Duration;

use hyalos_engine::Decider;
use hyalos_types::{Digest, ReasonCode, TaskId};
use rustix::process::geteuid;

use crate::os_launch::{self, FETCH_LIMIT, HELPER_LIMIT};
use crate::os_settings::{self, OsSettings, Refused, refused};
use crate::{clock::SystemClock, operator, passphrase, paths, paths::Env};

const USAGE: &str = "usage: hyalos os sign|revoke <program> [--passphrase-stdin]
       hyalos os ledger init|public
       hyalos os run <guest> <inputs> --authorisation <id> [--minutes <n>]
       hyalos os fetch <packages> <out> <whole-file>... --guest <guest>
       hyalos os show <task>
  sign and revoke: your decision, signed with your approval key (hyalos operator init), that the
  hyalOS program whose digest task-kernel task printed (64 hex digits) may run until you revoke it,
  or no longer may
  ledger init makes the hyalOS ledger key once, in hyalos-ledger in the config directory, with the
  task-kernel of the install directory hyalos-os/settings names; ledger public prints its public
  half, for the customer's hyalos-verify --operator-public; run runs a hyalOS task as a job
  fetch writes the inputs with the install's hyalos-source-osv and prints the task the customer
  authorises and the program; show prints a run's jobs, outcomes and record hashes from the log";

/// How the public half `ledger-public` prints starts.
const PEM: &str = "-----BEGIN PUBLIC KEY-----\n";

pub fn run(args: &[String]) -> ExitCode {
    crate::operator_cmd::finish(run_with(args, &|name: &str| std::env::var(name).ok()))
}

/// The event's sequence number and a newline, or the exit code and message. A refusal by the state
/// names its reason code, `os.already_signed` or `os.not_signed`, as the engine words it.
pub fn run_with(args: &[String], env: Env<'_>) -> Result<String, (u8, String)> {
    let (args, source) = passphrase::source(args);
    let usage = |why: &str| (2, format!("{why}\n{USAGE}"));
    let (stands, reason, program) = match args.as_slice() {
        [verb, program] if verb == "sign" => (true, "os.program_signed", program),
        [verb, program] if verb == "revoke" => (false, "os.program_revoked", program),
        // Setup, not a decision: no passphrase is asked for.
        [verb, which] if verb == "ledger" => return ledger(which, env, HELPER_LIMIT),
        [verb, rest @ ..] if verb == "run" => return crate::run_cmd::os::operator(rest, env),
        [verb, rest @ ..] if verb == "fetch" => return fetch(rest, env, FETCH_LIMIT),
        [verb, task] if verb == "show" => return show(task, env),
        _ => return Err(usage("unknown os command")),
    };
    let program = Digest::parse(program)
        .ok_or_else(|| usage("a program is the 64 hex digits of its digest"))?;
    let reason = ReasonCode::new(reason).unwrap_or_else(ReasonCode::unavailable);
    let mut engine = operator::engine(env, source).map_err(|e| (1, e))?;
    let at = hyalos_types::Clock::now(&SystemClock);
    let head = engine
        .decide_program(at, program, stands, Decider::Human, reason)
        .map_err(|e| (1, e.to_string()))?;
    Ok(format!("{}\n", head.seq))
}

/// `hyalos os ledger init|public` (C5): starts the install directory's `task-kernel` on
/// `<config>/hyalos-ledger`, killed after `limit`. Every refusal is a reason code.
pub fn ledger(which: &str, env: Env<'_>, limit: Duration) -> Result<String, (u8, String)> {
    let (verb, refusal) = match which {
        "init" => ("ledger-init", "os.ledger_exists"),
        "public" => ("ledger-public", "os.ledger_missing"),
        _ => return Err((2, format!("unknown os ledger command\n{USAGE}"))),
    };
    let say = |r: Refused| (1, format!("{}: {}", r.0, r.1));
    let config = paths::config_dir(env).map_err(|e| (1, e))?;
    let (ledger, user) = (config.join(os_settings::LEDGER_DIR), geteuid().as_raw());
    let kernel = OsSettings::load(&config).and_then(|s| s.binary("task-kernel", user));
    let kernel = kernel.map_err(say)?;
    // The directory holds the ledger key and links and nothing else (ADR-009 of the plan pack).
    let full = std::fs::read_dir(&ledger).is_ok_and(|mut d| d.next().is_some());
    match which {
        "init" if full => return Err(say(refused(refusal, "hyalos-ledger"))),
        "public" => os_settings::ledger_key_safe(&ledger, user).map_err(say)?,
        _ => {}
    }
    let args = [OsStr::new(verb), ledger.as_os_str()];
    let (code, out) = os_launch::helper(&kernel, &args, Stdio::null(), limit).map_err(say)?;
    let pem = String::from_utf8(out).ok().filter(|p| p.starts_with(PEM));
    match (code, pem) {
        (Some(0), _) if which == "init" => Ok("made the hyalOS ledger key\n".into()),
        (Some(0), Some(pem)) => Ok(pem),
        (Some(1), _) => Err(say(refused(refusal, "task-kernel"))),
        _ => Err(say(refused("os.helper_failed", "task-kernel"))),
    }
}

/// `hyalos os fetch <packages> <out> <whole-file>... --guest <guest>` (C1): the install's
/// `hyalos-source-osv` writes the framed inputs at `<out>`, killed after `limit`, then `task-kernel
/// task` reads them with the guest. It prints the task identity and the program digest, and writes
/// no event and opens no credential.
pub fn fetch(args: &[String], env: Env<'_>, limit: Duration) -> Result<String, (u8, String)> {
    let (files, guest) = match args {
        [files @ .., flag, guest] if flag == "--guest" && files.len() > 2 => (files, guest),
        _ => return Err((2, format!("bad os fetch arguments\n{USAGE}"))),
    };
    let say = |r: Refused| (1, format!("{}: {}", r.0, r.1));
    let config = paths::config_dir(env).map_err(|e| (1, e))?;
    let (settings, user) = (OsSettings::load(&config).map_err(say)?, geteuid().as_raw());
    let source = settings.binary("hyalos-source-osv", user).map_err(say)?;
    let kernel = settings.binary("task-kernel", user).map_err(say)?;
    let named: Vec<&OsStr> = files.iter().map(OsStr::new).collect();
    let code = match os_launch::connector(&source, &named, limit) {
        // Killed at its limit, it failed as one a signal ended did, never `os.helper_timeout` (9.4).
        Err(r) if r.0.as_str() == "os.helper_timeout" => None,
        ended => ended.map_err(say)?.0,
    };
    match code {
        Some(0) => {}
        Some(2) => return Err(say(refused("os.fetch_empty", "hyalos-source-osv"))),
        _ => return Err(say(refused("os.fetch_failed", "hyalos-source-osv"))),
    }
    let facts = crate::run_cmd::os::read_facts(&kernel, Path::new(guest), Path::new(&files[1]));
    let facts = facts.map_err(say)?;
    Ok(format!("task {}\nprogram {}\n", facts.0, facts.1))
}

/// `hyalos os show <task>` (C4): whether the v1 task completed, and for each of its jobs the
/// outcome, reason and tier, and its link's task identity, program, record hash and outcome, from
/// the state the log rebuilds; a held task's program is its hold's inputs (P6). It never opens the
/// record. A task with no hyalOS job is `os.no_such_task`.
pub fn show(task: &str, env: Env<'_>) -> Result<String, (u8, String)> {
    let task = TaskId::from_seq(task.parse().map_err(|_| (2, USAGE.to_string()))?);
    let none = || (1, "os.no_such_task: task".to_string());
    if !paths::log_file(env).map_err(|e| (1, e))?.exists() {
        return Err(none());
    }
    let engine = crate::policy_cmd::open(env).map_err(|e| (1, e))?;
    let state = engine.state();
    let (mut jobs, mut os) = (String::new(), false);
    for (id, job) in state.jobs().iter().filter(|j| j.1.task == task) {
        let held = state.os_jobs().contains(id);
        os |= held;
        let ended = job.ended.as_ref().map(|e| format!("{:?}", e.1));
        let ended = ended.unwrap_or_else(|| "Running".into());
        let reason = job.reason.as_ref().map_or("-", ReasonCode::as_str);
        let tier = if held { " descriptor_held" } else { "" };
        jobs += &format!("job {} {ended} {reason}{tier}\n", id.seq());
        for l in state.links().iter().filter(|l| l.job == *id) {
            let (t, p, r, o) = (l.task, l.program, l.record, &l.outcome);
            jobs += &format!("hyalos task {t}\nprogram {p}\nrecord {r}\nlink {o}\n");
        }
    }
    for hold in state.holds().values().filter(|h| h.task == task) {
        jobs += &format!("held program {}\n", hold.inputs);
    }
    let found = state.tasks().get(&task).filter(|_| os).ok_or_else(none)?;
    Ok(format!("task {} {:?}\n{jobs}", task.seq(), found.status()))
}
