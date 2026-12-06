//! A release build's test switches (S-05.4 of `docs/plans/hyalos-kernel-core`). No environment
//! variable and no raw kernel image changes how a build without the `test-switches` feature
//! behaves: its `attacks` command is refused before it reads a kernel file, its runs print no
//! timings, and a raw, non-ELF kernel image is refused with `KernelFault`.
//!
//! CI runs this file without the feature, against the default binary. Built with the feature, each
//! test checks the other column of the slice's contract instead, so the same test shows that the
//! feature is the only difference. The KVM tests need KVM and Landlock; `HYALOS_REQUIRE_KVM` or
//! `HYALOS_REQUIRE_LANDLOCK` turns a host without them into a failure.

use std::{
    env, fs,
    io::{Read as _, Write as _},
    os::unix::fs::OpenOptionsExt as _,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// Whether this test binary, and so the `task-kernel` binary beside it, has the feature.
const SWITCHES: bool = cfg!(feature = "test-switches");

/// Whether this build can read the stand-in trust settings (ADR-0138).
const TRUST: bool = cfg!(feature = "test-trust");

/// The refusal a release build gives the `attacks` command.
const ATTACKS_REFUSED: &str =
    "refused: the attacks command needs a build with the test-switches feature\n";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn program() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_task-kernel"));
    command.env_clear().stdin(Stdio::null());
    command
}

/// The digest contract and then the issue fixture's lines, framed by the binary's own `frame`, once
/// per test binary, in the `hyalos.inputs/2` form every run reads (ADR-0138). Since `hyalos.abi/2`
/// is pinned `run` writes version 5, so record 0 is the contract the version 5 digest guest runs
/// under (Slice 11).
fn issues() -> PathBuf {
    static FRAMED: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    FRAMED
        .get_or_init(|| {
            let out = env::temp_dir().join(format!(
                "hyalos-release-switches-issues-{}.inputs",
                std::process::id()
            ));
            let framed = program()
                .arg("frame")
                .arg(&out)
                .arg(root().join("tasks/digest/contract"))
                .arg("--lines")
                .arg(root().join("evidence/fixtures/issues.tsv"))
                .output()
                .unwrap();
            assert!(framed.status.success(), "frame --lines failed");
            out
        })
        .clone()
}

/// A directory of this test's own, removed when it is dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let dir = env::temp_dir().join(format!(
            "hyalos-release-switches-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Whether this host can run a confined KVM run, asked of the binary itself
/// (`machine-runner --check`: KVM, Landlock and the seccomp filter). `false` when this host reports
/// the test as skipped; with either variable set, a host that cannot fails instead.
fn machine_gate(test: &str) -> bool {
    let status = program()
        .args(["machine-runner", "--check"])
        .status()
        .unwrap();
    if status.success() {
        return true;
    }
    let required = env::var_os("HYALOS_REQUIRE_KVM").is_some()
        || env::var_os("HYALOS_REQUIRE_LANDLOCK").is_some();
    assert!(
        !required,
        "{test}: a KVM test is required here and this host cannot run a confined machine"
    );
    eprintln!("skipped: {test} needs KVM and Landlock");
    false
}

/// The kernel image, built from this tree as the monitor's own tests build it.
fn built_kernel(test: &str) -> Vec<u8> {
    let dir = root().join("kernel-image");
    let target = "target";
    let mut build = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    build
        .current_dir(&dir)
        .args(["build", "--release", "--locked", "--target-dir", target]);
    for (name, _) in env::vars_os() {
        if name.to_str().is_some_and(|n| {
            n.starts_with("CARGO") && n != "CARGO_HOME" || n == "RUSTFLAGS" || n == "RUSTC"
        }) {
            build.env_remove(name);
        }
    }
    assert!(
        build.output().unwrap().status.success(),
        "{test}: the kernel image did not build"
    );
    fs::read(
        dir.join(target)
            .join("x86_64-unknown-none/release/hyalos-kernel"),
    )
    .unwrap()
}

/// `task-kernel run` of the committed version 5 guest on the fixtures, on the kernel image at
/// `kernel`.
fn run(kernel: &Path, out: &Path, switches: &[(&str, &str)]) -> Output {
    program()
        .arg("run")
        .arg(root().join("guest/digest-v5.wasm"))
        .arg(issues())
        .arg(out)
        .env("HYALOS_KERNEL", kernel)
        .envs(switches.iter().copied())
        .output()
        .unwrap()
}

