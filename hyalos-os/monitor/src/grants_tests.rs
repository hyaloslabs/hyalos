//! The contract's grants held in `Host` (Slice 4 of `docs/plans/hyalos-kernel-capsules`: S-04.1,
//! S-04.2, S-04.4, S-04.6, S-05.1 and 4.1; ADR-0138).
//!
//! Each run goes through `execute_with` at version 5, on the process backend and, where KVM is
//! usable, with the kernel image, with a source that counts what it is asked, so a test sees both
//! the outcome and whether a question or an effect reached the source. `HYALOS_REQUIRE_KVM` turns
//! a host without KVM into a failure.

use super::*;
use crate::profile_tests::kvm_backend;
use hyalos_audit::{Contract, Grants};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// The schema every contract here grants: the digest guest's choice, under an id the legacy
/// grants never allow, so a pass shows the contract's grants and not the legacy ones.
const CLASSIFY_5: &str =
    r#"{"id":5,"name":"classify","type":"choice","choices":["bug","feature","security","other"]}"#;

/// Bytes no backend loads: a run that reaches the guest ends `InvalidModule`, so any other
/// refusal was made before the guest loaded.
const NOT_A_MODULE: &[u8] = b"not a module";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// A canonical contract with these fields, checked to parse so no test here is refused
/// `BadContract` by mistake.
fn contract_of(
    asks: &str,
    may_touch: &str,
    code: u32,
    (records, record_bytes, bytes): (u32, u32, u32),
    returns: u32,
) -> Vec<u8> {
    let text = format!(
        r#"{{"asks":[{asks}],"may_touch":[{may_touch}],"questions":200,"code":{code},"accepts":{{"records":{records},"record_bytes":{record_bytes},"bytes":{bytes}}},"returns":{{"bytes":{returns}}}}}"#
    );
    assert!(Contract::parse(text.as_bytes()).is_some(), "{text}");
    text.into_bytes()
}

/// A contract granting `CLASSIFY_5` and effect 0, wide `accepts`, and `returns` bytes.
fn granting(returns: u32) -> Vec<u8> {
    contract_of(CLASSIFY_5, "0", 0, (200, 16_384, 3_276_800), returns)
}

/// What a source was asked, shared with the test that owns it.
#[derive(Clone, Default)]
struct Tally {
    questions: Arc<AtomicUsize>,
    effects: Arc<AtomicUsize>,
}

impl Source for Tally {
    fn infer(
        &mut self,
        _: usize,
        _: i32,
        question: &[u8],
        _: &str,
        answer: &AnswerType,
    ) -> Result<Asked, Reason> {
        self.questions.fetch_add(1, Ordering::SeqCst);
        Ok(Asked {
            label: stub_model(question, 0, answer),
            model: "stub".into(),
            response_id: String::new(),
            attestation: String::new(),
            provider_proofs: Vec::new(),
        })
    }

    fn effect(&mut self, _: usize, _: i32, _: &[u8], _: &str) -> Result<String, Reason> {
        self.effects.fetch_add(1, Ordering::SeqCst);
        Ok(String::new())
    }
}

/// How a counted run ended: the transcript's bytes or the reason, and how many questions and
/// effects reached the source.
type Counted = (Result<Vec<u8>, Reason>, usize, usize);

/// A version 5 run of `wasm` over these inputs on both backends, each with its own counting
/// source. Both must end the same way and ask the source the same things.
fn counted(test: &str, wasm: &[u8], inputs: Vec<Vec<u8>>) -> Counted {
    let kvm = kvm_backend(test);
    let run = |backend: &Backend| -> Counted {
        let tally = Tally::default();
        let outcome = hyalos_audit::execute_with(
            5,
            Some(hyalos_profile::CURRENT.name),
            wasm,
            inputs.clone(),
            tally.clone(),
            |guest, host, profile| on_backend(backend, guest, host, profile),
        )
        .map(|t| serde_json::to_vec_pretty(&t).unwrap());
        (
            outcome,
            tally.questions.load(Ordering::SeqCst),
            tally.effects.load(Ordering::SeqCst),
        )
    };
    let process = run(&Backend::Process);
    if let Some(kvm) = &kvm {
        assert_eq!(process, run(kvm), "the backends differ");
    }
    process
}

/// `counted` with a WAT body under `with_run`.
fn counted_wat(test: &str, body: &str, inputs: Vec<Vec<u8>>) -> Counted {
    counted(test, &wat::parse_str(with_run(body)).unwrap(), inputs)
}

