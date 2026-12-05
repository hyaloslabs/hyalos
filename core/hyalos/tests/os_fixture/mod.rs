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
//! The stub needs `/bin/sh` and `/proc`. Without them [`Machine::new`] fails.

#![allow(dead_code)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use hyalos::clock::SystemClock;
use hyalos_engine::{Decider, Engine};
use hyalos_log::{Log, LogKey};
use hyalos_types::{Clock, Event, OperatorKey, ReasonCode};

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
  task) cat 'ROOT/facts' ;;
  live)
    { printf 'cwd %s\n' "$(readlink /proc/$$/cwd)"; printf 'pgrp %s\n' "$(cut -d' ' -f5 /proc/$$/stat)"; } >> 'ROOT/task-kernel.log'
    case "$(cat 'ROOT/live' 2>/dev/null)" in
      ok) printf 'STUB-RECORD\n' > "$4" ;;
      bare) ;;
      fail) echo 'refused: STUB-REFUSAL-TEXT' >&2; exit 1 ;;
      fail-record) printf 'STUB-RECORD\n' > "$4"; echo 'refused: STUB-REFUSAL-TEXT' >&2; exit 1 ;;
      signal) kill -9 $$ ;;
      fifo) mkfifo "$4" ;;
      dir) mkdir "$4" ;;
      link) ln -s "$3" "$4" ;;
      *) exit 9 ;;
    esac
    ;;
  *) exit 2 ;;
esac
"#;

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
        for needed in ["/bin/sh", "/proc/self/environ"] {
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
        self.stub(&self.install().join("attest"), "#!/bin/sh\nexit 0\n")?;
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
    /// `signal`, or `fifo`, `dir` or `link` (a record the engine cannot read, exit 0).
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

    /// `hyalos os run`, in this process, with `args` and this machine's KVM stand-in.
    pub fn os_run_with(&self, args: &[String]) -> Result<String, (u8, String)> {
        let env = self.env();
        hyalos::run_cmd::os::run(args, &env, &self.kvm())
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
