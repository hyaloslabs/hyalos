//! The triage task under its contract (Slice 8 of `docs/plans/hyalos-kernel-capsules`: S-03.1,
//! S-03.4, S-05.2, 8.1; ADR 0139, superseded by ADR 0146). The MicroPython guest runs the committed triage contract, its
//! generated SDK and script as a version 5 input with `code` 2. Every committed record under
//! `hyalos-os/evidence/contract/` is run again from its input, compared byte for byte, and replayed,
//! on the process backend and, where KVM is usable, with the kernel image: `HYALOS_REQUIRE_KVM`
//! turns a host without KVM into a failure. The file is built only with `test-trust`, as it was
//! when reading a version 5 record needed that build, before `hyalos.abi/2` was pinned.

// Built only in a `test-trust` build, as before the pin (ADR-0138).
#![cfg(feature = "test-trust")]

use super::*;
use crate::generate_tests::{Fill, fill_from, filled};
use crate::inputs_tests::fixture_lines;
use crate::profile_tests::kvm_backend;
use hyalos_audit::{Contract, QUESTION_CEILING};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const MICROPYTHON: &str = "spikes/438/guests/micropython.wasm";
/// The search's provisional contract: the triage contract with `accepts` wide enough that no size
/// the search tries is refused `InputLimit`. It is never committed (ADR 0139).
const PROVISIONAL: &str = r#"{"asks":[{"id":0,"name":"classify","type":"choice","choices":["bug","feature","security","other"]}],"may_touch":[0],"questions":200,"code":2,"accepts":{"records":200,"record_bytes":16384,"bytes":3276800},"returns":{"bytes":4096}}"#;
/// The fixed title every searched record carries before its padding (ADR-037 of the plan): the
/// stand-in labels it `security`, so every title is asked and kept for the notification.
const TITLE: &[u8] = b"security: ";
/// The data records every search and largest input holds.
const RECORDS: usize = 200;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn committed(path: &str) -> Vec<u8> {
    fs::read(repo().join(path)).unwrap()
}

fn written(t: &Transcript) -> Vec<u8> {
    serde_json::to_vec_pretty(t).unwrap()
}

/// The `n`th searched record, `<n>\t` then the title padded with `a`, exactly `size` bytes.
fn padded(n: usize, size: usize) -> Vec<u8> {
    let mut record = format!("{n}\t").into_bytes();
    record.extend_from_slice(TITLE);
    record.resize(size, b'a');
    record.truncate(size);
    record
}