/// A named pipe. Opening one to read blocks until something opens it to write, so a program that
/// tries to read it never ends on its own.
fn fifo(at: &Path) {
    assert!(Command::new("mkfifo").arg(at).status().unwrap().success());
}

/// Opens `fifo` to write on a thread of its own, which reports once a reader has opened it.
fn watch(fifo: &Path) -> mpsc::Receiver<()> {
    let (opened, said) = mpsc::channel();
    let fifo = fifo.to_path_buf();
    thread::spawn(move || {
        if fs::OpenOptions::new().write(true).open(fifo).is_ok() {
            let _ = opened.send(());
        }
    });
    said
}

/// Waits up to `limit` for `child` to end.
fn ended(child: &mut Child, limit: Duration) -> Option<Output> {
    let start = Instant::now();
    while start.elapsed() < limit {
        if child.try_wait().unwrap().is_some() {
            return Some(child_output(child));
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}

/// Runs `command` to its end. A program the test has just copied or written can be busy for a
/// moment (`ETXTBSY`): another test's child, forked but not yet past `exec`, still holds the
/// descriptor that wrote it. So a start refused as busy is tried again, briefly.
fn output_retrying(command: &mut Command) -> Output {
    for _ in 0..100 {
        match command.output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                thread::sleep(Duration::from_millis(20))
            }
            other => return other.unwrap(),
        }
    }
    panic!("the copied program stayed busy");
}

fn child_output(child: &mut Child) -> Output {
    let status = child.wait().unwrap();
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    if let Some(mut out) = child.stdout.take() {
        out.read_to_end(&mut stdout).unwrap();
    }
    if let Some(mut err) = child.stderr.take() {
        err.read_to_end(&mut stderr).unwrap();
    }
    Output {
        status,
        stdout,
        stderr,
    }
}

/// S-05.4.e1: with `HYALOS_SELFTEST_KERNEL` set, or `HYALOS_KERNEL`, a release build's `attacks`
/// command exits non-zero, naming the feature, and never opens the file. Each is a named pipe the
/// test watches: a program that opens one to read is seen, and could not end without a writer.
#[test]
fn core_s_05_4_e1_attacks_reads_no_kernel_file() {
    let scratch = Scratch::new("attacks");
    for variable in ["HYALOS_SELFTEST_KERNEL", "HYALOS_KERNEL"] {
        let pipe = scratch.0.join(variable);
        fifo(&pipe);
        let opened = watch(&pipe);
        let mut child = program()
            .arg("attacks")
            .arg(root().join("guest/digest.wasm"))
            .arg(issues())
            .env(variable, &pipe)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        if SWITCHES {
            // With the feature, the command reads the kernel file it names.
            let read = opened.recv_timeout(Duration::from_secs(120));
            let _ = child.kill();
            let _ = child.wait();
            assert!(
                read.is_ok(),
                "{variable}: a test build's attacks command did not read the file"
            );
        } else {
            let output = ended(&mut child, Duration::from_secs(30));
            if output.is_none() {
                let _ = child.kill();
            }
            let output = output.expect("a release build's attacks command did not end");
            assert_eq!(output.status.code(), Some(1), "{variable}");
            assert_eq!(output.stderr, ATTACKS_REFUSED.as_bytes(), "{variable}");
            assert!(output.stdout.is_empty(), "{variable}");
            assert!(
                opened.try_recv().is_err(),
                "{variable}: the file was opened"
            );
            // Release the watching thread.
            let _ = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK)
                .open(&pipe);
        }
    }
}

/// S-05.4.e2: a raw, non-ELF kernel image is refused with `KernelFault` when a run starts. The
/// image writes to a port that is not the kernel's, which a build with the feature loads and ends
/// in `BadHypercall`. The real kernel image, as a control, runs.
#[test]
fn core_s_05_4_e2_a_raw_kernel_image_is_refused() {
    if !machine_gate("core_s_05_4_e2") {
        return;
    }
    let scratch = Scratch::new("raw");
    let kernel = scratch.0.join("kernel");
    fs::write(&kernel, built_kernel("core_s_05_4_e2")).unwrap();
    let control = run(&kernel, &scratch.0.join("control.json"), &[]);
    assert!(
        control.status.success(),
        "the real kernel image did not run"
    );

    let raw = scratch.0.join("raw");
    // `mov dx, 0x80; out dx, eax`: no ELF header, so raw machine code.
    fs::File::create(&raw)
        .unwrap()
        .write_all(&[0x66, 0xba, 0x80, 0x00, 0xef])
        .unwrap();
    let output = run(&raw, &scratch.0.join("raw.json"), &[]);
    assert_eq!(output.status.code(), Some(1));
    let want: &[u8] = if SWITCHES {
        b"refused: BadHypercall\n"
    } else {
        b"refused: KernelFault\n"
    };
    assert_eq!(output.stderr, want);
    assert!(output.stdout.is_empty());
    assert!(!scratch.0.join("raw.json").exists());
}

