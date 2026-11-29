//! In a build without `test-trust`, before `hyalos.abi/2` is pinned, the golden version 5 record,
//! itself answered through `standin --answer`, is inconclusive (exit 2) with the pre-pin message,
//! and the audit reaches no log (S-10.3.e2 and e3 of `docs/plans/hyalos-kernel-capsules`). Slice 11
//! runs both again after the pin and expects refused. Its own binary, so `no_stand_in.rs`'s one
//! test stays alone in its own; this one sets no environment variable.

#![cfg(not(feature = "test-trust"))]

use hyalos_audit::{AuditInputs, FailureKind, LogSource, PlainFiles, Verifier, audit_record};
use std::path::{Path, PathBuf};

const PRE_PIN: &str =
    "a version 5 record is read only by a test-trust build until hyalos.abi/2 is pinned";

fn golden(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/v5")
        .join(name)
        .display()
        .to_string()
}

/// The release audit of the golden triage record, given a closed loopback port and an empty links
/// directory, so a check that ran past the version gate would fail on the links, never on the
/// network.
fn release_audit(label: &str) {
    let links: PathBuf = std::env::temp_dir().join(format!(
        "hyalos-no-stand-in-v5-{label}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&links);
    std::fs::create_dir_all(&links).unwrap();
    let inputs = AuditInputs {
        dir: Some(links.display().to_string()),
        operator: Some(golden("operator.pub")),
        notary: std::fs::read_to_string(golden("notary.pub"))
            .unwrap()
            .trim()
            .to_string(),
        legacy: false,
        guest: Some(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../spikes/438/guests/micropython.wasm")
                .display()
                .to_string(),
        ),
    };
    let failure = audit_record(
        &golden("triage.record"),
        &inputs,
        LogSource::public_at("http://127.0.0.1:9".to_string()),
        &Verifier::from_env().unwrap(),
        &PlainFiles,
    )
    .unwrap_err();
    let _ = std::fs::remove_dir_all(&links);
    // Inconclusive is `hyalos-verify`'s exit 2.
    assert!(matches!(failure.kind, FailureKind::Inconclusive), "{label}");
    assert_eq!(failure.message, PRE_PIN, "{label}");
}

#[test]
fn capsules_s_10_3_e2_a_release_build_finds_the_golden_record_inconclusive_before_the_pin() {
    release_audit("e2");
}

#[test]
fn capsules_s_10_3_e3_a_record_answered_through_standin_answer_is_inconclusive_before_the_pin() {
    release_audit("e3");
}