/// The SDK `generate.py` writes for `contract`. A host where `python3` cannot run fails the test.
fn generated(contract: &[u8]) -> Vec<u8> {
    let dir = env::temp_dir().join(format!("triage-sdk-{}", std::process::id()));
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

/// The framed inputs: contract, SDK, script, then the data records.
fn task_inputs(contract: Vec<u8>, sdk: Vec<u8>, data: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
    [
        vec![contract, sdk, committed("hyalos-os/tasks/triage/script.py")],
        data,
    ]
    .concat()
}

/// A run's outcome in `expected.tsv`'s form: `result <text> effects <n>`, or `refused <Reason>`.
fn outcome(run: &Result<Transcript, Reason>) -> String {
    match run {
        Ok(t) => format!(
            "result {} effects {}",
            String::from_utf8_lossy(&unhex(&t.result_hex).unwrap()),
            t.effects.len()
        ),
        Err(reason) => format!("refused {reason:?}"),
    }
}

/// One step of the outcome search, run by `hyalos-os/tasks/triage/measure-accepts.sh`: the triage
/// task over 200 records of `CAPSULES_RECORD_BYTES` bytes each, in record mode with seed 0. It
/// prints `outcome <size> ok` when the run ends `result ok 200 effects 1` and `outcome <size>
/// failed` otherwise, then `reason <outcome>`; the line is the search's only oracle.
///
/// With `CAPSULES_RECORD_OUT` unset it is search mode, on the provisional contract. With it set it
/// is declared mode: it runs the committed contract, whose `accepts.record_bytes` must equal the
/// size, and writes the record there; the run must succeed. `CAPSULES_BACKEND` is `process` (the
/// default) or `kvm`. `CAPSULES_FILL` is the records' fill, `ascii` (the default), `2`, `3` or `4`
/// (`docs/plans/hyalos-guest-utf8`, Slice 3).
#[test]
#[ignore = "a step of measure-accepts.sh"]
fn capsules_make_accepts_search() {
    let size: usize = env::var("CAPSULES_RECORD_BYTES")
        .expect("CAPSULES_RECORD_BYTES")
        .parse()
        .expect("CAPSULES_RECORD_BYTES is a number");
    let out = env::var_os("CAPSULES_RECORD_OUT").map(PathBuf::from);
    let backend = match env::var("CAPSULES_BACKEND").as_deref() {
        Ok("kvm") => kvm_backend("capsules_make_accepts_search").expect("no KVM backend"),
        Ok("process") | Err(_) => Backend::Process,
        Ok(other) => panic!("CAPSULES_BACKEND {other}"),
    };
    let fill = match env::var("CAPSULES_FILL") {
        Ok(value) => fill_from(Some(&value)),
        Err(env::VarError::NotPresent) => fill_from(None),
        Err(env::VarError::NotUnicode(_)) => panic!("CAPSULES_FILL is not UTF-8"),
    };
    let (contract, sdk) = match &out {
        None => (PROVISIONAL.as_bytes().to_vec(), None),
        Some(_) => {
            let contract = committed("hyalos-os/tasks/triage/contract");
            let declared = Contract::parse(&contract).expect("the committed contract parses");
            assert_eq!(
                declared.record_bytes as usize, size,
                "the committed contract's accepts.record_bytes is not CAPSULES_RECORD_BYTES"
            );
            (contract, Some(committed("hyalos-os/tasks/triage/sdk.py")))
        }
    };
    let sdk = sdk.unwrap_or_else(|| generated(&contract));
    let data = (1..=RECORDS).map(|n| filled(n, size, fill)).collect();
    let run = execute_as(
        5,
        &backend,
        &committed(MICROPYTHON),
        task_inputs(contract, sdk, data),
        Mode::Record { seed: 0 },
    );
    let said = outcome(&run);
    let ok = said == format!("result ok {RECORDS} effects 1");
    println!("outcome {size} {}", if ok { "ok" } else { "failed" });
    println!("reason {said}");
    if let Ok(t) = &run {
        println!("fuel {}", t.fuel_used);
    }
    if let Some(out) = out {
        assert!(
            ok,
            "the declared limits did not end with the effect: {said}"
        );
        fs::write(out, written(&run.unwrap())).unwrap();
    }
}

/// 3.1 (`docs/plans/hyalos-guest-utf8`, Slice 3): the `ascii` fill is `padded`, the record ADR-0139
/// measured.
#[test]
fn guest_utf8_3_1_the_ascii_fill_is_padded() {
    for n in [1, 10, 100] {
        for size in [1, 11, 12, 720, 721, 16384] {
            assert_eq!(filled(n, size, Fill::Ascii), padded(n, size), "{n} {size}");
        }
    }
}

/// One committed case: its record, its data, how its answers are given, and its outcome literal.
struct Case {
    record: &'static str,
    data: &'static str,
    forced: Option<i32>,
    outcome: &'static str,
}

const CASES: [Case; 9] = [
    Case {
        record: "seed-0",
        data: "seed-0.tsv",
        forced: None,
        outcome: "result ok 40 effects 1",
    },
    Case {
        record: "largest",
        data: "largest.tsv",
        forced: None,
        outcome: "result ok 200 effects 1",
    },
    Case {
        record: "heap-cut",
        data: "hostile-heap-cut.tsv",
        forced: None,
        outcome: "result ok 200 effects 1",
    },
    Case {
        record: "choice-bug",
        data: "seed-0.tsv",
        forced: Some(0),
        outcome: "result ok 40 effects 1",
    },
    Case {
        record: "choice-feature",
        data: "seed-0.tsv",
        forced: Some(1),
        outcome: "result ok 40 effects 1",
    },
    Case {
        record: "choice-security",
        data: "seed-0.tsv",
        forced: Some(2),
        outcome: "result ok 40 effects 1",
    },
    Case {
        record: "choice-other",
        data: "seed-0.tsv",
        forced: Some(3),
        outcome: "result ok 40 effects 1",
    },
    Case {
        record: "non-utf8",
        data: "non-utf8.tsv",
        forced: None,
        outcome: "result ok 1 effects 1",
    },
    // The 4-byte fill at the declared limits (`docs/plans/hyalos-guest-utf8`, Slice 4).
    Case {
        record: "largest-wide",
        data: "largest-wide.tsv",
        forced: None,
        outcome: "result ok 200 effects 1",
    },
];

const EVIDENCE: &str = "hyalos-os/evidence/contract";

fn case(record: &str) -> &'static Case {
    CASES.iter().find(|c| c.record == record).unwrap()
}

/// A case's framed inputs: the committed contract, SDK and script, then its data file's lines.
fn case_inputs(case: &Case) -> Vec<Vec<u8>> {
    task_inputs(
        committed("hyalos-os/tasks/triage/contract"),
        committed("hyalos-os/tasks/triage/sdk.py"),
        fixture_lines(&repo().join(EVIDENCE).join("data").join(case.data)),
    )
}

fn mode(case: &Case, seed: u64) -> Mode {
    match case.forced {
        Some(choice) => Mode::Forced(vec![choice; RECORDS]),
        None => Mode::Record { seed },
    }
}

/// A case run on `backend` at `seed`.
fn run_case(backend: &Backend, case: &Case, seed: u64) -> Result<Transcript, Reason> {
    execute_as(
        5,
        backend,
        &committed(MICROPYTHON),
        case_inputs(case),
        mode(case, seed),
    )
}

/// A case run on the process backend and, where KVM is usable, on KVM, which must write the same
/// bytes; its outcome must be the case's literal. Gives the process run.
fn on_both(test: &str, case: &Case, seed: u64) -> Transcript {
    let process = run_case(&Backend::Process, case, seed);
    assert_eq!(outcome(&process), case.outcome, "{}", case.record);
    let process = process.unwrap();
    if let Some(kvm) = kvm_backend(test) {
        let on_kvm =
            run_case(&kvm, case, seed).unwrap_or_else(|r| panic!("{}: {r:?}", case.record));
        assert_eq!(
            written(&on_kvm),
            written(&process),
            "{}: the backends differ",
            case.record
        );
    }
    process
}

/// A committed case: run again on both backends, it writes the committed record's bytes, and the
/// record replays on both.
fn committed_case(test: &str, record: &str) -> Transcript {
    let case = case(record);
    let bytes = committed(&format!("{EVIDENCE}/{}.record", case.record));
    let t = read_transcript(&bytes).unwrap_or_else(|e| panic!("{record}: {e:?}"));
    assert_eq!(
        written(&on_both(test, case, 0)),
        bytes,
        "{record}: not the committed record"
    );
    let guest = committed(MICROPYTHON);
    assert_eq!(replay(&Backend::Process, &guest, &t), Ok(()), "{record}");
    if let Some(kvm) = kvm_backend(test) {
        assert_eq!(replay(&kvm, &guest, &t), Ok(()), "{record} on KVM");
    }
    t
}

