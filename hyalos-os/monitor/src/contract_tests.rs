//! The contract and record version 5 (Slice 3 of `docs/plans/hyalos-kernel-capsules`: S-02.1's
//! guest side, S-02.3, S-02.5, S-03.2, S-03.3, S-04.3, S-06.2, S-07.4, 3.1 and 3.2; ADR-0138).
//!
//! Runs go through `abi_tests::on_both_with`, on the process backend and, where KVM is usable, with
//! the kernel image: `HYALOS_REQUIRE_KVM` turns a host without KVM into a failure. Before
//! `hyalos.abi/2` was pinned reading a version 5 record needed a `test-trust` build, so the tests
//! that read one were built only there, and still are. Slice 11's pin tests (S-08.2.e1, 11.1, 11.2,
//! 11.5 and 11.6) are at the end.

use super::*;
use crate::abi_tests::{Outcome, on_both_with};
use crate::inputs_tests::fixture_lines;
use crate::profile_tests::kvm_backend;
use hyalos_audit::{Contract, TranscriptError};
use serde_json::Value;
use std::path::{Path, PathBuf};
#[cfg(feature = "test-trust")]
use std::process::Command;

/// The SHA-256 of the committed version 5 digest guest, asserted whenever it is loaded.
const DIGEST_V5_SHA256: &str = "9da01e051aee69c35afd48712eab299be1847a9bbbe830a658d13faa7d331e0a";

/// The guest of the committed `script.record`: it returns an empty result and asks nothing.
const SCRIPT_GUEST: &str = "(call $ret (i32.const 0) (i32.const 0))";

/// A guest that reads data record 1 and sends its bytes, exactly, as its one effect.
const ECHO_GUEST: &str = "(local $n i32)
    (local.set $n (call $read (i32.const 1) (i32.const 0) (i32.const 65536)))
    (drop (call $effect (i32.const 0) (i32.const 0) (local.get $n)))
    (call $ret (i32.const 0) (i32.const 0))";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn committed(path: &str) -> Vec<u8> {
    fs::read(root().join(path)).unwrap()
}

/// The digest contract, as committed: canonical bytes with no newline.
fn digest_contract() -> Vec<u8> {
    committed("tasks/digest/contract")
}

/// The committed version 5 digest guest, its hash checked against the pin.
fn digest_v5() -> Vec<u8> {
    let guest = committed("guest/digest-v5.wasm");
    assert_eq!(sha(&guest), DIGEST_V5_SHA256, "digest-v5.wasm has changed");
    guest
}

/// The issue fixture's 40 lines, each one data record.
fn issues() -> Vec<Vec<u8>> {
    fixture_lines(&root().join("evidence/fixtures/issues.tsv"))
}

/// The digest contract with one field's text replaced.
pub(crate) fn digest_contract_with(from: &str, to: &str) -> Vec<u8> {
    let text = String::from_utf8(digest_contract()).unwrap();
    assert_eq!(text.matches(from).count(), 1, "{from}");
    text.replace(from, to).into_bytes()
}

/// A contract built from its `asks` list and `questions` field, every other field the digest
/// contract's.
fn contract(asks: &str, questions: &str) -> Vec<u8> {
    format!(
        r#"{{"asks":[{asks}],"may_touch":[0],{questions}"code":0,"accepts":{{"records":200,"record_bytes":16384,"bytes":3276800}},"returns":{{"bytes":4096}}}}"#
    )
    .into_bytes()
}

/// A version 5 run of `wasm` over these inputs on both backends.
fn run_v5(test: &str, wasm: &[u8], inputs: Vec<Vec<u8>>) -> Outcome {
    on_both_with(&kvm_backend(test), 5, wasm, inputs)
}

/// A run's transcript, which must have ended with `return`.
fn transcript(outcome: &Outcome) -> Transcript {
    let bytes = outcome
        .as_ref()
        .unwrap_or_else(|r| panic!("refused: {r:?}"));
    serde_json::from_slice(bytes).unwrap()
}

