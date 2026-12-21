//! The notary as its own program, against the stand-in provider. No test contacts the real one.

mod common;

use attest::{DEADLINE, MAX_RECV, MAX_SENT, link};
use common::*;
use std::{
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

struct Rig {
    scratch: Scratch,
    who: Operator,
    standin: Standin,
    notary: Notary,
}

impl Rig {
    fn new(label: &str, controls: &[&str]) -> Self {
        let scratch = Scratch::new(label);
        let who = operator(&scratch.0.join("home"));
        let standin = standin(&scratch.0, controls);
        let notary = notary(&scratch.0.join("notary"), &who.public, &standin.root);
        Self {
            scratch,
            who,
            standin,
            notary,
        }
    }

    fn command(&self) -> Command {
        tool(
            &self.who,
            &self.standin.root,
            &self.standin.address,
            &self.notary.address,
            &self.notary.transport,
            &self.notary.signing,
            &self.notary.authorisation,
        )
    }

    fn file(&self, name: &str) -> std::path::PathBuf {
        self.scratch.0.join(name)
    }

    fn ask(&self, name: &str, intent: &str, position: u64) -> std::process::Output {
        run_ask(self.command(), &self.file(name), intent, position)
    }
}

fn mode(path: &Path) -> u32 {
    std::fs::metadata(path).unwrap().permissions().mode() & 0o777
}

/// Whether the notary's run sequences name the test's run.
fn recorded(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("sequences"))
        .unwrap()
        .contains(INTENT)
}

fn fake_operator_public(dir: &Path) -> String {
    operator(&dir.join("enrolled")).public
}

#[test]
fn s_01_1_e1_no_key_makes_an_owner_only_key_prints_it_and_listens() {
    let scratch = Scratch::new("s-01-1-e1");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let dir = scratch.0.join("notary");
    let notary = notary(&dir, &operator, &root);
    assert_eq!(notary.signing.len(), 66, "a compressed public key");
    assert_eq!(mode(&dir.join("signing.key")), 0o600);
    assert_eq!(mode(&dir.join("transport.key")), 0o600);
    assert!(
        std::net::TcpStream::connect(&notary.address).is_ok(),
        "it listens"
    );
}

#[test]
fn s_01_1_e2_a_key_from_an_earlier_start_is_kept() {
    let scratch = Scratch::new("s-01-1-e2");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let dir = scratch.0.join("notary");
    let first = notary(&dir, &operator, &root);
    let (signing, transport) = (first.signing.clone(), first.transport.clone());
    let bytes = std::fs::read(dir.join("signing.key")).unwrap();
    drop(first);
    let second = notary(&dir, &operator, &root);
    assert_eq!(
        (second.signing.as_str(), second.transport.as_str()),
        (signing.as_str(), transport.as_str())
    );
    assert_eq!(std::fs::read(dir.join("signing.key")).unwrap(), bytes);
}

#[test]
fn s_01_1_e3_a_key_others_can_read_refuses_the_start() {
    let scratch = Scratch::new("s-01-1-e3");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let dir = scratch.0.join("notary");
    drop(notary(&dir, &operator, &root));
    for (file, loose) in [
        ("signing.key", 0o640),
        ("signing.key", 0o604),
        ("transport.key", 0o660),
    ] {
        let path = dir.join(file);
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(loose)).unwrap();
        let refusal = try_notary(&dir, &operator, &root)
            .err()
            .expect("it must refuse to start");
        assert!(refusal.contains("access is too open"), "{refusal}");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    }
}

#[test]
fn s_01_2_e1_s_01_5_e1_a_session_is_attested_under_the_printed_key_with_one_line() {
    let _one = one_at_a_time();
    let rig = Rig::new("s-01-2-e1", &[]);
    let said = said(&rig.ask("one.presentation", INTENT, 0));
    assert_eq!(said["sequence"], 0);
    assert!(
        said.get("notary").is_none(),
        "ask no longer prints a notary key"
    );
    let report = verify(
        &rig.who,
        &rig.standin.root,
        &rig.file("one.presentation"),
        &rig.notary.signing,
    )
    .unwrap();
    assert_eq!(
        (report["run"].as_str(), report["sequence"].as_u64()),
        (Some(INTENT), Some(0))
    );
    let line = rig.notary.line_after(0);
    let fields: Vec<&str> = line.split(' ').collect();
    assert_eq!(fields.len(), 7, "{line}");
    assert!(fields[0].parse::<u64>().is_ok(), "{line}");
    assert_eq!(fields[1], NAME);
    assert!(
        fields[2].parse::<u64>().unwrap() > 0 && fields[3].parse::<u64>().unwrap() > 0,
        "{line}"
    );
    assert_eq!(&fields[4..], ["attested", INTENT, "0"]);
    assert_eq!(rig.notary.lines().len(), 1);
}

/// A version 5 run's canonical type: the digest contract's schema 0.
const DIGEST_TYPE: &str = r#"{"type":"choice","choices":["bug","feature","security","other"]}"#;

