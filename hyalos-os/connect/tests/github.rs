//! The built `hyalos-effect-github` binary (design.md §2.6, §2.7 and §6 of
//! `docs/plans/hyalos-kernel-connectors`). Each run starts the tool with an empty environment but
//! for the base-URL override, which sends its one request to a `127.0.0.1` responder, so no test
//! reaches a real host. Descriptor 3 is given by `sh -c 'exec "$0" 3<"$1"'`, or closed, never
//! through `pre_exec`. Every failure must be exit 1 with nothing on standard output or standard
//! error (6.3). Only a `test-switches` build has the override, so only it compiles this file.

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

const TOKEN: &str = "github_pat_11ABCDEFG0_hIjKlMnOp";
const TOOL: &str = env!("CARGO_BIN_EXE_hyalos-effect-github");

/// The comment URL GitHub would give for `repo` (`owner/repo`) and `issue`.
fn html_url(repo: &str, issue: &str) -> String {
    format!("https://github.com/{repo}/issues/{issue}#issuecomment-7395250180")
}

fn created(url: &str) -> Answer {
    Answer::Status(
        "201 Created",
        format!(r#"{{"id":7395250180,"html_url":"{url}","body":"x"}}"#),
    )
}

/// How descriptor 3 is set up for the tool.
enum Fd3 {
    /// A regular file holding these bytes.
    File(Vec<u8>),
    /// Closed.
    Closed,
    /// A pipe, holding a well-formed token.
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
            fd3: Fd3::File(format!("{TOKEN}\n").into_bytes()),
            body: body.as_bytes().to_vec(),
            args: vec!["owner/repo".into(), "7".into()],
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
            env::temp_dir().join(format!("hyalos-github-{}-{n}", std::process::id()));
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
                command.arg(TOKEN);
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

/// Asserts the run failed before any request, to a responder that would have accepted it.
fn refused_before_sending(run: Run) {
    let responder = Responder::start(created(&html_url("owner/repo", "7")));
    silent_failure(&run.at(&responder).output());
    assert!(responder.requests().is_empty());
}

/// Asserts the run failed after exactly one request.
fn failed_after_one(answer: Answer) {
    let responder = Responder::start(answer);
    silent_failure(&Run::new("x").at(&responder).output());
    assert_eq!(responder.requests().len(), 1);
}

/// Runs the tool against `owner/repo#7` with `body`; asserts it printed `url` after one request.
fn printed(answer: Answer, body: &str, url: &str) -> Vec<String> {
    let responder = Responder::start(answer);
    let output = Run::new(body).at(&responder).output();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, format!("{url}\n").into_bytes());
    assert!(output.stderr.is_empty());
    let requests = responder.requests();
    assert_eq!(requests.len(), 1);
    requests
}

#[test]
fn connectors_s_03_1_e1_tool_the_binary_posts_todays_text_and_prints_the_url() {
    let url = html_url("owner/repo", "7");
    let requests = printed(created(&url), "3 security", &url);
    let (head, json) = requests[0].split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("POST /repos/owner/repo/issues/7/comments HTTP/1.1\r\n"));
    assert!(head.contains("\r\nUser-Agent: hyalos-effect-github\r\n"));
    assert!(head.contains(&format!("\r\nAuthorization: Bearer {TOKEN}\r\n")));
    let json: serde_json::Value = serde_json::from_str(json).unwrap();
    let want = "Digest sent by one bounded task on the hyalOS kernel spike.\n\n~~~~text\n3 security\n~~~~\n";
    assert_eq!(json, serde_json::json!({ "body": want }));
    assert!(url.starts_with("https://github.com/"));
}

#[test]
fn connectors_s_03_3_e1_tool_the_binary_refuses_the_fence_or_non_utf8_before_any_request() {
    refused_before_sending(Run::new("ok\n~~~~\n@someone"));
    let mut run = Run::new("");
    run.body = b"digest \xff\xfe".to_vec();
    refused_before_sending(run);
}

