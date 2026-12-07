//! The task start helper (`docs/plans/hyalos-kernel-agent`, plan.md, *The task start helper*;
//! design.md §2.3): `hyalos-task-start <setup-dir> <name> <packages-file> <waiting-dir>` checks the
//! `hyalos-source-osv` and `task-kernel` beside its own executable, then the task setup file
//! `<setup-dir>/<name>` and the guest and whole files it names, copies the guest to
//! `<waiting-dir>/guest`, runs the connector to write `<waiting-dir>/inputs`, and reads the facts
//! with `task-kernel task`. It exits 0 and prints `task <64 hex>` and `program <64 hex>`, or exits 1
//! and prints one reason code, leaving no `guest` or `inputs` it wrote. Nothing else it or its
//! children write reaches its output, and it reads no environment variable.

#![forbid(unsafe_code)]

use hyalos_connect::{pending, silence};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// How long the connector may run before it is killed: `os.fetch_failed` (core's own 300 s).
const FETCH_LIMIT: Duration = Duration::from_secs(300);

/// How long `task-kernel task` may run before it is killed: `os.helper_timeout`, the value of core's
/// `HELPER_LIMIT` (`core/hyalos/src/os_launch.rs:36`).
const HELPER_LIMIT: Duration = Duration::from_secs(30);

/// The effect kinds the monitor knows, its `KINDS` (`NOTIFY` and `CHAT`), kept here since this crate
/// does not depend on `hyalos-audit`; a test holds the two lists equal.
const KINDS: [u32; 2] = [0, 1];

/// The one `PATH` a hyalOS binary is given (`core/hyalos/src/os_launch.rs`).
const PATH: &str = "/usr/bin:/bin";

/// The largest setup file.
const MAX_SETUP: u64 = 4096;

/// A reason code from design.md §2.5 whose "Task written?" is "no".
type Code = &'static str;

fn main() {
    silence();
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let text = match run(&args) {
        Ok((task, program)) => format!("task {task}\nprogram {program}\n"),
        Err(code) => format!("{code}\n"),
    };
    let mut out = io::stdout().lock();
    let printed = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    let ok = printed.is_ok() && text.starts_with("task ");
    std::process::exit(if ok { 0 } else { 1 });
}

/// The helper's steps in their order: its own user, its binaries, the setup file and what it names,
/// then the connector and `task-kernel task`. Nothing runs after a failure.
fn run(args: &[PathBuf]) -> Result<(String, String), Code> {
    let user = user()?;
    let [setup_dir, name, packages, waiting] = args else {
        return Err("os.task_unusable");
    };
    let (source, kernel) = siblings(user)?;
    let name = name.to_str().ok_or("os.task_unknown")?;
    let (mut guest, whole) = setup(setup_dir, name, user)?;
    let limits = (FETCH_LIMIT, HELPER_LIMIT);
    started(
        &[source.as_path(), kernel.as_path()],
        &mut guest,
        &whole,
        packages,
        waiting,
        limits,
    )
}

/// The helper's effective uid, from `/proc/self/status`'s `Uid:` line.
fn user() -> Result<u32, Code> {
    let status = fs::read_to_string("/proc/self/status").map_err(|_| "os.install_unsafe")?;
    let line = status.lines().find_map(|l| l.strip_prefix("Uid:"));
    let mut ids = line.unwrap_or_default().split_whitespace();
    let mut next = || ids.next().and_then(|id| id.parse::<u32>().ok());
    match (next(), next()) {
        (Some(real), Some(effective)) => same_user(real, effective),
        _ => Err("os.install_unsafe"),
    }
}

/// The effective uid, unless it differs from the real one: a setuid run does nothing.
fn same_user(real: u32, effective: u32) -> Result<u32, Code> {
    if real == effective {
        Ok(effective)
    } else {
        Err("os.install_unsafe")
    }
}

