//! The stub install directory every `os_*` test shares (`docs/plans/hyalos-kernel-engine`, plan.md,
//! "The stub install directory"; design.md §6). A temporary `<config>` holding a C6 settings file,
//! and an install directory whose `task-kernel` is a shell script that answers `ledger-init` and
//! `ledger-public` as C19 says, and records how it was started: its `$0`, its arguments and the
//! environment it was given, read from `/proc/<pid>/environ`. Later slices add to it.
//!
//! The stub needs `/bin/sh` and `/proc`. Without them [`Machine::new`] fails.

#![allow(dead_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

pub type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

/// The notary's address and public keys in their C6 forms. Not secrets, and not real keys.
pub const NOTARY_ADDRESS: &str = "127.0.0.1:7047";
pub const NOTARY_TRANSPORT_PUBLIC: &str =
    "3059301306072a8648ce3d020106082a8648ce3d030107034200041111";
pub const NOTARY_SIGNER_PUBLIC: &str =
    "03812ad6558ac73163a3c210af7c065b508bb6a589f17c18da9f3a8b0504b2d1e1";

/// What the stub's `ledger-public` prints.
pub const STUB_PUBLIC: &str = "-----BEGIN PUBLIC KEY-----\nSTUB-PUBLIC\n-----END PUBLIC KEY-----\n";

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
  *) exit 2 ;;
esac
"#;

/// A temporary machine: `<root>/config` (v1's config directory), `<root>/data`, and the install
/// directory `<root>/install` holding the stub `task-kernel`.
pub struct Machine {
    pub root: PathBuf,
}

impl Machine {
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
}

/// A command's standard output and error as text.
pub fn text(output: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}