#[test]
fn capsules_s_06_6_e1_a_notary_and_a_run_of_the_same_release_open_the_session() {
    let _one = one_at_a_time();
    let rig = Rig::new("s-06-6-e1", &["--answer", r#""security""#]);
    // The canonical type is `ask`'s fourth argument, after the file, the intent and the position.
    let mut ask = rig.command();
    ask.arg("ask").arg(rig.file("v5.presentation")).args([
        intent_hex(INTENT).as_str(),
        "0",
        DIGEST_TYPE,
    ]);
    let output = run_typed(ask);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let said: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        (said["label"].as_str(), said["sequence"].as_u64()),
        (Some("security"), Some(0))
    );
    let line = rig.notary.line_after(0);
    assert!(line.ends_with(&format!("attested {INTENT} 0")), "{line}");
}

#[test]
fn capsules_s_06_6_e2_a_run_of_the_old_release_is_refused_and_no_ticket_is_spent() {
    let _one = one_at_a_time();
    let rig = Rig::new("s-06-6-e2", &[]);
    // The release before this one's template digest: the tag and the crate's version.
    let (old, digest) = attest::RELEASE.rsplit_once('/').unwrap();
    assert_eq!(digest.len(), 64);
    let first = format!("{old} {INTENT} {}", rig.notary.authorisation);
    let me = link::Identity::load(&rig.who.key).unwrap();
    let word = tokio::runtime::Runtime::new().unwrap().block_on(async {
        let mut stream = link::connect(&rig.notary.address, &me, &rig.notary.transport)
            .await
            .unwrap();
        link::write_line(&mut stream, &first).await.unwrap();
        link::read_line(&mut stream, 16).await.unwrap()
    });
    assert_eq!(word, "release");
    // Refused before the canary and before `spend`: the run holds no number and no ticket.
    let sequences = std::fs::read_to_string(rig.notary.dir.join("sequences")).unwrap_or_default();
    assert!(!sequences.contains(INTENT), "{sequences}");
    // The same notary still opens a session of its own release, and it takes ticket 0.
    let said = said(&rig.ask("after.presentation", INTENT, 0));
    assert_eq!(said["sequence"], 0);
    assert!(recorded(&rig.notary.dir));
}

/// Runs one prepared `ask`, the question on standard input.
fn run_typed(mut command: Command) -> std::process::Output {
    use std::io::Write as _;
    let mut child = command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"The build fails on a clean checkout")
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn s_01_3_e1_a_certificate_for_another_name_is_refused() {
    let _one = one_at_a_time();
    let rig = Rig::new("s-01-3-e1", &["--present", "other.test"]);
    let output = rig.ask("never.presentation", INTENT, 0);
    assert_eq!(word(&output), "provider");
    assert!(!rig.file("never.presentation").exists());
    let line = rig.notary.line_after(0);
    assert!(line.contains(" refused "), "{line}");
    assert!(!line.contains("other.test"), "{line}");
}

#[test]
fn s_01_3_a_session_with_a_server_the_notary_does_not_approve_signs_nothing() {
    // An operator that tells its own tool another name: the session completes, and the notary,
    // which verified the certificate for that name, refuses it. Its number was spent when it opened.
    let _one = one_at_a_time();
    let rig = Rig::new("s-01-3-cheat", &["--present", "other.test"]);
    let mut command = rig.command();
    command.env("HYALOS_TRUST_SERVER_NAME", "other.test");
    let output = run_ask(command, &rig.file("never.presentation"), INTENT, 0);
    assert_eq!(word(&output), "provider");
    assert!(!rig.file("never.presentation").exists());
    let line = rig.notary.line_after(0);
    assert!(
        line.contains(" other.test ") && line.ends_with("refused server"),
        "{line}"
    );
    assert!(
        recorded(&rig.notary.dir),
        "a session spends its number when it opens (ADR-014)"
    );
}

#[test]
fn s_01_3_a_certificate_under_a_root_the_notary_does_not_trust_is_a_provider_refusal() {
    let _one = one_at_a_time();
    let scratch = Scratch::new("s-01-3-root");
    let who = operator(&scratch.0.join("home"));
    let provider = standin(&scratch.0, &[]);
    let other_root = scratch.0.join("no-root.der");
    std::fs::write(&other_root, b"").unwrap();
    let notary = notary(&scratch.0.join("notary"), &who.public, &other_root);
    let file = scratch.0.join("never.presentation");
    let output = run_ask(
        tool(
            &who,
            &provider.root,
            &provider.address,
            &notary.address,
            &notary.transport,
            &notary.signing,
            &notary.authorisation,
        ),
        &file,
        INTENT,
        0,
    );
    assert_eq!(word(&output), "provider");
    assert!(!file.exists());
    let line = notary.line_after(0);
    assert!(line.ends_with("refused server"), "{line}");
    assert!(
        recorded(&notary.dir),
        "a session spends its number when it opens (ADR-014)"
    );
}

#[test]
fn s_01_3_e2_s_01_5_e2_a_dropped_session_signs_nothing_and_the_next_succeeds() {
    let _one = one_at_a_time();
    let dropping = Rig::new("s-01-3-e2", &["--drop"]);
    assert_eq!(
        word(&dropping.ask("never.presentation", INTENT, 0)),
        "provider"
    );
    assert!(!dropping.file("never.presentation").exists());
    let line = dropping.notary.line_after(0);
    assert!(line.ends_with("refused dropped"), "{line}");
    let fields: Vec<&str> = line.split(' ').collect();
    assert_eq!(
        (fields.len(), fields[1], fields[2], fields[3]),
        (6, "none", "0", "0"),
        "no exchange data: {line}"
    );
    assert!(
        !line.contains("build fails") && !line.contains(&"x".repeat(16)),
        "{line}"
    );
}

#[test]
fn s_01_3_e2_a_link_cut_at_any_point_is_never_logged_as_a_refused_server() {
    use std::io::Write;
    let _one = one_at_a_time();
    let rig = Rig::new("s-01-3-cut", &[]);
    for (seen, wait) in (100..=1500).step_by(100).enumerate() {
        let mut command = rig.command();
        let mut child = command
            .arg("ask")
            .arg(rig.file("cut.presentation"))
            .args([intent_hex(INTENT).as_str(), "0"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(b"A title").unwrap();
        std::thread::sleep(Duration::from_millis(wait));
        let _ = child.kill();
        let _ = child.wait();
        let line = rig.notary.line_after(seen);
        assert!(
            line.ends_with("refused dropped") || line.contains(" attested "),
            "cut after {wait} ms: {line}"
        );
    }
}

#[test]
fn s_01_3_e2_the_notary_serves_the_next_session_after_a_drop() {
    let _one = one_at_a_time();
    let scratch = Scratch::new("s-01-3-e2-next");
    let who = operator(&scratch.0.join("home"));
    let good = standin(&scratch.0, &[]);
    let notary = notary(&scratch.0.join("notary"), &who.public, &good.root);
    let command = || {
        tool(
            &who,
            &good.root,
            &good.address,
            &notary.address,
            &notary.transport,
            &notary.signing,
            &notary.authorisation,
        )
    };
    // A provider that takes the connection and closes it: the session breaks halfway.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = silent.local_addr().unwrap().to_string();
    let closer = std::thread::spawn(move || drop(silent.accept()));
    let broken = run_ask(
        tool(
            &who,
            &good.root,
            &address,
            &notary.address,
            &notary.transport,
            &notary.signing,
            &notary.authorisation,
        ),
        &scratch.0.join("never.presentation"),
        INTENT,
        0,
    );
    closer.join().unwrap();
    assert_eq!(word(&broken), "provider");
    assert!(notary.line_after(0).contains(" refused "));
    let next = run_ask(command(), &scratch.0.join("next.presentation"), INTENT, 0);
    assert_eq!(
        said(&next)["sequence"],
        1,
        "the broken session spent its number (ADR-014)"
    );
    assert!(notary.line_after(1).contains(" attested "));
}

#[test]
fn s_01_4_e1_t_2_3_the_operators_program_has_no_notary_key_and_the_layout_holds() {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in [
        "src/lib.rs",
        "src/main.rs",
        "../notary/src/bin/notary.rs",
        "../testkit/src/bin/standin.rs",
    ] {
        assert!(crate_dir.join(file).is_file(), "{file}");
    }
    for file in ["src/main.rs", "src/lib.rs"] {
        let text = std::fs::read_to_string(crate_dir.join(file)).unwrap();
        for banned in [
            "Secp256k1Signer",
            "set_signer",
            "notary.key",
            "notary_key(",
            "signing key",
        ] {
            assert!(!text.contains(banned), "{file} names {banned}");
        }
    }
    let refused = Command::new(env!("CARGO_BIN_EXE_attest"))
        .arg("notary")
        .output()
        .unwrap();
    assert!(
        !refused.status.success(),
        "the operator's tool has no notary command"
    );
}

#[test]
fn s_01_4_e2_with_no_notary_a_call_is_refused_and_a_key_file_there_is_not_opened() {
    let scratch = Scratch::new("s-01-4-e2");
    let who = operator(&scratch.0.join("home"));
    let root = scratch.0.join("root.der");
    std::fs::write(&root, b"").unwrap();
    // A program that opened this pipe for reading would block for ever.
    let pipe = who.home.join(".config/hyalos-spike/notary.key");
    let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
    assert!(made.success());
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = closed.local_addr().unwrap().to_string();
    drop(closed);
    let started = Instant::now();
    let output = run_ask(
        tool(
            &who,
            &root,
            "127.0.0.1:9",
            &address,
            &"00".repeat(91),
            &"00".repeat(33),
            &"ab".repeat(32),
        ),
        &scratch.0.join("never.presentation"),
        INTENT,
        0,
    );
    assert_eq!(word(&output), "unreachable");
    assert!(started.elapsed() < DEADLINE, "refused inside its deadline");
    assert!(!scratch.0.join("never.presentation").exists());
}

#[test]
fn s_03_5_e3_sequence_numbers_survive_a_restart_and_each_run_starts_at_zero() {
    let _one = one_at_a_time();
    let scratch = Scratch::new("s-03-5-e3");
    let who = operator(&scratch.0.join("home"));
    let provider = standin(&scratch.0, &[]);
    let dir = scratch.0.join("notary");
    let ask = |notary: &Notary, name: &str, run: &str, position: u64| {
        let file = scratch.0.join(name);
        let output = run_ask(
            tool(
                &who,
                &provider.root,
                &provider.address,
                &notary.address,
                &notary.transport,
                &notary.signing,
                &notary.authorisation,
            ),
            &file,
            run,
            position,
        );
        let number = said(&output)["sequence"].as_u64().unwrap();
        let report = verify(&who, &provider.root, &file, &notary.signing).unwrap();
        assert_eq!(
            (report["run"].as_str(), report["sequence"].as_u64()),
            (Some(run), Some(number))
        );
        number
    };
    let first = notary(&dir, &who.public, &provider.root);
    assert_eq!(ask(&first, "a.presentation", INTENT, 0), 0);
    assert_eq!(ask(&first, "b.presentation", INTENT, 1), 1);
    drop(first);
    let second = notary(&dir, &who.public, &provider.root);
    assert_eq!(ask(&second, "c.presentation", INTENT, 2), 2);
    assert_eq!(ask(&second, "d.presentation", OTHER_RUN, 0), 0);
}

#[test]
fn s_03_5_unreadable_run_sequences_refuse_the_start() {
    let scratch = Scratch::new("s-03-5-file");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let dir = scratch.0.join("notary");
    drop(notary(&dir, &operator, &root));
    let header = "hyalos.sequences/1";
    for bad in [
        String::new(),
        "not a sequence\n".to_string(),
        format!("{INTENT} 1\n"),
        format!("{header}\n"),
        format!("{header}\n{INTENT} 1\n"),
        format!("{header}\n{INTENT} 7\nend 1"),
        format!("{header}\n{INTENT} 1\nend 2\n"),
        format!("{header}\n{INTENT} 0\nend 1\n"),
        format!("{header}\n{INTENT} +1\nend 1\n"),
        format!("{header}\n{INTENT} 1\n{INTENT} 2\nend 2\n"),
    ] {
        std::fs::write(dir.join("sequences"), bad).unwrap();
        let refusal = try_notary(&dir, &operator, &root)
            .err()
            .expect("it must refuse to start");
        assert!(refusal.contains("run sequences"), "{refusal}");
    }
}

#[test]
fn s_03_5_a_lost_sequence_file_refuses_the_start_rather_than_reuse_numbers() {
    let scratch = Scratch::new("s-03-5-lost");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let dir = scratch.0.join("notary");
    drop(notary(&dir, &operator, &root));
    std::fs::remove_file(dir.join("sequences")).unwrap();
    let refusal = try_notary(&dir, &operator, &root)
        .err()
        .expect("it must refuse to start");
    assert!(refusal.contains("run sequences"), "{refusal}");
    assert!(
        !dir.join("sequences").exists(),
        "and it does not make a new one"
    );
}

#[test]
fn s_03_5_a_second_notary_on_one_directory_refuses_to_start() {
    let scratch = Scratch::new("s-03-5-lock");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let dir = scratch.0.join("notary");
    let first = notary(&dir, &operator, &root);
    let refusal = try_notary(&dir, &operator, &root)
        .err()
        .expect("it must refuse to start");
    assert!(refusal.contains("another notary"), "{refusal}");
    drop(first);
    drop(notary(&dir, &operator, &root));
}

#[test]
fn s_03_5_a_number_that_cannot_be_saved_is_not_signed() {
    let _one = one_at_a_time();
    let rig = Rig::new("s-03-5-save", &[]);
    let dir = &rig.notary.dir;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o500)).unwrap();
    let output = rig.ask("never.presentation", INTENT, 0);
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(word(&output), "provider");
    assert!(!rig.file("never.presentation").exists());
    assert!(rig.notary.line_after(0).ends_with("refused sequence"));
    assert_eq!(
        said(&rig.ask("next.presentation", INTENT, 0))["sequence"],
        0,
        "the unsaved number was not used"
    );
}

#[test]
fn adr_014_a_session_left_after_reading_the_reply_spends_its_number() {
    let _one = one_at_a_time();
    let rig = Rig::new("adr-014", &[]);
    let mut leaving = rig.command();
    leaving.env("HYALOS_TEST_LEAVE_AFTER_REPLY", "1");
    assert_eq!(
        word(&run_ask(leaving, &rig.file("left.presentation"), INTENT, 0)),
        "provider"
    );
    assert!(!rig.file("left.presentation").exists());
    assert!(rig.notary.line_after(0).ends_with("refused dropped"));
    assert_eq!(
        said(&rig.ask("next.presentation", INTENT, 0))["sequence"],
        1
    );
}

#[test]
fn t_2_1_an_unenrolled_transport_key_is_closed_before_the_protocol_starts() {
    let _one = one_at_a_time();
    let rig = Rig::new("t-2-1", &[]);
    let stranger = operator(&rig.scratch.0.join("stranger"));
    let command = tool(
        &stranger,
        &rig.standin.root,
        &rig.standin.address,
        &rig.notary.address,
        &rig.notary.transport,
        &rig.notary.signing,
        &rig.notary.authorisation,
    );
    let output = run_ask(command, &rig.file("never.presentation"), INTENT, 0);
    assert_eq!(word(&output), "notary-key");
    assert!(!rig.file("never.presentation").exists());
    let line = rig.notary.line_after(0);
    assert!(line.ends_with("none 0 0 refused unenrolled"), "{line}");
    assert!(!recorded(&rig.notary.dir));
}

#[test]
fn t_2_1_a_notary_with_another_transport_key_is_refused_by_ask() {
    let _one = one_at_a_time();
    let rig = Rig::new("t-2-1-pin", &[]);
    let other = operator(&rig.scratch.0.join("other")).public;
    let command = tool(
        &rig.who,
        &rig.standin.root,
        &rig.standin.address,
        &rig.notary.address,
        &other,
        &rig.notary.signing,
        &rig.notary.authorisation,
    );
    assert_eq!(
        word(&run_ask(
            command,
            &rig.file("never.presentation"),
            INTENT,
            0
        )),
        "notary-key"
    );
    assert!(!rig.file("never.presentation").exists());
}

#[test]
fn t_2_1_an_attestation_under_another_signing_key_is_refused_by_ask() {
    let _one = one_at_a_time();
    let rig = Rig::new("t-2-1-signer", &[]);
    let wrong = format!("02{}", "11".repeat(32));
    let command = tool(
        &rig.who,
        &rig.standin.root,
        &rig.standin.address,
        &rig.notary.address,
        &rig.notary.transport,
        &wrong,
        &rig.notary.authorisation,
    );
    assert_eq!(
        word(&run_ask(
            command,
            &rig.file("never.presentation"),
            INTENT,
            0
        )),
        "notary-key"
    );
    assert!(!rig.file("never.presentation").exists());
}

#[test]
fn t_2_1_idle_strangers_cannot_keep_the_enrolled_operator_out() {
    let _one = one_at_a_time();
    let rig = Rig::new("t-2-1-idle", &[]);
    let idle: Vec<_> = (0..32)
        .map(|_| std::net::TcpStream::connect(&rig.notary.address).unwrap())
        .collect();
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["sequence"], 0);
    assert!(
        !rig.notary
            .lines()
            .iter()
            .any(|line| line.ends_with("refused busy")),
        "no session was open while they waited"
    );
    drop(idle);
}

