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

// docs/plans/hyalos-guest-utf8, Slice 2: the strict guest and the SDK's native skip. Each test runs
// the committed guest on both backends, never CPython.

/// A run of the committed guest over the triage contract, an SDK, a script and data, ending in a
/// result: its transcript, or the refusal.
fn triage_run(test: &str, sdk: Vec<u8>, script: &[u8], data: &[&[u8]]) -> Transcript {
    let contract = committed("hyalos-os/tasks/triage/contract");
    let outcome = run(test, contract, sdk, script, data);
    let bytes = outcome.unwrap_or_else(|r| panic!("{test}: refused {r:?}"));
    serde_json::from_slice(&bytes).unwrap()
}

fn result_text(t: &Transcript) -> String {
    String::from_utf8(unhex(&t.result_hex).unwrap()).unwrap()
}

/// Decodes every data record with the guest's own `bytes.decode` and finishes with one mark per
/// record: its length in characters, or `-` when the decode raised `UnicodeError`.
const DECODE: &[u8] = b"import _hyalos
from hyalos import task
out = \"\"
i = 3
while True:
    r = _hyalos.read(i)
    if r is None:
        break
    try:
        out += str(len(r.decode())) + \",\"
    except UnicodeError:
        out += \"-,\"
    i += 1
task.finish(out)
";

/// S-01.1's rows, each with its id.
const S_01_1_ROWS: [(&str, &[u8]); 18] = [
    ("S-01.1.e1", b"caf\xc3\xa9"),
    ("S-01.1.e2", b"\xf0\x9f\x98\x80"),
    ("S-01.1.e3", b"\xed\x9f\xbf"),
    ("S-01.1.e3", b"\xee\x80\x80"),
    ("S-01.1.e4", b"\xf4\x8f\xbf\xbf"),
    ("S-01.1.e5", b"\xc0\x80"),
    ("S-01.1.e6", b"\xe0\x80\x80"),
    ("S-01.1.e6", b"\xf0\x80\x80\x80"),
    ("S-01.1.e7", b"\xed\xa0\x80"),
    ("S-01.1.e8", b"\xf4\x90\x80\x80"),
    ("S-01.1.e8", b"\xf5\x80\x80\x80"),
    ("S-01.1.e9", b"\xff\xfe"),
    ("S-01.1.e9", b"\x80"),
    ("S-01.1.e9", b"\xe2\x82"),
    ("S-01.1.e10", b"\xc1\xbf"),
    // The same forms after ASCII, so the check also runs mid-string.
    ("S-01.1.e1", b"457\tcaf\xc3\xa9"),
    ("S-01.1.e7", b"457\t\xed\xa0\x80"),
    ("S-01.1.e5", b"457\t\xc0\x80"),
];

/// The boundary sweep of `design.md` §2: every lead class, with each continuation edge (7F, 80,
/// 8F, 90, 9F, A0, BF, C0) as its second byte and, for 3- and 4-byte leads, as its last; and each
/// form cut one byte short.
fn sweep() -> Vec<Vec<u8>> {
    const LEADS: [u8; 26] = [
        0x00, 0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0, 0xc1, 0xc2, 0xdf, 0xe0, 0xe1, 0xec,
        0xed, 0xee, 0xef, 0xf0, 0xf1, 0xf3, 0xf4, 0xf5, 0xf7, 0xf8, 0xff,
    ];
    const EDGES: [u8; 8] = [0x7f, 0x80, 0x8f, 0x90, 0x9f, 0xa0, 0xbf, 0xc0];
    let mut cases = Vec::new();
    for lead in LEADS {
        let len = match lead {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => 2,
        };
        let second = match lead {
            0xe0 => 0xa0,
            0xf0 => 0x90,
            _ => 0x80,
        };
        for edge in EDGES {
            let mut case = vec![lead, edge];
            case.resize(len, 0x80);
            cases.push(case);
            if len > 2 {
                let mut case = vec![lead, second];
                case.resize(len - 1, 0x80);
                case.push(edge);
                cases.push(case);
            }
        }
        let mut cut = vec![lead, second];
        cut.resize(len - 1, 0x80);
        cases.push(cut);
    }
    cases
}

/// S-01.1, e1 to e10, and the boundary sweep: the guest's `bytes.decode` returns a `str` exactly
/// when `std::str::from_utf8` accepts the bytes, and the `str` has as many characters.
#[test]
fn guest_utf8_s_01_1_the_guests_decode_accepts_exactly_what_from_utf8_accepts() {
    let mut cases: Vec<(String, Vec<u8>)> = S_01_1_ROWS
        .iter()
        .map(|(id, bytes)| (id.to_string(), bytes.to_vec()))
        .collect();
    cases.extend(
        sweep()
            .into_iter()
            .map(|bytes| ("sweep".to_string(), bytes)),
    );
    let sdk = committed("hyalos-os/tasks/triage/sdk.py");
    for (run_at, chunk) in cases.chunks(200).enumerate() {
        let data: Vec<&[u8]> = chunk.iter().map(|(_, bytes)| bytes.as_slice()).collect();
        let t = triage_run(
            &format!("guest_utf8_s_01_1_{run_at}"),
            sdk.clone(),
            DECODE,
            &data,
        );
        let marks = result_text(&t);
        let marks: Vec<&str> = marks.strip_suffix(',').unwrap().split(',').collect();
        assert_eq!(marks.len(), chunk.len(), "one mark per record");
        for ((id, bytes), mark) in chunk.iter().zip(marks) {
            let want = match std::str::from_utf8(bytes) {
                Ok(text) => text.chars().count().to_string(),
                Err(_) => "-".to_string(),
            };
            assert_eq!(
                mark, want,
                "{id}: the guest and from_utf8 differ on {bytes:02x?}"
            );
        }
        assert!(t.answers.is_empty());
    }
}