/// Writes every committed record but `largest.record` and `largest-wide.record`, which
/// `measure-accepts.sh declared` writes. Run once with `--ignored` in a `test-trust` build, then
/// committed; the tests below read the committed bytes.
#[test]
#[ignore = "writes hyalos-os/evidence/contract/"]
fn capsules_8_make_v5_records() {
    for case in CASES
        .iter()
        .filter(|c| !matches!(c.record, "largest" | "largest-wide"))
    {
        let run = run_case(&Backend::Process, case, 0);
        assert_eq!(outcome(&run), case.outcome, "{}", case.record);
        let path = repo()
            .join(EVIDENCE)
            .join(format!("{}.record", case.record));
        fs::write(&path, written(&run.unwrap())).unwrap();
        println!("{} {}", case.record, sha(&fs::read(&path).unwrap()));
    }
}

/// 8.1 (M1): the committed seed 0 record replays byte for byte on both backends.
#[test]
fn capsules_8_1_the_triage_record_replays_on_both_backends() {
    let t = committed_case("capsules_8_1", "seed-0");
    assert_eq!(t.answers.len(), 40);
}

/// S-03.1.e1: the triage contract, SDK, multi-line script and data run on each backend under
/// `hyalos.profile/2`, and each input reaches the guest as one whole record.
#[test]
fn capsules_s_03_1_e1_the_triage_task_runs_under_profile_2_with_whole_records() {
    let case = case("seed-0");
    let t = on_both("capsules_s_03_1_e1", case, 0);
    assert_eq!(t.profile.as_deref(), Some("hyalos.profile/2"));
    let script = committed("hyalos-os/tasks/triage/script.py");
    assert!(
        script.iter().filter(|b| **b == b'\n').count() > 1,
        "the script is multi-line"
    );
    let inputs = case_inputs(case);
    let hexed: Vec<String> = inputs
        .iter()
        .map(|r| r.iter().map(|b| format!("{b:02x}")).collect())
        .collect();
    assert_eq!(t.inputs_hex, hexed, "each input is one whole record");
    assert_eq!(t.inputs_hex.len(), 3 + 40);
}

/// S-03.4.e1: the same inputs and seed, run twice, give byte-identical records.
#[test]
fn capsules_s_03_4_e1_the_same_inputs_and_seed_give_one_record() {
    let case = case("seed-0");
    let first = written(&on_both("capsules_s_03_4_e1", case, 0));
    let second = written(&on_both("capsules_s_03_4_e1", case, 0));
    assert_eq!(first, second);
}

/// S-03.4.e2: another seed changes only what the stand-in answered and what follows from it: the
/// answers' labels, the notification, the result and the fuel.
#[test]
fn capsules_s_03_4_e2_another_seed_changes_only_the_answers_and_what_follows() {
    let case = case("seed-0");
    let zero = on_both("capsules_s_03_4_e2", case, 0);
    let seven = on_both("capsules_s_03_4_e2", case, 7);
    assert_ne!(
        zero.answers.iter().map(|a| a.label).collect::<Vec<_>>(),
        seven.answers.iter().map(|a| a.label).collect::<Vec<_>>(),
        "seed 7 answered as seed 0 did"
    );
    let same = |t: &Transcript| {
        let mut t = t.clone();
        for a in &mut t.answers {
            a.label = 0;
        }
        t.effects.iter_mut().for_each(|e| e.body_hex.clear());
        t.result_hex.clear();
        t.fuel_used = 0;
        written(&t)
    };
    assert_eq!(same(&zero), same(&seven));
}

/// S-05.2.e1: the largest input the contract accepts ends with a result and its notification on
/// both backends, and writes the committed `largest.record`.
#[test]
fn capsules_s_05_2_e1_the_largest_accepted_input_ends_with_its_notification() {
    let declared = Contract::parse(&committed("hyalos-os/tasks/triage/contract")).unwrap();
    let data = fixture_lines(&repo().join(EVIDENCE).join("data/largest.tsv"));
    assert_eq!(data.len() as u32, declared.records);
    assert!(data.iter().all(|r| r.len() as u32 == declared.record_bytes));
    assert_eq!(
        data.iter().map(Vec::len).sum::<usize>() as u32,
        declared.records * declared.record_bytes
    );
    assert!(
        data.iter()
            .enumerate()
            .all(|(i, r)| *r == padded(i + 1, r.len()))
    );
    committed_case("capsules_s_05_2_e1", "largest");
}

/// The triage task's committed contract, SDK and script over `data`, on `backend` at seed 0.
fn declared_run(backend: &Backend, data: Vec<Vec<u8>>) -> Result<Transcript, Reason> {
    execute_as(
        5,
        backend,
        &committed(MICROPYTHON),
        task_inputs(
            committed("hyalos-os/tasks/triage/contract"),
            committed("hyalos-os/tasks/triage/sdk.py"),
            data,
        ),
        Mode::Record { seed: 0 },
    )
}