#[test]
fn t_2_2_the_stand_in_replies_chunked() {
    let _one = one_at_a_time();
    let rig = Rig::new("t-2-2-chunked", &["--reply", "chunked"]);
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["label"], 0);
}

#[test]
fn t_2_2_an_error_status_is_a_provider_refusal_and_spends_the_number() {
    let _one = one_at_a_time();
    let rig = Rig::new("t-2-2-status", &["--status", "500"]);
    assert_eq!(word(&rig.ask("never.presentation", INTENT, 0)), "provider");
    assert!(!rig.file("never.presentation").exists());
    assert!(
        rig.notary
            .line_after(0)
            .contains(&format!("attested {INTENT} 0")),
        "the table's `attested` row"
    );
}

#[test]
fn t_2_2_a_quiet_provider_ends_at_the_deadline_on_both_sides() {
    let _one = one_at_a_time();
    let rig = Rig::new("t-2-2-quiet", &["--quiet"]);
    let started = Instant::now();
    assert_eq!(word(&rig.ask("never.presentation", INTENT, 0)), "deadline");
    assert!(started.elapsed() < DEADLINE + Duration::from_secs(4));
    assert!(rig.notary.line_after(0).ends_with("refused deadline"));
}

/// An enrolled connection, for the tests of the link's own rules.
async fn enrolled(rig: &Rig) -> tokio_rustls::client::TlsStream<tokio::net::TcpStream> {
    let me = link::Identity::load(&rig.who.key).unwrap();
    link::connect(&rig.notary.address, &me, &rig.notary.transport)
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn t_link_another_release_is_answered_release_and_closed() {
    let rig = Rig::new("t-link-release", &[]);
    let mut stream = enrolled(&rig).await;
    link::write_line(&mut stream, &format!("v0.0.0/other {INTENT}"))
        .await
        .unwrap();
    assert_eq!(link::read_line(&mut stream, 16).await.unwrap(), "release");
    assert!(
        link::read_line(&mut stream, 16).await.is_err(),
        "and it closes"
    );
    assert!(rig.notary.line_after(0).ends_with("refused release"));
}

#[tokio::test(flavor = "multi_thread")]
async fn t_link_a_second_connection_during_a_session_is_refused_busy() {
    let rig = Rig::new("t-link-busy", &[]);
    let mut open = enrolled(&rig).await;
    assert_eq!(
        link::open(
            &mut open,
            INTENT,
            &rig.notary.authorisation,
            INTENT_LINK.as_bytes()
        )
        .await,
        Ok(true)
    );
    let me = link::Identity::load(&rig.who.key).unwrap();
    let second = link::connect(&rig.notary.address, &me, &rig.notary.transport).await;
    if let Ok(mut second) = second {
        assert!(
            link::open(
                &mut second,
                INTENT,
                &rig.notary.authorisation,
                INTENT_LINK.as_bytes(),
            )
            .await
            .is_err(),
            "the second connection is not served"
        );
    }
    assert!(rig.notary.line_after(0).ends_with("none 0 0 refused busy"));
}

#[tokio::test(flavor = "multi_thread")]
async fn t_link_a_session_above_the_size_limits_is_refused() {
    use tlsn::{
        Session,
        config::{prover::ProverConfig, tls_commit::mpc::MpcTlsConfig},
    };
    use tokio_util::compat::TokioAsyncReadCompatExt;
    let rig = Rig::new("t-link-limits", &[]);
    let mut stream = enrolled(&rig).await;
    assert_eq!(
        link::open(
            &mut stream,
            INTENT,
            &rig.notary.authorisation,
            INTENT_LINK.as_bytes()
        )
        .await,
        Ok(true)
    );
    let session = Session::new(stream.compat());
    let (driver, mut handle) = session.split();
    let driver = tokio::spawn(driver);
    let asked = MpcTlsConfig::builder()
        .max_sent_data(MAX_SENT + 1)
        .max_recv_data(MAX_RECV)
        .build()
        .unwrap();
    let prover = handle
        .new_prover(ProverConfig::builder().build().unwrap())
        .unwrap();
    assert!(prover.commit(asked).await.is_err(), "the notary rejects it");
    driver.abort();
    assert!(rig.notary.line_after(0).ends_with("refused limits"));
}

/// A session that must be refused by the canary, spending nothing.
fn assert_held(rig: &Rig) {
    let seen = rig.notary.lines().len();
    assert_eq!(word(&rig.ask("held.presentation", INTENT, 0)), "canary");
    assert!(!rig.file("held.presentation").exists());
    assert!(rig.notary.line_after(seen).ends_with("refused canary"));
    assert!(!recorded(&rig.notary.dir), "a number was spent");
}

#[test]
fn canary_s_02_1_e1_a_pass_an_hour_old_is_served() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-1-e1", &[]);
    write_canary(&rig.notary.dir, "passed", unix_now() - 3600);
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["label"], 0);
}

