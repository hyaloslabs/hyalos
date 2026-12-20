//! The stub install directory every `os_*` test shares (`docs/plans/hyalos-kernel-engine`, plan.md,
//! "The stub install directory"; design.md §6). A temporary `<config>` holding a C6 settings file,
//! and an install directory whose `task-kernel` is a shell script that answers `ledger-init` and
//! `ledger-public` as C19 says, and records how it was started: its `$0`, its arguments and the
//! environment it was given, read from `/proc/<pid>/environ`. Later slices add to it.
//!
//! Slice 6 adds what `hyalos os run` needs: [`Machine::ready`] writes the engine's key, the ledger
//! key, a stub `attest`, a kernel image, a KVM stand-in and a guest and inputs file. The stub's
//! `task` prints the fact lines in `<root>/facts` ([`Machine::facts`]), and its `live` records its
//! working directory and process group too, then does what `<root>/live` says ([`Machine::live`]):
//! write the fixed record [`STUB_RECORD`] or not, exit 0 or 1, or kill itself. The fixture signs
//! with a throwaway operator key it makes from a seed, never `operator.key`.
//!
//! Slice 7 adds the scenarios a step must be stopped in. `sleep` and `quick` make the stub lead a
//! session of its own with `setsid`, as the monitor does (C9), start a runner stand-in in its own
//! process group and a tool's grandchild in a group of its own (with `perl`'s `setpgrp`, which no
//! terminal is needed for), write the record and `<root>/started`, then sleep (`sleep`) or exit 0
//! (`quick`). The stub writes the pids to `<root>/session`, `<root>/runner` and `<root>/tool`.
//! `still` sleeps 5 seconds, writes the record and exits 0. [`Reaper`] kills whatever a test left,
//! even when the test fails.
//!
//! Slice 8 adds v1's store: [`Machine::store_credentials`] writes `<config>/hyalos-os/bindings`,
//! a made-up credential for each effect kind, `model.key` and `transport.key`. The stub's `live`
//! also records its `/proc/<pid>/cmdline`, `ls -l` of its descriptors, and for each descriptor a
//! `HYALOS_*_FD` variable names, the file it is open on, its `pos:` from `/proc/<pid>/fdinfo` and
//! the SHA-256 of its contents, read through a second open; `effect` writes an effect body to the
//! run directory. The stub `attest` answers `pinned`: it records its start, its descriptors, the
//! `pos:` of its standard input and that input's SHA-256, then exits as `<root>/pinned` says (0 by
//! default). With `<root>/quiet` neither stub reads any descriptor's contents. The tests of one file
//! run one at a time, from the first machine each makes (8.2), so the descriptors one test's run
//! hands its monitor can reach no other test's stub.
//!
//! Slice 9 adds the source connector `hyalos os fetch` starts: [`Machine::fetch_ready`] writes a stub
//! `hyalos-source-osv` to the install directory, and a package list, a contract and a code file. The
//! stub lists its shell's descriptors first, then records its `$0`, its arguments and its
//! environment, and its pid in `<root>/source.pid`; then it does what `<root>/source` says
//! ([`Machine::source`]): `hang`, `fail` (exit 1), `empty` (exit 2), `other` (exit 7) or `signal`,
//! or by default writes [`FETCHED`] to its second argument and exits 0.
//!
//! The stub needs `/bin/sh` and `/proc`, and Slice 7's scenarios `setsid` and `perl`. Without them
//! [`Machine::new`] fails.

#![allow(dead_code)]

use std::cell::RefCell;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use hyalos::clock::SystemClock;
use hyalos::interrupt::Interrupt;
use hyalos::run_cmd::os::{Stop, WAIT};
use hyalos_engine::{Decider, Engine};
use hyalos_log::{Log, LogKey};
use hyalos_types::{Clock, Event, OperatorKey, ReasonCode};
use rustix::process::{Pid, Signal, kill_process};

pub type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// The notary's address and public keys in their C6 forms. Not secrets, and not real keys.
pub const NOTARY_ADDRESS: &str = "127.0.0.1:7047";
pub const NOTARY_TRANSPORT_PUBLIC: &str =
    "3059301306072a8648ce3d020106082a8648ce3d030107034200041111";
pub const NOTARY_SIGNER_PUBLIC: &str =
    "03812ad6558ac73163a3c210af7c065b508bb6a589f17c18da9f3a8b0504b2d1e1";

/// What the stub's `ledger-public` prints.
pub const STUB_PUBLIC: &str = "-----BEGIN PUBLIC KEY-----\nSTUB-PUBLIC\n-----END PUBLIC KEY-----\n";

/// The seed of the engine's key on a machine made [`Machine::ready`].
pub const SEED: [u8; 32] = [21; 32];
/// The hyalOS task identity, program digest and guest hash the stub's `task` prints by default.
pub const TASK: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const PROGRAM: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub const GUEST: &str = "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";
/// The customer's authorisation identifier. Not a secret.
pub const AUTHORISATION: &str = "abababababababababababababababababababababababababababababababab";
/// What the stub's `live` writes as the record, and its SHA-256 from
/// `printf 'STUB-RECORD\n' | sha256sum`.
pub const STUB_RECORD: &str = "STUB-RECORD\n";
pub const STUB_RECORD_SHA256: &str =
    "54e3a2a12ebd352e3e8bbd79351527b6302c1c15b437f02cd955d7fbc3d77852";
/// What the stub's `live` prints on standard error when it refuses. It must never reach the log.
pub const STUB_REFUSAL: &str = "STUB-REFUSAL-TEXT";
/// A string the inputs file holds. It must never reach the log.
pub const CANARY: &str = "CANARY-7f3a";
/// The made-up credentials in v1's store (Slice 8). Kind 1's is a Discord webhook URL, as the
/// advisory-triage job's is. None of them may reach a process's environment, an argument or the log.
pub const TOKEN_KIND0: &str = "TOKEN-KIND0-stub-4f1d2c";
pub const TOKEN_KIND1: &str = "https://discord.example/api/webhooks/1/TOKEN-KIND1-stub-8a3e";
pub const TRANSPORT_KEY: &str = "TOKEN-TRANSPORT-stub-6b0c";
/// Kind 0's destination in the bindings; kind 1's is `discord`.
pub const DESTINATION_KIND0: &str = "stub-owner/stub-repo#4242";
/// What the stub's `effect` scenario writes as the effect body. It must never reach the log.
pub const EFFECT_BODY: &str = "STUB-EFFECT-BODY-9d1c";