/// The transcript of a run that ended with `return`.
fn transcript(outcome: &Result<Vec<u8>, Reason>) -> Transcript {
    serde_json::from_slice(
        outcome
            .as_ref()
            .unwrap_or_else(|r| panic!("refused: {r:?}")),
    )
    .unwrap()
}

/// Asks one four-byte question on `schema`, then returns one byte.
fn asks(schema: i32) -> String {
    format!(
        "(drop (call $infer (i32.const {schema}) (i32.const 0) (i32.const 4))) (call $ret (i32.const 0) (i32.const 1))"
    )
}

/// Requests effect 0 once with a four-byte body, then returns one byte.
const EFFECT_0: &str = "(drop (call $effect (i32.const 0) (i32.const 0) (i32.const 4))) (call $ret (i32.const 0) (i32.const 1))";

/// Returns `len` bytes from `at`.
fn returns(at: u32, len: u32) -> String {
    format!("(call $ret (i32.const {at}) (i32.const {len}))")
}

// S-04.1: a question on a schema the contract's `asks` lacks never reaches the source.

#[test]
fn capsules_s_04_1_e1_a_schema_the_contract_lacks_is_unknown_schema() {
    for schema in [0, 4, 6] {
        let (outcome, questions, _) =
            counted_wat("capsules_s_04_1_e1", &asks(schema), vec![granting(4096)]);
        assert_eq!(
            (outcome, questions),
            (Err(Reason::UnknownSchema), 0),
            "schema {schema}"
        );
    }
}

#[test]
fn capsules_s_04_1_e2_a_schema_the_contract_grants_is_answered_and_recorded() {
    let (outcome, questions, _) = counted_wat("capsules_s_04_1_e2", &asks(5), vec![granting(4096)]);
    let t = transcript(&outcome);
    assert_eq!(questions, 1);
    assert_eq!(t.answers.len(), 1);
    assert_eq!(t.answers[0].schema, 5);
}

// S-04.2: an effect the contract's `may_touch` lacks never reaches the source.

#[test]
fn capsules_s_04_2_e1_an_effect_the_contract_lacks_is_unknown_effect() {
    let none = contract_of(CLASSIFY_5, "", 0, (200, 16_384, 3_276_800), 4096);
    let (outcome, _, effects) = counted_wat("capsules_s_04_2_e1", EFFECT_0, vec![none]);
    assert_eq!((outcome, effects), (Err(Reason::UnknownEffect), 0));
}

#[test]
fn capsules_s_04_2_e2_an_effect_the_contract_grants_is_recorded_once() {
    let (outcome, _, effects) = counted_wat("capsules_s_04_2_e2", EFFECT_0, vec![granting(4096)]);
    let t = transcript(&outcome);
    assert_eq!(effects, 1);
    assert_eq!(t.effects.len(), 1);
    assert_eq!(t.effects[0].kind, 0);
}

// S-04.4: a result over `returns.bytes` is refused `ResultLimit` before its bytes are read.

#[test]
fn capsules_s_04_4_e1_a_result_the_contract_allows_is_recorded() {
    let (outcome, _, _) = counted_wat("capsules_s_04_4_e1", &returns(0, 16), vec![granting(16)]);
    assert_eq!(unhex(&transcript(&outcome).result_hex).unwrap(), [0; 16]);
}

#[test]
fn capsules_s_04_4_e2_one_byte_over_returns_is_result_limit_and_no_result() {
    let test = "capsules_s_04_4_e2";
    let refused = |body: &str| counted_wat(test, body, vec![granting(16)]).0;
    assert_eq!(refused(&returns(0, 17)), Err(Reason::ResultLimit));
    // The order on both backends: `TooLarge` over `MAX_RESULT`, then `ResultLimit`, then the bytes.
    // A result past the end of memory is refused `ResultLimit` when it is over the grants, so no
    // byte of it was read; inside them it is `BadPointer`.
    assert_eq!(refused(&returns(0, 4097)), Err(Reason::TooLarge));
    assert_eq!(refused(&returns(70_000, 17)), Err(Reason::ResultLimit));
    assert_eq!(refused(&returns(70_000, 16)), Err(Reason::BadPointer));
}

