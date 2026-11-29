//! Questions typed and counted in `Host` (Slice 5 of `docs/plans/hyalos-kernel-capsules`: S-06.1's
//! `Host` side, S-06.4, S-07.1, S-07.2, S-07.3's replay side and 5.1; ADR-0138).
//!
//! Runs go through `execute_with` at version 5, on the process backend and, where KVM is usable,
//! with the kernel image, and each backend must end the same way. `HYALOS_REQUIRE_KVM` turns a host
//! without KVM into a failure.

use super::*;
use crate::profile_tests::kvm_backend;
use hyalos_audit::Contract;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// One schema of each closed type, each under id 0.
const BOOL: &str = r#"{"id":0,"name":"flag","type":"bool"}"#;
const INT_1_TO_5: &str = r#"{"id":0,"name":"severity","type":"int","min":1,"max":5}"#;
const CHOICE_ABC: &str = r#"{"id":0,"name":"pick","type":"choice","choices":["a","b","c"]}"#;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// A canonical contract granting `schema` and effect 0, with a limit of `questions`.
fn contract(schema: &str, questions: u32) -> Vec<u8> {
    let text = format!(
        r#"{{"asks":[{schema}],"may_touch":[0],"questions":{questions},"code":0,"accepts":{{"records":200,"record_bytes":16384,"bytes":3276800}},"returns":{{"bytes":4096}}}}"#
    );
    assert!(Contract::parse(text.as_bytes()).is_some(), "{text}");
    text.into_bytes()
}

/// A source that counts the questions it is asked, and answers each with `answer`, or as the
/// stand-in model when it is `None`.
#[derive(Clone, Default)]
struct Answering {
    answer: Option<i32>,
    asked: Arc<AtomicUsize>,
}

impl Source for Answering {
    fn infer(
        &mut self,
        _: usize,
        _: i32,
        question: &[u8],
        _: &str,
        answer: &AnswerType,
    ) -> Result<Asked, Reason> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        Ok(Asked {
            label: self
                .answer
                .unwrap_or_else(|| stub_model(question, 0, answer)),
            model: "stub".into(),
            response_id: String::new(),
            attestation: String::new(),
            provider_proofs: Vec::new(),
        })
    }

    fn effect(&mut self, _: usize, _: i32, _: &[u8], _: &str) -> Result<String, Reason> {
        Ok(String::new())
    }
}

/// How a run ended, and how many questions reached its source.
type Ran = (Result<Transcript, Reason>, usize);

/// A version 5 run of a WAT body over this contract on both backends, its questions answered with
/// `answer`. Both backends must end the same way and ask the source the same number of times.
fn run(test: &str, body: &str, contract: Vec<u8>, answer: Option<i32>) -> Ran {
    let guest = wat::parse_str(with_run(body)).unwrap();
    let kvm = kvm_backend(test);
    let once = |backend: &Backend| -> Ran {
        let source = Answering {
            answer,
            ..Answering::default()
        };
        let outcome = hyalos_audit::execute_with(
            5,
            Some(hyalos_profile::CURRENT.name),
            &guest,
            vec![contract.clone()],
            source.clone(),
            |guest, host, profile| on_backend(backend, guest, host, profile),
        );
        (outcome, source.asked.load(Ordering::SeqCst))
    };
    let process = once(&Backend::Process);
    if let Some(kvm) = &kvm {
        let written = |ran: &Ran| (ran.0.as_ref().map(written).map_err(|r| *r), ran.1);
        assert_eq!(
            written(&process),
            written(&once(kvm)),
            "the backends differ"
        );
    }
    process
}

fn written(t: &Transcript) -> Vec<u8> {
    serde_json::to_vec_pretty(t).unwrap()
}

/// Asks one question on schema 0 and returns the `i32` the raw `infer` call gave, as 4 bytes.
const ASK_AND_RETURN_IT: &str =
    "(i32.store (i32.const 100) (call $infer (i32.const 0) (i32.const 0) (i32.const 4)))
    (call $ret (i32.const 100) (i32.const 4))";

/// Asks `count` questions on schema 0, each a different four bytes, then returns one byte.
fn asking(count: u32) -> String {
    let asks: String = (0..count)
        .map(|at| {
            format!(
                "(drop (call $infer (i32.const 0) (i32.const {}) (i32.const 4)))",
                at * 4
            )
        })
        .collect();
    format!("{asks} (call $ret (i32.const 0) (i32.const 1))")
}

/// The value the guest received: the result of `ASK_AND_RETURN_IT`, beside the recorded label.
fn received(test: &str, schema: &str, answer: i32) -> (i32, i32) {
    let (outcome, asked) = run(test, ASK_AND_RETURN_IT, contract(schema, 200), Some(answer));
    let t = outcome.unwrap_or_else(|r| panic!("refused: {r:?}"));
    assert_eq!(asked, 1);
    let result: [u8; 4] = unhex(&t.result_hex).unwrap().try_into().unwrap();
    (i32::from_le_bytes(result), t.answers[0].label)
}

