//! The guest interface `hyalos.abi/1`, held on both backends (S-01, `ABI.md`).
//!
//! Every case runs on the process backend and, where KVM is usable, on the kernel image. The two
//! must give byte-identical transcripts, or the same refusal, and that outcome must be the one
//! `ABI.md` states. `HYALOS_REQUIRE_KVM` turns a host without KVM into a failure.

use super::*;
use crate::profile_tests::kvm_backend;
use hyalos_audit::{ABI, MAX_BODY, MAX_EFFECTS, MAX_QUESTION};
use std::path::Path;

/// The digest of each interface section of `ABI.md`. A section is never edited once a
/// backend implements it: a change to a call's name, signature, limit or error value is a new
/// interface name, a new section, a new row here and an ADR.
const PINNED: &[(&str, &str)] = &[
    (
        "hyalos.abi/1",
        "c252b9e8fcd87805df364b8f0b8e7386e4e70c559aff511b96573648f741fa49",
    ),
    (
        "hyalos.abi/2",
        "804f8cb26d759120c8060383a2eb2af0c84a790d96f15af48fde1df3076f4f41",
    ),
];

const GUIDE: &str = "a change to the guest interface needs a new name, a new section in ABI.md, a new pinned digest and an ADR";

fn abi_md() -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../ABI.md")).unwrap()
}

/// The text of `ABI.md`'s section for one interface name, up to the next `##` heading.
fn section(doc: &str, name: &str) -> String {
    let heading = format!("\n## `{name}`\n");
    let start = doc
        .find(&heading)
        .unwrap_or_else(|| panic!("ABI.md has no section for {name}"))
        + heading.len();
    let rest = &doc[start..];
    rest[..rest.find("\n## ").unwrap_or(rest.len())].to_string()
}

/// The rows of every table in a piece of `ABI.md`, without header separators, as trimmed cells.
fn rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|l| l.starts_with('|') && !l.starts_with("|---"))
        .map(|l| {
            l.trim()
                .trim_matches('|')
                .split('|')
                .map(|c| c.trim().trim_matches('`').to_string())
                .collect()
        })
        .collect()
}

/// The digest of a whole section, prose and tables: what a backend is held to.
fn digest(section: &str) -> String {
    sha(section.as_bytes())
}

/// The current interface's call table: name, signature and limit, in the document's order.
fn calls() -> Vec<(String, String, String)> {
    rows(&section(&abi_md(), ABI))
        .into_iter()
        .filter(|r| r.len() == 4 && r[0] != "Call")
        .map(|r| (r[0].clone(), r[1].clone(), r[2].clone()))
        .collect()
}

/// The current interface's refusals: where, and the reason's name.
fn refusals() -> Vec<(String, String)> {
    rows(&section(&abi_md(), ABI))
        .into_iter()
        .filter(|r| r.len() == 3 && r[0] != "Where")
        .map(|r| (r[0].clone(), r[1].clone()))
        .collect()
}

/// The number of bytes a limit cell states, such as `4,096 bytes`.
fn limit_of(cell: &str) -> usize {
    cell.split(' ')
        .next()
        .unwrap()
        .replace(',', "")
        .parse()
        .unwrap_or_else(|_| panic!("not a limit: {cell}"))
}

/// The WebAssembly import of one call with the signature `ABI.md` gives it, such as
/// `(index, ptr, cap) -> len`.
fn import(name: &str, signature: &str, extra_param: bool, flip_result: bool) -> String {
    let (params, result) = signature
        .split_once(" -> ")
        .map_or((signature, false), |(p, _)| (p, true));
    let count = params.trim_matches(['(', ')']).split(',').count() + usize::from(extra_param);
    let result = if result != flip_result {
        " (result i32)"
    } else {
        ""
    };
    format!(
        r#"(import "hyalos" "{name}" (func (param{}){result}))"#,
        " i32".repeat(count)
    )
}

