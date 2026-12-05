//! Starting a hyalOS binary from the install directory (ADR-0150).
//!
//! A binary is started by its path in the install directory, which `OsSettings::binary` checked,
//! never by a name looked up on `PATH`. Its environment is cleared and holds only a fixed `PATH` of
//! system directories, for the `openssl` its ledger runs, so no `HYALOS_TRUST_*` or `HYALOS_TEST_*`
//! variable of the engine's reaches it; the monitor is given C8's list of variables besides, and the
//! source connector `HOME=/nonexistent` (C1). Only safe `std` and `rustix` are used.
//!
//! The monitor alone inherits descriptors: the credentials and bindings line the engine opened
//! from v1's store (C8 of the plan pack's design), each named by its `HYALOS_*_FD` variable. They are
//! opened close-on-exec, and only for the monitor's spawn is that cleared, on them alone, in safe
//! code; no `pre_exec` is used.
//!
//! The monitor leads a session of its own, and none of its tools does (C9, R4 of the plan pack's
//! design), so a session, read from `/proc`, holds everything a step started. A start time no
//! earlier than the monitor's keeps a reused pid out.

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read};
use std::os::fd::AsRawFd;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::io::{FdFlags, fcntl_setfd};
use rustix::process::{Pid, Signal, kill_process, kill_process_group};

use crate::os_settings::{Refused, refused};

/// The one `PATH` a hyalOS binary is given.
pub const PATH: &str = "/usr/bin:/bin";

/// How long a helper may run before it is killed (C18). A parameter of [`helper`], so a test can
/// pass a short one; the commands pass this.
pub const HELPER_LIMIT: Duration = Duration::from_secs(30);

/// How long the source connector may run before it is killed (C1). A parameter of [`connector`];
/// `hyalos os fetch` passes this.
pub const FETCH_LIMIT: Duration = Duration::from_secs(300);