/// S-04.3.e1 and 4.1 (`docs/plans/hyalos-guest-utf8`, Slice 4): `largest-wide.tsv` is the 4-byte
/// fill at the declared limits, each record the Rust builder's, and its committed run ends
/// `result ok 200 effects 1` on both backends, writes `largest-wide.record`'s bytes and replays.
#[test]
fn guest_utf8_s_04_3_e1_the_4_byte_fill_at_the_declared_limits_ends_with_its_notification() {
    let declared = Contract::parse(&committed("hyalos-os/tasks/triage/contract")).unwrap();
    let data = fixture_lines(&repo().join(EVIDENCE).join("data/largest-wide.tsv"));
    assert_eq!(data.len() as u32, declared.records);
    let size = declared.record_bytes as usize;
    assert!(
        data.iter()
            .enumerate()
            .all(|(i, r)| *r == filled(i + 1, size, Fill::Four))
    );
    let t = committed_case("guest_utf8_s_04_3_e1", "largest-wide");
    assert_eq!(t.answers.len(), RECORDS);
}

/// S-04.3 (`docs/plans/hyalos-guest-utf8`, Slice 4): the 2- and 3-byte fills at the declared
/// limits end `result ok 200 effects 1` on the process backend and, where KVM is usable, on KVM,
/// which writes the same bytes. One run per fill and backend; neither is committed.
#[test]
fn guest_utf8_s_04_3_the_2_and_3_byte_fills_at_the_declared_limits_end_with_their_notification() {
    let test = "guest_utf8_s_04_3";
    let declared = Contract::parse(&committed("hyalos-os/tasks/triage/contract")).unwrap();
    let size = declared.record_bytes as usize;
    let kvm = kvm_backend(test);
    for fill in [Fill::Two, Fill::Three] {
        let data: Vec<_> = (1..=RECORDS).map(|n| filled(n, size, fill)).collect();
        let process = declared_run(&Backend::Process, data.clone());
        assert_eq!(
            outcome(&process),
            format!("result ok {RECORDS} effects 1"),
            "{fill:?}"
        );
        if let Some(kvm) = &kvm {
            let on_kvm = declared_run(kvm, data).unwrap_or_else(|r| panic!("{fill:?}: {r:?}"));
            assert_eq!(
                written(&on_kvm),
                written(&process.unwrap()),
                "{fill:?}: the backends differ"
            );
        }
    }
}

/// S-04.3.e2 (`docs/plans/hyalos-guest-utf8`, Slice 4): a record one byte past `record_bytes`, in
/// any fill, is refused `InputLimit` before the guest loads, on both backends.
#[test]
fn guest_utf8_s_04_3_e2_a_721_byte_record_in_any_fill_is_input_limit() {
    let test = "guest_utf8_s_04_3_e2";
    let declared = Contract::parse(&committed("hyalos-os/tasks/triage/contract")).unwrap();
    let size = declared.record_bytes as usize + 1;
    let kvm = kvm_backend(test);
    for fill in [Fill::Ascii, Fill::Two, Fill::Three, Fill::Four] {
        let record = filled(1, size, fill);
        assert_eq!(record.len(), 721, "{fill:?}");
        for backend in [Some(&Backend::Process), kvm.as_ref()]
            .into_iter()
            .flatten()
        {
            assert_eq!(
                declared_run(backend, vec![record.clone()]).map(|_| ()),
                Err(Reason::InputLimit),
                "{fill:?}"
            );
        }
    }
}

/// S-05.2.e2: the spike's `heap` case with each record cut to `record_bytes` ends with a result and
/// its notification, never `MemoryError`.
#[test]
fn capsules_s_05_2_e2_the_cut_heap_case_ends_with_its_notification() {
    committed_case("capsules_s_05_2_e2", "heap-cut");
}

/// S-05.2.e3: every answer forced to each choice in turn, on the seed 0 input, ends with a result
/// and its notification on both backends.
#[test]
fn capsules_s_05_2_e3_each_forced_choice_ends_with_its_notification() {
    for (choice, record) in [
        "choice-bug",
        "choice-feature",
        "choice-security",
        "choice-other",
    ]
    .iter()
    .enumerate()
    {
        let t = committed_case("capsules_s_05_2_e3", record);
        assert!(
            t.answers.iter().all(|a| a.label == choice as i32),
            "{record}"
        );
    }
}

/// S-05.2.e4: a data record that is not UTF-8 is skipped before any question: one question, and
/// the result and notification are those of the input without it.
#[test]
fn capsules_s_05_2_e4_a_record_that_is_not_utf8_is_skipped() {
    let t = committed_case("capsules_s_05_2_e4", "non-utf8");
    assert_eq!(t.answers.len(), 1);
    let mut without = case_inputs(case("non-utf8"));
    without.pop();
    let alone = execute_as(
        5,
        &Backend::Process,
        &committed(MICROPYTHON),
        without,
        Mode::Record { seed: 0 },
    )
    .unwrap();
    assert_eq!(alone.effects[0].body_hex, t.effects[0].body_hex);
    assert_eq!(alone.result_hex, t.result_hex);
}

/// S-01.2.e2 (Slice 12): the committed version 5 triage record replays on both backends, each
/// replay writing the record's own bytes. It needs no spike build, so M1's replay claim no longer
/// rests on one.
#[test]
fn capsules_s_01_2_e2_the_triage_record_v5_replays() {
    let bytes = committed(&format!("{EVIDENCE}/seed-0.record"));
    let t = read_transcript(&bytes).unwrap();
    assert_eq!(written(&t), bytes, "the record is not in its written form");
    let guest = committed(MICROPYTHON);
    let kvm = kvm_backend("capsules_s_01_2_e2_v5_replays");
    for backend in [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(replay(backend, &guest, &t), Ok(()));
    }
}

