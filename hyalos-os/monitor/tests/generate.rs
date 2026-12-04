//! The SDK generator, `hyalos-os/generate/generate.py` (Slice 7 of
//! `docs/plans/hyalos-kernel-capsules`: S-06.1's SDK side, S-09.1 to S-09.4, 7.1 to 7.4; ADR-018,
//! ADR-028). Each test runs the generator with the host's `python3`, and the generated SDK under
//! that `python3` with a stub `_hyalos` module in `sys.modules`, so no monitor is needed. A test
//! that cannot run `python3` panics with `python3 is required`: it never skips.

use hyalos_audit::{Contract, QUESTION_CEILING};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn generator() -> PathBuf {
    root().join("generate/generate.py")
}

/// `python3 -I` with these arguments. A host where it cannot be started fails the test.
fn python(args: &[&str]) -> Output {
    Command::new("python3")
        .arg("-I")
        .args(args)
        .output()
        .unwrap_or_else(|_| panic!("python3 is required"))
}

/// A directory of this test's own.
fn scratch(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("generate-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// What `generate.py <contract> <out>` did: its exit code and the file it wrote, if any.
fn generate(dir: &Path, contract: &[u8]) -> (Option<i32>, Option<Vec<u8>>) {
    let input = dir.join("contract");
    let out = dir.join("sdk.py");
    fs::write(&input, contract).unwrap();
    let _ = fs::remove_file(&out);
    let ran = python(&[
        generator().to_str().unwrap(),
        input.to_str().unwrap(),
        out.to_str().unwrap(),
    ]);
    (ran.status.code(), fs::read(&out).ok())
}

/// The SDK a contract the generator accepts gives.
fn sdk_of(dir: &Path, contract: &[u8]) -> Vec<u8> {
    match generate(dir, contract) {
        (Some(0), Some(sdk)) => sdk,
        other => panic!("refused: {other:?}"),
    }
}

/// Runs `script` against the SDK under `python3`, with a stub `_hyalos` whose `infer` returns
/// `answers` in turn and whose `read` serves `records` from the first data record. `script` sees
/// `task` and fills `out`. The report holds `out`, every call the SDK made and the SDK's public
/// names.
const HARNESS: &str = r#"
import json, sys, types
sdk_path, answers, records, first, script = sys.argv[1], json.loads(sys.argv[2]), json.loads(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
calls = []
stub = types.ModuleType("_hyalos")
def infer(schema, question):
    calls.append(["infer", schema, question.decode()])
    return answers.pop(0)
def effect(kind, body):
    calls.append(["effect", kind, body.hex()])
def read(index):
    calls.append(["read", index])
    at = index - first
    return bytes.fromhex(records[at]) if 0 <= at < len(records) else None
def finish(result):
    calls.append(["finish", result.decode()])
stub.infer, stub.effect, stub.read, stub.finish = infer, effect, read, finish
sys.modules["_hyalos"] = stub
sdk = types.ModuleType("hyalos")
exec(compile(open(sdk_path).read(), "hyalos", "exec"), sdk.__dict__)
sys.modules["hyalos"] = sdk
def public(value, prefix):
    return [prefix + n for n in dir(value) if not n.startswith("_")]
names = public(sdk, "")
for member in ("ask", "notify", "chat"):
    if hasattr(sdk.task, member):
        names += public(getattr(sdk.task, member), member + ".")
names += [n for n in public(sdk.task, "") if n not in ("ask", "notify", "chat")]
out = {}
exec(script, {"task": sdk.task, "out": out})
print(json.dumps({"out": out, "calls": calls, "public": sorted(names)}))
"#;

fn run_sdk(dir: &Path, sdk: &[u8], answers: &[i32], records: &[&[u8]], script: &str) -> Value {
    let sdk_path = dir.join("hyalos.py");
    let harness = dir.join("harness.py");
    fs::write(&sdk_path, sdk).unwrap();
    fs::write(&harness, HARNESS).unwrap();
    let records: Vec<String> = records.iter().map(hex).collect();
    let ran = python(&[
        harness.to_str().unwrap(),
        sdk_path.to_str().unwrap(),
        &json!(answers).to_string(),
        &json!(records).to_string(),
        "1",
        script,
    ]);
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    serde_json::from_slice(&ran.stdout).unwrap()
}

fn hex(bytes: &&[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A canonical contract with these `asks` and `may_touch`, `code` 0, checked by `Contract::parse`.
fn contract(asks: &str, may_touch: &str) -> Vec<u8> {
    let text = format!(
        r#"{{"asks":[{asks}],"may_touch":[{may_touch}],"questions":200,"code":0,"accepts":{{"records":200,"record_bytes":16384,"bytes":3276800}},"returns":{{"bytes":4096}}}}"#
    );
    assert!(Contract::parse(text.as_bytes()).is_some(), "{text}");
    text.into_bytes()
}

/// S-06.1's three types, one schema each.
fn typed_contract() -> Vec<u8> {
    contract(
        r#"{"id":0,"name":"flag","type":"bool"},{"id":1,"name":"severity","type":"int","min":1,"max":5},{"id":2,"name":"pick","type":"choice","choices":["a","b","c"]}"#,
        "0",
    )
}

/// What `task.ask.<name>` gives when the raw `infer` returns `raw`, and the raw call it made.
fn asked(label: &str, name: &str, raw: i32) -> (Value, Value) {
    let dir = scratch(label);
    let sdk = sdk_of(&dir, &typed_contract());
    let report = run_sdk(
        &dir,
        &sdk,
        &[raw],
        &[],
        &format!("out['value'] = task.ask.{name}('a question')"),
    );
    (report["out"]["value"].clone(), report["calls"][0].clone())
}

// S-06.1, SDK side: the raw value comes back as the schema's type.

#[test]
fn capsules_s_06_1_e1_a_raw_bool_of_1_is_true_sdk() {
    let (value, call) = asked("s-06-1-e1", "flag", 1);
    assert_eq!(value, json!(true));
    assert_eq!(call, json!(["infer", 0, "a question"]));
}

#[test]
fn capsules_s_06_1_e2_a_raw_int_of_5_is_5_sdk() {
    let (value, call) = asked("s-06-1-e2", "severity", 5);
    assert_eq!(value, json!(5));
    assert_eq!(call, json!(["infer", 1, "a question"]));
}

#[test]
fn capsules_s_06_1_e3_a_raw_choice_of_1_is_b_sdk() {
    let (value, call) = asked("s-06-1-e3", "pick", 1);
    assert_eq!(value, json!("b"));
    assert_eq!(call, json!(["infer", 2, "a question"]));
}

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

// S-09.1 and S-09.4, generator side, on the corpus.

#[test]
fn capsules_s_09_1_every_good_contract_gives_the_same_sdk_twice_corpus() {
    let dir = scratch("s-09-1");
    for (name, bytes) in corpus("good") {
        let first = sdk_of(&dir, &bytes);
        let second = sdk_of(&dir, &bytes);
        assert_eq!(first, second, "good/{name}");
    }
}

#[test]
fn capsules_s_09_4_every_non_canonical_contract_is_refused_and_nothing_written_corpus() {
    let dir = scratch("s-09-4");
    for (name, bytes) in corpus("bad") {
        assert_eq!(generate(&dir, &bytes), (Some(1), None), "bad/{name}");
    }
}

// S-09.2: the SDK's public names are exactly what the contract grants.

#[test]
fn capsules_s_09_2_e1_one_choice_schema_and_effect_0_give_one_ask_and_one_notify() {
    let dir = scratch("s-09-2-e1");
    let sdk = sdk_of(
        &dir,
        &contract(
            r#"{"id":0,"name":"classify","type":"choice","choices":["bug","feature","security","other"]}"#,
            "0",
        ),
    );
    let report = run_sdk(&dir, &sdk, &[], &[], "task.notify.team(b'hello')");
    assert_eq!(
        report["public"],
        json!([
            "ask.classify",
            "finish",
            "notify.team",
            "read_inputs",
            "task"
        ])
    );
    assert_eq!(report["calls"], json!([["effect", 0, "68656c6c6f"]]));
}

#[test]
fn capsules_s_09_2_e2_one_bool_schema_and_no_effect_give_no_notify() {
    let dir = scratch("s-09-2-e2");
    let sdk = sdk_of(
        &dir,
        &contract(r#"{"id":0,"name":"flag","type":"bool"}"#, ""),
    );
    let report = run_sdk(&dir, &sdk, &[], &[], "");
    assert_eq!(
        report["public"],
        json!(["ask.flag", "finish", "read_inputs", "task"])
    );
}

// S-09.3.e1: the generator never reaches the monitor's or the audit's build.

/// Every `.rs` file under `dir`, skipping build output.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                sources(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn capsules_s_09_3_e1_no_build_step_runs_or_embeds_the_generator_or_an_sdk() {
    let includes = [concat!("include", "_str!("), concat!("include", "_bytes!(")];
    let mut files = Vec::new();
    sources(&root().join("monitor"), &mut files);
    sources(&root().join("audit"), &mut files);
    assert!(files.len() > 10, "the sources were not found");
    for file in &files {
        let text = fs::read_to_string(file).unwrap();
        for include in includes {
            for (at, _) in text.match_indices(include) {
                let rest = &text[at + include.len()..];
                let argument = &rest[..rest.find(')').unwrap_or(rest.len())];
                assert!(
                    !argument.contains(".py\""),
                    "{} embeds a Python file: {argument}",
                    file.display()
                );
            }
        }
    }
    let mut scripts = Vec::new();
    sources(&root(), &mut scripts);
    let builds: Vec<&PathBuf> = scripts
        .iter()
        .filter(|p| p.file_name().is_some_and(|n| n == "build.rs"))
        .collect();
    assert!(!builds.is_empty(), "no build script was found to read");
    for build in builds {
        let text = fs::read_to_string(build).unwrap();
        for named in ["generate.py", "hyalos-os/generate/"] {
            assert!(!text.contains(named), "{} names {named}", build.display());
        }
    }
}

// 7.1: the generator accepts exactly what `Contract::parse` accepts, and holds its ceiling.

/// A corpus file's `<field>`: its name without its last `-` segment, as Slice 3's pairing reads it.
fn field(name: &str) -> &str {
    name.rsplit_once('-').map_or(name, |(field, _)| field)
}

#[test]
fn capsules_7_1_the_generator_and_contract_parse_agree_on_the_corpus() {
    let dir = scratch("7-1");
    let good = corpus("good");
    for (name, bytes) in &good {
        assert!(Contract::parse(bytes).is_some(), "good/{name}");
        assert_eq!(generate(&dir, bytes).0, Some(0), "good/{name}");
    }
    for (name, bytes) in corpus("bad") {
        assert!(Contract::parse(&bytes).is_none(), "bad/{name}");
        assert_eq!(generate(&dir, &bytes).0, Some(1), "bad/{name}");
        // Its good twin, one path apart (Slice 3's 3.1), is accepted by both, so each refusal is
        // for that one path.
        for (twin, twin_bytes) in good.iter().filter(|(g, _)| field(g) == field(&name)) {
            assert!(Contract::parse(twin_bytes).is_some(), "good/{twin}");
            assert_eq!(generate(&dir, twin_bytes).0, Some(0), "good/{twin}");
        }
    }
    let base = fs::read(root().join("tasks/corpus/base")).unwrap();
    assert_eq!(generate(&dir, &base).0, Some(0), "the base");
    let source = fs::read_to_string(generator()).unwrap();
    let ceilings: Vec<u32> = source
        .lines()
        .filter_map(|line| line.strip_prefix("QUESTION_CEILING = "))
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .map(|n| n.parse().unwrap())
        .collect();
    assert_eq!(ceilings, [QUESTION_CEILING]);
    // Usage errors are exit 2, and write nothing.
    let ran = python(&[generator().to_str().unwrap(), "only-one"]);
    assert_eq!(ran.status.code(), Some(2));
}

// 7.2: a data record that is not UTF-8 is skipped before any question is asked.

#[test]
fn capsules_7_2_a_record_that_is_not_utf8_is_skipped_before_any_question() {
    let dir = scratch("7-2");
    let sdk = sdk_of(&dir, &typed_contract());
    let records: [&[u8]; 4] = [
        b"457\tfix a crash",
        b"\xff\xfe",
        b"\xed\xa0\x80",
        "café".as_bytes(),
    ];
    let report = run_sdk(
        &dir,
        &sdk,
        &[1],
        &records,
        "out['records'] = task.read_inputs()\nout['flag'] = task.ask.flag(out['records'][0])",
    );
    assert_eq!(
        report["out"]["records"],
        json!(["457\tfix a crash", "café"])
    );
    let calls = report["calls"].as_array().unwrap();
    // Every read, past the last record too, comes before the one question.
    let asked = calls.iter().position(|c| c[0] == "infer").unwrap();
    assert_eq!(asked, 5, "{calls:?}");
    assert!(calls[..asked].iter().all(|c| c[0] == "read"));
}

// 7.3: a keyword name gets `_` appended until it is unused.

#[test]
fn capsules_7_3_a_class_and_class_underscore_pair_gives_two_underscores_and_one() {
    let dir = scratch("7-3");
    let pair = fs::read(root().join("tasks/corpus/good/keyword-collision")).unwrap();
    assert!(Contract::parse(&pair).is_some());
    let sdk = sdk_of(&dir, &pair);
    let report = run_sdk(
        &dir,
        &sdk,
        &[2, 1],
        &[],
        "out['class'] = task.ask.class__('q')\nout['class_'] = task.ask.class_('q')",
    );
    assert_eq!(
        report["public"],
        json!([
            "ask.class_",
            "ask.class__",
            "ask.severity",
            "finish",
            "notify.team",
            "read_inputs",
            "task"
        ])
    );
    // `class__` is schema 0, the choice; `class_` is schema 1, the bool.
    assert_eq!(report["out"], json!({"class": "security", "class_": true}));
    assert_eq!(report["calls"][0], json!(["infer", 0, "q"]));
    assert_eq!(report["calls"][1], json!(["infer", 1, "q"]));
}

// 7.4: `--check` passes the SDK the contract generates, and nothing else.

fn check(dir: &Path, sdk: &[u8]) -> Option<i32> {
    let contract = root().join("tasks/corpus/base");
    let file = dir.join("checked.py");
    fs::write(&file, sdk).unwrap();
    let before = fs::read_dir(dir).unwrap().count();
    let ran = python(&[
        generator().to_str().unwrap(),
        "--check",
        contract.to_str().unwrap(),
        file.to_str().unwrap(),
    ]);
    assert_eq!(
        fs::read_dir(dir).unwrap().count(),
        before,
        "--check wrote a file"
    );
    assert_eq!(fs::read(&file).unwrap(), sdk, "--check changed the SDK");
    ran.status.code()
}

#[test]
fn capsules_7_4_check_passes_the_sdk_its_contract_generates() {
    let dir = scratch("7-4-pass");
    let sdk = sdk_of(&dir, &fs::read(root().join("tasks/corpus/base")).unwrap());
    let checked = scratch("7-4-pass-check");
    assert_eq!(check(&checked, &sdk), Some(0));
}

#[test]
fn capsules_7_4_check_refuses_the_sdk_with_one_byte_changed() {
    let dir = scratch("7-4-refuse");
    let mut sdk = sdk_of(&dir, &fs::read(root().join("tasks/corpus/base")).unwrap());
    let at = sdk.len() / 2;
    sdk[at] ^= 0x01;
    let checked = scratch("7-4-refuse-check");
    assert_eq!(check(&checked, &sdk), Some(1));
}

// Slice 8: the triage contract and its committed SDK (S-09.1.e1, S-09.4.e1, S-09.5).

fn triage(file: &str) -> Vec<u8> {
    fs::read(root().join("tasks/triage").join(file)).unwrap()
}

/// `--check` of the triage contract against these SDK bytes.
fn check_triage(dir: &Path, sdk: &[u8]) -> Option<i32> {
    let file = dir.join("sdk.py");
    fs::write(&file, sdk).unwrap();
    let ran = python(&[
        generator().to_str().unwrap(),
        "--check",
        root().join("tasks/triage/contract").to_str().unwrap(),
        file.to_str().unwrap(),
    ]);
    ran.status.code()
}

#[test]
fn capsules_s_09_1_e1_the_triage_contract_gives_the_same_sdk_twice_triage() {
    let dir = scratch("s-09-1-e1");
    let contract = triage("contract");
    let first = sdk_of(&dir, &contract);
    assert_eq!(sdk_of(&dir, &contract), first);
    assert_eq!(
        first,
        triage("sdk.py"),
        "the committed SDK is the generated one"
    );
}

#[test]
fn capsules_s_09_4_e1_the_triage_contract_with_its_fields_reordered_is_refused_triage() {
    let dir = scratch("s-09-4-e1");
    let contract = String::from_utf8(triage("contract")).unwrap();
    let (head, tail) = contract.split_once(r#","may_touch":[0]"#).unwrap();
    // `may_touch` moved after `questions`: the same grants in another byte form.
    let (questions, rest) = tail.split_once(r#","code":"#).unwrap();
    let reordered = format!(r#"{head}{questions},"may_touch":[0],"code":{rest}"#);
    assert_ne!(reordered, contract);
    let parsed: Value = serde_json::from_str(&reordered).unwrap();
    assert_eq!(parsed, serde_json::from_str::<Value>(&contract).unwrap());
    assert!(Contract::parse(reordered.as_bytes()).is_none());
    assert_eq!(generate(&dir, reordered.as_bytes()), (Some(1), None));
}

#[test]
fn capsules_s_09_5_e1_check_passes_the_committed_triage_sdk() {
    assert_eq!(
        check_triage(&scratch("s-09-5-e1"), &triage("sdk.py")),
        Some(0)
    );
}

#[test]
fn capsules_s_09_5_e2_check_refuses_the_triage_sdk_with_one_choice_name_remapped() {
    let sdk = String::from_utf8(triage("sdk.py")).unwrap();
    let choices = r#"("bug", "feature", "security", "other", )"#;
    assert_eq!(sdk.matches(choices).count(), 1);
    // `security` answered as `bug`: the SDK would report a security issue as a bug.
    let remapped = sdk.replace(choices, r#"("bug", "feature", "bug", "other", )"#);
    assert_eq!(
        check_triage(&scratch("s-09-5-e2"), remapped.as_bytes()),
        Some(1)
    );
}

// docs/plans/hyalos-guest-utf8, Slice 2: the SDK skips a non-UTF-8 record with one native decode.

/// S-02.1.e2: `--check` refuses the committed triage SDK with one byte changed.
#[test]
fn guest_utf8_s_02_1_e2_check_refuses_the_triage_sdk_with_one_byte_changed() {
    let mut sdk = triage("sdk.py");
    let at = sdk.len() / 2;
    sdk[at] ^= 0x01;
    assert_eq!(
        check_triage(&scratch("guest-utf8-s-02-1-e2"), &sdk),
        Some(1)
    );
}

/// S-02.1.e3: no generated SDK holds a per-byte check. Over every good corpus contract and the
/// triage contract, the SDK has no `_utf8`, and `read_inputs` holds one loop, the one over record
/// indices, which decodes each record once.
#[test]
fn guest_utf8_s_02_1_e3_no_generated_sdk_walks_a_records_bytes() {
    let dir = scratch("guest-utf8-s-02-1-e3");
    let mut contracts = corpus("good");
    contracts.push(("triage".to_string(), triage("contract")));
    for (name, contract) in contracts {
        let sdk = String::from_utf8(sdk_of(&dir, &contract)).unwrap();
        assert!(!sdk.contains("_utf8"), "{name}: the SDK holds _utf8");
        let body: Vec<&str> = sdk
            .split("    def read_inputs(self):\n")
            .nth(1)
            .unwrap_or_else(|| panic!("{name}: no read_inputs"))
            .lines()
            .take_while(|line| line.is_empty() || line.starts_with("        "))
            .collect();
        let loops: Vec<&&str> = body
            .iter()
            .filter(|line| {
                let code = line.trim_start();
                code.starts_with("for ") || code.starts_with("while ")
            })
            .collect();
        assert_eq!(
            loops,
            [&"        while True:"],
            "{name}: read_inputs' loops"
        );
        assert_eq!(
            body.iter().filter(|line| line.contains(".decode(")).count(),
            1,
            "{name}: one decode per record"
        );
    }
}

// Slice 1 of `docs/plans/hyalos-kernel-connectors`: the chat kind in both parsers and the SDK.

/// One corpus file.
fn corpus_file(kind: &str, name: &str) -> Vec<u8> {
    fs::read(root().join("tasks/corpus").join(kind).join(name)).unwrap()
}

#[test]
fn connectors_s_05_1_e1_both_parsers_accept_the_chat_kind() {
    let dir = scratch("s-05-1-e1");
    for (name, granted) in [("touch-one", vec![1]), ("kinds-both", vec![0, 1])] {
        let bytes = corpus_file("good", name);
        let parsed = Contract::parse(&bytes).unwrap_or_else(|| panic!("good/{name}"));
        assert_eq!(parsed.may_touch, granted, "good/{name}");
        assert_eq!(generate(&dir, &bytes).0, Some(0), "good/{name}");
    }
}

#[test]
fn connectors_s_05_1_e2_both_parsers_refuse_unordered_and_unknown_kinds() {
    let dir = scratch("s-05-1-e2");
    for name in ["touch-unordered", "touch-unknown"] {
        let bytes = corpus_file("bad", name);
        assert!(Contract::parse(&bytes).is_none(), "bad/{name}");
        assert_eq!(generate(&dir, &bytes), (Some(1), None), "bad/{name}");
    }
}

#[test]
fn connectors_s_05_2_a_chat_contract_gives_a_post_that_sends_kind_1_and_checks() {
    let dir = scratch("s-05-2");
    let contract = corpus_file("good", "touch-one");
    let sdk = sdk_of(&dir, &contract);
    let report = run_sdk(&dir, &sdk, &[], &[], "task.chat.post(bytearray(b'hello'))");
    assert_eq!(report["calls"], json!([["effect", 1, "68656c6c6f"]]));
    let (input, out) = (dir.join("contract"), dir.join("sdk.py"));
    assert_eq!(fs::read(&out).unwrap(), sdk);
    let ran = python(&[
        generator().to_str().unwrap(),
        "--check",
        input.to_str().unwrap(),
        out.to_str().unwrap(),
    ]);
    assert_eq!(ran.status.code(), Some(0));
}

#[test]
fn connectors_s_05_3_e1_the_triage_sdk_is_unchanged_and_checks() {
    let sdk = triage("sdk.py");
    let dir = scratch("s-05-3-e1");
    assert_eq!(sdk_of(&dir, &triage("contract")), sdk);
    assert_eq!(check_triage(&dir, &sdk), Some(0));
}

#[test]
fn connectors_1_3_chat_is_a_public_member_beside_ask_and_notify() {
    let dir = scratch("1-3");
    let public = |name: &str| {
        let sdk = sdk_of(&dir, &corpus_file("good", name));
        let report = run_sdk(&dir, &sdk, &[], &[], "");
        let text = String::from_utf8(sdk).unwrap();
        let tail: Vec<String> = text
            .lines()
            .filter(|l| l.starts_with("task"))
            .map(str::to_string)
            .collect();
        (report["public"].clone(), tail)
    };
    let (names, tail) = public("touch-one");
    assert_eq!(
        names,
        json!([
            "ask.classify",
            "ask.severity",
            "chat.post",
            "finish",
            "read_inputs",
            "task"
        ])
    );
    assert_eq!(
        tail,
        ["task = _Task()", "task.ask = _Ask()", "task.chat = _Chat()"]
    );
    // Both kinds: one class a group, in kind order.
    let (names, tail) = public("kinds-both");
    assert_eq!(
        names,
        json!([
            "ask.classify",
            "ask.severity",
            "chat.post",
            "finish",
            "notify.team",
            "read_inputs",
            "task"
        ])
    );
    assert_eq!(
        tail,
        [
            "task = _Task()",
            "task.ask = _Ask()",
            "task.notify = _Notify()",
            "task.chat = _Chat()"
        ]
    );
}

// Slice 8 of `docs/plans/hyalos-kernel-connectors`: the test-only chat task, which the stand-in chat
// runs and the chat golden record use.

/// 8.3: the chat task has exactly its three files. Its contract is canonical, with no trailing
/// newline, asks one `bool` named `ready` and grants `[1]`; `--check` passes its SDK; its script
/// asks `ready` once, then posts once, then finishes; and its guest is the MicroPython guest.
#[test]
fn connectors_8_3_monitor_the_chat_task_is_its_contract_generated_sdk_and_script() {
    let task = root().join("monitor/tests/fixtures/chat");
    let mut names: Vec<String> = fs::read_dir(&task)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["contract", "script.py", "sdk.py"]);
    let contract = fs::read(task.join("contract")).unwrap();
    assert_eq!(
        contract,
        br#"{"asks":[{"id":0,"name":"ready","type":"bool"}],"may_touch":[1],"questions":1,"code":2,"accepts":{"records":0,"record_bytes":0,"bytes":0},"returns":{"bytes":4096}}"#
    );
    let parsed = Contract::parse(&contract).unwrap();
    assert_eq!(parsed.may_touch, [hyalos_audit::CHAT]);
    let ran = python(&[
        generator().to_str().unwrap(),
        "--check",
        task.join("contract").to_str().unwrap(),
        task.join("sdk.py").to_str().unwrap(),
    ]);
    assert_eq!(ran.status.code(), Some(0));
    let dir = scratch("8-3");
    assert_eq!(
        sdk_of(&dir, &contract),
        fs::read(task.join("sdk.py")).unwrap()
    );
    let script = fs::read_to_string(task.join("script.py")).unwrap();
    let at = |call: &str| {
        assert_eq!(script.matches(call).count(), 1, "{call}");
        script.find(call).unwrap()
    };
    assert!(at("task.ask.ready(") < at("task.chat.post("));
    assert!(at("task.chat.post(") < at("task.finish("));
    assert!(
        root()
            .join("../spikes/438/guests/micropython.wasm")
            .is_file()
    );
}

// Slice 10 of `docs/plans/hyalos-kernel-connectors`: the advisories task's contract and SDK.

fn advisories(file: &str) -> Vec<u8> {
    fs::read(root().join("tasks/advisories").join(file)).unwrap()
}

/// `--check` of the advisories contract against the committed advisories SDK.
fn check_advisories() -> Option<i32> {
    let ran = python(&[
        generator().to_str().unwrap(),
        "--check",
        root().join("tasks/advisories/contract").to_str().unwrap(),
        root().join("tasks/advisories/sdk.py").to_str().unwrap(),
    ]);
    ran.status.code()
}

/// S-09.2: the committed advisories SDK is the generator's output for its contract, and `--check`
/// passes against it.
#[test]
fn connectors_s_09_2_monitor_check_passes_the_committed_advisories_sdk() {
    assert_eq!(check_advisories(), Some(0));
    let dir = scratch("s-09-2");
    assert_eq!(sdk_of(&dir, &advisories("contract")), advisories("sdk.py"));
}

/// S-05.2.e1 (the second job's side): the advisories contract gives an SDK whose
/// `task.chat.post` calls `effect(1, …)`, and `--check` passes against it.
#[test]
fn connectors_s_05_2_e1_monitor_the_advisories_sdk_posts_kind_1_and_checks() {
    let dir = scratch("s-05-2-e1-advisories");
    let sdk = advisories("sdk.py");
    let report = run_sdk(&dir, &sdk, &[], &[], "task.chat.post(b'summary')");
    assert_eq!(report["calls"], json!([["effect", 1, "73756d6d617279"]]));
    assert_eq!(check_advisories(), Some(0));
}

/// 10.1: the advisories SDK's public members are `task.ask.priority` and `task.chat.post` only,
/// beside the SDK's own `finish` and `read_inputs`, and `priority` gives each choice by its index.
#[test]
fn connectors_10_1_monitor_the_advisories_sdk_holds_priority_and_post_only() {
    let dir = scratch("10-1");
    let sdk = advisories("sdk.py");
    let report = run_sdk(
        &dir,
        &sdk,
        &[0, 1, 2],
        &[],
        "out['a'] = [task.ask.priority('x'), task.ask.priority('y'), task.ask.priority('z')]",
    );
    assert_eq!(
        report["public"],
        json!(["ask.priority", "chat.post", "finish", "read_inputs", "task"])
    );
    assert_eq!(
        report["out"]["a"],
        json!(["patch-now", "patch-this-week", "track"])
    );
    let text = String::from_utf8(sdk).unwrap();
    assert!(!text.contains("_Notify"), "the SDK has a notify group");
}
