//! What stays of the Python guest spike's monitor side now that its rig is removed (Slice 12 of
//! `docs/plans/hyalos-kernel-capsules`, ADR-0138): the profile 2 pins it was built on, the refusal
//! of a spike record, and the check that its committed evidence lists every MicroPython case on
//! both backends. Each test names the criterion it proves. `HYALOS_REQUIRE_KVM` turns a host without
//! KVM into a failure.

use super::*;
use crate::inputs_tests::fixture_lines;
use crate::profile_tests::kvm_backend;
use std::collections::BTreeSet;
use std::path::Path;

/// SHA-256 and fuel of `task-kernel run`'s transcript file for the committed digest guest on
/// `evidence/fixtures/issues.tsv` under `hyalos.profile/2`, by seed, at this slice's base commit
/// (`6112dd0`). Both backends gave these bytes there (Slice 1, 1.6).
pub(crate) const PROFILE_2_BASE: &[(u64, &str, u64)] = &[
    (
        0,
        "0cb6dd274062e33925d46708d7648d6f9cd5f337440aeb333eb8ca10e189ca2a",
        29845,
    ),
    (
        7,
        "fa92e4576919e2ff968f3ce8849c3069b58c34c54c0627ec1783d4a0126587de",
        30886,
    ),
];

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
}

fn written(t: &Transcript) -> Vec<u8> {
    serde_json::to_vec_pretty(t).unwrap()
}

/// S-01.4.e2: the digest guest under `hyalos.profile/2` gives the
/// base commit's transcripts and fuel on both backends.
#[test]
fn python_s_01_4_e2_profile_2_transcripts_hold() {
    let Some(kvm) = kvm_backend("python_s_01_4_e2") else {
        return;
    };
    let guest = fs::read(root().join("guest/digest.wasm")).unwrap();
    let issues = root().join("evidence/fixtures/issues.tsv");
    let inputs = fixture_lines(&issues);
    for &(seed, base, fuel) in PROFILE_2_BASE {
        for backend in [&Backend::Process, &kvm] {
            let t = execute_v4(backend, &guest, inputs.clone(), Mode::Record { seed }).unwrap();
            assert_eq!(t.profile.as_deref(), Some("hyalos.profile/2"));
            assert_eq!(sha(&written(&t)), base, "seed {seed}");
            assert_eq!(t.fuel_used, fuel, "seed {seed}");
        }
    }
}

/// S-01.3.e1 (Slice 1 of `docs/plans/hyalos-kernel-capsules`): on the kernel image built with
/// `portable-dispatch`, the pinned profile 2 transcripts keep their hash and `fuel_used` on KVM.
#[test]
fn capsules_s_01_3_e1_profile_2_pins_hold_on_the_rebuilt_image() {
    let Some(kvm) = kvm_backend("capsules_s_01_3_e1") else {
        return;
    };
    let guest = fs::read(root().join("guest/digest.wasm")).unwrap();
    let issues = root().join("evidence/fixtures/issues.tsv");
    let inputs = fixture_lines(&issues);
    for &(seed, base, fuel) in PROFILE_2_BASE {
        let t = execute_v4(&kvm, &guest, inputs.clone(), Mode::Record { seed }).unwrap();
        assert_eq!(t.profile.as_deref(), Some("hyalos.profile/2"));
        assert_eq!(sha(&written(&t)), base, "seed {seed}");
        assert_eq!(t.fuel_used, fuel, "seed {seed}");
    }
}

/// S-01.4.e1: a build refuses a record naming `hyalos.spike/1` as an unknown profile, and its
/// reason table is the 34 entries every build has since `BadContract`, `BadInputs`, `InputLimit`,
/// `ResultLimit` and `QuestionLimit` joined it (ADR-0138).
#[test]
fn python_s_01_4_e1_a_default_build_refuses_a_spike_record() {
    let guest = wat::parse_str(with_run("(call $ret (i32.const 0) (i32.const 1))")).unwrap();
    let inputs = vec![br#"{"asks":[0],"may_touch":[0]}"#.to_vec()];
    let t = execute_v4(
        &Backend::Process,
        &guest,
        inputs.clone(),
        Mode::Record { seed: 0 },
    )
    .unwrap();
    let spike = Transcript {
        profile: Some("hyalos.spike/1".into()),
        task: task_v4("hyalos.spike/1", &sha(&guest), &inputs).unwrap(),
        ..t
    };
    assert_eq!(
        read_transcript(&written(&spike)).unwrap_err(),
        "unknown profile hyalos.spike/1"
    );
    assert_eq!(hyalos_profile::lookup("hyalos.spike/1"), None);
    assert_eq!(runner::REASONS.len(), 34);
}

/// The repository's root, which `expected.tsv`'s paths are relative to.
fn repo() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// One line of `spikes/438/evidence/expected.tsv`: its id, whether it lists both backends, whether
/// it ends with a result, and its record.
struct Case {
    id: String,
    both: bool,
    result: bool,
    record: Option<String>,
}

fn cases() -> Vec<Case> {
    let text = fs::read_to_string(repo().join("spikes/438/evidence/expected.tsv")).unwrap();
    let cases: Vec<Case> = text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|line| {
            let f: Vec<&str> = line.split('\t').collect();
            let [id, _, _, _, _, _, _, backends, out, record] = f[..] else {
                panic!("expected.tsv: a line without ten fields: {line:?}");
            };
            Case {
                id: id.into(),
                both: match backends {
                    "both" => true,
                    "process" => false,
                    _ => panic!("{id}: backends {backends:?}"),
                },
                result: match out.split_once(' ') {
                    Some(("result", _)) => true,
                    Some(("refused", _)) => false,
                    _ => panic!("{id}: outcome {out:?}"),
                },
                record: (record != "-").then(|| record.into()),
            }
        })
        .collect();
    assert!(!cases.is_empty(), "expected.tsv lists no case");
    cases
}

/// The runtimes and case ids that `spikes/438/README.md` names on a `process-only:` line.
fn process_only() -> BTreeSet<String> {
    let text = fs::read_to_string(repo().join("spikes/438/README.md")).unwrap();
    text.lines()
        .filter_map(|l| l.strip_prefix("process-only: "))
        .filter_map(|l| l.split_once(" — "))
        .map(|(name, _)| name.to_string())
        .collect()
}

/// S-01.4.e1 (Slice 1 of `docs/plans/hyalos-kernel-capsules`): every MicroPython case in
/// `expected.tsv`, the eight hostile ones included, lists `both`; each that ends with a result
/// names a committed record that exists, and a refused one names none. It reads committed files
/// only, so it needs no spike build (Slice 12).
#[test]
fn capsules_s_01_4_e1_every_micropython_case_is_listed_both() {
    let cases: Vec<Case> = cases()
        .into_iter()
        .filter(|c| c.id.starts_with("micropython-"))
        .collect();
    assert_eq!(cases.len(), 12, "the MicroPython cases");
    assert_eq!(
        cases.iter().filter(|c| c.id.contains("-hostile-")).count(),
        8,
        "the hostile MicroPython cases"
    );
    for case in &cases {
        assert!(case.both, "{}: listed process only", case.id);
        match (case.result, &case.record) {
            (true, Some(record)) => assert!(
                fs::metadata(repo().join(record)).is_ok_and(|m| m.len() > 0),
                "{}: no committed record {record}",
                case.id
            ),
            (false, None) => {}
            _ => panic!(
                "{}: a result needs a record and a refusal has none",
                case.id
            ),
        }
    }
    assert!(!process_only().contains("micropython"));
}
