//! Kind `0`'s units against a `127.0.0.1` responder (design.md §2.7 and §6 of
//! `docs/plans/hyalos-kernel-connectors`, unit level for `connect`). No test reaches a real host.

use super::{github::*, *};
use crate::responder::{Answer, Responder};

const TOKEN: &str = "github_pat_11AB_cd";

/// Today's comment around `body`, written out by hand (`Live::notify`, `monitor/src/live.rs`).
fn today(body: &str) -> String {
    format!(
        "Digest sent by one bounded task on the hyalOS kernel spike.\n\n~~~~text\n{body}\n~~~~\n"
    )
}

fn created(url: &str) -> Answer {
    Answer::Status(
        "201 Created",
        format!(r#"{{"id":9,"html_url":"{url}","body":"x"}}"#),
    )
}

fn to() -> Destination<'static> {
    destination("owner/repo", "7").unwrap()
}

/// Sends `body` to `owner/repo#7` at a responder answering `answer`; the result and the requests.
fn sent(answer: Answer, body: &str) -> (Result<String, Failed>, Vec<String>) {
    let responder = Responder::start(answer);
    let got = send(&responder.origin, &to(), TOKEN, body, TIMEOUT);
    (got, responder.requests())
}

#[test]
fn connectors_s_03_1_e1_tool_one_request_with_todays_text_and_the_receipt() {
    let url = "https://github.com/owner/repo/issues/7#issuecomment-123";
    let (got, requests) = sent(created(url), "3 security");
    assert_eq!(got, Ok(url.to_string()));
    assert_eq!(requests.len(), 1);
    let (head, json) = requests[0].split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("POST /repos/owner/repo/issues/7/comments HTTP/1.1\r\n"));
    for header in [
        "Authorization: Bearer github_pat_11AB_cd",
        "Accept: application/vnd.github+json",
        "X-GitHub-Api-Version: 2022-11-28",
        "User-Agent: hyalos-effect-github",
        "Content-Type: application/json",
    ] {
        assert!(head.contains(&format!("\r\n{header}\r\n")), "{header}");
    }
    let json: serde_json::Value = serde_json::from_str(json).unwrap();
    assert_eq!(json, serde_json::json!({ "body": today("3 security") }));
    assert_eq!(comment("3 security"), Ok(today("3 security")));
}

#[test]
fn connectors_s_03_3_e1_tool_a_body_holding_the_fence_sends_nothing() {
    for body in ["~~~~", "a\n~~~~\n@someone", "x~~~~~y"] {
        assert_eq!(comment(body), Err(Failed));
        let (got, requests) = sent(created("x"), body);
        assert_eq!(got, Err(Failed));
        assert!(requests.is_empty());
    }
    assert_eq!(comment("~~~"), Ok(today("~~~")));
}