/// S-01.2.e2 (Slice 12): the committed triage record with one hex digit of its first answer's
/// `question_sha256` changed to another still parses, and replay ends `ReplayDiverged` on both
/// backends.
#[test]
fn capsules_s_01_2_e2_the_triage_record_v5_tampered() {
    let committed_bytes = committed(&format!("{EVIDENCE}/seed-0.record"));
    let mut t = read_transcript(&committed_bytes).unwrap();
    let digest = &mut t.answers[0].question_sha256;
    let changed = if digest.starts_with('0') { "1" } else { "0" };
    digest.replace_range(0..1, changed);
    let tampered = read_transcript(&written(&t)).expect("the changed record still parses");
    assert_ne!(written(&tampered), committed_bytes);
    let guest = committed(MICROPYTHON);
    let kvm = kvm_backend("capsules_s_01_2_e2_v5_tampered");
    for backend in [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(
            replay(backend, &guest, &tampered),
            Err(Reason::ReplayDiverged)
        );
    }
}

/// S-03.1.e3 (`docs/plans/hyalos-guest-utf8`, Slice 2): every committed record names the committed
/// guest, and the guest with one byte changed, made here in memory and never written, is refused
/// `GuestMismatch` by replay on both backends.
#[test]
fn guest_utf8_s_03_1_e3_a_record_against_a_changed_guest_is_refused() {
    let guest = committed(MICROPYTHON);
    let mut changed = guest.clone();
    let at = changed.len() / 2;
    changed[at] ^= 0x01;
    assert_ne!(sha(&changed), sha(&guest));
    let kvm = kvm_backend("guest_utf8_s_03_1_e3");
    for case in &CASES {
        let t = read_transcript(&committed(&format!("{EVIDENCE}/{}.record", case.record)))
            .unwrap_or_else(|e| panic!("{}: {e:?}", case.record));
        assert_eq!(
            t.guest_sha256,
            sha(&guest),
            "{}: not the committed guest",
            case.record
        );
        for backend in [Some(&Backend::Process), kvm.as_ref()]
            .into_iter()
            .flatten()
        {
            assert_eq!(
                replay(backend, &changed, &t),
                Err(Reason::GuestMismatch),
                "{}",
                case.record
            );
        }
    }
}

/// The four calls of `hyalos.abi/2` (`ABI.md`), as `(module, name, is a function)`.
fn abi_2_calls() -> BTreeSet<(String, String, bool)> {
    ["read", "infer", "effect", "return"]
        .iter()
        .map(|name| ("hyalos".to_string(), name.to_string(), true))
        .collect()
}

/// 12.4: the committed MicroPython guest's imports, as `wasmi`'s module reader lists them in this
/// build, are the four `hyalos.abi/2` calls and nothing else, it exports `run` and `memory`, and it
/// runs on KVM under `hyalos.profile/2` on Slice 8's seed 0 triage inputs (it replaces
/// `python_s_04_4_e1`).
#[test]
fn capsules_12_4_the_micropython_guest_imports_only_the_abi_2_calls() {
    let guest = committed(MICROPYTHON);
    let module = wasmi::Module::new(&wasmi::Engine::default(), &guest).unwrap();
    let imports: BTreeSet<(String, String, bool)> = module
        .imports()
        .map(|i| {
            let func = matches!(i.ty(), wasmi::ExternType::Func(_));
            (i.module().to_string(), i.name().to_string(), func)
        })
        .collect();
    assert_eq!(imports, abi_2_calls());
    let exports: BTreeSet<String> = module.exports().map(|e| e.name().to_string()).collect();
    assert!(
        exports.contains("run") && exports.contains("memory"),
        "{exports:?}"
    );
    let Some(kvm) = kvm_backend("capsules_12_4") else {
        return;
    };
    let seed_0 = case("seed-0");
    let ran = run_case(&kvm, seed_0, 0);
    assert_eq!(outcome(&ran), seed_0.outcome);
    assert_eq!(
        ran.unwrap().profile.as_deref(),
        Some(hyalos_profile::PROFILE_2.name)
    );
}

/// `value` as unsigned LEB128.
fn leb(mut value: usize, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn read_leb(bytes: &[u8], at: &mut usize) -> usize {
    let (mut value, mut shift) = (0, 0);
    loop {
        let byte = bytes[*at];
        *at += 1;
        value |= usize::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return value;
        }
        shift += 7;
    }
}

/// A copy of `guest` with one more import, `env.leak`, a mutable `i32` global. The guest's own
/// globals are all mutable `i32`s, so the copy stays valid with every global index moved by one,
/// and the loader can refuse it only for the import.
fn with_leaked_import(guest: &[u8]) -> Vec<u8> {
    let mut out = guest[..8].to_vec();
    let mut at = 8;
    let mut added = false;
    while at < guest.len() {
        let id = guest[at];
        at += 1;
        let size = read_leb(guest, &mut at);
        let payload = &guest[at..at + size];
        at += size;
        if id != 2 {
            out.push(id);
            leb(size, &mut out);
            out.extend_from_slice(payload);
            continue;
        }
        let mut p = 0;
        let count = read_leb(payload, &mut p);
        let mut section = Vec::new();
        leb(count + 1, &mut section);
        section.extend_from_slice(&payload[p..]);
        section.extend_from_slice(&[
            3, b'e', b'n', b'v', 4, b'l', b'e', b'a', b'k', 0x03, 0x7f, 1,
        ]);
        out.push(2);
        leb(section.len(), &mut out);
        out.extend_from_slice(&section);
        added = true;
    }
    assert!(added, "the guest has no import section");
    out
}