/// The stated failure mode "Effect before refusal": the effect was sent, and no record holds it.
#[test]
fn capsules_s_04_4_e3_after_a_granted_effect_one_byte_over_at_return_is_result_limit() {
    let body = "(drop (call $effect (i32.const 0) (i32.const 0) (i32.const 4))) (call $ret (i32.const 0) (i32.const 17))";
    let (outcome, _, effects) = counted_wat("capsules_s_04_4_e3", body, vec![granting(16)]);
    assert_eq!((outcome, effects), (Err(Reason::ResultLimit), 1));
}

// S-04.6: a replay reads the contract from the record's own inputs and enforces it again.

/// A version 5 record, as `run` writes one, of a guest that asks, sends its one effect and returns.
fn record_with_effect() -> (Vec<u8>, Transcript) {
    let guest = wat::parse_str(with_run(&format!(
        "(drop (call $infer (i32.const 5) (i32.const 0) (i32.const 4))) {EFFECT_0}"
    )))
    .unwrap();
    let t = execute_as(
        5,
        &Backend::Process,
        &guest,
        vec![granting(4096), b"one data record".to_vec()],
        Mode::Record { seed: 0 },
    )
    .unwrap();
    assert_eq!((t.answers.len(), t.effects.len()), (1, 1));
    (guest, t)
}

#[test]
fn capsules_s_04_6_e1_a_contract_record_as_written_replays_on_both_backends() {
    let kvm = kvm_backend("capsules_s_04_6_e1");
    let (guest, t) = record_with_effect();
    for backend in [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(replay(backend, &guest, &t), Ok(()));
    }
}

#[test]
fn capsules_s_04_6_e2_its_contract_edited_to_drop_effect_0_fails_unknown_effect() {
    let kvm = kvm_backend("capsules_s_04_6_e2");
    let (guest, mut t) = record_with_effect();
    let mut inputs: Vec<Vec<u8>> = t.inputs_hex.iter().map(|i| unhex(i).unwrap()).collect();
    inputs[0] = contract_of(CLASSIFY_5, "", 0, (200, 16_384, 3_276_800), 4096);
    t.inputs_hex = inputs.iter().map(|i| hex(i)).collect();
    t.task = task_v5(hyalos_profile::CURRENT.name, &sha(&guest), &inputs).unwrap();
    for backend in [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(replay(backend, &guest, &t), Err(Reason::UnknownEffect));
    }
}

// S-05.1: data outside `accepts`, and code records outside `code` and `SOURCE_CAP`, are refused
// `InputLimit` before the guest loads.

/// At most 3 data records of at most 8 bytes, 24 in all, after `code` code records.
fn accepting_three(code: u32) -> Vec<u8> {
    contract_of(CLASSIFY_5, "0", code, (3, 8, 24), 4096)
}

/// The run's outcome with the unloadable guest, which is `InvalidModule` whenever the inputs pass.
fn before_loading(test: &str, inputs: Vec<Vec<u8>>) -> Result<Vec<u8>, Reason> {
    let (outcome, questions, effects) = counted(test, NOT_A_MODULE, inputs);
    assert_eq!((questions, effects), (0, 0));
    outcome
}

#[test]
fn capsules_s_05_1_e1_n_records_within_accepts_start_the_run() {
    let test = "capsules_s_05_1_e1";
    let data = vec![b"12345678".to_vec(); 3];
    let inputs = [vec![accepting_three(0)], data].concat();
    assert_eq!(
        before_loading(test, inputs.clone()),
        Err(Reason::InvalidModule)
    );
    let (outcome, _, _) = counted_wat(test, &returns(0, 1), inputs);
    assert!(outcome.is_ok(), "{outcome:?}");
}

#[test]
fn capsules_s_05_1_e2_n_plus_one_records_is_input_limit_before_the_guest_loads() {
    let data = vec![b"1".to_vec(); 4];
    assert_eq!(
        before_loading(
            "capsules_s_05_1_e2",
            [vec![accepting_three(0)], data].concat()
        ),
        Err(Reason::InputLimit)
    );
}

#[test]
fn capsules_s_05_1_e3_a_record_one_byte_over_record_bytes_is_input_limit() {
    assert_eq!(
        before_loading(
            "capsules_s_05_1_e3",
            vec![accepting_three(0), b"123456789".to_vec()]
        ),
        Err(Reason::InputLimit)
    );
}

