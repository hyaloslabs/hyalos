//! The task start helper, `hyalos-task-start` (`docs/plans/hyalos-kernel-agent`, plan.md, Slice 2,
//! and *The task start helper*; design.md §2.3). Each test copies the built helper into a temporary
//! install beside stand-in `hyalos-source-osv` and `task-kernel` scripts, as core's stub install
//! does (`core/hyalos/tests/os_fixture/mod.rs`), writes a setup directory, a guest and whole files,
//! and starts the helper with its four arguments and `PATH` alone.
//!
//! The stand-in connector logs its arguments and environment to `<root>/source.log`, then does what
//! `<root>/source` says: `fail` (exit 1), `empty` (exit 2), `other` (exit 3) or `signal`, each
//! having written part of its output first, or by default writes [`FETCHED`] to its second argument
//! and exits 0. The stand-in `task-kernel` logs its arguments to `<root>/kernel.log` and prints the
//! fact lines of [`TASK`] and [`PROGRAM`]. A refusal before the fetch leaves no `source.log`.
//!
//! The stand-ins need `/bin/sh` and `/proc`. The tests run one at a time, so no test's child holds
//! another's freshly written script open (`ETXTBSY`).

use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

const HELPER: &str = env!("CARGO_BIN_EXE_hyalos-task-start");

/// The task identity and program digest the stand-in `task-kernel` prints.
const TASK: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const PROGRAM: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const GUEST_HASH: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

/// What the stand-in connector writes as the framed inputs.
const FETCHED: &str = "FETCHED-INPUTS\n";

/// Four package lines, the agent's input.
const PACKAGES: &str =
    "PyPI jinja2 2.4.1\nPyPI requests 2.19.0\nnpm lodash 4.17.4\ncrates.io time 0.1.40\n";

const SOURCE: &str = r#"#!/bin/sh
{ printf 'argv %s\n' "$*"; tr '\0' '\n' < /proc/$$/environ | sed 's/^/env /'; } >> 'ROOT/source.log'
case "$(cat 'ROOT/source' 2>/dev/null)" in
  fail) printf PART > "$2"; exit 1 ;;
  empty) printf PART > "$2"; exit 2 ;;
  other) printf PART > "$2"; exit 3 ;;
  signal) printf PART > "$2"; kill -9 $$ ;;
esac
printf 'FETCHED-INPUTS\n' > "$2"
"#;

const KERNEL: &str = r#"#!/bin/sh
printf 'argv %s\n' "$*" >> 'ROOT/kernel.log'
printf '%s\n' TASK 'guest GUEST' 'program PROGRAM' 'may_touch 1' 'questions 3'
"#;