/// The operator's permit for hyalOS programs and every effect kind.
pub const PERMIT_PROGRAMS: &str =
    r#"permit (principal, action == Action::"run_program", resource);"#;

/// The stub `task-kernel`. `ROOT` is replaced with the machine's root. A `scenario` file in the root
/// makes it hang, fail, kill itself or print something that is not a key, before it does anything.
const TASK_KERNEL: &str = r#"#!/bin/sh
{ printf 'argv0 %s\n' "$0"; printf 'argv %s\n' "$*"; tr '\0' '\n' < /proc/$$/environ | sed 's/^/env /'; } >> 'ROOT/task-kernel.log'
case "$(cat 'ROOT/scenario' 2>/dev/null)" in
  hang) exec sleep 30 ;;
  fail) exit 3 ;;
  signal) kill -9 $$ ;;
  junk) echo 'not a key'; exit 0 ;;
esac
dir=$2
case "$1" in
  ledger-init)
    if [ -n "$(ls -A "$dir" 2>/dev/null)" ]; then exit 1; fi
    mkdir -p "$dir/ledger" || exit 2
    (umask 077; echo STUB-LEDGER-KEY > "$dir/ledger-key.pem") || exit 2
    ;;
  ledger-public)
    [ -f "$dir/ledger-key.pem" ] || exit 1
    printf '%s\n' '-----BEGIN PUBLIC KEY-----' 'STUB-PUBLIC' '-----END PUBLIC KEY-----'
    ;;
  task) while [ -e 'ROOT/hold-task' ]; do sleep 0.05; done; cat 'ROOT/facts' ;;
  live)
    {
      printf 'cwd %s\n' "$(readlink /proc/$$/cwd)"; printf 'pgrp %s\n' "$(cut -d' ' -f5 /proc/$$/stat)"
      printf 'cmdline %s\n' "$(tr '\0' ' ' < /proc/$$/cmdline)"
      for v in HYALOS_BINDINGS_FD HYALOS_EFFECT_FD HYALOS_MODEL_FD HYALOS_TRANSPORT_FD; do
        eval "n=\${$v:-}"
        [ -n "$n" ] || continue
        sum=-
        [ -e 'ROOT/quiet' ] || sum=$(sha256sum < "/proc/$$/fd/$n" | cut -d' ' -f1)
        printf 'fd %s %s %s %s\n' "$v" "$(sed -n 's/^pos:[[:space:]]*//p' "/proc/$$/fdinfo/$n")" "$sum" "$(readlink "/proc/$$/fd/$n")"
      done
      ls -l /proc/$$/fd | sed 's/^/lsfd /'
    } >> 'ROOT/task-kernel.log'
    case "$(cat 'ROOT/live' 2>/dev/null)" in
      ok) printf 'STUB-RECORD\n' > "$4" ;;
      bare) ;;
      fail) echo 'refused: STUB-REFUSAL-TEXT' >&2; exit 1 ;;
      fail-record) printf 'STUB-RECORD\n' > "$4"; echo 'refused: STUB-REFUSAL-TEXT' >&2; exit 1 ;;
      signal) kill -9 $$ ;;
      fifo) mkfifo "$4" ;;
      dir) mkdir "$4" ;;
      link) ln -s "$3" "$4" ;;
      sleep|quick) exec setsid "$0" session "$@" ;;
      still) sleep 5; printf 'STUB-RECORD\n' > "$4" ;;
      effect) printf 'STUB-RECORD\n' > "$4"; printf 'STUB-EFFECT-BODY-9d1c\n' > "$(dirname "$4")/effect-body" ;;
      *) exit 9 ;;
    esac
    ;;
  session)
    echo $$ > 'ROOT/session'
    sleep 30 >/dev/null 2>&1 &
    echo $! > 'ROOT/runner'
    perl -e 'setpgrp(0, 0); exec "sleep", "30"' >/dev/null 2>&1 &
    echo $! > 'ROOT/tool'
    printf 'STUB-RECORD\n' > "$5"
    touch 'ROOT/started'
    [ "$(cat 'ROOT/live')" = quick ] && exit 0
    exec sleep 30
    ;;
  *) exit 2 ;;
esac
"#;

/// The stub `attest`: `pinned` records its start and its standard input, then exits as
/// `<root>/pinned` says.
const ATTEST: &str = r#"#!/bin/sh
{
  printf 'argv0 %s\n' "$0"; printf 'argv %s\n' "$*"; printf 'cmdline %s\n' "$(tr '\0' ' ' < /proc/$$/cmdline)"
  tr '\0' '\n' < /proc/$$/environ | sed 's/^/env /'
  printf 'pos %s\n' "$(sed -n 's/^pos:[[:space:]]*//p' /proc/$$/fdinfo/0)"
  ls -l /proc/$$/fd | sed 's/^/lsfd /'
  [ -e 'ROOT/quiet' ] || printf 'stdin %s\n' "$(sha256sum | cut -d' ' -f1)"
} >> 'ROOT/attest.log'
exit "$(cat 'ROOT/pinned' 2>/dev/null || echo 0)"
"#;

/// The tests of one file run one at a time (8.2): the first machine a test's thread makes takes this
/// lock, and the thread holds it until it ends.
static SERIAL: Mutex<()> = Mutex::new(());