// S-06.1, `Host` side: the guest receives only a value of the schema's type.

#[test]
fn capsules_s_06_1_e1_a_bool_answered_yes_gives_the_guest_1_host() {
    let test = "capsules_s_06_1_e1";
    assert_eq!(received(test, BOOL, 1), (1, 1));
    assert_eq!(received(test, BOOL, 0), (0, 0));
    // A value outside the type never reaches the guest, and nothing is recorded.
    for outside in [2, -1] {
        let (outcome, _) = run(test, ASK_AND_RETURN_IT, contract(BOOL, 200), Some(outside));
        assert_eq!(outcome.unwrap_err(), Reason::ModelRefused, "{outside}");
    }
}

#[test]
fn capsules_s_06_1_e2_an_int_from_1_to_5_answered_5_gives_the_guest_5_host() {
    let test = "capsules_s_06_1_e2";
    assert_eq!(received(test, INT_1_TO_5, 5), (5, 5));
    assert_eq!(received(test, INT_1_TO_5, 1), (1, 1));
    for outside in [0, 6] {
        let (outcome, _) = run(
            test,
            ASK_AND_RETURN_IT,
            contract(INT_1_TO_5, 200),
            Some(outside),
        );
        assert_eq!(outcome.unwrap_err(), Reason::ModelRefused, "{outside}");
    }
}

#[test]
fn capsules_s_06_1_e3_a_choice_of_a_b_c_answered_b_gives_the_guest_its_index_1_host() {
    let test = "capsules_s_06_1_e3";
    assert_eq!(received(test, CHOICE_ABC, 1), (1, 1));
    for outside in [3, -1] {
        let (outcome, _) = run(
            test,
            ASK_AND_RETURN_IT,
            contract(CHOICE_ABC, 200),
            Some(outside),
        );
        assert_eq!(outcome.unwrap_err(), Reason::ModelRefused, "{outside}");
    }
}

// S-06.4: a recorded answer outside its schema's type fails replay.

/// A version 5 record of a guest that asks one `bool` question and returns a fixed byte, so its
/// result does not depend on the answer.
fn bool_record() -> (Vec<u8>, Transcript) {
    let guest = wat::parse_str(with_run(&asking(1))).unwrap();
    let t = execute_as(
        5,
        &Backend::Process,
        &guest,
        vec![contract(BOOL, 200)],
        Mode::Record { seed: 0 },
    )
    .unwrap();
    assert_eq!(t.answers.len(), 1);
    (guest, t)
}

/// The replay of `t` with its one answer's label set to `label`, the same on both backends.
fn replayed_with_label(test: &str, label: i32) -> Result<(), Reason> {
    let kvm = kvm_backend(test);
    let (guest, mut t) = bool_record();
    t.answers[0].label = label;
    let process = replay(&Backend::Process, &guest, &t);
    if let Some(kvm) = &kvm {
        assert_eq!(replay(kvm, &guest, &t), process, "the backends differ");
    }
    process
}

#[test]
fn capsules_s_06_4_e1_a_recorded_bool_answer_of_2_fails_replay() {
    assert_eq!(
        replayed_with_label("capsules_s_06_4_e1", 2),
        Err(Reason::ReplayDiverged)
    );
}

#[test]
fn capsules_s_06_4_e2_a_recorded_bool_answer_true_recorded_as_1_replays() {
    assert_eq!(replayed_with_label("capsules_s_06_4_e2", 1), Ok(()));
    assert_eq!(replayed_with_label("capsules_s_06_4_e2", 0), Ok(()));
}

// S-07.1 and S-07.2: a run asks at most its contract's `questions`, counted before a question's
// bytes are read.

#[test]
fn capsules_s_07_1_e1_a_third_question_under_a_limit_of_2_is_question_limit() {
    let (outcome, asked) = run(
        "capsules_s_07_1_e1",
        &asking(3),
        contract(CHOICE_ABC, 2),
        None,
    );
    assert_eq!((outcome.unwrap_err(), asked), (Reason::QuestionLimit, 2));
}

#[test]
fn capsules_s_07_1_e2_the_first_question_under_a_limit_of_0_is_refused() {
    let (outcome, asked) = run(
        "capsules_s_07_1_e2",
        &asking(1),
        contract(CHOICE_ABC, 0),
        None,
    );
    assert_eq!((outcome.unwrap_err(), asked), (Reason::QuestionLimit, 0));
}

#[test]
fn capsules_s_07_2_e1_two_questions_under_a_limit_of_2_are_answered_and_recorded() {
    let (outcome, asked) = run(
        "capsules_s_07_2_e1",
        &asking(2),
        contract(CHOICE_ABC, 2),
        None,
    );
    let t = outcome.unwrap_or_else(|r| panic!("refused: {r:?}"));
    assert_eq!((asked, t.answers.len()), (2, 2));
}