/// C8's variables for the monitor, and the descriptors it inherits, each with the `HYALOS_*_FD`
/// variable that names it.
pub type Vars = [(&'static str, OsString)];
pub type Fds = [(&'static str, File)];

/// A helper's exit code, `None` for a signal, and the first 64 KiB it printed.
pub type Ended = (Option<i32>, Vec<u8>);

/// Runs `bin` with `args`, `stdin` (where `attest pinned` reads the model credential, C19) and the
/// environment `PATH` alone, and gives how it ended. Its standard error goes to the operator's
/// terminal. It is killed after `wait` (`os.helper_timeout`); one that cannot be started or waited
/// for is `os.helper_failed`.
pub fn helper(bin: &Path, args: &[&OsStr], stdin: Stdio, wait: Duration) -> Result<Ended, Refused> {
    let mut command = Command::new(bin);
    command.args(args).env_clear().env("PATH", PATH);
    waited(command.stdin(stdin), wait)
}

/// Runs the source connector `bin` with `args` as [`helper`] runs a helper, with C1's environment of
/// `PATH` and `HOME=/nonexistent` alone and no standard input, killed after `wait`.
pub fn connector(bin: &Path, args: &[&OsStr], wait: Duration) -> Result<Ended, Refused> {
    let mut command = Command::new(bin);
    command.args(args).env_clear().env("PATH", PATH);
    command.env("HOME", "/nonexistent");
    waited(command.stdin(Stdio::null()), wait)
}

/// Starts `command` and gives how it ended and the first 64 KiB it printed, killing it after `wait`.
fn waited(command: &mut Command, wait: Duration) -> Result<Ended, Refused> {
    let failed = || refused("os.helper_failed", "the helper");
    let spawned = command.stdout(Stdio::piped()).spawn();
    let mut child = spawned.map_err(|_| failed())?;
    let start = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(10)),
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

/// Starts `task-kernel live` (C8) on the run directory `dir`'s copies, as `bin live <dir>/guest
/// <dir>/inputs <dir>/record <kind>`, in `dir`, its environment cleared but for `PATH`,
/// `HOME=/nonexistent` and `vars`. It stays in the engine's process group, so the monitor can lead
/// a session of its own, and what it prints goes to the operator's terminal: the engine reads only
/// how it exits. It inherits `fds`, each named by its variable; the caller closes them after.
pub fn live(bin: &Path, dir: &Path, kind: &str, vars: &Vars, fds: &Fds) -> io::Result<Child> {
    let copies = ["guest", "inputs", "record"].map(|name| dir.join(name));
    let mut command = Command::new(bin);
    command.arg("live").args(copies).arg(kind);
    command.current_dir(dir).env_clear().env("PATH", PATH);
    let vars = vars.iter().map(|(name, value)| (*name, value.as_os_str()));
    command.env("HOME", "/nonexistent").envs(vars);
    for (name, file) in fds {
        fcntl_setfd(file, FdFlags::empty())?;
        command.env(name, file.as_raw_fd().to_string());
    }
    command.stdin(Stdio::null()).spawn()
}

/// Flow 4: a `child` still running gets `SIGTERM`, as does the group its pid leads, which is never
/// the engine's own, then `grace` to exit. [`kill_session`] then sends `SIGKILL` to both, since both
/// are in its session.
pub fn stop(child: &mut Child, grace: Duration) {
    let began = Instant::now();
    if let (Ok(None), Some(pid)) = (child.try_wait(), Pid::from_raw(child.id() as i32)) {
        let _ = kill_process(pid, Signal::TERM);
        let _ = kill_process_group(pid, Signal::TERM);
    }
    while matches!(child.try_wait(), Ok(None)) && began.elapsed() < grace {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A process's session, terminal and start time: fields 6, 7 and 22 of `/proc/<pid>/stat`.
pub fn stat(pid: i32) -> Option<(i32, i32, u64)> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let fields: Vec<&str> = text.rsplit_once(") ")?.1.split(' ').collect();
    let [s, tty, at] = [3, 4, 19].map(|n| fields.get(n).copied().unwrap_or("-"));
    Some((s.parse().ok()?, tty.parse().ok()?, at.parse().ok()?))
}

/// The pids in `/proc` whose [`stat`] `keep` keeps, or `None` when `/proc` cannot be read.
fn pids(keep: impl Fn(i32, (i32, i32, u64)) -> bool) -> Option<Vec<i32>> {
    let all = std::fs::read_dir("/proc").ok()?.flatten();
    let all = all.filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok());
    let kept = all.filter(|&pid| stat(pid).is_some_and(|s| keep(pid, s)));
    Some(kept.collect())
}

/// Sends `SIGKILL` to every process of session `sid` that started at or after `start`, and to `sid`
/// itself if it started at `start`, until none is left, `true`, or `wait` has passed. A `/proc` that
/// cannot be read leaves some.
pub fn kill_session(sid: i32, start: u64, wait: Duration) -> bool {
    let began = Instant::now();
    loop {
        let found = pids(|p, (s, _, at)| (s == sid && at >= start) || (p == sid && at == start));
        for pid in found.iter().flatten().filter_map(|&pid| Pid::from_raw(pid)) {
            let _ = kill_process(pid, Signal::KILL);
        }
        let none = found.is_some_and(|found| found.is_empty());
        if none || began.elapsed() >= wait {
            return none;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// R8: every process whose working directory is `dir` and that leads its own session with no
/// terminal, as the monitor does after `setsid`, is killed with its session.
pub fn kill_leaders(dir: &Path) {
    let Ok(dir) = dir.canonicalize() else { return };
    let at = |pid: i32| std::fs::read_link(format!("/proc/{pid}/cwd")).ok().as_ref() == Some(&dir);
    let leaders = pids(|pid, (s, tty, _)| s == pid && tty == 0 && at(pid));
    for pid in leaders.unwrap_or_default() {
        kill_session(pid, 0, Duration::ZERO);
    }
}