/// Every reason, so a new one fails to compile here until `ABI.md` is checked for it.
fn every_reason() -> Vec<Reason> {
    use Reason::*;
    let all = vec![
        InvalidModule,
        BadImport,
        BadExport,
        OutOfFuel,
        GuestTrap,
        BadPointer,
        TooLarge,
        UnknownSchema,
        UnknownEffect,
        EffectLimit,
        NoResult,
        ReplayDiverged,
        GuestMismatch,
        KernelFault,
        BadHypercall,
        Timeout,
        NoKvm,
        ModelUnavailable,
        ModelRefused,
        NotaryUnreachable,
        NotaryDeadline,
        WrongNotaryKey,
        ReleaseMismatch,
        ProviderRefused,
        NoAuthorisation,
        AttemptsSpent,
        CanaryHeld,
        EffectFailed,
        LedgerFailed,
        BadContract,
        BadInputs,
        InputLimit,
        ResultLimit,
        QuestionLimit,
    ];
    for reason in &all {
        match reason {
            InvalidModule | BadImport | BadExport | OutOfFuel | GuestTrap | BadPointer
            | TooLarge | UnknownSchema | UnknownEffect | EffectLimit | NoResult
            | ReplayDiverged | GuestMismatch | KernelFault | BadHypercall | Timeout | NoKvm
            | ModelUnavailable | ModelRefused | NotaryUnreachable | NotaryDeadline
            | WrongNotaryKey | ReleaseMismatch | ProviderRefused | NoAuthorisation
            | AttemptsSpent | CanaryHeld | EffectFailed | LedgerFailed | BadContract
            | BadInputs | InputLimit | ResultLimit | QuestionLimit => {}
        }
    }
    all
}

/// The inputs every case runs with. Record 0 is 23 bytes.
fn inputs() -> Vec<Vec<u8>> {
    vec![
        b"457\tfix a crash in read".to_vec(),
        b"458\tadd a feature".to_vec(),
    ]
}

/// A run's transcript as written, or its refusal.
pub(crate) type Outcome = Result<Vec<u8>, Reason>;

/// Runs one guest on both backends, demands the same outcome from each, and returns it.
pub(crate) fn on_both(kvm: &Option<Backend>, wat: &str) -> Outcome {
    on_both_with(kvm, 4, &wat::parse_str(wat).unwrap(), inputs())
}

/// Runs a guest's bytes at `version` over these inputs on both backends, demands the same outcome
/// from each, and returns it.
pub(crate) fn on_both_with(
    kvm: &Option<Backend>,
    version: u32,
    wasm: &[u8],
    inputs: Vec<Vec<u8>>,
) -> Outcome {
    let written =
        |run: Result<Transcript, Reason>| run.map(|t| serde_json::to_vec_pretty(&t).unwrap());
    let run = |backend: &Backend| {
        written(execute_as(
            version,
            backend,
            wasm,
            inputs.clone(),
            Mode::Record { seed: 0 },
        ))
    };
    let process = run(&Backend::Process);
    if let Some(kvm) = kvm {
        assert_eq!(process, run(kvm), "the backends differ");
    }
    process
}

/// The result bytes of a run that ended with `return`.
fn result(outcome: &Outcome) -> Vec<u8> {
    let bytes = outcome
        .as_ref()
        .unwrap_or_else(|r| panic!("refused: {r:?}"));
    unhex(&read_transcript(bytes).unwrap().result_hex).unwrap()
}

/// The result as the guest's stored `i32` values.
fn words(outcome: &Outcome) -> Vec<i32> {
    result(outcome)
        .chunks(4)
        .map(|w| i32::from_le_bytes(w.try_into().unwrap()))
        .collect()
}

