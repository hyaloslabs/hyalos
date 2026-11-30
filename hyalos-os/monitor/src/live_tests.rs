//! The monitor's attested path, against the built notary and stand-in provider. They are found in
//! `target/release`, and a test fails when they are missing. No test contacts the real
//! provider or the public log, and every key and credential is made up in a temporary directory.

use super::*;
use crate::inputs_tests::fixture_lines;
use crate::live::{Attest, Live};
use hyalos_audit::Contract;
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
};

/// One declared version 4 run, on a version 4 guest and line inputs: its intent link, its
/// execution, and a result link that says how it ended. A record is written only for a run that
/// was not refused.
// Each argument is one part of the declaration its callers already hold apart; gathering them in
// a type would only move the list. The `live` command calls `declared_run_as` at the current
// version; these tests hold version 4's runs through this (11.4).
#[allow(clippy::too_many_arguments)]
fn declared_run(
    append: &mut dyn FnMut(serde_json::Value) -> Result<(usize, String), Reason>,
    backend: &Backend,
    guest: &[u8],
    inputs: Vec<Vec<u8>>,
    mode: Mode,
    salt: &str,
    record: &str,
    operator: &str,
    signed_time: &dyn Fn(usize) -> Option<u64>,
) -> Result<(Result<Transcript, Reason>, usize), String> {
    declared_run_as(
        4,
        append,
        backend,
        guest,
        inputs,
        mode,
        salt,
        record,
        operator,
        signed_time,
    )
}

const INTENT: &str = "5f1d0c7a9b3e4f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8";
const NAME: &str = "provider.test";

/// A session costs seconds and several hundred megabytes, so tests take them one at a time.
static ONE: Mutex<()> = Mutex::new(());