thread_local! {
    static HELD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

/// Takes [`SERIAL`] for this test's thread, unless it holds it already.
fn serial() {
    HELD.with(|held| {
        let mut held = held.borrow_mut();
        if held.is_none() {
            *held = Some(SERIAL.lock().unwrap_or_else(PoisonError::into_inner));
        }
    });
}

/// A temporary machine: `<root>/config` (v1's config directory), `<root>/data`, and the install
/// directory `<root>/install` holding the stub `task-kernel`.
pub struct Machine {
    pub root: PathBuf,
}

impl Machine {
    /// The machine at `root`, as another process of the same test made it.
    pub fn at(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn new(name: &str) -> Res<Self> {
        serial();
        for needed in [
            "/bin/sh",
            "/proc/self/environ",
            "/usr/bin/setsid",
            "/usr/bin/perl",
        ] {
            if !Path::new(needed).exists() {
                return Err(format!("the stub install directory needs {needed}").into());
            }
        }
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("os-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        let machine = Self { root };
        for (dir, mode) in [("config", 0o700), ("data", 0o700), ("install", 0o755)] {
            let dir = machine.root.join(dir);
            std::fs::create_dir_all(&dir)?;
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode))?;
        }
        std::fs::create_dir_all(machine.config().join("hyalos-os"))?;
        machine.write_settings(&machine.settings())?;
        machine.stub(&machine.task_kernel(), TASK_KERNEL)?;
        Ok(machine)
    }

    pub fn config(&self) -> PathBuf {
        self.root.join("config")
    }

    pub fn data(&self) -> PathBuf {
        self.root.join("data")
    }

    pub fn install(&self) -> PathBuf {
        self.root.join("install")
    }

    pub fn task_kernel(&self) -> PathBuf {
        self.install().join("task-kernel")
    }

    /// `<config>/hyalos-ledger` (C7).
    pub fn ledger(&self) -> PathBuf {
        self.config().join("hyalos-ledger")
    }

    /// A settings file with the four keys, naming this machine's install directory.
    pub fn settings(&self) -> String {
        format!(
            "install = {}\nnotary_address = {NOTARY_ADDRESS}\nnotary_transport_public = {NOTARY_TRANSPORT_PUBLIC}\nnotary_signer_public = {NOTARY_SIGNER_PUBLIC}\n",
            self.install().display()
        )
    }

    pub fn write_settings(&self, text: &str) -> Res {
        std::fs::write(self.config().join("hyalos-os/settings"), text)?;
        Ok(())
    }

    /// Writes an executable script at `path`, with `ROOT` replaced by this machine's root.
    pub fn stub(&self, path: &Path, script: &str) -> Res {
        let script = script.replace("ROOT", &self.root.display().to_string());
        std::fs::write(path, script)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    /// Makes the stub hang, fail, kill itself or print junk (see [`TASK_KERNEL`]).
    pub fn scenario(&self, scenario: &str) -> Res {
        std::fs::write(self.root.join("scenario"), scenario)?;
        Ok(())
    }

    /// Everything the stub recorded, one block per start; empty when it never started.
    pub fn stub_log(&self) -> String {
        std::fs::read_to_string(self.root.join("task-kernel.log")).unwrap_or_default()
    }

    /// What the stub records for one start with the environment `PATH=/usr/bin:/bin` alone.
    pub fn started(&self, verb: &str) -> String {
        format!(
            "argv0 {}\nargv {verb} {}\nenv PATH=/usr/bin:/bin\n",
            self.task_kernel().display(),
            self.ledger().display()
        )
    }

    /// The engine's environment as a `paths::Env`: this machine's config and data directories.
    pub fn env(&self) -> impl Fn(&str) -> Option<String> + '_ {
        move |name: &str| match name {
            "HYALOS_CONFIG_DIR" => Some(self.config().display().to_string()),
            "HYALOS_DATA_DIR" => Some(self.data().display().to_string()),
            _ => None,
        }
    }

    /// The `hyalos` binary as the operator runs it, against this machine's directories.
    pub fn hyalos(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_hyalos"));
        command
            .args(args)
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("HOME")
            .env_remove("HYALOS_AGENT_CREDENTIAL")
            .env("HYALOS_DATA_DIR", self.data())
            .env("HYALOS_CONFIG_DIR", self.config());
        command
    }

    pub fn run(&self, args: &[&str]) -> Res<Output> {
        Ok(self.hyalos(args).output()?)
    }

    /// An operator's decision, `args` with `--passphrase-stdin` and a throwaway passphrase on
    /// stdin, as the operator runs one in their own terminal (ADR-0070).
    pub fn decision(&self, args: &[&str]) -> Res<Output> {
        let mut child = self
            .hyalos(args)
            .arg("--passphrase-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            writeln!(stdin, "a throwaway passphrase for this test")?;
        }
        Ok(child.wait_with_output()?)
    }
}

/// Slice 6: what `hyalos os run` needs on this machine.
impl Machine {
    /// Makes the machine ready to run: the engine's key pair as `hyalos init` leaves it, the ledger
    /// key as `hyalos os ledger init` leaves it, a stub `attest`, a kernel image, a KVM stand-in, a
    /// guest and an inputs file holding [`CANARY`], the facts `task` prints (no effect kind, no
    /// question) and a `live` that writes the record and exits 0.
    pub fn ready(&self) -> Res {
        let config = self.config();
        let hex: String = SEED.iter().map(|b| format!("{b:02x}")).collect();
        private(
            &config.join("engine.key"),
            &format!("hyalos-engine-key-v1:{hex}\n"),
        )?;
        let public = config.join("engine.pub");
        let public_hex = LogKey::from_seed(SEED).public().to_hex();
        std::fs::write(&public, format!("{public_hex}\n"))?;
        std::fs::set_permissions(&public, std::fs::Permissions::from_mode(0o444))?;
        std::fs::create_dir_all(self.ledger().join("ledger"))?;
        std::fs::set_permissions(self.ledger(), std::fs::Permissions::from_mode(0o700))?;
        private(&self.ledger().join("ledger-key.pem"), "STUB-LEDGER-KEY\n")?;
        self.stub(&self.install().join("attest"), ATTEST)?;
        let kernel = self.install().join("hyalos-kernel");
        std::fs::write(&kernel, "STUB-KERNEL\n")?;
        std::fs::set_permissions(&kernel, std::fs::Permissions::from_mode(0o644))?;
        std::fs::write(self.kvm(), "")?;
        std::fs::write(self.guest(), "STUB-GUEST\n")?;
        std::fs::write(
            self.inputs(),
            format!("framed inputs with {CANARY} in a data record\n"),
        )?;
        self.facts(TASK, PROGRAM, "none", 0)?;
        self.live("ok")
    }

    /// The KVM device the run is told to look for.
    pub fn kvm(&self) -> PathBuf {
        self.root.join("kvm")
    }

    pub fn guest(&self) -> PathBuf {
        self.root.join("guest.wasm")
    }

    pub fn inputs(&self) -> PathBuf {
        self.root.join("task.input")
    }

    /// What the stub's `task` prints: the five fact lines (C10) for `task` and `program`.
    pub fn facts(&self, task: &str, program: &str, may_touch: &str, questions: u32) -> Res {
        self.facts_text(&format!(
            "{task}\nguest {GUEST}\nprogram {program}\nmay_touch {may_touch}\nquestions {questions}\n"
        ))
    }

    /// What the stub's `task` prints, as given.
    pub fn facts_text(&self, text: &str) -> Res {
        std::fs::write(self.root.join("facts"), text)?;
        Ok(())
    }

    /// What the stub's `live` does: `ok`, `bare` (exit 0, no record), `fail`, `fail-record`,
    /// `signal`, `fifo`, `dir` or `link` (a record the engine cannot read, exit 0), or `effect`
    /// (the record, and [`EFFECT_BODY`] in the run directory's `effect-body`).
    pub fn live(&self, scenario: &str) -> Res {
        std::fs::write(self.root.join("live"), scenario)?;
        Ok(())
    }

    /// The arguments of a run of this machine's guest and inputs.
    pub fn run_args(&self) -> Vec<String> {
        vec![
            self.guest().display().to_string(),
            self.inputs().display().to_string(),
            "--authorisation".into(),
            AUTHORISATION.into(),
        ]
    }

    /// `hyalos os run`, in this process, with `args` and this machine's KVM stand-in, no interrupt,
    /// a 30-minute deadline and the commands' waits.
    pub fn os_run_with(&self, args: &[String]) -> Result<String, (u8, String)> {
        let interrupt = Interrupt::none();
        let deadline = Duration::from_secs(30 * 60);
        let stop: Stop = (&interrupt, Instant::now, deadline, WAIT);
        self.os_run_stop(args, &stop)
    }

    /// `hyalos os run`, in this process, with `args`, this machine's KVM stand-in and `stop`.
    pub fn os_run_stop(&self, args: &[String], stop: &Stop) -> Result<String, (u8, String)> {
        let env = self.env();
        hyalos::run_cmd::os::run(args, &env, &self.kvm(), stop)
    }

    /// `hyalos os run` of this machine's guest and inputs with `interrupt`, the monotonic clock
    /// `clock`, `deadline`, and a 1-second wait for a stopped monitor and a leftover's processes.
    pub fn os_run_until(
        &self,
        interrupt: &Interrupt,
        clock: fn() -> Instant,
        deadline: Duration,
    ) -> Result<String, (u8, String)> {
        let stop: Stop = (interrupt, clock, deadline, Duration::from_secs(1));
        self.os_run_stop(&self.run_args(), &stop)
    }

    /// Runs `hyalos os run` on a thread, with `deadline` and the cancel file `<root>/cancel` watched
    /// (an operator's interrupt, `Interrupt::watch`), calls `meanwhile` once the stub has started,
    /// and gives the run's result once it returns.
    pub fn os_run_while(
        &self,
        deadline: Duration,
        meanwhile: impl FnOnce() -> Res,
    ) -> Res<Result<String, (u8, String)>> {
        std::thread::scope(|s| -> Res<Result<String, (u8, String)>> {
            let run = s.spawn(|| {
                let mut interrupt = Interrupt::none();
                interrupt.watch(self.root.join("cancel"));
                self.os_run_until(&interrupt, Instant::now, deadline)
            });
            let during = self.wait_started().and_then(|()| meanwhile());
            let result = run.join().map_err(|_| "the run panicked")?;
            during?;
            Ok(result)
        })
    }

    /// `hyalos os run` of this machine's guest and inputs.
    pub fn os_run(&self) -> Result<String, (u8, String)> {
        self.os_run_with(&self.run_args())
    }

    pub fn log_path(&self) -> PathBuf {
        self.data().join("events.db")
    }

    /// An engine on this machine's log, with the fixture's throwaway operator key.
    pub fn engine(&self) -> Res<Engine> {
        let operator = OperatorKey::from_seed(&[22; 32]);
        let engine = Engine::open(&self.log_path(), LogKey::from_seed(SEED))?;
        let mut engine = engine.with_operator(operator);
        engine.stamp_forward();
        Ok(engine)
    }

    /// The operator approves `policy`.
    pub fn approve(&self, policy: &str) -> Res {
        let reason = ReasonCode::new("policy.approved").ok_or("a code")?;
        let mut engine = self.engine()?;
        engine.approve_policy(SystemClock.now(), policy, Decider::Human, reason)?;
        Ok(())
    }

    /// The operator signs `program` (64 hex digits), or with `stands` false revokes it.
    pub fn decide(&self, program: &str, stands: bool) -> Res {
        let digest = hyalos_types::Digest::parse(program).ok_or("a program digest")?;
        let reason = if stands {
            "os.program_signed"
        } else {
            "os.program_revoked"
        };
        let reason = ReasonCode::new(reason).ok_or("a code")?;
        let mut engine = self.engine()?;
        engine.decide_program(SystemClock.now(), digest, stands, Decider::Human, reason)?;
        Ok(())
    }

    /// A ready machine whose operator approved [`PERMIT_PROGRAMS`] and signed [`PROGRAM`].
    pub fn signed(&self) -> Res {
        self.ready()?;
        self.approve(PERMIT_PROGRAMS)?;
        self.decide(PROGRAM, true)
    }

    /// Every event in the log, decoded, or none when there is no log.
    pub fn events(&self) -> Res<Vec<Event>> {
        if !self.log_path().exists() {
            return Ok(vec![]);
        }
        let log = Log::open(&self.log_path(), LogKey::from_seed(SEED))?;
        let mut events = Vec::new();
        for e in log.events()? {
            events.push(Event::decode(&e.kind, e.schema_version, &e.payload)?);
        }
        Ok(events)
    }

    /// The bytes of `events.db` and of its `-wal` and `-shm` files, those that exist.
    pub fn log_bytes(&self) -> Vec<u8> {
        ["events.db", "events.db-wal", "events.db-shm"]
            .iter()
            .flat_map(|name| std::fs::read(self.data().join(name)).unwrap_or_default())
            .collect()
    }

    /// The run directory of job `job`.
    pub fn run_dir(&self, job: u64) -> PathBuf {
        self.data().join("hyalos-os/runs").join(job.to_string())
    }

    pub fn staging(&self) -> PathBuf {
        self.data().join("hyalos-os/staging")
    }

    /// What the stub recorded for each `live` start, one block each.
    pub fn lives(&self) -> Vec<String> {
        self.stub_log()
            .split("argv0 ")
            .filter(|start| {
                start
                    .lines()
                    .nth(1)
                    .is_some_and(|l| l.starts_with("argv live "))
            })
            .map(|start| format!("argv0 {start}"))
            .collect()
    }

    /// The environment C8 gives the monitor on this machine, sorted.
    pub fn monitor_env(&self) -> Vec<String> {
        let mut env = vec![
            "PATH=/usr/bin:/bin".to_string(),
            "HOME=/nonexistent".into(),
            format!(
                "HYALOS_KERNEL={}",
                self.install().join("hyalos-kernel").display()
            ),
            format!("HYALOS_ATTEST={}", self.install().join("attest").display()),
            format!("HYALOS_LEDGER_DIR={}", self.ledger().display()),
            format!("HYALOS_NOTARY_ADDRESS={NOTARY_ADDRESS}"),
            format!("HYALOS_NOTARY_TRANSPORT_PUBLIC={NOTARY_TRANSPORT_PUBLIC}"),
            format!("HYALOS_NOTARY_SIGNER_PUBLIC={NOTARY_SIGNER_PUBLIC}"),
            format!("HYALOS_NOTARY_AUTHORISATION={AUTHORISATION}"),
        ];
        env.sort();
        env
    }
}

/// The environment one start of the stub recorded, sorted.
pub fn env_of(start: &str) -> Vec<String> {
    let mut env: Vec<String> = start
        .lines()
        .filter_map(|l| l.strip_prefix("env "))
        .map(String::from)
        .collect();
    env.sort();
    env
}

/// Writes `text` to `path`, owner-only.
fn private(path: &Path, text: &str) -> Res {
    std::fs::write(path, text)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(())
}

/// Whether `needle` is anywhere in `haystack`.
pub fn holds(haystack: &[u8], needle: &str) -> bool {
    haystack
        .windows(needle.len())
        .any(|w| w == needle.as_bytes())
}

/// A command's standard output and error as text.
pub fn text(output: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// Slice 7: the processes a step starts.
impl Machine {
    /// The pid the stub wrote to `<root>/<name>`: `session`, `runner` or `tool`.
    pub fn pid(&self, name: &str) -> Option<i32> {
        let text = std::fs::read_to_string(self.root.join(name)).ok()?;
        text.trim().parse().ok()
    }

    /// Waits for the stub's `<root>/started`.
    pub fn wait_started(&self) -> Res {
        wait_for("the stub to start", || self.root.join("started").exists())
    }

    /// A guard that kills, when it is dropped, the stub's session, runner and tool, and each of
    /// `extra` with its session.
    pub fn reaper(&self, extra: Vec<i32>) -> Reaper {
        Reaper {
            root: self.root.clone(),
            extra,
        }
    }

    /// `<data>/hyalos-os/job`, the marker (C3).
    pub fn marker(&self) -> PathBuf {
        self.data().join("hyalos-os/job")
    }

    /// Writes the marker `text`.
    pub fn write_marker(&self, text: &str) -> Res {
        std::fs::create_dir_all(self.data().join("hyalos-os"))?;
        std::fs::write(self.marker(), text)?;
        Ok(())
    }

    /// A job a killed engine left: `task.created` and `job.started` (`descriptor_held`), with no
    /// end, and its run directory. Its sequence number.
    pub fn leftover(&self) -> Res<u64> {
        let request = hyalos_types::Digest::parse(TASK).ok_or("a digest")?;
        let job = self.engine()?.start_os_job(SystemClock.now(), request)?;
        std::fs::create_dir_all(self.run_dir(job.seq()))?;
        Ok(job.seq())
    }
}

/// Kills what a test left when it is dropped, so no process outlives a failing test.
pub struct Reaper {
    root: PathBuf,
    extra: Vec<i32>,
}

impl Drop for Reaper {
    fn drop(&mut self) {
        let m = Machine::at(self.root.clone());
        let mut pids = self.extra.clone();
        pids.extend(
            ["session", "runner", "tool"]
                .iter()
                .filter_map(|n| m.pid(n)),
        );
        for pid in pids {
            for p in in_session(pid).into_iter().chain([pid]) {
                if let Some(p) = Pid::from_raw(p) {
                    let _ = kill_process(p, Signal::KILL);
                }
            }
        }
    }
}

/// A process's state, process group, session and start time, from `/proc/<pid>/stat`.
pub fn stat_of(pid: i32) -> Option<(char, i32, i32, u64)> {
    let text = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let f: Vec<&str> = text.rsplit_once(") ")?.1.split(' ').collect();
    Some((
        f.first()?.chars().next()?,
        f.get(2)?.parse().ok()?,
        f.get(3)?.parse().ok()?,
        f.get(19)?.parse().ok()?,
    ))
}

/// Whether `pid` is a live process, not a zombie.
pub fn alive(pid: i32) -> bool {
    stat_of(pid).is_some_and(|s| s.0 != 'Z')
}

/// Every process in `/proc` whose session is `sid`, zombies included.
pub fn in_session(sid: i32) -> Vec<i32> {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return vec![];
    };
    dir.flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok())
        .filter(|&p| stat_of(p).is_some_and(|s| s.2 == sid))
        .collect()
}

