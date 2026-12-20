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
    append: &mut dyn FnMut(serde_json::Value) -> Result<(usize, Vec<u8>), Reason>,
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

/// The task `Rig::notary` authorises: version 4's, of the digest guest over the issue fixture, as
/// these runs declare (11.4).
fn authorised_task() -> String {
    let guest =
        sha(&fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../guest/digest.wasm")).unwrap());
    let inputs = fixture_lines(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../evidence/fixtures/issues.tsv"),
    );
    crate::task_v4(hyalos_profile::CURRENT.name, &guest, &inputs).unwrap()
}

/// An intent link naming `task`, for a call made outside a declared run: the notary serves a run
/// only on its intent link, and holds the task it names to the authorisation's (ADR-0152).
fn intent_naming(task: &str) -> Vec<u8> {
    serde_json::json!({"v": 4, "kind": "intent", "task": task, "guest_sha256": "ab".repeat(32),
                       "operator": "ab".repeat(32)})
    .to_string()
    .into_bytes()
}

/// A session costs seconds and several hundred megabytes, so tests take them one at a time.
static ONE: Mutex<()> = Mutex::new(());

pub(crate) fn built(program: &str) -> PathBuf {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/release")
        .join(program);
    // The package each program is built from (ADR-0153).
    let package = match program {
        "notary" | "canary" => "hyalos-notary --bins",
        "standin" => "hyalos-testkit --bin standin",
        "forging-notary" => "hyalos-testkit --features forge-ticket --bin forging-notary",
        "free-text-ask" => "hyalos-testkit --features free-text --bin free-text-ask",
        _ => "attest --bins",
    };
    assert!(
        path.exists(),
        "{program} is not built: run cargo build --release --manifest-path hyalos-os/Cargo.toml -p {package}"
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
        let made = Command::new(built("notary"))
            .args(["authorize", "--dir"])
            .arg(self.dir.join("notary"))
            .args(["--task", &authorised_task(), "--attempts", "100"])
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
        let mode = Mode::Live(Live::new(attest, None, None));
        let mut links = Vec::new();
        let mut append = |link: serde_json::Value| {
            let bytes = link.to_string().into_bytes();
            links.push(link);
            Ok((links.len() - 1, bytes))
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
    let mut live = Live::new(Some(attest), None, None);
    live.bind(&intent_naming(&authorised_task()), Some(0));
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
    let mut live = Live::new(Some(attest), Some(contract), None);
    live.bind(&intent_naming(&authorised_task()), Some(0));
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
    let mode = Mode::Live(Live::new(None, None, None));
    let mut links = Vec::new();
    let mut append = |link: serde_json::Value| {
        let bytes = link.to_string().into_bytes();
        links.push(link);
        Ok((links.len() - 1, bytes))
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
        Some(script(&rig, "cat >/dev/null; echo provider; exit 1")),
        None,
        None,
    );
    let signed = now();
    live.bind(INTENT.as_bytes(), Some(signed));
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
        let mut live = Live::new(Some(script(&rig, &body)), None, None);
        live.bind(INTENT.as_bytes(), signed);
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
        let bytes = link.to_string().into_bytes();
        links.push(link);
        Ok((links.len() - 1, bytes))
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
    // Line 1 is the identity, as before; line 2 the guest's hash (ADR-0138); then the three facts
    // the engine admits on (Slice 1 of docs/plans/hyalos-kernel-engine).
    let printed = String::from_utf8(printed.stdout).unwrap();
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines.len(), 5);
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
    let tool = rig.dir.join("says-one-word");
    crate::bindings_tests::write_program(
        &tool,
        format!("#!/bin/sh\ncat > /dev/null\nprintf '%s\\n' '{word}'\nexit 1\n").as_bytes(),
        0o700,
    );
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

/// The built monitor's `live` command on the committed guest and fixture inputs, with `form` (a
/// kind, `none`, or `stub` and a seed) after the record, from a fresh directory with an empty
/// environment. No home is given, so a run that got past the checks this tests would stop before
/// the ledger opens and never reach the public log.
fn live_command(
    label: &str,
    form: &[&str],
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
        .args(form)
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
    let (output, dir) = live_command("e1", &["0"], None, false);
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
    let (output, dir) = live_command("e1-order", &["0"], None, true);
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
    let (output, dir) = live_command("e2", &["stub", "1"], None, true);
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
    let (output, dir) = live_command("kvm", &["0"], Some(&kernel), true);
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

// Slices 1 and 7 of docs/plans/hyalos-kernel-connectors: the effect through its kind's tool, its
// credential handed over on descriptor 3 (design §2.1 to §2.5). Each run here is on the process
// backend, or is refused before the runner check with `HYALOS_KERNEL` naming a readable stand-in, so
// none needs KVM, except S-01.9.e1's, which ends `_kvm` and takes its backend from `kvm_backend`.

use crate::bindings::EffectTool;
use crate::bindings_tests::{Bound, TOKEN, UNUSABLE, credential_unusable, granting, write_mode};

/// The receipt kind `0`'s stand-in answers for `owner/repo#7`.
const RECEIPT: &str = "https://github.com/owner/repo/issues/7#issuecomment-1";
/// A distinctive part of the made-up token, searched for besides the whole.
const TOKEN_PART: &str = "madeUpToken";

/// A guest that sends `body` once as `kind`, then returns one byte.
fn sending(kind: i32, body: &[u8]) -> Vec<u8> {
    let data: String = body.iter().map(|b| format!("\\{b:02x}")).collect();
    wat::parse_str(format!(
        r#"(module {IMPORTS} (memory (export "memory") 1) (data (i32.const 16) "{data}")
           (func (export "run") (drop (call $effect (i32.const {kind}) (i32.const 16) (i32.const {len})))
           (call $ret (i32.const 0) (i32.const 1))))"#,
        len = body.len()
    ))
    .unwrap()
}

/// One version 5 live run on the process backend of a guest that sends `body` once as `kind`,
/// under a contract granting `kinds`, with `tool` prepared. The guest asks nothing, so the attest
/// tool, which does not exist, is never started. Gives the outcome, the two links and whether the
/// record was written.
fn effect_run(
    bound: &Bound,
    kinds: &str,
    kind: i32,
    body: &[u8],
    tool: Option<EffectTool>,
) -> (Result<Transcript, Reason>, Vec<serde_json::Value>, bool) {
    let contract = granting(kinds);
    let attest = Attest {
        tool: bound.dir.join("no-attest").display().to_string(),
        dir: bound.seen("record.attest").display().to_string(),
        settings: Vec::new(),
    };
    let live = Live::new(Some(attest), Contract::parse(&contract), tool);
    let record = bound.seen("record");
    let _ = fs::remove_file(&record);
    let mut links = Vec::new();
    let mut append = |link: serde_json::Value| {
        let bytes = link.to_string().into_bytes();
        links.push(link);
        Ok((links.len() - 1, bytes))
    };
    let (outcome, _) = declared_run_as(
        5,
        &mut append,
        &Backend::Process,
        &sending(kind, body),
        vec![contract],
        Mode::Live(live),
        &random_salt(),
        record.to_str().unwrap(),
        &"ab".repeat(32),
        &|_| Some(0),
    )
    .unwrap();
    (outcome, links, record.exists())
}

/// The same run of kind `0`, bound to `owner/repo#7`, its stand-in answering `receipt`, through the
/// bindings preflight.
fn github_run(
    bound: &Bound,
    receipt: &str,
    body: &[u8],
) -> (Result<Transcript, Reason>, Vec<serde_json::Value>, bool) {
    bound.bind_github();
    bound.github_tool(receipt);
    let tool = bound.prepare("[0]").unwrap();
    assert!(tool.is_some());
    effect_run(bound, "[0]", hyalos_audit::NOTIFY, body, tool)
}

/// The built monitor, copied into `bound`'s tool directory so that its own directory is the one
/// its tools are taken from, run as `live` from `bound`'s run directory on the digest guest and
/// framed inputs whose contract grants `kinds`, with `form` after the record. Its environment holds
/// `HOME`, `HYALOS_KERNEL`, `HYALOS_TEST_NO_CONFINEMENT` and `vars` only, a variable given empty
/// being left out. The kernel is a readable stand-in, so a real run reaches the effect's preflight
/// on a host without KVM; and in a `test-switches` build a runner check, which no run here should
/// reach, fails its confinement, so a run that got past its refusal would still stop there, before
/// any link.
fn bound_live(
    bound: &Bound,
    kinds: &str,
    form: &[&str],
    vars: &[(&str, &str)],
) -> std::process::Output {
    use std::os::unix::fs::PermissionsExt;
    let monitor = bound.tools().join("task-kernel");
    if !monitor.exists() {
        let built = env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("task-kernel");
        assert!(built.exists(), "the monitor is not built");
        fs::copy(&built, &monitor).unwrap();
        fs::set_permissions(&monitor, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let inputs = bound.dir.join("inputs");
    fs::write(&inputs, crate::inputs::frame(&[granting(kinds)])).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut command = Command::new(&monitor);
    command
        .arg("live")
        .arg(root.join("guest/digest-v5.wasm"))
        .arg(&inputs)
        .arg(bound.dir.join("run/record.json"))
        .args(form)
        .current_dir(bound.dir.join("run"))
        .env_clear()
        .env("HOME", bound.home())
        .env("HYALOS_KERNEL", root.join("guest/digest.wasm"))
        .env("HYALOS_TEST_NO_CONFINEMENT", "landlock")
        .stdin(Stdio::null());
    for (name, value) in vars {
        if value.is_empty() {
            command.env_remove(name);
        } else {
            command.env(name, value);
        }
    }
    output_retrying(&mut command)
}

/// Runs `command` to its end. A program the test has just copied or written can be busy for a
/// moment (`ETXTBSY`): another test's child, forked but not yet past `exec`, still holds the
/// descriptor that wrote it. So a start refused as busy is tried again, briefly.
pub(crate) fn output_retrying(command: &mut Command) -> std::process::Output {
    for _ in 0..100 {
        match command.output() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
            other => return other.unwrap(),
        }
    }
    panic!("the copied program stayed busy");
}

/// The run directory is empty: no chain link, record, salt or pending file was written.
fn nothing_written(bound: &Bound) {
    let left = fs::read_dir(bound.dir.join("run")).unwrap().count();
    assert_eq!(left, 0, "the refused run wrote into its directory");
}

/// Neither output of the built monitor holds any of `secret`.
fn silent_about(output: &std::process::Output, secrets: &[&str]) {
    for secret in secrets {
        assert!(!String::from_utf8_lossy(&output.stdout).contains(secret));
        assert!(!String::from_utf8_lossy(&output.stderr).contains(secret));
    }
}

/// 1.1, moved to `Live::effect` by 7.8: a chat effect with no kind `1` tool prepared ends
/// `EffectFailed` and starts no program, even with kind `0`'s tool prepared; the same run of kind
/// `0` with its tool prepared starts it.
#[test]
fn connectors_1_1_a_live_chat_effect_is_effect_failed_and_starts_no_program() {
    let bound = Bound::new("1-1");
    bound.bind_github();
    bound.github_tool(RECEIPT);
    let (outcome, links, _) = effect_run(&bound, "[1]", hyalos_audit::CHAT, b"body", None);
    assert_eq!(outcome.err(), Some(Reason::EffectFailed));
    assert_eq!(links[1]["outcome"], "refused:EffectFailed");
    let tool = bound.prepare("[0]").unwrap();
    let (outcome, _, _) = effect_run(&bound, "[1]", hyalos_audit::CHAT, b"body", tool);
    assert_eq!(outcome.err(), Some(Reason::EffectFailed));
    assert_eq!(
        bound.read_seen("started"),
        "",
        "a chat body reached a program"
    );
    let tool = bound.prepare("[0]").unwrap();
    let (outcome, links, _) = effect_run(&bound, "[0]", hyalos_audit::NOTIFY, b"body", tool);
    assert_eq!(outcome.unwrap().effects.len(), 1);
    assert_eq!(links[1]["outcome"], "ok");
    assert_eq!(bound.read_seen("started"), "started\n");
}

/// S-01.1.e1: the token reaches the tool on its descriptor 3, whole, and its arguments, its
/// environment and its standard input hold no byte of it. The environment is cleared.
#[test]
fn connectors_s_01_1_e1_monitor_the_token_reaches_the_tool_on_descriptor_3_only() {
    let bound = Bound::new("s-01-1-e1");
    let (outcome, _, written) = github_run(&bound, RECEIPT, b"3 security");
    assert_eq!(outcome.unwrap().effects[0].receipt, RECEIPT);
    assert!(written);
    assert_eq!(bound.read_seen("fd3"), format!("{TOKEN}\n"));
    for name in ["args", "env", "stdin"] {
        let seen = bound.read_seen(name);
        assert!(
            !seen.contains(TOKEN) && !seen.contains(TOKEN_PART),
            "the token is in the tool's {name}"
        );
    }
    let env = bound.read_seen("env");
    assert!(
        !env.lines()
            .any(|line| line.starts_with("HOME=") || line.starts_with("HYALOS_")),
        "the tool's environment was not cleared"
    );
}

/// S-01.2, the first proof (design §2.16 B4): the stand-in reads its descriptor 3's offset before
/// it reads the descriptor, and fails unless it is `0`. A `dup2`'d descriptor shares its offset with
/// the monitor's, so a read by the monitor would show. The second proof is in `bindings_tests.rs`.
#[test]
fn connectors_s_01_2_monitor_the_descriptor_is_unread_when_the_tool_gets_it() {
    let bound = Bound::new("s-01-2");
    let (outcome, _, _) = github_run(&bound, RECEIPT, b"body");
    assert_eq!(bound.read_seen("pos"), "0\n");
    assert!(outcome.is_ok(), "the stand-in found its descriptor read");
    assert_eq!(bound.read_seen("fd3"), format!("{TOKEN}\n"));
}

/// S-01.3.e1: a failing tool ends the run `EffectFailed`, and no link, no record, no reason and no
/// output of the built monitor's refusals holds a byte of the token.
#[test]
fn connectors_s_01_3_e1_monitor_a_failing_tool_leaves_no_byte_of_the_token() {
    let bound = Bound::new("s-01-3-e1");
    bound.bind_github();
    bound.tool(
        "hyalos-effect-github",
        "cat <&3 > /dev/null; cat > /dev/null; exit 1",
    );
    let tool = bound.prepare("[0]").unwrap();
    let (outcome, links, written) = effect_run(&bound, "[0]", 0, b"3 security", tool);
    assert_eq!(outcome.err(), Some(Reason::EffectFailed));
    assert!(!written, "a refused run wrote a record");
    assert_eq!(links.len(), 2);
    for link in &links {
        let text = link.to_string();
        assert!(!text.contains(TOKEN) && !text.contains(TOKEN_PART));
    }
    // The built monitor's refusal of a token file open to others prints none of it.
    let token = bound.config().join("github.token");
    write_mode(&token, format!("{TOKEN}\n").as_bytes(), 0o644);
    let output = bound_live(&bound, "[0]", &["0"], &[]);
    assert_eq!(
        refusal_of(&output),
        format!("refused: {}", credential_unusable(0))
    );
    silent_about(&output, &[TOKEN, TOKEN_PART]);
    nothing_written(&bound);
}

/// S-01.4: a contract granting two kinds is refused before the guest loads, on a real run whatever
/// kind is expected and on a stub run. `[0,1]` is still a contract (ADR-003).
#[test]
fn connectors_s_01_4_monitor_a_contract_granting_two_kinds_is_refused() {
    let bound = Bound::new("s-01-4");
    bound.bind_github();
    bound.github_tool(RECEIPT);
    assert!(Contract::parse(&granting("[0,1]")).is_some());
    for form in [&["0"][..], &["1"], &["none"], &["stub", "1"]] {
        let output = bound_live(&bound, "[0,1]", form, &[]);
        assert_eq!(
            refusal_of(&output),
            "refused: a live run may grant at most one effect kind",
            "{form:?}"
        );
        nothing_written(&bound);
    }
    assert_eq!(bound.read_seen("started"), "");
}

/// S-01.5.e1: kind `0`'s binding names a credential file that does not exist. The run is refused
/// before the guest loads and before any link, naming kind `0` only.
#[test]
fn connectors_s_01_5_e1_monitor_a_missing_credential_file_is_refused_before_any_link() {
    let bound = Bound::new("s-01-5-e1");
    bound.github_tool(RECEIPT);
    let missing = bound.config().join("missing.token");
    bound.bind(&format!("0 owner/repo#7 {}\n", missing.display()));
    let output = bound_live(&bound, "[0]", &["0"], &[]);
    assert_eq!(
        refusal_of(&output),
        format!("refused: {}", credential_unusable(0))
    );
    assert!(output.stdout.is_empty());
    silent_about(&output, &["missing.token"]);
    nothing_written(&bound);
    assert_eq!(bound.read_seen("started"), "");
}

/// S-01.8.e1, through the `live` command: kind `1`'s credential file of mode `0644` is refused
/// before the guest loads, naming kind `1` and none of the file's bytes.
#[test]
fn connectors_s_01_8_e1_monitor_kind_1s_credential_open_to_others_is_refused() {
    let bound = Bound::new("s-01-8-e1-live");
    let webhook = "https://discord.com/api/webhooks/123/madeUpWebhook";
    let path = bound.credential("discord.webhook", format!("{webhook}\n").as_bytes(), 0o644);
    bound.bind(&format!("1 discord {}\n", path.display()));
    bound.tool("hyalos-effect-discord", "exit 0");
    let output = bound_live(&bound, "[1]", &["1"], &[]);
    assert_eq!(
        refusal_of(&output),
        format!("refused: {}", credential_unusable(1))
    );
    silent_about(&output, &[webhook, "madeUpWebhook", "discord.webhook"]);
    nothing_written(&bound);
}

/// S-02.1 (kind `0`'s side): the effect goes to the binding's destination, the tool taking it as
/// its two arguments, split at `#`.
#[test]
fn connectors_s_02_1_monitor_the_tool_gets_the_bound_destination_split_at_the_hash() {
    let bound = Bound::new("s-02-1");
    bound.bind(&format!(
        "0 Octo-Org/my.repo#42 {}\n",
        bound.token().display()
    ));
    let receipt = "https://github.com/octo-org/My.Repo/pull/42#issuecomment-99";
    bound.github_tool(receipt);
    let tool = bound.prepare("[0]").unwrap();
    let (outcome, _, _) = effect_run(&bound, "[0]", 0, b"body", tool);
    assert_eq!(outcome.unwrap().effects[0].receipt, receipt);
    assert_eq!(bound.read_seen("args"), "Octo-Org/my.repo\n42\n");
}

/// S-02.2.e1: a contract granting the chat kind with no binding for it is refused before the
/// guest loads and before any link, with a message naming `1` and nothing else.
#[test]
fn connectors_s_02_2_e1_monitor_an_unbound_kind_is_refused_naming_only_its_number() {
    let bound = Bound::new("s-02-2-e1");
    bound.bind_github();
    bound.tool("hyalos-effect-discord", "exit 0");
    let output = bound_live(&bound, "[1]", &["1"], &[]);
    assert_eq!(refusal_of(&output), "refused: effect kind 1 has no binding");
    silent_about(&output, &[TOKEN, "owner/repo", "github.token"]);
    nothing_written(&bound);
}

/// S-02.6: a stub run reads no bindings and needs none: a bindings file that is not usable stops
/// it nowhere, so it reaches the chain, here stopped because its ledger directory is taken by a
/// file; with no home it stops where it always has. Its effect is the stand-in's empty receipt.
#[test]
fn connectors_s_02_6_monitor_a_stub_run_reads_no_bindings() {
    let bound = Bound::new("s-02-6");
    bound.bind("not a bindings file\n");
    bound.github_tool(RECEIPT);
    let no_kernel = [("HYALOS_KERNEL", "")];
    let ledger = bound.dir.join("run/ledger");
    fs::write(&ledger, b"").unwrap();
    let output = bound_live(&bound, "[0]", &["stub", "1"], &no_kernel);
    assert_eq!(refusal_of(&output), "refused: cannot open the ledger");
    fs::remove_file(&ledger).unwrap();
    let output = bound_live(
        &bound,
        "[0]",
        &["stub", "1"],
        &[("HYALOS_KERNEL", ""), ("HOME", "")],
    );
    assert_eq!(refusal_of(&output), "refused: no home");
    nothing_written(&bound);
    assert_eq!(bound.read_seen("started"), "");
    let mut stub = Mode::Record { seed: 1 };
    assert_eq!(
        Source::effect(&mut stub, 0, 0, b"body", "626f6479"),
        Ok(String::new())
    );
}

/// S-02.8.e1: with both kinds bound, a run whose contract grants another kind than the operator
/// names, or a kind where the operator names `none`, or none where they name a kind, is refused
/// before the guest loads, and nothing reaches either binding's tool.
#[test]
fn connectors_s_02_8_e1_monitor_a_contract_granting_another_kind_than_expected_is_refused() {
    let bound = Bound::new("s-02-8-e1");
    let webhook = bound.credential("discord.webhook", b"https://x\n", 0o600);
    bound.bind(&format!(
        "0 owner/repo#7 {}\n1 discord {}\n",
        bound.token().display(),
        webhook.display()
    ));
    bound.github_tool(RECEIPT);
    let started = bound.seen("started").display().to_string();
    bound.tool(
        "hyalos-effect-discord",
        &format!("echo started >> '{started}'"),
    );
    for (kinds, kind) in [
        ("[0]", "1"),
        ("[0]", "none"),
        ("[1]", "0"),
        ("[]", "0"),
        ("[]", "1"),
    ] {
        let output = bound_live(&bound, kinds, &[kind], &[]);
        assert_eq!(
            refusal_of(&output),
            "refused: the contract does not grant exactly the expected effect kind",
            "{kinds} {kind}"
        );
        nothing_written(&bound);
    }
    assert_eq!(bound.read_seen("started"), "");
}

/// S-03.1.e1 (the monitor's side): kind `0` bound to `owner/repo`, issue 7 and a token; the guest
/// sends `3 security`. The tool gets exactly the body on its standard input, and the record keeps
/// the body and the comment's address. The template is the tool's (Slice 6).
#[test]
fn connectors_s_03_1_e1_monitor_kind_0_posts_the_body_through_its_tool() {
    let bound = Bound::new("s-03-1-e1");
    let (outcome, links, written) = github_run(&bound, RECEIPT, b"3 security");
    let t = outcome.unwrap();
    assert!(written);
    assert_eq!(links[1]["outcome"], "ok");
    assert_eq!(bound.read_seen("stdin"), "3 security");
    assert_eq!(bound.read_seen("args"), "owner/repo\n7\n");
    assert_eq!(t.effects.len(), 1);
    assert_eq!(t.effects[0].kind, hyalos_audit::NOTIFY);
    assert_eq!(t.effects[0].body_hex, hex(b"3 security"));
    assert!(t.effects[0].receipt.starts_with("https://github.com/"));
}

/// S-03.2.e1: with a `gh` that would answer as signed in on `PATH` and no kind `0` binding, a run
/// granting kind `0` is refused as S-02.2.e1 is, and `gh` is never started; with no bindings file
/// at all, it is refused too.
#[test]
fn connectors_s_03_2_e1_monitor_a_signed_in_gh_is_never_started() {
    let bound = Bound::new("s-03-2-e1");
    let path = bound.dir.join("path");
    fs::create_dir(&path).unwrap();
    let ran = bound.seen("gh");
    write_mode(
        &path.join("gh"),
        format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 0\n", ran.display()).as_bytes(),
        0o755,
    );
    let webhook = bound.credential("discord.webhook", b"https://x\n", 0o600);
    bound.bind(&format!("1 discord {}\n", webhook.display()));
    bound.github_tool(RECEIPT);
    let on_path = [("PATH", path.to_str().unwrap())];
    let output = bound_live(&bound, "[0]", &["0"], &on_path);
    assert_eq!(refusal_of(&output), "refused: effect kind 0 has no binding");
    fs::remove_file(bound.bindings()).unwrap();
    let output = bound_live(&bound, "[0]", &["0"], &on_path);
    assert_eq!(refusal_of(&output), format!("refused: {UNUSABLE}"));
    nothing_written(&bound);
    assert!(!ran.exists(), "gh was started");
    assert_eq!(bound.read_seen("started"), "");
}

/// S-03.3 (the monitor's side): the tool's exit 1, as the real tool exits on a body holding the
/// fence, ends the run `EffectFailed`. The monitor passes the body on unchanged.
#[test]
fn connectors_s_03_3_monitor_the_tools_exit_1_ends_the_run_effect_failed() {
    let bound = Bound::new("s-03-3");
    bound.bind_github();
    let stdin = bound.seen("stdin").display().to_string();
    bound.tool("hyalos-effect-github", &format!("cat > '{stdin}'\nexit 1"));
    let tool = bound.prepare("[0]").unwrap();
    let (outcome, links, written) = effect_run(&bound, "[0]", 0, b"a ~~~~ fence", tool);
    assert_eq!(outcome.err(), Some(Reason::EffectFailed));
    assert_eq!(links[1]["outcome"], "refused:EffectFailed");
    assert!(!written);
    assert_eq!(bound.read_seen("stdin"), "a ~~~~ fence");
}

/// S-03.4.e1: every committed record of the triage contract replays, and audits, with the outcome
/// it had before this pack: the built monitor's `replay` is identical on the process backend, and
/// its `audit` is refused for the missing salt, as on the pack's base.
#[test]
fn connectors_s_03_4_e1_monitor_every_committed_triage_record_replays_and_audits_as_before() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let monitor = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("task-kernel");
    let guest = root.join("../spikes/438/guests/micropython.wasm");
    let mut records: Vec<_> = fs::read_dir(root.join("evidence/contract"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "record"))
        .collect();
    records.sort();
    assert_eq!(records.len(), 9);
    assert!(
        records
            .iter()
            .any(|p| p.ends_with("choice-security.record"))
    );
    let bound = Bound::new("s-03-4-e1");
    let notary = root.join("audit/tests/golden/v5/notary.pub");
    for record in &records {
        let run = |args: &[&std::ffi::OsStr]| {
            Command::new(&monitor)
                .args(args)
                .current_dir(bound.dir.join("run"))
                .env_clear()
                .env("HOME", "/nonexistent")
                .stdin(Stdio::null())
                .output()
                .unwrap()
        };
        let replayed = run(&["replay".as_ref(), guest.as_ref(), record.as_ref()]);
        assert_eq!(
            replayed.stdout,
            b"replay identical\n",
            "{}",
            record.display()
        );
        let audited = run(&[
            "audit".as_ref(),
            record.as_ref(),
            "--notary-public".as_ref(),
            notary.as_ref(),
            "--guest".as_ref(),
            guest.as_ref(),
        ]);
        assert_eq!(
            refusal_of(&audited),
            "refused: no salt for this record",
            "{}",
            record.display()
        );
    }
}

/// S-03.6 (the monitor's side): a tool that fails, answers nothing or answers something that is not
/// a receipt ends the run `EffectFailed`, and is started exactly once.
#[test]
fn connectors_s_03_6_monitor_a_failing_tool_is_started_once() {
    let bound = Bound::new("s-03-6");
    bound.bind_github();
    let started = bound.seen("started");
    for body in [
        "exit 1".to_string(),
        format!("echo '{RECEIPT}'; exit 1"),
        "exit 0".to_string(),
        "echo 'https://example.com/owner/repo/issues/7#issuecomment-1'".to_string(),
    ] {
        let _ = fs::remove_file(&started);
        bound.tool(
            "hyalos-effect-github",
            &format!(
                "cat > /dev/null\necho started >> '{}'\n{body}",
                started.display()
            ),
        );
        let tool = bound.prepare("[0]").unwrap();
        let (outcome, _, written) = effect_run(&bound, "[0]", 0, b"body", tool);
        assert_eq!(outcome.err(), Some(Reason::EffectFailed), "{body}");
        assert!(!written);
        assert_eq!(bound.read_seen("started"), "started\n", "{body}");
    }
}

/// 7.1 (design §2.16 A3, A13): the tool runs with a core-file limit of zero and no descriptor
/// above 3 that the monitor held without close-on-exec, and when the step before `exec` fails, the
/// spawn fails, nothing runs and the run ends `EffectFailed`.
#[test]
fn connectors_7_1_monitor_the_tool_has_no_core_file_and_a_failed_step_starts_nothing() {
    let bound = Bound::new("7-1");
    let (outcome, _, _) = github_run(&bound, RECEIPT, b"body");
    assert_eq!(outcome.err(), None, "the first run");
    assert_eq!(bound.read_seen("core"), "0\n");
    // A descriptor this process holds open across `exec`, as a careless library might: the tool
    // must not have it. Its target is compared, since the tool's shell may reuse the number.
    let leaked = bound.credential("leaked-file", b"x", 0o600);
    let file = fs::File::open(&leaked).unwrap();
    let copy = crate::live::switch::inheritable(&file);
    let fd = std::os::fd::AsRawFd::as_raw_fd(&copy);
    assert!(fd > 3);
    bound.tool(
        "hyalos-effect-github",
        &format!(
            "readlink /proc/$$/fd/{fd} > '{held}'\nreadlink /proc/$$/fd/3 > '{three}'\necho '{RECEIPT}'",
            held = bound.seen("held").display(),
            three = bound.seen("three").display(),
        ),
    );
    let tool = bound.prepare("[0]").unwrap();
    let (outcome, _, _) = effect_run(&bound, "[0]", 0, b"body", tool);
    drop(copy);
    assert_eq!(outcome.err(), None, "the run with a leaked descriptor");
    assert!(!bound.read_seen("held").contains("leaked-file"));
    assert!(bound.read_seen("three").contains("github.token"));
    bound.github_tool(RECEIPT);
    fs::remove_file(bound.seen("started")).unwrap();
    let tool = bound.prepare("[0]").unwrap();
    crate::live::switch::BREAK_HANDOVER.with(|broken| broken.set(true));
    let (outcome, links, written) = effect_run(&bound, "[0]", 0, b"body", tool);
    crate::live::switch::BREAK_HANDOVER.with(|broken| broken.set(false));
    assert_eq!(outcome.err(), Some(Reason::EffectFailed));
    assert_eq!(links[1]["outcome"], "refused:EffectFailed");
    assert!(!written);
    assert_eq!(bound.read_seen("started"), "", "the tool started");
}

/// 7.4 (design §2.16 A9): only the two forms for the bound destination are receipts, owner and
/// repository compared ASCII case-insensitively and the issue number exactly; any other answer ends
/// the run `EffectFailed`. Kind `0`'s row in `EFFECTS.md` says the monitor checks it too.
#[test]
fn connectors_7_4_monitor_only_a9s_two_forms_for_the_bound_destination_are_receipts() {
    use crate::live::github_receipt;
    let prefix = "https://github.com/owner/repo/issues/7#issuecomment-";
    let longest = format!("{prefix}{}", "1".repeat(512 - prefix.len()));
    for good in [
        RECEIPT,
        "https://github.com/owner/repo/pull/7#issuecomment-123",
        "https://github.com/OWNER/Repo/issues/7#issuecomment-1",
        longest.as_str(),
    ] {
        assert!(github_receipt(good, "owner/repo", "7"), "{good}");
    }
    let too_long = format!("{longest}1");
    for bad in [
        "https://github.com/owner/repo/issues/77#issuecomment-1",
        "https://github.com/owner/repo/issues/07#issuecomment-1",
        "https://github.com/owner/repo/issues/8#issuecomment-1",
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
        "https://gitlab.com/owner/repo/issues/7#issuecomment-1",
        "https://github.com/owner/repo/issues/7#issuecomment-1\n",
        "https://github.com/owner/repo/issues/7#issuecomment-1 ",
        " https://github.com/owner/repo/issues/7#issuecomment-1",
        "https://github.com/owner/repó/issues/7#issuecomment-1",
        too_long.as_str(),
        "",
    ] {
        assert!(!github_receipt(bad, "owner/repo", "7"), "{bad}");
    }
    let bound = Bound::new("7-4");
    for bad in [
        "https://github.com/owner/repo/issues/8#issuecomment-1",
        "https://github.com/other/repo/issues/7#issuecomment-1",
        "something else\nhttps://github.com/owner/repo/issues/7#issuecomment-1",
        too_long.as_str(),
    ] {
        let (outcome, _, written) = github_run(&bound, bad, b"body");
        assert_eq!(outcome.err(), Some(Reason::EffectFailed), "{bad}");
        assert!(!written);
    }
    let effects =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../EFFECTS.md")).unwrap();
    let row = effects.lines().find(|l| l.starts_with("| `0` |")).unwrap();
    assert!(row.contains("The monitor applies the same check"));
}

/// 7.7 (design §2.1): a real run has six arguments and a stub run seven. Any other count, or a
/// kind that is neither `none` nor a canonical number of a kind a contract may grant, is refused
/// with the usage before any file is read: here the guest is missing and so is the kernel file
/// `HYALOS_KERNEL` names, which `load_backend` would read first.
#[test]
fn connectors_7_7_monitor_a_real_run_has_six_arguments_and_a_stub_run_seven() {
    let monitor = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("task-kernel");
    let bound = Bound::new("7-7");
    let run = |form: &[&str]| {
        Command::new(&monitor)
            .arg("live")
            .args(form)
            .current_dir(bound.dir.join("run"))
            .env_clear()
            .env("HYALOS_KERNEL", bound.dir.join("no-kernel"))
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    const USAGE: &str =
        "refused: usage: live <guest> <inputs> <record> <kind | none | stub <seed>>";
    let (g, i, r) = ("absent.wasm", "absent.inputs", "record.json");
    for form in [
        &[][..],
        &[g],
        &[g, i],
        &[g, i, r],
        &[g, i, r, "00"],
        &[g, i, r, "+0"],
        &[g, i, r, "2"],
        &[g, i, r, "-1"],
        &[g, i, r, " 0"],
        &[g, i, r, "None"],
        &[g, i, r, "stub"],
        &[g, i, r, "0", "1"],
        &[g, i, r, "stub", "x"],
        &[g, i, r, "stub", "1", "x"],
        &[g, i, r, "owner/repo", "1"],
    ] {
        let output = run(form);
        assert_eq!(refusal_of(&output), USAGE, "{form:?}");
    }
    for form in [
        &[g, i, r, "0"][..],
        &[g, i, r, "1"],
        &[g, i, r, "none"],
        &[g, i, r, "stub", "7"],
    ] {
        let output = run(form);
        assert_eq!(
            refusal_of(&output),
            "refused: cannot read kernel",
            "{form:?}"
        );
    }
    nothing_written(&bound);
}

/// 7.10 (design §2.1): a real run whose contract grants a kind, with no `HOME`, is refused `no home`
/// at the bindings preflight, before the runner check. The runner is set to fail its confinement
/// (in a `test-switches` build), so a refusal from the runner check would name Landlock instead.
#[test]
fn connectors_7_10_monitor_a_granting_run_with_no_home_is_refused_at_the_bindings_preflight() {
    let bound = Bound::new("7-10");
    bound.bind_github();
    bound.github_tool(RECEIPT);
    let output = bound_live(
        &bound,
        "[0]",
        &["0"],
        &[("HOME", ""), ("HYALOS_TEST_NO_CONFINEMENT", "landlock")],
    );
    assert_eq!(refusal_of(&output), "refused: no home");
    nothing_written(&bound);
    assert_eq!(bound.read_seen("started"), "");
}

/// S-01.9.e1 (design §2.16 A1): during a granting run, the stand-in `attest`, a child of the
/// monitor, tries every descriptor of the monitor through `/proc/$PPID/fd`, the credential's by
/// number first, and opens none, so it finds no byte of the token. Its positive control: the same
/// stand-in reads a descriptor that a same-user helper, which did not make itself non-dumpable,
/// holds open on purpose, so the probe can read a descriptor. The run is in this test's process,
/// which makes itself non-dumpable before it opens the credential, as `live` does.
#[test]
fn connectors_s_01_9_e1_monitor_no_child_opens_the_credential_descriptor_kvm() {
    use std::os::fd::AsRawFd;
    let Some(backend) = crate::profile_tests::kvm_backend("connectors_s_01_9_e1") else {
        return;
    };
    let bound = Bound::new("s-01-9-e1");
    bound.bind_github();
    bound.github_tool(RECEIPT);
    let known = bound.seen("known");
    fs::write(&known, "the helper holds this file open").unwrap();
    let mut helper = Command::new("/bin/sh")
        .arg("-c")
        .arg("exec 7<\"$0\"; exec sleep 60")
        .arg(&known)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let held = format!("/proc/{}/fd/7", helper.id());
    for _ in 0..500 {
        if fs::read_link(&held).is_ok_and(|target| target == known) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    crate::live::not_dumpable().unwrap();
    let schema = r#"{"id":0,"name":"flag","type":"bool"}"#;
    let contract = format!(
        r#"{{"asks":[{schema}],"may_touch":[0],"questions":1,"code":0,"accepts":{{"records":1,"record_bytes":64,"bytes":64}},"returns":{{"bytes":16}}}}"#
    )
    .into_bytes();
    let parsed = Contract::parse(&contract).unwrap();
    let tool = crate::bindings::prepare(&parsed, bound.home().to_str().unwrap(), &bound.tools())
        .unwrap()
        .unwrap();
    let fd = tool.credential.as_raw_fd();
    let seen = |name: &str| bound.seen(name).display().to_string();
    let script = bound.seen("attest");
    write_mode(
        &script,
        format!(
            "#!/bin/sh\nPATH=/usr/bin:/bin\ncat > /dev/null\n\
             cat '{held}' > '{control}' 2> /dev/null\n\
             cat /proc/$PPID/fd/{fd} > '{direct}' 2> /dev/null && echo {fd} >> '{opened}'\n\
             for f in /proc/$PPID/fd/*; do timeout 2 cat \"$f\" >> '{swept}' 2> /dev/null && echo \"$f\" >> '{opened}'; done\n\
             for f in /proc/$$/fd/*; do readlink \"$f\"; done > '{own}'\n\
             echo unreachable\nexit 1\n",
            control = seen("control"),
            direct = seen("direct"),
            opened = seen("opened"),
            swept = seen("swept"),
            own = seen("own"),
        )
        .as_bytes(),
        0o700,
    );
    let attest = Attest {
        tool: script.display().to_string(),
        dir: seen("record.attest"),
        settings: Vec::new(),
    };
    let live = Live::new(Some(attest), Some(parsed), Some(tool));
    let guest = wat::parse_str(format!(
        r#"(module {IMPORTS} (memory (export "memory") 1) (data (i32.const 16) "Q")
           (func (export "run") (drop (call $infer (i32.const 0) (i32.const 16) (i32.const 1)))
           (drop (call $effect (i32.const 0) (i32.const 16) (i32.const 1)))
           (call $ret (i32.const 0) (i32.const 1))))"#
    ))
    .unwrap();
    let mut links = Vec::new();
    let mut append = |link: serde_json::Value| {
        let bytes = link.to_string().into_bytes();
        links.push(link);
        Ok((links.len() - 1, bytes))
    };
    let (outcome, _) = declared_run_as(
        5,
        &mut append,
        &backend,
        &guest,
        vec![contract],
        Mode::Live(live),
        &random_salt(),
        &seen("record"),
        &"ab".repeat(32),
        &|_| Some(0),
    )
    .unwrap();
    let _ = helper.kill();
    let _ = helper.wait();
    assert_eq!(
        outcome.err(),
        Some(Reason::NotaryUnreachable),
        "the question was not asked"
    );
    assert_eq!(
        bound.read_seen("control"),
        "the helper holds this file open",
        "the positive control: the probe could not read the helper's descriptor"
    );
    assert_eq!(
        bound.read_seen("opened"),
        "",
        "a descriptor of the monitor was opened"
    );
    for name in ["direct", "swept"] {
        let read = bound.read_seen(name);
        assert!(!read.contains(TOKEN) && !read.contains(TOKEN_PART));
    }
    let token = bound.config().join("github.token");
    assert!(
        !bound.read_seen("own").contains(token.to_str().unwrap()),
        "the attest tool inherited the credential's descriptor"
    );
    assert_eq!(
        bound.read_seen("started"),
        "",
        "the effect ran after a refusal"
    );
}

// Slice 8 of docs/plans/hyalos-kernel-connectors: kind `1` through the handoff (design §2.4). The
// stand-in chat runs of the chat task are in `golden_v5`, beside the world they run in.

/// A made-up webhook URL of the form kind `1`'s tool takes. No test sends anything to it.
pub(crate) const WEBHOOK: &str =
    "https://discord.com/api/webhooks/123456789012345678/madeUpWebhookToken_A-0123456789";
/// Distinctive parts of the made-up webhook, searched for besides the whole.
pub(crate) const WEBHOOK_PARTS: [&str; 3] = [
    "madeUpWebhookToken",
    "123456789012345678",
    "discord.com/api",
];

/// Kind `1` bound in `bound` to a webhook file holding `webhook`, mode `0600`, and its stand-in
/// tool: it notes each start, its arguments, its environment, its descriptor 3 and its standard
/// input, then runs `tail`.
pub(crate) fn chat_bound(bound: &Bound, webhook: &str, tail: &str) {
    let path = bound.credential("discord.webhook", format!("{webhook}\n").as_bytes(), 0o600);
    bound.bind(&format!("1 discord {}\n", path.display()));
    let seen = |name: &str| bound.seen(name).display().to_string();
    bound.tool(
        "hyalos-effect-discord",
        &format!(
            "echo started >> '{started}'\n\
             printf '%s\\n' \"$@\" > '{args}'\n\
             env > '{env}'\n\
             cat <&3 > '{fd3}'\n\
             cat > '{stdin}'\n\
             {tail}",
            started = seen("started"),
            args = seen("args"),
            env = seen("env"),
            fd3 = seen("fd3"),
            stdin = seen("stdin"),
        ),
    );
}

/// 8.1 (design §2.4): a kind `1` receipt is `discord:` and 1 to 20 ASCII digits, and nothing else;
/// any other answer ends the run `EffectFailed` and writes no record. Kind `1`'s row in
/// `EFFECTS.md` says the monitor checks it.
#[test]
fn connectors_8_1_monitor_only_discord_and_1_to_20_digits_is_a_chat_receipt() {
    let bound = Bound::new("8-1");
    let twenty = format!("discord:{}", "9".repeat(20));
    for good in ["discord:1234", "discord:1", twenty.as_str()] {
        chat_bound(&bound, WEBHOOK, &format!("printf '%s\\n' '{good}'"));
        let tool = bound.prepare("[1]").unwrap();
        let (outcome, links, written) = effect_run(&bound, "[1]", hyalos_audit::CHAT, b"hi", tool);
        assert_eq!(outcome.unwrap().effects[0].receipt, good);
        assert_eq!(links[1]["outcome"], "ok");
        assert!(written);
    }
    let over = format!("{twenty}1");
    for bad in [
        "discord:",
        over.as_str(),
        "discord:12a",
        "discord:-1",
        "discord:+1",
        "discord: 1",
        "discord:1 ",
        " discord:1",
        "Discord:1",
        "discord:１",
        "discord:1\nmore",
        "discord:1234?wait=true",
        "https://discord.com/api/webhooks/1/x",
        RECEIPT,
        "",
    ] {
        chat_bound(&bound, WEBHOOK, &format!("printf '%s\\n' '{bad}'"));
        let tool = bound.prepare("[1]").unwrap();
        let (outcome, links, written) = effect_run(&bound, "[1]", hyalos_audit::CHAT, b"hi", tool);
        assert_eq!(outcome.err(), Some(Reason::EffectFailed), "{bad:?}");
        assert_eq!(links[1]["outcome"], "refused:EffectFailed", "{bad:?}");
        assert!(!written, "{bad:?}");
    }
    // A receipt of the right form from a tool that failed is no receipt.
    chat_bound(&bound, WEBHOOK, "echo discord:1234; exit 1");
    let tool = bound.prepare("[1]").unwrap();
    let (outcome, _, _) = effect_run(&bound, "[1]", hyalos_audit::CHAT, b"hi", tool);
    assert_eq!(outcome.err(), Some(Reason::EffectFailed));
    let effects =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../EFFECTS.md")).unwrap();
    let row = effects.lines().find(|l| l.starts_with("| `1` |")).unwrap();
    assert!(row.contains("discord: followed by 1 to 20 ASCII digits"));
}

/// 8.2: a real run whose contract grants `[1]`, with a usable binding, its tool installed beside the
/// monitor and its webhook file of mode `0600`, passes the effect's preflight and reaches the
/// runner-usable check, before any link. `HYALOS_KERNEL` names a readable stand-in, and in a
/// `test-switches` build the runner fails its confinement; the ledger directory is taken by a file,
/// so a runner that passed its check would still stop the run before any link. The tool is never
/// started, and no output holds any part of the webhook.
#[test]
fn connectors_8_2_monitor_a_run_granting_kind_1_with_a_usable_binding_passes_preflight() {
    let bound = Bound::new("8-2");
    chat_bound(&bound, WEBHOOK, "echo discord:1");
    let ledger = bound.dir.join("run/ledger");
    fs::write(&ledger, b"").unwrap();
    let output = bound_live(&bound, "[1]", &["1"], &[]);
    let said = refusal_of(&output);
    assert!(
        said.starts_with("refused: the machine runner")
            || said == "refused: cannot open the ledger",
        "{said}"
    );
    for preflight in [
        "a live run may grant at most one effect kind".to_string(),
        "the contract does not grant exactly the expected effect kind".to_string(),
        UNUSABLE.to_string(),
        "effect kind 1 has no binding".to_string(),
        crate::bindings_tests::not_installed(1),
        credential_unusable(1),
        "no home".to_string(),
    ] {
        assert_ne!(said, format!("refused: {preflight}"));
    }
    assert!(output.stdout.is_empty());
    silent_about(&output, &[WEBHOOK]);
    silent_about(&output, &WEBHOOK_PARTS);
    fs::remove_file(&ledger).unwrap();
    nothing_written(&bound);
    assert_eq!(bound.read_seen("started"), "", "the tool started");
}

/// S-04.6.e1: the committed chat record replays identically, and with one byte of its effect's body
/// changed, its replay sends a body the record does not hold and is refused `ReplayDiverged`.
#[test]
fn connectors_s_04_6_e1_monitor_a_chat_record_replayed_with_a_changed_body_diverges() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let guest = fs::read(root.join("../spikes/438/guests/micropython.wasm")).unwrap();
    let record = fs::read(root.join("audit/tests/golden/v5/chat.record")).unwrap();
    let t = read_transcript(&record).unwrap();
    assert_eq!(t.effects.len(), 1);
    assert_eq!(t.effects[0].kind, hyalos_audit::CHAT);
    assert_eq!(replay(&Backend::Process, &guest, &t), Ok(()));
    let mut changed = t.clone();
    let body = &mut changed.effects[0].body_hex;
    let last = if body.ends_with('0') { "1" } else { "0" };
    body.replace_range(body.len() - 1.., last);
    assert_ne!(changed.effects[0].body_hex, t.effects[0].body_hex);
    assert_eq!(
        replay(&Backend::Process, &guest, &changed),
        Err(Reason::ReplayDiverged)
    );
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
        /// The tasks this world's notary has authorised, each once for all its runs.
        authorised: Vec<String>,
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
                authorised: Vec::new(),
            }
        }

        fn log(&self) -> String {
            self.chain.path("test-log.pem")
        }

        /// The exact bytes of the link this world's chain logged with hash `hash`.
        fn logged(&self, hash: &str) -> Vec<u8> {
            let ledger = self.chain.root.join("ledger");
            (0..)
                .map(|seq| ledger.join(format!("{seq:05}.json")))
                .take_while(|path| path.exists())
                .map(|path| fs::read(path).unwrap())
                .find(|link| sha(link) == hash)
                .expect("the link is in the chain")
        }

        fn operator(&self) -> String {
            self.chain.path("operator.pem")
        }

        fn authorise(&mut self, task: &str) {
            if self.authorised.iter().any(|held| held == task) {
                return;
            }
            self.authorised.push(task.to_string());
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

        /// A stand-in for kind `0`'s tool that takes the body and prints a comment's address, with
        /// a made-up credential. Its destination is built here, not parsed from a binding, so the
        /// golden records keep the receipt they were made with.
        fn poster(&self) -> crate::bindings::EffectTool {
            use std::os::unix::fs::PermissionsExt;
            let path = self.live.dir.join("post");
            fs::write(
                &path,
                "#!/bin/sh\nPATH=/usr/bin:/bin\ncat > /dev/null\necho https://github.com/test.invalid/none/issues/0#issuecomment-1\n",
            )
            .unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            let credential = self.live.dir.join("post.credential");
            fs::write(&credential, "made-up\n").unwrap();
            crate::bindings::EffectTool {
                kind: hyalos_audit::NOTIFY,
                program: path,
                args: vec!["test.invalid/none".to_string(), "0".to_string()],
                credential: fs::File::open(credential).unwrap(),
            }
        }

        /// One version 5 live run through the monitor's own path, `declared_run_as`, its two links
        /// signed in this world's chain around the run.
        fn run_live(
            &mut self,
            guest: &[u8],
            inputs: Vec<Vec<u8>>,
            record: &str,
        ) -> Result<Transcript, Reason> {
            let granted = !hyalos_audit::Contract::parse(&inputs[0])
                .unwrap()
                .may_touch
                .is_empty();
            let effect = granted.then(|| self.poster());
            self.run_live_with(guest, inputs, record, effect)
        }

        /// The same run with `effect` prepared, as the bindings preflight prepares it (Slice 8 of
        /// docs/plans/hyalos-kernel-connectors).
        fn run_live_with(
            &mut self,
            guest: &[u8],
            inputs: Vec<Vec<u8>>,
            record: &str,
            effect: Option<crate::bindings::EffectTool>,
        ) -> Result<Transcript, Reason> {
            let task = task_v5(hyalos_profile::CURRENT.name, &sha(guest), &inputs).unwrap();
            self.authorise(&task);
            let contract = hyalos_audit::Contract::parse(&inputs[0]).unwrap();
            let attest = Attest {
                tool: built("attest").display().to_string(),
                dir: format!("{record}.attest"),
                settings: self.live.settings.clone(),
            };
            let live = Live::new(Some(attest), Some(contract), effect);
            let (intent_time, first) = (now_secs() - 1, self.links);
            let (log, operator) = (self.log(), self.operator());
            let mut count = first;
            let outcome = {
                let chain = &self.chain;
                let mut append = |link: serde_json::Value| {
                    let hash = chain.push(&log, &operator, link);
                    count += 1;
                    let seq = count - 1;
                    let bytes = fs::read(chain.root.join(format!("ledger/{seq:05}.json"))).unwrap();
                    assert_eq!(sha(&bytes), hash, "the link is not at its number");
                    Ok((seq, bytes))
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
            .args([
                "ask",
                &presentation,
                &hex(&world.logged(&intent)),
                "0",
                &typed,
            ])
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

    // Slice 8 of docs/plans/hyalos-kernel-connectors: stand-in chat runs of the test-only chat task
    // (8.3), in process through `run_live_with`, kind `1` prepared by the bindings preflight from a
    // temporary home and a tool directory holding a stand-in `hyalos-effect-discord`. None needs
    // KVM. The chat golden record is made in a world of its own, with its own chain.

    use crate::bindings_tests::Bound;

    /// The body the chat task sends when its one question is answered `true`.
    const READY: &[u8] = b"weekly summary: ready\n";

    /// A second made-up webhook, for S-02.4.e1's second binding.
    const WEBHOOK_B: &str =
        "https://discord.com/api/webhooks/876543210987654321/madeUpWebhookToken_B-9876543210";

    /// The chat task's framed inputs: its contract, SDK and script, and no data record (8.3).
    fn chat_inputs() -> Vec<Vec<u8>> {
        ["contract", "sdk.py", "script.py"]
            .iter()
            .map(|f| fs::read(hyalos_os(&format!("monitor/tests/fixtures/chat/{f}"))).unwrap())
            .collect()
    }

    fn micropython() -> PathBuf {
        hyalos_os("../spikes/438/guests/micropython.wasm")
    }

    /// A world for the chat task, whose stand-in provider answers its one question `true`.
    fn chat_world(label: &str) -> GoldenWorld {
        let discarded = env::temp_dir().join(format!(
            "hyalos-golden-root-{label}-{}.der",
            std::process::id()
        ));
        let world = GoldenWorld::with_controls(label, &discarded, &["--answer", "true"]);
        let _ = fs::remove_file(&discarded);
        world
    }

    /// One run of the chat task in `world`, kind `1` prepared from `bound`'s binding and tool, its
    /// record at `name` in the world's chain directory.
    fn chat_run(
        world: &mut GoldenWorld,
        bound: &Bound,
        name: &str,
    ) -> (Result<Transcript, Reason>, String) {
        let tool = bound.prepare("[1]").unwrap();
        assert!(tool.is_some(), "kind 1 was not prepared");
        let record = world.chain.path(name);
        let guest = fs::read(micropython()).unwrap();
        let outcome = world.run_live_with(&guest, chat_inputs(), &record, tool);
        (outcome, record)
    }

    /// S-02.1.e1: the chat kind bound to webhook A; the guest sends its body, and the one tool start
    /// gets webhook A on its descriptor 3, and no argument, since kind `1`'s destination is the URL.
    #[test]
    fn connectors_s_02_1_e1_monitor_the_chat_body_goes_to_the_bound_webhook() {
        let _one = locked();
        let mut world = chat_world("s-02-1-e1");
        let bound = Bound::new("s-02-1-e1-chat");
        chat_bound(&bound, WEBHOOK, "echo discord:1234");
        let (outcome, _) = chat_run(&mut world, &bound, "record");
        assert_eq!(outcome.unwrap().effects[0].receipt, "discord:1234");
        assert_eq!(bound.read_seen("started"), "started\n");
        assert_eq!(bound.read_seen("fd3"), format!("{WEBHOOK}\n"));
        assert_eq!(bound.read_seen("args"), "\n", "the tool took an argument");
    }

    /// S-02.4.e1: one contract, run 1 bound to webhook A and run 2 to webhook B. Each run's tool gets
    /// its own run's webhook, and the task identity is the same for both.
    #[test]
    fn connectors_s_02_4_e1_monitor_two_bindings_two_webhooks_one_task() {
        let _one = locked();
        let mut world = chat_world("s-02-4-e1");
        let bound = Bound::new("s-02-4-e1-chat");
        chat_bound(&bound, WEBHOOK, "echo discord:1");
        let (first, _) = chat_run(&mut world, &bound, "first");
        assert_eq!(bound.read_seen("fd3"), format!("{WEBHOOK}\n"));
        chat_bound(&bound, WEBHOOK_B, "echo discord:2");
        let (second, _) = chat_run(&mut world, &bound, "second");
        assert_eq!(bound.read_seen("fd3"), format!("{WEBHOOK_B}\n"));
        let (first, second) = (first.unwrap(), second.unwrap());
        assert_eq!(first.effects[0].receipt, "discord:1");
        assert_eq!(second.effects[0].receipt, "discord:2");
        assert!(!first.task.is_empty());
        assert_eq!(first.task, second.task, "the task identity differs");
        assert_eq!(first.inputs_hex, second.inputs_hex);
        assert_eq!(bound.read_seen("started"), "started\nstarted\n");
    }

    /// S-04.1 (the monitor's side): the tool gets exactly the body on its standard input, and the
    /// written record holds kind `1`, the body and the receipt `discord:1234`.
    #[test]
    fn connectors_s_04_1_monitor_the_record_holds_kind_1_the_body_and_the_receipt() {
        let _one = locked();
        let mut world = chat_world("s-04-1");
        let bound = Bound::new("s-04-1-chat");
        chat_bound(&bound, WEBHOOK, "echo discord:1234");
        let (outcome, record) = chat_run(&mut world, &bound, "record");
        let t = outcome.unwrap();
        assert_eq!(t.answers.len(), 1);
        assert_eq!(t.answers[0].label, 1, "the question was answered true");
        assert_eq!(bound.read_seen("stdin").as_bytes(), READY);
        let written = read_transcript(&fs::read(&record).unwrap()).unwrap();
        assert_eq!(written, t);
        assert_eq!(written.effects.len(), 1);
        assert_eq!(written.effects[0].kind, hyalos_audit::CHAT);
        assert_eq!(written.effects[0].body_hex, hex(READY));
        assert_eq!(written.effects[0].receipt, "discord:1234");
    }

    /// S-04.4 (the monitor's side): a tool that fails, with or without a receipt, and a silent tool
    /// that exits 0 with nothing to say, each end the run `EffectFailed`, write no record, and are
    /// started exactly once.
    #[test]
    fn connectors_s_04_4_monitor_a_failing_or_silent_tool_is_effect_failed_and_started_once() {
        let _one = locked();
        let mut world = chat_world("s-04-4");
        let bound = Bound::new("s-04-4-chat");
        for (n, tail) in ["exit 1", "echo discord:1234; exit 1", "exit 0"]
            .iter()
            .enumerate()
        {
            let _ = fs::remove_file(bound.seen("started"));
            chat_bound(&bound, WEBHOOK, tail);
            let (outcome, record) = chat_run(&mut world, &bound, &format!("record-{n}"));
            assert_eq!(outcome.err(), Some(Reason::EffectFailed), "{tail}");
            assert!(!Path::new(&record).exists(), "{tail}: a record was written");
            assert_eq!(bound.read_seen("started"), "started\n", "{tail}");
        }
    }

    /// Every file under `dir`, read whole.
    fn every_file(dir: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                every_file(&path, out);
            } else {
                out.push((path.clone(), fs::read(&path).unwrap()));
            }
        }
    }

    /// S-04.5 (the monitor's side): after a chat run that posted and one whose tool echoed the
    /// webhook back and so failed, no part of the webhook URL is in the record, its salt, its
    /// presentations, the receipt, the run's result or any chain link.
    #[test]
    fn connectors_s_04_5_monitor_no_part_of_the_webhook_is_in_anything_the_run_writes() {
        let _one = locked();
        let mut world = chat_world("s-04-5");
        let bound = Bound::new("s-04-5-chat");
        chat_bound(&bound, WEBHOOK, "echo discord:1234");
        let (posted, _) = chat_run(&mut world, &bound, "record");
        let posted = posted.unwrap();
        chat_bound(&bound, WEBHOOK, "cat < /proc/self/fd/3; exit 0");
        let (echoed, _) = chat_run(&mut world, &bound, "echoed");
        assert_eq!(echoed.err(), Some(Reason::EffectFailed));
        assert!(
            bound.read_seen("fd3").contains(WEBHOOK),
            "the tool had the webhook"
        );
        let mut written = Vec::new();
        every_file(&world.chain.root, &mut written);
        assert!(written.iter().any(|(p, _)| p.ends_with("record")));
        assert!(
            written
                .iter()
                .any(|(p, _)| p.ends_with("ledger/00003.json"))
        );
        written.push((
            PathBuf::from("receipt"),
            posted.effects[0].receipt.clone().into_bytes(),
        ));
        written.push((PathBuf::from("result"), unhex(&posted.result_hex).unwrap()));
        for (path, bytes) in &written {
            let text = String::from_utf8_lossy(bytes);
            for part in std::iter::once(WEBHOOK).chain(WEBHOOK_PARTS) {
                assert!(!text.contains(part), "{}", path.display());
            }
        }
    }

    /// Writes the chat golden record: run once with `--ignored` in a `test-trust` build, after
    /// `hyalos-verify` is built with `test-trust`, then committed. It reuses the golden version 5 key
    /// set and makes no key, runs in a world and chain of its own, and writes only `chat.record`, its
    /// `.salt`, `.attest` and `.report`, and `chat-replies/`.
    #[test]
    #[ignore = "writes hyalos-os/audit/tests/golden/v5/chat.* and chat-replies/"]
    fn connectors_make_golden_chat() {
        let _one = locked();
        for name in [
            "provider-root.der",
            "provider-root.key",
            "notary.key",
            "notary.pub",
            "operator.key",
            "operator.pub",
            "log.key",
            "log.pub",
        ] {
            assert!(
                golden(name).exists(),
                "{name}: the golden version 5 key set is reused"
            );
        }
        let mut world = chat_world("golden-chat");
        let held = fs::read_to_string(golden("notary.pub")).unwrap();
        assert_eq!(held.trim(), world.signer, "notary.pub is not notary.key's");
        let bound = Bound::new("golden-chat");
        chat_bound(&bound, WEBHOOK, "echo discord:1234");
        let (outcome, record) = chat_run(&mut world, &bound, "chat.record");
        let t = outcome.unwrap();
        assert_eq!(t.effects[0].receipt, "discord:1234");
        fs::copy(&record, golden("chat.record")).unwrap();
        fs::copy(format!("{record}.salt"), golden("chat.record.salt")).unwrap();
        copy_dir(
            Path::new(&format!("{record}.attest")),
            &golden("chat.record.attest"),
        );
        copy_dir(&world.chain.root.join("ledger"), &golden("chat-replies"));
        let output = verify_golden(
            &golden("chat.record"),
            &golden("chat-replies"),
            &micropython(),
        );
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        fs::write(golden("chat.record.report"), &output.stdout).unwrap();
        let mut written = Vec::new();
        every_file(&golden(""), &mut written);
        written.sort();
        for (path, bytes) in written {
            let name = path.strip_prefix(golden("")).unwrap().display().to_string();
            if name.starts_with("chat") {
                println!("{name} {}", sha(&bytes));
            }
        }
    }

    // Slice 10: the advisories task on the stand-in model and the stand-in Discord tool.

    /// The committed `fetched.input`'s whole files, then its first `n` data records.
    fn advisories_inputs(n: usize) -> Vec<Vec<u8>> {
        let path = hyalos_os("tasks/advisories/fetched.input");
        let records = crate::inputs::read_inputs(path.to_str().unwrap())
            .unwrap_or_else(|_| panic!("fetched.input is not framed inputs"));
        records[..3 + n].to_vec()
    }

    /// A world for the advisories task, whose stand-in provider answers every question `patch-now`.
    fn advisories_world(label: &str) -> GoldenWorld {
        let discarded = env::temp_dir().join(format!(
            "hyalos-golden-root-{label}-{}.der",
            std::process::id()
        ));
        let world = GoldenWorld::with_controls(label, &discarded, &["--answer", r#""patch-now""#]);
        let _ = fs::remove_file(&discarded);
        world
    }

    /// S-09.3.e1: the connector's inputs with three data records, the stand-in model and the
    /// stand-in Discord tool. Each record's question is asked, the tool is started once with the
    /// summary, the record holds exactly one chat effect, and the run finishes.
    #[test]
    fn connectors_s_09_3_e1_monitor_three_records_three_questions_one_summary_posted() {
        let _one = locked();
        let mut world = advisories_world("s-09-3-e1");
        let bound = Bound::new("s-09-3-e1-chat");
        chat_bound(&bound, WEBHOOK, "echo discord:1234");
        let inputs = advisories_inputs(3);
        let ids: Vec<String> = inputs[3..]
            .iter()
            .map(|r| String::from_utf8(r.clone()).unwrap())
            .map(|r| r.split('\t').next().unwrap().to_string())
            .collect();
        let mut distinct: Vec<String> = Vec::new();
        for id in ids {
            if !distinct.contains(&id) {
                distinct.push(id);
            }
        }
        let tool = bound.prepare("[1]").unwrap();
        assert!(tool.is_some(), "kind 1 was not prepared");
        let record = world.chain.path("record");
        let guest = fs::read(micropython()).unwrap();
        let t = world
            .run_live_with(&guest, inputs.clone(), &record, tool)
            .unwrap();
        assert_eq!(t.answers.len(), 3, "each record was asked once");
        assert!(t.answers.iter().all(|a| a.label == 0), "not patch-now");
        for (answer, data) in t.answers.iter().zip(&inputs[3..]) {
            let text = String::from_utf8(data.clone()).unwrap();
            let fields: Vec<&str> = text.split('\t').collect();
            let question = format!("{} {}", fields[0], fields[4]);
            assert_eq!(answer.question_sha256, sha(question.as_bytes()));
        }
        let summary = format!(
            "patch-now: 3\npatch-this-week: 0\ntrack: 0\npatch-now ids:\n{}",
            distinct
                .iter()
                .map(|id| format!("{id}\n"))
                .collect::<String>()
        );
        assert_eq!(t.effects.len(), 1);
        assert_eq!(t.effects[0].kind, hyalos_audit::CHAT);
        assert_eq!(t.effects[0].body_hex, hex(summary.as_bytes()));
        assert_eq!(t.effects[0].receipt, "discord:1234");
        assert_eq!(bound.read_seen("started"), "started\n");
        assert_eq!(bound.read_seen("stdin"), summary);
        assert_eq!(unhex(&t.result_hex).unwrap(), b"ok 3");
        assert_eq!(read_transcript(&fs::read(&record).unwrap()).unwrap(), t);
    }

    /// S-09.4.e1 (a live run): the committed `fetched.input` with one data record more than
    /// `accepts.records` is refused `InputLimit` before the guest loads: no question, no tool
    /// start, no record.
    #[test]
    fn connectors_s_09_4_e1_monitor_a_live_run_past_accepts_is_input_limit_and_posts_nothing() {
        let _one = locked();
        let mut world = advisories_world("s-09-4-e1");
        let bound = Bound::new("s-09-4-e1-chat");
        chat_bound(&bound, WEBHOOK, "echo discord:1234");
        let contract = hyalos_audit::Contract::parse(
            &fs::read(hyalos_os("tasks/advisories/contract")).unwrap(),
        )
        .unwrap();
        let mut inputs = advisories_inputs(contract.records as usize);
        inputs.push(inputs[3].clone());
        let tool = bound.prepare("[1]").unwrap();
        let record = world.chain.path("record");
        let guest = fs::read(micropython()).unwrap();
        let outcome = world.run_live_with(&guest, inputs, &record, tool);
        assert_eq!(outcome.err(), Some(Reason::InputLimit));
        assert!(!Path::new(&record).exists(), "a record was written");
        assert_eq!(bound.read_seen("started"), "", "the tool was started");
    }
}

// Slice 5 of docs/plans/hyalos-kernel-engine: the monitor as the engine starts it, given its ledger
// directory and its descriptors (C9). No run here needs KVM or reaches the public log.

use crate::live::Handed;
use crate::live::engine_tests::{AT_OPENSSL, Engine, refusal};
use crate::live::switch::inheritable;

/// A FIFO at a path that must never be opened, and a thread blocked opening it for writing: the
/// kernel wakes that thread when anything opens the FIFO for reading, however briefly.
pub(crate) struct Probe {
    path: PathBuf,
    waiting: std::thread::JoinHandle<()>,
}

impl Probe {
    pub(crate) fn new(path: &Path) -> Self {
        let made = Command::new("mkfifo").arg(path).status();
        assert!(
            made.is_ok_and(|status| status.success()),
            "mkfifo is needed"
        );
        let (send, receive) = std::sync::mpsc::channel();
        let at = path.to_path_buf();
        let waiting = std::thread::spawn(move || {
            send.send(fs::read_link("/proc/thread-self").unwrap())
                .unwrap();
            let _ = fs::OpenOptions::new().write(true).open(at);
        });
        let stat = Path::new("/proc")
            .join(receive.recv().unwrap())
            .join("stat");
        let blocked = (0..250).any(|_| {
            std::thread::sleep(Duration::from_millis(20));
            fs::read_to_string(&stat).is_ok_and(|text| {
                text.rsplit(')')
                    .next()
                    .is_some_and(|rest| rest.trim_start().starts_with('S'))
            })
        });
        assert!(blocked, "the probe's thread never waited in open");
        Self {
            path: path.to_path_buf(),
            waiting,
        }
    }

    /// Fails if anything opened the FIFO while the thread waited, after waking the thread itself.
    pub(crate) fn assert_unopened(self) {
        use std::os::unix::fs::OpenOptionsExt;
        std::thread::sleep(Duration::from_millis(100));
        let opened = self.waiting.is_finished();
        let reader = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&self.path);
        self.waiting.join().unwrap();
        drop(reader);
        assert!(!opened, "{} was opened", self.path.display());
    }
}

/// 5.1: a named descriptor that is not open, not a regular file, not a number above 2, or named
/// by two variables, refuses the run with exit 1 before anything starts, as does a descriptor named
/// with no ledger directory. The same file named once is taken.
#[test]
fn engine_5_1_monitor_side_a_named_descriptor_that_is_not_an_open_regular_file_is_refused() {
    use std::os::fd::AsRawFd;
    let engine = Engine::new("5-1");
    let directory = inheritable(&fs::File::open(&engine.dir).unwrap());
    let model = inheritable(&engine.file("model"));
    let (directory_fd, model_fd) = (
        directory.as_raw_fd().to_string(),
        model.as_raw_fd().to_string(),
    );
    for vars in [
        vec![("HYALOS_MODEL_FD", "999".to_string())],
        vec![("HYALOS_TRANSPORT_FD", directory_fd)],
        vec![("HYALOS_BINDINGS_FD", "2".to_string())],
        vec![("HYALOS_EFFECT_FD", "x".to_string())],
        vec![
            ("HYALOS_MODEL_FD", model_fd.clone()),
            ("HYALOS_TRANSPORT_FD", model_fd.clone()),
        ],
    ] {
        let output = engine.run(&vars, false);
        assert_eq!(output.status.code(), Some(1), "{vars:?}");
        assert_eq!(
            refusal(&output),
            "refused: a descriptor the engine named is not an open regular file",
            "{vars:?}"
        );
        assert_eq!(engine.seen("args"), "", "openssl was started");
    }
    let unnamed = [
        ("HYALOS_LEDGER_DIR", String::new()),
        ("HYALOS_MODEL_FD", model_fd.clone()),
    ];
    let output = engine.run(&unnamed, false);
    assert_eq!(
        refusal(&output),
        "refused: a descriptor is named with no ledger directory"
    );
    let output = engine.run(&[("HYALOS_MODEL_FD", model_fd)], false);
    drop((directory, model));
    assert_eq!(refusal(&output), AT_OPENSSL);
}

/// 5.3: with `HYALOS_LEDGER_DIR` the ledger is `<dir>/ledger-key.pem` and `<dir>/ledger`, and
/// `HOME` is not read: with no `HOME` at all the run reaches the ledger and stops at the stand-in
/// `openssl`, before the public log. A ledger directory with no key does not open, and no key is
/// made.
#[test]
fn engine_5_3_monitor_side_the_ledger_is_the_engines_directory_and_no_key_is_made() {
    let engine = Engine::new("5-3");
    let output = engine.run(&[], false);
    assert_eq!(refusal(&output), AT_OPENSSL);
    let key = engine.dir.join("ledger/ledger-key.pem");
    assert_eq!(
        engine.seen("args"),
        format!("pkey\n-in\n{}\n-pubout\n", key.display())
    );
    assert!(
        !engine.dir.join("run/ledger").exists(),
        "a hand run's ledger"
    );
    fs::remove_file(&key).unwrap();
    fs::remove_file(engine.dir.join("seen/args")).unwrap();
    let output = engine.run(&[], false);
    assert_eq!(refusal(&output), "refused: cannot open the ledger");
    assert_eq!(engine.seen("args"), "", "openssl was started");
    assert!(!key.exists(), "a key was made");
}

/// S-09.4.e2: a hand `live` run, given no engine variable, keeps today's defaults: no session of
/// its own, the ledger `ledger` where it starts, and the key
/// `~/.config/hyalos-spike/ledger-key.pem`, made on first use. The stand-in `openssl` fails to
/// make it, so the run stops there; with no `HOME` it stops where it always has.
#[test]
fn engine_s_09_4_e2_monitor_side_a_hand_run_keeps_the_hyalos_spike_defaults() {
    let engine = Engine::new("s-09-4-e2");
    let home = engine.dir.join("home");
    let hand = [
        ("HYALOS_LEDGER_DIR", String::new()),
        ("HOME", home.display().to_string()),
    ];
    let output = engine.run(&hand, false);
    assert_eq!(refusal(&output), "refused: cannot open the ledger");
    let key = home.join(".config/hyalos-spike/ledger-key.pem");
    assert_eq!(
        engine.seen("args"),
        format!(
            "genpkey\n-algorithm\nEC\n-pkeyopt\nec_paramgen_curve:P-256\n-out\n{}\n",
            key.display()
        )
    );
    assert!(engine.dir.join("run/ledger").is_dir());
    assert_ne!(
        engine.seen("session"),
        engine.seen("pid"),
        "a hand run made a session"
    );
    let output = engine.run(&[("HYALOS_LEDGER_DIR", String::new())], false);
    assert_eq!(refusal(&output), "refused: no home");
}

/// Kind `0`'s run of `github_run`, with its bindings line and credential handed as the engine
/// hands them: the line alone in a file of its own, naming `named` as the credential's path, and
/// the token opened from another path.
fn handed_effect(bound: &Bound, named: &Path) -> Result<Transcript, Reason> {
    bound.github_tool(RECEIPT);
    let line = bound.dir.join("handed-bindings");
    let text = format!("0 owner/repo#7 {}\n", named.display());
    write_mode(&line, text.as_bytes(), 0o600);
    let token = bound.dir.join("handed-token");
    write_mode(&token, format!("{TOKEN}\n").as_bytes(), 0o600);
    let mut handed = Handed {
        ledger: PathBuf::new(),
        bindings: Some(fs::File::open(&line).unwrap()),
        effect: Some(fs::File::open(&token).unwrap()),
        model: None,
        transport: None,
    };
    let contract = Contract::parse(&granting("[0]")).unwrap();
    let tool = crate::bindings::prepare_handed(&contract, &mut handed, &bound.tools()).unwrap();
    assert!(tool.is_some() && handed.bindings.is_none() && handed.effect.is_none());
    effect_run(bound, "[0]", hyalos_audit::NOTIFY, b"body", tool).0
}

/// Made-up keys the monitor holds for `ask`.
const MODEL_SECRET: &str = "MODEL-madeUpCredential-0123456789\n";
const TRANSPORT_SECRET: &str = "TRANSPORT-madeUpKey-0123456789\n";

/// One question through a stand-in `ask` that, before any read, notes the offset of its
/// descriptors 3 and 4 and what they are, then its environment and its arguments, and refuses.
/// The monitor holds a model credential and a transport key handed as the engine hands them, and
/// its settings name a transport key path, as a hand run's would.
fn handed_ask(bound: &Bound) -> Reason {
    let seen = |name: &str| bound.seen(name).display().to_string();
    let tool = bound.dir.join("ask");
    let script = format!(
        "#!/bin/sh\nPATH=/usr/bin:/bin\n\
         for n in 3 4; do\n\
         pos=\n\
         while read -r key value; do [ \"$key\" = pos: ] && pos=$value; done < /proc/self/fdinfo/$n\n\
         echo \"$n $pos\" >> '{pos}'\n\
         readlink /proc/$$/fd/$n >> '{targets}'\n\
         done\n\
         tr '\\0' '\\n' < /proc/$$/environ > '{env}'\n\
         tr '\\0' '\\n' < /proc/$$/cmdline > '{args}'\n\
         cat > /dev/null\n\
         echo provider\n\
         exit 1",
        pos = seen("ask-pos"),
        targets = seen("ask-targets"),
        env = seen("ask-env"),
        args = seen("ask-args"),
    );
    crate::bindings_tests::write_program(&tool, script.as_bytes(), 0o700);
    let model = bound.dir.join("model.key");
    write_mode(&model, MODEL_SECRET.as_bytes(), 0o600);
    let transport = bound.dir.join("transport.key");
    write_mode(&transport, TRANSPORT_SECRET.as_bytes(), 0o600);
    let attest = Attest {
        tool: tool.display().to_string(),
        dir: bound.seen("record.attest").display().to_string(),
        settings: vec![(
            "HYALOS_OPERATOR_TRANSPORT_KEY".to_string(),
            transport.display().to_string(),
        )],
    };
    let mut handed = Handed {
        ledger: PathBuf::new(),
        bindings: None,
        effect: None,
        model: Some(fs::File::open(&model).unwrap()),
        transport: Some(fs::File::open(&transport).unwrap()),
    };
    let mut live = Live::new(Some(attest), None, None).handing(Some(&mut handed));
    live.bind(INTENT.as_bytes(), Some(0));
    live.infer(b"A question", 0).unwrap_err()
}

/// S-03.6.e2 (the monitor's side): the effect tool and `ask` each find what the monitor was handed
/// on their own descriptors, at offset 0 before their first read, so the monitor never read it.
/// That no line this slice adds to `live.rs`, `main.rs` or `bindings.rs` reads a credential
/// descriptor is Verify command 9's grep.
#[test]
fn engine_s_03_6_e2_monitor_side_each_tool_finds_its_handed_descriptor_unread() {
    let bound = Bound::new("engine-s-03-6-e2");
    let named = bound.config().join("github.token");
    assert_eq!(handed_effect(&bound, &named).unwrap().effects.len(), 1);
    assert_eq!(bound.read_seen("pos"), "0\n");
    assert_eq!(bound.read_seen("fd3"), format!("{TOKEN}\n"));
    assert_eq!(handed_ask(&bound), Reason::ProviderRefused);
    assert_eq!(bound.read_seen("ask-pos"), "3 0\n4 0\n");
    let targets = bound.read_seen("ask-targets");
    let targets: Vec<&str> = targets.lines().collect();
    assert!(
        targets.len() == 2
            && targets[0].ends_with("/model.key")
            && targets[1].ends_with("/transport.key"),
        "{targets:?}"
    );
}

/// S-04.2.e1 (the monitor's side): `ask` is told descriptor numbers only. Its environment and
/// arguments hold no byte of the model credential or the transport key, and the transport key's
/// path, though in the settings, is not passed on.
#[test]
fn engine_s_04_2_e1_monitor_side_ask_gets_numbers_not_credentials_or_a_key_path() {
    let bound = Bound::new("engine-s-04-2-e1");
    assert_eq!(handed_ask(&bound), Reason::ProviderRefused);
    let env = bound.read_seen("ask-env");
    assert!(env.lines().any(|line| line == "HYALOS_MODEL_FD=3"), "{env}");
    assert!(
        env.lines().any(|line| line == "HYALOS_TRANSPORT_FD=4"),
        "{env}"
    );
    assert!(!env.contains("HYALOS_OPERATOR_TRANSPORT_KEY"), "{env}");
    let args = bound.read_seen("ask-args");
    let tool = bound.dir.join("ask").display().to_string();
    assert!(args.lines().any(|line| line == tool), "{args}");
    // A failure names which value leaked by its place in the list, never the value itself.
    for (place, seen) in [("environment", env), ("arguments", args)] {
        for (which, secret) in [
            MODEL_SECRET.trim(),
            TRANSPORT_SECRET.trim(),
            "madeUp",
            "transport.key",
            "model.key",
        ]
        .into_iter()
        .enumerate()
        {
            assert!(!seen.contains(secret), "value {which} is in ask's {place}");
        }
    }
}

/// 5.5 (ADR-011): with the effect credential handed, the monitor never opens the credential path
/// its bindings line names, here a FIFO a thread waits on: the effect is posted with the handed
/// token, and the thread is still waiting when the run has ended.
#[test]
fn engine_5_5_monitor_side_the_bindings_lines_credential_path_is_never_opened() {
    let bound = Bound::new("engine-5-5");
    let probe = Probe::new(&bound.config().join("github.token"));
    let outcome = handed_effect(&bound, &probe.path);
    probe.assert_unopened();
    assert_eq!(outcome.unwrap().effects[0].receipt, RECEIPT);
    assert_eq!(bound.read_seen("fd3"), format!("{TOKEN}\n"));
}

/// The attested-call settings with the notary's four values and the tool, and with the transport
/// key's path besides.
const ENGINE_SETTINGS: [&str; 5] = [
    "HYALOS_ATTEST",
    "HYALOS_NOTARY_ADDRESS",
    "HYALOS_NOTARY_TRANSPORT_PUBLIC",
    "HYALOS_NOTARY_SIGNER_PUBLIC",
    "HYALOS_NOTARY_AUTHORISATION",
];
const HAND_SETTINGS: [&str; 6] = [
    "HYALOS_ATTEST",
    "HYALOS_NOTARY_ADDRESS",
    "HYALOS_NOTARY_TRANSPORT_PUBLIC",
    "HYALOS_NOTARY_SIGNER_PUBLIC",
    "HYALOS_NOTARY_AUTHORISATION",
    "HYALOS_OPERATOR_TRANSPORT_KEY",
];

/// An environment in which exactly `names` are set, each to a made-up value.
fn given(names: &'static [&'static str]) -> impl Fn(&str) -> Option<String> {
    move |name: &str| names.contains(&name).then(|| format!("value of {name}"))
}

/// 5.6: in engine mode the attested-call settings take the notary's four values from the
/// environment and need no `HYALOS_OPERATOR_TRANSPORT_KEY`, which is not passed on even when set;
/// `ask` gets the transport key on descriptor 4, unread. A hand run keeps the five-name check.
#[test]
fn engine_5_6_monitor_side_engine_settings_need_four_notary_names_and_the_key_comes_on_4() {
    let engine = Attest::from_vars("record", true, given(&ENGINE_SETTINGS)).expect("four names");
    let names: Vec<&str> = engine
        .settings
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ENGINE_SETTINGS[1..]);
    assert_eq!(engine.settings[0].1, "value of HYALOS_NOTARY_ADDRESS");
    assert_eq!(engine.dir, "record.attest");
    let with_path = Attest::from_vars("record", true, given(&HAND_SETTINGS)).unwrap();
    assert_eq!(with_path.settings.len(), 4);
    assert!(Attest::from_vars("record", false, given(&ENGINE_SETTINGS)).is_none());
    let hand = Attest::from_vars("record", false, given(&HAND_SETTINGS)).unwrap();
    assert_eq!(hand.settings.len(), 5);
    let bound = Bound::new("engine-5-6");
    assert_eq!(handed_ask(&bound), Reason::ProviderRefused);
    assert_eq!(bound.read_seen("ask-pos").lines().nth(1), Some("4 0"));
    let targets = bound.read_seen("ask-targets");
    assert!(
        targets
            .lines()
            .nth(1)
            .is_some_and(|t| t.ends_with("/transport.key"))
    );
    let env = bound.read_seen("ask-env");
    assert!(env.lines().any(|line| line == "HYALOS_TRANSPORT_FD=4"));
}
