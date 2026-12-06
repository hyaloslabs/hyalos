//! `attest check` (10.6 of `docs/plans/hyalos-kernel-capsules`): one presentation against the real
//! provider roots only and a record version's request template, whatever `HYALOS_TRUST_*` says.
//! Each presentation here comes from a stand-in session, so its provider certificate chains to a
//! stand-in root, which `attest check` must never trust.

mod common;

use common::*;
use std::{
    io::Write as _,
    path::Path,
    process::{Command, Output, Stdio},
    time::{Duration, Instant},
};

/// The triage contract's schema 0 type, the version 5 `choice` probe's.
const CHOICE: &str = r#"{"type":"choice","choices":["bug","feature","security","other"]}"#;

struct Session {
    scratch: Scratch,
    standin: Standin,
    notary: Notary,
    presentation: std::path::PathBuf,
}

/// One stand-in session's presentation: version 5 when `answer_type` is given, else version 4.
fn session(label: &str, answer_type: Option<&str>) -> Session {
    let scratch = Scratch::new(label);
    let who = operator(&scratch.0.join("home"));
    let controls: &[&str] = if answer_type.is_some() {
        &["--answer", r#""bug""#]
    } else {
        &[]
    };
    let standin = standin(&scratch.0, controls);
    let notary = notary(&scratch.0.join("notary"), &who.public, &standin.root);
    let presentation = scratch.0.join("one.presentation");
    let mut command = tool(
        &who,
        &standin.root,
        &standin.address,
        &notary.address,
        &notary.transport,
        &notary.signing,
        &notary.authorisation,
    );
    command
        .arg("ask")
        .arg(&presentation)
        .args([intent_hex(INTENT).as_str(), "0"])
        .args(answer_type);
    let output = finish(command);
    assert!(
        output.status.success(),
        "ask failed: {} {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Session {
        scratch,
        standin,
        notary,
        presentation,
    }
}

/// Runs one `ask` on a fixed question, and fails the test rather than hang.
fn finish(mut command: Command) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"The build fails on a clean checkout")
        .unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            panic!("the attested call did not finish in 120 seconds");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    child.wait_with_output().unwrap()
}

/// `attest check` on `session`'s presentation, with every `HYALOS_TRUST_*` variable set to the
/// stand-in, the given key file and `version` arguments.
fn check(session: &Session, key: &Path, version: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_attest"))
        .arg("check")
        .arg(&session.presentation)
        .arg("--notary-public")
        .arg(key)
        .args(version)
        .env("HYALOS_TRUST_SERVER_NAME", NAME)
        .env("HYALOS_TRUST_ROOT", &session.standin.root)
        .env("HYALOS_TRUST_PROVIDER_ADDRESS", &session.standin.address)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn refused(output: &Output, line: &str) {
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stderr), format!("{line}\n"));
    assert!(output.stdout.is_empty(), "a refusal prints no answer");
}

fn key_file(session: &Session, key: &str) -> std::path::PathBuf {
    let file = session.scratch.0.join("notary.pub");
    std::fs::write(&file, format!("{key}\n")).unwrap();
    file
}

#[test]
fn capsules_10_6_a_stand_in_presentation_is_refused_root_under_its_own_notary_key() {
    let _one = one_at_a_time();
    let session = session("check-root", Some(CHOICE));
    let key = key_file(&session, &session.notary.signing);
    refused(&check(&session, &key, &["--version", "5"]), "refused: root");
}

#[test]
fn capsules_10_6_another_notarys_key_is_refused_notary() {
    let _one = one_at_a_time();
    let session = session("check-notary", Some(CHOICE));
    let other = Path::new(env!("CARGO_MANIFEST_DIR")).join("../audit/tests/golden/v5/notary.pub");
    assert_ne!(
        std::fs::read_to_string(&other).unwrap().trim(),
        session.notary.signing
    );
    refused(
        &check(&session, &other, &["--version", "5"]),
        "refused: notary",
    );
}

#[test]
fn capsules_10_6_no_version_or_an_unknown_one_is_refused_version() {
    let _one = one_at_a_time();
    let session = session("check-version", Some(CHOICE));
    let key = key_file(&session, &session.notary.signing);
    refused(&check(&session, &key, &[]), "refused: version");
    refused(
        &check(&session, &key, &["--version", "9"]),
        "refused: version",
    );
}

/// The template check at the library level, with a stand-in `Trust` so the root check passes: a
/// version 4 request checked as version 5 is `Refusal::Template`, and as version 4 it passes. The
/// binary's half is `capsules_10_6_template_refusal_prints_refused_template` in `src/main.rs`.
#[test]
fn capsules_10_6_a_version_4_request_checked_as_version_5_is_refused_template() {
    let _one = one_at_a_time();
    let session = session("check-template", None);
    let bytes = std::fs::read(&session.presentation).unwrap();
    let trust = attest_check::Trust {
        server: NAME.to_string(),
        roots: vec![std::fs::read(&session.standin.root).unwrap()],
        address: session.standin.address.clone(),
        test: true,
    };
    assert_eq!(
        attest_check::check(&bytes, &session.notary.signing, &trust, 5),
        Err(attest_check::Refusal::Template)
    );
    assert!(attest_check::check(&bytes, &session.notary.signing, &trust, 4).is_ok());
}