static ONE: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn write(path: &Path, text: &str, mode: u32) {
    let _ = fs::remove_file(path);
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

fn mode(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// A temporary install, setup directory and waiting directory under one root.
struct Install {
    root: PathBuf,
    _one: MutexGuard<'static, ()>,
}

impl Install {
    fn new() -> Self {
        let one = one_at_a_time();
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("hyalos-task-start-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("install")).unwrap();
        fs::create_dir_all(root.join("tasks")).unwrap();
        fs::create_dir_all(root.join("waiting")).unwrap();
        mode(&root, 0o755);
        mode(&root.join("install"), 0o755);
        mode(&root.join("tasks"), 0o700);
        mode(&root.join("waiting"), 0o700);
        let install = Self { root, _one: one };
        let named = |text: &str| {
            let text = text.replace("ROOT", &install.root.display().to_string());
            let text = text.replace("TASK", TASK).replace("GUEST", GUEST_HASH);
            text.replace("PROGRAM", PROGRAM)
        };
        fs::copy(HELPER, install.helper()).unwrap();
        mode(&install.helper(), 0o755);
        write(&install.bin("hyalos-source-osv"), &named(SOURCE), 0o755);
        write(&install.bin("task-kernel"), &named(KERNEL), 0o755);
        write(&install.path("guest.wasm"), "GUEST-MODULE", 0o644);
        write(&install.path("contract"), "CONTRACT", 0o644);
        write(&install.path("code"), "CODE", 0o644);
        write(&install.waiting().join("packages"), PACKAGES, 0o600);
        let (guest, contract, code) = (
            install.path("guest.wasm"),
            install.path("contract"),
            install.path("code"),
        );
        install.set_up(&format!(
            "guest {}\nfile {}\nfile {}\n",
            guest.display(),
            contract.display(),
            code.display()
        ));
        install
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn bin(&self, name: &str) -> PathBuf {
        self.root.join("install").join(name)
    }

    fn helper(&self) -> PathBuf {
        self.bin("hyalos-task-start")
    }

    fn setup_dir(&self) -> PathBuf {
        self.root.join("tasks")
    }

    fn setup_file(&self) -> PathBuf {
        self.setup_dir().join("advisories")
    }

    fn waiting(&self) -> PathBuf {
        self.root.join("waiting")
    }

    /// Writes the `advisories` setup file, mode 600.
    fn set_up(&self, text: &str) {
        write(&self.setup_file(), text, 0o600);
    }

    /// Runs the helper for the setup `name` in the setup directory `setup`: its exit code and what
    /// it printed.
    fn start_in(&self, setup: &Path, name: &str) -> (Option<i32>, String) {
        let packages = self.waiting().join("packages");
        let out = Command::new(self.helper())
            .arg(setup)
            .arg(name)
            .arg(packages)
            .arg(self.waiting())
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        (out.status.code(), String::from_utf8(out.stdout).unwrap())
    }

    fn start(&self, name: &str) -> (Option<i32>, String) {
        self.start_in(&self.setup_dir(), name)
    }

    /// Asserts the helper refused `code` with nothing started and nothing left in the waiting
    /// directory but the package list.
    fn refused_before_the_fetch(&self, got: (Option<i32>, String), code: &str) {
        assert_eq!(got, (Some(1), format!("{code}\n")));
        assert!(
            !self.path("source.log").exists(),
            "the connector never starts"
        );
        assert!(
            !self.path("kernel.log").exists(),
            "task-kernel never starts"
        );
        self.nothing_left();
    }

    fn nothing_left(&self) {
        assert!(
            !self.waiting().join("inputs").exists(),
            "no inputs file is left"
        );
        assert!(
            !self.waiting().join("guest").exists(),
            "no guest copy is left"
        );
    }

    fn accepted(&self, got: (Option<i32>, String)) {
        assert_eq!(got, (Some(0), format!("task {TASK}\nprogram {PROGRAM}\n")));
    }
}

#[test]
fn s_01_1_e1_four_packages_give_the_two_digest_lines() {
    let install = Install::new();
    install.accepted(install.start("advisories"));
    let waiting = install.waiting();
    let read = |name: &str| fs::read_to_string(waiting.join(name)).unwrap();
    assert_eq!(read("guest"), "GUEST-MODULE");
    assert_eq!(read("inputs"), FETCHED);
    assert_eq!(read("packages"), PACKAGES);
    let source = fs::read_to_string(install.path("source.log")).unwrap();
    let argv = format!(
        "argv {} {} {} {}",
        waiting.join("packages").display(),
        waiting.join("inputs").display(),
        install.path("contract").display(),
        install.path("code").display()
    );
    assert!(source.lines().any(|l| l == argv), "{source}");
    let mut env: Vec<&str> = source.lines().filter(|l| l.starts_with("env ")).collect();
    env.sort_unstable();
    assert_eq!(env, ["env HOME=/nonexistent", "env PATH=/usr/bin:/bin"]);
    let kernel = fs::read_to_string(install.path("kernel.log")).unwrap();
    let argv = format!(
        "argv task {} {}\n",
        waiting.join("guest").display(),
        waiting.join("inputs").display()
    );
    assert_eq!(kernel, argv);
}

#[test]
fn s_01_2_e1_nosuch_is_unknown() {
    let install = Install::new();
    install.refused_before_the_fetch(install.start("nosuch"), "os.task_unknown");
    let absent = install.path("no-tasks-here");
    let got = install.start_in(&absent, "advisories");
    install.refused_before_the_fetch(got, "os.task_unknown");
}

#[test]
fn s_01_5_e1_the_connectors_exit_codes_are_mapped() {
    for (how, code) in [
        ("fail", "os.fetch_failed"),
        ("empty", "os.fetch_empty"),
        ("other", "os.fetch_failed"),
        ("signal", "os.fetch_failed"),
    ] {
        let install = Install::new();
        write(&install.path("source"), how, 0o644);
        let got = install.start("advisories");
        assert_eq!(got, (Some(1), format!("{code}\n")), "{how}");
        assert!(
            install.path("source.log").exists(),
            "{how}: the connector ran"
        );
        assert!(
            !install.path("kernel.log").exists(),
            "{how}: task-kernel never starts"
        );
        install.nothing_left();
    }
}

#[test]
fn local_2_1_a_symbolic_link_is_unusable() {
    let install = Install::new();
    let text = fs::read_to_string(install.setup_file()).unwrap();
    write(&install.path("real-setup"), &text, 0o600);
    fs::remove_file(install.setup_file()).unwrap();
    symlink(install.path("real-setup"), install.setup_file()).unwrap();
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_mode_644_is_unusable() {
    let install = Install::new();
    mode(&install.setup_file(), 0o644);
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_an_unknown_key_is_unusable() {
    let install = Install::new();
    let text = fs::read_to_string(install.setup_file()).unwrap();
    install.set_up(&format!("{text}url {}\n", install.path("code").display()));
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_a_missing_guest_is_unusable() {
    let install = Install::new();
    fs::remove_file(install.path("guest.wasm")).unwrap();
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_a_bad_name_is_unknown() {
    let install = Install::new();
    // `../x` would name a well-formed setup file outside the setup directory.
    let text = fs::read_to_string(install.setup_file()).unwrap();
    write(&install.path("x"), &text, 0o600);
    let long = "a".repeat(33);
    for name in ["../x", "Advisories", long.as_str(), ""] {
        let got = install.start(name);
        install.refused_before_the_fetch(got, "os.task_unknown");
    }
}

#[test]
fn local_2_1_a_bad_line_is_unusable() {
    let install = Install::new();
    let (guest, code) = (install.path("guest.wasm"), install.path("code"));
    let (guest, code) = (guest.display(), code.display());
    let parent = format!(
        "{}/../{}",
        install.root.display(),
        install.root.file_name().unwrap().to_str().unwrap()
    );
    for text in [
        format!("guest {parent}/guest.wasm\nfile {code}\n"),
        format!("guest guest.wasm\nfile {code}\n"),
        format!("file {code}\nguest {guest}\n"),
    ] {
        install.set_up(&text);
        let got = install.start("advisories");
        install.refused_before_the_fetch(got, "os.task_unusable");
    }
}

#[test]
fn local_2_1_a_directory_is_unusable() {
    let install = Install::new();
    fs::remove_file(install.setup_file()).unwrap();
    fs::create_dir(install.setup_file()).unwrap();
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_a_group_writable_guest_is_unusable() {
    let install = Install::new();
    mode(&install.path("guest.wasm"), 0o664);
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_a_group_writable_whole_file_is_unusable() {
    let install = Install::new();
    mode(&install.path("code"), 0o664);
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_a_missing_whole_file_is_unusable() {
    let install = Install::new();
    fs::remove_file(install.path("code")).unwrap();
    install.refused_before_the_fetch(install.start("advisories"), "os.task_unusable");
}

#[test]
fn local_2_1_mode_400_is_accepted() {
    let install = Install::new();
    mode(&install.setup_file(), 0o400);
    install.accepted(install.start("advisories"));
}

#[test]
fn local_2_6_a_missing_source_osv_is_refused() {
    let install = Install::new();
    fs::remove_file(install.bin("hyalos-source-osv")).unwrap();
    install.refused_before_the_fetch(install.start("advisories"), "os.binary_missing");
}

#[test]
fn local_2_6_a_missing_task_kernel_is_refused() {
    let install = Install::new();
    fs::remove_file(install.bin("task-kernel")).unwrap();
    install.refused_before_the_fetch(install.start("advisories"), "os.binary_missing");
}

#[test]
fn local_2_6_a_group_writable_source_osv_is_refused() {
    let install = Install::new();
    mode(&install.bin("hyalos-source-osv"), 0o775);
    install.refused_before_the_fetch(install.start("advisories"), "os.install_unsafe");
}

#[test]
fn local_2_6_a_group_writable_task_kernel_is_refused() {
    let install = Install::new();
    mode(&install.bin("task-kernel"), 0o775);
    install.refused_before_the_fetch(install.start("advisories"), "os.install_unsafe");
}