/// S-05.4: `HYALOS_TRACE` and `HYALOS_HUGE` change nothing a release build does: a run with both
/// set prints and writes exactly what a run without them does, and no timing line. With the
/// feature, the trace switch prints its timings.
#[test]
fn core_s_05_4_trace_and_huge_change_nothing() {
    if !machine_gate("core_s_05_4 trace") {
        return;
    }
    let scratch = Scratch::new("trace");
    let kernel = scratch.0.join("kernel");
    fs::write(&kernel, built_kernel("core_s_05_4 trace")).unwrap();
    let plain = run(&kernel, &scratch.0.join("plain.json"), &[]);
    let switched = run(
        &kernel,
        &scratch.0.join("switched.json"),
        &[("HYALOS_TRACE", "1"), ("HYALOS_HUGE", "1")],
    );
    assert!(plain.status.success() && switched.status.success());
    assert_eq!(plain.stdout, switched.stdout);
    assert_eq!(
        fs::read(scratch.0.join("plain.json")).unwrap(),
        fs::read(scratch.0.join("switched.json")).unwrap()
    );
    assert!(plain.stderr.is_empty());
    if SWITCHES {
        assert!(
            switched.stderr.starts_with(b"trace ms: memory+load "),
            "a test build printed no timings"
        );
    } else {
        assert!(
            switched.stderr.is_empty(),
            "a release build printed something under the switches"
        );
    }
}

/// S-05.4: the monitor names its test-only environment variables in one file, `switches.rs`, which
/// is compiled only with the feature. Its tests name them only in code compiled with it too.
#[test]
fn core_s_05_4_every_switch_is_named_only_in_code_built_with_the_feature() {
    let names = ["HYALOS_SELFTEST_KERNEL", "HYALOS_TRACE", "HYALOS_HUGE"];
    let src = root().join("monitor/src");
    let main = fs::read_to_string(src.join("main.rs")).unwrap();
    assert!(main.contains("\n#[cfg(feature = \"test-switches\")]\nmod switches;\n"));
    let switches = fs::read_to_string(src.join("switches.rs")).unwrap();
    for name in names {
        assert!(
            switches.contains(&format!("(\"{name}\")")),
            "switches.rs does not read {name}"
        );
    }
    let mut files: Vec<PathBuf> = fs::read_dir(&src)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    files.sort();
    for file in files {
        let label = file.file_name().unwrap().to_string_lossy().into_owned();
        if label == "switches.rs" {
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        for name in names {
            for (at, _) in text.match_indices(name) {
                // A test may name one only inside a test compiled with the feature.
                let before = &text[..at];
                let item = before
                    .rfind("\n#[test]\n")
                    .unwrap_or_else(|| panic!("{label} names {name} outside a test"));
                assert!(label.ends_with("_tests.rs"), "{label} names {name}");
                assert!(
                    before[..item].ends_with("\n#[cfg(feature = \"test-switches\")]"),
                    "{label} names {name} in a test built without the feature"
                );
            }
        }
    }
}

/// CI's `hyalos-os` job runs this file without the feature, against the default binary, with KVM
/// and Landlock required, after the workspace's tests with the feature.
#[test]
fn core_s_05_4_ci_runs_this_file_without_the_feature() {
    let ci = fs::read_to_string(root().join("../.github/workflows/ci.yml")).unwrap();
    let job = ci
        .split("\n  hyalos-os:\n")
        .nth(1)
        .unwrap()
        .split("\n\n  #")
        .next()
        .unwrap();
    let with = job
        .find("--features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches")
        .expect("the workspace's tests run with the feature");
    let step = "run: cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches\n";
    let without = job.find(step).expect("the release_switches step");
    assert!(with < without);
    let env = &job[without + step.len()..];
    let env = &env[..env.find("\n      - ").unwrap_or(env.len())];
    assert!(
        env.contains("HYALOS_REQUIRE_KVM: \"1\"") && env.contains("HYALOS_REQUIRE_LANDLOCK: \"1\"")
    );
}

/// The five files the spike's commands read, before its rig was removed: the committed guest, the
/// draft contract, an SDK, a script and the issue fixture.
fn spike_files(scratch: &Scratch) -> Vec<PathBuf> {
    let file = |name: &str, bytes: &[u8]| {
        let path = scratch.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    };
    vec![
        root().join("guest/digest.wasm"),
        file("contract", br#"{"asks":[0],"may_touch":[0]}"#),
        file("sdk.py", b"def _nothing():\n    pass\n"),
        file("script.py", b"from hyalos import task\n"),
        root().join("evidence/fixtures/issues.tsv"),
    ]
}

/// S-01.4: no build has a `spike-run` or `spike-task` command, and `HYALOS_SPIKE_PROFILE` changes
/// nothing `run` does (ADR-0138).
#[test]
fn python_s_01_4_a_default_build_has_no_spike_command_and_ignores_its_variable() {
    let scratch = Scratch::new("spike-commands");
    let files = spike_files(&scratch);
    let usage = "refused: usage: run|replay|task|attacks|bench|probe-host ...\n";
    let record = scratch.0.join("spike.json");
    for (command, out) in [("spike-task", None), ("spike-run", Some(&record))] {
        let output = program()
            .arg(command)
            .args(&files)
            .args(out)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{command}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), usage);
        assert!(output.stdout.is_empty());
    }
    assert!(!record.exists());
    let run = |out: &str, variable: Option<&str>| {
        let mut command = program();
        command
            .arg("run")
            .arg(root().join("guest/digest-v5.wasm"))
            .arg(issues())
            .arg(scratch.0.join(out));
        if let Some(name) = variable {
            command.env("HYALOS_SPIKE_PROFILE", name);
        }
        let output = command.output().unwrap();
        assert!(output.status.success());
        (output.stdout, fs::read(scratch.0.join(out)).unwrap())
    };
    let plain = run("plain.json", None);
    assert_eq!(plain, run("spike.json", Some("hyalos.spike/1")));
    assert!(String::from_utf8_lossy(&plain.1).contains("\"profile\": \"hyalos.profile/2\""));
}