#[test]
fn canary_s_02_1_e3_a_pass_past_the_window_is_refused() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-1-e3", &[]);
    write_canary(
        &rig.notary.dir,
        "passed",
        unix_now() - attest::canary::CANARY_WINDOW_SECONDS - 1,
    );
    assert_held(&rig);
}

#[test]
fn canary_s_02_1_e4_a_held_state_is_refused() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-1-e4", &[]);
    write_canary(&rig.notary.dir, "held", unix_now());
    assert_held(&rig);
}

#[test]
fn canary_s_02_1_e5_a_latched_state_is_refused() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-1-e5", &[]);
    write_canary(&rig.notary.dir, "latched", unix_now());
    assert_held(&rig);
}

#[test]
fn canary_s_02_1_e6_a_malformed_or_future_state_is_refused() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-1-e6", &[]);
    write_canary_text(&rig.notary.dir, "hyalos.canary/1\nstate passed\n");
    assert_held(&rig);
    write_canary(&rig.notary.dir, "passed", unix_now() + 3600);
    assert_held(&rig);
}

#[test]
fn canary_s_02_1_e7_a_pass_gone_stale_mid_run_ends_the_run() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-1-e7", &[]);
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["sequence"], 0);
    let seen = rig.notary.lines().len();
    write_canary(
        &rig.notary.dir,
        "passed",
        unix_now() - attest::canary::CANARY_WINDOW_SECONDS - 1,
    );
    assert_eq!(word(&rig.ask("two.presentation", INTENT, 1)), "canary");
    assert!(rig.notary.line_after(seen).ends_with("refused canary"));
    let sequences = std::fs::read_to_string(rig.notary.dir.join("sequences")).unwrap();
    assert!(
        sequences.contains(&format!("{INTENT} 1 ")),
        "the refused session spent a number"
    );
}

