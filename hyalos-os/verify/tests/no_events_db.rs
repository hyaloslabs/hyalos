//! S-05.6 of `docs/plans/hyalos-kernel-engine`: the customer's verifier never needs the operator's
//! event log. `hyalos-verify` takes no `events.db` argument, so each check runs it twice on the
//! committed advisories record (`evidence/advisories/`), once with the data directory and the home
//! directory at a directory holding an `events.db` of fixed bytes and once at an empty one, and the
//! exit is the same both times.
//!
//! These tests always run: the verifier asks the public log, so a log it cannot reach fails them
//! (Verify rule 4 of that pack). No `HYALOS_TRUST_*` variable is set.

mod common;

use common::root;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

/// The connectors pack's live run of the advisories task.
const EVIDENCE: &str = "evidence/advisories";

/// The guest that run used.
const GUEST: &str = "../spikes/438/guests/micropython.wasm";

/// What stands in for the operator's `events.db`: fixed bytes, which the verifier must not need.
const EVENTS_DB: &[u8] = b"SQLite format 3\0a stand-in for the operator's event log\n";

fn evidence(name: &str) -> PathBuf {
    root().join(EVIDENCE).join(name)
}

/// A directory of the test's own, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "hyalos-no-events-db-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// A home with `events.db` where v1 looks for it, in `HYALOS_DATA_DIR` and under `HOME`, and an
    /// empty home.
    fn homes(&self) -> [PathBuf; 2] {
        let (with, without) = (self.0.join("with"), self.0.join("without"));
        for db in [
            with.join("events.db"),
            with.join(".local/share/hyalos/events.db"),
        ] {
            fs::create_dir_all(db.parent().unwrap()).unwrap();
            fs::write(&db, EVENTS_DB).unwrap();
        }
        fs::create_dir_all(&without).unwrap();
        [with, without]
    }

    /// A copy of the committed record, with `alter` applied to its bytes, beside its salt and
    /// presentations.
    fn record(&self, label: &str, alter: impl FnOnce(&mut Vec<u8>)) -> PathBuf {
        let dir = self.0.join(label);
        fs::create_dir_all(dir.join("live.record.attest")).unwrap();
        let mut bytes = fs::read(evidence("live.record")).unwrap();
        alter(&mut bytes);
        fs::write(dir.join("live.record"), bytes).unwrap();
        fs::copy(evidence("live.record.salt"), dir.join("live.record.salt")).unwrap();
        for entry in fs::read_dir(evidence("live.record.attest")).unwrap() {
            let entry = entry.unwrap();
            fs::copy(
                entry.path(),
                dir.join("live.record.attest").join(entry.file_name()),
            )
            .unwrap();
        }
        dir.join("live.record")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The built verifier on `record` and the committed links, with `HYALOS_DATA_DIR` and `HOME` at
/// `home`, and no other variable but an empty `PATH`.
fn verify(record: &Path, home: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hyalos-verify"))
        .arg(record)
        .arg(evidence("ledger"))
        .arg("--operator-public")
        .arg(evidence("operator.pub"))
        .arg("--notary-public")
        .arg(evidence("notary.pub"))
        .arg("--guest")
        .arg(root().join(GUEST))
        .env_clear()
        .env("PATH", "")
        .env("HOME", home)
        .env("HYALOS_DATA_DIR", home)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The stand-in `events.db` files are as they were written.
fn untouched(home: &Path) {
    for db in [
        home.join("events.db"),
        home.join(".local/share/hyalos/events.db"),
    ] {
        assert_eq!(fs::read(&db).unwrap(), EVENTS_DB, "{}", db.display());
    }
}

#[test]
fn engine_s_05_6_e2_verify_side_the_record_passes_with_events_db_and_with_none() {
    let scratch = Scratch::new("s-05-6-e2");
    let homes = scratch.homes();
    let record = scratch.record("untouched", |_| {});
    let outputs = homes.clone().map(|home| verify(&record, &home));
    for (home, output) in homes.iter().zip(&outputs) {
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}: {}",
            home.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(report.starts_with("audit passed\n"), "{report}");
        assert!(report.contains("under the public log's key"), "{report}");
        assert!(!report.contains("test trust"), "{report}");
    }
    assert_eq!(outputs[0].stdout, outputs[1].stdout, "the same report");
    untouched(&homes[0]);
}

#[test]
fn engine_s_05_6_e3_verify_side_one_altered_byte_gives_the_same_refusal_both_times() {
    let scratch = Scratch::new("s-05-6-e3");
    let homes = scratch.homes();
    // The first byte of the one effect's body, `7` of `70` (`p`), becomes `5` (`P`): one byte of
    // the record, which stays well-formed.
    let record = scratch.record("altered", |bytes| {
        let field = b"\"body_hex\": \"70";
        let at = bytes.windows(field.len()).position(|w| w == field).unwrap();
        bytes[at + field.len() - 2] = b'5';
    });
    let outputs = homes.clone().map(|home| verify(&record, &home));
    let code = outputs[0].status.code();
    assert!(
        code.is_some_and(|c| c != 0),
        "{}",
        String::from_utf8_lossy(&outputs[0].stderr)
    );
    assert_eq!(outputs[1].status.code(), code, "the same exit both times");
    assert_eq!(outputs[0].stderr, outputs[1].stderr, "the same refusal");
    for output in &outputs {
        assert!(output.stdout.is_empty(), "a refusal prints no report");
    }
    untouched(&homes[0]);
}
