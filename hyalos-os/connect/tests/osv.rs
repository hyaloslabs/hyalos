//! The OSV source connector, `hyalos-source-osv` (design.md §2.9, §2.10, §2.16 A7, A8, A14 and B2,
//! and ADR-012 of `docs/plans/hyalos-kernel-connectors`; Slice 9). Each run starts the built binary
//! with an empty environment but for the base-URL override, which sends its requests to a
//! `127.0.0.1` responder serving Slice 4's recorded replies (`tests/fixtures/osv/`) or this slice's
//! hand-written ones, so no test reaches OSV. Every failure must be exit 1, with nothing on standard
//! output or standard error and no file (9.5). Only a `test-switches` build has the override, so only
//! it compiles this file.
//!
//! `expected.input` is the connector's output on Slice 4's list and replies, with the triage task's
//! contract, SDK and script as its whole files. It must be regenerated, with
//! `HYALOS_REGENERATE_FIXTURES=1`, whenever one of those files or a recorded reply changes.

#![cfg(feature = "test-switches")]

mod responder;

use hyalos_connect::{Failed, osv, publish};
use responder::{Answer, Responder};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

const TOOL: &str = env!("CARGO_BIN_EXE_hyalos-source-osv");

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/osv")
}

fn fixture(name: &str) -> String {
    fs::read_to_string(fixtures().join(name)).unwrap()
}

/// The triage task's contract, SDK and script: the whole files of `expected.input` (9.4).
fn whole_files() -> Vec<PathBuf> {
    let triage = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tasks/triage");
    ["contract", "sdk.py", "script.py"]
        .iter()
        .map(|f| triage.join(f))
        .collect()
}

/// The ids Slice 4 recorded, one `vuln-<id>.json` each.
fn recorded_ids() -> Vec<String> {
    let mut ids: Vec<String> = fs::read_dir(fixtures())
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            let id = name.strip_prefix("vuln-")?.strip_suffix(".json")?;
            Some(id.to_string())
        })
        .collect();
    ids.sort();
    ids
}

fn ok(body: String) -> Answer {
    Answer::Status("200 OK", body)
}

/// The batch query answered with `batch`, and each recorded advisory, then `more`, by its `GET`.
fn served(batch: Answer, more: Vec<(String, Answer)>) -> Responder {
    let mut routes = vec![("POST /v1/querybatch ".to_string(), batch)];
    routes.extend(more);
    for id in recorded_ids() {
        let reply = fixture(&format!("vuln-{id}.json"));
        routes.push((format!("GET /v1/vulns/{id} "), ok(reply)));
    }
    Responder::start(Answer::Routes(routes))
}

/// The recorded batch reply and every recorded advisory.
fn recorded() -> Responder {
    served(ok(fixture("querybatch-reply.json")), Vec::new())
}