#[test]
fn canary_s_02_1_e8_a_pass_stale_at_signing_gets_no_attestation() {
    let _one = one_at_a_time();
    let scratch = Scratch::new("canary-2-1-e8");
    let who = operator(&scratch.0.join("home"));
    let standin = standin(&scratch.0, &[]);
    let later = (attest::canary::CANARY_WINDOW_SECONDS + 1).to_string();
    let notary = forging_notary(
        &scratch.0.join("notary"),
        &who.public,
        &standin.root,
        &[("HYALOS_FORGE_SESSION_LATER", &later)],
    );
    let rig = Rig {
        scratch,
        who,
        standin,
        notary,
    };
    assert!(!rig.ask("never.presentation", INTENT, 0).status.success());
    assert!(!rig.file("never.presentation").exists());
    assert!(rig.notary.line_after(0).ends_with("refused canary"));
    assert!(
        recorded(&rig.notary.dir),
        "the session's number stays spent"
    );
}

#[test]
fn canary_s_02_2_e1_verify_reports_the_pass_time() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-2-e1", &[]);
    let pass = unix_now() - 60;
    write_canary(&rig.notary.dir, "passed", pass);
    said(&rig.ask("one.presentation", INTENT, 0));
    let report = verify(
        &rig.who,
        &rig.standin.root,
        &rig.file("one.presentation"),
        &rig.notary.signing,
    )
    .unwrap();
    assert_eq!(report["canary"]["checked"], pass);
}

#[test]
fn canary_s_02_2_e2_a_requester_canary_is_refused() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-2-e2", &[]);
    let mut command = rig.command();
    command.env("HYALOS_TEST_REQUEST_EXTENSION", "canary");
    assert_eq!(
        word(&run_ask(
            command,
            &rig.file("never.presentation"),
            INTENT,
            0
        )),
        "provider"
    );
    assert!(!rig.file("never.presentation").exists());
    assert!(
        rig.notary.line_after(0).ends_with("refused dropped"),
        "the notary signed nothing"
    );
}

#[test]
fn canary_s_02_3_e1_a_credential_beside_the_notary_is_not_needed() {
    let _one = one_at_a_time();
    let rig = Rig::new("canary-2-3-e1", &[]);
    let beside = rig.notary.dir.join("anthropic.key");
    std::fs::write(&beside, format!("test-{}", "c".repeat(101))).unwrap();
    std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(0o0)).unwrap();
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["label"], 0);
    assert_eq!(mode(&beside), 0);
}

#[test]
fn canary_s_02_3_e2_the_notarys_source_names_no_credential() {
    let source = include_str!("../../notary/src/bin/notary.rs");
    for banned in ["pinned_credential", "anthropic.key"] {
        assert!(!source.contains(banned), "the notary names {banned}");
    }
}

#[test]
fn canary_2_2_an_older_tool_hears_release() {
    let _one = one_at_a_time();
    assert_eq!(env!("CARGO_PKG_VERSION"), "0.3.0");
    let rig = Rig::new("canary-2-2-release", &[]);
    let answer = tokio::runtime::Runtime::new().unwrap().block_on(async {
        let mut stream = enrolled(&rig).await;
        link::write_line(
            &mut stream,
            &format!("v0.1.0-beta.1/0.1.0 {INTENT} {}", rig.notary.authorisation),
        )
        .await
        .unwrap();
        link::read_line(&mut stream, 16).await.unwrap()
    });
    assert_eq!(answer, "release");
    assert!(!recorded(&rig.notary.dir));
}

/// ADR-0152: the release before the intent link joined the first line was this crate's 0.2.0, whose
/// line had three fields. A tool of that release hears `release` and spends nothing.
#[test]
fn adr_0152_a_tool_of_the_release_before_hears_release_and_spends_nothing() {
    let _one = one_at_a_time();
    let rig = Rig::new("adr-0152-release", &[]);
    let before = attest::RELEASE.replace("/0.3.0/", "/0.2.0/");
    assert_ne!(before, *attest::RELEASE);
    let answer = tokio::runtime::Runtime::new().unwrap().block_on(async {
        let mut stream = enrolled(&rig).await;
        link::write_line(
            &mut stream,
            &format!("{before} {INTENT} {}", rig.notary.authorisation),
        )
        .await
        .unwrap();
        link::read_line(&mut stream, 16).await.unwrap()
    });
    assert_eq!(answer, "release");
    assert!(rig.notary.line_after(0).ends_with("refused release"));
    assert!(!recorded(&rig.notary.dir));
}

/// The run sequences as they stand, or nothing before the first save.
fn sequences(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("sequences")).unwrap_or_default()
}

/// ADR-0152: a run whose intent link names another task than the authorisation's is refused
/// `task` at the first line, before the canary is read and before `spend`: it holds no number and
/// no ticket. The authorised task's run is then served with ticket 0.
#[test]
fn adr_0152_an_intent_naming_another_task_is_refused_task_and_spends_nothing() {
    let _one = one_at_a_time();
    let rig = Rig::new("adr-0152-task", &[]);
    let other = INTENT_LINK.replace(TASK, &"8".repeat(64));
    let run = attest::run_of(other.as_bytes());
    let before = sequences(&rig.notary.dir);
    let output = run_ask_link(
        rig.command(),
        &rig.file("never.presentation"),
        other.as_bytes(),
        0,
    );
    assert_eq!(word(&output), "task");
    assert!(!rig.file("never.presentation").exists());
    assert!(rig.notary.line_after(0).ends_with("refused task"));
    assert_eq!(sequences(&rig.notary.dir), before, "something was spent");
    assert!(!sequences(&rig.notary.dir).contains(&run));
    let said = said(&rig.ask("one.presentation", INTENT, 0));
    assert_eq!(said["sequence"], 0);
    let report = verify(
        &rig.who,
        &rig.standin.root,
        &rig.file("one.presentation"),
        &rig.notary.signing,
    )
    .unwrap();
    assert_eq!(
        (
            report["ticket"]["task"].as_str(),
            report["ticket"]["ticket"].as_u64()
        ),
        (Some(TASK), Some(0))
    );
}

/// The operator's tool on `rig`, presenting `authorisation` instead of the rig's own.
fn presenting(rig: &Rig, authorisation: &str) -> Command {
    tool(
        &rig.who,
        &rig.standin.root,
        &rig.standin.address,
        &rig.notary.address,
        &rig.notary.transport,
        &rig.notary.signing,
        authorisation,
    )
}

/// ADR-0152, plan 5.6 of `docs/plans/hyalos-kernel-agent` (S-05.3.e2): once the customer authorises
/// the same task again with `--again`, a run presenting the older round's identifier is refused
/// `authorisation` at the first line, before any session: it holds no number and no ticket. The
/// newest round's identifier is then served with ticket 0.
#[test]
fn adr_0152_an_older_round_after_again_is_refused_before_any_session() {
    let _one = one_at_a_time();
    let rig = Rig::new("adr-0152-older-round", &[]);
    let made = Command::new(program("notary"))
        .args(["authorize", "--dir"])
        .arg(&rig.notary.dir)
        .args(["--task", TASK, "--attempts", "1", "--again"])
        .output()
        .unwrap();
    assert!(
        made.status.success(),
        "{}",
        String::from_utf8_lossy(&made.stderr)
    );
    let newest = String::from_utf8(made.stdout).unwrap().trim().to_string();
    assert_ne!(newest, rig.notary.authorisation);
    let before = sequences(&rig.notary.dir);
    let output = rig.ask("never.presentation", INTENT, 0);
    assert_eq!(word(&output), "authorisation");
    assert!(!rig.file("never.presentation").exists());
    assert!(rig.notary.line_after(0).ends_with("refused authorisation"));
    assert_eq!(sequences(&rig.notary.dir), before, "something was spent");
    let output = run_ask(
        presenting(&rig, &newest),
        &rig.file("one.presentation"),
        INTENT,
        0,
    );
    assert_eq!(said(&output)["sequence"], 0);
}