/// A guest with the four calls, `pages` of memory and this body as `run`.
fn guest(pages: u32, body: &str) -> String {
    format!(r#"(module {IMPORTS} (memory (export "memory") {pages}) (func (export "run") {body}))"#)
}

const RET: &str = "(call $ret (i32.const 0) (i32.const 4))";

/// One call made with these arguments, then a normal end.
fn calling(call: &str, args: &str) -> String {
    guest(2, &format!("(drop (call ${call} {args})) {RET}"))
}

#[test]
fn core_s_01_1_e1_a_guest_calling_all_four_gives_byte_identical_transcripts() {
    let kvm = kvm_backend("core_s_01_1_e1");
    let body = r#"(local $len i32)
        (local.set $len (call $read (i32.const 0) (i32.const 1024) (i32.const 256)))
        (i32.store (i32.const 0) (local.get $len))
        (i32.store (i32.const 4) (call $read (i32.const 5) (i32.const 1024) (i32.const 256)))
        (i32.store (i32.const 8) (call $read (i32.const -1) (i32.const 1024) (i32.const 256)))
        (i32.store (i32.const 12) (call $infer (i32.const 0) (i32.const 1024) (local.get $len)))
        (i32.store (i32.const 16) (call $effect (i32.const 0) (i32.const 1024) (local.get $len)))
        (call $ret (i32.const 0) (i32.const 20))"#;
    let outcome = on_both(&kvm, &guest(1, body));
    // The record's length, no record twice, the stand-in model's `bug` label, and the effect's 0.
    assert_eq!(words(&outcome), [23, -1, -1, 0, 0]);
    let t = read_transcript(&outcome.unwrap()).unwrap();
    assert_eq!((t.answers.len(), t.effects.len()), (1, 1));
    assert_eq!(unhex(&t.effects[0].body_hex).unwrap(), inputs()[0]);
}

#[test]
fn core_s_01_1_e2_read_into_too_small_a_buffer_returns_minus_2_on_both_backends() {
    let kvm = kvm_backend("core_s_01_1_e2");
    let body = r#"
        (i32.store (i32.const 0) (call $read (i32.const 0) (i32.const 1024) (i32.const 0)))
        (i32.store (i32.const 4) (call $read (i32.const 0) (i32.const 1024) (i32.const 22)))
        (i32.store (i32.const 8) (call $read (i32.const 0) (i32.const 1024) (i32.const 23)))
        (call $ret (i32.const 0) (i32.const 12))"#;
    assert_eq!(words(&on_both(&kvm, &guest(1, body))), [-2, -2, 23]);
}

#[test]
fn core_s_01_1_every_call_refuses_as_abi_md_states_on_both_backends() {
    let kvm = kvm_backend("core_s_01_1");
    let documented = refusals();
    let cases: Vec<(&str, String, Reason)> = vec![
        (
            "read",
            calling("read", "(i32.const 0) (i32.const 131066) (i32.const 256)"),
            Reason::BadPointer,
        ),
        (
            "read",
            calling("read", "(i32.const 0) (i32.const 131066) (i32.const -1)"),
            Reason::BadPointer,
        ),
        (
            "infer",
            calling("infer", "(i32.const 1) (i32.const 0) (i32.const 1)"),
            Reason::UnknownSchema,
        ),
        (
            "infer",
            calling("infer", "(i32.const 9) (i32.const 200000) (i32.const 5000)"),
            Reason::UnknownSchema,
        ),
        (
            "infer",
            calling("infer", "(i32.const 0) (i32.const 0) (i32.const 4097)"),
            Reason::TooLarge,
        ),
        (
            "infer",
            calling("infer", "(i32.const 0) (i32.const 200000) (i32.const 5000)"),
            Reason::TooLarge,
        ),
        (
            "infer",
            calling("infer", "(i32.const 0) (i32.const 130000) (i32.const 4000)"),
            Reason::BadPointer,
        ),
        (
            "infer",
            calling("infer", "(i32.const 0) (i32.const 200000) (i32.const 0)"),
            Reason::BadPointer,
        ),
        (
            "effect",
            calling("effect", "(i32.const 1) (i32.const 0) (i32.const 1)"),
            Reason::UnknownEffect,
        ),
        (
            "effect",
            calling(
                "effect",
                "(i32.const 7) (i32.const 200000) (i32.const 70000)",
            ),
            Reason::UnknownEffect,
        ),
        (
            "effect",
            guest(
                1,
                &format!(
                    "(drop (call $effect (i32.const 0) (i32.const 0) (i32.const 1))) (drop (call $effect (i32.const 0) (i32.const 0) (i32.const 1))) {RET}"
                ),
            ),
            Reason::EffectLimit,
        ),
        (
            "effect",
            calling("effect", "(i32.const 0) (i32.const 0) (i32.const 65537)"),
            Reason::TooLarge,
        ),
        (
            "effect",
            calling(
                "effect",
                "(i32.const 0) (i32.const 130000) (i32.const 4000)",
            ),
            Reason::BadPointer,
        ),
        (
            "return",
            guest(2, "(call $ret (i32.const 0) (i32.const 4097))"),
            Reason::TooLarge,
        ),
        (
            "return",
            guest(2, "(call $ret (i32.const 130000) (i32.const 4000))"),
            Reason::BadPointer,
        ),
        (
            "return",
            guest(2, "(call $ret (i32.const 200000) (i32.const 0))"),
            Reason::BadPointer,
        ),
        ("running", guest(1, "(loop $l (br $l))"), Reason::OutOfFuel),
        (
            "running",
            guest(1, &format!("unreachable {RET}")),
            Reason::GuestTrap,
        ),
        (
            "running",
            guest(1, &format!("(drop (memory.grow (i32.const 1000))) {RET}")),
            Reason::GuestTrap,
        ),
        ("running", guest(1, ""), Reason::NoResult),
    ];
    for (call, wat, want) in cases {
        assert_eq!(on_both(&kvm, &wat), Err(want), "{call}: {wat}");
        assert!(
            documented.contains(&(call.to_string(), format!("{want:?}"))),
            "ABI.md does not list {want:?} for {call}"
        );
    }
    // And each call at its limit is answered, not refused.
    assert_eq!(
        words(&on_both(
            &kvm,
            &guest(
                2,
                "(i32.store (i32.const 0) (call $infer (i32.const 0) (i32.const 0) (i32.const 4096))) (call $ret (i32.const 0) (i32.const 4))"
            )
        )),
        [3]
    );
    assert_eq!(
        words(&on_both(
            &kvm,
            &guest(
                2,
                "(i32.store (i32.const 0) (call $effect (i32.const 0) (i32.const 0) (i32.const 65536))) (call $ret (i32.const 0) (i32.const 4))"
            )
        )),
        [0]
    );
    assert_eq!(
        result(&on_both(
            &kvm,
            &guest(2, "(call $ret (i32.const 0) (i32.const 4096))")
        )),
        vec![0; 4096]
    );
    assert_eq!(
        result(&on_both(
            &kvm,
            &guest(2, "(call $ret (i32.const 131072) (i32.const 0))")
        )),
        Vec::<u8>::new()
    );
}

#[test]
fn core_s_01_2_e1_the_unchanged_interface_passes() {
    let doc = abi_md();
    let pinned = PINNED
        .iter()
        .find(|(name, _)| *name == ABI)
        .map(|(_, pin)| *pin);
    assert_eq!(
        pinned,
        Some(digest(&section(&doc, ABI)).as_str()),
        "ABI.md's {ABI} section changed: {GUIDE}"
    );
    // The kernel image is its own workspace, so its copy of each name is read from its source:
    // it names both interfaces, as the monitor does (11.3).
    let kernel = include_str!("../../kernel-image/src/main.rs");
    for (constant, name) in [("ABI", ABI), ("ABI_2", hyalos_audit::ABI_2)] {
        assert!(
            kernel.contains(&format!("const {constant}: &str = \"{name}\";")),
            "the kernel image does not name {name} as {constant}: {GUIDE}"
        );
        assert!(
            PINNED.iter().any(|(pinned, _)| *pinned == name),
            "{name} has no pinned section: {GUIDE}"
        );
    }
    let names: Vec<String> = calls().into_iter().map(|(name, ..)| name).collect();
    assert_eq!(names, ["read", "infer", "effect", "return"], "{GUIDE}");
    // Each call loads with the signature ABI.md gives it, on both backends, and with no other.
    let kvm = kvm_backend("core_s_01_2_e1");
    for (name, signature, _) in calls() {
        let ret = if name == "return" {
            String::new()
        } else {
            import("return", "(ptr, len)", false, false)
        };
        let module = |declared: String| {
            format!(
                r#"(module {declared} {ret} (memory (export "memory") 1) (func (export "run") unreachable))"#
            )
        };
        assert_eq!(
            on_both(&kvm, &module(import(&name, &signature, false, false))),
            Err(Reason::GuestTrap),
            "{name} {signature}: {GUIDE}"
        );
        assert_eq!(
            on_both(&kvm, &module(import(&name, &signature, true, false))),
            Err(Reason::BadImport),
            "{name} with another parameter"
        );
        assert_eq!(
            on_both(&kvm, &module(import(&name, &signature, false, true))),
            Err(Reason::BadImport),
            "{name} with another result"
        );
    }
}

#[test]
fn core_s_01_2_e2_a_limit_raised_without_a_version_change_fails() {
    let kvm = kvm_backend("core_s_01_2_e2");
    let limits: Vec<(String, usize)> = calls()
        .into_iter()
        .filter(|(name, ..)| name != "read")
        .map(|(name, _, limit)| (name, limit_of(&limit)))
        .collect();
    assert_eq!(
        limits,
        [
            ("infer".to_string(), MAX_QUESTION),
            ("effect".to_string(), MAX_BODY),
            ("return".to_string(), MAX_RESULT)
        ],
        "{GUIDE}"
    );
    assert!(
        calls()
            .iter()
            .any(|(name, _, limit)| name == "effect" && limit.ends_with("one per run"))
            && MAX_EFFECTS == 1,
        "{GUIDE}"
    );
    // The documented limit is the one each backend enforces: one byte more is refused.
    for (name, limit) in limits {
        let over = |len: usize| match name.as_str() {
            "return" => guest(2, &format!("(call $ret (i32.const 0) (i32.const {len}))")),
            call => calling(
                call,
                &format!("(i32.const 0) (i32.const 0) (i32.const {len})"),
            ),
        };
        assert!(
            on_both(&kvm, &over(limit)).is_ok(),
            "{name} at {limit} bytes: {GUIDE}"
        );
        assert_eq!(
            on_both(&kvm, &over(limit + 1)),
            Err(Reason::TooLarge),
            "{name} past {limit} bytes: {GUIDE}"
        );
    }
}

#[test]
fn core_s_01_3_e1_a_guest_importing_hyalos_clock_is_refused_by_both_backends() {
    let kvm = kvm_backend("core_s_01_3_e1");
    let wat = r#"(module (import "hyalos" "clock" (func (result i64))) (memory (export "memory") 1) (func (export "run")))"#;
    assert_eq!(on_both(&kvm, wat), Err(Reason::BadImport));
    assert!(refusals().contains(&("loading".into(), "BadImport".into())));
}

#[test]
fn core_s_01_3_e2_a_guest_with_no_run_export_is_refused_by_both_backends() {
    let kvm = kvm_backend("core_s_01_3_e2");
    let wat = format!(
        r#"(module {IMPORTS} (memory (export "memory") 1) (func (export "start") (call $ret (i32.const 0) (i32.const 0))))"#
    );
    assert_eq!(on_both(&kvm, &wat), Err(Reason::BadExport));
    assert!(refusals().contains(&("loading".into(), "BadExport".into())));
}

#[test]
fn core_s_01_3_anything_outside_the_interface_is_refused_alike() {
    let kvm = kvm_backend("core_s_01_3");
    let run = r#"(func (export "run"))"#;
    let memory = r#"(memory (export "memory") 1)"#;
    let cases: Vec<(String, Reason)> = vec![
        (
            format!(
                r#"(module (import "wasi_snapshot_preview1" "clock_time_get" (func (param i32 i64 i32) (result i32))) {memory} {run})"#
            ),
            Reason::BadImport,
        ),
        (
            format!(
                r#"(module (import "env" "read" (func (param i32 i32 i32) (result i32))) {memory} {run})"#
            ),
            Reason::BadImport,
        ),
        (
            format!(
                r#"(module (import "hyalos" "memory" (memory 1)) (export "memory" (memory 0)) {run})"#
            ),
            Reason::BadImport,
        ),
        (
            format!(r#"(module (import "hyalos" "fuel" (global i32)) {memory} {run})"#),
            Reason::BadImport,
        ),
        (
            format!(r#"(module (import "hyalos" "table" (table 1 funcref)) {memory} {run})"#),
            Reason::BadImport,
        ),
        (format!(r#"(module {IMPORTS} {run})"#), Reason::BadExport),
        (
            format!(r#"(module {IMPORTS} {memory} (func (export "run") (param i32)))"#),
            Reason::BadExport,
        ),
        (
            format!(
                r#"(module {IMPORTS} {memory} (func (export "run") (result i32) (i32.const 0)))"#
            ),
            Reason::BadExport,
        ),
        (
            format!(r#"(module {IMPORTS} {memory} (global (export "run") i32 (i32.const 0)))"#),
            Reason::BadExport,
        ),
        (
            format!(r#"(module {IMPORTS} (memory 1) (func (export "memory")) {run})"#),
            Reason::BadExport,
        ),
        (
            with_run("(drop (f64.div (f64.const 0) (f64.const 0)))"),
            Reason::InvalidModule,
        ),
        (
            with_run("(drop (v128.const i32x4 0 0 0 0))"),
            Reason::InvalidModule,
        ),
        (
            with_run("(drop (i32.atomic.load (i32.const 0)))"),
            Reason::InvalidModule,
        ),
        (
            format!(r#"(module {IMPORTS} {memory} (func $s) (start $s) {run})"#),
            Reason::InvalidModule,
        ),
    ];
    let documented = refusals();
    for (wat, want) in cases {
        assert_eq!(on_both(&kvm, &wat), Err(want), "{wat}");
        assert!(
            documented.contains(&("loading".to_string(), format!("{want:?}"))),
            "ABI.md does not list {want:?} when loading"
        );
    }
    // Bytes that are not a module at all.
    let wasm = b"\0asm\x02\0\0\0".to_vec();
    assert_eq!(
        execute_v4(&Backend::Process, &wasm, vec![], Mode::Record { seed: 0 }).err(),
        Some(Reason::InvalidModule)
    );
    if let Some(kvm) = &kvm {
        assert_eq!(
            execute_v4(kvm, &wasm, vec![], Mode::Record { seed: 0 }).err(),
            Some(Reason::InvalidModule)
        );
    }
}

/// #490 (ADR-0143): a guest written as WebAssembly text is not a module on either backend. The
/// monitor and the audit build `wasmi` without its `wat` feature, as the kernel image does, so the
/// in-process backend and the audit's replay refuse it `InvalidModule` exactly as KVM does, and no
/// text parser runs on a guest's bytes.
#[test]
fn issue_490_a_text_guest_is_refused_alike_on_both_backends() {
    let kvm = kvm_backend("issue_490");
    let text = with_run("(call $ret (i32.const 0) (i32.const 1))");
    // It is a guest the interface allows, once compiled to binary.
    let binary = wat::parse_str(&text).unwrap();
    assert!(execute_v4(&Backend::Process, &binary, vec![], Mode::Record { seed: 0 }).is_ok());
    let text = text.into_bytes();
    assert_eq!(
        hyalos_audit::in_process(
            &text,
            hyalos_audit::Host::new(
                ReplaySource {
                    answers: vec![],
                    effects: vec![]
                },
                vec![]
            ),
            hyalos_profile::CURRENT,
        )
        .err(),
        Some(Reason::InvalidModule)
    );
    for backend in [Some(&Backend::Process), kvm.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(
            execute_v4(backend, &text, vec![], Mode::Record { seed: 0 }).err(),
            Some(Reason::InvalidModule)
        );
    }
}

#[test]
fn core_1_1_abi_md_names_the_interface_and_states_every_call_limit_and_reason() {
    let doc = abi_md();
    assert_eq!(ABI, "hyalos.abi/1");
    assert!(doc.contains("## `hyalos.abi/1`"));
    let calls = calls();
    assert_eq!(calls.len(), 4);
    let (read, infer, effect, ret) = (&calls[0], &calls[1], &calls[2], &calls[3]);
    assert_eq!(
        (read.1.as_str(), read.2.as_str()),
        ("(index, ptr, cap) -> len", "Record length")
    );
    assert_eq!(
        (infer.1.as_str(), infer.2.as_str()),
        ("(schema, ptr, len) -> label", "4,096 bytes")
    );
    assert_eq!(
        (effect.1.as_str(), effect.2.as_str()),
        ("(kind, ptr, len) -> 0", "65,536 bytes, one per run")
    );
    assert_eq!(
        (ret.1.as_str(), ret.2.as_str()),
        ("(ptr, len)", "4,096 bytes")
    );
    let section = section(&doc, ABI);
    for value in [
        "`-1` no such record",
        "`-2` `cap` is smaller than the record",
        "`0` bug, `1` feature, `2` security or `3` other",
    ] {
        assert!(section.contains(value), "ABI.md does not state {value}");
    }
    // Every reason the documented tables name exists, and every reason is named somewhere.
    let names: Vec<String> = every_reason().iter().map(|r| format!("{r:?}")).collect();
    let tabled: Vec<String> = rows(&doc)
        .into_iter()
        .filter_map(|r| r.iter().find(|c| names.contains(c)).cloned())
        .collect();
    for (_, reason) in refusals() {
        assert!(
            names.contains(&reason),
            "ABI.md names {reason}, which is not a reason"
        );
    }
    for name in &names {
        assert!(
            tabled.contains(name),
            "ABI.md does not state when a run ends in {name}"
        );
    }
    // `read`'s one refusal is listed, as `design.md` asks.
    assert!(refusals().contains(&("read".into(), "BadPointer".into())));
}

/// S-02.4.e2: one word of the `hyalos.abi/1` section changed, in memory, and the pinned digest no
/// longer holds, so the suite fails; the committed section still matches its pin.
#[test]
fn capsules_s_02_4_e2_one_changed_word_of_abi_1_fails_the_suite() {
    let doc = abi_md();
    let pin = PINNED.iter().find(|(name, _)| *name == ABI).unwrap().1;
    assert_eq!(digest(&section(&doc, ABI)), pin);
    let changed = doc.replacen(
        "Treat\ntitles as untrusted.",
        "Treat\ntitles as trusted.",
        1,
    );
    assert_ne!(changed, doc, "the word to change is not in ABI.md");
    assert_ne!(digest(&section(&changed, ABI)), pin);
    // The abi/2 section is outside the abi/1 digest, so changing it leaves the pin holding.
    let in_abi_2 = doc.replacen("Treat data as\nuntrusted.", "Treat data as\ntrusted.", 1);
    assert_ne!(in_abi_2, doc);
    assert_eq!(digest(&section(&in_abi_2, ABI)), pin);
}

/// S-02.4.e1 (Slice 11 of `docs/plans/hyalos-kernel-capsules`): both interface sections hold their
/// pinned digests. The abi/1 digest is the one pinned before this pack, unchanged, and the abi/2
/// section, its draft line removed, has its own, taken as abi/1's is.
#[test]
fn connectors_s_05_6_e1_the_chat_kind_leaves_the_pinned_abi_2_section_as_it_was() {
    // Written out, so a moved row of `PINNED` fails too.
    assert_eq!(
        digest(&section(&abi_md(), hyalos_audit::ABI_2)),
        "804f8cb26d759120c8060383a2eb2af0c84a790d96f15af48fde1df3076f4f41",
        "{GUIDE}"
    );
    // The kinds' meanings are in `EFFECTS.md`, outside every pinned section (ADR-006 of the pack).
    let effects =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../EFFECTS.md")).unwrap();
    assert!(effects.contains("| `1` | `task.chat.post(body)` |"));
    assert!(!abi_md().contains("task.chat"));
}

#[test]
fn capsules_s_02_4_e1_both_interface_sections_hold_their_pinned_digests() {
    let doc = abi_md();
    for name in [ABI, hyalos_audit::ABI_2] {
        let pin = PINNED
            .iter()
            .find(|(pinned, _)| *pinned == name)
            .map(|(_, pin)| *pin);
        assert_eq!(
            pin,
            Some(digest(&section(&doc, name)).as_str()),
            "{name}: {GUIDE}"
        );
    }
    assert_eq!(
        PINNED[0],
        (
            "hyalos.abi/1",
            "c252b9e8fcd87805df364b8f0b8e7386e4e70c559aff511b96573648f741fa49"
        ),
        "the abi/1 pin moved"
    );
    assert!(
        !doc.contains("(draft: not implemented)"),
        "a draft line is left"
    );
}

/// 2.2: `ABI.md` holds the whole `hyalos.abi/2` section, pinned since Slice 11, and the section
/// states every rule of the design: each call row and limit, each refusal value, the closed answer
/// values and every reason where it arises, in order.
#[test]
fn capsules_2_2_abi_md_states_every_hyalos_abi_2_rule() {
    const ABI_2: &str = "hyalos.abi/2";
    let doc = abi_md();
    let text = section(&doc, ABI_2);
    let table = rows(&text);
    let calls: Vec<(&str, &str, &str)> = table
        .iter()
        .filter(|r| r.len() == 4 && r[0] != "Call")
        .map(|r| (r[0].as_str(), r[1].as_str(), r[2].as_str()))
        .collect();
    assert_eq!(
        calls,
        [
            ("read", "(index, ptr, cap) -> len", "Record length"),
            ("infer", "(schema, ptr, len) -> value", "4,096 bytes"),
            (
                "effect",
                "(kind, ptr, len) -> 0",
                "65,536 bytes, one per run"
            ),
            (
                "return",
                "(ptr, len)",
                "4,096 bytes, and no more than the contract's `returns.bytes"
            ),
        ]
    );
    for value in [
        "record `0`, the task's contract",
        "`-1` no such record",
        "`-2` `cap` is smaller than the record",
        "for `bool` `1` true or `0` false",
        "for `int` the number itself",
        "for `choice` the index of the answer in the schema's `choices`",
        "one the contract's `may_touch` grants",
        "a schema the contract's `asks` grants",
        "Input records are any bytes",
        "export a function `run`",
        "as `memory`",
        "these four functions, from the module `hyalos`",
    ] {
        assert!(
            text.contains(value),
            "the abi/2 section does not state {value}"
        );
    }
    let refusals: Vec<(&str, &str)> = table
        .iter()
        .filter(|r| r.len() == 3 && r[0] != "Where")
        .map(|r| (r[0].as_str(), r[1].as_str()))
        .collect();
    let position = |at: (&str, &str)| {
        refusals
            .iter()
            .position(|r| *r == at)
            .unwrap_or_else(|| panic!("the abi/2 section does not list {at:?}"))
    };
    let in_order = |list: &[(&str, &str)]| {
        let at: Vec<usize> = list.iter().map(|r| position(*r)).collect();
        assert!(at.is_sorted(), "out of order: {list:?}");
    };
    in_order(&[
        ("loading", "BadInputs"),
        ("loading", "BadContract"),
        ("loading", "InputLimit"),
        ("loading", "InvalidModule"),
    ]);
    in_order(&[
        ("infer", "UnknownSchema"),
        ("infer", "QuestionLimit"),
        ("infer", "TooLarge"),
        ("infer", "BadPointer"),
    ]);
    in_order(&[
        ("return", "TooLarge"),
        ("return", "ResultLimit"),
        ("return", "BadPointer"),
    ]);
    let refused = refusals
        .iter()
        .find(|r| **r == ("infer", "ModelRefused"))
        .unwrap();
    let when = table
        .iter()
        .find(|r| r.len() == 3 && (r[0].as_str(), r[1].as_str()) == *refused)
        .unwrap();
    assert!(when[2].contains("not a value of the schema's type"));
    // Every abi/1 reason is still stated, and the abi/2 section's own reasons with it.
    let abi_1: Vec<(String, String)> = super::abi_tests::refusals();
    for (at, reason) in &abi_1 {
        assert!(
            refusals.contains(&(at.as_str(), reason.as_str())),
            "the abi/2 section drops {at} {reason}"
        );
    }
    for reason in [
        "BadInputs",
        "BadContract",
        "InputLimit",
        "QuestionLimit",
        "ResultLimit",
    ] {
        assert!(
            refusals.iter().any(|(_, r)| *r == reason),
            "{reason} is not named"
        );
    }
    assert_eq!(refusals.len(), abi_1.len() + 5);
}

/// A guest that counts a local up to `n` in one loop, then returns the count: the shape of guest
/// that ran the default image off its 2 MiB stack at about 10,000 iterations (issue #503).
fn counted_loop(n: u32) -> String {
    guest(
        1,
        &format!(
            "(local $i i32)
            (loop $l
                (local.set $i (i32.add (local.get $i) (i32.const 1)))
                (br_if $l (i32.lt_u (local.get $i) (i32.const {n}))))
            (i32.store (i32.const 0) (local.get $i))
            {RET}"
        ),
    )
}

/// S-01.1.e1 (Slice 1 of `docs/plans/hyalos-kernel-capsules`): a one-loop guest of 10,000
/// iterations ends on KVM as it does on the process backend.
#[test]
fn capsules_s_01_1_e1_a_10_000_iteration_loop_ends_as_on_the_process_backend() {
    let kvm = kvm_backend("capsules_s_01_1_e1");
    assert_eq!(words(&on_both(&kvm, &counted_loop(10_000))), [10_000]);
}

/// S-01.1.e2: a one-loop guest of 1,000,000 iterations ends as on the process backend, or
/// `OutOfFuel` on both, and never `KernelFault`.
#[test]
fn capsules_s_01_1_e2_a_1_000_000_iteration_loop_never_ends_kernel_fault() {
    let kvm = kvm_backend("capsules_s_01_1_e2");
    let outcome = on_both(&kvm, &counted_loop(1_000_000));
    match &outcome {
        Err(reason) => assert_eq!(*reason, Reason::OutOfFuel),
        Ok(_) => assert_eq!(words(&outcome), [1_000_000]),
    }
}
