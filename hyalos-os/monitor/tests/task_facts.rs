//! Slice 1 of `docs/plans/hyalos-kernel-engine`: `task-kernel task` prints the five lines the engine
//! admits on (C10), the first two as before, and prints nothing for a contract a live run refuses.
//! The expected values are framed here from `RECORD.md`, so the test does not trust the code it
//! checks. The built `task-kernel` runs as a child with its environment cleared; nothing here reads
//! a key, boots a machine or contacts the network.

use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

/// The advisories task's guest, as `advisories_evidence.rs` names it.
const GUEST: &str = "../spikes/438/guests/micropython.wasm";
const MAGIC: &[u8] = b"hyalos.inputs/2\n";
const PROFILE: &[u8] = b"hyalos.profile/2";

fn source(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
}

/// A framed inputs file's records (`hyalos-os/RECORD.md`, the inputs file).
fn records(framed: &[u8]) -> Vec<Vec<u8>> {
    let take = |at: usize| u32::from_be_bytes(framed[at..at + 4].try_into().unwrap()) as usize;
    let mut at = MAGIC.len();
    assert_eq!(&framed[..at], MAGIC);
    let count = take(at);
    at += 4;
    let mut out = Vec::new();
    for _ in 0..count {
        let len = take(at);
        out.push(framed[at + 4..at + 4 + len].to_vec());
        at += 4 + len;
    }
    assert_eq!(at, framed.len());
    out
}

fn frame(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    out.extend((records.len() as u32).to_be_bytes());
    for record in records {
        out.extend((record.len() as u32).to_be_bytes());
        out.extend(record);
    }
    out
}

/// Version 4's frame under `tag`, over `records` (`RECORD.md`, "Task identity").
fn by_hand(tag: &[u8], guest: &[u8], records: &[Vec<u8>]) -> String {
    let mut framed = Sha256::new();
    framed.update(tag);
    framed.update((PROFILE.len() as u64).to_be_bytes());
    framed.update(PROFILE);
    framed.update(Sha256::digest(guest));
    framed.update((records.len() as u64).to_be_bytes());
    for record in records {
        framed.update((record.len() as u64).to_be_bytes());
        framed.update(record);
    }
    framed
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A scratch inputs file, removed on drop.
struct Inputs(PathBuf);

impl Drop for Inputs {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

impl Inputs {
    fn new(label: &str, records: &[Vec<u8>]) -> Self {
        let path = std::env::temp_dir().join(format!(
            "hyalos-engine-task-{label}-{}.inputs",
            std::process::id()
        ));
        fs::write(&path, frame(records)).unwrap();
        Self(path)
    }
}

fn task(inputs: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_task-kernel"))
        .arg("task")
        .arg(source(GUEST))
        .arg(inputs)
        .env_clear()
        .output()
        .unwrap()
}

fn advisories() -> Vec<Vec<u8>> {
    records(&fs::read(source("tasks/advisories/fetched.input")).unwrap())
}

fn lines(output: &Output) -> Vec<String> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout.clone())
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

#[test]
fn engine_1_1_task_prints_the_five_fact_lines_in_order() {
    let guest = fs::read(source(GUEST)).unwrap();
    let inputs = advisories();
    let printed = lines(&task(&source("tasks/advisories/fetched.input")));
    // The advisories contract names two code records: the SDK and the script.
    let guest_hash: String = Sha256::digest(&guest)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        printed,
        [
            by_hand(b"hyalos.task/5", &guest, &inputs),
            format!("guest {guest_hash}"),
            format!(
                "program {}",
                by_hand(b"hyalos.program/1", &guest, &inputs[..3])
            ),
            "may_touch 1".to_string(),
            "questions 17".to_string(),
        ]
    );
}

/// The slice's dry run: one byte of the last data record changed leaves the program and changes
/// the task.
#[test]
fn engine_s_02_3_e2_task_prints_the_same_program_over_changed_data() {
    let mut inputs = advisories();
    let before = lines(&task(&source("tasks/advisories/fetched.input")));
    let last = inputs.last_mut().unwrap();
    last[0] ^= 1;
    let changed = Inputs::new("s-02-3-e2", &inputs);
    let after = lines(&task(&changed.0));
    assert_eq!(before[2], after[2], "the program digest");
    assert_ne!(before[0], after[0], "the task identity");
    assert_eq!(before[1..], after[1..]);
}

#[test]
fn engine_s_02_3_e1_task_prints_another_program_for_a_changed_code_record() {
    let mut inputs = advisories();
    let before = lines(&task(&source("tasks/advisories/fetched.input")));
    // Record 2 is the script, the second code record.
    inputs[2][0] ^= 1;
    let changed = Inputs::new("s-02-3-e1", &inputs);
    let after = lines(&task(&changed.0));
    assert_ne!(before[2], after[2], "the program digest");
    assert_ne!(before[0], after[0], "the task identity");
}

fn refused(label: &str, contract: &[u8]) {
    let mut inputs = advisories();
    inputs[0] = contract.to_vec();
    let file = Inputs::new(label, &inputs);
    let output = task(&file.0);
    assert_eq!(output.status.code(), Some(1), "{label}");
    assert!(output.stdout.is_empty(), "{label}: no fact line");
}

#[test]
fn engine_1_2_task_prints_nothing_for_a_contract_that_does_not_parse() {
    let contract = String::from_utf8(advisories()[0].clone()).unwrap();
    // A space after the first brace: the same grants, not canonical bytes.
    refused("1-2-spaced", contract.replacen('{', "{ ", 1).as_bytes());
    refused("1-2-empty", b"");
}

#[test]
fn engine_1_2_task_prints_nothing_for_a_contract_granting_two_kinds() {
    let contract = String::from_utf8(advisories()[0].clone()).unwrap();
    assert_eq!(contract.matches("\"may_touch\":[1]").count(), 1);
    let both = contract.replace("\"may_touch\":[1]", "\"may_touch\":[0,1]");
    refused("1-2-two-kinds", both.as_bytes());
}

#[test]
fn engine_1_1_task_prints_may_touch_none_for_a_contract_granting_none() {
    let contract = String::from_utf8(advisories()[0].clone()).unwrap();
    let mut inputs = advisories();
    inputs[0] = contract
        .replace("\"may_touch\":[1]", "\"may_touch\":[]")
        .into_bytes();
    let file = Inputs::new("1-1-none", &inputs);
    let printed = lines(&task(&file.0));
    assert_eq!(printed.len(), 5);
    assert_eq!(printed[3], "may_touch none");
}