/// Polls `done` every 20 ms for up to 10 seconds; an error naming `what` if it never holds.
pub fn wait_for(what: &str, done: impl Fn() -> bool) -> Res {
    let began = Instant::now();
    while !done() {
        if began.elapsed() > Duration::from_secs(10) {
            return Err(format!("timed out waiting for {what}").into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}

/// A marker naming `job` and the process `pid`, on `boot`.
pub fn marker_for(job: u64, pid: i32, boot: &str) -> Res<String> {
    let start = stat_of(pid).ok_or("the process has no stat")?.3;
    Ok(format!(
        "job {job}\npid {pid}\nstart {start}\nboot {boot}\n"
    ))
}

/// The boot id, as the marker holds it.
pub fn boot_id() -> Res<String> {
    Ok(std::fs::read_to_string("/proc/sys/kernel/random/boot_id")?
        .trim()
        .to_string())
}

/// A `sleep` started in `dir` by a shell that has exited, so its parent is not this process.
/// With `leader`, it calls `setsid` and leads a session of its own with no terminal, as the
/// monitor does. Its pid, once it is in that state.
pub fn orphan(dir: &Path, leader: bool) -> Res<i32> {
    let sleep = if leader {
        "setsid sleep 30"
    } else {
        "sleep 30"
    };
    let out = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("{sleep} >/dev/null 2>&1 & echo $!"))
        .current_dir(dir)
        .stdin(Stdio::null())
        .output()?;
    let pid: i32 = String::from_utf8(out.stdout)?.trim().parse()?;
    wait_for("the orphan to settle", || {
        stat_of(pid).is_some_and(|s| !leader || s.2 == pid)
    })?;
    Ok(pid)
}

/// Slice 8: v1's store, and what the stubs saw of it.
impl Machine {
    /// `<config>/hyalos-os/`, v1's store for hyalOS (C7).
    pub fn store(&self) -> PathBuf {
        self.config().join("hyalos-os")
    }

    /// The credential file of effect kind `kind` in the store.
    pub fn kind_file(&self, kind: u32) -> PathBuf {
        self.store().join(format!("kind{kind}.token"))
    }

    /// Kind `kind`'s bindings line, with its newline, in today's format.
    pub fn binding_line(&self, kind: u32) -> String {
        let place = if kind == 0 {
            DESTINATION_KIND0
        } else {
            "discord"
        };
        format!("{kind} {place} {}\n", self.kind_file(kind).display())
    }

    /// Writes v1's store, each file owner-only: `bindings` with a line for kinds 0 and 1, their
    /// credentials, `model.key` (a made-up 108-byte bearer credential) and `transport.key`.
    pub fn store_credentials(&self) -> Res {
        let bindings = format!("{}{}", self.binding_line(0), self.binding_line(1));
        private(&self.store().join("bindings"), &bindings)?;
        private(&self.kind_file(0), &format!("{TOKEN_KIND0}\n"))?;
        private(&self.kind_file(1), &format!("{TOKEN_KIND1}\n"))?;
        private(
            &self.store().join("model.key"),
            &format!("{}\n", model_key()),
        )?;
        private(
            &self.store().join("transport.key"),
            &format!("{TRANSPORT_KEY}\n"),
        )
    }

    /// Writes `text` to `path`, owner-only.
    pub fn private(&self, path: &Path, text: &str) -> Res {
        private(path, text)
    }

    /// Makes the stub `attest pinned` exit with `code`.
    pub fn pinned(&self, code: i32) -> Res {
        std::fs::write(self.root.join("pinned"), code.to_string())?;
        Ok(())
    }

    /// With `quiet`, neither stub reads any descriptor's contents.
    pub fn quiet(&self, quiet: bool) -> Res {
        let flag = self.root.join("quiet");
        if quiet {
            std::fs::write(flag, "")?;
        } else if flag.exists() {
            std::fs::remove_file(flag)?;
        }
        Ok(())
    }

    /// What the stub `attest` recorded for each start, one block each.
    pub fn attests(&self) -> Vec<String> {
        std::fs::read_to_string(self.root.join("attest.log"))
            .unwrap_or_default()
            .split("argv0 ")
            .filter(|start| !start.is_empty())
            .map(|start| format!("argv0 {start}"))
            .collect()
    }
}

/// The made-up model credential: 108 bytes, a length `attest` pins (ADR-0141).
pub fn model_key() -> String {
    format!("TOKEN-MODEL-{}", "m".repeat(96))
}

/// The descriptors a `HYALOS_*_FD` variable named in one start of the stub: the variable, the
/// descriptor's `pos:`, the SHA-256 of its contents (`-` when quiet) and the file it is open on.
pub fn handed_of(start: &str) -> Vec<(String, String, String, String)> {
    start
        .lines()
        .filter_map(|l| l.strip_prefix("fd "))
        .filter_map(|l| {
            let mut fields = l.splitn(4, ' ');
            let mut next = || fields.next().map(String::from);
            Some((next()?, next()?, next()?, next()?))
        })
        .collect()
}

/// The file each descriptor of one start is open on, from its `ls -l`: the number and the target.
pub fn fds_of(start: &str) -> Vec<(String, String)> {
    start
        .lines()
        .filter_map(|l| l.strip_prefix("lsfd "))
        .filter_map(|l| {
            let (left, target) = l.split_once(" -> ")?;
            Some((
                left.split_whitespace().next_back()?.to_string(),
                target.to_string(),
            ))
        })
        .collect()
}

/// The lines of one start that say how it was started: its `$0`, arguments, command line and
/// environment.
pub fn started_lines(start: &str) -> String {
    start
        .lines()
        .filter(|l| {
            ["argv0 ", "argv ", "cmdline ", "env "]
                .iter()
                .any(|p| l.starts_with(*p))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the stub `hyalos-source-osv` writes as the framed inputs (Slice 9).
pub const FETCHED: &str = "FETCHED-INPUTS with CANARY-7f3a\n";

/// The stub `hyalos-source-osv`. It lists its shell's descriptors before it opens anything, by a
/// simple command whose redirection is the child's, so the list is what it was started with.
const SOURCE: &str = r#"#!/bin/sh
ls -l /proc/$$/fd > 'ROOT/source.fds'
{ printf 'argv0 %s\n' "$0"; printf 'argv %s\n' "$*"; tr '\0' '\n' < /proc/$$/environ | sed 's/^/env /'; sed 's/^/lsfd /' 'ROOT/source.fds'; } >> 'ROOT/source.log'
echo $$ > 'ROOT/source.pid'
case "$(cat 'ROOT/source' 2>/dev/null)" in
  hang) exec sleep 30 ;;
  fail) exit 1 ;;
  empty) exit 2 ;;
  other) exit 7 ;;
  signal) kill -9 $$ ;;
