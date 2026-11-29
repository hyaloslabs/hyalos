//! In a build without `test-trust`, after `hyalos.abi/2` is pinned, the golden version 5 record,
//! itself answered through `standin --answer`, is read and then refused (exit 1) at its first
//! answer, since the stand-in trust is not this build's, before any network call (S-10.3.e2 and e3
//! of `docs/plans/hyalos-kernel-capsules`, Slice 11; Slice 9 had the pre-pin side, inconclusive).
//!
//! These tests read the record with `read_transcript` and call `witnessed` with no chain, which
//! reads files only. `audit_record` would run the log audit first, against the real public log in
//! this build, so it would stop at the links or the network with another message before the
//! answers are checked. Its own binary, so `no_stand_in.rs`'s one test stays alone in its own; this
//! one sets no environment variable.

#![cfg(not(feature = "test-trust"))]

use hyalos_audit::{FailureKind, PlainFiles, Verifier, read_transcript, witnessed};
use std::path::Path;

/// The stand-in-trust refusal of the record's first answer (`audit/src/answers.rs`).
const REFUSED: &str = "answer 0: the attestation does not verify";

fn golden(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/v5")
        .join(name)
        .display()
        .to_string()
}

/// The golden triage record's answers checked by a release build: refused at answer 0.
fn release_answers(label: &str) {
    let record = golden("triage.record");
    let t = read_transcript(&std::fs::read(&record).unwrap()).unwrap();
    assert_eq!(t.version, 5, "{label}");
    let notary = std::fs::read_to_string(golden("notary.pub")).unwrap();
    let failure = witnessed(
        &t,
        &record,
        notary.trim(),
        &Verifier::from_env().unwrap(),
        None,
        &PlainFiles,
    )
    .err()
    .unwrap_or_else(|| panic!("{label}: a release build accepted the stand-in's answers"));
    // Refused is `hyalos-verify`'s exit 1.
    assert!(matches!(failure.kind, FailureKind::Refused), "{label}");
    assert_eq!(failure.message, REFUSED, "{label}");
}

#[test]
fn capsules_s_10_3_e2_a_release_build_refuses_the_golden_record_after_the_pin() {
    release_answers("e2");
}

#[test]
fn capsules_s_10_3_e3_a_record_answered_through_standin_answer_is_refused_after_the_pin() {
    release_answers("e3");
}
