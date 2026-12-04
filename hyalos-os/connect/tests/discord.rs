//! The built `hyalos-effect-discord` binary (design.md §2.6, §2.8 and §6 of
//! `docs/plans/hyalos-kernel-connectors`). Each run starts the tool with an empty environment but
//! for the base-URL override, which sends its one request to a `127.0.0.1` responder, so no test
//! reaches a real host. Descriptor 3 is given by `sh -c 'exec "$0" 3<"$1"'`, or closed, never
//! through `pre_exec`. Every failure must be exit 1 with nothing on standard output or standard
//! error (5.6). Only a `test-switches` build has the override, so only it compiles this file.

#![cfg(feature = "test-switches")]

mod responder;

use responder::{Answer, Responder};
use std::{
    env, fs,
    io::Write as _,
    path::PathBuf,
    process::{Command, Output, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

const ID: &str = "123456789012345678";
const TOKEN: &str = "aB_c-D9xYz";
const TOOL: &str = env!("CARGO_BIN_EXE_hyalos-effect-discord");

fn url() -> String {
    format!("https://discord.com/api/webhooks/{ID}/{TOKEN}\n")
}

fn ok(id: &str) -> Answer {
    Answer::Status("200 OK", format!(r#"{{"id":"{id}","webhook_id":"{ID}"}}"#))
}

/// How descriptor 3 is set up for the tool.
enum Fd3 {
    /// A regular file holding these bytes.
    File(Vec<u8>),
    /// Closed.
    Closed,
    /// A pipe, holding a well-formed URL.
    Pipe,
}

/// A run's setup: descriptor 3, the body, the tool's arguments and environment.
struct Run {
    fd3: Fd3,
    body: Vec<u8>,
    args: Vec<String>,
    env: Vec<(String, String)>,
}

impl Run {
    fn new(body: &str) -> Self {
        Run {
            fd3: Fd3::File(url().into_bytes()),
            body: body.as_bytes().to_vec(),
            args: Vec::new(),
            env: Vec::new(),
        }
    }

    fn at(mut self, responder: &Responder) -> Self {
        let origin = responder.origin.clone();
        self.env
            .push(("HYALOS_TEST_CONNECT_BASE_URL".into(), origin));
        self
    }

    fn output(self) -> Output {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let file: PathBuf =
            env::temp_dir().join(format!("hyalos-discord-{}-{n}", std::process::id()));
        let mut command = Command::new("/bin/sh");
        match &self.fd3 {
            Fd3::File(bytes) => {
                fs::write(&file, bytes).unwrap();
                command.args(["-c", r#"f=$1; shift; exec "$0" "$@" 3<"$f""#, TOOL]);
                command.arg(&file);
            }
            Fd3::Closed => {
                command.args(["-c", r#"exec "$0" "$@" 3<&-"#, TOOL]);
            }
            Fd3::Pipe => {
                command.args([
                    "-c",
                    r#"printf '%s' "$1" | { shift; exec "$0" "$@" 3<&0 </dev/null; }"#,
                    TOOL,
                ]);
                command.arg(url());
            }
        }
        let mut child = command
            .args(&self.args)
            .env_clear()
            .envs(self.env.iter().map(|(k, v)| (k, v)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        // A tool that stops reading early closes the pipe; that is not the test's failure.
        let _ = stdin.write_all(&self.body);
        drop(stdin);
        let output = child.wait_with_output().unwrap();
        let _ = fs::remove_file(&file);
        output
    }
}

/// Asserts the failure form: exit 1, nothing on standard output or standard error.
fn silent_failure(output: &Output) {
    assert_eq!(output.status.code(), Some(1));
    assert!(
        output.stdout.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        output.stderr.is_empty(),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Asserts the run failed before any request.
fn refused_before_sending(run: Run) {
    let responder = Responder::start(ok("1"));
    silent_failure(&run.at(&responder).output());
    assert!(responder.requests().is_empty());
}

/// Asserts the run failed after exactly one request.
fn failed_after_one(answer: Answer) {
    let responder = Responder::start(answer);
    silent_failure(&Run::new("x").at(&responder).output());
    assert_eq!(responder.requests().len(), 1);
}

#[test]
fn connectors_s_04_1_e1_tool_the_binary_prints_the_receipt_of_one_request() {
    let responder = Responder::start(ok("1234"));
    let output = Run::new("1 patch-now: GHSA-xxxx").at(&responder).output();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"discord:1234\n");
    assert!(output.stderr.is_empty());
    let requests = responder.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with(&format!(
        "POST /api/webhooks/{ID}/{TOKEN}?wait=true HTTP/1.1\r\n"
    )));
    assert!(requests[0].contains("\r\nUser-Agent: hyalos-effect-discord\r\n"));
    let json = requests[0].split_once("\r\n\r\n").unwrap().1;
    let json: serde_json::Value = serde_json::from_str(json).unwrap();
    let want =
        "Summary sent by one bounded task on hyalOS.\n\n```text\n1 patch-now: GHSA-xxxx\n```";
    assert_eq!(json["content"], want);
}

#[test]
fn connectors_s_04_2_e1_tool_the_binary_refuses_a_fence_before_any_request() {
    refused_before_sending(Run::new("ok\n```\n@everyone"));
}

#[test]
fn connectors_s_04_2_e3_tool_the_binary_refuses_2001_scalars_before_any_request() {
    let overhead = "Summary sent by one bounded task on hyalOS.\n\n```text\n\n```"
        .chars()
        .count();
    refused_before_sending(Run::new(&"é".repeat(2_001 - overhead)));
    let responder = Responder::start(ok("7"));
    let output = Run::new(&"é".repeat(2_000 - overhead))
        .at(&responder)
        .output();
    assert_eq!(output.stdout, b"discord:7\n");
}

#[test]
fn connectors_s_04_3_e1_tool_the_binary_refuses_a_non_utf8_body_before_any_request() {
    let mut run = Run::new("");
    run.body = b"summary \xff\xfe".to_vec();
    refused_before_sending(run);
}

#[test]
fn connectors_s_04_4_e1_tool_the_binary_fails_on_an_error_status_after_one_request() {
    failed_after_one(Answer::Status(
        "500 Internal Server Error",
        r#"{"id":"1"}"#.into(),
    ));
    failed_after_one(Answer::Status(
        "401 Unauthorized",
        r#"{"message":"Invalid Webhook Token"}"#.into(),
    ));
}

#[test]
fn connectors_s_04_4_e2_tool_the_binary_fails_on_a_redirect_or_a_bad_reply_after_one_request() {
    failed_after_one(Answer::Redirect);
    failed_after_one(Answer::Status("200 OK", "<html>".into()));
    failed_after_one(Answer::Status("200 OK", r#"{"channel_id":"1"}"#.into()));
    failed_after_one(Answer::Status("200 OK", r#"{"id":"1e3"}"#.into()));
    // Nothing listening is the same failure as no answer in time: the request does not complete.
    let mut run = Run::new("x");
    run.env.push((
        "HYALOS_TEST_CONNECT_BASE_URL".into(),
        "http://127.0.0.1:1".into(),
    ));
    silent_failure(&run.output());
}

#[test]
fn connectors_s_04_5_tool_no_run_prints_any_part_of_the_url() {
    let mut runs: Vec<(Answer, Run)> = vec![
        (ok("42"), Run::new("x")),
        (Answer::Status("404 Not Found", url()), Run::new("x")),
        (
            Answer::Status("200 OK", format!(r#"{{"id":"{TOKEN}"}}"#)),
            Run::new("x"),
        ),
        (ok("1"), Run::new("```")),
    ];
    let mut bad = Run::new("x");
    bad.fd3 = Fd3::File(format!("https://discord.com/api/webhooks/{ID}/{TOKEN}?x").into_bytes());
    runs.push((ok("1"), bad));
    for (answer, run) in runs {
        let responder = Responder::start(answer);
        let output = run.at(&responder).output();
        for printed in [&output.stdout, &output.stderr] {
            let printed = String::from_utf8_lossy(printed);
            assert!(
                !printed.contains(ID) && !printed.contains(TOKEN) && !printed.contains("webhooks"),
                "{printed}"
            );
        }
    }
}

#[test]
fn connectors_s_01_6_e1_tool_discord_a_credential_in_the_environment_is_not_used() {
    let responder = Responder::start(ok("1"));
    let mut run = Run::new("x").at(&responder);
    run.fd3 = Fd3::Closed;
    for name in [
        "DISCORD_WEBHOOK",
        "HYALOS_CREDENTIAL",
        "WEBHOOK_URL",
        "CREDENTIAL",
        "URL",
    ] {
        run.env.push((name.into(), url().trim_end().into()));
    }
    silent_failure(&run.output());
    assert!(responder.requests().is_empty());
}

#[test]
fn connectors_5_3_tool_the_binary_refuses_a_long_credential_a_pipe_or_no_descriptor() {
    let mut long = url().trim_end().to_string();
    long.push_str(&"a".repeat(4_097 - long.len()));
    let mut run = Run::new("x");
    run.fd3 = Fd3::File(long.into_bytes());
    refused_before_sending(run);
    for fd3 in [Fd3::Pipe, Fd3::Closed] {
        let mut run = Run::new("x");
        run.fd3 = fd3;
        refused_before_sending(run);
    }
}

#[test]
fn connectors_5_4_tool_the_binary_refuses_another_url_before_any_request() {
    for bad in [
        format!("https://discord.com/api/webhooks/{ID}/{TOKEN}/x"),
        format!("http://discord.com/api/webhooks/{ID}/{TOKEN}"),
        format!("https://evil.example/api/webhooks/{ID}/{TOKEN}"),
    ] {
        let mut run = Run::new("x");
        run.fd3 = Fd3::File(bad.into_bytes());
        refused_before_sending(run);
    }
}

#[test]
fn connectors_5_5_tool_the_binary_refuses_controls_before_any_request() {
    for body in ["a\u{202E}b", "a\u{2066}b", "a\rb", "a\u{1b}[31mb", "a\0b"] {
        refused_before_sending(Run::new(body));
    }
}

#[test]
fn connectors_5_6_tool_every_failure_path_is_silent_exit_1() {
    // Before any request: an argument, descriptor 3, the credential, the URL and the body.
    let mut cases: Vec<Run> = Vec::new();
    let mut run = Run::new("x");
    run.args.push("extra".into());
    cases.push(run);
    for fd3 in [Fd3::Closed, Fd3::Pipe] {
        let mut run = Run::new("x");
        run.fd3 = fd3;
        cases.push(run);
    }
    for credential in [
        &b""[..],
        b"\n",
        b"https://discord.com/api/webhooks/1/a b",
        b"https://discord.com/api/webhooks/1/a/",
    ] {
        let mut run = Run::new("x");
        run.fd3 = Fd3::File(credential.to_vec());
        cases.push(run);
    }
    let mut run = Run::new("");
    run.body = vec![b'a'; 65_537];
    cases.push(run);
    let mut run = Run::new("");
    run.body = vec![0xc3];
    cases.push(run);
    for body in ["```", "\u{202A}", "\u{7}"] {
        cases.push(Run::new(body));
    }
    for run in cases {
        refused_before_sending(run);
    }
    // After the one request: status, redirect, reply form, reply size.
    for answer in [
        Answer::Status("403 Forbidden", "{}".into()),
        Answer::Status("201 Created", r#"{"id":"1"}"#.into()),
        Answer::Redirect,
        Answer::Status("200 OK", "[]".into()),
        Answer::Status("200 OK", r#"{"id":"123456789012345678901"}"#.into()),
        Answer::Huge,
    ] {
        failed_after_one(answer);
    }
}

#[test]
fn connectors_5_8_tool_the_binary_fails_on_a_reply_over_1_mib() {
    failed_after_one(Answer::Huge);
}

#[test]
fn connectors_5_10_tool_the_binary_refuses_an_empty_or_non_graphic_credential() {
    for credential in [
        &b""[..],
        b"\n",
        b"https://discord.com/api/webhooks/1/\xc3\xa9",
        b" https://discord.com/api/webhooks/1/a",
    ] {
        let mut run = Run::new("x");
        run.fd3 = Fd3::File(credential.to_vec());
        refused_before_sending(run);
    }
}

#[test]
fn connectors_5_11_tool_the_override_replaces_only_the_origin_after_the_form_check() {
    // A credential not of A10's form reaches no responder, override or not.
    let mut run = Run::new("x");
    run.fd3 = Fd3::File(format!("{}/api/webhooks/{ID}/{TOKEN}", "http://127.0.0.1:1").into_bytes());
    refused_before_sending(run);
    // A well-formed one goes to the override's origin with its path unchanged.
    let responder = Responder::start(ok("5"));
    let output = Run::new("x").at(&responder).output();
    assert_eq!(output.stdout, b"discord:5\n");
    assert!(
        responder.requests()[0].starts_with(&format!("POST /api/webhooks/{ID}/{TOKEN}?wait=true "))
    );
}

#[test]
fn connectors_5_12_tool_the_binary_refuses_a_body_over_65536_bytes() {
    let mut run = Run::new("");
    run.body = vec![b'a'; 65_537];
    refused_before_sending(run);
    let mut run = Run::new("");
    run.body = vec![b'a'; 1 << 20];
    refused_before_sending(run);
}

#[test]
fn connectors_5_13_tool_a_panic_is_silent_exit_1() {
    let responder = Responder::start(ok("1"));
    let mut run = Run::new("x").at(&responder);
    run.env
        .push(("HYALOS_TEST_CONNECT_PANIC".into(), "1".into()));
    let output = run.output();
    silent_failure(&output);
    assert_ne!(output.status.code(), Some(101));
    assert!(responder.requests().is_empty());
}

#[test]
fn connectors_5_15_tool_any_argument_is_refused_before_any_request() {
    for args in [vec![""], vec!["x"], vec!["hyaloslabs/hyalos", "1"]] {
        let mut run = Run::new("x");
        run.args = args.into_iter().map(String::from).collect();
        refused_before_sending(run);
    }
}