#[test]
fn connectors_s_03_6_tool_a_refusal_a_redirect_or_no_url_fails_after_one_request() {
    let good = "https://github.com/owner/repo/issues/7#issuecomment-1";
    for answer in [
        Answer::Status("401 Unauthorized", format!(r#"{{"html_url":"{good}"}}"#)),
        Answer::Status("403 Forbidden", "{}".into()),
        Answer::Status("404 Not Found", "{}".into()),
        Answer::Status("200 OK", format!(r#"{{"html_url":"{good}"}}"#)),
        Answer::Redirect,
        Answer::Status("201 Created", "not json".into()),
        Answer::Status("201 Created", r#"{"id":1}"#.into()),
        Answer::Status("201 Created", r#"{"html_url":7}"#.into()),
    ] {
        let (got, requests) = sent(answer, "x");
        assert_eq!(got, Err(Failed));
        assert_eq!(requests.len(), 1);
    }
}

#[test]
fn connectors_6_1_tool_only_a6s_destination_form_passes() {
    for (repo, issue) in [
        ("owner/repo", "7"),
        ("Own-er9/re.po_x-1", "1"),
        ("o/..x", "10"),
        ("o/.x", "18446744073709551616"),
    ] {
        assert!(destination(repo, issue).is_ok(), "{repo} {issue}");
    }
    for (repo, issue) in [
        ("owner", "7"),
        ("owner/repo/x", "7"),
        ("/repo", "7"),
        ("owner/", "7"),
        ("own_er/repo", "7"),
        ("own.er/repo", "7"),
        ("owner/re po", "7"),
        ("owner/re%2Fpo", "7"),
        ("owner/.", "7"),
        ("owner/..", "7"),
        ("öwner/repo", "7"),
        ("owner/repo", ""),
        ("owner/repo", "0"),
        ("owner/repo", "07"),
        ("owner/repo", "-7"),
        ("owner/repo", "+7"),
        ("owner/repo", "7a"),
        ("owner/repo", "7#1"),
        ("owner/repo", "７"),
    ] {
        assert!(destination(repo, issue).is_err(), "{repo} {issue}");
    }
}

#[test]
fn connectors_6_2_tool_a17s_characters_are_refused_before_the_template() {
    // `body` holds the rule for both kinds; the binary applies it before `send`.
    for text in [
        "a\u{202A}b",
        "a\u{202E}b",
        "a\u{2066}b",
        "a\u{2069}b",
        "a\rb",
        "a\0b",
    ] {
        assert_eq!(body(text.as_bytes()), Err(Failed), "{text:?}");
    }
}

#[test]
fn connectors_6_4_tool_effects_md_holds_kind_0s_rules() {
    let doc =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../EFFECTS.md")).unwrap();
    let row = doc.lines().find(|l| l.starts_with("| `0` |")).unwrap();
    for rule in [
        "exactly one `/`",
        "`[A-Za-z0-9-]+`",
        "`[A-Za-z0-9._-]+`",
        "neither `.` nor `..`",
        "no leading zero",
        "`https://github.com/<owner>/<repo>/issues/<issue>#issuecomment-<digits>`",
        "`https://github.com/<owner>/<repo>/pull/<issue>#issuecomment-<digits>`",
        "ASCII case-insensitively",
        "U+202A to U+202E",
        "U+2066 to U+2069",
        "C0 control other than",
        "1 MiB",
        "`User-Agent: hyalos-effect-github`",
    ] {
        assert!(row.contains(rule), "{rule}");
    }
}

#[test]
fn connectors_6_5_tool_a_reply_over_1_mib_fails_after_the_one_request() {
    let url = "https://github.com/owner/repo/issues/7#issuecomment-1";
    let pad = |n: usize| "x".repeat(n - format!(r#"{{"html_url":"{url}","pad":""}}"#).len());
    let reply = |n| format!(r#"{{"html_url":"{url}","pad":"{}"}}"#, pad(n));
    let (got, requests) = sent(Answer::Status("201 Created", reply(MAX_REPLY + 1)), "x");
    assert_eq!(got, Err(Failed));
    assert_eq!(requests.len(), 1);
    let (got, _) = sent(Answer::Status("201 Created", reply(MAX_REPLY)), "x");
    assert_eq!(got, Ok(url.to_string()));
}

#[test]
fn connectors_6_7_tool_only_a9s_two_forms_for_the_destination_are_receipts() {
    let at = |url: &str| receipt(format!(r#"{{"html_url":"{url}"}}"#).as_bytes(), &to());
    for good in [
        "https://github.com/owner/repo/issues/7#issuecomment-1",
        "https://github.com/owner/repo/pull/7#issuecomment-7395250180",
        "https://github.com/OWNER/Repo/issues/7#issuecomment-2",
    ] {
        assert_eq!(at(good), Ok(good.to_string()), "{good}");
    }
    for bad in [
        "https://github.com/owner/repo/issues/8#issuecomment-1",
        "https://github.com/owner/repo/issues/07#issuecomment-1",
        "https://github.com/owner/repo/issues/77#issuecomment-1",
        "https://github.com/other/repo/issues/7#issuecomment-1",
        "https://github.com/owner/repo2/issues/7#issuecomment-1",
        "https://github.com/owner/repo/discussions/7#issuecomment-1",
        "https://github.com/owner/repo/issues/7#issuecomment-",
        "https://github.com/owner/repo/issues/7#issuecomment-1a",
        "https://github.com/owner/repo/issues/7#issuecomment-1?x",
        "https://github.com/owner/repo/issues/7/x#issuecomment-1",
        "https://github.com/owner/repo/issues/7#issue-1",
        "https://github.com/owner/repo/issues/7",
        "http://github.com/owner/repo/issues/7#issuecomment-1",
        "https://github.com.evil/owner/repo/issues/7#issuecomment-1",
        "https://evil.example/owner/repo/issues/7#issuecomment-1",
        "https://github.com/owner/repo",
    ] {
        assert_eq!(at(bad), Err(Failed), "{bad}");
    }
    // Through `send`, another issue number fails after its one request.
    let (got, requests) = sent(
        created("https://github.com/owner/repo/issues/8#issuecomment-1"),
        "x",
    );
    assert_eq!(got, Err(Failed));
    assert_eq!(requests.len(), 1);
}