/// ADR-0152, plan 5.7 of `docs/plans/hyalos-kernel-agent` (S-05.4.e1): a well-formed identifier the
/// customer never issued is refused `authorisation` at the first line, before any session, and
/// spends nothing. The issued one is still served with ticket 0.
#[test]
fn adr_0152_an_identifier_never_issued_is_refused_before_any_session() {
    let _one = one_at_a_time();
    let rig = Rig::new("adr-0152-never-issued", &[]);
    let never = "7".repeat(64);
    assert_ne!(never, rig.notary.authorisation);
    let before = sequences(&rig.notary.dir);
    let output = run_ask(
        presenting(&rig, &never),
        &rig.file("never.presentation"),
        INTENT,
        0,
    );
    assert_eq!(word(&output), "authorisation");
    assert!(!rig.file("never.presentation").exists());
    assert!(rig.notary.line_after(0).ends_with("refused authorisation"));
    assert_eq!(sequences(&rig.notary.dir), before, "something was spent");
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["sequence"], 0);
}

/// ADR-0152: intent bytes whose hash is not the run told, or that are no intent link, are refused
/// `task` and spend nothing. The run's own link opens the session.
#[tokio::test(flavor = "multi_thread")]
async fn adr_0152_intent_bytes_that_are_not_the_runs_link_are_refused_task() {
    let rig = Rig::new("adr-0152-hash", &[]);
    let before = sequences(&rig.notary.dir);
    let result = INTENT_LINK.replace("intent", "result");
    let result_run = attest::run_of(result.as_bytes());
    let refused: [(&str, &[u8]); 4] = [
        // Another run's link, of the authorised task.
        (INTENT, OTHER_LINK.as_bytes()),
        // The run's link with its first byte cut.
        (INTENT, &INTENT_LINK.as_bytes()[1..]),
        // A result link, told as its own run.
        (result_run.as_str(), result.as_bytes()),
        // No link.
        (INTENT, b""),
    ];
    for (at, (run, bytes)) in refused.into_iter().enumerate() {
        let mut stream = enrolled(&rig).await;
        assert_eq!(
            link::open(&mut stream, run, &rig.notary.authorisation, bytes).await,
            Err(link::LinkFailure::Task),
            "case {at}"
        );
        drop(stream);
        assert!(rig.notary.line_after(at).ends_with("refused task"));
    }
    // Bytes that are not hex.
    let mut stream = enrolled(&rig).await;
    link::write_line(
        &mut stream,
        &format!(
            "{} {INTENT} {} {}",
            attest::RELEASE.as_str(),
            rig.notary.authorisation,
            INTENT_LINK
        ),
    )
    .await
    .unwrap();
    assert_eq!(link::read_line(&mut stream, 16).await.unwrap(), "task");
    drop(stream);
    assert!(rig.notary.line_after(4).ends_with("refused task"));
    assert_eq!(sequences(&rig.notary.dir), before, "something was spent");
    let mut stream = enrolled(&rig).await;
    assert_eq!(
        link::open(
            &mut stream,
            INTENT,
            &rig.notary.authorisation,
            INTENT_LINK.as_bytes()
        )
        .await,
        Ok(true)
    );
}

#[test]
fn adr_0152_the_rig_runs_are_their_links_hashes() {
    assert_eq!(attest::run_of(INTENT_LINK.as_bytes()), INTENT);
    assert_eq!(attest::run_of(OTHER_LINK.as_bytes()), OTHER_RUN);
    for link in [INTENT_LINK, OTHER_LINK] {
        assert_eq!(
            attest::intended_task(link.as_bytes(), &attest::run_of(link.as_bytes())).as_deref(),
            Some(TASK)
        );
    }
}

/// `notary public --dir <dir>` (10.7 of `docs/plans/hyalos-kernel-capsules`).
fn notary_public(dir: &Path) -> std::process::Output {
    Command::new(common::program("notary"))
        .args(["public", "--dir"])
        .arg(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn capsules_10_7_notary_public_prints_the_key_the_notary_announced() {
    let _one = one_at_a_time();
    let rig = Rig::new("public-key", &[]);
    let output = notary_public(&rig.notary.dir);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\n", rig.notary.signing)
    );
    // An empty directory holds no key, and notary public makes none.
    let empty = rig.file("empty");
    std::fs::create_dir(&empty).unwrap();
    let output = notary_public(&empty);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "no signing key in this directory\n"
    );
    assert_eq!(
        std::fs::read_dir(&empty).unwrap().count(),
        0,
        "no key was made"
    );
}

/// A scratch directory whose `signing.key` is made unusable by `spoil`, and the refusal `notary
/// public` must give: exit 2, the reader's message, nothing on standard output, nothing changed.
fn unusable_key(label: &str, spoil: impl FnOnce(&Path, &Path), said: &str) {
    let scratch = Scratch::new(label);
    let good = scratch.0.join("good.key");
    std::fs::write(&good, [7u8; 32]).unwrap();
    std::fs::set_permissions(&good, std::fs::Permissions::from_mode(0o600)).unwrap();
    let dir = scratch.0.join("state");
    std::fs::create_dir(&dir).unwrap();
    let key = dir.join("signing.key");
    spoil(&key, &good);
    let before = std::fs::symlink_metadata(&key).unwrap();
    let bytes = std::fs::read(&key).ok();
    let output = notary_public(&dir);
    assert_eq!(output.status.code(), Some(2), "{label}");
    assert!(output.stdout.is_empty(), "{label}");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!("{said}\n"),
        "{label}"
    );
    let after = std::fs::symlink_metadata(&key).unwrap();
    assert_eq!(before.permissions(), after.permissions(), "{label}");
    assert_eq!(before.file_type(), after.file_type(), "{label}");
    assert_eq!(
        std::fs::read(&key).ok(),
        bytes,
        "{label}: the file is unchanged"
    );
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        1,
        "{label}: no key was made"
    );
}