esac
printf 'FETCHED-INPUTS with CANARY-7f3a\n' > "$2"
"#;

/// Slice 9: the source connector `hyalos os fetch` starts.
impl Machine {
    /// A machine [`Machine::ready`] with the stub `hyalos-source-osv` in its install directory, a
    /// package list, a contract and a code file. It writes no log.
    pub fn fetch_ready(&self) -> Res {
        self.ready()?;
        self.stub(&self.source_bin(), SOURCE)?;
        for (name, text) in [
            ("packages", "STUB-PACKAGES\n"),
            ("contract", "STUB-CONTRACT\n"),
            ("code.py", "STUB-CODE\n"),
        ] {
            std::fs::write(self.root.join(name), text)?;
        }
        Ok(())
    }

    pub fn source_bin(&self) -> PathBuf {
        self.install().join("hyalos-source-osv")
    }

    /// Where the fetch writes the framed inputs.
    pub fn fetched(&self) -> PathBuf {
        self.root.join("fetched.input")
    }

    /// What the stub connector does (see [`SOURCE`]).
    pub fn source(&self, scenario: &str) -> Res {
        std::fs::write(self.root.join("source"), scenario)?;
        Ok(())
    }

    /// The arguments of `hyalos os fetch`: the package list, the output, the contract and its code
    /// file, then `--guest` and the guest.
    pub fn fetch_args(&self) -> Vec<String> {
        [
            self.root.join("packages"),
            self.fetched(),
            self.root.join("contract"),
            self.root.join("code.py"),
        ]
        .iter()
        .map(|p| p.display().to_string())
        .chain(["--guest".to_string(), self.guest().display().to_string()])
        .collect()
    }