#[test]
fn capsules_s_05_1_e4_a_code_record_over_source_cap_is_input_limit() {
    let test = "capsules_s_05_1_e4";
    let code = |len: usize| {
        vec![
            accepting_three(2),
            vec![b'#'; len],
            b"print(1)\n".to_vec(),
            b"data".to_vec(),
        ]
    };
    assert_eq!(
        before_loading(test, code(hyalos_audit::SOURCE_CAP + 1)),
        Err(Reason::InputLimit)
    );
    // At the cap, and over `record_bytes` as data never could be, a code record is accepted.
    assert_eq!(
        before_loading(test, code(hyalos_audit::SOURCE_CAP)),
        Err(Reason::InvalidModule)
    );
}

#[test]
fn capsules_s_05_1_e5_fewer_records_than_the_contract_and_its_code_is_input_limit() {
    let test = "capsules_s_05_1_e5";
    assert_eq!(
        before_loading(test, vec![accepting_three(2), b"print(1)\n".to_vec()]),
        Err(Reason::InputLimit)
    );
    assert_eq!(
        before_loading(test, vec![accepting_three(2), b"a".to_vec(), b"b".to_vec()]),
        Err(Reason::InvalidModule),
        "both code records and no data"
    );
}

// 4.1: versions 1 to 4 keep today's checks through the legacy grants.

/// Every committed version 1 to 4 record outside the refusal fixtures, with the guest it names and
/// how it ends today: it replays, or it is the read error it always gave (the spike's earliest
/// files, whose answers name no model, never parsed). `read_transcript` is not changed by the
/// grants, and the legacy grants are today's checks, so this table is the one before them.
const COMMITTED: &[(&str, &str, &str)] = &[
    ("evidence/out/a.json", DIGEST, "cannot parse"),
    ("evidence/out/b.json", DIGEST, "cannot parse"),
    ("evidence/out/c1.json", DIGEST, REPLAYS),
    ("evidence/out/c2.json", DIGEST, REPLAYS),
    ("evidence/out/fake.json", DIGEST, REPLAYS),
    ("evidence/out/fakeA.json", DIGEST, REPLAYS),
    ("evidence/out/fakeD.json", DIGEST, REPLAYS),
    ("evidence/out/k.json", DIGEST, REPLAYS),
    ("evidence/out/kvm-a.json", DIGEST, "cannot parse"),
    ("evidence/out/kvm-b.json", DIGEST, "cannot parse"),
    ("evidence/out/live.json", DIGEST, REPLAYS),
    ("evidence/out/live2.json", DIGEST, REPLAYS),
    ("evidence/out/live3.json", DIGEST, REPLAYS),
    ("evidence/out/p.json", DIGEST, REPLAYS),
    ("evidence/out/proc-a.json", DIGEST, "cannot parse"),
    ("evidence/out/proc-b.json", DIGEST, "cannot parse"),
    ("evidence/out/t.json", DIGEST, REPLAYS),
    ("evidence/out/two-machines/record.json", DIGEST, REPLAYS),
    (
        "evidence/out/two-machines-slice5/record.json",
        DIGEST,
        REPLAYS,
    ),
    (
        "evidence/out/two-machines-record/record.json",
        DIGEST,
        REPLAYS,
    ),
    (
        "evidence/out/two-machines-canary/record.json",
        DIGEST,
        REPLAYS,
    ),
    (
        "verify/tests/fixtures/pass/five-answers/record",
        "verify/tests/fixtures/pass/five-answers/guest.wasm",
        REPLAYS,
    ),
    (
        "verify/tests/fixtures/pass/unknown-proof/record",
        "verify/tests/fixtures/pass/unknown-proof/guest.wasm",
        REPLAYS,
    ),
];

const DIGEST: &str = "guest/digest.wasm";
const REPLAYS: &str = "replays";

#[test]
fn capsules_4_1_every_committed_version_1_to_4_record_replays_under_the_legacy_grants() {
    // The legacy grants are today's checks: schema 0, the notification, `MAX_RESULT`.
    let legacy = Grants::legacy();
    assert_eq!(
        (legacy.asks, legacy.may_touch, legacy.returns),
        (vec![0], vec![hyalos_audit::NOTIFY], MAX_RESULT)
    );
    assert_eq!(
        Host::new(Mode::Record { seed: 0 }, vec![]).grants,
        Grants::legacy()
    );
    let kvm = kvm_backend("capsules_4_1");
    let mut versions = Vec::new();
    let mut ended = Vec::new();
    for (record, guest, _) in COMMITTED {
        let outcome = match read_transcript(&fs::read(root().join(record)).unwrap()) {
            Ok(t) => {
                versions.push(t.version);
                let guest = fs::read(root().join(guest)).unwrap();
                let process = replay(&Backend::Process, &guest, &t);
                if let Some(kvm) = &kvm {
                    assert_eq!(replay(kvm, &guest, &t), process, "{record}");
                }
                process.map_or_else(|r| format!("{r:?}"), |()| REPLAYS.to_string())
            }
            Err(error) => error.to_string(),
        };
        ended.push((*record, outcome));
    }
    let expected: Vec<(&str, String)> = COMMITTED
        .iter()
        .map(|(record, _, outcome)| (*record, outcome.to_string()))
        .collect();
    assert_eq!(ended, expected);
    versions.sort_unstable();
    versions.dedup();
    assert_eq!(versions, [1, 2, 3, 4]);
}