#[cfg(feature = "test-trust")]
/// The inputs of the committed `script.record`: the digest contract with `code` 1, a one-record
/// script and one data record.
fn script_inputs() -> Vec<Vec<u8>> {
    vec![
        digest_contract_with(r#""code":0"#, r#""code":1"#),
        b"print(\"ok\")\n".to_vec(),
        b"457\tfix a crash in read".to_vec(),
    ]
}

/// The inputs of the committed `digest.record`: the digest contract, then the 40 issue lines.
pub(crate) fn digest_inputs() -> Vec<Vec<u8>> {
    [vec![digest_contract()], issues()].concat()
}

#[cfg(feature = "test-trust")]
/// The two committed version 5 records, as `run` writes a record.
fn made_v5_records() -> [(&'static str, Vec<u8>); 2] {
    let write = |guest: &[u8], inputs: Vec<Vec<u8>>| {
        let t = execute_as(
            5,
            &Backend::Process,
            guest,
            inputs,
            Mode::Record { seed: 0 },
        )
        .unwrap();
        serde_json::to_vec_pretty(&t).unwrap()
    };
    [
        ("digest.record", write(&digest_v5(), digest_inputs())),
        (
            "script.record",
            write(
                &wat::parse_str(with_run(SCRIPT_GUEST)).unwrap(),
                script_inputs(),
            ),
        ),
    ]
}

/// Writes `audit/tests/v5/digest.record` and `script.record`. Run once with `--ignored` in a
/// `test-trust` build, then committed; the tests below read the committed bytes.
#[cfg(feature = "test-trust")]
#[test]
#[ignore]
fn capsules_3_make_v5_records() {
    let dir = root().join("audit/tests/v5");
    fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in made_v5_records() {
        fs::write(dir.join(name), &bytes).unwrap();
        println!("{name} {}", sha(&bytes));
    }
}

/// A committed version 5 record's bytes.
#[cfg(feature = "test-trust")]
fn v5_record(name: &str) -> Vec<u8> {
    committed(&format!("audit/tests/v5/{name}"))
}

/// A record's JSON with one change made to it.
#[cfg(feature = "test-trust")]
fn changed(bytes: &[u8], change: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value: Value = serde_json::from_slice(bytes).unwrap();
    change(&mut value);
    serde_json::to_vec_pretty(&value).unwrap()
}

/// One byte of a record's input `index` flipped, in memory.
#[cfg(feature = "test-trust")]
fn one_input_byte_changed(name: &str, index: usize) -> Vec<u8> {
    changed(&v5_record(name), |record| {
        let mut input = unhex(record["inputs_hex"][index].as_str().unwrap()).unwrap();
        input[0] ^= 1;
        record["inputs_hex"][index] = Value::String(hex(&input));
    })
}

#[cfg(feature = "test-trust")]
const TASK_MISMATCH: &str = "this record's task is not the one its guest and inputs give";

// S-02.1, guest side: every byte of a data record reaches the guest.

fn echoed(test: &str, data: &[u8]) {
    let outcome = run_v5(
        test,
        &wat::parse_str(with_run(ECHO_GUEST)).unwrap(),
        vec![digest_contract(), data.to_vec()],
    );
    let t = transcript(&outcome);
    assert_eq!(t.effects.len(), 1);
    assert_eq!(unhex(&t.effects[0].body_hex).unwrap(), data);
}

#[test]
fn capsules_s_02_1_e1_a_script_of_several_lines_keeps_every_newline_guest() {
    echoed(
        "capsules_s_02_1_e1",
        b"import sdk\n\nfor issue in sdk.data():\n    print(issue)\n",
    );
}

#[test]
fn capsules_s_02_1_e2_an_empty_record_is_kept_guest() {
    echoed("capsules_s_02_1_e2", b"");
}

#[test]
fn capsules_s_02_1_e3_bytes_that_are_not_utf8_come_back_the_same_guest() {
    echoed("capsules_s_02_1_e3", &[0xff, 0xfe, 0x00, 0x80, b'\n', 0xc3]);
}

// S-02.3: a version 5 record names `hyalos.abi/2`.

#[test]
fn capsules_s_02_3_e1_a_run_under_abi_2_writes_version_5_naming_it() {
    let outcome = run_v5("capsules_s_02_3_e1", &digest_v5(), digest_inputs());
    let t = transcript(&outcome);
    assert_eq!(t.version, 5);
    assert_eq!(t.abi.as_deref(), Some("hyalos.abi/2"));
    let written: Value = serde_json::from_slice(outcome.as_ref().unwrap()).unwrap();
    assert_eq!(written["abi"], "hyalos.abi/2");
    assert_eq!(
        t.task,
        task_v5(
            hyalos_profile::CURRENT.name,
            &t.guest_sha256,
            &digest_inputs()
        )
        .unwrap()
    );
}

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_02_3_e2_a_version_5_record_without_its_abi_is_refused() {
    let removed = changed(&v5_record("digest.record"), |record| {
        record.as_object_mut().unwrap().remove("abi");
    });
    assert_eq!(
        read_transcript(&removed).unwrap_err(),
        TranscriptError::Refused("a version 5 record must name hyalos.abi/2".into())
    );
    let other = changed(&v5_record("digest.record"), |record| {
        record["abi"] = Value::String("hyalos.abi/1".into());
    });
    assert!(matches!(
        read_transcript(&other),
        Err(TranscriptError::Refused(_))
    ));
}

// S-02.5: versions 1 to 4 read, audit and replay as before.

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_02_5_e1_every_committed_record_reads_audits_and_replays_as_before() {
    let kvm = kvm_backend("capsules_s_02_5_e1");
    let guest = committed("guest/digest.wasm");
    let slice5 = "evidence/out/two-machines-slice5";
    let mut versions = Vec::new();
    for (dir, keys, legacy) in [
        ("two-machines", slice5, true),
        ("two-machines-slice5", slice5, true),
        (
            "two-machines-record",
            "evidence/out/two-machines-record",
            false,
        ),
        (
            "two-machines-canary",
            "evidence/out/two-machines-canary",
            false,
        ),
    ] {
        let path = format!("evidence/out/{dir}/record.json");
        let t = read_transcript(&committed(&path)).unwrap();
        assert_eq!(t.abi, None, "{dir}");
        versions.push(t.version);
        for backend in [Some(&Backend::Process), kvm.as_ref()]
            .into_iter()
            .flatten()
        {
            replay(backend, &guest, &t).unwrap_or_else(|r| panic!("{dir}: {r:?}"));
        }
        let mut command = Command::new(program());
        command
            .arg("audit")
            .arg(&path)
            .args(["evidence/ledger", "--operator-public"])
            .arg(format!("{slice5}/operator.pub"))
            .arg("--notary-public")
            .arg(format!("{keys}/notary.pub"))
            .args(["--guest", "guest/digest.wasm"])
            .current_dir(root())
            .env_clear()
            .env("PATH", env::var("PATH").unwrap())
            .env("HYALOS_TRUST_LOG_DIR", "evidence/ledger")
            .env("HYALOS_TRUST_LOG_KEY", "audit/tests/golden/log.pub");
        if legacy {
            command.arg("--legacy-v1");
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{dir}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            output.stdout,
            committed(&format!(
                "audit/tests/golden/evidence-out-{dir}-record.json.report"
            )),
            "{dir}"
        );
    }
    assert_eq!(versions, [1, 1, 2, 3]);
}

/// A version 4 record of the digest guest over the issue fixture, built in the test.
fn v4_record() -> Transcript {
    execute_as(
        4,
        &Backend::Process,
        &committed("guest/digest.wasm"),
        issues(),
        Mode::Record { seed: 0 },
    )
    .unwrap()
}

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_02_5_e2_a_version_4_record_relabelled_5_is_refused() {
    let mut relabelled = v4_record();
    relabelled.version = 5;
    relabelled.abi = Some("hyalos.abi/2".into());
    assert_eq!(
        read_transcript(&serde_json::to_vec_pretty(&relabelled).unwrap()).unwrap_err(),
        TranscriptError::Refused(TASK_MISMATCH.into())
    );
}

#[test]
fn capsules_s_02_5_e4_a_version_4_record_holding_an_abi_field_is_refused() {
    let t = v4_record();
    let bytes = serde_json::to_vec_pretty(&t).unwrap();
    assert!(read_transcript(&bytes).is_ok());
    let mut with_abi = t;
    with_abi.abi = Some("hyalos.abi/1".into());
    assert_eq!(
        read_transcript(&serde_json::to_vec_pretty(&with_abi).unwrap()).unwrap_err(),
        TranscriptError::Refused("unknown field `abi` in a version 4 record".into())
    );
}

// S-03.2 and S-03.3: the task identity covers every input byte.

/// The `task_v5` identity of `digest.record`, computed once and pinned.
#[cfg(feature = "test-trust")]
const DIGEST_TASK: &str = "dcc5774b97c92496b793f22e9297fea9066aa41ff9475692940c00f60a770877";

/// design.md §2.4's framing, by hand: never through `task_v5` or `framed_task`.
#[cfg(feature = "test-trust")]
fn by_hand(profile: &str, guest_sha256: &str, inputs: &[Vec<u8>]) -> String {
    use sha2::{Digest, Sha256};
    let mut framed = Sha256::new();
    framed.update(b"hyalos.task/5");
    framed.update((profile.len() as u64).to_be_bytes());
    framed.update(profile.as_bytes());
    framed.update(unhex(guest_sha256).unwrap());
    framed.update((inputs.len() as u64).to_be_bytes());
    for input in inputs {
        framed.update((input.len() as u64).to_be_bytes());
        framed.update(input);
    }
    hex(&framed.finalize())
}

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_03_2_e1_the_written_record_is_accepted() {
    let t = read_transcript(&v5_record("digest.record")).unwrap();
    assert_eq!((t.version, t.abi.as_deref()), (5, Some("hyalos.abi/2")));
    assert_eq!(t.guest_sha256, DIGEST_V5_SHA256);
    assert_eq!(unhex(&t.inputs_hex[0]).unwrap(), digest_contract());
    assert_eq!(t.inputs_hex.len(), 41);
    assert_eq!(t.task, DIGEST_TASK);
    // The committed bytes are the ones the generator writes today.
    assert_eq!(made_v5_records()[0].1, v5_record("digest.record"));
    assert!(read_transcript(&v5_record("script.record")).is_ok());
}

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_03_2_e2_task_prints_the_guest_hash_beside_the_v5_identity() {
    let dir = env::temp_dir().join(format!("hyalos-capsules-s-03-2-e2-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let framed = dir.join("digest.inputs");
    fs::write(&framed, crate::inputs::frame(&digest_inputs())).unwrap();
    let output = Command::new(program())
        .arg("task")
        .arg(root().join("guest/digest-v5.wasm"))
        .arg(&framed)
        .env_clear()
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // The first two lines as before; the engine's three facts after them (Slice 1 of
    // docs/plans/hyalos-kernel-engine).
    let printed = String::from_utf8(output.stdout).unwrap();
    let guest = format!("guest {DIGEST_V5_SHA256}");
    let program = format!(
        "program {}",
        hyalos_audit::program_digest(DIGEST_V5_SHA256, &digest_inputs()).unwrap()
    );
    assert_eq!(
        printed.lines().collect::<Vec<_>>(),
        [
            DIGEST_TASK,
            guest.as_str(),
            program.as_str(),
            "may_touch 0",
            "questions 200"
        ]
    );
    assert_eq!(
        by_hand(
            hyalos_profile::CURRENT.name,
            DIGEST_V5_SHA256,
            &digest_inputs()
        ),
        DIGEST_TASK
    );
}

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_03_3_e1_one_changed_byte_of_the_script_is_refused() {
    assert_eq!(
        read_transcript(&one_input_byte_changed("script.record", 1)).unwrap_err(),
        TranscriptError::Refused(TASK_MISMATCH.into())
    );
}

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_03_3_e2_one_changed_byte_of_the_contract_is_refused() {
    assert_eq!(
        read_transcript(&one_input_byte_changed("digest.record", 0)).unwrap_err(),
        TranscriptError::Refused(TASK_MISMATCH.into())
    );
}

#[cfg(feature = "test-trust")]
#[test]
fn capsules_s_03_3_e3_one_changed_byte_of_a_data_record_is_refused() {
    assert_eq!(
        read_transcript(&one_input_byte_changed("digest.record", 7)).unwrap_err(),
        TranscriptError::Refused(TASK_MISMATCH.into())
    );
}

// S-04.3: the run starts only if record 0 is a canonical contract.

/// Bytes that are not a module: a guest that loaded would end `InvalidModule`, so `BadContract`
/// shows the run was refused before the guest loaded.
const NOT_A_MODULE: &[u8] = b"not a module";

fn refused_before_loading(test: &str, inputs: Vec<Vec<u8>>) {
    assert_eq!(run_v5(test, NOT_A_MODULE, inputs), Err(Reason::BadContract));
}

#[test]
fn capsules_s_04_3_e1_no_contract_record_is_bad_contract() {
    refused_before_loading("capsules_s_04_3_e1", vec![]);
}

#[test]
fn capsules_s_04_3_e2_a_contract_with_its_fields_reordered_is_bad_contract() {
    refused_before_loading(
        "capsules_s_04_3_e2",
        vec![committed("tasks/corpus/bad/not-canonical")],
    );
}

#[test]
fn capsules_s_04_3_e3_a_contract_with_an_unknown_field_is_bad_contract() {
    refused_before_loading(
        "capsules_s_04_3_e3",
        vec![committed("tasks/corpus/bad/unknown-field")],
    );
}

#[test]
fn capsules_s_04_3_e4_the_digest_contract_as_committed_starts_the_run() {
    let t = transcript(&run_v5("capsules_s_04_3_e4", &digest_v5(), digest_inputs()));
    assert_eq!(unhex(&t.result_hex).unwrap(), b"ok 40");
    assert_eq!(t.answers.len(), 40);
    assert_eq!(t.effects.len(), 1);
}

#[test]
fn capsules_s_04_3_e5_another_contract_gives_no_digest() {
    let other = digest_contract_with(r#""questions":200"#, r#""questions":0"#);
    assert!(Contract::parse(&other).is_some());
    let t = transcript(&run_v5(
        "capsules_s_04_3_e5",
        &digest_v5(),
        [vec![other], issues()].concat(),
    ));
    assert_eq!(t.result_hex, "");
    assert!(t.answers.is_empty());
    assert!(t.effects.is_empty());
}

// S-06.2 and S-07.4: a contract outside its types or limits is refused before the guest loads.

fn bad_contract(test: &str, contract: Vec<u8>) {
    assert_eq!(
        Contract::parse(&contract),
        None,
        "{}",
        String::from_utf8_lossy(&contract)
    );
    refused_before_loading(test, vec![contract]);
}

#[test]
fn capsules_s_06_2_e1_a_free_text_answer_type_is_refused() {
    bad_contract(
        "capsules_s_06_2_e1",
        contract(
            r#"{"id":0,"name":"summary","type":"text"}"#,
            r#""questions":1,"#,
        ),
    );
}

#[test]
fn capsules_s_06_2_e2_an_integer_from_5_to_1_is_refused() {
    bad_contract(
        "capsules_s_06_2_e2",
        contract(
            r#"{"id":0,"name":"severity","type":"int","min":5,"max":1}"#,
            r#""questions":1,"#,
        ),
    );
}

#[test]
fn capsules_s_06_2_e3_a_choice_list_repeating_a_choice_is_refused() {
    bad_contract(
        "capsules_s_06_2_e3",
        contract(
            r#"{"id":0,"name":"pick","type":"choice","choices":["a","a"]}"#,
            r#""questions":1,"#,
        ),
    );
}

#[test]
fn capsules_s_06_2_e4_an_empty_choice_list_is_refused() {
    bad_contract(
        "capsules_s_06_2_e4",
        contract(
            r#"{"id":0,"name":"pick","type":"choice","choices":[]}"#,
            r#""questions":1,"#,
        ),
    );
}

#[test]
fn capsules_s_06_2_e5_an_integer_from_0_to_2_pow_31_is_bad_contract() {
    bad_contract(
        "capsules_s_06_2_e5",
        contract(
            r#"{"id":0,"name":"count","type":"int","min":0,"max":2147483648}"#,
            r#""questions":1,"#,
        ),
    );
}

const CLASSIFY: &str =
    r#"{"id":0,"name":"classify","type":"choice","choices":["bug","feature","security","other"]}"#;

#[test]
fn capsules_s_07_4_e1_a_limit_of_200_starts_the_run() {
    let at_ceiling = contract(CLASSIFY, r#""questions":200,"#);
    assert_eq!(at_ceiling, digest_contract());
    assert_eq!(hyalos_audit::QUESTION_CEILING, 200);
    let outcome = run_v5(
        "capsules_s_07_4_e1",
        &wat::parse_str(with_run(SCRIPT_GUEST)).unwrap(),
        vec![at_ceiling],
    );
    assert_eq!(transcript(&outcome).result_hex, "");
}

#[test]
fn capsules_s_07_4_e2_a_contract_declaring_no_limit_is_bad_contract() {
    bad_contract("capsules_s_07_4_e2", contract(CLASSIFY, ""));
}

#[test]
fn capsules_s_07_4_e3_a_limit_of_201_is_bad_contract() {
    bad_contract(
        "capsules_s_07_4_e3",
        contract(CLASSIFY, r#""questions":201,"#),
    );
}

// 3.1: the corpus.

/// The corpus files in `good/` or `bad/`, by name.
fn corpus(kind: &str) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = fs::read_dir(root().join("tasks/corpus").join(kind))
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.file_name().into_string().unwrap(),
                fs::read(entry.path()).unwrap(),
            )
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no {kind} corpus files");
    files
}

#[test]
fn capsules_3_1_every_good_corpus_file_parses_and_every_bad_one_is_refused() {
    for (name, bytes) in corpus("good") {
        assert!(Contract::parse(&bytes).is_some(), "good/{name}");
        assert_eq!(
            bytes.last(),
            Some(&b'}'),
            "good/{name} ends with no newline"
        );
    }
    for (name, bytes) in corpus("bad") {
        assert_eq!(Contract::parse(&bytes), None, "bad/{name}");
    }
}

/// Each corpus `<field>`'s path, as 3.1's pairing table states it.
const PATHS: [(&str, &str); 19] = [
    ("asks", "asks"),
    ("id", "asks[1].id"),
    ("name", "asks[1].name"),
    ("int-lo", "asks[1].min"),
    ("int-max", "asks[1].max"),
    ("int-min", "asks[1].min"),
    ("choice", "asks[0].choices"),
    ("choice-name", "asks[0].choices["),
    ("questions", "questions"),
    ("code", "code"),
    ("records", "accepts.records"),
    ("record-bytes", "accepts.record_bytes"),
    ("bytes", "accepts.bytes"),
    ("returns", "returns.bytes"),
    ("size", "asks"),
    ("prompt", "asks[1].prompt"),
    ("keyword", "asks"),
    ("touch", "may_touch"),
    ("kinds", "may_touch"),
];

/// A corpus file's `<field>`: its name without its last `-` segment.
fn field(name: &str) -> &str {
    name.rsplit_once('-').map_or(name, |(field, _)| field)
}

/// The shallowest paths at which two JSON values differ: an array of another length differs at
/// the array, and a key in only one object differs at that key.
fn differences(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    let at = |key: &str| {
        if path.is_empty() {
            key.to_string()
        } else {
            format!("{path}.{key}")
        }
    };
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let mut keys: Vec<&String> = x.keys().chain(y.keys()).collect();
            keys.sort();
            keys.dedup();
            for key in keys {
                match (x.get(key), y.get(key)) {
                    (Some(u), Some(v)) => differences(u, v, &at(key), out),
                    _ => out.push(at(key)),
                }
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (u, v)) in x.iter().zip(y).enumerate() {
                differences(u, v, &format!("{path}[{i}]"), out);
            }
        }
        _ if a == b => {}
        _ => out.push(path.to_string()),
    }
}

/// Asserts `b` differs from `a` at exactly one path, at or inside `field`'s path in the table.
fn one_path_apart(a: &[u8], b: &[u8], name: &str) {
    let field = field(name);
    let (_, want) = PATHS
        .iter()
        .find(|(f, _)| *f == field)
        .unwrap_or_else(|| panic!("{name}: no path for {field}"));
    let mut found = Vec::new();
    differences(
        &serde_json::from_slice(a).unwrap(),
        &serde_json::from_slice(b).unwrap(),
        "",
        &mut found,
    );
    assert_eq!(found.len(), 1, "{name}: {found:?}");
    let path = &found[0];
    let inside = path == want
        || (!want.ends_with('[')
            && (path.starts_with(&format!("{want}.")) || path.starts_with(&format!("{want}["))))
        || (want.ends_with('[') && path.starts_with(want));
    assert!(inside, "{name}: differs at {path}, not {want}");
}

#[test]
fn capsules_3_1_every_bad_corpus_file_has_a_good_twin() {
    let base = committed("tasks/corpus/base");
    assert!(Contract::parse(&base).is_some(), "the base parses");
    let good = corpus("good");
    for (name, bytes) in &good {
        one_path_apart(&base, bytes, name);
    }
    for (name, bytes) in corpus("bad") {
        match name.as_str() {
            "not-canonical" => {
                let mut found = Vec::new();
                differences(
                    &serde_json::from_slice(&base).unwrap(),
                    &serde_json::from_slice(&bytes).unwrap(),
                    "",
                    &mut found,
                );
                assert!(found.is_empty(), "not-canonical: {found:?}");
                assert_ne!(bytes, base);
            }
            "unknown-field" => {
                let base: Value = serde_json::from_slice(&base).unwrap();
                let mut found = Vec::new();
                differences(
                    &base,
                    &serde_json::from_slice(&bytes).unwrap(),
                    "",
                    &mut found,
                );
                assert_eq!(found.len(), 1, "unknown-field: {found:?}");
                assert!(base.get(&found[0]).is_none(), "the extra key is new");
            }
            _ => {
                let twins: Vec<_> = good
                    .iter()
                    .filter(|(g, _)| field(g) == field(&name))
                    .collect();
                assert_eq!(twins.len(), 1, "bad/{name} has no one good twin");
                let (_, twin) = twins[0];
                assert!(Contract::parse(twin).is_some());
                one_path_apart(twin, &bytes, &name);
            }
        }
    }
}

// Slice 1 of `docs/plans/hyalos-kernel-connectors`: the chat kind's corpus files and S-02.3.

#[test]
fn connectors_1_4_the_chat_kinds_corpus_files_follow_the_twin_rule() {
    let mine = |kind: &str| -> Vec<(String, Vec<i32>)> {
        corpus(kind)
            .into_iter()
            .filter(|(name, _)| ["touch", "kinds"].contains(&field(name)))
            .map(|(name, bytes)| {
                let parsed: Value = serde_json::from_slice(&bytes).unwrap();
                (
                    name,
                    serde_json::from_value(parsed["may_touch"].clone()).unwrap(),
                )
            })
            .collect()
    };
    assert_eq!(
        mine("good"),
        [
            ("kinds-both".to_string(), vec![0, 1]),
            ("touch-one".to_string(), vec![1])
        ]
    );
    assert_eq!(
        mine("bad"),
        [
            ("touch-unknown".to_string(), vec![2]),
            ("touch-unordered".to_string(), vec![1, 0])
        ]
    );
    let rows: Vec<_> = PATHS.iter().filter(|(_, p)| *p == "may_touch").collect();
    assert_eq!(rows, [&("touch", "may_touch"), &("kinds", "may_touch")]);
    let base = committed("tasks/corpus/base");
    for good in ["touch-one", "kinds-both"] {
        one_path_apart(
            &base,
            &committed(&format!("tasks/corpus/good/{good}")),
            good,
        );
    }
    let one = committed("tasks/corpus/good/touch-one");
    for bad in ["touch-unordered", "touch-unknown"] {
        one_path_apart(&one, &committed(&format!("tasks/corpus/bad/{bad}")), bad);
    }
}

/// S-02.3: a contract cannot name where an effect goes. On the process backend only, since the
/// refusal is made before either backend loads a guest (`refused_before_loading`).
#[test]
fn connectors_s_02_3_e1_a_seventh_key_naming_a_destination_is_no_contract() {
    let base = String::from_utf8(committed("tasks/corpus/good/touch-one")).unwrap();
    let key = r#""destination":"discord""#;
    // Before, after and in the middle of the six keys.
    let seventh = [
        base.replacen('{', &format!("{{{key},"), 1),
        base.replace(r#","questions":"#, &format!(r#",{key},"questions":"#)),
        format!("{},{key}}}", base.strip_suffix('}').unwrap()),
    ];
    for text in seventh {
        let keys: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(keys.as_object().unwrap().len(), 7, "{text}");
        assert_eq!(Contract::parse(text.as_bytes()), None, "{text}");
        let run = |contract: &str| {
            execute_as(
                5,
                &Backend::Process,
                NOT_A_MODULE,
                vec![contract.as_bytes().to_vec()],
                Mode::Record { seed: 0 },
            )
            .err()
        };
        assert_eq!(run(&text), Some(Reason::BadContract), "{text}");
        assert_eq!(run(&base), Some(Reason::InvalidModule), "the six keys load");
    }
}

// 3.2: the version 5 digest guest is committed beside today's.

#[test]
fn capsules_3_2_the_v5_digest_guest_is_committed_beside_digest_wasm() {
    assert_eq!(
        sha(&committed("guest/digest.wasm")),
        "62064717b126dbf2e82e83b1a72f74789d0b1ea66e34858c619d5162c7650daf"
    );
    assert_eq!(sha(&digest_v5()), DIGEST_V5_SHA256);
}

#[cfg(feature = "test-trust")]
fn program() -> PathBuf {
    let path = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("task-kernel");
    assert!(path.exists(), "the monitor is not built");
    path
}

/// 4.3: every data record and the count are inside `accepts` (4 of at most 4, 7 bytes of at most 8),
/// but together they are 28 bytes against `bytes` 24, so the run is refused `InputLimit` before the
/// guest loads. At 6 bytes each, 24 in all, the same inputs reach the guest.
#[test]
fn capsules_4_3_data_over_accepts_bytes_is_refused_input_limit() {
    let accepts = digest_contract_with(
        r#""accepts":{"records":200,"record_bytes":16384,"bytes":3276800}"#,
        r#""accepts":{"records":4,"record_bytes":8,"bytes":24}"#,
    );
    let with = |len: usize| [vec![accepts.clone()], vec![vec![b'x'; len]; 4]].concat();
    assert_eq!(
        run_v5("capsules_4_3", NOT_A_MODULE, with(7)),
        Err(Reason::InputLimit)
    );
    assert_eq!(
        run_v5("capsules_4_3", NOT_A_MODULE, with(6)),
        Err(Reason::InvalidModule)
    );
}

const TRIAGE_CONTRACT: &str = include_str!("../../tasks/triage/contract");
const ADR_0146: &str =
    include_str!("../../../docs/adr/0146-the-triage-contract-accepts-non-ascii-records.md");

/// ADR 0146's limit for `field`: the one table line whose first cell is the field's name and whose
/// second is a number, commas allowed.
fn adr_limit(field: &str) -> u32 {
    let rows: Vec<u32> = ADR_0146
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line.strip_prefix('|')?.split('|').map(str::trim).collect();
            (cells.len() > 2 && cells[0].trim_matches('`') == field)
                .then(|| cells[1].replace(',', "").parse().ok())?
        })
        .collect();
    assert_eq!(rows.len(), 1, "ADR 0146 has one {field} row");
    rows[0]
}

/// 8.3 (S-05.3): the committed triage contract's limits are ADR 0146's table, with `records` and
/// `questions` lowered to the audit's question ceiling, and `bytes` with them, should it be below
/// 200.
#[test]
fn capsules_8_3_the_triage_contract_matches_adr_0146() {
    let contract = Contract::parse(TRIAGE_CONTRACT.as_bytes()).unwrap();
    let ceiling = hyalos_audit::QUESTION_CEILING;
    let (records, questions, record_bytes) = (
        adr_limit("records"),
        adr_limit("questions"),
        adr_limit("record_bytes"),
    );
    let (records, questions, bytes) = if ceiling < 200 {
        (ceiling, ceiling, ceiling * record_bytes)
    } else {
        (records, questions, adr_limit("bytes"))
    };
    assert_eq!(contract.records, records);
    assert_eq!(contract.record_bytes, record_bytes);
    assert_eq!(contract.bytes, bytes);
    assert_eq!(contract.questions, questions);
}

/// The `bad/` corpus files whose fault is in a schema's type: its shape, bounds or prompt.
const TYPE_SHAPE_BAD: [&str; 11] = [
    "choice-0",
    "choice-17",
    "choice-name-33",
    "int-lo-6",
    "int-max-101",
    "int-max-2147483648",
    "int-min-below",
    "int-min-past",
    "prompt-513",
    "prompt-char",
    "prompt-default",
];

/// Each schema's type as `canonical_type` gives it, `{` then the schema's bytes after its name, cut
/// from the file's own text, so a file `Contract::parse` refuses still gives its types.
fn written_types(text: &str) -> Vec<String> {
    let asks = &text[text.find(r#""asks":["#).unwrap()..text.find(r#"],"may_touch""#).unwrap()];
    asks.split(r#"{"id":"#)
        .skip(1)
        .map(|schema| {
            let after_name = schema.find(r#","name":""#).unwrap() + r#","name":""#.len();
            let rest = &schema[after_name..];
            let typed = &rest[rest.find(r#"","#).unwrap() + 2..];
            format!("{{{}", &typed[..typed.rfind('}').unwrap() + 1])
        })
        .collect()
}

/// 9.1 (design.md §7 R4): the contract's type parser and the attest tool's template builder agree
/// on the shared corpus. Every good file's every schema type builds a request; every type-shape bad
/// file is refused by both.
#[test]
fn capsules_9_1_the_type_parsers_agree_on_the_corpus() {
    let binding = attest::binding(&"ab".repeat(32), 0).unwrap();
    let corpus = root().join("tasks/corpus");
    let mut good = 0;
    for entry in fs::read_dir(corpus.join("good")).unwrap() {
        let path = entry.unwrap().path();
        let contract = Contract::parse(&fs::read(&path).unwrap()).unwrap();
        for schema in &contract.asks {
            let typed = String::from_utf8(contract.canonical_type(schema.id).unwrap()).unwrap();
            assert!(
                attest::body("", &binding, &typed).is_ok(),
                "{}: {typed}",
                path.display()
            );
            good += 1;
        }
    }
    assert!(good > 0);
    for name in TYPE_SHAPE_BAD {
        let text = fs::read_to_string(corpus.join("bad").join(name)).unwrap();
        assert!(Contract::parse(text.as_bytes()).is_none(), "{name}");
        assert!(
            written_types(&text)
                .iter()
                .any(|typed| attest::body("", &binding, typed).is_err()),
            "{name}: attest::body builds every type"
        );
    }
}

// Slice 11 of `docs/plans/hyalos-kernel-capsules`: the pin, at the ceiling ADR 0140 fixed.

/// ADR 0140, read whole: its `QUESTION_CEILING = <N>` and `CALL_SECONDS = <N>` lines.
const ADR_0140: &str = include_str!("../../../docs/adr/0140-the-question-limit-ceiling.md");

/// The number that starts the text after `<name> = ` on the one line of ADR 0140 that begins so.
fn adr_0140_value(name: &str) -> String {
    let lead = format!("{name} = ");
    let lines: Vec<&str> = ADR_0140
        .lines()
        .filter_map(|line| line.strip_prefix(&lead))
        .collect();
    assert_eq!(lines.len(), 1, "ADR 0140 has no single {name} line");
    lines[0]
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect()
}

/// S-08.2.e1, constants side: `QUESTION_CEILING` and `CALL_SECONDS` equal ADR 0140's lines, and
/// the ADR is Accepted, so the constants come only from an Accepted ADR (S-08.2.e2).
#[test]
fn capsules_s_08_2_e1_the_constants_equal_adr_0140() {
    assert!(
        ADR_0140.lines().any(|line| line == "**Status:** Accepted"),
        "ADR 0140 is not Accepted"
    );
    assert_eq!(
        adr_0140_value("QUESTION_CEILING").parse::<u32>().unwrap(),
        hyalos_audit::QUESTION_CEILING
    );
    assert_eq!(
        adr_0140_value("CALL_SECONDS"),
        crate::live::CALL_SECONDS.to_string()
    );
}

/// 11.1: at the ceiling ADR 0140 fixed, a contract whose limit is the ceiling parses and one whose
/// limit is one more is `BadContract` (S-07.4 at the fixed ceiling).
#[test]
fn capsules_11_1_the_fixed_ceiling_is_accepted_and_one_more_is_bad_contract() {
    let c = hyalos_audit::QUESTION_CEILING;
    let at = contract(CLASSIFY, &format!(r#""questions":{c},"#));
    let over = contract(CLASSIFY, &format!(r#""questions":{},"#, c + 1));
    assert_eq!(Contract::parse(&at).map(|k| k.questions), Some(c));
    assert!(Contract::parse(&over).is_none());
    let guest = wat::parse_str(with_run(SCRIPT_GUEST)).unwrap();
    assert_eq!(
        transcript(&run_v5("capsules_11_1", &guest, vec![at])).result_hex,
        ""
    );
    assert_eq!(
        run_v5("capsules_11_1", &guest, vec![over]),
        Err(Reason::BadContract)
    );
}

/// 11.2: every committed version 5 record still replays on both backends after the pin, and each
/// golden version 5 record still audits to its committed `.report`. The ceiling is 200, so none
/// was re-pinned.
#[cfg(feature = "test-trust")]
#[test]
fn capsules_11_2_every_committed_v5_record_and_report_still_passes() {
    use crate::live_tests::golden_v5::{golden, verify_golden};
    let kvm = kvm_backend("capsules_11_2");
    let micropython = root().join("../spikes/438/guests/micropython.wasm");
    let script = wat::parse_str(with_run(SCRIPT_GUEST)).unwrap();
    let mut records: Vec<(String, Vec<u8>)> = vec![
        ("audit/tests/v5/digest.record".into(), digest_v5()),
        ("audit/tests/v5/script.record".into(), script),
        ("audit/tests/golden/v5/digest.record".into(), digest_v5()),
        (
            "audit/tests/golden/v5/triage.record".into(),
            fs::read(&micropython).unwrap(),
        ),
    ];
    let mut evidence: Vec<_> = fs::read_dir(root().join("evidence/contract"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "record"))
        .collect();
    evidence.sort();
    assert_eq!(evidence.len(), 9, "the Slice 8 records and largest-wide");
    for path in evidence {
        let name = path.file_name().unwrap().to_str().unwrap();
        records.push((
            format!("evidence/contract/{name}"),
            fs::read(&micropython).unwrap(),
        ));
    }
    for (path, guest) in &records {
        let t = read_transcript(&committed(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(t.version, 5, "{path}");
        for backend in [Some(&Backend::Process), kvm.as_ref()]
            .into_iter()
            .flatten()
        {
            replay(backend, guest, &t).unwrap_or_else(|r| panic!("{path}: {r:?}"));
        }
    }
    for (name, guest) in [
        ("digest", root().join("guest/digest-v5.wasm")),
        ("triage", micropython),
    ] {
        let record = golden(&format!("{name}.record"));
        let output = verify_golden(&record, &golden("replies"), &guest);
        assert_eq!(
            output.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            output.stdout,
            fs::read(golden(&format!("{name}.record.report"))).unwrap(),
            "{name}"
        );
    }
}

/// 11.5: `digest-v5.wasm` embeds the committed digest contract's canonical bytes exactly once.
#[test]
fn capsules_11_5_the_digest_guest_holds_the_committed_digest_contract() {
    let (guest, contract) = (digest_v5(), digest_contract());
    let at = guest
        .windows(contract.len())
        .filter(|w| *w == contract.as_slice())
        .count();
    assert_eq!(at, 1);
}

/// 11.6: with C the audit's `QUESTION_CEILING`, the triage contract's limits are ADR 0146's rows
/// and the digest contract's design.md §2.2's, each with `records` and `questions` shrunk to C and
/// `bytes` to C times `record_bytes` when C is below 200.
#[test]
fn capsules_11_6_the_contracts_match_adr_0146() {
    let c = hyalos_audit::QUESTION_CEILING.min(200);
    let limits = |path: &str| {
        let k = Contract::parse(&committed(path)).unwrap();
        (k.records, k.record_bytes, k.bytes, k.questions)
    };
    assert_eq!(limits("tasks/triage/contract"), (c, 720, c * 720, c));
    assert_eq!(limits("tasks/digest/contract"), (c, 16_384, c * 16_384, c));
}
