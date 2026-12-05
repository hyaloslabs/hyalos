//! Starting a hyalOS binary from the install directory (ADR-0150).
//!
//! A binary is started by its path in the install directory, which `OsSettings::binary` checked,
//! never by a name looked up on `PATH`. Its environment is cleared and holds only a fixed `PATH` of
//! system directories, for the `openssl` its ledger runs, so no `HYALOS_TRUST_*` or `HYALOS_TEST_*`
//! variable of the engine's reaches it; the monitor is given C8's list of variables besides. Only
//! safe `std` is used.

use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::os_settings::{Refused, refused};

/// The one `PATH` a hyalOS binary is given.
pub const PATH: &str = "/usr/bin:/bin";

/// How long a helper may run before it is killed (C18). A parameter of [`helper`], so a test can
/// pass a short one; the commands pass this.
pub const HELPER_LIMIT: Duration = Duration::from_secs(30);

/// A helper's exit code, `None` for a signal, and the first 64 KiB it printed.
pub type Ended = (Option<i32>, Vec<u8>);

/// Runs `binary` with `args`, no standard input and the environment `PATH` alone, and gives how
/// it ended. Its standard error goes to the operator's terminal. It is killed after `limit`
/// (`os.helper_timeout`); one that cannot be started or waited for is `os.helper_failed`.
pub fn helper(binary: &Path, args: &[&OsStr], limit: Duration) -> Result<Ended, Refused> {
    let failed = || refused("os.helper_failed", "the helper");
    let mut command = Command::new(binary);
    command.args(args).env_clear().env("PATH", PATH);
    let spawned = command.stdin(Stdio::null()).stdout(Stdio::piped()).spawn();
    let mut child = spawned.map_err(|_| failed())?;
    let start = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => break Err("os.helper_timeout"),
            Err(_) => break Err("os.helper_failed"),
        }
    };
    // Nothing is signalled once the helper's status is taken.
    let _ = (child.kill(), child.wait());
    let status = ended.map_err(|code| refused(code, "the helper"))?;
    // A helper prints a few lines; one that fills the pipe waits there until it is killed.
    let mut out = Vec::new();
    let stdout = child.stdout.take().ok_or_else(failed)?;
    let read = stdout.take(1 << 16).read_to_end(&mut out);
    read.map_err(|_| failed())?;
    Ok((status.code(), out))
}

/// Starts `task-kernel live` (C8) on the run directory `dir`'s copies, as `binary live <dir>/guest
/// <dir>/inputs <dir>/record <kind>`, in `dir`, its environment cleared but for `PATH`,
/// `HOME=/nonexistent` and `vars`. It stays in the engine's process group, so the monitor can lead
/// a session of its own, and what it prints goes to the operator's terminal: the engine reads only
/// how it exits.
pub fn live(binary: &Path, dir: &Path, kind: &str, vars: &[(&str, OsString)]) -> io::Result<Child> {
    let copies = ["guest", "inputs", "record"].map(|name| dir.join(name));
    let mut command = Command::new(binary);
    command.arg("live").args(copies).arg(kind);
    command.current_dir(dir).env_clear().env("PATH", PATH);
    let vars = vars.iter().map(|(name, value)| (*name, value.as_os_str()));
    command.env("HOME", "/nonexistent").envs(vars);
    command.stdin(Stdio::null()).spawn()
}