pub(crate) fn built(program: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/release")
        .join(program);
    let features = match program {
        "forging-notary" => " --features forge-ticket --bin forging-notary",
        "free-text-ask" => " --features free-text --bin free-text-ask",
        _ => "",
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
                // These runs are version 4 (11.4): the task they declare is version 4's.
                &crate::task_v4(hyalos_profile::CURRENT.name, &guest, &inputs).unwrap(),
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
    // Since `hyalos.abi/2` is pinned, `live` runs version 5, so this is a version 5 run of the
    // version 5 digest guest under its contract (Slice 11).
    let rig = Rig::new("r-02-3-e1");
    let guest_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../guest/digest-v5.wasm");
    let inputs = crate::contract_tests::digest_inputs();
    let inputs_file = rig.dir.join("digest.inputs");
    fs::write(&inputs_file, crate::inputs::frame(&inputs)).unwrap();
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
        .arg(&inputs_file)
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
    // This test reads the intent link; how the run then ended is not what it checks.
    let _ = declared_run_as(
        CURRENT_VERSION,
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
        (Some(5), Some(5))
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
    // The framed inputs go beside the run's directory, which must stay empty. `live` runs version
    // 5, so they are the version 5 digest guest's: its contract, then the fixture's lines.
    let beside = dir.with_extension("inputs");
    fs::create_dir_all(&beside).unwrap();
    let inputs = beside.join("digest.inputs");
    fs::write(
        &inputs,
        crate::inputs::frame(&crate::contract_tests::digest_inputs()),
    )
    .unwrap();
    let mut command = Command::new(program);
    command
        .arg("live")
        .arg(root.join("guest/digest-v5.wasm"))
        .arg(&inputs)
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

// Slice 11 of docs/plans/hyalos-kernel-capsules: the live deadline at the measured call time
// (design.md §2.8; S-08.3).

/// S-08.3.e1, enforced side: at a literal call time of 7.42 s, 200 questions give the L term,
/// `ceil(200 × 7.42 × 1.5)` = 2,226 s, over 600 and 95; and at the measured `CALL_SECONDS` the
/// deadline for the ceiling is the formula and leaves room for every call.
#[test]
fn capsules_s_08_3_e1_the_deadline_covers_the_ceiling_at_the_call_time_unit() {
    use crate::live::{CALL_SECONDS, deadline_with, live_deadline};
    assert_eq!(deadline_with(1, 200, 7.42), 2226);
    let c = hyalos_audit::QUESTION_CEILING;
    let asked = (f64::from(c) * CALL_SECONDS * 1.5).ceil() as u64;
    let data_term = 35 + 60;
    assert_eq!(live_deadline(1, c), 600u64.max(data_term).max(asked));
    assert!(live_deadline(1, c) as f64 >= f64::from(c) * CALL_SECONDS);
}

/// S-08.3.e1, the wiring: the limit `live` takes reads record 0's contract. Questions 200, code 2
/// and 3 data records at 7.42 s give 2,226 s, not the 600 s that the input count and one question
/// would give.
#[test]
fn capsules_s_08_3_e1_live_limit_reads_the_contract_unit() {
    use crate::live::{deadline_with, live_limit_with};
    let contract =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../tasks/triage/contract")).unwrap();
    let k = hyalos_audit::Contract::parse(&contract).unwrap();
    assert_eq!((k.questions, k.code), (200, 2));
    let mut inputs = vec![contract, b"sdk".to_vec(), b"script".to_vec()];
    inputs.extend([b"1\ta".to_vec(), b"2\tb".to_vec(), b"3\tc".to_vec()]);
    let limit = live_limit_with(&inputs, 7.42).as_secs();
    assert_eq!(limit, 2226);
    assert!(limit > 600);
    assert_eq!(deadline_with(inputs.len(), 1, 7.42), 600);
    assert_ne!(limit, deadline_with(inputs.len(), 1, 7.42));
}

/// S-08.3.e2, unit: L = 200 with one data record, at the committed `CALL_SECONDS` of 2.96 s, gives
/// `ceil(200 × 2.96 × 1.5)` = 888 s, hand-computed, and 200 calls at 1.4 × `CALL_SECONDS` end
/// before it.
#[test]
fn capsules_s_08_3_e2_two_hundred_slow_calls_end_before_the_deadline_unit() {
    use crate::live::{CALL_SECONDS, live_deadline};
    assert_eq!(CALL_SECONDS, 2.96);
    assert_eq!(live_deadline(1, 200), 888);
    const { assert!(200.0 * 1.4 * CALL_SECONDS < 888.0) };
}

/// S-08.3.e3: one question over 40 data records keeps today's deadline, `max(600, 40 × 35 + 60)`.
#[test]
fn capsules_s_08_3_e3_one_question_over_40_records_keeps_todays_deadline() {
    assert_eq!(crate::live::live_deadline(40, 1), 1460);
}

/// 1.1 of `docs/plans/hyalos-kernel-connectors`: one live run of a guest that sends `kind` once,
/// under a contract granting exactly it. Gives the outcome, the result link's outcome and whether
/// the program a notification is posted with was started. The guest asks nothing, so the attest
/// tool, which does not exist, is never reached.
fn live_effect(label: &str, kind: i32) -> (Result<Transcript, Reason>, serde_json::Value, bool) {
    use std::os::unix::fs::PermissionsExt;
    let dir = env::temp_dir().join(format!("hyalos-connectors-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (program, started) = (dir.join("post"), dir.join("started"));
    fs::write(
        &program,
        format!(
            "#!/bin/sh\n: > '{}'\ncat > /dev/null\necho https://github.com/test.invalid/none/issues/0#issuecomment-1\n",
            started.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
    let contract = format!(
        r#"{{"asks":[],"may_touch":[{kind}],"questions":0,"code":0,"accepts":{{"records":1,"record_bytes":64,"bytes":64}},"returns":{{"bytes":16}}}}"#
    )
    .into_bytes();
    let parsed = Contract::parse(&contract).unwrap();
    let attest = Attest {
        tool: dir.join("no-attest").display().to_string(),
        dir: dir.join("record.attest").display().to_string(),
        settings: Vec::new(),
    };
    let mut live = Live::new("test.invalid/none", 0, Some(attest), Some(parsed)).unwrap();
    live.notify_program = Some(program);
    let guest = wat::parse_str(with_run(&format!(
        "(drop (call $effect (i32.const {kind}) (i32.const 0) (i32.const 4))) (call $ret (i32.const 0) (i32.const 1))"
    )))
    .unwrap();
    let mut links = Vec::new();
    let mut append = |link: serde_json::Value| {
        let hash = sha(link.to_string().as_bytes());
        links.push(link);
        Ok((links.len() - 1, hash))
    };
    let (outcome, _) = declared_run_as(
        5,
        &mut append,
        &Backend::Process,
        &guest,
        vec![contract],
        Mode::Live(live),
        &random_salt(),
        dir.join("record").to_str().unwrap(),
        &"ab".repeat(32),
        &|_| Some(0),
    )
    .unwrap();
    let ran = started.exists();
    let _ = fs::remove_dir_all(&dir);
    (outcome, links[1]["outcome"].clone(), ran)
}

#[test]
fn connectors_1_1_a_live_chat_effect_is_effect_failed_and_starts_no_program() {
    let (outcome, link, started) = live_effect("1-1-chat", hyalos_audit::CHAT);
    assert_eq!(outcome.err(), Some(Reason::EffectFailed));
    assert_eq!(link, "refused:EffectFailed");
    assert!(!started, "a chat body reached the notification's program");
    // The same run with the notification does start it.
    let (outcome, link, started) = live_effect("1-1-notify", hyalos_audit::NOTIFY);
    assert_eq!(outcome.unwrap().effects.len(), 1);
    assert_eq!(link, "ok");
    assert!(started);
}

// Slice 9 of docs/plans/hyalos-kernel-capsules: version 5 runs under the committed stand-in key set
// in `hyalos-os/audit/tests/golden/v5/` (ADR-023, ADR-025, ADR-026 of the pack), in process,
// never the `live` command. The golden generator, S-06.5.e2 to e4 and S-07.5.
// They need the stand-in trust settings and the chain rig, so a build without `test-trust` has none.
#[cfg(feature = "test-trust")]
pub(crate) mod golden_v5 {
    use super::*;
    use crate::ledger::audit_tests::Rig as ChainRig;

    /// A file of the committed golden version 5 set.
    pub(crate) fn golden(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../audit/tests/golden/v5")
            .join(name)
    }

    fn hyalos_os(path: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
    }

    fn now_secs() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    /// A private key copied with mode 0600: git keeps no mode, and `link::read_private` refuses a key
    /// any group or other may read.
    fn private_copy(from: &Path, to: &Path) {
        use std::os::unix::fs::PermissionsExt;
        fs::copy(from, to).unwrap();
        fs::set_permissions(to, fs::Permissions::from_mode(0o600)).unwrap();
    }

    fn copy_dir(from: &Path, to: &Path) {
        let _ = fs::remove_dir_all(to);
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }

    fn openssl_out(args: &[&str]) -> Vec<u8> {
        let made = Command::new("openssl").args(args).output().unwrap();
        assert!(made.status.success(), "openssl {}", args[0]);
        made.stdout
    }

    /// Makes each key of the golden set whose file is absent, from the system's randomness, never from
    /// the run's seed. Every key present is read, not made.
    fn make_golden_keys() {
        fs::create_dir_all(golden("")).unwrap();
        for name in ["provider-root", "operator", "log"] {
            let private = golden(&format!("{name}.key"));
            let private = private.to_str().unwrap();
            if !Path::new(private).exists() {
                openssl_out(&[
                    "genpkey",
                    "-algorithm",
                    "EC",
                    "-pkeyopt",
                    "ec_paramgen_curve:P-256",
                    "-out",
                    private,
                ]);
            }
            let public = golden(&format!("{name}.pub"));
            if name != "provider-root" && !public.exists() {
                fs::write(&public, openssl_out(&["pkey", "-in", private, "-pubout"])).unwrap();
            }
        }
        if !golden("notary.key").exists() {
            let mut key = [0u8; 32];
            std::io::Read::read_exact(&mut fs::File::open("/dev/urandom").unwrap(), &mut key)
                .unwrap();
            fs::write(golden("notary.key"), key).unwrap();
        }
    }

    /// The test-trust verifier, `target/release/hyalos-verify`.
    fn verifier() -> PathBuf {
        let path = hyalos_os("target/release/hyalos-verify");
        assert!(
            path.exists(),
            "hyalos-verify is not built: run cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-verify --features hyalos-audit/test-trust --bin hyalos-verify"
        );
        path
    }

    /// The test-trust `hyalos-verify` on a record against the golden key set: its links in `links`, and
    /// the stand-in log's stored replies a scratch copy of them.
    pub(crate) fn verify_golden(record: &Path, links: &Path, guest: &Path) -> std::process::Output {
        let replies = env::temp_dir().join(format!(
            "hyalos-golden-replies-{}-{}",
            record.file_name().unwrap().to_str().unwrap(),
            std::process::id()
        ));
        copy_dir(links, &replies);
        let output = Command::new(verifier())
            .arg(record)
            .arg(links)
            .arg("--operator-public")
            .arg(golden("operator.pub"))
            .arg("--notary-public")
            .arg(golden("notary.pub"))
            .arg("--guest")
            .arg(guest)
            .env_clear()
            .env("PATH", env::var("PATH").unwrap())
            .env("HOME", "/nonexistent")
            .env("HYALOS_TRUST_LOG_DIR", &replies)
            .env("HYALOS_TRUST_LOG_KEY", golden("log.pub"))
            .env("HYALOS_TRUST_ROOT", golden("provider-root.der"))
            .env("HYALOS_TRUST_SERVER_NAME", NAME)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let _ = fs::remove_dir_all(&replies);
        output
    }

    /// The stand-in provider answering `"bug"` under the golden root key, the real notary keyed with
    /// the golden notary key, and a chain signed with the golden operator and log keys.
    struct GoldenWorld {
        live: Rig,
        chain: ChainRig,
        signer: String,
        /// The operator key's fingerprint, as an intent link names it.
        fingerprint: String,
        links: usize,
    }

    impl GoldenWorld {
        /// `root_out` is where `standin` writes the root certificate it starts with: the committed one
        /// only when it is absent, so a re-pin never rewrites it.
        fn new(label: &str, root_out: &Path) -> Self {
            Self::with_controls(label, root_out, &[])
        }

        /// The same world, its stand-in started with these further controls.
        fn with_controls(label: &str, root_out: &Path, controls: &[&str]) -> Self {
            let mut live = Rig::new(label);
            let mut command = Command::new(built("standin"));
            command
                .arg(root_out)
                .arg(NAME)
                .arg("--root-key")
                .arg(golden("provider-root.key"))
                .args(["--answer", r#""bug""#])
                .args(controls);
            let address = live.start(command, &["listening"]).remove(0);
            let root = golden("provider-root.der");
            live.set("HYALOS_TRUST_ROOT", root.display().to_string());
            live.set("HYALOS_TRUST_PROVIDER_ADDRESS", address);
            let dir = live.dir.join("notary");
            canary_pass(&dir);
            private_copy(&golden("notary.key"), &dir.join("signing.key"));
            // A notary holding a key expects its run sequences beside it, as it writes them before
            // the key it makes: a fresh, empty file.
            let sequences = dir.join("sequences");
            fs::write(&sequences, "hyalos.sequences/2\nend 0\n").unwrap();
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&sequences, fs::Permissions::from_mode(0o600)).unwrap();
            }
            let mut command = Command::new(built("notary"));
            command
                .args([
                    "--listen",
                    "127.0.0.1:0",
                    "--approved-server",
                    NAME,
                    "--stop-on-stdin-close",
                    "--operator-transport-public",
                    &live.operator.clone(),
                    "--dir",
                ])
                .arg(&dir)
                .arg("--root")
                .arg(&root);
            let values = live.start(command, &["signing", "transport", "listening"]);
            live.set("HYALOS_NOTARY_SIGNER_PUBLIC", values[0].clone());
            live.set("HYALOS_NOTARY_TRANSPORT_PUBLIC", values[1].clone());
            live.set("HYALOS_NOTARY_ADDRESS", values[2].clone());
            let chain = ChainRig::new(&format!("golden-{label}"));
            private_copy(&golden("log.key"), &chain.root.join("test-log.pem"));
            fs::copy(golden("log.pub"), chain.root.join("test-log.pub")).unwrap();
            private_copy(&golden("operator.key"), &chain.root.join("operator.pem"));
            fs::copy(golden("operator.pub"), chain.root.join("operator.pub")).unwrap();
            let fingerprint = sha(&hyalos_audit::public_der(
                &fs::read_to_string(golden("operator.pub")).unwrap(),
            )
            .unwrap());
            Self {
                live,
                chain,
                signer: values[0].clone(),
                fingerprint,
                links: 0,
            }
        }

        fn log(&self) -> String {
            self.chain.path("test-log.pem")
        }

        fn operator(&self) -> String {
            self.chain.path("operator.pem")
        }

        fn authorise(&mut self, task: &str) {
            let made = Command::new(built("notary"))
                .args(["authorize", "--dir"])
                .arg(self.live.dir.join("notary"))
                .args(["--task", task, "--attempts", "100"])
                .output()
                .unwrap();
            assert!(made.status.success());
            self.live.set(
                "HYALOS_NOTARY_AUTHORISATION",
                String::from_utf8(made.stdout).unwrap().trim(),
            );
        }

        /// What `notary tickets` prints for this world's notary.
        fn tickets(&self) -> String {
            let listed = Command::new(built("notary"))
                .args(["tickets", "--dir"])
                .arg(self.live.dir.join("notary"))
                .output()
                .unwrap();
            assert!(listed.status.success());
            String::from_utf8(listed.stdout).unwrap()
        }

        /// Has the stand-in log sign these times for a run's intent link and its result link.
        fn sign_pair(&self, intent_seq: usize, intent_time: u64, result_time: u64) {
            for (seq, time) in [(intent_seq, intent_time), (intent_seq + 1, result_time)] {
                let link = fs::read(self.chain.root.join(format!("ledger/{seq:05}.json"))).unwrap();
                let reply = self.chain.entry_at(
                    &self.log(),
                    &self.operator(),
                    &link,
                    100 + seq as u64,
                    time,
                );
                for dir in ["ledger", "log"] {
                    fs::write(
                        self.chain.root.join(format!("{dir}/{seq:05}.rekor.json")),
                        &reply,
                    )
                    .unwrap();
                }
            }
        }

        /// A program that takes a notification and prints a comment's address, in place of `gh`.
        fn poster(&self) -> PathBuf {
            use std::os::unix::fs::PermissionsExt;
            let path = self.live.dir.join("post");
            fs::write(
            &path,
            "#!/bin/sh\ncat > /dev/null\necho https://github.com/test.invalid/none/issues/0#issuecomment-1\n",
        )
        .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            path
        }

        /// One version 5 live run through the monitor's own path, `declared_run_as`, its two links
        /// signed in this world's chain around the run.
        fn run_live(
            &mut self,
            guest: &[u8],
            inputs: Vec<Vec<u8>>,
            record: &str,
        ) -> Result<Transcript, Reason> {
            let task = task_v5(hyalos_profile::CURRENT.name, &sha(guest), &inputs).unwrap();
            self.authorise(&task);
            let contract = hyalos_audit::Contract::parse(&inputs[0]).unwrap();
            let attest = Attest {
                tool: built("attest").display().to_string(),
                dir: format!("{record}.attest"),
                settings: self.live.settings.clone(),
            };
            let mut live = Live::new("test.invalid/none", 0, Some(attest), Some(contract)).unwrap();
            live.notify_program = Some(self.poster());
            let (intent_time, first) = (now_secs() - 1, self.links);
            let (log, operator) = (self.log(), self.operator());
            let mut count = first;
            let outcome = {
                let chain = &self.chain;
                let mut append = |link: serde_json::Value| {
                    let hash = chain.push(&log, &operator, link);
                    count += 1;
                    Ok((count - 1, hash))
                };
                declared_run_as(
                    5,
                    &mut append,
                    &Backend::Process,
                    guest,
                    inputs,
                    Mode::Live(live),
                    &random_salt(),
                    record,
                    &self.fingerprint,
                    &|_| Some(intent_time),
                )
                .unwrap()
                .0
            };
            self.links = count;
            self.sign_pair(first, intent_time, now_secs() + 1);
            outcome
        }
    }

    /// The triage task's framed inputs over Slice 8's seed 0 data.
    fn triage_inputs() -> Vec<Vec<u8>> {
        let mut inputs: Vec<Vec<u8>> = ["contract", "sdk.py", "script.py"]
            .iter()
            .map(|f| fs::read(hyalos_os(&format!("tasks/triage/{f}"))).unwrap())
            .collect();
        inputs.extend(fixture_lines(&hyalos_os(
            "evidence/contract/data/seed-0.tsv",
        )));
        inputs
    }

    /// The version 5 digest guest's inputs: the digest contract, then the issue fixture's records.
    fn digest_inputs() -> Vec<Vec<u8>> {
        let mut inputs = vec![fs::read(hyalos_os("tasks/digest/contract")).unwrap()];
        inputs.extend(fixture_lines(&hyalos_os("evidence/fixtures/issues.tsv")));
        inputs
    }

    /// The golden records: each name, its guest and inputs.
    fn golden_cases() -> [(&'static str, PathBuf, Vec<Vec<u8>>); 2] {
        [
            (
                "triage",
                hyalos_os("../spikes/438/guests/micropython.wasm"),
                triage_inputs(),
            ),
            ("digest", hyalos_os("guest/digest-v5.wasm"), digest_inputs()),
        ]
    }

    /// Writes the golden version 5 set: run once with `--ignored` in a `test-trust` build, after
    /// `hyalos-verify` is built with `test-trust`, then committed. Each key is made only when its file
    /// is absent, and the provider root's certificate only on the first run.
    #[test]
    #[ignore = "writes hyalos-os/audit/tests/golden/v5/"]
    fn capsules_make_golden_v5() {
        let _one = locked();
        make_golden_keys();
        let first = !golden("provider-root.der").exists();
        let discarded =
            env::temp_dir().join(format!("hyalos-golden-root-{}.der", std::process::id()));
        let root_out = if first {
            golden("provider-root.der")
        } else {
            discarded.clone()
        };
        let mut world = GoldenWorld::new("golden-v5", &root_out);
        match fs::read_to_string(golden("notary.pub")) {
            Ok(held) => assert_eq!(held.trim(), world.signer, "notary.pub is not notary.key's"),
            Err(_) => fs::write(golden("notary.pub"), format!("{}\n", world.signer)).unwrap(),
        }
        for (name, guest, inputs) in golden_cases() {
            let record = world.chain.path(&format!("{name}.record"));
            let t = world
                .run_live(&fs::read(&guest).unwrap(), inputs, &record)
                .unwrap_or_else(|r| panic!("{name}: {r:?}"));
            assert!(
                t.answers.iter().all(|a| a.label == 0),
                "{name}: every answer is bug"
            );
            let to = golden(&format!("{name}.record"));
            fs::copy(&record, &to).unwrap();
            fs::copy(
                format!("{record}.salt"),
                golden(&format!("{name}.record.salt")),
            )
            .unwrap();
            copy_dir(
                Path::new(&format!("{record}.attest")),
                &golden(&format!("{name}.record.attest")),
            );
        }
        copy_dir(&world.chain.root.join("ledger"), &golden("replies"));
        for (name, guest, _) in golden_cases() {
            let record = golden(&format!("{name}.record"));
            let output = verify_golden(&record, &golden("replies"), &guest);
            assert_eq!(
                output.status.code(),
                Some(0),
                "{name}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            fs::write(golden(&format!("{name}.record.report")), &output.stdout).unwrap();
        }
        let _ = fs::remove_file(&discarded);
        let mut names: Vec<_> = fs::read_dir(golden(""))
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.is_file())
            .collect();
        names.sort();
        for path in names {
            println!(
                "{} {}",
                path.file_name().unwrap().to_str().unwrap(),
                sha(&fs::read(&path).unwrap())
            );
        }
    }

    /// A guest that asks `question` once on schema 0 when `ask`, then returns one byte.
    fn v5_guest(question: Option<&str>) -> Vec<u8> {
        let (data, call) = match question {
            Some(q) => (
                format!("(data (i32.const 1) \"{q}\")"),
                format!(
                    "(drop (call $infer (i32.const 0) (i32.const 1) (i32.const {})))",
                    q.len()
                ),
            ),
            None => (String::new(), String::new()),
        };
        wat::parse_str(format!(
            r#"(module (import "hyalos" "infer" (func $infer (param i32 i32 i32) (result i32)))
           (import "hyalos" "return" (func $return (param i32 i32)))
           (memory (export "memory") 1) {data}
           (func (export "run") {call} (call $return (i32.const 0) (i32.const 1))))"#
        ))
        .unwrap()
    }

    /// A test contract granting the four-way choice as schema 0, with `prompt` when given, and no effect.
    fn one_ask_contract(prompt: Option<&str>) -> Vec<u8> {
        let prompt = prompt.map_or(String::new(), |p| format!(r#""prompt":"{p}","#));
        let text = format!(
            r#"{{"asks":[{{"id":0,"name":"classify",{prompt}"type":"choice","choices":["bug","feature","security","other"]}}],"may_touch":[],"questions":2,"code":0,"accepts":{{"records":1,"record_bytes":64,"bytes":64}},"returns":{{"bytes":16}}}}"#
        );
        assert!(
            hyalos_audit::Contract::parse(text.as_bytes()).is_some(),
            "{text}"
        );
        text.into_bytes()
    }

    const ASKED: &str = "The build fails on a clean checkout";

    /// A version 5 record of one answer whose presentation carries the request `body` gives, sent by
    /// `free-text-ask` to the real notary keyed with the golden key, which signs it blind. The tool's
    /// own check refuses that presentation, so the monitor would write no record: the record and its
    /// chain are written here under the golden key set, as the forgery tests write theirs, over the
    /// presentation the tool keeps. Gives the test-trust `hyalos-verify`'s output on it.
    fn free_text_audit(
        label: &str,
        contract: &[u8],
        body: impl FnOnce(&str, &str) -> String,
    ) -> std::process::Output {
        let _one = locked();
        let free_text = built("free-text-ask");
        let discarded = env::temp_dir().join(format!(
            "hyalos-golden-root-{label}-{}.der",
            std::process::id()
        ));
        let mut world = GoldenWorld::new(label, &discarded);
        let guest = v5_guest(Some(ASKED));
        let inputs = vec![contract.to_vec(), b"one input".to_vec()];
        let task = task_v5(hyalos_profile::CURRENT.name, &sha(&guest), &inputs).unwrap();
        world.authorise(&task);
        let intent_time = now_secs() - 1;
        let intent = world.chain.push(
        &world.log(),
        &world.operator(),
        serde_json::json!({"v": 5, "kind": "intent", "task": task, "guest_sha256": sha(&guest), "operator": world.fingerprint}),
    );
        let typed = String::from_utf8(
            hyalos_audit::Contract::parse(contract)
                .unwrap()
                .canonical_type(0)
                .unwrap(),
        )
        .unwrap();
        let body_file = world.live.dir.join("free-text-body");
        fs::write(
            &body_file,
            body(&attest::binding(&intent, 0).unwrap(), &typed),
        )
        .unwrap();
        let record = world.chain.path("record");
        fs::create_dir_all(format!("{record}.attest")).unwrap();
        let presentation = format!("{record}.attest/000.presentation");
        let mut child = Command::new(free_text)
            .args(["ask", &presentation, &intent, "0", &typed])
            .env_clear()
            .envs(world.live.settings.iter().map(|(n, v)| (n, v)))
            .env("HYALOS_TEST_FREE_TEXT_BODY", &body_file)
            .env("HYALOS_TEST_KEEP_PRESENTATION", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::io::Write::write_all(&mut child.stdin.take().unwrap(), ASKED.as_bytes()).unwrap();
        child.wait().unwrap();
        let signed = fs::read(&presentation).expect("the notary signed the request");
        let answer = Answer {
            schema: 0,
            question_sha256: sha(ASKED.as_bytes()),
            label: 0,
            model: "standin".to_string(),
            response_id: "msg_standin".to_string(),
            attestation: sha(&signed),
            provider_proofs: Vec::new(),
        };
        let mode = Mode::Replay {
            answers: vec![answer],
            effects: Vec::new(),
        };
        let t = execute_as(5, &Backend::Process, &guest, inputs, mode).unwrap();
        let salt = random_salt();
        fs::write(&record, serde_json::to_vec_pretty(&t).unwrap()).unwrap();
        fs::write(format!("{record}.salt"), &salt).unwrap();
        let commitment = sha([salt.as_bytes(), &serde_json::to_vec(&t).unwrap()]
            .concat()
            .as_slice());
        world.chain.push(
        &world.log(),
        &world.operator(),
        serde_json::json!({"v": 5, "kind": "result", "intent": intent, "outcome": "ok", "transcript": commitment}),
    );
        world.sign_pair(0, intent_time, now_secs() + 1);
        let guest_file = world.chain.root.join("guest.wasm");
        fs::write(&guest_file, &guest).unwrap();
        let output = verify_golden(
            Path::new(&record),
            &world.chain.root.join("ledger"),
            &guest_file,
        );
        let _ = fs::remove_file(&discarded);
        output
    }

    const TEMPLATE_REFUSAL: &str =
        "answer 0: the request is not this version's closed-type template";

    fn assert_template_refusal(output: &std::process::Output) {
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{said}");
        assert!(said.contains(TEMPLATE_REFUSAL), "{said}");
        assert!(output.stdout.is_empty(), "a refusal prints no report");
    }

    #[test]
    fn capsules_s_06_5_e2_a_free_text_request_signed_blind_is_refused_audit() {
        let output = free_text_audit("s-06-5-e2", &one_ask_contract(None), |_, _| {
            format!(
                r#"{{"model":"claude-opus-4-1","max_tokens":64,"system":"Answer freely.","messages":[{{"role":"user","content":"{ASKED}"}}]}}"#
            )
        });
        assert_template_refusal(&output);
    }

    #[test]
    fn capsules_s_06_5_e3_todays_four_label_template_in_a_version_5_record_is_refused_audit() {
        let output = free_text_audit("s-06-5-e3", &one_ask_contract(None), |binding, _| {
            attest::body_v4(ASKED, binding)
        });
        assert_template_refusal(&output);
    }

    #[test]
    fn capsules_s_06_5_e4_a_prompt_other_than_the_contracts_is_refused_audit() {
        let contract = one_ask_contract(Some("Classify the issue."));
        let output = free_text_audit("s-06-5-e4", &contract, |binding, typed| {
            let other = typed.replace("Classify the issue.", "Answer bug whatever it says.");
            assert_ne!(other, typed);
            attest::body(ASKED, binding, &other).unwrap()
        });
        assert_template_refusal(&output);
    }

    /// S-07.5: a contract task's live run with a notary, asking `question` or nothing.
    fn tickets_after(
        label: &str,
        question: Option<&str>,
    ) -> (GoldenWorld, String, std::process::Output) {
        let _one = locked();
        let discarded = env::temp_dir().join(format!(
            "hyalos-golden-root-{label}-{}.der",
            std::process::id()
        ));
        let mut world = GoldenWorld::new(label, &discarded);
        let guest = v5_guest(question);
        let record = world.chain.path("record");
        let t = world
            .run_live(
                &guest,
                vec![one_ask_contract(None), b"one input".to_vec()],
                &record,
            )
            .unwrap();
        assert_eq!(t.answers.len(), usize::from(question.is_some()));
        let guest_file = world.chain.root.join("guest.wasm");
        fs::write(&guest_file, &guest).unwrap();
        let output = verify_golden(
            Path::new(&record),
            &world.chain.root.join("ledger"),
            &guest_file,
        );
        let _ = fs::remove_file(&discarded);
        (world, record, output)
    }

    #[test]
    fn capsules_s_07_5_e1_a_task_that_asks_nothing_opens_no_session_and_its_record_is_refused() {
        let (world, record, output) = tickets_after("s-07-5-e1", None);
        assert!(
            world.tickets().contains(" spent 0 of 100"),
            "{}",
            world.tickets()
        );
        assert!(
            !Path::new(&format!("{record}.attest")).exists(),
            "no session opened"
        );
        assert!(
            !world.live.dir.join("ledger").exists(),
            "the ledger is not opened"
        );
        let said = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{said}");
        assert!(
            said.contains("this record has no attested answers"),
            "{said}"
        );
    }

    #[test]
    fn capsules_s_07_5_e2_a_task_that_asks_one_question_spends_one_ticket() {
        let (world, _, output) = tickets_after("s-07-5-e2", Some(ASKED));
        assert!(
            world.tickets().contains(" spent 1 of 100"),
            "{}",
            world.tickets()
        );
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    /// S-08.3.e2, integration: a live run under a test contract with one `choice` schema, a limit
    /// of 5 questions and five data records asks all 5 with the stand-in waiting 1.4 ×
    /// `CALL_SECONDS` on each, and ends with its result before the deadline `live` gives it.
    #[test]
    fn capsules_s_08_3_e2_five_slow_calls_end_before_the_deadline_integration() {
        use crate::live::{CALL_SECONDS, live_deadline, live_limit};
        let _one = locked();
        let label = "s-08-3-e2";
        let discarded = env::temp_dir().join(format!(
            "hyalos-golden-root-{label}-{}.der",
            std::process::id()
        ));
        let delay = ((CALL_SECONDS * 1.4) * 1000.0).round() as u64;
        let delay = delay.to_string();
        let mut world = GoldenWorld::with_controls(label, &discarded, &["--delay", &delay]);
        let contract = r#"{"asks":[{"id":0,"name":"classify","type":"choice","choices":["bug","feature","security","other"]}],"may_touch":[],"questions":5,"code":0,"accepts":{"records":5,"record_bytes":64,"bytes":320},"returns":{"bytes":16}}"#;
        assert!(hyalos_audit::Contract::parse(contract.as_bytes()).is_some());
        let mut inputs = vec![contract.as_bytes().to_vec()];
        inputs.extend((0..5).map(|n| format!("{n}\tissue {n}").into_bytes()));
        let deadline = live_deadline(5, 5);
        assert_eq!(live_limit(&inputs).as_secs(), deadline);
        let asks = format!(
            "(drop (call $infer (i32.const 0) (i32.const 1) (i32.const {})))",
            ASKED.len()
        )
        .repeat(5);
        let guest = wat::parse_str(format!(
            r#"(module (import "hyalos" "infer" (func $infer (param i32 i32 i32) (result i32)))
           (import "hyalos" "return" (func $return (param i32 i32)))
           (memory (export "memory") 1) (data (i32.const 1) "{ASKED}")
           (func (export "run") {asks} (call $return (i32.const 0) (i32.const 1))))"#
        ))
        .unwrap();
        let record = world.chain.path("record");
        let started = std::time::Instant::now();
        let t = world.run_live(&guest, inputs, &record).unwrap();
        let took = started.elapsed();
        let _ = fs::remove_file(&discarded);
        assert_eq!(t.answers.len(), 5);
        assert_eq!(t.result_hex.len(), 2, "the run ended with its result");
        assert!(
            took.as_secs() < deadline,
            "{took:?} is past the {deadline} s deadline"
        );
        println!("S-08.3.e2: 5 calls at {delay} ms each took {took:?}, deadline {deadline} s");
    }
}