/// `hyalos-source-osv` and `task-kernel` beside this executable, each and their directory passing
/// the rule of core's `install_safe` for `user`, else `os.binary_missing` or `os.install_unsafe`.
fn siblings(user: u32) -> Result<(PathBuf, PathBuf), Code> {
    let exe = std::env::current_exe().map_err(|_| "os.install_unsafe")?;
    let dir = exe.parent().ok_or("os.install_unsafe")?;
    let binary = |name: &str| {
        let path = dir.join(name);
        let safe = install_safe(dir, true, user) && install_safe(&path, false, user);
        match (path.exists(), safe) {
            (false, _) => Err("os.binary_missing"),
            (true, false) => Err("os.install_unsafe"),
            (true, true) => Ok(path),
        }
    };
    Ok((binary("hyalos-source-osv")?, binary("task-kernel")?))
}

/// Core's `install_safe` (`core/hyalos/src/os_settings.rs:99-104`): `path` is a directory (`dir`)
/// or a regular file, not a symbolic link, owned by `user` or root, and writable by neither its group
/// nor others.
fn install_safe(path: &Path, dir: bool, user: u32) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        let kind = if dir { m.is_dir() } else { m.is_file() };
        kind && (m.uid() == user || m.uid() == 0) && m.mode() & 0o022 == 0
    })
}

/// Whether `name` is a setup name: 1 to 32 bytes of `[a-z0-9-]`.
fn named(name: &str) -> bool {
    let allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    (1..=32).contains(&name.len()) && name.bytes().all(allowed)
}

/// Whether a file owned by `owner` may be read for the helper running as `user`. The setup file and
/// what it names belong to the engine's user alone, never to root or another user.
fn owned(owner: u32, user: u32) -> bool {
    owner == user
}

/// The open guest and the whole files' paths of the setup file `<dir>/<name>` (design.md §2.3, *Task
/// setup file*): `os.task_unknown` for a name outside the grammar or no such file, else
/// `os.task_unusable` for anything that fails its checks or those of the files it names.
fn setup(dir: &Path, name: &str, user: u32) -> Result<(File, Vec<PathBuf>), Code> {
    if !named(name) {
        return Err("os.task_unknown");
    }
    let path = dir.join(name);
    let look = match fs::symlink_metadata(&path) {
        Ok(look) => look,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Err("os.task_unknown"),
        Err(_) => return Err("os.task_unusable"),
    };
    let mode = look.mode() & 0o7777;
    let sized = (1..=MAX_SETUP).contains(&look.len());
    let fits = look.is_file() && (mode == 0o600 || mode == 0o400) && owned(look.uid(), user);
    if !(fits && sized) {
        return Err("os.task_unusable");
    }
    let file = opened(&path, &look)?;
    let mut bytes = Vec::new();
    let read = file.take(MAX_SETUP + 1).read_to_end(&mut bytes);
    if read.is_err() || bytes.is_empty() || bytes.len() as u64 > MAX_SETUP {
        return Err("os.task_unusable");
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| "os.task_unusable")?;
    let (guest, whole) = lines(text).ok_or("os.task_unusable")?;
    let guest = checked(&guest, user)?;
    for file in &whole {
        checked(file, user)?;
    }
    Ok((guest, whole))
}

/// The setup file's lines: exactly one `guest <absolute path>`, then one or more `file <absolute
/// path>`, each ending in a newline, no path holding `..`.
fn lines(text: &str) -> Option<(PathBuf, Vec<PathBuf>)> {
    let path = |line: &str, key: &str| {
        let path = line.strip_prefix(key)?.strip_prefix(' ')?;
        let plain = path.starts_with('/') && !path.contains("..");
        plain.then(|| PathBuf::from(path))
    };
    let mut lines = text.strip_suffix('\n')?.split('\n');
    let guest = path(lines.next()?, "guest")?;
    let whole: Vec<PathBuf> = lines.map(|l| path(l, "file")).collect::<Option<_>>()?;
    (!whole.is_empty()).then_some((guest, whole))
}

/// A guest or whole file, opened: a regular file and not a symbolic link, owned by `user`, writable
/// by neither its group nor others, and the same file once open. Anything else is `os.task_unusable`.
fn checked(path: &Path, user: u32) -> Result<File, Code> {
    let look = fs::symlink_metadata(path).map_err(|_| "os.task_unusable")?;
    if !(look.is_file() && owned(look.uid(), user) && look.mode() & 0o022 == 0) {
        return Err("os.task_unusable");
    }
    opened(path, &look)
}

