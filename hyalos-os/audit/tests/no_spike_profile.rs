//! In a default build, a version 4 or 5 run cannot name the spike profile (S-03.1.e2 of
//! `docs/plans/hyalos-kernel-capsules`). The profile is looked up before any backend starts, so
//! the refusal is the same on either backend. A `spike-contract` build knows the spike profile, and
//! a `test-trust` build is not the default one, so this file is built in neither.

#![cfg(not(any(feature = "test-trust", feature = "spike-contract")))]

use hyalos_audit::{AnswerType, Asked, Reason, Source, execute_with, profile_for};
use std::fs;
use std::path::Path;

const SPIKE: &str = "hyalos.spike/1";

/// A source that is never asked: the run must end before the guest runs.
struct Never;

impl Source for Never {
    fn infer(
        &mut self,
        _: usize,
        _: i32,
        _: &[u8],
        _: &str,
        _: &AnswerType,
    ) -> Result<Asked, Reason> {
        panic!("a question was asked");
    }
    fn effect(&mut self, _: usize, _: i32, _: &[u8], _: &str) -> Result<String, Reason> {
        panic!("an effect was sent");
    }
}

fn committed(path: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path),
    )
    .unwrap()
}

#[test]
fn capsules_s_03_1_e2_a_default_build_knows_no_spike_profile() {
    for version in [4, 5] {
        assert_eq!(
            profile_for(version, Some(SPIKE)).unwrap_err(),
            "unknown profile hyalos.spike/1",
            "version {version}"
        );
    }
    let inputs = vec![
        committed("hyalos-os/tasks/triage/contract"),
        committed("hyalos-os/tasks/triage/sdk.py"),
        committed("hyalos-os/tasks/triage/script.py"),
        b"1\tThe build fails on a clean checkout".to_vec(),
    ];
    let mut started = false;
    let run = execute_with(
        5,
        Some(SPIKE),
        &committed("spikes/438/guests/micropython.wasm"),
        inputs,
        Never,
        |_, _, _| {
            started = true;
            Err(Reason::KernelFault)
        },
    );
    assert_eq!(run.unwrap_err(), Reason::ReplayDiverged);
    assert!(!started, "a backend started");
}
