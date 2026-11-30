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

/// A searched record's fill (`docs/plans/hyalos-guest-utf8`, Shared contract, Fill): after the
/// prefix `<n>\tsecurity: `, ASCII `a` (ADR-0139's record), or `é`, `一` or `😀` repeated while a
/// whole one fits, then `a` up to the size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fill {
    Ascii,
    Two,
    Three,
    Four,
}

impl Fill {
    /// The character repeated after the prefix, or none for `ascii`.
    fn character(self) -> Option<&'static str> {
        match self {
            Fill::Ascii => None,
            Fill::Two => Some("\u{e9}"),
            Fill::Three => Some("\u{4e00}"),
            Fill::Four => Some("\u{1f600}"),
        }
    }

    /// The name `CAPSULES_FILL` and `measure-accepts.sh` give it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Fill::Ascii => "ascii",
            Fill::Two => "2",
            Fill::Three => "3",
            Fill::Four => "4",
        }
    }
}

/// The fill `CAPSULES_FILL` names: `ascii` when unset, and a panic `CAPSULES_FILL <value>` on any
/// value but `ascii`, `2`, `3` and `4`.
pub(crate) fn fill_from(value: Option<&str>) -> Fill {
    match value {
        None | Some("ascii") => Fill::Ascii,
        Some("2") => Fill::Two,
        Some("3") => Fill::Three,
        Some("4") => Fill::Four,
        Some(other) => panic!("CAPSULES_FILL {other}"),
    }
}

/// The `n`th searched record in `fill`, exactly `size` bytes. A size below the prefix cuts the
/// prefix, which is ASCII, so the record is always UTF-8 and never cuts a character.
pub(crate) fn filled(n: usize, size: usize, fill: Fill) -> Vec<u8> {
    let mut record = format!("{n}\tsecurity: ").into_bytes();
    if let Some(c) = fill.character() {
        while record.len() + c.len() <= size {
            record.extend_from_slice(c.as_bytes());
        }
    }
    record.resize(size, b'a');
    record.truncate(size);
    record
}

/// 3.1's oracle, written apart from `filled`: the prefix, then `floor((size - prefix) / k)` copies
/// of the fill's `k`-byte character, then `a` for the remainder; a size below the prefix cuts it.
fn expected_fill(n: usize, size: usize, fill: Fill) -> Vec<u8> {
    let prefix = format!("{n}\tsecurity: ").into_bytes();
    if size <= prefix.len() {
        return prefix[..size].to_vec();
    }
    let (c, k) = match fill {
        Fill::Ascii => (&b"a"[..], 1),
        Fill::Two => (&b"\xc3\xa9"[..], 2),
        Fill::Three => (&b"\xe4\xb8\x80"[..], 3),
        Fill::Four => (&b"\xf0\x9f\x98\x80"[..], 4),
    };
    let copies = (size - prefix.len()) / k;
    let mut record = prefix.clone();
    record.extend(c.repeat(copies));
    record.extend(std::iter::repeat_n(b'a', size - prefix.len() - copies * k));
    record
}

/// 3.1: for each fill, record numbers of one, two and three digits, and sizes 1, 11, 12, 720, 721
/// and 16384, the builder's record is exactly the size, valid UTF-8, and equals the oracle above.
/// Among them, `n` = 10 at 720 leaves a remainder of 3 bytes in the 4-byte fill, 1 in the 2-byte
/// fill and 2 in the 3-byte fill. The `ascii` case's equality with `padded` is
/// `contract_evidence_tests::guest_utf8_3_1_the_ascii_fill_is_padded`.
#[test]
fn guest_utf8_3_1_the_fill_builder_gives_each_fill_exactly_its_size() {
    let mut remainders = std::collections::BTreeSet::new();
    for fill in [Fill::Ascii, Fill::Two, Fill::Three, Fill::Four] {
        for n in [1, 10, 100] {
            for size in [1, 11, 12, 13, 14, 720, 721, 16384] {
                let record = filled(n, size, fill);
                assert_eq!(record.len(), size, "{fill:?} {n} {size}");
                assert!(std::str::from_utf8(&record).is_ok(), "{fill:?} {n} {size}");
                assert_eq!(record, expected_fill(n, size, fill), "{fill:?} {n} {size}");
                let prefix = format!("{n}\tsecurity: ").len();
                if let (Some(c), true) = (fill.character(), size > prefix) {
                    remainders.insert((size - prefix) % c.len());
                }
            }
        }
    }
    assert_eq!(
        remainders,
        [0, 1, 2, 3].into(),
        "every remainder is covered"
    );
}

/// 3.2: `CAPSULES_FILL` unset is `ascii`, as the search ran before; each named fill is itself.
#[test]
fn guest_utf8_3_2_no_fill_is_ascii() {
    assert_eq!(fill_from(None), Fill::Ascii);
    for fill in [Fill::Ascii, Fill::Two, Fill::Three, Fill::Four] {
        assert_eq!(fill_from(Some(fill.name())), fill);
    }
}

/// 3.2: an unknown fill panics in the form `CAPSULES_BACKEND` uses.
#[test]
#[should_panic(expected = "CAPSULES_FILL 5")]
fn guest_utf8_3_2_an_unknown_fill_panics() {
    fill_from(Some("5"));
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
    let wide = filled(1, 720, Fill::Four);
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