// Slice 1 of `docs/plans/hyalos-kernel-connectors`: the chat kind where it is not granted.

/// A `hyalos.abi/2` guest that sends the chat kind with a four-byte body, then returns one byte.
fn chat_guest() -> Vec<u8> {
    let kind = hyalos_audit::CHAT;
    wat::parse_str(with_run(&format!(
        "(drop (call $effect (i32.const {kind}) (i32.const 0) (i32.const 4))) (call $ret (i32.const 0) (i32.const 1))"
    )))
    .unwrap()
}

/// The triage contract, its two code records and no data.
fn triage_without_data() -> Vec<Vec<u8>> {
    ["contract", "sdk.py", "script.py"]
        .iter()
        .map(|f| fs::read(root().join("tasks/triage").join(f)).unwrap())
        .collect()
}

/// `chat_guest` over these inputs on one backend: how it ended, and the effects the source saw.
fn chat_on(backend: &Backend, inputs: Vec<Vec<u8>>) -> (Result<Transcript, Reason>, usize) {
    let tally = Tally::default();
    let outcome = hyalos_audit::execute_with(
        5,
        Some(hyalos_profile::CURRENT.name),
        &chat_guest(),
        inputs,
        tally.clone(),
        |guest, host, profile| on_backend(backend, guest, host, profile),
    );
    (outcome, tally.effects.load(Ordering::SeqCst))
}

/// The chat kind under the triage contract is refused before its source, and the same guest under
/// a contract that grants the kind reaches it, so the refusal is the grant's.
fn assert_chat_refused_by_triage(backend: &Backend) {
    let (outcome, effects) = chat_on(backend, triage_without_data());
    assert_eq!((outcome.err(), effects), (Some(Reason::UnknownEffect), 0));
    let granted = contract_of(CLASSIFY_5, "1", 0, (200, 16_384, 3_276_800), 4096);
    let (outcome, effects) = chat_on(backend, vec![granted]);
    let sent = outcome.unwrap().effects;
    assert_eq!((sent.len(), sent[0].kind, effects), (1, 1, 1));
}

#[test]
fn connectors_s_05_4_e1_process_an_ungranted_chat_kind_is_unknown_effect() {
    assert_chat_refused_by_triage(&Backend::Process);
}

#[test]
fn connectors_s_05_4_e1_an_ungranted_chat_kind_is_unknown_effect_kvm() {
    if let Some(kvm) = kvm_backend("connectors_s_05_4_e1") {
        assert_chat_refused_by_triage(&kvm);
    }
}

#[test]
fn connectors_s_05_4_e1_replay_an_ungranted_chat_kind_is_unknown_effect() {
    let mut host = hyalos_audit::Host::new(
        ReplaySource {
            answers: Vec::new(),
            effects: Vec::new(),
        },
        vec![],
    );
    host.grants = Grants::of(&Contract::parse(&triage_without_data()[0]).unwrap());
    assert_eq!(host.grants.may_touch, [hyalos_audit::NOTIFY]);
    assert_eq!(
        host.pre_effect(hyalos_audit::CHAT),
        Err(Reason::UnknownEffect)
    );
    assert_eq!(
        host.pre_effect(hyalos_audit::NOTIFY),
        Ok(hyalos_audit::MAX_BODY)
    );
}

#[test]
fn connectors_s_05_7_e1_a_legacy_host_refuses_the_chat_kind() {
    let mut host = Host::new(Mode::Record { seed: 0 }, vec![]);
    host.grants = Grants::legacy();
    assert_eq!(
        host.pre_effect(hyalos_audit::CHAT),
        Err(Reason::UnknownEffect)
    );
    assert_eq!(
        host.pre_effect(hyalos_audit::NOTIFY),
        Ok(hyalos_audit::MAX_BODY)
    );
}
