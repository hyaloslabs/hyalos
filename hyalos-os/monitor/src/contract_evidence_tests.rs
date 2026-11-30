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
use hyalos_audit::Contract;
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