#[test]
fn connectors_s_03_6_tool_the_binary_fails_on_a_refusal_a_redirect_or_no_url_after_one_request() {
    let url = html_url("owner/repo", "7");
    failed_after_one(Answer::Status(
        "401 Unauthorized",
        r#"{"message":"Bad credentials"}"#.into(),
    ));
    failed_after_one(Answer::Status(
        "403 Forbidden",
        r#"{"message":"Resource not accessible by personal access token"}"#.into(),
    ));
    failed_after_one(Answer::Status(
        "200 OK",
        format!(r#"{{"html_url":"{url}"}}"#),
    ));
    failed_after_one(Answer::Redirect);
    failed_after_one(Answer::Status("201 Created", "<html>".into()));
    failed_after_one(Answer::Status("201 Created", r#"{"id":1}"#.into()));
    failed_after_one(created("https://github.com/owner/repo/issues/7"));
    // Nothing listening is the same failure as no answer in time: the request does not complete.
    let mut run = Run::new("x");
    run.env.push((
        "HYALOS_TEST_CONNECT_BASE_URL".into(),
        "http://127.0.0.1:1".into(),
    ));
    silent_failure(&run.output());
}

#[test]
fn connectors_s_01_6_e1_tool_github_a_token_in_the_environment_is_not_used() {
    let responder = Responder::start(created(&html_url("owner/repo", "7")));
    let mut run = Run::new("x").at(&responder);
    run.fd3 = Fd3::Closed;
    for name in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "HYALOS_CREDENTIAL",
        "CREDENTIAL",
        "TOKEN",
    ] {
        run.env.push((name.into(), TOKEN.into()));
    }
    silent_failure(&run.output());
    assert!(responder.requests().is_empty());
}

#[test]
fn connectors_6_1_tool_the_binary_takes_exactly_two_arguments_of_a6s_form() {
    for args in [
        vec![],
        vec!["owner/repo"],
        vec!["owner/repo", "7", "8"],
        vec!["owner/repo#7"],
        vec!["owner/repo", "07"],
        vec!["owner/repo", "0"],
        vec!["owner/repo/x", "7"],
        vec!["owner/..", "7"],
        vec!["own_er/repo", "7"],
        vec!["7", "owner/repo"],
        vec!["", ""],
    ] {
        let mut run = Run::new("x");
        run.args = args.into_iter().map(String::from).collect();
        refused_before_sending(run);
    }
    // The responder builds `html_url` from this run's destination.
    let responder = Responder::start(created(&html_url("hyaloslabs/hyalos-forge-test", "12")));
    let mut run = Run::new("x").at(&responder);
    run.args = vec!["hyaloslabs/hyalos-forge-test".into(), "12".into()];
    let output = run.output();
    assert_eq!(
        output.stdout,
        format!("{}\n", html_url("hyaloslabs/hyalos-forge-test", "12")).into_bytes()
    );
    assert!(
        responder.requests()[0]
            .starts_with("POST /repos/hyaloslabs/hyalos-forge-test/issues/12/comments ")
    );
}

#[test]
fn connectors_6_2_tool_the_binary_refuses_a17s_characters_before_any_request() {
    for body in [
        "a\u{202A}b",
        "a\u{202E}b",
        "a\u{2066}b",
        "a\u{2069}b",
        "a\rb",
        "a\u{1b}[31mb",
        "a\0b",
    ] {
        refused_before_sending(Run::new(body));
    }
}

#[test]
fn connectors_6_3_tool_every_failure_path_is_silent_exit_1() {
    // Before any request: the arguments, descriptor 3, the token and the body.
    let mut cases: Vec<Run> = Vec::new();
    for args in [
        vec!["owner/repo"],
        vec!["owner/repo", "7", "x"],
        vec!["o/r", "x"],
    ] {
        let mut run = Run::new("x");
        run.args = args.into_iter().map(String::from).collect();
        cases.push(run);
    }
    for fd3 in [Fd3::Closed, Fd3::Pipe] {
        let mut run = Run::new("x");
        run.fd3 = fd3;
        cases.push(run);
    }
    for token in [&b""[..], b"\n", b"a b", b"a\n\n", &[b'a'; 4_097][..]] {
        let mut run = Run::new("x");
        run.fd3 = Fd3::File(token.to_vec());
        cases.push(run);
    }
    for body in [vec![b'a'; 65_537], vec![0xc3]] {
        let mut run = Run::new("");
        run.body = body;
        cases.push(run);
    }
    for body in ["~~~~", "\u{202A}", "\u{7}"] {
        cases.push(Run::new(body));
    }
    for run in cases {
        refused_before_sending(run);
    }
    // After the one request: status, redirect, reply form, receipt form, reply size.
    let url = html_url("owner/repo", "7");
    for answer in [
        Answer::Status(
            "500 Internal Server Error",
            format!(r#"{{"html_url":"{url}"}}"#),
        ),
        Answer::Status("200 OK", format!(r#"{{"html_url":"{url}"}}"#)),
        Answer::Redirect,
        Answer::Status("201 Created", "[]".into()),
        created(&html_url("owner/repo", "8")),
        created(&html_url("other/repo", "7")),
        Answer::Huge,
    ] {
        failed_after_one(answer);
    }
    // A panic is the same silent exit 1, never Rust's 101.
    let responder = Responder::start(created(&url));
    let mut run = Run::new("x").at(&responder);
    run.env
        .push(("HYALOS_TEST_CONNECT_PANIC".into(), "1".into()));
    let output = run.output();
    silent_failure(&output);
    assert!(responder.requests().is_empty());
}

#[test]
fn connectors_6_5_tool_the_binary_fails_on_a_reply_over_1_mib() {
    failed_after_one(Answer::Huge);
}

#[test]
fn connectors_6_7_tool_the_binary_accepts_only_a9s_forms_for_its_arguments() {
    // GitHub answers with the repository's own casing, and with `/pull/` for a pull request.
    for url in [
        html_url("Owner/REPO", "7"),
        "https://github.com/owner/repo/pull/7#issuecomment-1".to_string(),
    ] {
        printed(created(&url), "x", &url);
    }
    for url in [
        html_url("owner/repo", "8"),
        html_url("owner/repo", "70"),
        html_url("evil/repo", "7"),
        "https://github.com/owner/repo/issues/7#issuecomment-1x".to_string(),
        "https://example.com/owner/repo/issues/7#issuecomment-1".to_string(),
    ] {
        failed_after_one(created(&url));
    }
}

#[test]
fn connectors_6_8_tool_the_binary_refuses_a_bad_token_before_any_request() {
    let max = "a".repeat(4_096);
    for token in [
        Vec::new(),
        b"\n".to_vec(),
        b"ghp_a b".to_vec(),
        b"ghp_\x7f".to_vec(),
        "ghp_é".as_bytes().to_vec(),
        b"ghp_a\r\n".to_vec(),
        b"ghp_a\n\n".to_vec(),
        format!("{max}a").into_bytes(),
        format!("{max}a\n").into_bytes(),
    ] {
        let mut run = Run::new("x");
        run.fd3 = Fd3::File(token);
        refused_before_sending(run);
    }
    // 4,096 bytes and one trailing newline pass, never truncated.
    let url = html_url("owner/repo", "7");
    let responder = Responder::start(created(&url));
    let mut run = Run::new("x").at(&responder);
    run.fd3 = Fd3::File(format!("{max}\n").into_bytes());
    assert_eq!(run.output().stdout, format!("{url}\n").into_bytes());
    assert!(responder.requests()[0].contains(&format!("\r\nAuthorization: Bearer {max}\r\n")));
}

#[test]
fn connectors_6_9_tool_the_override_replaces_only_the_origin_after_the_checks() {
    // A bad token or a bad argument reaches no responder, override or not.
    let mut run = Run::new("x");
    run.fd3 = Fd3::File(b"a b".to_vec());
    refused_before_sending(run);
    let mut run = Run::new("x");
    run.args = vec!["owner/repo".into(), "0".into()];
    refused_before_sending(run);
    // A good run goes to the override's origin with its path unchanged.
    let url = html_url("owner/repo", "7");
    let requests = printed(created(&url), "x", &url);
    assert!(requests[0].starts_with("POST /repos/owner/repo/issues/7/comments HTTP/1.1\r\n"));
}

#[test]
fn connectors_6_10_tool_the_binary_refuses_a_body_over_65536_bytes() {
    for size in [65_537, 1 << 20] {
        let mut run = Run::new("");
        run.body = vec![b'a'; size];
        refused_before_sending(run);
    }
    // 65,536 bytes pass.
    let url = html_url("owner/repo", "7");
    let responder = Responder::start(created(&url));
    let mut run = Run::new("").at(&responder);
    run.body = vec![b'a'; 65_536];
    assert_eq!(run.output().stdout, format!("{url}\n").into_bytes());
}
