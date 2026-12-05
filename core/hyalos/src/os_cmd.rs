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

use std::ffi::OsStr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use hyalos_engine::Decider;
use hyalos_types::{Digest, ReasonCode};
use rustix::process::geteuid;

use crate::os_launch::{self, HELPER_LIMIT};
use crate::os_settings::{self, OsSettings, Refused, refused};
use crate::{clock::SystemClock, operator, passphrase, paths, paths::Env};

const USAGE: &str = "usage: hyalos os sign|revoke <program> [--passphrase-stdin]
       hyalos os ledger init|public
       hyalos os run <guest> <inputs> --authorisation <id> [--minutes <n>]
  sign and revoke: your decision, signed with your approval key (hyalos operator init), that the
  hyalOS program whose digest task-kernel task printed (64 hex digits) may run until you revoke it,
  or no longer may
  ledger init makes the hyalOS ledger key once, in hyalos-ledger in the config directory, with the
  task-kernel of the install directory hyalos-os/settings names; ledger public prints its public
  half, for the customer's hyalos-verify --operator-public; run runs a hyalOS task as a job";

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
        [verb, rest @ ..] if verb == "run" => {
            return crate::run_cmd::os::run(rest, env, Path::new(crate::run_cmd::os::KVM));
        }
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
    let (code, out) = os_launch::helper(&kernel, &args, limit).map_err(say)?;
    let pem = String::from_utf8(out).ok().filter(|p| p.starts_with(PEM));
    match (code, pem) {
        (Some(0), _) if which == "init" => Ok("made the hyalOS ledger key\n".into()),
        (Some(0), Some(pem)) => Ok(pem),
        (Some(1), _) => Err(say(refused(refusal, "task-kernel"))),
        _ => Err(say(refused("os.helper_failed", "task-kernel"))),
    }
}