    /// `hyalos os fetch`, in this process, with the connector limit `limit`.
    pub fn os_fetch(&self, limit: Duration) -> Result<String, (u8, String)> {
        let env = self.env();
        hyalos::os_cmd::fetch(&self.fetch_args(), &env, limit)
    }

    /// Everything the stub connector recorded; empty when it never started.
    pub fn sources(&self) -> String {
        std::fs::read_to_string(self.root.join("source.log")).unwrap_or_default()
    }
}

/// The stand-in `hyalos-task-start` (`docs/plans/hyalos-kernel-agent`, Slice 3). It records its
/// arguments in `<root>/task-start.log` and the packages file it was given in
/// `<root>/task-start.packages`, then answers as `<root>/task-start` says: when that is absent, the
/// lines `task <identity>` (`<root>/identity`, else [`TASK`]) and `program` [`PROGRAM`], exit 0,
/// having written the waiting directory's `guest` and `inputs` (the guest, and [`FETCHED`]) as the
/// real helper does (Slice 5); otherwise its text and exit 1, as the helper answers a reason code.
const TASK_START: &str = r#"#!/bin/sh
printf 'argv %s\n' "$*" >> 'ROOT/task-start.log'
cat "$3" >> 'ROOT/task-start.packages'
if [ -e 'ROOT/task-start' ]; then cat 'ROOT/task-start'; exit 1; fi
(umask 077; printf 'STUB-GUEST\n' > "$4/guest"; printf 'FETCHED-INPUTS with CANARY-7f3a\n' > "$4/inputs")
printf 'task %s\nprogram %s\n' "$(cat 'ROOT/identity' 2>/dev/null || echo TASK_HEX)" PROGRAM_HEX
"#;