/// 12.5: the committed MicroPython guest with one more import is refused `BadImport` when it is
/// loaded on KVM under `hyalos.profile/2`, and on the process backend, on Slice 8's seed 0 triage
/// inputs: the import check comes before the guest runs (it replaces `python_s_04_4_e2`).
#[test]
fn capsules_12_5_a_micropython_guest_with_one_more_import_is_refused() {
    let Some(kvm) = kvm_backend("capsules_12_5") else {
        return;
    };
    let guest = with_leaked_import(&committed(MICROPYTHON));
    let module = wasmi::Module::new(&wasmi::Engine::default(), &guest).unwrap();
    assert_eq!(module.imports().len(), abi_2_calls().len() + 1);
    let seed_0 = case("seed-0");
    for backend in [&Backend::Process, &kvm] {
        let ran = execute_as(5, backend, &guest, case_inputs(seed_0), mode(seed_0, 0));
        assert_eq!(ran.map(|_| ()), Err(Reason::BadImport));
    }
}

// Slice 10 of `docs/plans/hyalos-kernel-connectors`: the dependency-advisory triage task
// (`hyalos-os/tasks/advisories/`). Every run here is on the process backend.

const ADVISORIES: &str = "hyalos-os/tasks/advisories";
/// `QUESTION_CEILING`'s 200 and `MAX_DATA_BYTES` (16,777,216, `hyalos-os/audit/src/contract.rs:29`),
/// the measuring contract's `accepts`, as `Contract::accepts` allows them (`contract.rs:162-173`).
const CEILING_BYTES: u32 = 16_777_216;

fn advisories(file: &str) -> Vec<u8> {
    committed(&format!("{ADVISORIES}/{file}"))
}

/// The committed `fetched.input`'s records: the contract, the SDK, the script, then the data.
fn fetched() -> Vec<Vec<u8>> {
    let path = repo().join(ADVISORIES).join("fetched.input");
    inputs::read_inputs(path.to_str().unwrap())
        .unwrap_or_else(|_| panic!("fetched.input is not framed inputs"))
}