/// S-02.7.e2 (`docs/plans/hyalos-kernel-capsules`, Slice 11): after `hyalos.abi/2` is pinned, a
/// build without `test-trust` reads a version 5 record as a test-trust build does: the same two
/// columns, now the same in both. It calls `hyalos-audit` directly, since `task-kernel` exits 1 for
/// every failure.
#[test]
fn capsules_s_02_7_e2_a_default_build_reads_a_version_5_record() {
    let record = fs::read(root().join("audit/tests/v5/digest.record")).unwrap();
    let read = hyalos_audit::read_transcript(&record);
    let t = read.unwrap_or_else(|e| panic!("trust {TRUST}: {e}"));
    assert_eq!(t.version, 5);
    assert_eq!(t.abi.as_deref(), Some(hyalos_audit::ABI_2));
}

/// 7.6 of `docs/plans/hyalos-kernel-connectors` (design §2.16 A4, A19): the monitor copied alone
/// into a directory of its own refuses a run granting kind `0`, whatever the environment names, as
/// a tool that fails the mode rule beside it is refused: no variable, setting or `PATH` chooses
/// the program that receives a credential, in this build or any other. The bindings, the token's
/// file and every stand-in tool are made up here, and the stand-ins note any start. The run's
/// `ledger` is taken by a file, so a run that got past the refusal could open no chain.
#[test]
fn connectors_7_6_monitor_a_monitor_alone_refuses_a_run_granting_kind_0() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("connectors-7-6");
    let mode = |path: &Path, mode: u32| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap()
    };
    let (alone, config, elsewhere, run) = (
        scratch.0.join("alone"),
        scratch.0.join("home/.config/hyalos-spike"),
        scratch.0.join("elsewhere"),
        scratch.0.join("run"),
    );
    for dir in [&alone, &config, &elsewhere, &run] {
        fs::create_dir_all(dir).unwrap();
        mode(dir, 0o755);
    }
    mode(&config, 0o700);
    let monitor = alone.join("task-kernel");
    fs::copy(env!("CARGO_BIN_EXE_task-kernel"), &monitor).unwrap();
    mode(&monitor, 0o755);
    let token = config.join("github.token");
    fs::write(&token, "made-up\n").unwrap();
    mode(&token, 0o600);
    let bindings = config.join("bindings");
    fs::write(&bindings, format!("0 owner/repo#7 {}\n", token.display())).unwrap();
    mode(&bindings, 0o600);
    let started = scratch.0.join("started");
    for name in ["hyalos-effect-github", "gh", "tool"] {
        let tool = elsewhere.join(name);
        fs::write(
            &tool,
            format!("#!/bin/sh\necho started >> '{}'\n", started.display()),
        )
        .unwrap();
        mode(&tool, 0o755);
    }
    let named = elsewhere.join("hyalos-effect-github");
    fs::write(run.join("ledger"), b"").unwrap();
    let live = || {
        let mut command = Command::new(&monitor);
        command
            .env_clear()
            .stdin(Stdio::null())
            .arg("live")
            .arg(root().join("guest/digest-v5.wasm"))
            .arg(issues())
            .arg(run.join("record.json"))
            .arg("0")
            .current_dir(&run)
            .env("HOME", scratch.0.join("home"))
            .env("HYALOS_KERNEL", root().join("guest/digest.wasm"))
            .env("PATH", &elsewhere)
            .env("HYALOS_EFFECT_TOOL", &named)
            .env("HYALOS_EFFECT_GITHUB", &named)
            .env("HYALOS_EFFECT_DIR", &elsewhere)
            .env("HYALOS_TOOL_DIR", &elsewhere)
            .env("HYALOS_TEST_EFFECT_DIR", &elsewhere)
            .env("HYALOS_TEST_TOOLS", &elsewhere)
            .env("HYALOS_CONNECT", &elsewhere);
        output_retrying(&mut command)
    };
    let refused = "refused: effect kind 0's tool is not installed beside the monitor\n";
    let output = live();
    assert_eq!(String::from_utf8_lossy(&output.stderr), refused);
    assert!(output.stdout.is_empty());
    // A tool beside it that another user may write is refused with the same message.
    let beside = alone.join("hyalos-effect-github");
    fs::copy(&named, &beside).unwrap();
    mode(&beside, 0o777);
    let output = live();
    assert_eq!(String::from_utf8_lossy(&output.stderr), refused);
    assert!(!started.exists(), "a stand-in tool was started");
    assert_eq!(
        fs::read_dir(&run).unwrap().count(),
        1,
        "the run wrote a file beside its ledger's"
    );
}