/// Slice 3 of `docs/plans/hyalos-kernel-agent`: a machine an agent starts hyalOS tasks on, the MCP
/// server on stdio, and the runners it leaves.
impl Machine {
    /// A ready machine with the operator's key (`operator init`), the setup directory holding an
    /// `advisories` setup file, and the stand-in helper in the install directory.
    pub fn agent_ready(&self) -> Res {
        self.ready()?;
        let out = self.decision(&["operator", "init"])?;
        if !out.status.success() {
            return Err(format!("operator init: {:?}", text(&out)).into());
        }
        std::fs::create_dir_all(self.tasks_dir())?;
        std::fs::set_permissions(self.tasks_dir(), std::fs::Permissions::from_mode(0o700))?;
        private(
            &self.tasks_dir().join("advisories"),
            "guest /nonexistent/guest\nfile /nonexistent/contract\n",
        )?;
        let script = TASK_START
            .replace("TASK_HEX", TASK)
            .replace("PROGRAM_HEX", PROGRAM);
        self.stub(&self.install().join("hyalos-task-start"), &script)
    }

    /// `<config>/hyalos-os/tasks`, the setup directory.
    pub fn tasks_dir(&self) -> PathBuf {
        self.config().join("hyalos-os/tasks")
    }

    /// Makes the stand-in helper answer `answer` and exit 1.
    pub fn task_start(&self, answer: &str) -> Res {
        std::fs::write(self.root.join("task-start"), answer)?;
        Ok(())
    }

    /// Makes the stand-in helper answer the task identity `identity` (64 hex digits).
    pub fn identity(&self, identity: &str) -> Res {
        std::fs::write(self.root.join("identity"), identity)?;
        Ok(())
    }

    /// The arguments the stand-in helper was started with, one line per start.
    pub fn task_start_log(&self) -> String {
        std::fs::read_to_string(self.root.join("task-start.log")).unwrap_or_default()
    }

    /// The packages files the stand-in helper was given, one after another.
    pub fn task_start_packages(&self) -> String {
        std::fs::read_to_string(self.root.join("task-start.packages")).unwrap_or_default()
    }

    /// `<data>/runs`, where the start and task files are.
    pub fn runs(&self) -> PathBuf {
        self.data().join("runs")
    }

