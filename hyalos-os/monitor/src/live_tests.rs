//! The monitor's attested path, against the built notary and stand-in provider. They are found in
//! `target/release`, and a test fails when they are missing. No test contacts the real
//! provider or the public log, and every key and credential is made up in a temporary directory.

use super::*;
use crate::inputs_tests::{fixture_lines, framed_fixture};
use crate::live::{Attest, Live};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
};

const INTENT: &str = "5f1d0c7a9b3e4f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8";
const NAME: &str = "provider.test";

/// A session costs seconds and several hundred megabytes, so tests take them one at a time.
static ONE: Mutex<()> = Mutex::new(());

pub(crate) fn built(program: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/release")
        .join(program);
    let features = if program == "forging-notary" {
        " --features forge-ticket --bin forging-notary"
    } else {
        ""
    };
    assert!(
        path.exists(),
        "{program} is not built: run cargo build --release --manifest-path hyalos-os/Cargo.toml -p attest{features}"
    );
    path
}

struct Rig {
    dir: PathBuf,
    children: Vec<Child>,
    settings: Vec<(String, String)>,
    operator: String,
}

impl Drop for Rig {
    fn drop(&mut self) {
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Rig {
    /// A temporary home with a made-up credential and an operator's transport key.
    fn new(label: &str) -> Self {
        let dir = env::temp_dir().join(format!("hyalos-live-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("home/.config/hyalos-spike")).unwrap();
        fs::write(
            dir.join("home/.config/hyalos-spike/anthropic.key"),
            format!("{}\n", "x".repeat(106)),
        )
        .unwrap();
        let key = dir.join("operator-transport.key");
        let made = Command::new(built("attest"))
            .arg("link-key")
            .arg(&key)
            .output()
            .unwrap();
        assert!(made.status.success());
        let operator = String::from_utf8(made.stdout).unwrap().trim().to_string();
        let settings = vec![
            ("HOME".to_string(), dir.join("home").display().to_string()),
            ("HYALOS_TRUST_SERVER_NAME".to_string(), NAME.to_string()),
            (
                "HYALOS_OPERATOR_TRANSPORT_KEY".to_string(),
                key.display().to_string(),
            ),
        ];
        Self {
            dir,
            children: Vec::new(),
            settings,
            operator,
        }
    }

    fn set(&mut self, name: &str, value: impl Into<String>) {
        self.settings.retain(|(have, _)| have != name);
        self.settings.push((name.to_string(), value.into()));
    }

    /// Starts a program and reads the lines it prints before it serves.
    fn start(&mut self, mut command: Command, fields: &[&str]) -> Vec<String> {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut printed = BufReader::new(child.stdout.take().unwrap());
        let values = fields
            .iter()
            .map(|field| {
                let mut line = String::new();
                printed.read_line(&mut line).unwrap();
                line.trim()
                    .strip_prefix(field)
                    .unwrap_or_else(|| panic!("no {field}"))
                    .trim()
                    .to_string()
            })
            .collect();
        self.children.push(child);
        values
    }

    fn standin(&mut self, controls: &[&str]) {
        let root = self.dir.join("root.der");
        let mut command = Command::new(built("standin"));
        command.arg(&root).arg(NAME).args(controls);
        let values = self.start(command, &["listening"]);
        self.set("HYALOS_TRUST_ROOT", root.display().to_string());
        self.set("HYALOS_TRUST_PROVIDER_ADDRESS", values[0].clone());
    }

    /// A notary with a fresh pass of the customer's provider check.
    fn notary(&mut self) {
        canary_pass(&self.dir.join("notary"));
        self.notary_as_it_stands();
    }

    fn notary_as_it_stands(&mut self) {
        let mut command = Command::new(built("notary"));
        command
            .args([
                "--listen",
                "127.0.0.1:0",
                "--approved-server",
                NAME,
                "--stop-on-stdin-close",
                "--operator-transport-public",
                &self.operator,
                "--dir",
            ])
            .arg(self.dir.join("notary"))
            .arg("--root")
            .arg(self.dir.join("root.der"));
        let values = self.start(command, &["signing", "transport", "listening"]);
        self.set("HYALOS_NOTARY_SIGNER_PUBLIC", values[0].clone());
        self.set("HYALOS_NOTARY_TRANSPORT_PUBLIC", values[1].clone());
        self.set("HYALOS_NOTARY_ADDRESS", values[2].clone());
        let guest = sha(&fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../guest/digest.wasm"),
        )
        .unwrap());
        let inputs = fixture_lines(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../evidence/fixtures/issues.tsv"),
        );
        let made = Command::new(built("notary"))
            .args(["authorize", "--dir"])
            .arg(self.dir.join("notary"))
            .args([
                "--task",
                &crate::current_task(&guest, &inputs).unwrap(),
                "--attempts",
                "100",
            ])
            .output()
            .unwrap();
        assert!(made.status.success());
        self.set(
            "HYALOS_NOTARY_AUTHORISATION",
            String::from_utf8(made.stdout).unwrap().trim(),
        );
    }

    /// Notary settings that name a peer no one should reach.
    fn unused_keys(&mut self) {
        self.set(
            "HYALOS_TRUST_ROOT",
            self.dir.join("root.der").display().to_string(),
        );
        self.set("HYALOS_TRUST_PROVIDER_ADDRESS", "127.0.0.1:9");
        self.set("HYALOS_NOTARY_SIGNER_PUBLIC", "00".repeat(33));
        self.set("HYALOS_NOTARY_TRANSPORT_PUBLIC", "00".repeat(91));
        self.set("HYALOS_NOTARY_AUTHORISATION", "ab".repeat(32));
        fs::write(self.dir.join("root.der"), b"").unwrap();
    }

    fn attest(&self) -> Attest {
        Attest {
            tool: built("attest").display().to_string(),
            dir: self.dir.join("record.attest").display().to_string(),
            settings: self.settings.clone(),
        }
    }

    fn record(&self) -> PathBuf {
        self.dir.join("record")
    }

    /// One whole declared run, with the links kept here in place of the public log. It stops at
    /// the first model call in every test that uses it, so no notification can be sent.
    fn refused_run(&self, attest: Option<Attest>) -> (Reason, Vec<serde_json::Value>) {
        let guest =
            fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../guest/digest.wasm")).unwrap();
        let inputs = fixture_lines(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../evidence/fixtures/issues.tsv"),
        );
        let mode = Mode::Live(Live::new("test.invalid/none", 0, attest, None).unwrap());
        let mut links = Vec::new();
        let mut append = |link: serde_json::Value| {
            let hash = sha(link.to_string().as_bytes());
            links.push(link);
            Ok((links.len() - 1, hash))
        };
        let (outcome, _) = declared_run(
            &mut append,
            &Backend::Process,
            &guest,
            inputs,
            mode,
            &random_salt(),
            self.record().to_str().unwrap(),
            &"ab".repeat(32),
            &|_| Some(0),
        )
        .unwrap();
        let reason = outcome.expect_err("the run must be refused");
        (reason, links)
    }

    fn assert_refused(&self, attest: Option<Attest>, expected: Reason) {
        let (reason, links) = self.refused_run(attest);
        assert_eq!(reason, expected);
        assert_eq!(links.len(), 2, "one intent link and one result link");
        assert_eq!(
            links[1]["outcome"],
            format!("refused:{expected:?}"),
            "the result link says why"
        );
        assert_eq!(links[1]["transcript"], "");
        assert!(!self.record().exists(), "no record is written");
        assert!(!Path::new(&format!("{}.salt", self.record().display())).exists());
    }
}

/// Writes a passing state of the customer's provider check, as `canary` would.
pub(crate) fn canary_pass(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    let path = dir.join("canary");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    fs::write(
        &path,
        format!("hyalos.canary/1\nstate passed\nchecked {now}\nend\n"),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
}

/// A fresh salt for each run, as the `live` command makes one.
pub(crate) fn random_salt() -> String {
    let mut salt = [0u8; 32];
    std::io::Read::read_exact(&mut fs::File::open("/dev/urandom").unwrap(), &mut salt).unwrap();
    hex(&salt)
}

pub(crate) fn locked() -> std::sync::MutexGuard<'static, ()> {
    ONE.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn s_02_1_e1_an_attested_answer_names_a_presentation_hash_that_matches_the_file() {
    let _one = locked();
    let mut rig = Rig::new("s-02-1");
    rig.standin(&[]);
    rig.notary();
    let attest = rig.attest();
    let file = format!("{}/000.presentation", attest.dir);
    let mut live = Live::new("test.invalid/none", 0, Some(attest), None).unwrap();
    live.bind(INTENT, Some(0));
    let (label, model, response, presentation) = live
        .infer(b"The build fails on a clean checkout", 0)
        .unwrap();
    assert_eq!(
        (label, model.as_str(), response.as_str()),
        (0, "standin", "msg_standin")
    );
    assert_eq!(presentation, sha(&fs::read(file).unwrap()));
}

/// A canonical version 5 contract granting `schema` as id 0 and effect 0.
fn contract_granting(schema: &str) -> Vec<u8> {
    let text = format!(
        r#"{{"asks":[{schema}],"may_touch":[0],"questions":200,"code":0,"accepts":{{"records":200,"record_bytes":16384,"bytes":3276800}},"returns":{{"bytes":4096}}}}"#
    );
    assert!(
        hyalos_audit::Contract::parse(text.as_bytes()).is_some(),
        "{text}"
    );
    text.into_bytes()
}

/// How an attested version 5 run ended, and what `attest verify` says of its one presentation,
/// when there is one.
struct Attested {
    outcome: Result<Transcript, Reason>,
    /// The hash of the presentation file and what `attest verify` read from it.
    verified: Option<(String, serde_json::Value)>,
}

/// A version 5 live run of a guest that asks one question on schema 0 and returns, as 4 bytes, the
/// `i32` it received, against the stand-in answering `answer` and a notary of its own. It sends no
/// effect, so no notification can be sent, and it makes no log link.
fn attested(label: &str, schema: &str, answer: &str) -> Attested {
    let _one = locked();
    let mut rig = Rig::new(label);
    rig.standin(&["--answer", answer]);
    rig.notary();
    let attest = rig.attest();
    let file = format!("{}/000.presentation", attest.dir);
    let bytes = contract_granting(schema);
    let contract = hyalos_audit::Contract::parse(&bytes).unwrap();
    let canonical = String::from_utf8(contract.canonical_type(0).unwrap()).unwrap();
    let mut live = Live::new("test.invalid/none", 0, Some(attest), Some(contract)).unwrap();
    live.bind(INTENT, Some(0));
    let guest = wat::parse_str(with_run(
        "(i32.store (i32.const 100) (call $infer (i32.const 0) (i32.const 0) (i32.const 4)))
         (call $ret (i32.const 100) (i32.const 4))",
    ))
    .unwrap();
    let outcome = execute_as(5, &Backend::Process, &guest, vec![bytes], Mode::Live(live));
    let verified = Path::new(&file).exists().then(|| {
        let signer = rig
            .settings
            .iter()
            .find(|(name, _)| name == "HYALOS_NOTARY_SIGNER_PUBLIC")
            .unwrap()
            .1
            .clone();
        let output = Command::new(built("attest"))
            .args(["verify", &file, &signer, &canonical])
            .envs(rig.settings.iter().map(|(name, value)| (name, value)))
            .output()
            .unwrap();
        assert!(output.status.success(), "the presentation does not verify");
        (
            sha(&fs::read(&file).unwrap()),
            serde_json::from_slice(&output.stdout).unwrap(),
        )
    });
    Attested { outcome, verified }
}

/// The value the guest received and the label recorded, beside what `attest verify` read.
fn received(attested: Attested) -> (i32, i32, serde_json::Value) {
    let t = attested
        .outcome
        .unwrap_or_else(|reason| panic!("refused: {reason:?}"));
    let result: [u8; 4] = unhex(&t.result_hex).unwrap().try_into().unwrap();
    let (presentation, verified) = attested.verified.expect("the run kept its presentation");
    assert_eq!(t.answers[0].attestation, presentation);
    (i32::from_le_bytes(result), t.answers[0].label, verified)
}

#[test]
fn capsules_s_06_1_e1_a_bool_answered_yes_gives_the_guest_1_attested() {
    let schema = r#"{"id":0,"name":"flag","type":"bool"}"#;
    let (value, label, verified) = received(attested("s-06-1-e1", schema, "true"));
    assert_eq!((value, label), (1, 1));
    assert_eq!(verified["label"], true);
    assert_eq!(verified["answer_type"], r#"{"type":"bool"}"#);
}

#[test]
fn capsules_s_06_1_e2_an_int_from_1_to_5_answered_5_gives_the_guest_5_attested() {
    let schema = r#"{"id":0,"name":"severity","type":"int","min":1,"max":5}"#;
    let (value, label, verified) = received(attested("s-06-1-e2", schema, "5"));
    assert_eq!((value, label), (5, 5));
    assert_eq!(verified["label"], 5);
    assert_eq!(verified["answer_type"], r#"{"type":"int","min":1,"max":5}"#);
}

#[test]
fn capsules_s_06_1_e3_a_choice_of_a_b_c_answered_b_gives_the_guest_its_index_1_attested() {
    let schema = r#"{"id":0,"name":"pick","type":"choice","choices":["a","b","c"]}"#;
    let (value, label, verified) = received(attested("s-06-1-e3", schema, r#""b""#));
    assert_eq!((value, label), (1, 1));
    assert_eq!(verified["label"], "b");
    assert_eq!(
        verified["answer_type"],
        r#"{"type":"choice","choices":["a","b","c"]}"#
    );
}

/// An out-of-type reply: the tool refuses it `out-of-type` before writing any presentation, and the
/// run ends `ModelRefused` with nothing given to the guest.
fn assert_out_of_type(attested: Attested) {
    assert_eq!(attested.outcome.unwrap_err(), Reason::ModelRefused);
    assert!(attested.verified.is_none(), "the tool kept a presentation");
}

#[test]
fn capsules_s_06_3_e1_an_int_from_1_to_5_answered_6_is_model_refused() {
    let schema = r#"{"id":0,"name":"severity","type":"int","min":1,"max":5}"#;
    assert_out_of_type(attested("s-06-3-e1", schema, "6"));
}

#[test]
fn capsules_s_06_3_e2_a_choice_of_a_b_answered_d_is_model_refused() {
    let schema = r#"{"id":0,"name":"pick","type":"choice","choices":["a","b"]}"#;
    assert_out_of_type(attested("s-06-3-e2", schema, r#""d""#));
}

#[test]
fn s_02_2_e1_nothing_listening_refuses_the_run_and_the_result_link_says_so() {
    let _one = locked();
    let mut rig = Rig::new("s-02-2-e1");
    rig.unused_keys();
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    rig.set(
        "HYALOS_NOTARY_ADDRESS",
        closed.local_addr().unwrap().to_string(),
    );
    drop(closed);
    rig.assert_refused(Some(rig.attest()), Reason::NotaryUnreachable);
}

#[test]
fn s_02_2_e2_a_notary_that_goes_quiet_is_refused_at_the_deadline() {
    let mut rig = Rig::new("s-02-2-e2");
    rig.unused_keys();
    let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    rig.set(
        "HYALOS_NOTARY_ADDRESS",
        quiet.local_addr().unwrap().to_string(),
    );
    let started = Instant::now();
    rig.assert_refused(Some(rig.attest()), Reason::NotaryDeadline);
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(29) && took < Duration::from_secs(35),
        "{took:?}"
    );
    drop(quiet);
}

#[test]
fn s_02_3_e1_an_attestation_under_another_key_is_refused() {
    let _one = locked();
    let mut rig = Rig::new("s-02-3");
    rig.standin(&[]);
    rig.notary();
    rig.set(
        "HYALOS_NOTARY_SIGNER_PUBLIC",
        format!("02{}", "11".repeat(32)),
    );
    rig.assert_refused(Some(rig.attest()), Reason::WrongNotaryKey);
}

#[test]
fn s_02_4_e1_a_notary_on_another_release_is_refused_at_the_start() {
    let _one = locked();
    let mut rig = Rig::new("s-02-4");
    rig.unused_keys();
    let peer = rig.dir.join("other-release");
    fs::create_dir_all(&peer).unwrap();
    let mut command = Command::new(built("standin"));
    command.arg("other-release").arg(&peer).arg(&rig.operator);
    let values = rig.start(command, &["transport", "listening"]);
    rig.set("HYALOS_NOTARY_TRANSPORT_PUBLIC", values[0].clone());
    rig.set("HYALOS_NOTARY_ADDRESS", values[1].clone());
    rig.assert_refused(Some(rig.attest()), Reason::ReleaseMismatch);
}

#[test]
fn t_3_3_with_no_notary_configured_the_run_is_refused() {
    let rig = Rig::new("t-3-3");
    rig.assert_refused(None, Reason::NotaryUnreachable);
}

#[test]
fn t_3_3_no_monitor_source_file_names_the_provider_or_the_credential_file() {
    let sources = [
        ("live.rs", include_str!("live.rs")),
        ("main.rs", include_str!("main.rs")),
        ("kvm.rs", include_str!("kvm.rs")),
        ("ledger.rs", include_str!("ledger.rs")),
    ];
    for (file, text) in sources {
        for banned in [
            "anthropic.key",
            "api.anthropic.com",
            "x-api-key",
            "credential:",
        ] {
            assert!(!text.contains(banned), "{file} names {banned}");
        }
    }
}

#[test]
fn t_3_a_provider_error_is_its_own_reason() {
    let _one = locked();
    let mut rig = Rig::new("t-3-provider");
    rig.standin(&["--status", "500"]);
    rig.notary();
    rig.assert_refused(Some(rig.attest()), Reason::ProviderRefused);
}

/// A stand-in for the tool: a script with this body.
fn script(rig: &Rig, body: &str) -> Attest {
    use std::os::unix::fs::PermissionsExt;
    let path = rig.dir.join("tool.sh");
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    Attest {
        tool: path.display().to_string(),
        dir: rig.dir.join("record.attest").display().to_string(),
        settings: Vec::new(),
    }
}

#[test]
fn t_3_a_word_outside_the_set_is_the_reason_for_a_failed_tool() {
    let rig = Rig::new("t-3-word");
    rig.assert_refused(
        Some(script(
            &rig,
            "cat >/dev/null; echo 'something else'; exit 1",
        )),
        Reason::ModelUnavailable,
    );
}

#[test]
fn t_3_an_answer_with_no_presentation_is_refused() {
    let rig = Rig::new("t-3-unattested");
    let said = r#"{"label":0,"model":"m","response_id":"r","presentation_sha256":"00"}"#;
    rig.assert_refused(
        Some(script(&rig, &format!("cat >/dev/null; echo '{said}'"))),
        Reason::ModelRefused,
    );
}

#[test]
fn t_3_a_tool_still_running_at_35_seconds_is_ended() {
    let rig = Rig::new("t-3-limit");
    let started = Instant::now();
    rig.assert_refused(
        Some(script(&rig, "exec sleep 120")),
        Reason::ModelUnavailable,
    );
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(35) && took < Duration::from_secs(40),
        "{took:?}"
    );
}

#[test]
fn t_3_3_with_no_notary_a_task_that_asks_nothing_does_not_run() {
    let rig = Rig::new("t-3-3-silent");
    let guest =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../guest/digest.wasm")).unwrap();
    let mode = Mode::Live(Live::new("test.invalid/none", 0, None, None).unwrap());
    let mut links = Vec::new();
    let mut append = |link: serde_json::Value| {
        let hash = sha(link.to_string().as_bytes());
        links.push(link);
        Ok((links.len() - 1, hash))
    };
    let (outcome, _) = declared_run(
        &mut append,
        &Backend::Process,
        &guest,
        Vec::new(),
        mode,
        &random_salt(),
        rig.record().to_str().unwrap(),
        &"ab".repeat(32),
        &|_| Some(0),
    )
    .unwrap();
    assert_eq!(outcome.err(), Some(Reason::NotaryUnreachable));
    assert_eq!(links[1]["outcome"], "refused:NotaryUnreachable");
    assert!(!rig.record().exists());
}

#[test]
fn t_3_a_descendant_holding_the_output_is_ended_at_the_limit() {
    let rig = Rig::new("t-3-descendant");
    let holder = rig.dir.join("holder");
    let started = Instant::now();
    let body = format!(
        "cat >/dev/null; sleep 300 & echo $! > '{}'; exit 1",
        holder.display()
    );
    rig.assert_refused(Some(script(&rig, &body)), Reason::ModelUnavailable);
    let took = started.elapsed();
    assert!(
        took >= Duration::from_secs(35) && took < Duration::from_secs(40),
        "{took:?}"
    );
    let pid = fs::read_to_string(&holder).unwrap();
    let stat = format!("/proc/{}/stat", pid.trim());
    let gone = (0..100).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        fs::read_to_string(&stat).map_or(true, |text| {
            text.rsplit(')')
                .next()
                .is_some_and(|rest| rest.trim_start().starts_with('Z'))
        })
    });
    assert!(gone, "the descendant is still running");
}

#[test]
fn t_3_a_record_path_in_use_is_not_fresh() {
    let rig = Rig::new("t-3-fresh");
    let record = rig.record();
    let record = record.to_str().unwrap();
    assert!(crate::live::record_is_fresh(record));
    for used in [
        record.to_string(),
        format!("{record}.salt"),
        format!("{record}.attest"),
        format!("{record}.pending"),
        format!("{record}.salt.pending"),
    ] {
        fs::write(&used, b"").unwrap();
        assert!(!crate::live::record_is_fresh(record), "{used}");
        fs::remove_file(&used).unwrap();
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[test]
fn t_5_the_first_call_waits_until_two_seconds_past_the_intents_signed_time() {
    let rig = Rig::new("t-5-wait");
    let mut live = Live::new(
        "test.invalid/none",
        0,
        Some(script(&rig, "cat >/dev/null; echo provider; exit 1")),
        None,
    )
    .unwrap();
    let signed = now();
    live.bind(INTENT, Some(signed));
    assert_eq!(
        live.infer(b"A question", 0).unwrap_err(),
        Reason::ProviderRefused
    );
    assert!(now() >= signed + 2, "the call was made inside the wait");
}

#[test]
fn t_5_with_no_signed_time_or_one_far_ahead_no_call_is_made() {
    for (label, signed) in [("none", None), ("ahead", Some(now() + 3600))] {
        let rig = Rig::new(&format!("t-5-no-time-{label}"));
        let called = rig.dir.join("called");
        let body = format!("touch '{}'; exit 1", called.display());
        let mut live = Live::new("test.invalid/none", 0, Some(script(&rig, &body)), None).unwrap();
        live.bind(INTENT, signed);
        assert_eq!(
            live.infer(b"A question", 0).unwrap_err(),
            Reason::LedgerFailed
        );
        assert!(!called.exists(), "the tool was started");
    }
}

fn committed(path: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)).unwrap()
}

#[test]
fn record_s_01_5_e1_a_committed_version_1_record_replays_identically() {
    let t = read_transcript(&committed("evidence/out/live3.json")).unwrap();
    assert_eq!(t.version, 1);
    assert_eq!(
        replay(&Backend::Process, &committed("guest/digest.wasm"), &t),
        Ok(())
    );
}

#[test]
fn record_s_01_5_e2_that_record_relabelled_as_version_2_never_replays() {
    let mut t = read_transcript(&committed("evidence/out/live3.json")).unwrap();
    t.version = 2;
    assert!(read_transcript(&serde_json::to_vec(&t).unwrap()).is_err());
    assert_eq!(
        replay(&Backend::Process, &committed("guest/digest.wasm"), &t),
        Err(Reason::ReplayDiverged)
    );
}

fn version_2_run() -> Transcript {
    let inputs = fixture_lines(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../evidence/fixtures/issues.tsv"),
    );
    crate::execute_as(
        2,
        &Backend::Process,
        &committed("guest/digest.wasm"),
        inputs,
        Mode::Record { seed: 0 },
    )
    .unwrap()
}

#[test]
fn record_s_01_9_e1_a_version_2_transcript_with_no_task_is_refused() {
    let mut t = version_2_run();
    assert!(read_transcript(&serde_json::to_vec(&t).unwrap()).is_ok());
    t.task.clear();
    assert_eq!(
        read_transcript(&serde_json::to_vec(&t).unwrap()).unwrap_err(),
        "this version 2 record has no task"
    );
}

#[test]
fn record_s_01_9_e2_a_version_2_transcript_naming_another_task_is_refused() {
    let mut t = version_2_run();
    t.task = "ab".repeat(32);
    assert_eq!(
        read_transcript(&serde_json::to_vec(&t).unwrap()).unwrap_err(),
        "this record's task is not the one its guest and inputs give"
    );
    assert_eq!(
        replay(&Backend::Process, &committed("guest/digest.wasm"), &t),
        Err(Reason::ReplayDiverged)
    );
}

#[test]
fn record_s_02_3_e1_the_task_command_prints_what_the_run_logs() {
    let rig = Rig::new("r-02-3-e1");
    let guest_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../guest/digest.wasm");
    let inputs_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../evidence/fixtures/issues.tsv");
    let program = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("task-kernel");
    assert!(program.exists(), "the monitor is not built");
    let printed = Command::new(program)
        .arg("task")
        .arg(&guest_file)
        .arg(framed_fixture(&inputs_file, &rig.dir))
        .env_clear()
        .output()
        .unwrap();
    assert!(printed.status.success());
    let mut links = Vec::new();
    let mut append = |link: serde_json::Value| {
        let hash = sha(link.to_string().as_bytes());
        links.push(link);
        Ok((links.len() - 1, hash))
    };
    let inputs = fixture_lines(&inputs_file);
    // This test reads the intent link; how the run then ended is not what it checks.
    let _ = declared_run(
        &mut append,
        &Backend::Process,
        &fs::read(&guest_file).unwrap(),
        inputs,
        Mode::Record { seed: 0 },
        &random_salt(),
        rig.record().to_str().unwrap(),
        &"ab".repeat(32),
        &|_| Some(0),
    )
    .unwrap();
    // Line 1 is the identity, as before; line 2 the guest's hash (ADR-0138).
    let printed = String::from_utf8(printed.stdout).unwrap();
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(links[0]["task"], lines[0]);
    assert_eq!(
        lines[1],
        format!("guest {}", sha(&fs::read(&guest_file).unwrap()))
    );
    assert_eq!(
        (links[0]["v"].as_u64(), links[1]["v"].as_u64()),
        (Some(4), Some(4))
    );
}

#[test]
fn record_s_02_3_e2_a_missing_guest_file_prints_no_identity() {
    let rig = Rig::new("r-02-3-e2");
    let inputs = rig.dir.join("inputs");
    fs::write(&inputs, "one input\n").unwrap();
    let program = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("task-kernel");
    assert!(program.exists(), "the monitor is not built");
    let output = Command::new(program)
        .arg("task")
        .arg(rig.dir.join("no-such-guest"))
        .arg(&inputs)
        .env_clear()
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty(), "no identity is printed");
}

/// A tool that answers every call with one refusal word, as `ask` does. Like `ask` it reads the
/// question first: one that left before the monitor wrote it would break the pipe.
fn tool_saying(rig: &Rig, word: &str) -> Attest {
    use std::os::unix::fs::PermissionsExt;
    let tool = rig.dir.join("says-one-word");
    fs::write(
        &tool,
        format!("#!/bin/sh\ncat > /dev/null\nprintf '%s\\n' '{word}'\nexit 1\n"),
    )
    .unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();
    Attest {
        tool: tool.display().to_string(),
        dir: format!("{}.attest", rig.record().display()),
        settings: Vec::new(),
    }
}

#[test]
fn record_s_04_8_e1_spent_is_the_attempts_spent_reason_logged_as_refused() {
    let rig = Rig::new("r-04-8-e1");
    rig.assert_refused(Some(tool_saying(&rig, "spent")), Reason::AttemptsSpent);
}

#[test]
fn canary_s_02_1_e2_no_state_ends_the_run_with_the_canary_reason() {
    let _one = locked();
    let mut rig = Rig::new("canary-2-1-e2");
    rig.standin(&[]);
    rig.notary_as_it_stands();
    rig.assert_refused(Some(rig.attest()), Reason::CanaryHeld);
    let sequences = fs::read_to_string(rig.dir.join("notary/sequences")).unwrap();
    assert_eq!(
        sequences.lines().count(),
        2,
        "no number or ticket was spent"
    );
}

#[test]
fn canary_the_word_is_the_canary_reason_logged_as_refused() {
    let rig = Rig::new("canary-word");
    rig.assert_refused(Some(tool_saying(&rig, "canary")), Reason::CanaryHeld);
}

#[test]
fn record_s_04_8_e2_authorisation_is_the_no_authorisation_reason_logged_as_refused() {
    let rig = Rig::new("r-04-8-e2");
    rig.assert_refused(
        Some(tool_saying(&rig, "authorisation")),
        Reason::NoAuthorisation,
    );
}

#[test]
fn record_s_04_8_e3_an_unknown_word_is_model_unavailable() {
    assert_eq!(
        crate::live::refusal(b"anything else\n"),
        Reason::ModelUnavailable
    );
    let rig = Rig::new("r-04-8-e3");
    rig.assert_refused(
        Some(tool_saying(&rig, "anything")),
        Reason::ModelUnavailable,
    );
}

/// The built monitor's `live` command on the committed guest and fixture inputs, from a fresh
/// directory with an empty environment. No home is given, so a run that got past the checks this
/// tests would stop before the ledger opens and never reach the public log.
fn live_command(
    label: &str,
    repo: &str,
    kernel: Option<&Path>,
    record_in_use: bool,
) -> (std::process::Output, PathBuf) {
    let dir = env::temp_dir().join(format!("hyalos-live-guard-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let record = dir.join("record.json");
    if record_in_use {
        fs::write(&record, b"an earlier run").unwrap();
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let program = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("task-kernel");
    assert!(program.exists(), "the monitor is not built");
    // The framed fixture goes beside the run's directory, which must stay empty.
    let beside = dir.with_extension("inputs");
    fs::create_dir_all(&beside).unwrap();
    let mut command = Command::new(program);
    command
        .arg("live")
        .arg(root.join("guest/digest.wasm"))
        .arg(framed_fixture(
            &root.join("evidence/fixtures/issues.tsv"),
            &beside,
        ))
        .arg(&record)
        .arg(repo)
        .arg("1")
        .current_dir(&dir)
        .env_clear()
        .stdin(Stdio::null());
    if let Some(kernel) = kernel {
        command.env("HYALOS_KERNEL", kernel);
    }
    (command.output().unwrap(), dir)
}

const NEEDS_KERNEL: &str =
    "refused: a live run on a real repository needs the KVM kernel: set HYALOS_KERNEL";
const IN_USE: &str = "refused: the record path is already in use";

fn refusal_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}

#[test]
fn core_s_04_5_e1_a_real_repository_without_a_kernel_is_refused_with_no_chain_link() {
    let (output, dir) = live_command("e1", "octo/real", None, false);
    assert!(!output.status.success(), "the run is refused");
    assert!(
        refusal_of(&output) == NEEDS_KERNEL,
        "the refusal names HYALOS_KERNEL"
    );
    assert!(output.stdout.is_empty(), "nothing is committed");
    assert!(
        !dir.join("ledger").exists(),
        "the ledger is not opened, so no chain link is written"
    );
    let left: Vec<_> = fs::read_dir(&dir).unwrap().collect();
    assert!(
        left.is_empty(),
        "no record, salt or pending file is written"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn core_s_04_5_e1_the_refusal_comes_before_the_record_path_is_checked() {
    let (output, dir) = live_command("e1-order", "octo/real", None, true);
    assert!(!output.status.success(), "the run is refused");
    assert!(
        refusal_of(&output) == NEEDS_KERNEL,
        "the backend is checked before the record path"
    );
    assert!(!dir.join("ledger").exists(), "the ledger is not opened");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn core_s_04_5_e2_stub_as_the_repository_runs_without_a_kernel() {
    // The record path in use stops the run at the next check, so passing the guard is shown
    // without writing to the public log. The whole stub flow on the process backend is
    // `declared_run` with `Mode::Record`, which the tests above run.
    let (output, dir) = live_command("e2", "stub", None, true);
    assert!(!output.status.success());
    assert!(
        refusal_of(&output) == IN_USE,
        "stub passes the backend check and reaches the next one"
    );
    assert!(!dir.join("ledger").exists(), "the ledger is not opened");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn core_s_04_5_a_configured_kernel_lets_a_real_repository_through() {
    // Any readable file makes the KVM backend; the run stops at the record path before it boots.
    let kernel = Path::new(env!("CARGO_MANIFEST_DIR")).join("../guest/digest.wasm");
    let (output, dir) = live_command("kvm", "octo/real", Some(&kernel), true);
    assert!(!output.status.success());
    assert!(
        refusal_of(&output) == IN_USE,
        "with a kernel configured the backend check passes"
    );
    assert!(!dir.join("ledger").exists(), "the ledger is not opened");
    let _ = fs::remove_dir_all(&dir);
}
