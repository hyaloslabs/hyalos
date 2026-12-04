//! The library's units against a `127.0.0.1` responder (design.md §6 of
//! `docs/plans/hyalos-kernel-connectors`, unit level for `connect`). No test reaches a real host.

#[path = "../tests/responder/mod.rs"]
mod responder;

use super::*;
use responder::{Answer, Responder};
use std::{env, os::unix::net::UnixListener, path::PathBuf, time::Instant};

const URL: &str = "https://discord.com/api/webhooks/123456789012345678/aB_c-D9";

fn ok(id: &str) -> Answer {
    Answer::Status(
        "200 OK",
        format!(r#"{{"id":"{id}","channel_id":"9","content":"x"}}"#),
    )
}

/// A fresh path under the temporary directory, unique to this test process and `name`.
fn scratch(name: &str) -> PathBuf {
    let path = env::temp_dir().join(format!("hyalos-connect-{}-{name}", std::process::id()));
    let _ = fs::remove_file(&path);
    path
}

fn credential_of(name: &str, bytes: &[u8]) -> Result<String, Failed> {
    let path = scratch(name);
    fs::write(&path, bytes).unwrap();
    let got = credential_at(&path);
    fs::remove_file(&path).unwrap();
    got
}

/// The body that makes the message exactly `chars` scalar values long, of two-byte `é`.
fn body_of(chars: usize) -> String {
    "é".repeat(chars - discord::message("").unwrap().chars().count())
}

#[test]
fn connectors_s_04_1_e1_tool_one_request_with_the_template_and_the_receipt() {
    let responder = Responder::start(ok("1234"));
    let sent = discord::send(&responder.origin, URL, "3 advisories: 1 patch-now", TIMEOUT);
    assert_eq!(sent, Ok("discord:1234".to_string()));
    let requests = responder.requests();
    assert_eq!(requests.len(), 1);
    let (head, json) = requests[0].split_once("\r\n\r\n").unwrap();
    assert!(
        head.starts_with("POST /api/webhooks/123456789012345678/aB_c-D9?wait=true HTTP/1.1\r\n")
    );
    assert!(
        head.contains("\r\nUser-Agent: hyalos-effect-discord\r\n"),
        "{head}"
    );
    assert!(
        head.contains("\r\nContent-Type: application/json\r\n"),
        "{head}"
    );
    let json: serde_json::Value = serde_json::from_str(json).unwrap();
    let content = json["content"].as_str().unwrap();
    assert_eq!(
        content,
        "Summary sent by one bounded task on hyalOS.\n\n```text\n3 advisories: 1 patch-now\n```"
    );
}

#[test]
fn connectors_s_04_2_e1_tool_a_body_that_closes_the_block_sends_nothing() {
    let responder = Responder::start(ok("1"));
    for body in ["```", "a\n```\n@everyone", "x````y"] {
        assert_eq!(discord::message(body), Err(Failed));
        assert_eq!(
            discord::send(&responder.origin, URL, body, TIMEOUT),
            Err(Failed)
        );
    }
    assert_eq!(discord::message("``").map(|_| ()), Ok(()));
    assert!(responder.requests().is_empty());
}

#[test]
fn connectors_s_04_2_e3_tool_a_message_of_2001_scalars_sends_nothing() {
    let responder = Responder::start(ok("1"));
    assert_eq!(discord::message(&body_of(LIMIT_PLUS_ONE)), Err(Failed));
    let sent = discord::send(&responder.origin, URL, &body_of(LIMIT_PLUS_ONE), TIMEOUT);
    assert_eq!(sent, Err(Failed));
    assert!(responder.requests().is_empty());
    // 2,000 scalars pass, though they are more than 2,000 bytes.
    let message = discord::message(&body_of(discord::LIMIT)).unwrap();
    assert_eq!(message.chars().count(), discord::LIMIT);
    assert!(message.len() > discord::LIMIT);
}

const LIMIT_PLUS_ONE: usize = discord::LIMIT + 1;

#[test]
fn connectors_s_04_4_e1_tool_an_error_status_fails_after_exactly_one_request() {
    for status in [
        "400 Bad Request",
        "404 Not Found",
        "429 Too Many Requests",
        "500 Oops",
    ] {
        let responder = Responder::start(Answer::Status(status, r#"{"id":"1"}"#.into()));
        assert_eq!(
            discord::send(&responder.origin, URL, "x", TIMEOUT),
            Err(Failed)
        );
        assert_eq!(responder.requests().len(), 1, "{status}");
    }
    // Another success status is not Discord's `200` either.
    let responder = Responder::start(Answer::Status("204 No Content", String::new()));
    assert_eq!(
        discord::send(&responder.origin, URL, "x", TIMEOUT),
        Err(Failed)
    );
    assert_eq!(responder.requests().len(), 1);
}

#[test]
fn connectors_s_04_4_e1_tool_a_redirect_or_a_bad_id_fails_after_one_request() {
    let bad = [
        Answer::Redirect,
        Answer::Status("200 OK", "not json".into()),
        Answer::Status("200 OK", r#"{"channel_id":"9"}"#.into()),
        Answer::Status("200 OK", r#"{"id":1234}"#.into()),
        Answer::Status("200 OK", r#"{"id":""}"#.into()),
        Answer::Status("200 OK", r#"{"id":"12a4"}"#.into()),
        Answer::Status("200 OK", format!(r#"{{"id":"{}"}}"#, "1".repeat(21))),
    ];
    for answer in bad {
        let responder = Responder::start(answer);
        assert_eq!(
            discord::send(&responder.origin, URL, "x", TIMEOUT),
            Err(Failed)
        );
        assert_eq!(responder.requests().len(), 1);
    }
    let twenty = "9".repeat(20);
    assert_eq!(
        discord::receipt(format!(r#"{{"id":"{twenty}"}}"#).as_bytes()),
        Ok(format!("discord:{twenty}"))
    );
}

#[test]
fn connectors_s_04_4_e2_tool_no_answer_fails_within_the_timeout_after_one_request() {
    let responder = Responder::start(Answer::Never);
    let started = Instant::now();
    let sent = discord::send(&responder.origin, URL, "x", Duration::from_millis(500));
    assert_eq!(sent, Err(Failed));
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(responder.requests().len(), 1);
}

#[test]
fn connectors_5_3_tool_a_long_credential_or_a_socket_is_refused() {
    let long = "a".repeat(MAX_CREDENTIAL);
    assert_eq!(credential_of("max", long.as_bytes()), Ok(long.clone()));
    assert_eq!(
        credential_of("max-nl", format!("{long}\n").as_bytes()),
        Ok(long.clone())
    );
    assert_eq!(
        credential_of("over", format!("{long}a").as_bytes()),
        Err(Failed)
    );
    assert_eq!(
        credential_of("over-nl", format!("{long}a\n").as_bytes()),
        Err(Failed)
    );
    assert_eq!(
        credential_of("far", "a".repeat(10_000).as_bytes()),
        Err(Failed)
    );
    // A socket and a missing file are not regular files.
    let socket = scratch("socket");
    let _listener = UnixListener::bind(&socket).unwrap();
    assert_eq!(credential_at(&socket), Err(Failed));
    fs::remove_file(&socket).unwrap();
    assert_eq!(credential_at(&scratch("missing")), Err(Failed));
    assert_eq!(credential_at(Path::new("/proc/self")), Err(Failed));
}

#[test]
fn connectors_5_4_tool_only_an_exact_webhook_url_passes_and_flags_is_4() {
    assert_eq!(
        discord::path(URL),
        Ok("/api/webhooks/123456789012345678/aB_c-D9")
    );
    for bad in [
        "http://discord.com/api/webhooks/1/a",
        "https://discord.com.evil/api/webhooks/1/a",
        "https://discordapp.com/api/webhooks/1/a",
        "https://discord.com/api/webhooks//a",
        "https://discord.com/api/webhooks/1/",
        "https://discord.com/api/webhooks/1x/a",
        "https://discord.com/api/webhooks/1/a/b",
        "https://discord.com/api/webhooks/1/a?x=1",
        "https://discord.com/api/webhooks/1/a#x",
        "https://discord.com/api/webhooks/1/a.b",
        "https://discord.com/api/v10/webhooks/1/a",
        "https://user@discord.com/api/webhooks/1/a",
        "https://discord.com:443/api/webhooks/1/a",
    ] {
        assert_eq!(discord::path(bad), Err(Failed), "{bad}");
    }
    let responder = Responder::start(ok("1"));
    let bad = "https://discord.com/api/webhooks/1/a/b";
    assert_eq!(
        discord::send(&responder.origin, bad, "x", TIMEOUT),
        Err(Failed)
    );
    assert!(responder.requests().is_empty());
    assert_eq!(
        discord::send(&responder.origin, URL, "x", TIMEOUT),
        Ok("discord:1".into())
    );
    let json = responder.requests()[0]
        .split_once("\r\n\r\n")
        .unwrap()
        .1
        .to_string();
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["flags"], 4);
}

#[test]
fn connectors_5_5_tool_bidirectional_and_c0_controls_are_refused() {
    for c in ('\u{202A}'..='\u{202E}').chain('\u{2066}'..='\u{2069}') {
        assert_eq!(
            body(format!("a{c}b").as_bytes()),
            Err(Failed),
            "{:X}",
            c as u32
        );
    }
    for b in (0u8..0x20).filter(|b| !b"\n\t".contains(b)) {
        assert_eq!(body(&[b'a', b, b'b'][..]), Err(Failed), "{b:X}");
    }
    assert_eq!(
        body("a\tb\nc\u{2029}é\u{7f}".as_bytes()),
        Ok("a\tb\nc\u{2029}é\u{7f}".into())
    );
    assert_eq!(
        body("\u{2065}\u{206A}\u{2029}".as_bytes()).map(|_| ()),
        Ok(())
    );
}

#[test]
fn connectors_5_7_tool_effects_md_holds_kind_1s_rules() {
    let doc =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../EFFECTS.md")).unwrap();
    let row = doc.lines().find(|l| l.starts_with("| `1` |")).unwrap();
    for rule in [
        "`https://discord.com/api/webhooks/<digits>/<[A-Za-z0-9_-]+>`",
        r#""flags": 4"#,
        "U+202A to U+202E",
        "U+2066 to U+2069",
        "C0 control other than",
        "1 MiB",
    ] {
        assert!(row.contains(rule), "{rule}");
    }
}

#[test]
fn connectors_5_8_tool_a_reply_over_1_mib_fails_after_the_one_request() {
    let responder = Responder::start(Answer::Huge);
    assert_eq!(
        discord::send(&responder.origin, URL, "x", TIMEOUT),
        Err(Failed)
    );
    assert_eq!(responder.requests().len(), 1);
    // The same reply cut to the cap is read.
    let pad = "x".repeat(MAX_REPLY - r#"{"id":"1234","pad":""}"#.len());
    let responder = Responder::start(Answer::Status(
        "200 OK",
        format!(r#"{{"id":"1234","pad":"{pad}"}}"#),
    ));
    assert_eq!(
        discord::send(&responder.origin, URL, "x", TIMEOUT),
        Ok("discord:1234".into())
    );
}

#[test]
fn connectors_5_9_tool_origin_asks_the_lookup_only_in_a_test_switches_build() {
    let asked = std::cell::Cell::new(false);
    let got = origin(discord::ORIGIN, |_| {
        asked.set(true);
        Err(VarError::NotPresent)
    });
    assert_eq!(got, discord::ORIGIN);
    assert_eq!(asked.get(), cfg!(feature = "test-switches"));
}

#[test]
fn connectors_5_10_tool_an_empty_or_non_graphic_credential_is_refused() {
    for bad in [
        &b""[..],
        b"\n",
        b"\n\n",
        b"a b",
        b"a\tb",
        b"ab\r\n",
        b"a\x7f",
        "é".as_bytes(),
        b"a\n\n",
        b"\na",
    ] {
        assert_eq!(credential_of("bad", bad), Err(Failed), "{bad:?}");
    }
    assert_eq!(credential_of("good", b"a!~\n"), Ok("a!~".into()));
}

#[test]
fn connectors_5_12_tool_a_body_over_max_body_is_refused_reading_one_byte_past() {
    assert_eq!(
        body(vec![b'a'; MAX_BODY].as_slice()).map(|b| b.len()),
        Ok(MAX_BODY)
    );
    assert_eq!(body(vec![b'a'; MAX_BODY + 1].as_slice()), Err(Failed));
    // An endless input is refused once one byte past the limit has been read.
    assert_eq!(body(io::repeat(b'a')), Err(Failed));
    let mut input = io::repeat(b'a').take(MAX_BODY as u64 + 100);
    assert_eq!(body(&mut input), Err(Failed));
    assert_eq!(input.limit(), 99);
}

#[test]
fn connectors_5_14_tool_the_request_body_is_exactly_the_designs_json() {
    let message = discord::message("hi").unwrap();
    let json: serde_json::Value = serde_json::from_str(&discord::request(&message)).unwrap();
    let want = serde_json::json!({
        "content": "Summary sent by one bounded task on hyalOS.\n\n```text\nhi\n```",
        "allowed_mentions": {"parse": []},
        "flags": 4,
    });
    assert_eq!(json, want);
}