    /// The names in `<data>/runs` that begin `start-`.
    pub fn start_entries(&self) -> Vec<String> {
        let Ok(dir) = std::fs::read_dir(self.runs()) else {
            return vec![];
        };
        let mut names: Vec<String> = dir
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| n.starts_with("start-"))
            .collect();
        names.sort();
        names
    }

    /// A credential for the driving agent, issued as the operator issues one.
    pub fn credential(&self) -> Res<String> {
        let out = self.decision(&["agent", "issue", "claude-code"])?;
        if !out.status.success() {
            return Err(format!("agent issue: {:?}", text(&out)).into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_string())
    }

    /// Sends each message to `hyalos mcp` on stdio with `credential`, and returns one parsed
    /// answer per line it printed, whatever it exited with.
    pub fn stdio(
        &self,
        credential: &str,
        messages: &[serde_json::Value],
    ) -> Res<Vec<serde_json::Value>> {
        let mut child = self
            .hyalos(&["mcp"])
            .env("HYALOS_AGENT_CREDENTIAL", credential)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        for message in messages {
            writeln!(stdin, "{message}")?;
        }
        drop(stdin);
        let out = child.wait_with_output()?;
        let mut answers = Vec::new();
        for line in String::from_utf8(out.stdout)?.lines() {
            answers.push(serde_json::from_str(line)?);
        }
        Ok(answers)
    }

    /// The answer to one `tools/call` of `tool` with `arguments`: its `result`, or its `error`.
    pub fn call(
        &self,
        credential: &str,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Res<serde_json::Value> {
        let params = serde_json::json!({"name": tool, "arguments": arguments});
        let answers = self.stdio(credential, &[mcp_request(1, "tools/call", params)])?;
        let answer = answers
            .into_iter()
            .next()
            .ok_or("the server answered nothing")?;
        Ok(answer
            .get("result")
            .or(answer.get("error"))
            .cloned()
            .unwrap_or(answer))
    }

    /// Every other process holding a lock on a file in `<data>/runs`, as `/proc/locks` lists them:
    /// the runners the server started, which outlive it. (A runner is not dumpable, so its
    /// environment cannot be read.)
    pub fn runner_pids(&self) -> Vec<i32> {
        use std::os::unix::fs::MetadataExt;
        let Ok(dir) = std::fs::read_dir(self.runs()) else {
            return vec![];
        };
        let inodes: Vec<u64> = dir
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .map(|m| m.ino())
            .collect();
        let locks = std::fs::read_to_string("/proc/locks").unwrap_or_default();
        let me = std::process::id() as i32;
        let mut pids: Vec<i32> = locks
            .lines()
            .filter_map(|line| {
                let fields: Vec<&str> = line.split_whitespace().collect();
                let at = fields.iter().position(|f| *f == "WRITE" || *f == "READ")?;
                let pid = fields.get(at + 1)?.parse::<i32>().ok()?;
                let inode = fields
                    .get(at + 2)?
                    .rsplit(':')
                    .next()?
                    .parse::<u64>()
                    .ok()?;
                (inodes.contains(&inode) && pid != me).then_some(pid)
            })
            .collect();
        pids.sort_unstable();
        pids.dedup();
        pids
    }

    /// A guard that kills this machine's runners when it drops, even when the test fails.
    pub fn runners(&self) -> Runners<'_> {
        Runners(self)
    }
}

/// Kills a machine's runners when it drops.
pub struct Runners<'a>(&'a Machine);

impl Drop for Runners<'_> {
    fn drop(&mut self) {
        for pid in self.0.runner_pids() {
            if let Some(pid) = Pid::from_raw(pid) {
                let _ = kill_process(pid, Signal::KILL);
            }
        }
    }
}

/// A JSON-RPC request at the protocol revision the server speaks.
pub fn mcp_request(id: u64, method: &str, mut params: serde_json::Value) -> serde_json::Value {
    params["_meta"] = serde_json::json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// Slice 5 of `docs/plans/hyalos-kernel-agent`: the agent's runner, `os_agent::drive`, in this
/// process, against this machine's KVM stand-in (design.md §6, *integration, in-process runner*).
impl Machine {
    /// Kills the runners the server started and holds `task`'s runner lock in their place, so that
    /// no read resumes one (a spawned runner would look for the real `/dev/kvm`). Released when the
    /// file drops. Call it while the task still waits on both.
    pub fn take_runner(&self, task: u64) -> Res<std::fs::File> {
        for pid in self.runner_pids() {
            if let Some(pid) = Pid::from_raw(pid) {
                let _ = kill_process(pid, Signal::KILL);
            }
        }
        wait_for("the runner to go", || self.runner_pids().is_empty())?;
        let path = self.runs().join(format!("task-{task}.lock"));
        let lock = std::fs::File::options().write(true).open(path)?;
        lock.try_lock()
            .map_err(|e| format!("the runner lock: {e}"))?;
        Ok(lock)
    }

    /// `os_agent::drive` of `task` in this process: the cancel file watched, a 30-minute deadline, a
    /// 1-second wait for a stopped monitor or a leftover's processes, and `after_start`.
    pub fn drive(&self, task: u64, after_start: impl FnOnce()) -> Result<(), String> {
        let env = self.env();
        let runs = hyalos::runs::Runs::from_env(&env)?;
        let task = hyalos_types::TaskId::from_seq(task);
        let mut interrupt = Interrupt::none();
        interrupt.watch(runs.file(task, "cancel"));
        let deadline = Duration::from_secs(30 * 60);
        let stop: Stop = (&interrupt, Instant::now, deadline, Duration::from_secs(1));
        hyalos::os_agent::drive(&runs, task, &env, &self.kvm(), &stop, after_start)
    }

    /// [`Machine::drive`] of `task` on a thread while `meanwhile` acts; once the runner returns,
    /// `meanwhile`'s error or the runner's. If `meanwhile` fails, the agent's cancel file is
    /// written, so a runner still waiting returns.
    pub fn drive_while(&self, task: u64, meanwhile: impl FnOnce() -> Res) -> Res {
        std::thread::scope(|s| -> Res {
            let runner = s.spawn(|| self.drive(task, || ()));
            let during = meanwhile();
            if during.is_err() {
                std::fs::write(self.runs().join(format!("task-{task}.cancel")), "")?;
            }
            let ran = runner.join().map_err(|_| "the runner panicked")?;
            during?;
            Ok(ran?)
        })
    }

    /// Makes the stub's `task` wait, with `hold`, until it is released.
    pub fn hold_task(&self, hold: bool) -> Res {
        let flag = self.root.join("hold-task");
        if hold {
            std::fs::write(flag, "")?;
        } else {
            std::fs::remove_file(flag)?;
        }
        Ok(())
    }

    /// The operator approves `policy` with the `hyalos` binary, in their own terminal.
    pub fn approve_cli(&self, policy: &str) -> Res {
        let file = self.root.join("policy.cedar");
        std::fs::write(&file, policy)?;
        let out = self.decision(&["policy", "approve", &file.display().to_string()])?;
        if !out.status.success() {
            return Err(format!("policy approve: {:?}", text(&out)).into());
        }
        Ok(())
    }

    /// The operator runs `hyalos os <verb> <program>`, `sign` or `revoke`.
    pub fn os_decide(&self, verb: &str, program: &str) -> Res {
        let out = self.decision(&["os", verb, program])?;
        if !out.status.success() {
            return Err(format!("os {verb}: {:?}", text(&out)).into());
        }
        Ok(())
    }
}