/// `path` opened, refused unless the open file is the one `look` saw: the same device and inode.
fn opened(path: &Path, look: &Metadata) -> Result<File, Code> {
    let file = File::open(path).map_err(|_| "os.task_unusable")?;
    let open = file.metadata().map_err(|_| "os.task_unusable")?;
    let same = open.is_file() && open.dev() == look.dev() && open.ino() == look.ino();
    same.then_some(file).ok_or("os.task_unusable")
}

/// Copies `guest` to `<waiting>/guest`, runs the connector `binaries[0]` to write `<waiting>/inputs`
/// under `limits.0`, and reads the facts with `task-kernel` (`binaries[1]`) under `limits.1`. On any
/// failure it removes the `guest`, `inputs` and pending inputs it may have left.
fn started(
    binaries: &[&Path; 2],
    guest: &mut File,
    whole: &[PathBuf],
    packages: &Path,
    waiting: &Path,
    limits: (Duration, Duration),
) -> Result<(String, String), Code> {
    let (copy, inputs) = (waiting.join("guest"), waiting.join("inputs"));
    let new = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&copy);
    let mut out = new.map_err(|_| "os.task_unusable")?;
    let result = io::copy(guest, &mut out)
        .and_then(|_| out.sync_all())
        .map_err(|_| "os.task_unusable")
        .and_then(|()| fetch(binaries[0], packages, &inputs, whole, limits.0))
        .and_then(|()| facts(binaries[1], &copy, &inputs, limits.1));
    if result.is_err() {
        for made in [&copy, &inputs, &pending(&inputs)] {
            let _ = fs::remove_file(made);
        }
    }
    result
}

/// How a child ended: its exit code (`None` for a signal) and the first 64 KiB it printed, or
/// [`Ended::Late`] when it outlived its limit and was killed, or [`Ended::Lost`] when it could not
/// be started or waited for.
enum Ended {
    Late,
    Lost,
}

/// Runs `command` with its environment cleared but for `PATH` and `vars`, no input and its errors
/// discarded, and gives how it ended. At `limit` it is killed and waited for, as core's
/// `os_launch::waited` does.
fn waited(
    command: &mut Command,
    vars: &[(&str, &str)],
    limit: Duration,
) -> Result<(Option<i32>, Vec<u8>), Ended> {
    command
        .env_clear()
        .env("PATH", PATH)
        .envs(vars.iter().copied());
    let command = command.stdin(Stdio::null()).stderr(Stdio::null());
    let mut child = command
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| Ended::Lost)?;
    let start = Instant::now();
    let ended = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) if start.elapsed() < limit => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => break Err(Ended::Late),
            Err(_) => break Err(Ended::Lost),
        }
    };
    // Nothing is signalled once the child's status is taken.
    let _ = (child.kill(), child.wait());
    let status = ended?;
    let mut out = Vec::new();
    let stdout = child.stdout.take().ok_or(Ended::Lost)?;
    stdout
        .take(1 << 16)
        .read_to_end(&mut out)
        .map_err(|_| Ended::Lost)?;
    Ok((status.code(), out))
}

/// The connector, `source <packages> <inputs> <whole-file>...` with `PATH` and `HOME=/nonexistent`,
/// its exit code mapped as core's `hyalos os fetch` maps it (`core/hyalos/src/os_cmd.rs:127-135`):
/// 0 goes on, 2 is `os.fetch_empty`, and anything else, a signal or its limit included, is
/// `os.fetch_failed`. A failure removes the `inputs` it may have written.
fn fetch(
    source: &Path,
    packages: &Path,
    inputs: &Path,
    whole: &[PathBuf],
    limit: Duration,
) -> Result<(), Code> {
    let mut command = Command::new(source);
    command.arg(packages).arg(inputs).args(whole);
    let ended = waited(&mut command, &[("HOME", "/nonexistent")], limit);
    let code = match ended {
        Ok((Some(0), _)) => return Ok(()),
        Ok((Some(2), _)) => "os.fetch_empty",
        _ => "os.fetch_failed",
    };
    for made in [inputs, pending(inputs).as_path()] {
        let _ = fs::remove_file(made);
    }
    Err(code)
}