// S-07.3, replay side: a record past its limit cannot pass replay.

/// A version 5 record of a guest that asks 2 questions under a limit of 2.
fn two_answer_record() -> (Vec<u8>, Transcript) {
    let guest = wat::parse_str(with_run(&asking(2))).unwrap();
    let t = execute_as(
        5,
        &Backend::Process,
        &guest,
        vec![contract(CHOICE_ABC, 2)],
        Mode::Record { seed: 0 },
    )
    .unwrap();
    assert_eq!(t.answers.len(), 2);
    (guest, t)
}

#[test]
fn capsules_s_07_3_e1_a_record_holding_2_answers_under_a_limit_of_2_replays_replay() {
    let kvm = kvm_backend("capsules_s_07_3_e1");
    let (guest, t) = two_answer_record();
    for backend in [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(replay(backend, &guest, &t), Ok(()));
    }
}

#[test]
fn capsules_s_07_3_e2_a_third_answer_appended_with_the_task_recomputed_fails_replay() {
    let kvm = kvm_backend("capsules_s_07_3_e2");
    let (guest, mut t) = two_answer_record();
    let third = t.answers[1].clone();
    t.answers.push(third);
    let inputs: Vec<Vec<u8>> = t.inputs_hex.iter().map(|i| unhex(i).unwrap()).collect();
    t.task = task_v5(hyalos_profile::CURRENT.name, &sha(&guest), &inputs).unwrap();
    for backend in [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(replay(backend, &guest, &t), Err(Reason::ReplayDiverged));
    }
}

// 5.1: the stand-in model typed as the four-way choice gives today's labels, so the version 4
// pins hold.

#[test]
fn capsules_5_1_the_version_4_pins_hold_with_the_typed_stand_in() {
    let kvm = kvm_backend("capsules_5_1");
    let guest = fs::read(root().join("guest/digest.wasm")).unwrap();
    let inputs = crate::inputs_tests::fixture_lines(&root().join("evidence/fixtures/issues.tsv"));
    let backends: Vec<&Backend> = [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
        .collect();
    for backend in &backends {
        for &(seed, base) in crate::ring_tests::BASE {
            let t = crate::ring_tests::under_profile_1(backend, &guest, inputs.clone(), seed);
            assert_eq!(sha(&crate::ring_tests::written(&t)), base, "seed {seed}");
        }
        for &(seed, base, fuel) in crate::spike_tests::PROFILE_2_BASE {
            let t = execute_v4(backend, &guest, inputs.clone(), Mode::Record { seed }).unwrap();
            assert_eq!(t.profile.as_deref(), Some("hyalos.profile/2"));
            assert_eq!(
                (sha(&written(&t)).as_str(), t.fuel_used),
                (base, fuel),
                "seed {seed}"
            );
        }
    }
}

/// The stand-in model, one (question, seed) vector per type pinned to its literal value
/// (design.md §2.3, the `stub_model` row), and a three-way choice whose keyword label is 3 kept in
/// range.
#[test]
fn capsules_5_the_stand_in_model_answers_each_type() {
    let int = AnswerType::Int { lo: 1, hi: 5 };
    let abc = AnswerType::Choice(["a", "b", "c"].map(String::from).to_vec());
    let question = b"fix a crash in read";
    assert_eq!(stub_model(question, 7, &AnswerType::Bool), BOOL_VECTOR);
    assert_eq!(stub_model(question, 7, &int), INT_VECTOR);
    assert_eq!(
        stub_model(question, 7, &AnswerType::four_way()),
        CHOICE_VECTOR
    );
    // The seed flips this one: keyword label 1 ("add"), then (1 + 1 + digest[1] % 3) % len.
    assert_eq!(stub_model(b"add a flag", 7, &AnswerType::four_way()), 0);
    assert_eq!(stub_model(b"add a flag", 7, &abc), 1);
    // "other" is the four-way list's label 3; a three-way list takes it modulo its length.
    assert_eq!(stub_model(b"a question", 0, &abc), 0);
    for seed in 0..64 {
        for question in [&b"a question"[..], b"add a flag", b"a cve"] {
            assert!(abc.holds(stub_model(question, seed, &abc)));
            assert!(int.holds(stub_model(question, seed, &int)));
            assert!(AnswerType::Bool.holds(stub_model(question, seed, &AnswerType::Bool)));
        }
    }
}

/// SHA-256 over seed 7's little-endian bytes and `fix a crash in read` starts `e1`, so `bool` is its
/// low bit, 1; its first four bytes read big-endian, mod 5, plus 1 give `int` 2; and `e1 % 4` is 1,
/// so `choice` is the keyword label `fix`, 0, with no flip. Computed by hand from design.md §2.3.
const BOOL_VECTOR: i32 = 1;
const INT_VECTOR: i32 = 2;
const CHOICE_VECTOR: i32 = 0;