/// S-01.4, e1 to e3: unicode `str` is the only feature the configuration adds. `max` and a float
/// still fail with the outcome they had under the guest before unicode `str` (recorded in
/// `docs/plans/hyalos-guest-utf8/progress/slice-02.md`, 2.1).
#[test]
fn guest_utf8_s_01_4_unicode_str_is_the_only_feature_the_configuration_adds() {
    let cases: [(&str, &[u8], &str); 3] = [
        (
            "S-01.4.e1",
            b"from hyalos import task\ns = \"\xc3\xa9\"\ntask.finish(str(s.encode() == b\"\\xc3\\xa9\") + \" \" + str(len(s)))\n",
            "True 1",
        ),
        (
            "S-01.4.e2",
            b"from hyalos import task\ntask.finish(str(max(1, 2)))\n",
            "error NameError",
        ),
        (
            "S-01.4.e3",
            b"from hyalos import task\nx = 1.5\ntask.finish(\"float\")\n",
            "error SyntaxError",
        ),
    ];
    let sdk = committed("hyalos-os/tasks/triage/sdk.py");
    for (id, script, want) in cases {
        let t = triage_run(&format!("guest_utf8_s_01_4_{id}"), sdk.clone(), script, &[]);
        assert_eq!(result_text(&t), want, "{id}");
    }
}

/// A 720-byte record: the prefix `<n>\tsecurity: `, then `\u{1F600}` while a whole one fits,
/// then ASCII `a`.
fn emoji_record(n: usize, size: usize) -> Vec<u8> {
    let mut record = format!("{n}\tsecurity: ").into_bytes();
    while record.len() + 4 <= size {
        record.extend_from_slice("\u{1F600}".as_bytes());
    }
    record.resize(size, b'a');
    record
}

/// Reads the records through the generated SDK, then asks one question about all of them joined,
/// so every read comes before it, and finishes with the count and the records.
const SKIP: &[u8] = b"from hyalos import task
records = task.read_inputs()
task.ask.classify(\"|\".join(records))
task.finish(str(len(records)) + \"|\" + \"|\".join(records))
";

/// One S-02.2 row: its id, the data records in order, and the records the SDK keeps.
struct SkipCase<'a> {
    id: &'a str,
    data: Vec<&'a [u8]>,
    kept: Vec<&'a str>,
}

/// S-02.2, e1 to e3 and e5: under the guest, the generated triage SDK leaves out exactly the
/// records the strict decode refuses, before the one question, and keeps every other one in
/// order. The run ends with a result.
#[test]
fn guest_utf8_s_02_2_the_sdk_skips_exactly_what_the_guest_refuses() {
    let sdk = generated(
        &committed("hyalos-os/tasks/triage/contract"),
        "guest-utf8-s-02-2",
    );
    assert_eq!(sdk, committed("hyalos-os/tasks/triage/sdk.py"));
    let wide = emoji_record(1, 720);
    assert_eq!(wide.len(), 720);
    let cases = [
        SkipCase {
            id: "S-02.2.e1",
            data: vec![
                b"457\tfix a crash",
                b"\xff\xfe",
                b"\xed\xa0\x80",
                "caf\u{e9}".as_bytes(),
            ],
            kept: vec!["457\tfix a crash", "caf\u{e9}"],
        },
        SkipCase {
            id: "S-02.2.e2",
            data: vec![b"0\tok", b"1\t\xc0\x80"],
            kept: vec!["0\tok"],
        },
        SkipCase {
            id: "S-02.2.e3",
            data: vec![b"0\tok", b"1\t\xf4\x90\x80\x80"],
            kept: vec!["0\tok"],
        },
        SkipCase {
            id: "S-02.2.e5",
            data: vec![&wide],
            kept: vec![std::str::from_utf8(&wide).unwrap()],
        },
    ];
    for SkipCase { id, data, kept } in cases {
        let t = triage_run(&format!("guest_utf8_s_02_2_{id}"), sdk.clone(), SKIP, &data);
        let joined = kept.join("|");
        assert_eq!(
            result_text(&t),
            format!("{}|{joined}", kept.len()),
            "{id}: the records kept"
        );
        assert_eq!(t.answers.len(), 1, "{id}: one question");
        assert_eq!(
            t.answers[0].question_sha256,
            sha(joined.as_bytes()),
            "{id}: the question saw every kept record"
        );
    }
}
