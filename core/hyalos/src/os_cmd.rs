//! `hyalos os sign|revoke <program>`: the operator's decision that a hyalOS program may run
//! (ADR-0148).
//!
//! A program is a guest, its contract and the contract's code records; its digest covers those bytes
//! and no data record, so a fresh fetch of the same program needs no new signature. Signing writes
//! `program.decided`, signed with the operator's key, and it stands until a later revoke. Neither has
//! an MCP tool, and no agent runs them (`tools_cmd::DECISIONS`).

use std::process::ExitCode;

use hyalos_engine::Decider;
use hyalos_types::{Digest, ReasonCode};

use crate::{clock::SystemClock, operator, passphrase, paths::Env};

const USAGE: &str = "usage: hyalos os sign|revoke <program> [--passphrase-stdin]
  your decision, signed with your approval key (hyalos operator init), that the hyalOS program whose
  digest task-kernel task printed (64 hex digits) may run until you revoke it, or no longer may";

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
