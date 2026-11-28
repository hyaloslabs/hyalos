//! The generated SDK and a hand-written one under the monitor (Slice 7 of
//! `docs/plans/hyalos-kernel-capsules`: 7.3's keyword run and S-09.3.e2). Each frames a contract,
//! an SDK and a script as a version 5 input with `code` 2 and runs the committed MicroPython guest
//! through `execute_as(5, …)` with the stand-in model, on the process backend and, where KVM is
//! usable, with the kernel image: `HYALOS_REQUIRE_KVM` turns a host without KVM into a failure.

use super::*;
use crate::abi_tests::{Outcome, on_both_with};
use crate::profile_tests::kvm_backend;
use std::path::{Path, PathBuf};
use std::process::Command;

const MICROPYTHON: &str = "spikes/438/guests/micropython.wasm";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed(path: &str) -> Vec<u8> {
    fs::read(repo().join(path)).unwrap()
}

/// A corpus contract with `code` 0 changed to `code` 2: the SDK and the script follow it.
fn with_code_2(contract: &[u8]) -> Vec<u8> {
    let text = String::from_utf8(contract.to_vec()).unwrap();
    assert_eq!(text.matches(r#""code":0"#).count(), 1);
    let changed = text.replace(r#""code":0"#, r#""code":2"#).into_bytes();
    assert!(hyalos_audit::Contract::parse(&changed).is_some());
    changed
}

/// The SDK `generate.py` writes for `contract`. A host where `python3` cannot run fails the test.
fn generated(contract: &[u8], label: &str) -> Vec<u8> {
    let dir = env::temp_dir().join(format!("generate-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (input, out) = (dir.join("contract"), dir.join("sdk.py"));
    fs::write(&input, contract).unwrap();
    let ran = Command::new("python3")
        .arg("-I")
        .arg(repo().join("hyalos-os/generate/generate.py"))
        .arg(&input)
        .arg(&out)
        .status()
        .unwrap_or_else(|_| panic!("python3 is required"));
    assert!(ran.success(), "the generator refused the contract");
    let sdk = fs::read(&out).unwrap();
    let _ = fs::remove_dir_all(&dir);
    sdk
}

/// A version 5 run of the MicroPython guest over contract, SDK, script and data, on both backends.
fn run(test: &str, contract: Vec<u8>, sdk: Vec<u8>, script: &[u8], data: &[&[u8]]) -> Outcome {
    let mut inputs = vec![contract, sdk, script.to_vec()];
    inputs.extend(data.iter().map(|d| d.to_vec()));
    on_both_with(&kvm_backend(test), 5, &committed(MICROPYTHON), inputs)
}

/// 7.3: a schema named `class` is `task.ask.class_` in the generated SDK, which imports and runs
/// under MicroPython to a result on each backend.
#[test]
fn capsules_7_3_a_keyword_schema_runs_as_class_under_micropython() {
    let contract = with_code_2(&committed("hyalos-os/tasks/corpus/good/keyword-class"));
    let sdk = generated(&contract, "7-3");
    assert!(
        String::from_utf8(sdk.clone())
            .unwrap()
            .contains("    def class_(self, question):\n"),
        "the SDK has no class_"
    );
    let script =
        b"from hyalos import task\ntask.finish(task.ask.class_(\"fix a crash in read\"))\n";
    let outcome = run("capsules_7_3", contract, sdk, script, &[]);
    let bytes = outcome
        .as_ref()
        .unwrap_or_else(|r| panic!("refused: {r:?}"));
    // Reading a version 5 record needs a `test-trust` build, so the written bytes are parsed.
    let t: Transcript = serde_json::from_slice(bytes).unwrap();
    // The stand-in model labels "fix a crash in read" `bug` (choice 0) at seed 0.
    assert_eq!(unhex(&t.result_hex).unwrap(), b"bug");
    assert_eq!(t.answers.len(), 1);
}

/// S-09.3.e2: a hand-written SDK that asks an ungranted schema through the raw import is refused
/// `UnknownSchema` by the monitor on each backend.
#[test]
fn capsules_s_09_3_e2_a_hand_written_sdk_asking_an_ungranted_schema_is_refused() {
    let contract = with_code_2(&committed("hyalos-os/tasks/corpus/good/keyword-class"));
    let sdk = committed("hyalos-os/monitor/tests/fixtures/hand_written_sdk.py");
    let script = b"from hyalos import task\ntask.finish(str(task.ask.ungranted(\"q\")))\n";
    assert_eq!(
        run("capsules_s_09_3_e2", contract, sdk, script, &[]),
        Err(Reason::UnknownSchema)
    );
}