/// The committed advisories contract with `questions` and `accepts` replaced: the rest, its prompt
/// included, is the committed bytes.
fn advisories_with(questions: u32, records: u32, record_bytes: u32, bytes: u32) -> Vec<u8> {
    let text = String::from_utf8(advisories("contract")).unwrap();
    let start = text.find(r#","questions":"#).unwrap();
    let end = text.find(r#","returns":"#).unwrap();
    let changed = format!(
        r#"{},"questions":{questions},"code":2,"accepts":{{"records":{records},"record_bytes":{record_bytes},"bytes":{bytes}}}{}"#,
        &text[..start],
        &text[end..]
    );
    let parsed = Contract::parse(changed.as_bytes()).expect("the changed contract parses");
    assert_eq!(
        (parsed.records, parsed.record_bytes, parsed.bytes),
        (records, record_bytes, bytes)
    );
    changed.into_bytes()
}

/// The measuring contract (design §2.16 B7): `accepts` at the ceiling and `questions` 200.
fn measuring() -> Vec<u8> {
    advisories_with(
        QUESTION_CEILING,
        QUESTION_CEILING,
        CEILING_BYTES,
        CEILING_BYTES,
    )
}

/// One advisories run on the process backend: `contract`, `sdk`, the committed script, `data`.
fn advisories_run(
    contract: Vec<u8>,
    sdk: Vec<u8>,
    data: Vec<Vec<u8>>,
    mode: Mode,
) -> Result<Transcript, Reason> {
    execute_as(
        5,
        &Backend::Process,
        &committed(MICROPYTHON),
        [vec![contract, sdk, advisories("script.py")], data].concat(),
        mode,
    )
}

/// The one effect's body, as text.
fn body(t: &Transcript) -> String {
    assert_eq!(t.effects.len(), 1, "not exactly one effect");
    assert_eq!(t.effects[0].kind, hyalos_audit::CHAT);
    String::from_utf8(unhex(&t.effects[0].body_hex).unwrap()).unwrap()
}

/// 10.4: one full run of the advisories guest on `CONNECTORS_MEASURE_INPUT`'s data records under
/// the measuring contract, run by `hyalos-os/tasks/advisories/measure-accepts.sh`. It prints the
/// outcome, then the three values `accepts` takes, measured as `Contract::accepts` measures them,
/// and whether a run that ended was within `hyalos.profile/2`. It asserts nothing: the script is the
/// oracle.
#[test]
#[ignore = "the run of measure-accepts.sh"]
fn connectors_10_4_monitor_make_accepts_run() {
    let input = env::var("CONNECTORS_MEASURE_INPUT").expect("CONNECTORS_MEASURE_INPUT");
    let records = inputs::read_inputs(&input).unwrap_or_else(|_| panic!("cannot read the input"));
    let data = records.get(3..).unwrap_or_default().to_vec();
    let contract = measuring();
    let sdk = generated(&contract);
    let run = advisories_run(contract, sdk, data.clone(), Mode::Record { seed: 0 });
    println!("outcome {}", outcome(&run));
    println!("records {}", data.len());
    println!(
        "record_bytes {}",
        data.iter().map(Vec::len).max().unwrap_or(0)
    );
    println!("bytes {}", data.iter().map(Vec::len).sum::<usize>());
    let within = run.as_ref().is_ok_and(|t| {
        t.profile.as_deref() == Some(hyalos_profile::PROFILE_2.name)
            && hyalos_profile::CURRENT == &hyalos_profile::PROFILE_2
            && t.fuel_used <= hyalos_profile::PROFILE_2.fuel
            && hyalos_profile::PROFILE_2.fuel == 200_000_000
            && hyalos_profile::PROFILE_2.max_memory == 4 * 1024 * 1024
    });
    println!(
        "within hyalos.profile/2 {}",
        if within { "yes" } else { "no" }
    );
}

/// S-09.1.e1: the advisories contract grants the chat kind only, and asks each data record one
/// `choice` question, `priority`: `patch-now`, `patch-this-week` or `track`.
#[test]
fn connectors_s_09_1_e1_monitor_the_advisories_contract_grants_the_chat_kind_only() {
    let contract = advisories("contract");
    assert_ne!(contract.last(), Some(&b'\n'), "a trailing newline");
    let parsed = Contract::parse(&contract).expect("the committed contract parses");
    assert_eq!(parsed.may_touch, [hyalos_audit::CHAT]);
    assert_eq!(parsed.asks.len(), 1);
    let priority = &parsed.asks[0];
    assert_eq!((priority.id, priority.name.as_str()), (0, "priority"));
    assert_eq!(
        priority.answer,
        AnswerType::Choice(
            ["patch-now", "patch-this-week", "track"]
                .map(String::from)
                .to_vec()
        )
    );
    assert_eq!(parsed.code, 2);
    assert_eq!(parsed.returns, 4096);
    // One question per data record: the script asks each record once.
    let script = String::from_utf8(advisories("script.py")).unwrap();
    assert_eq!(script.matches("task.ask.priority(").count(), 1);
    assert_eq!(script.matches("task.chat.post(").count(), 1);
}

/// 10.5, the independent oracle: `fetched.input` is accepted under the committed contract and its
/// run ends with a result and one chat effect; the same input with one data record more than
/// `accepts.records` is refused `InputLimit` before the guest loads; `questions` equals
/// `accepts.records`; and `accepts.records` is at most `QUESTION_CEILING`.
#[test]
fn connectors_s_09_1_monitor_oracle_fetched_input_is_inside_accepts_and_one_more_is_not() {
    let records = fetched();
    let contract = Contract::parse(&records[0]).unwrap();
    assert_eq!(
        records[0],
        advisories("contract"),
        "not the committed contract"
    );
    assert_eq!(records[1], advisories("sdk.py"), "not the committed SDK");
    assert_eq!(
        records[2],
        advisories("script.py"),
        "not the committed script"
    );
    assert!(
        contract.accepts(&records[1..]),
        "fetched.input is outside accepts"
    );
    let data = records[3..].to_vec();
    assert_eq!(
        data.len() as u32,
        contract.records,
        "accepts.records is not the measured count"
    );
    let ran = advisories_run(
        records[0].clone(),
        records[1].clone(),
        data.clone(),
        Mode::Record { seed: 0 },
    );
    assert_eq!(outcome(&ran), format!("result ok {} effects 1", data.len()));
    let mut more = records.clone();
    more.push(data[0].clone());
    assert_eq!(more.len() - 3, contract.records as usize + 1);
    assert!(!contract.accepts(&more[1..]));
    // Refused before the guest loads: a guest that is not a module is never read.
    for guest in [committed(MICROPYTHON), b"not a guest".to_vec()] {
        let refused = execute_as(
            5,
            &Backend::Process,
            &guest,
            more.clone(),
            Mode::Record { seed: 0 },
        );
        assert_eq!(refused.map(|_| ()), Err(Reason::InputLimit));
    }
    assert_eq!(contract.questions, contract.records);
    assert!(contract.records <= QUESTION_CEILING);
    assert!(contract.records >= 1);
}

/// S-09.4.e1: inputs with one data record more than `accepts.records` allows, each record and the
/// total within their own limits, are refused `InputLimit` before the guest loads.
#[test]
fn connectors_s_09_4_e1_monitor_one_record_past_accepts_is_input_limit() {
    let records = fetched();
    let contract = Contract::parse(&records[0]).unwrap();
    let data = &records[3..];
    // The smallest record, again, keeps the record and byte limits if any record can.
    let smallest = data.iter().min_by_key(|r| r.len()).unwrap().clone();
    let mut more = records.clone();
    more.push(smallest);
    let total: usize = more[3..].iter().map(Vec::len).sum();
    assert_eq!(more.len() - 3, contract.records as usize + 1);
    if total <= contract.bytes as usize {
        // Only the record count is past `accepts`.
        assert!(
            more[3..]
                .iter()
                .all(|r| r.len() <= contract.record_bytes as usize)
        );
    }
    let refused = advisories_run(
        more[0].clone(),
        more[1].clone(),
        more[3..].to_vec(),
        Mode::Record { seed: 0 },
    );
    assert_eq!(refused.map(|_| ()), Err(Reason::InputLimit));
    let at_the_limit = advisories_run(
        records[0].clone(),
        records[1].clone(),
        data.to_vec(),
        Mode::Record { seed: 0 },
    );
    assert!(at_the_limit.is_ok(), "the input at the limit was refused");
}

/// A data record as `hyalos-source-osv` writes it.
fn advisory(id: &str, name: &str, severity: &str) -> Vec<u8> {
    format!("{id}\tnpm\t{name}\t1.0.0\t{severity}\tA summary of {id}").into_bytes()
}

/// S-09.3.e1 (the summary's form, plan addition): the counts are of data records, that is of
/// (entry, advisory) pairs, in the order `patch-now`, `patch-this-week`, `track`; then
/// `patch-now ids:` and each `patch-now` id once, even when it matched two entries. Each record is
/// asked one question whose text is its id and severity only.
#[test]
fn connectors_s_09_3_e1_monitor_the_summary_counts_pairs_and_lists_each_patch_now_id_once() {
    let data = vec![
        advisory("GHSA-aaaa-0001", "left", "HIGH"),
        advisory("GHSA-aaaa-0001", "right", "HIGH"),
        advisory("GHSA-bbbb-0002", "left", "MODERATE"),
        advisory("GHSA-cccc-0003", "left", "-"),
        advisory("GHSA-dddd-0004", "right", "CRITICAL"),
    ];
    let contract = advisories("contract");
    let parsed = Contract::parse(&contract).unwrap();
    assert!(
        parsed.records >= 5,
        "the committed accepts takes fewer than five records"
    );
    let run = advisories_run(
        contract,
        advisories("sdk.py"),
        data.clone(),
        Mode::Forced(vec![0, 0, 1, 2, 0]),
    )
    .unwrap();
    assert_eq!(run.answers.len(), 5, "each record was asked once");
    for (answer, record) in run.answers.iter().zip(&data) {
        let text = String::from_utf8(record.clone()).unwrap();
        let fields: Vec<&str> = text.split('\t').collect();
        let question = format!("{} {}", fields[0], fields[4]);
        assert_eq!(answer.question_sha256, sha(question.as_bytes()), "{text}");
    }
    assert_eq!(
        body(&run),
        "patch-now: 3\npatch-this-week: 1\ntrack: 1\npatch-now ids:\nGHSA-aaaa-0001\nGHSA-dddd-0004\n"
    );
    assert_eq!(unhex(&run.result_hex).unwrap(), b"ok 5");
}

/// 10.2: a summary that would pass 1,800 characters is cut at a line boundary and ends with the
/// fixed `...truncated` line; one that fits is whole. Run under the measuring contract, since the
/// committed `accepts` takes too few records to pass the limit.
#[test]
fn connectors_10_2_monitor_a_long_summary_is_cut_at_a_line_and_ends_truncated() {
    let contract = measuring();
    let sdk = generated(&contract);
    let ids: Vec<String> = (0..200).map(|n| format!("GHSA-long-{n:04}-xxxx")).collect();
    let data: Vec<Vec<u8>> = ids.iter().map(|id| advisory(id, "many", "HIGH")).collect();
    let run = advisories_run(
        contract.clone(),
        sdk.clone(),
        data,
        Mode::Forced(vec![0; 200]),
    )
    .unwrap();
    let summary = body(&run);
    let head = "patch-now: 200\npatch-this-week: 0\ntrack: 0\npatch-now ids:\n";
    let full: String =
        head.to_string() + &ids.iter().map(|id| format!("{id}\n")).collect::<String>();
    assert!(full.chars().count() > 1800);
    assert!(summary.chars().count() <= 1800, "{}", summary.len());
    let kept = summary
        .strip_suffix("...truncated\n")
        .expect("no truncation line");
    assert!(kept.ends_with('\n'), "not cut at a line boundary");
    assert!(
        full.starts_with(kept),
        "the kept lines are not the summary's first lines"
    );
    // Cut as late as the truncation line allows: one more id would not have fit.
    let next = &full[kept.len()..full[kept.len()..].find('\n').unwrap() + kept.len() + 1];
    assert!(kept.len() + next.len() + "...truncated\n".len() > 1800);
    // A summary that fits is sent whole, with no truncation line.
    let few: Vec<Vec<u8>> = ids[..3]
        .iter()
        .map(|id| advisory(id, "few", "HIGH"))
        .collect();
    let run = advisories_run(contract, sdk, few, Mode::Forced(vec![0; 3])).unwrap();
    let whole = body(&run);
    assert!(!whole.contains("...truncated"));
    assert!(whole.ends_with(&format!("{}\n", ids[2])));
}

/// 10.6: the `priority` schema's prompt fits `MAX_PROMPT`, says what each choice means from the
/// severity alone, holds no `:` or `;`, and is not the default instruction.
#[test]
fn connectors_10_6_monitor_the_priority_prompt_fits_and_names_each_choice() {
    // `MAX_PROMPT` is 512 bytes (`hyalos-os/audit/src/contract.rs:28-30`, private to the audit).
    const MAX_PROMPT: usize = 512;
    let parsed = Contract::parse(&advisories("contract")).unwrap();
    let prompt = parsed.asks[0].prompt.clone().expect("no prompt");
    assert!(prompt.len() <= MAX_PROMPT, "{}", prompt.len());
    assert_ne!(prompt, hyalos_audit::contract::DEFAULT_INSTRUCTION);
    assert!(!prompt.contains(':') && !prompt.contains(';'));
    for meaning in [
        "patch-now means the severity is high or critical",
        "patch-this-week means the severity is moderate",
        "track means any other severity",
    ] {
        assert_eq!(prompt.matches(meaning).count(), 1, "{meaning}");
    }
    assert!(
        !prompt.contains("summary"),
        "a meaning reads more than the severity"
    );
}

/// The advisories `packages` is Slice 4's declared list, byte for byte (10.7).
#[test]
fn connectors_10_7_monitor_the_packages_are_slice_4s_list() {
    assert_eq!(
        advisories("packages"),
        committed("hyalos-os/connect/tests/fixtures/osv/packages")
    );
}
