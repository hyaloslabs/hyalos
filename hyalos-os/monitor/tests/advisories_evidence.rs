//! S-10.3.e1 of `docs/plans/hyalos-kernel-connectors`: the advisories task's live record, committed
//! in `evidence/advisories/`, replays and audits, and one changed body byte fails both. The built
//! `task-kernel` runs as a child. Its environment is cleared, so `HYALOS_KERNEL` is unset and the
//! replay runs on the process backend, as the audit's own replay does; no test here boots a
//! machine. The audits run offline: the committed links are both the chain and the stand-in log,
//! under the public log's key (`audit/tests/golden/log.pub`), and the home directory does not
//! exist. Nothing here contacts the network.

#![cfg(feature = "test-trust")]

use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

/// The run's evidence folder.
const EVIDENCE: &str = "evidence/advisories";

/// The guest the run used.
const GUEST: &str = "../spikes/438/guests/micropython.wasm";

/// The line every version 5 audit report holds once (S-07.1).
const SOURCE_LIMIT: &str = "not proven: the record does not show that its inputs came from their source, or that its effect was delivered";

/// What the audit of the record with one body byte changed prints: the record is no longer the one
/// its result link commits to.
const TAMPERED_AUDIT: &str = "refused: this record is not in the chain";

fn source(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
}

fn evidence(name: &str) -> PathBuf {
    source(&format!("{EVIDENCE}/{name}"))
}

/// A scratch directory holding a copy of the record, its salt and its presentations, with the
/// first byte of the one effect's body changed.
struct Tampered(PathBuf);

impl Drop for Tampered {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Tampered {
    fn new(label: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "hyalos-advisories-evidence-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("live.record.attest")).unwrap();
        let mut record: Value =
            serde_json::from_slice(&fs::read(evidence("live.record")).unwrap()).unwrap();
        let effects = record["effects"].as_array_mut().unwrap();
        assert_eq!(effects.len(), 1, "the run posted one summary");
        let body = effects[0]["body_hex"].as_str().unwrap().to_string();
        assert!(body.starts_with("70"), "the summary starts `patch-now`");
        // `p` becomes `P`: one byte of the body, every other field as recorded.
        effects[0]["body_hex"] = Value::String(format!("50{}", &body[2..]));
        fs::write(
            root.join("live.record"),
            serde_json::to_vec_pretty(&record).unwrap(),
        )
        .unwrap();
        fs::copy(evidence("live.record.salt"), root.join("live.record.salt")).unwrap();
        for entry in fs::read_dir(evidence("live.record.attest")).unwrap() {
            let entry = entry.unwrap();
            fs::copy(
                entry.path(),
                root.join("live.record.attest").join(entry.file_name()),
            )
            .unwrap();
        }
        Self(root)
    }

    fn record(&self) -> PathBuf {
        self.0.join("live.record")
    }
}

/// `task-kernel` with a cleared environment: `PATH`, a home that does not exist, and nothing else.
fn task_kernel() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_task-kernel"));
    command
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap())
        .env("HOME", "/nonexistent")
        .stdin(Stdio::null());
    command
}

/// The offline audit of `record`, as `Check::run` sets its child (`verify/tests/cli.rs`).
fn audit(record: &Path) -> Output {
    let ledger = evidence("ledger");
    task_kernel()
        .arg("audit")
        .arg(record)
        .arg(&ledger)
        .arg("--operator-public")
        .arg(evidence("operator.pub"))
        .arg("--notary-public")
        .arg(evidence("notary.pub"))
        .arg("--guest")
        .arg(source(GUEST))
        .env("HYALOS_TRUST_LOG_DIR", &ledger)
        .env("HYALOS_TRUST_LOG_KEY", source("audit/tests/golden/log.pub"))
        .output()
        .unwrap()
}

/// `task-kernel replay` of `record` on the process backend.
fn replay(record: &Path) -> Output {
    task_kernel()
        .arg("replay")
        .arg(source(GUEST))
        .arg(record)
        .output()
        .unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}

#[test]
fn connectors_s_10_3_e1_monitor_untampered_audit_passes_offline() {
    let output = audit(&evidence("live.record"));
    assert!(output.status.success(), "{}", stderr(&output));
    let report = String::from_utf8(output.stdout).unwrap();
    // The committed report is the networked audit's, against the public log. Offline, the same
    // links read as the stand-in log give the same report, marked as a stand-in's.
    let committed = fs::read_to_string(evidence("live.record.report")).unwrap();
    let mut want: Vec<String> = committed
        .lines()
        .map(|line| line.replace("the public log's", "the stand-in log's"))
        .collect();
    want.insert(
        1,
        "test trust settings: the log here is a stand-in".to_string(),
    );
    assert_eq!(report.lines().collect::<Vec<_>>(), want);
    assert_eq!(
        report.lines().filter(|line| *line == SOURCE_LIMIT).count(),
        1,
        "S-07.1"
    );
    // The untampered record also replays identically, as the developer's replay found.
    let replayed = replay(&evidence("live.record"));
    assert!(replayed.status.success(), "{}", stderr(&replayed));
    assert_eq!(replayed.stdout, b"replay identical\n");
}

#[test]
fn connectors_s_10_3_e1_monitor_tampered_replay_is_replay_diverged() {
    let tampered = Tampered::new("replay");
    let output = replay(&tampered.record());
    assert!(!output.status.success());
    assert!(output.stdout.is_empty(), "no `replay identical`");
    assert_eq!(stderr(&output), "refused: ReplayDiverged");
}

#[test]
fn connectors_s_10_3_e1_monitor_tampered_audit_fails() {
    let tampered = Tampered::new("audit");
    let output = audit(&tampered.record());
    assert!(!output.status.success());
    assert!(output.stdout.is_empty(), "no statement of proof");
    assert_eq!(stderr(&output), TAMPERED_AUDIT);
}

/// S-09.4.e1 of `docs/plans/hyalos-kernel-engine`: started by hand with none of the engine's
/// variables, `task-kernel` still replays the committed record identically and audits it, and the
/// record with one body byte changed fails both.
#[test]
fn engine_s_09_4_e1_monitor_side_the_committed_record_replays_by_hand_with_no_engine_variable() {
    let set: Vec<String> = task_kernel()
        .get_envs()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .collect();
    assert_eq!(set, ["HOME", "PATH"]);
    let replayed = replay(&evidence("live.record"));
    assert_eq!(
        replayed.stdout,
        b"replay identical\n",
        "{}",
        stderr(&replayed)
    );
    assert!(audit(&evidence("live.record")).status.success());
    let tampered = Tampered::new("engine-s-09-4-e1");
    assert_eq!(
        stderr(&replay(&tampered.record())),
        "refused: ReplayDiverged"
    );
    assert_eq!(stderr(&audit(&tampered.record())), TAMPERED_AUDIT);
}