fn private_file(path: &Path, bytes: &[u8], mode: u32) {
    std::fs::write(path, bytes).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn capsules_10_7_notary_public_refuses_a_key_open_to_others_open_mode() {
    unusable_key(
        "public-open-mode",
        |key, _| private_file(key, &[7u8; 32], 0o644),
        "the key file's access is too open",
    );
}

#[test]
fn capsules_10_7_notary_public_refuses_a_key_that_is_a_link() {
    unusable_key(
        "public-link",
        |key, good| std::os::unix::fs::symlink(good, key).unwrap(),
        "cannot open a key file",
    );
}

#[test]
fn capsules_10_7_notary_public_refuses_a_key_that_is_not_regular() {
    unusable_key(
        "public-not-regular",
        |key, _| std::fs::create_dir(key).unwrap(),
        "a key file is not a regular file",
    );
}

#[test]
fn capsules_10_7_notary_public_refuses_a_key_too_long() {
    unusable_key(
        "public-too-long",
        |key, _| private_file(key, &[7u8; 33], 0o600),
        "a key file is too long",
    );
}

#[test]
fn capsules_10_7_notary_public_refuses_a_key_too_short() {
    unusable_key(
        "public-too-short",
        |key, _| private_file(key, &[7u8; 31], 0o600),
        "cannot use the signing key file",
    );
}

/// A path under a directory, its mode, its time and, for a file, its bytes.
type Entry = (String, u32, std::time::SystemTime, Option<Vec<u8>>);

/// The action a refusal names for a missing key, and for missing run sequences.
const KEY_ACTION: &str =
    "Put back that one file from any backup of this directory and leave every other file as it is";
const SEQUENCES_ACTION: &str = "Put it back only from a backup taken with the notary stopped, if the notary has not been started since; any other copy may hand back spent attempts and reuse run numbers";
/// The way out a refusal names when no safe copy is at hand.
const NEW_NOTARY: &str = "enrol a new notary in a new directory in the foreground, without --existing, give the operator its new keys, and tell them the old notary's attempts may have been spent";

/// Every entry under `dir` with its mode, its time and, for a file, its bytes, so a refused start
/// can be shown to have made, removed or rewritten nothing. A directory's time changes when an
/// entry is made in it, even one removed again.
fn snapshot(dir: &Path) -> Vec<Entry> {
    let mut seen = Vec::new();
    let mut walk = vec![dir.to_path_buf()];
    while let Some(at) = walk.pop() {
        let about = std::fs::symlink_metadata(&at).unwrap();
        let name = at.strip_prefix(dir).unwrap().display().to_string();
        seen.push((name, about.mode(), about.modified().unwrap(), None));
        for entry in std::fs::read_dir(&at).unwrap() {
            let path = entry.unwrap().path();
            let about = std::fs::symlink_metadata(&path).unwrap();
            if about.is_dir() {
                walk.push(path);
                continue;
            }
            let name = path.strip_prefix(dir).unwrap().display().to_string();
            let bytes = about.is_file().then(|| std::fs::read(&path).unwrap());
            seen.push((name, about.mode(), about.modified().unwrap(), bytes));
        }
    }
    seen.sort();
    seen
}

/// A copy of an enrolled directory, modes kept, as a customer's backup would be.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir(to).unwrap();
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o700)).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let into = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_dir(&path, &into);
        } else {
            std::fs::copy(&path, &into).unwrap();
        }
    }
}

/// Starts `notary --existing` on `dir` and returns what it said, failing the test unless it exits
/// nonzero on its own, having announced no key and no listener.
fn existing_refusal(dir: &Path, operator: &str) -> String {
    let mut child = Command::new(program("notary"))
        .args([
            "--existing",
            "--listen",
            "127.0.0.1:0",
            "--operator-transport-public",
            operator,
            "--dir",
        ])
        .arg(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            panic!(
                "notary --existing started on {} rather than refuse",
                dir.display()
            );
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success(), "it must exit nonzero");
    assert!(output.stdout.is_empty(), "it announced a key or a listener");
    String::from_utf8(output.stderr).unwrap()
}

/// A rig whose notary the customer enrolled in the foreground, stopped, and started again as the
/// supervised service does, with `--existing` (ADR-0162).
fn supervised_rig(label: &str) -> Rig {
    let scratch = Scratch::new(label);
    let who = operator(&scratch.0.join("home"));
    let standin = standin(&scratch.0, &[]);
    let dir = scratch.0.join("notary");
    let enrolled = notary(&dir, &who.public, &standin.root);
    let authorisation = enrolled.authorisation.clone();
    drop(enrolled);
    let mut notary = existing_notary(&dir, &who.public, &standin.root)
        .expect("the supervised start refused an enrolled directory");
    notary.authorisation = authorisation;
    Rig {
        scratch,
        who,
        standin,
        notary,
    }
}

/// What a restart must not change: the run sequences, each authorisation's tickets as the
/// customer reads them, and the authorisations themselves.
fn budget(dir: &Path) -> (String, String, Vec<String>) {
    let tickets = Command::new(program("notary"))
        .args(["tickets", "--dir"])
        .arg(dir)
        .output()
        .unwrap();
    assert!(tickets.status.success());
    let mut authorisations: Vec<String> = std::fs::read_dir(dir.join("authorisations"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    authorisations.sort();
    (
        sequences(dir),
        String::from_utf8(tickets.stdout).unwrap(),
        authorisations,
    )
}

/// S-04.1.e3 of `docs/plans/hyalos-preview`, ADR-0162: a supervised start on a copy of an enrolled
/// directory missing its signing key, its transport key or its run sequences exits nonzero, names
/// the file and the customer's action, and leaves the copy exactly as it was. A start without
/// `--existing` would have made a new signing or transport key there.
#[test]
fn existing_s_04_1_e3_a_missing_file_refuses_the_supervised_start_and_writes_nothing() {
    let scratch = Scratch::new("existing-e3");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let enrolled = scratch.0.join("notary");
    drop(notary(&enrolled, &operator, &root));
    for (what, file) in [
        ("the signing key", "signing.key"),
        ("the transport key", "transport.key"),
        ("the run sequences file", "sequences"),
    ] {
        let copy = scratch.0.join(format!("without-{file}"));
        copy_dir(&enrolled, &copy);
        std::fs::remove_file(copy.join(file)).unwrap();
        let before = snapshot(&copy);
        let said = existing_refusal(&copy, &operator);
        assert!(
            said.contains(&format!("{what} ({file}) is missing")),
            "{said}"
        );
        // A key never changes after enrolment, so that one file from any backup is safe. The run
        // sequences are safe only from a backup newer than the last session: an older one hands
        // back spent attempts (the reviews of #660).
        let action = if file.ends_with(".key") {
            KEY_ACTION
        } else {
            SEQUENCES_ACTION
        };
        assert!(said.contains(action), "{file}: {said}");
        let other = if file.ends_with(".key") {
            SEQUENCES_ACTION
        } else {
            KEY_ACTION
        };
        assert!(!said.contains(other), "{file}: {said}");
        assert!(said.contains(NEW_NOTARY), "{file}: {said}");
        assert_eq!(
            snapshot(&copy),
            before,
            "the refused start changed {file}'s copy"
        );
    }
}

/// ADR-0162: a supervised start makes no directory and nothing in an empty one, not even its locks.
/// A key that is a link is refused before anything is opened, as the key reader refuses it.
#[test]
fn existing_a_supervised_start_makes_no_directory_and_no_lock() {
    let scratch = Scratch::new("existing-nothing");
    let operator = fake_operator_public(&scratch.0);
    let never = scratch.0.join("never");
    let said = existing_refusal(&never, &operator);
    assert!(said.contains("the notary's directory is missing"), "{said}");
    assert!(
        said.contains(
            "Restore the whole directory only from a backup taken with the notary stopped, if the notary has not been started since"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "If the restored directory holds a canary state, run canary reset and a passing canary check before the notary starts"
        ),
        "{said}"
    );
    assert!(!never.exists(), "it made the directory");

    let empty = scratch.0.join("empty");
    std::fs::create_dir(&empty).unwrap();
    std::fs::set_permissions(&empty, std::fs::Permissions::from_mode(0o700)).unwrap();
    let before = snapshot(&empty);
    let said = existing_refusal(&empty, &operator);
    assert!(
        said.contains("the signing key (signing.key) is missing"),
        "{said}"
    );
    assert_eq!(snapshot(&empty), before, "it wrote into an empty directory");

    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let enrolled = scratch.0.join("notary");
    drop(notary(&enrolled, &operator, &root));
    let linked = scratch.0.join("linked");
    copy_dir(&enrolled, &linked);
    std::fs::remove_file(linked.join("transport.key")).unwrap();
    std::os::unix::fs::symlink(enrolled.join("transport.key"), linked.join("transport.key"))
        .unwrap();
    let before = snapshot(&linked);
    let said = existing_refusal(&linked, &operator);
    assert!(
        said.contains("the transport key (transport.key) is not a regular file"),
        "{said}"
    );
    assert!(said.contains(KEY_ACTION), "{said}");
    assert_eq!(snapshot(&linked), before, "it wrote beside a linked key");

    // A file the service's account cannot look at is a matter of owner and mode, never a restore.
    // A directory of mode 0600 can be listed but nothing in it looked at. Root looks through the
    // mode, so there the case is left out, and says so.
    let shut = scratch.0.join("shut");
    copy_dir(&enrolled, &shut);
    let before = snapshot(&shut);
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o600)).unwrap();
    if std::fs::symlink_metadata(shut.join("signing.key")).is_err() {
        let said = existing_refusal(&shut, &operator);
        // A directory behind one the account cannot pass through is a matter of access too.
        let beyond = existing_refusal(&shut.join("beyond"), &operator);
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            beyond.contains("the notary's directory cannot be reached"),
            "{beyond}"
        );
        assert!(!beyond.contains("backup"), "{beyond}");
        assert!(
            said.contains("the signing key (signing.key) cannot be read"),
            "{said}"
        );
        assert!(said.contains("owns the notary's directory"), "{said}");
        assert!(!said.contains("backup"), "{said}");
        assert_eq!(
            snapshot(&shut),
            before,
            "it wrote into a directory it cannot read"
        );
    } else {
        std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o700)).unwrap();
        eprintln!("existing: the cannot-be-read case is left out: this test runs as root");
    }
}

