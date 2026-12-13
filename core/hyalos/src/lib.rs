//! The parts of the `hyalos` binary. The engine and broker run from this one executable (ADR-0002);
//! `main.rs` only picks the command. They are a library so tests can reach the launcher and the
//! channel without going through the command line.

use std::slice::Iter;

pub mod agent_cmd;
pub mod app_manifest;
pub mod broker_cmd;
pub mod channel;
pub mod clock;
pub mod confine;
pub mod doctor_cmd;
pub mod draft;
pub mod github;
pub mod github_cmd;
pub mod hardening;
pub mod init_cmd;
pub mod interrupt;
pub mod keys;
pub mod launch;
pub mod log_cmd;
pub mod mcp;
pub mod mcp_cmd;
pub mod merge_cmd;
pub mod microvm_conf;
pub mod operator;
pub mod operator_cmd;
pub mod os_agent;
pub mod os_cmd;
pub mod os_launch;
pub mod os_settings;
pub mod passphrase;
pub mod paths;
pub mod plugin_cmd;
pub mod plugin_source;
pub mod plugin_trust;
pub mod policy_cmd;
pub mod run_cmd;
pub mod runs;
pub mod setup_ask;
pub mod setup_cmd;
pub mod stack;
pub mod tools_cmd;
pub mod workflow_cmd;
pub mod workflow_run;

/// The value after `flag` among a command's arguments, or the error every command gives without one.
pub fn value<'a>(args: &mut Iter<'a, String>, flag: &str) -> Result<&'a String, String> {
    args.next().ok_or_else(|| format!("{flag} needs a value"))
}

/// Says why on stderr, as every command does, and exits with `code`.
pub fn fail(code: u8, why: impl std::fmt::Display) -> std::process::ExitCode {
    eprintln!("hyalos: {why}");
    std::process::ExitCode::from(code)
}

/// The exit code of a run: 0 if it succeeded, 1 if it did not or could not be carried out, saying why.
pub fn exit(succeeded: Result<bool, String>) -> std::process::ExitCode {
    match succeeded {
        Ok(true) => std::process::ExitCode::SUCCESS,
        Ok(false) => std::process::ExitCode::from(1),
        Err(message) => fail(1, message),
    }
}