/// The task identity and program digest `kernel task <guest> <inputs>` prints, by the rule of core's
/// `read_facts` (`core/hyalos/src/run_cmd/os.rs:392-400`): `os.helper_timeout` at `limit`, and any
/// exit but 0 or lines out of their forms `os.facts_unreadable`.
fn facts(
    kernel: &Path,
    guest: &Path,
    inputs: &Path,
    limit: Duration,
) -> Result<(String, String), Code> {
    let mut command = Command::new(kernel);
    command.arg("task").arg(guest).arg(inputs);
    match waited(&mut command, &[], limit) {
        Ok((Some(0), out)) => {
            let text = String::from_utf8(out).ok();
            text.as_deref()
                .and_then(fact_lines)
                .ok_or("os.facts_unreadable")
        }
        Err(Ended::Late) => Err("os.helper_timeout"),
        _ => Err("os.facts_unreadable"),
    }
}

/// The task identity and program digest from exactly `task-kernel task`'s five lines, each in its
/// fixed form with lowercase hex and canonical numbers and a kind in [`KINDS`], as core's
/// `Facts::parse` (`core/hyalos/src/run_cmd/os.rs:105`) reads them.
fn fact_lines(text: &str) -> Option<(String, String)> {
    let lines: Vec<&str> = text.strip_suffix('\n')?.split('\n').collect();
    let [task, guest, program, may_touch, questions] = lines[..] else {
        return None;
    };
    let hex = |h: &str| {
        let lower = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        (h.len() == 64 && h.bytes().all(lower)).then(|| h.to_string())
    };
    let number = |n: &str| n.parse::<u32>().ok().filter(|v| v.to_string() == n);
    hex(guest.strip_prefix("guest ")?)?;
    match may_touch.strip_prefix("may_touch ")? {
        "none" => {}
        kind => {
            number(kind).filter(|k| KINDS.contains(k))?;
        }
    }
    number(questions.strip_prefix("questions ")?)?;
    Some((hex(task)?, hex(program.strip_prefix("program ")?)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    };

    /// The tests that write a script and start it run one at a time, so no other test's child holds
    /// the script open for writing when it starts (`ETXTBSY`).
    static SCRIPTS: Mutex<()> = Mutex::new(());

    fn one_at_a_time() -> MutexGuard<'static, ()> {
        SCRIPTS.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn scratch() -> PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("hyalos-task-start-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        dir
    }

    fn write(path: &Path, text: &str, mode: u32) {
        fs::write(path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    /// The effective uid the test runs as.
    fn me() -> u32 {
        user().unwrap()
    }

    #[test]
    fn local_2_1_another_owner_is_refused() {
        assert!(owned(1000, 1000));
        assert!(!owned(1001, 1000));
        assert!(!owned(0, 1000), "a root-owned setup file is refused");
    }

    #[test]
    fn local_2_1_empty_is_refused() {
        let dir = scratch();
        write(&dir.join("advisories"), "", 0o600);
        assert_eq!(
            setup(&dir, "advisories", me()).err(),
            Some("os.task_unusable")
        );
    }

    #[test]
    fn local_2_1_oversize_is_refused() {
        let dir = scratch();
        write(&dir.join("guest"), "guest", 0o644);
        write(&dir.join("code"), "code", 0o644);
        let mut text = format!("guest {}/guest\n", dir.display());
        let line = format!("file {}/code\n", dir.display());
        while text.len() < 4097 {
            text.push_str(&line);
        }
        text.truncate(4097 - 1);
        text.push('\n');
        assert_eq!(text.len(), 4097);
        write(&dir.join("advisories"), &text, 0o600);
        assert_eq!(
            setup(&dir, "advisories", me()).err(),
            Some("os.task_unusable")
        );
    }

    #[test]
    fn local_2_1_the_grammar_is_one_guest_then_files() {
        let good = lines("guest /a/guest\nfile /a/contract\nfile /a/code\n").unwrap();
        assert_eq!(good.0, PathBuf::from("/a/guest"));
        assert_eq!(
            good.1,
            [PathBuf::from("/a/contract"), PathBuf::from("/a/code")]
        );
        for bad in [
            "guest /a/guest\n",
            "guest /a/guest\nfile /a/code",
            "file /a/code\nguest /a/guest\n",
            "guest /a/guest\nguest /a/other\nfile /a/code\n",
            "guest /a/guest\nfile a/code\n",
            "guest /a/../guest\nfile /a/code\n",
            "guest /a/guest\nlink /a/code\n",
            "guest  /a/guest\nfile /a/code\n",
            "guest /a/guest\n\nfile /a/code\n",
        ] {
            assert!(lines(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn local_2_1_a_linked_or_foreign_guest_is_unusable() {
        let dir = scratch();
        let (real, link) = (dir.join("guest"), dir.join("linked"));
        write(&real, "guest", 0o644);
        symlink(&real, &link).unwrap();
        let user = me();
        assert!(checked(&real, user).is_ok());
        assert_eq!(checked(&link, user).err(), Some("os.task_unusable"));
        assert_eq!(checked(&real, user + 1).err(), Some("os.task_unusable"));
        assert_eq!(
            checked(&dir.join("absent"), user).err(),
            Some("os.task_unusable")
        );
        // The same checks through a setup file: a linked guest, a linked whole file.
        let named = |guest: &Path, file: &Path| {
            let text = format!("guest {}\nfile {}\n", guest.display(), file.display());
            write(&dir.join("advisories"), &text, 0o600);
            setup(&dir, "advisories", user).err()
        };
        assert_eq!(named(&real, &real), None);
        assert_eq!(named(&link, &real), Some("os.task_unusable"));
        assert_eq!(named(&real, &link), Some("os.task_unusable"));
        assert_eq!(named(&dir.join("absent"), &real), Some("os.task_unusable"));
    }

    /// A temporary install for [`started`]: stand-ins written from `source` and `kernel`, a guest,
    /// a whole file, a package list and a waiting directory.
    struct Rig {
        dir: PathBuf,
        source: PathBuf,
        kernel: PathBuf,
        waiting: PathBuf,
    }

    fn rig(source: &str, kernel: &str) -> Rig {
        let dir = scratch();
        let (source_path, kernel_path) = (dir.join("hyalos-source-osv"), dir.join("task-kernel"));
        let root = dir.display().to_string();
        write(&source_path, &source.replace("ROOT", &root), 0o755);
        write(&kernel_path, &kernel.replace("ROOT", &root), 0o755);
        write(&dir.join("guest"), "GUEST", 0o644);
        write(&dir.join("code"), "CODE", 0o644);
        write(&dir.join("packages"), "PyPI jinja2 2.4.1\n", 0o600);
        let waiting = dir.join("waiting");
        fs::create_dir(&waiting).unwrap();
        Rig {
            dir,
            source: source_path,
            kernel: kernel_path,
            waiting,
        }
    }

    fn start(rig: &Rig, limits: (Duration, Duration)) -> Result<(String, String), Code> {
        let mut guest = File::open(rig.dir.join("guest")).unwrap();
        let binaries = [rig.source.as_path(), rig.kernel.as_path()];
        let whole = [rig.dir.join("code")];
        let packages = rig.dir.join("packages");
        started(
            &binaries,
            &mut guest,
            &whole,
            &packages,
            &rig.waiting,
            limits,
        )
    }

    const FACTS: &str = "#!/bin/sh\nprintf '%s\\n' \
        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
        'guest cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc' \
        'program bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb' \
        'may_touch 1' 'questions 3'\n";

    #[test]
    fn local_2_5_a_fetch_past_its_limit_is_killed() {
        let _one = one_at_a_time();
        let source =
            "#!/bin/sh\necho $$ > 'ROOT/source.pid'\nprintf PART > \"$2\"\nexec sleep 30\n";
        let rig = rig(source, FACTS);
        let begun = Instant::now();
        let got = start(&rig, (Duration::from_secs(1), HELPER_LIMIT));
        assert_eq!(got.err(), Some("os.fetch_failed"));
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "killed at its limit"
        );
        assert!(
            !rig.waiting.join("inputs").exists(),
            "no inputs file is left"
        );
        assert!(!rig.waiting.join("guest").exists(), "no guest copy is left");
        let pid = fs::read_to_string(rig.dir.join("source.pid")).unwrap();
        assert!(
            !Path::new(&format!("/proc/{}", pid.trim())).exists(),
            "killed and waited for"
        );
    }

    #[test]
    fn local_2_5_a_slow_task_kernel_is_killed() {
        let _one = one_at_a_time();
        let source = "#!/bin/sh\nprintf FETCHED > \"$2\"\n";
        let kernel = "#!/bin/sh\necho $$ > 'ROOT/kernel.pid'\nexec sleep 30\n";
        let rig = rig(source, kernel);
        let begun = Instant::now();
        let got = start(&rig, (FETCH_LIMIT, Duration::from_secs(1)));
        assert_eq!(got.err(), Some("os.helper_timeout"));
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "killed at its limit"
        );
        assert!(
            !rig.waiting.join("inputs").exists(),
            "no inputs file is left"
        );
        let pid = fs::read_to_string(rig.dir.join("kernel.pid")).unwrap();
        assert!(
            !Path::new(&format!("/proc/{}", pid.trim())).exists(),
            "killed and waited for"
        );
    }

    #[test]
    fn local_2_5_the_fetch_limit_is_300_seconds() {
        assert_eq!(FETCH_LIMIT, Duration::from_secs(300));
        assert_eq!(HELPER_LIMIT, Duration::from_secs(30));
    }

    #[test]
    fn local_2_5_a_quick_start_leaves_guest_and_inputs() {
        let _one = one_at_a_time();
        let rig = rig("#!/bin/sh\nprintf FETCHED > \"$2\"\n", FACTS);
        let (task, program) = start(&rig, (FETCH_LIMIT, HELPER_LIMIT)).unwrap();
        assert_eq!(task, "a".repeat(64));
        assert_eq!(program, "b".repeat(64));
        assert_eq!(
            fs::read_to_string(rig.waiting.join("guest")).unwrap(),
            "GUEST"
        );
        assert_eq!(
            fs::read_to_string(rig.waiting.join("inputs")).unwrap(),
            "FETCHED"
        );
    }

    #[test]
    fn local_2_6_a_setuid_run_is_refused() {
        assert_eq!(same_user(1000, 1000), Ok(1000));
        assert_eq!(same_user(1000, 0), Err("os.install_unsafe"));
        assert_eq!(same_user(0, 1000), Err("os.install_unsafe"));
    }

    #[test]
    fn local_2_7_the_helpers_kinds_are_the_monitors() {
        let audit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../audit/src");
        let contract = fs::read_to_string(audit.join("contract.rs")).unwrap();
        let record = fs::read_to_string(audit.join("record.rs")).unwrap();
        let kinds = contract
            .lines()
            .find_map(|l| l.strip_prefix("pub const KINDS: "))
            .expect("contract.rs has a pub const KINDS line");
        let (_, names) = kinds.split_once("= [").expect("a KINDS array");
        let names = names.strip_suffix("];").expect("a KINDS array");
        let mut values = Vec::new();
        for name in names.split(',').map(str::trim) {
            let prefix = format!("pub const {name}: i32 = ");
            let value = record
                .lines()
                .find_map(|l| l.strip_prefix(prefix.as_str()))
                .and_then(|v| v.strip_suffix(';'))
                .expect("a kind record.rs defines");
            values.push(value.parse::<i32>().unwrap());
        }
        let ours: Vec<i32> = KINDS.iter().map(|&k| i32::try_from(k).unwrap()).collect();
        assert_eq!(values, ours);
    }

    #[test]
    fn local_2_7_facts_are_read_as_core_reads_them() {
        let good = |touch: &str| {
            format!(
                "{}\nguest {}\nprogram {}\nmay_touch {touch}\nquestions 3\n",
                "a".repeat(64),
                "c".repeat(64),
                "b".repeat(64)
            )
        };
        assert_eq!(
            fact_lines(&good("0")),
            Some(("a".repeat(64), "b".repeat(64)))
        );
        assert!(fact_lines(&good("none")).is_some());
        assert!(
            fact_lines(&good("2")).is_none(),
            "a kind the monitor does not know"
        );
        assert!(
            fact_lines(&good("01")).is_none(),
            "a number not in its canonical form"
        );
        assert!(fact_lines(&good("0").to_uppercase()).is_none());
        assert!(fact_lines(good("0").trim_end()).is_none());
    }
}