/// S-04.1.e2: an interrupted notary started again by the service, with `--existing`, announces the
/// same signing and transport keys, issues no budget and changes no sequence, and the run it served
/// before continues at its next number.
#[test]
fn existing_s_04_1_e2_a_supervised_restart_keeps_the_keys_and_the_budget() {
    let _one = one_at_a_time();
    let scratch = Scratch::new("existing-e2");
    let who = operator(&scratch.0.join("home"));
    let provider = standin(&scratch.0, &[]);
    let dir = scratch.0.join("notary");
    let ask = |notary: &Notary, name: &str, position: u64| {
        let output = run_ask(
            tool(
                &who,
                &provider.root,
                &provider.address,
                &notary.address,
                &notary.transport,
                &notary.signing,
                &notary.authorisation,
            ),
            &scratch.0.join(name),
            INTENT,
            position,
        );
        said(&output)["sequence"].as_u64().unwrap()
    };
    let first = notary(&dir, &who.public, &provider.root);
    assert_eq!(ask(&first, "a.presentation", 0), 0);
    let kept = (
        first.signing.clone(),
        first.transport.clone(),
        first.authorisation.clone(),
    );
    let spent = budget(&dir);
    drop(first);
    let mut second = existing_notary(&dir, &who.public, &provider.root)
        .expect("the supervised start refused an enrolled directory");
    assert_eq!(
        (second.signing.as_str(), second.transport.as_str()),
        (kept.0.as_str(), kept.1.as_str()),
        "the restart announced other keys"
    );
    assert_eq!(budget(&dir), spent, "the restart changed the budget");
    second.authorisation = kept.2;
    assert_eq!(ask(&second, "b.presentation", 1), 1);
}

/// S-04.2.e1: a fresh pass on a supervised notary satisfies the canary only. An identifier the
/// customer never issued is still refused `authorisation`, spending nothing; the issued one is then
/// served.
#[test]
fn existing_s_04_2_e1_a_fresh_pass_still_needs_the_customers_authorisation() {
    let _one = one_at_a_time();
    let rig = supervised_rig("existing-s-04-2-e1");
    write_canary(&rig.notary.dir, "passed", unix_now());
    let before = sequences(&rig.notary.dir);
    let output = run_ask(
        presenting(&rig, &"7".repeat(64)),
        &rig.file("never.presentation"),
        INTENT,
        0,
    );
    assert_eq!(word(&output), "authorisation");
    assert_eq!(sequences(&rig.notary.dir), before, "something was spent");
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["sequence"], 0);
}

/// S-04.2.e2 and the slice's Verify: with both canary files removed after a supervised start, every
/// session is refused `canary` and spends nothing. The restart recorded no pass of its own; only a
/// recorded pass serves again.
#[test]
fn existing_s_04_2_e2_a_supervised_notary_without_its_canary_state_refuses_until_a_pass() {
    let _one = one_at_a_time();
    let rig = supervised_rig("existing-s-04-2-e2");
    std::fs::remove_file(rig.notary.dir.join("canary")).unwrap();
    let _ = std::fs::remove_file(rig.notary.dir.join("canary.init"));
    assert_held(&rig);
    assert!(
        !rig.notary.dir.join("canary").exists(),
        "the notary wrote a state"
    );
    write_canary(&rig.notary.dir, "passed", unix_now());
    assert_eq!(said(&rig.ask("one.presentation", INTENT, 0))["sequence"], 0);
}

/// A way to spoil a copied directory's key, and the words its refusal must contain.
type Spoil = (&'static str, fn(&Path), &'static str);

/// ADR-0162: under `--existing` both keys are read before anything else is opened. A key it cannot
/// use refuses the start before a lock is made and before a version 1 run sequences file, which a
/// start rewrites as version 2, is touched (the review of #660).
#[test]
fn existing_an_unusable_key_refuses_before_a_lock_or_the_sequences_are_touched() {
    let scratch = Scratch::new("existing-unusable");
    let operator = fake_operator_public(&scratch.0);
    let root = scratch.0.join("no-root.der");
    std::fs::write(&root, b"").unwrap();
    let enrolled = scratch.0.join("notary");
    drop(try_notary(&enrolled, &operator, &root).expect("the enrolment did not start"));
    let spoilt: [Spoil; 2] = [
        (
            "open",
            |dir| {
                let key = dir.join("signing.key");
                std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o644)).unwrap();
            },
            "access is too open",
        ),
        (
            "garbled",
            |dir| std::fs::write(dir.join("transport.key"), b"not a key").unwrap(),
            "cannot use a transport key",
        ),
    ];
    for (label, spoil, refusal) in spoilt {
        let copy = scratch.0.join(label);
        copy_dir(&enrolled, &copy);
        for lock in ["lock", "authorisations.lock"] {
            let _ = std::fs::remove_file(copy.join(lock));
        }
        std::fs::write(copy.join("sequences"), "hyalos.sequences/1\nend 0\n").unwrap();
        spoil(&copy);
        let before = snapshot(&copy);
        let said = existing_refusal(&copy, &operator);
        assert!(said.contains(refusal), "{label}: {said}");
        assert_eq!(
            snapshot(&copy),
            before,
            "{label}: the refused start changed the copy"
        );
    }
}