/// A directory of one run's own, emptied first.
fn scratch() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("hyalos-osv-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// One run of the tool: `list` written as the packages file, `<dir>/out` as the output, the triage
/// files as the whole files, with the override pointing at `responder`.
struct Run {
    dir: PathBuf,
    out: PathBuf,
    output: Output,
}

fn run_with(list: &[u8], responder: &Responder, args: Option<Vec<PathBuf>>) -> Run {
    let dir = scratch();
    let out = dir.join("out");
    fs::write(dir.join("packages"), list).unwrap();
    let args = args.unwrap_or_else(|| {
        let mut args = vec![dir.join("packages"), out.clone()];
        args.extend(whole_files());
        args
    });
    let output = Command::new(TOOL)
        .args(&args)
        .env_clear()
        .env("HYALOS_TEST_CONNECT_BASE_URL", &responder.origin)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    Run { dir, out, output }
}

fn run(list: &[u8], responder: &Responder) -> Run {
    run_with(list, responder, None)
}

fn declared() -> Vec<u8> {
    fs::read(fixtures().join("packages")).unwrap()
}

impl Run {
    /// Exit 1, nothing printed, and no file but those the test made (9.5, S-06.3).
    fn failed(&self, what: &str) {
        assert_eq!(self.output.status.code(), Some(1), "{what}");
        self.silent(what);
        assert!(!self.out.exists(), "{what}: a file was written");
        assert!(
            !self.dir.join("out.pending").exists(),
            "{what}: pending left"
        );
    }

    fn silent(&self, what: &str) {
        assert!(self.output.stdout.is_empty(), "{what}: stdout");
        assert!(self.output.stderr.is_empty(), "{what}: stderr");
    }

    /// The records of the written file, read by hand from the framed layout, not by the writer.
    fn records(&self) -> Vec<Vec<u8>> {
        assert_eq!(self.output.status.code(), Some(0));
        self.silent("success");
        assert!(!self.dir.join("out.pending").exists());
        unframe(&fs::read(&self.out).unwrap())
    }
}

fn unframe(bytes: &[u8]) -> Vec<Vec<u8>> {
    let rest = bytes.strip_prefix(b"hyalos.inputs/2\n").unwrap();
    let u32_at = |b: &[u8]| u32::from_be_bytes(b[..4].try_into().unwrap()) as usize;
    let count = u32_at(rest);
    let mut at = 4;
    let mut records = Vec::new();
    for _ in 0..count {
        let len = u32_at(&rest[at..]);
        records.push(rest[at + 4..at + 4 + len].to_vec());
        at += 4 + len;
    }
    assert_eq!(at, rest.len());
    records
}

fn data(records: &[Vec<u8>]) -> Vec<String> {
    records[3..]
        .iter()
        .map(|r| String::from_utf8(r.clone()).unwrap())
        .collect()
}

#[test]
fn connectors_s_06_1_e1_tool_the_records_are_the_hand_written_ones() {
    let responder = recorded();
    let records = run(&declared(), &responder).records();
    for (record, file) in records.iter().zip(whole_files()) {
        assert_eq!(record, &fs::read(file).unwrap());
    }
    let data = data(&records);
    assert_eq!(data.len(), 17);
    // Written by hand from the recorded advisories, in design §2.10's form, not by the connector.
    let minimist =
        "GHSA-xvch-5gv4-984h\tnpm\tminimist\t1.2.5\tCRITICAL\tPrototype Pollution in minimist";
    let no_summary = "PYSEC-2021-66\tPyPI\tjinja2\t2.11.2\t-\t-";
    let no_severity =
        "RUSTSEC-2020-0071\tcrates.io\ttime\t0.1.43\t-\tPotential segfault in the time crate";
    let first = "GHSA-29mw-wpgm-hmr9\tnpm\tlodash\t4.17.20\tMODERATE\tRegular Expression Denial of Service (ReDoS) in lodash";
    assert_eq!(data[0], first);
    assert_eq!(data[4], minimist);
    assert_eq!(data[10], no_summary);
    assert_eq!(data[16], no_severity);
    let lodash: Vec<&str> = data[..4]
        .iter()
        .map(|r| r.split('\t').next().unwrap())
        .collect();
    assert_eq!(
        lodash,
        [
            "GHSA-29mw-wpgm-hmr9",
            "GHSA-35jh-r3h4-6jhm",
            "GHSA-r5fr-rjxr-66jc",
            "GHSA-xxjr-mmjv-4gpg"
        ]
    );
}

#[test]
fn connectors_s_06_2_e1_tool_two_runs_on_the_same_replies_write_the_same_bytes() {
    let responder = recorded();
    let first = run(&declared(), &responder);
    let second = run(&declared(), &responder);
    assert_eq!(first.records().len(), 20);
    assert_eq!(
        fs::read(&first.out).unwrap(),
        fs::read(&second.out).unwrap()
    );
}

#[test]
fn connectors_s_06_3_e1_tool_an_error_status_writes_nothing_and_echoes_nothing() {
    let error = || {
        Answer::Status(
            "500 Internal Server Error",
            fixture("error-status-reply.json"),
        )
    };
    let batch = served(error(), Vec::new());
    let one = run(&declared(), &batch);
    one.failed("batch 500");
    assert_eq!(batch.requests().len(), 1);
    // A failing `GET` after the batch: no file, whatever was fetched before it.
    let id = "GHSA-xxjr-mmjv-4gpg";
    let get = served(
        ok(fixture("querybatch-reply.json")),
        vec![(format!("GET /v1/vulns/{id} "), error())],
    );
    run(&declared(), &get).failed("get 500");
}

#[test]
fn connectors_s_06_3_e2_tool_a_reply_of_another_shape_writes_nothing() {
    let wrong = served(ok(fixture("wrong-shape-reply.json")), Vec::new());
    run(&declared(), &wrong).failed("wrong-shape-reply.json");
    assert_eq!(wrong.requests().len(), 1);
    let vuln = r#"{"id":"GHSA-xvch-5gv4-984h","modified":"x"}"#;
    for batch in [
        "not json".to_string(),
        "[]".to_string(),
        r#"{"results":[{},{},{},{}],"more":1}"#.to_string(),
        format!(r#"{{"results":[{{}},{{"vulns":[{vuln}],"x":1}},{{}},{{}}]}}"#),
        r#"{"results":[{},{"vulns":[{"id":"GHSA-xvch-5gv4-984h","summary":"s"}]},{},{}]}"#
            .to_string(),
        r#"{"results":[{},{"vulns":[{"id":7}]},{},{}]}"#.to_string(),
        r#"{"results":[{},{"vulns":[{"modified":"x"}]},{},{}]}"#.to_string(),
        r#"{"results":[{},{"vulns":[{"id":"GHSA-xvch-5gv4-984h","modified":1}]},{},{}]}"#
            .to_string(),
        r#"{"results":[{},{"vulns":{}},{},{}]}"#.to_string(),
        format!(r#"{{"results":[{{}},{{"vulns":[{vuln},{vuln}]}},{{}},{{}}]}}"#),
    ] {
        let responder = served(ok(batch.clone()), Vec::new());
        run(&declared(), &responder).failed(&batch);
        assert_eq!(responder.requests().len(), 1, "{batch}");
    }
    // The advisory's reply: not JSON, not an object, or a summary that is not a string.
    let id = "GHSA-xvch-5gv4-984h";
    for reply in [
        "not json",
        "[]",
        r#"{"id":"GHSA-xvch-5gv4-984h","summary":3}"#,
    ] {
        let responder = served(
            ok(fixture("querybatch-reply.json")),
            vec![(format!("GET /v1/vulns/{id} "), ok(reply.into()))],
        );
        run(&declared(), &responder).failed(reply);
    }
    // A reply over 1 MiB, the batch's or an advisory's, and a redirect.
    // Valid JSON of the right shape but for its length: within the cap it would be exit 2.
    let huge = format!(r#"{{"results":[{{}}]}}{}"#, " ".repeat(1 << 20));
    run(b"npm a 1\n", &served(ok(huge), Vec::new())).failed("batch over 1 MiB");
    let huge = format!(r#"{{"id":"{id}","pad":"{}"}}"#, "x".repeat(1 << 20));
    let responder = served(
        ok(fixture("querybatch-reply.json")),
        vec![(format!("GET /v1/vulns/{id} "), ok(huge))],
    );
    run(&declared(), &responder).failed("advisory over 1 MiB");
    let redirect = Responder::start(Answer::Redirect);
    run(&declared(), &redirect).failed("redirect");
    assert_eq!(redirect.requests().len(), 1);
    let responder = served(
        ok(fixture("querybatch-reply.json")),
        vec![(format!("GET /v1/vulns/{id} "), Answer::Redirect)],
    );
    run(&declared(), &responder).failed("advisory redirect");
    // A next_page_token in the batch reply, before any GET, or in an advisory's reply.
    let paged = served(ok(fixture("next-page-token-reply.json")), Vec::new());
    run(&declared(), &paged).failed("next-page-token-reply.json");
    assert_eq!(paged.requests().len(), 1);
    let reply = format!(r#"{{"id":"{id}","next_page_token":"t"}}"#);
    let responder = served(
        ok(fixture("querybatch-reply.json")),
        vec![(format!("GET /v1/vulns/{id} "), ok(reply))],
    );
    run(&declared(), &responder).failed("advisory next_page_token");
}

#[test]
fn connectors_s_06_4_tool_requests_carry_only_the_list_and_ids_from_the_reply() {
    let responder = recorded();
    assert_eq!(run(&declared(), &responder).records().len(), 20);
    let requests = responder.requests();
    let (batch, gets) = requests.split_first().unwrap();
    assert!(batch.starts_with("POST /v1/querybatch HTTP/1.1\r\n"));
    let (_, body) = batch.split_once("\r\n\r\n").unwrap();
    assert_eq!(body, fixture("querybatch-request.json"));
    let mut fetched: Vec<String> = gets
        .iter()
        .map(|g| {
            let (line, rest) = g.split_once("\r\n").unwrap();
            assert!(rest.ends_with("\r\n\r\n"), "a GET with a body");
            let id = line.strip_prefix("GET /v1/vulns/").unwrap();
            id.strip_suffix(" HTTP/1.1").unwrap().to_string()
        })
        .collect();
    fetched.sort();
    assert_eq!(fetched, recorded_ids(), "one GET per distinct id");
    for request in &requests {
        assert!(
            request.contains("\r\nuser-agent: hyalos-source-osv\r\n")
                || request.contains("\r\nUser-Agent: hyalos-source-osv\r\n")
        );
        assert!(!request.to_ascii_lowercase().contains("authorization"));
    }
}

#[test]
fn connectors_s_06_6_tool_a_request_with_no_answer_fails_within_its_limit() {
    assert!(hyalos_connect::TIMEOUT <= Duration::from_secs(35));
    let entries = osv::packages(&declared()).unwrap();
    let limit = Duration::from_millis(500);
    let never = Responder::start(Answer::Never);
    let start = Instant::now();
    assert_eq!(osv::records(&never.origin, &entries, limit), Err(Failed));
    assert!(start.elapsed() < Duration::from_secs(10));
    assert_eq!(never.requests().len(), 1);
    // The batch answers, and one advisory's GET never does.
    let id = "PYSEC-2021-66";
    let hung = served(
        ok(fixture("querybatch-reply.json")),
        vec![(format!("GET /v1/vulns/{id} "), Answer::Never)],
    );
    let start = Instant::now();
    assert_eq!(osv::records(&hung.origin, &entries, limit), Err(Failed));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn connectors_s_06_7_e1_tool_no_advisory_is_exit_2_with_no_file() {
    let none = served(ok(fixture("querybatch-none-reply.json")), Vec::new());
    let run_none = run(b"crates.io itoa 1.0.11\n", &none);
    assert_eq!(run_none.output.status.code(), Some(2));
    run_none.silent("none");
    assert!(!run_none.out.exists() && !run_none.dir.join("out.pending").exists());
    let requests = none.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].ends_with(&fixture("querybatch-none-request.json")));
    // An entry with no advisory adds no record beside the others.
    let mut batch: serde_json::Value =
        serde_json::from_str(&fixture("querybatch-reply.json")).unwrap();
    batch["results"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({}));
    let responder = served(ok(batch.to_string()), Vec::new());
    let mut list = declared();
    list.extend_from_slice(b"crates.io itoa 1.0.11\n");
    let with_none = run(&list, &responder).records();
    assert_eq!(with_none, run(&declared(), &recorded()).records());
}

#[test]
fn connectors_s_06_8_tool_each_record_names_its_entry_and_a_shared_advisory_gives_two() {
    let records = run(&declared(), &recorded()).records();
    let list = String::from_utf8(declared()).unwrap();
    let entries: Vec<&str> = list.lines().collect();
    for record in data(&records) {
        let fields: Vec<&str> = record.split('\t').collect();
        assert_eq!(fields.len(), 6);
        assert!(
            entries.contains(&fields[1..4].join(" ").as_str()),
            "{record}"
        );
    }
    let id = "GHSA-29mw-wpgm-hmr9";
    let vuln = format!(r#"{{"vulns":[{{"id":"{id}","modified":"x"}}]}}"#);
    let batch = format!(r#"{{"results":[{vuln},{vuln}]}}"#);
    let responder = served(ok(batch), Vec::new());
    let records = run(b"npm lodash 4.17.20\nnpm lodash 4.17.19\n", &responder).records();
    let summary = "MODERATE\tRegular Expression Denial of Service (ReDoS) in lodash";
    assert_eq!(
        data(&records),
        [
            format!("{id}\tnpm\tlodash\t4.17.20\t{summary}"),
            format!("{id}\tnpm\tlodash\t4.17.19\t{summary}"),
        ]
    );
    assert_eq!(responder.requests().len(), 2, "one GET for the shared id");
}

#[test]
fn connectors_9_1_tool_an_id_outside_the_form_or_another_id_in_its_reply_fails() {
    for id in [
        "",
        ".",
        "..",
        "a/b",
        "a b",
        "a%2Fb",
        "a?b",
        "é",
        &"a".repeat(65),
    ] {
        let batch = format!(r#"{{"results":[{{"vulns":[{{"id":"{id}"}}]}}]}}"#);
        let responder = served(ok(batch), Vec::new());
        run(b"npm a 1\n", &responder).failed(id);
        assert_eq!(responder.requests().len(), 1, "{id}: a GET was sent");
    }
    // 64 bytes of the form are fetched; a reply naming another id, or none, is a failure.
    let long = "A.b_c:d-".repeat(8);
    assert!(osv::well_formed(&long));
    let batch = |id: &str| ok(format!(r#"{{"results":[{{"vulns":[{{"id":"{id}"}}]}}]}}"#));
    for (reply, fine) in [
        (format!(r#"{{"id":"{long}","summary":"s"}}"#), true),
        (
            r#"{"id":"GHSA-xvch-5gv4-984h","summary":"s"}"#.to_string(),
            false,
        ),
        (r#"{"summary":"s"}"#.to_string(), false),
    ] {
        let responder = served(
            batch(&long),
            vec![(format!("GET /v1/vulns/{long} "), ok(reply.clone()))],
        );
        let run = run(b"npm a 1\n", &responder);
        match fine {
            true => assert_eq!(data(&run.records()), [format!("{long}\tnpm\ta\t1\t-\ts")]),
            false => run.failed(&reply),
        }
    }
}

#[test]
fn connectors_9_2_tool_a_wrong_result_count_or_201_ids_fails_before_any_get() {
    let mut reply: serde_json::Value =
        serde_json::from_str(&fixture("querybatch-reply.json")).unwrap();
    let results = reply["results"].as_array_mut().unwrap();
    let last = results.pop().unwrap();
    let three = reply.to_string();
    reply["results"]
        .as_array_mut()
        .unwrap()
        .extend([last.clone(), last]);
    let five = reply.to_string();
    let ids: Vec<String> = (0..201)
        .map(|n| format!(r#"{{"id":"OSV-{n:03}"}}"#))
        .collect();
    let many = format!(r#"{{"results":[{{"vulns":[{}]}}]}}"#, ids.join(","));
    for (what, list, batch) in [
        ("three results", declared(), three),
        ("five results", declared(), five),
        ("201 ids", b"npm a 1\n".to_vec(), many),
    ] {
        let responder = served(ok(batch), Vec::new());
        run(&list, &responder).failed(what);
        assert_eq!(responder.requests().len(), 1, "{what}");
    }
}

#[test]
fn connectors_9_3_tool_the_output_is_published_without_replacing_anything() {
    // A present `<out>` or `<out>.pending` is refused before any request and left as it was.
    for name in ["out", "out.pending"] {
        let dir = scratch();
        fs::write(dir.join("packages"), declared()).unwrap();
        fs::write(dir.join(name), b"held").unwrap();
        let responder = recorded();
        let mut args = vec![dir.join("packages"), dir.join("out")];
        args.extend(whole_files());
        let run = run_with(&declared(), &responder, Some(args));
        assert_eq!(run.output.status.code(), Some(1), "{name}");
        run.silent(name);
        assert_eq!(fs::read(dir.join(name)).unwrap(), b"held");
        assert!(responder.requests().is_empty(), "{name}");
        let other = if name == "out" { "out.pending" } else { "out" };
        assert!(!dir.join(other).exists(), "{name}");
    }
    // `publish` itself: an `<out>` that appears after the check is not replaced, and the pending
    // file this call created is removed; one it did not create is left.
    let dir = scratch();
    let out = dir.join("out");
    fs::write(&out, b"held").unwrap();
    assert_eq!(publish(&out, b"new"), Err(Failed));
    assert_eq!(fs::read(&out).unwrap(), b"held");
    assert!(!dir.join("out.pending").exists());
    let fresh = dir.join("fresh");
    fs::write(dir.join("fresh.pending"), b"theirs").unwrap();
    assert_eq!(publish(&fresh, b"new"), Err(Failed));
    assert_eq!(fs::read(dir.join("fresh.pending")).unwrap(), b"theirs");
    assert!(!fresh.exists());
    let free = dir.join("free");
    assert_eq!(publish(&free, b"new"), Ok(()));
    assert_eq!(fs::read(&free).unwrap(), b"new");
    assert!(!dir.join("free.pending").exists());
    // A failure after the fetch began leaves neither file.
    let id = "GHSA-35jh-r3h4-6jhm";
    let responder = served(
        ok(fixture("querybatch-reply.json")),
        vec![(
            format!("GET /v1/vulns/{id} "),
            Answer::Status("404 Not Found", "{}".into()),
        )],
    );
    run(&declared(), &responder).failed("late failure");
}

#[test]
fn connectors_9_4_tool_expected_input_is_the_connectors_output() {
    let committed = fixtures().join("expected.input");
    let run = run(&declared(), &recorded());
    assert_eq!(run.records().len(), 20);
    let made = fs::read(&run.out).unwrap();
    if env::var_os("HYALOS_REGENERATE_FIXTURES").is_some() {
        fs::write(&committed, &made).unwrap();
        return;
    }
    assert!(
        fs::read(&committed).unwrap() == made,
        "expected.input has drifted: rerun with HYALOS_REGENERATE_FIXTURES=1"
    );
}

#[test]
fn connectors_9_5_tool_every_failure_path_is_silent_exit_1() {
    let responder = recorded();
    let dir = scratch();
    let list = dir.join("list");
    fs::write(&list, declared()).unwrap();
    let out = dir.join("out");
    let whole = whole_files();
    let missing = dir.join("missing");
    for (what, args) in [
        ("no argument", vec![]),
        ("the list only", vec![list.clone()]),
        ("no whole file", vec![list.clone(), out.clone()]),
        (
            "no list",
            vec![missing.clone(), out.clone(), whole[0].clone()],
        ),
        (
            "a missing whole file",
            vec![list.clone(), out.clone(), missing.clone()],
        ),
        (
            "a directory as a whole file",
            vec![list.clone(), out.clone(), dir.clone()],
        ),
    ] {
        let run = run_with(&declared(), &responder, Some(args));
        assert_eq!(run.output.status.code(), Some(1), "{what}");
        run.silent(what);
        assert!(!out.exists(), "{what}");
    }
    assert!(responder.requests().is_empty());
    // The panic trigger: exit 1, not 101, and silent.
    let panicked = Command::new(TOOL)
        .args([&list, &out, &whole[0]])
        .env_clear()
        .env("HYALOS_TEST_CONNECT_BASE_URL", &responder.origin)
        .env("HYALOS_TEST_CONNECT_PANIC", "1")
        .output()
        .unwrap();
    assert_eq!(panicked.status.code(), Some(1));
    assert!(panicked.stdout.is_empty() && panicked.stderr.is_empty());
    // Nothing listening: a request that cannot complete.
    let closed = Command::new(TOOL)
        .args([&list, &out, &whole[0]])
        .env_clear()
        .env("HYALOS_TEST_CONNECT_BASE_URL", "http://127.0.0.1:1")
        .output()
        .unwrap();
    assert_eq!(closed.status.code(), Some(1));
    assert!(closed.stdout.is_empty() && closed.stderr.is_empty() && !out.exists());
    // Every other failure path is asserted silent by `Run::failed` in its own test.
}

#[test]
fn connectors_9_7_tool_pairs_over_200_fail_after_the_one_batch_request() {
    let responder = served(ok(fixture("pairs-over-200-reply.json")), Vec::new());
    run(b"npm a 1\nnpm b 1\n", &responder).failed("202 pairs, 101 ids");
    assert_eq!(responder.requests().len(), 1);
    // 200 pairs, 100 ids each matching two entries, pass and fetch each id once.
    let ids: Vec<String> = (0..100)
        .map(|n| format!(r#"{{"id":"OSV-{n:03}"}}"#))
        .collect();
    let vulns = format!(r#"{{"vulns":[{}]}}"#, ids.join(","));
    let routes = (0..100)
        .map(|n| {
            let reply = format!(r#"{{"id":"OSV-{n:03}"}}"#);
            (format!("GET /v1/vulns/OSV-{n:03} "), ok(reply))
        })
        .collect();
    let responder = served(ok(format!(r#"{{"results":[{vulns},{vulns}]}}"#)), routes);
    let records = run(b"npm a 1\nnpm b 1\n", &responder).records();
    assert_eq!(records.len(), 203);
    assert_eq!(responder.requests().len(), 101);
}

#[test]
fn connectors_9_8_tool_a_malformed_list_sends_nothing() {
    let responder = recorded();
    let field = "a".repeat(128);
    let ok_line = format!("npm {field} 1\n");
    assert!(osv::packages(ok_line.as_bytes()).is_ok());
    assert!(
        osv::packages(b"npm a 1").is_ok(),
        "a last newline is optional"
    );
    let over = format!("npm {field}a 1\n");
    for list in [
        "",
        "\n",
        "npm a\n",
        "npm a 1 2\n",
        "npm  a 1\n",
        " npm a 1\n",
        "npm a 1 \n",
        "npm\ta 1\n",
        "npm a 1\r\n",
        "npm a 1\n\nnpm b 1\n",
        "npm a 1\nnpm a 1\n",
        "npm a 1\n\n",
        "npm a* 1\n",
        "npm a é\n",
        "npm \"a\" 1\n",
        over.as_str(),
    ] {
        assert!(osv::packages(list.as_bytes()).is_err(), "{list:?}");
        run(list.as_bytes(), &responder).failed(list);
    }
    let all = "Az09._+:/@-";
    assert!(osv::packages(format!("{all} {all} {all}").as_bytes()).is_ok());
    assert!(responder.requests().is_empty());
}