/// #619: a `live` run is non-dumpable from its start whatever `HYALOS_TEST_KEEP_DUMPABLE` says,
/// unless built with the feature. An engine-started stub run, which grants no effect, reaches a
/// stand-in `openssl` that lists the monitor's descriptors through `/proc/$PPID/fd`: a default
/// build lets it list nothing, and a build with the feature, told to stay dumpable, lets it.
#[test]
fn issue_619_a_default_build_ignores_the_keep_dumpable_switch() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("issue-619");
    let (bin, ledger, run) = (
        scratch.0.join("bin"),
        scratch.0.join("ledger"),
        scratch.0.join("run"),
    );
    for dir in [&bin, &ledger.join("ledger"), &run] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(ledger.join("ledger-key.pem"), b"not a key").unwrap();
    let (pid, fds) = (scratch.0.join("pid"), scratch.0.join("fds"));
    let openssl = bin.join("openssl");
    fs::write(
        &openssl,
        format!(
            "#!/bin/sh\necho $PPID > '{}'\nls /proc/$PPID/fd > '{}' 2> /dev/null\nexit 1\n",
            pid.display(),
            fds.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&openssl, fs::Permissions::from_mode(0o755)).unwrap();
    let mut command = program();
    command
        .arg("live")
        .arg(root().join("guest/digest-v5.wasm"))
        .arg(issues())
        .arg(run.join("record.json"))
        .args(["stub", "1"])
        .current_dir(&run)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .env("HYALOS_LEDGER_DIR", &ledger)
        .env("HYALOS_TEST_KEEP_DUMPABLE", "1");
    let output = output_retrying(&mut command);
    assert_eq!(output.status.code(), Some(1));
    assert!(pid.exists(), "the stand-in openssl did not run");
    let listed = fs::read_to_string(&fds).unwrap_or_default();
    assert_eq!(
        !listed.is_empty(),
        SWITCHES,
        "listed the monitor's descriptors: {}",
        !listed.is_empty()
    );
}
