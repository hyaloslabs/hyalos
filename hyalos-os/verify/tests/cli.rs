//! `hyalos-verify` as a customer runs it. Tests that need the stand-in log say so and skip in a
//! build without `test-trust`. CI runs them with it.

use hyalos_audit::{
    AuditInputs, Audited, LogSource, PlainFiles, STAND_IN_BUILD, Verdict, Verifier, audit_report,
    check, sha,
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

const SLICE5: &str = "evidence/out/two-machines-slice5";
const CANARY: &str = "evidence/out/two-machines-canary";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn at(path: &str) -> String {
    root().join(path).display().to_string()
}

fn stand_in(test: &str) -> bool {
    if !STAND_IN_BUILD {
        eprintln!("skipped: {test} needs the test-trust feature");
    }
    STAND_IN_BUILD
}

struct Temp(PathBuf);

impl Temp {
    fn new(label: &str) -> Self {
        let dir = env::temp_dir().join(format!("hyalos-verify-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }

    /// A copy of the canary record and its attestations.
    fn canary(&self) -> String {
        let record = self.path("record.json");
        fs::copy(at(&format!("{CANARY}/record.json")), &record).unwrap();
        fs::copy(
            at(&format!("{CANARY}/record.json.salt")),
            self.path("record.json.salt"),
        )
        .unwrap();
        fs::create_dir_all(self.path("record.json.attest")).unwrap();
        for file in fs::read_dir(at(&format!("{CANARY}/record.json.attest"))).unwrap() {
            let file = file.unwrap();
            fs::copy(
                file.path(),
                self.0.join("record.json.attest").join(file.file_name()),
            )
            .unwrap();
        }
        record
    }

    /// A copy of the committed links and their stored replies.
    fn ledger(&self) -> String {
        let dir = self.path("ledger");
        fs::create_dir_all(&dir).unwrap();
        for file in fs::read_dir(at("evidence/ledger")).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), self.0.join("ledger").join(file.file_name())).unwrap();
        }
        dir
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// One check of `record`, with the committed keys and a stand-in log of `log`.
struct Check {
    record: String,
    links: String,
    log: String,
    operator: String,
    notary: String,
    guest: Option<String>,
    legacy: bool,
}

impl Check {
    fn of(record: String, links: String) -> Self {
        Self {
            record,
            log: links.clone(),
            links,
            operator: at(&format!("{SLICE5}/operator.pub")),
            notary: at(&format!("{CANARY}/notary.pub")),
            guest: Some(at("guest/digest.wasm")),
            legacy: false,
        }
    }

    fn canary() -> Self {
        Self::of(at(&format!("{CANARY}/record.json")), at("evidence/ledger"))
    }

    fn run(&self) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_hyalos-verify"));
        command
            .arg(&self.record)
            .arg(&self.links)
            .args(["--operator-public", &self.operator])
            .args(["--notary-public", &self.notary])
            .env_clear()
            .env("PATH", env::var("PATH").unwrap())
            .env("HOME", "/nonexistent")
            .env("HYALOS_TRUST_LOG_DIR", &self.log)
            .env("HYALOS_TRUST_LOG_KEY", at("audit/tests/golden/log.pub"))
            .stdin(Stdio::null());
        if let Some(guest) = &self.guest {
            command.args(["--guest", guest]);
        }
        if self.legacy {
            command.arg("--legacy-v1");
        }
        command.output().unwrap()
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).trim().to_string()
}

fn no_pass(output: &Output) {
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        !text
            .lines()
            .any(|l| l.starts_with("audit passed") || l.starts_with("legacy audit passed")),
        "{text}"
    );
    assert!(output.stdout.is_empty(), "a refusal prints no report");
}

fn expect(output: &Output, code: i32, says: &str) {
    assert_eq!(output.status.code(), Some(code), "{}", stderr(output));
    no_pass(output);
    let word = if code == 1 {
        "refused: "
    } else {
        "inconclusive: "
    };
    assert!(stderr(output).starts_with(word), "{}", stderr(output));
    assert!(stderr(output).contains(says), "{}", stderr(output));
}

#[test]
fn s_03_1_every_committed_record_gives_its_golden_report() {
    if !stand_in("s_03_1") {
        return;
    }
    for (dir, notary, legacy) in [
        ("two-machines", SLICE5, true),
        ("two-machines-slice5", SLICE5, true),
        (
            "two-machines-record",
            "evidence/out/two-machines-record",
            false,
        ),
        ("two-machines-canary", CANARY, false),
    ] {
        let mut one = Check::of(
            at(&format!("evidence/out/{dir}/record.json")),
            at("evidence/ledger"),
        );
        one.notary = at(&format!("{notary}/notary.pub"));
        one.legacy = legacy;
        let output = one.run();
        assert_eq!(output.status.code(), Some(0), "{dir}: {}", stderr(&output));
        let golden = fs::read(at(&format!(
            "audit/tests/golden/evidence-out-{dir}-record.json.report"
        )))
        .unwrap();
        assert_eq!(output.stdout, golden, "{dir}");
    }
    // The golden version 5 records, under their own stand-in key set (Slice 9).
    for (name, _, replies) in V5_GOLDEN {
        let output = v5_golden(name, replies);
        assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
        let golden = fs::read(format!("{}.report", v5_at(name))).unwrap();
        assert_eq!(output.stdout, golden, "{name}");
    }
}

// Slice 9 of docs/plans/hyalos-kernel-capsules: the golden version 5 set, its key set committed
// under `audit/tests/golden/v5/` and trusted only by a `test-trust` build (ADR-023, ADR-025,
// ADR-026 of the pack).

/// The golden version 5 records, the guest each replays on, and the directory of its world's
/// links. The chat record (Slice 8 of docs/plans/hyalos-kernel-connectors) was made in a world of
/// its own, so its links are in `chat-replies`.
const V5_GOLDEN: [(&str, &str, &str); 3] = [
    (
        "triage.record",
        "../spikes/438/guests/micropython.wasm",
        "replies",
    ),
    ("digest.record", "guest/digest-v5.wasm", "replies"),
    (
        "chat.record",
        "../spikes/438/guests/micropython.wasm",
        "chat-replies",
    ),
];

/// Python ADR-008's statement, copied from its source, both clauses (ADR-009 of the pack).
const RUNTIME_LIMIT_LITERAL: &str = "the record proves what the runtime computed from these inputs under this contract; it does not prove the script ran as its source reads, since hostile data may, through the runtime or its limits, have chosen the labels asked, the notification's body or the result, within the contract's grants.";

/// The last line of every version 5 report (ADR-007 of `docs/plans/hyalos-kernel-connectors`).
const SOURCE_LIMIT_LITERAL: &str = "not proven: the record does not show that its inputs came from their source, or that its effect was delivered";

fn v5_at(name: &str) -> String {
    at(&format!("audit/tests/golden/v5/{name}"))
}

/// The test-trust `hyalos-verify` on a golden version 5 record, its links in `replies`: the golden
/// v5 operator, notary and log keys, a copy of its stored replies, and the stand-in provider's root
/// and name. Never `golden/log.pub`, which stays the version 1 to 4 records' log key.
fn v5_golden(name: &str, replies_dir: &str) -> Output {
    let guest = V5_GOLDEN.iter().find(|(n, _, _)| *n == name).unwrap().1;
    // Tests running at once each take a directory of their own.
    static CALLS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let temp = Temp::new(&format!("v5-{name}-{call}"));
    let replies = temp.path("replies");
    fs::create_dir_all(&replies).unwrap();
    for file in fs::read_dir(v5_at(replies_dir)).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), temp.0.join("replies").join(file.file_name())).unwrap();
    }
    Command::new(env!("CARGO_BIN_EXE_hyalos-verify"))
        .arg(v5_at(name))
        .arg(v5_at(replies_dir))
        .args(["--operator-public", &v5_at("operator.pub")])
        .args(["--notary-public", &v5_at("notary.pub")])
        .args(["--guest", &at(guest)])
        .env_clear()
        .env("PATH", env::var("PATH").unwrap())
        .env("HOME", "/nonexistent")
        .env("HYALOS_TRUST_LOG_DIR", &replies)
        .env("HYALOS_TRUST_LOG_KEY", at("audit/tests/golden/v5/log.pub"))
        .env("HYALOS_TRUST_ROOT", v5_at("provider-root.der"))
        .env("HYALOS_TRUST_SERVER_NAME", "provider.test")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// A golden version 5 report is byte for byte the committed one, and holds the statement once, on
/// one line.
fn v5_report_carries_the_limit(test: &str, name: &str) {
    if !stand_in(test) {
        return;
    }
    let output = v5_golden(name, "replies");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let golden = fs::read(format!("{}.report", v5_at(name))).unwrap();
    assert_eq!(output.stdout, golden);
    let text = String::from_utf8(golden).unwrap();
    assert_eq!(
        text.lines().filter(|l| *l == RUNTIME_LIMIT_LITERAL).count(),
        1
    );
    assert_eq!(text.matches("the record proves what").count(), 1);
}

#[test]
fn capsules_s_06_5_e1_the_golden_triage_record_passes_audit() {
    if !stand_in("capsules_s_06_5_e1") {
        return;
    }
    let output = v5_golden("triage.record", "replies");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.starts_with("audit passed\n"), "{report}");
    assert!(
        report.contains("proven: all 40 answers were attested"),
        "{report}"
    );
}

#[test]
fn capsules_s_10_1_e1_triage_v5_report_carries_the_limit() {
    v5_report_carries_the_limit("capsules_s_10_1_e1", "triage.record");
}

#[test]
fn capsules_s_10_1_e2_digest_v5_report_carries_the_limit() {
    v5_report_carries_the_limit("capsules_s_10_1_e2", "digest.record");
}

#[test]
fn capsules_s_10_2_e1_older_reports_unchanged() {
    if !stand_in("capsules_s_10_2_e1") {
        return;
    }
    for (dir, notary, legacy) in [
        ("two-machines", SLICE5, true),
        ("two-machines-slice5", SLICE5, true),
        (
            "two-machines-record",
            "evidence/out/two-machines-record",
            false,
        ),
        ("two-machines-canary", CANARY, false),
    ] {
        let mut one = Check::of(
            at(&format!("evidence/out/{dir}/record.json")),
            at("evidence/ledger"),
        );
        one.notary = at(&format!("{notary}/notary.pub"));
        one.legacy = legacy;
        let output = one.run();
        assert_eq!(output.status.code(), Some(0), "{dir}: {}", stderr(&output));
        let golden = fs::read(at(&format!(
            "audit/tests/golden/evidence-out-{dir}-record.json.report"
        )))
        .unwrap();
        assert_eq!(output.stdout, golden, "{dir}");
        let text = String::from_utf8(golden).unwrap();
        assert!(
            !text.contains("the record proves what the runtime computed"),
            "{dir}"
        );
    }
}

#[test]
fn connectors_s_07_1_e2_every_golden_v5_report_ends_with_the_source_limit_once() {
    if !stand_in("connectors_s_07_1_e2") {
        return;
    }
    for (name, _, replies) in V5_GOLDEN {
        let output = v5_golden(name, replies);
        assert_eq!(output.status.code(), Some(0), "{name}: {}", stderr(&output));
        let golden = fs::read(format!("{}.report", v5_at(name))).unwrap();
        assert_eq!(output.stdout, golden, "{name}");
        let text = String::from_utf8(golden).unwrap();
        // Last, right after `RUNTIME_LIMIT`, and nowhere else.
        assert!(
            text.ends_with(&format!(
                "\n{RUNTIME_LIMIT_LITERAL}\n{SOURCE_LIMIT_LITERAL}\n"
            )),
            "{name}: {text}"
        );
        assert_eq!(text.matches(SOURCE_LIMIT_LITERAL).count(), 1, "{name}");
    }
}

#[test]
fn connectors_s_07_2_e1_older_reports_are_the_committed_ones_without_the_source_limit() {
    if !stand_in("connectors_s_07_2_e1") {
        return;
    }
    let mut versions = Vec::new();
    for (dir, notary, legacy) in [
        ("two-machines", SLICE5, true),
        ("two-machines-slice5", SLICE5, true),
        (
            "two-machines-record",
            "evidence/out/two-machines-record",
            false,
        ),
        ("two-machines-canary", CANARY, false),
    ] {
        let record = at(&format!("evidence/out/{dir}/record.json"));
        let read: serde_json::Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
        versions.push(read["version"].as_u64().unwrap_or(1));
        let mut one = Check::of(record, at("evidence/ledger"));
        one.notary = at(&format!("{notary}/notary.pub"));
        one.legacy = legacy;
        let output = one.run();
        assert_eq!(output.status.code(), Some(0), "{dir}: {}", stderr(&output));
        let golden = fs::read(at(&format!(
            "audit/tests/golden/evidence-out-{dir}-record.json.report"
        )))
        .unwrap();
        assert_eq!(output.stdout, golden, "{dir}");
        let text = String::from_utf8(golden).unwrap();
        assert!(!text.contains(SOURCE_LIMIT_LITERAL), "{dir}");
    }
    assert_eq!(versions, [1, 1, 2, 3]);
}

/// No version 4 record is committed, so the version gate is also held on the report itself.
#[test]
fn connectors_s_07_2_only_a_version_5_report_gains_the_source_limit() {
    let report = |version| {
        let audited = Audited {
            link: 2,
            links: 2,
            runs: 1,
            all_runs: 1,
            stand_in: true,
            intent: String::new(),
            window: (0, 0),
            version,
        };
        audit_report(&audited, 1, true, None, 0, None)
    };
    for version in 1..=4 {
        let text = report(version);
        assert!(!text.contains(RUNTIME_LIMIT_LITERAL), "{version}: {text}");
        assert!(!text.contains(SOURCE_LIMIT_LITERAL), "{version}: {text}");
    }
    assert_eq!(
        report(5),
        format!(
            "{}\n{RUNTIME_LIMIT_LITERAL}\n{SOURCE_LIMIT_LITERAL}",
            report(4)
        )
    );
}

/// 2.1 (design risk R10): without its last line, each golden version 5 report is byte for byte the
/// one committed before `SOURCE_LIMIT`, named by its SHA-256. A change that regenerates the golden
/// records also replaces these digests, since a report states times and attempts of its record.
#[test]
fn connectors_2_1_each_golden_v5_report_gained_only_the_source_limit() {
    for (name, before) in [
        (
            "triage.record",
            "fa09ef62a3e023e8b8e016fe8bbaf7e0a6a8ebe2ad532c6776f88a49fdcf783e",
        ),
        (
            "digest.record",
            "8d6e55ae3a03ddd74a30287d73b3189d22c46f524db6a381969681f86cf1ab4d",
        ),
    ] {
        let text = fs::read_to_string(format!("{}.report", v5_at(name))).unwrap();
        let old = text
            .strip_suffix(&format!("{SOURCE_LIMIT_LITERAL}\n"))
            .unwrap_or_else(|| panic!("{name}: {text}"));
        assert_eq!(sha(old.as_bytes()), before, "{name}");
    }
}

// Slice 8 of docs/plans/hyalos-kernel-connectors: the chat golden record, a stand-in chat run of
// the test-only chat task, made in a world of its own.

/// S-05.5: the chat record passes the verifier, and the verifier's code names no kind: not a kind's
/// constant, not the contract's grants and not the record's effects.
#[test]
fn connectors_s_05_5_verify_a_chat_record_passes_and_the_verifier_names_no_kind() {
    for file in fs::read_dir(root().join("verify/src")).unwrap() {
        let path = file.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        for word in ["NOTIFY", "CHAT", "may_touch", "EffectRecord"] {
            assert!(!text.contains(word), "{}: {word}", path.display());
        }
    }
    if !stand_in("connectors_s_05_5") {
        return;
    }
    let record: serde_json::Value =
        serde_json::from_slice(&fs::read(v5_at("chat.record")).unwrap()).unwrap();
    assert_eq!(record["version"], 5);
    assert_eq!(record["effects"][0]["kind"], 1);
    assert_eq!(record["effects"][0]["receipt"], "discord:1234");
    let output = v5_golden("chat.record", "chat-replies");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let report = String::from_utf8(output.stdout).unwrap();
    assert!(report.starts_with("audit passed\n"), "{report}");
    assert!(
        report.contains("proven: all 1 answers were attested"),
        "{report}"
    );
}

/// S-07.1.e1, at golden level for the stand-in chat record: its report is the committed one, and it
/// holds the source-and-delivery line once, last, after the runtime limit.
#[test]
fn connectors_s_07_1_e1_verify_the_chat_report_holds_the_source_limit_once() {
    if !stand_in("connectors_s_07_1_e1") {
        return;
    }
    let output = v5_golden("chat.record", "chat-replies");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let golden = fs::read(format!("{}.report", v5_at("chat.record"))).unwrap();
    assert_eq!(output.stdout, golden);
    let text = String::from_utf8(golden).unwrap();
    assert_eq!(
        text.lines().filter(|l| *l == SOURCE_LIMIT_LITERAL).count(),
        1,
        "{text}"
    );
    assert!(
        text.ends_with(&format!(
            "\n{RUNTIME_LIMIT_LITERAL}\n{SOURCE_LIMIT_LITERAL}\n"
        )),
        "{text}"
    );
}

#[test]
fn capsules_s_10_3_e1_a_test_trust_verifier_passes_the_golden_record() {
    if !stand_in("capsules_s_10_3_e1") {
        return;
    }
    let output = v5_golden("triage.record", "replies");
    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("test trust settings: the provider here is a stand-in")
    );
}

#[test]
fn capsules_s_02_5_e3_the_records_holding_presentations_keep_their_golden_reports() {
    if !stand_in("capsules_s_02_5_e3") {
        return;
    }
    // The committed real records with presentations, versions 2 and 3, after the template change:
    // each is rebuilt with today's template, so its report is byte for byte as before.
    for (dir, notary, version) in [
        ("two-machines-record", "evidence/out/two-machines-record", 2),
        ("two-machines-canary", CANARY, 3),
    ] {
        let record = at(&format!("evidence/out/{dir}/record.json"));
        let read: serde_json::Value = serde_json::from_slice(&fs::read(&record).unwrap()).unwrap();
        assert_eq!(read["version"], version, "{dir}");
        let presentations = fs::read_dir(format!("{record}.attest")).unwrap().count();
        assert!(presentations > 0, "{dir} holds no presentation");
        let mut one = Check::of(record, at("evidence/ledger"));
        one.notary = at(&format!("{notary}/notary.pub"));
        let output = one.run();
        assert_eq!(output.status.code(), Some(0), "{dir}: {}", stderr(&output));
        let golden = fs::read(at(&format!(
            "audit/tests/golden/evidence-out-{dir}-record.json.report"
        )))
        .unwrap();
        assert_eq!(output.stdout, golden, "{dir}");
    }
}

#[test]
fn s_03_1_e1_the_canary_record_matches_the_monitors_audit() {
    if !stand_in("s_03_1_e1") {
        return;
    }
    let one = Check::canary();
    let verified = one.run();
    assert_eq!(verified.status.code(), Some(0), "{}", stderr(&verified));
    let audited = Command::new(at("target/release/task-kernel"))
        .arg("audit")
        .arg(&one.record)
        .arg(&one.links)
        .args(["--operator-public", &one.operator])
        .args(["--notary-public", &one.notary])
        .args(["--guest", one.guest.as_ref().unwrap()])
        .env_clear()
        .env("PATH", env::var("PATH").unwrap())
        .env("HYALOS_TRUST_LOG_DIR", &one.log)
        .env("HYALOS_TRUST_LOG_KEY", at("audit/tests/golden/log.pub"))
        .output()
        .unwrap();
    assert_eq!(audited.status.code(), Some(0), "{}", stderr(&audited));
    assert_eq!(verified.stdout, audited.stdout);
}

#[test]
fn s_03_1_e2_a_version_1_record_without_the_option_is_refused_naming_it() {
    let mut one = Check::of(at(&format!("{SLICE5}/record.json")), at("evidence/ledger"));
    one.notary = at(&format!("{SLICE5}/notary.pub"));
    expect(&one.run(), 1, "--legacy-v1");
}

#[test]
fn s_03_3_e1_a_public_log_that_cannot_be_reached_is_inconclusive() {
    if !stand_in("s_03_3_e1") {
        return;
    }
    let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", closed.local_addr().unwrap());
    drop(closed);
    let inputs = AuditInputs {
        dir: Some(at("evidence/ledger")),
        operator: Some(at(&format!("{SLICE5}/operator.pub"))),
        notary: fs::read_to_string(at(&format!("{CANARY}/notary.pub")))
            .unwrap()
            .trim()
            .to_string(),
        legacy: false,
        guest: Some(at("guest/digest.wasm")),
    };
    let verdict = check(
        &at(&format!("{CANARY}/record.json")),
        &inputs,
        log_at(base),
        &Verifier::real(),
        &PlainFiles,
    );
    assert!(
        matches!(verdict, Verdict::Inconclusive(ref what) if what.contains("public log")),
        "{verdict:?}"
    );
}

fn log_at(base: String) -> LogSource {
    LogSource::public_at(base)
}

#[test]
fn s_03_3_e2_a_missing_key_file_is_inconclusive_naming_its_role() {
    let mut operator = Check::canary();
    operator.operator = "/nonexistent/operator.pub".to_string();
    expect(&operator.run(), 2, "operator's public key");
    let mut notary = Check::canary();
    notary.notary = "/nonexistent/notary.pub".to_string();
    expect(&notary.run(), 2, "notary's public key");
}

fn cargo_tree(args: &[&str]) -> String {
    let output = Command::new(env::var_os("CARGO").unwrap())
        .current_dir(root())
        .args(["tree", "--locked", "-p", "hyalos-verify"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", stderr(&output));
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn s_03_4_e1_the_dependency_tree_holds_no_task_running_code() {
    let tree = cargo_tree(&["-e", "normal", "--prefix", "none"]);
    assert!(tree.starts_with("hyalos-verify "), "{tree}");
    for line in tree.lines() {
        let name = line.split(' ').next().unwrap();
        assert!(
            ![
                "kvm-ioctls",
                "kvm-bindings",
                "tlsn",
                "tokio-rustls",
                "rcgen",
                "task-kernel"
            ]
            .contains(&name),
            "{line}"
        );
    }
}

#[test]
fn s_03_4_e2_the_source_has_no_live_kvm_or_signing_code() {
    for dir in ["verify/src", "audit/src", "attest-check/src"] {
        for file in fs::read_dir(at(dir)).unwrap() {
            let path = file.unwrap().path();
            let text = fs::read_to_string(&path).unwrap();
            for token in [
                "kvm_ioctls",
                "kvm_bindings",
                "kvm::",
                "Live",
                "\"-sign\"",
                "genpkey",
            ] {
                assert!(!text.contains(token), "{}: {token}", path.display());
            }
        }
    }
}

#[test]
fn local_3_2_no_release_selection_enables_test_trust() {
    let tree = cargo_tree(&["-e", "features"]);
    assert!(!tree.contains("test-trust"), "{tree}");
}

#[test]
fn s_03_6_e1_a_presentation_of_exactly_the_limit_proceeds_to_the_check() {
    if !stand_in("s_03_6_e1") {
        return;
    }
    let temp = Temp::new("s-03-6-e1");
    let record = temp.canary();
    fs::write(
        temp.path("record.json.attest/000.presentation"),
        vec![0u8; 1024 * 1024],
    )
    .unwrap();
    let output = Check::of(record, at("evidence/ledger")).run();
    expect(
        &output,
        1,
        "answer 0: the attestation is not the one the record names",
    );
}

#[test]
fn s_03_6_e2_a_presentation_over_the_limit_is_refused_naming_it() {
    if !stand_in("s_03_6_e2") {
        return;
    }
    let temp = Temp::new("s-03-6-e2");
    let record = temp.canary();
    fs::write(
        temp.path("record.json.attest/000.presentation"),
        vec![0u8; 1024 * 1024 + 1],
    )
    .unwrap();
    let output = Check::of(record, at("evidence/ledger")).run();
    expect(
        &output,
        1,
        "answer 0: the attestation is over its size limit",
    );
}

#[test]
fn s_03_6_every_local_input_over_its_limit_is_refused_before_parsing() {
    let temp = Temp::new("s-03-6-all");
    let large = |name: &str, size: u64| {
        let path = temp.path(name);
        fs::File::create(&path).unwrap().set_len(size).unwrap();
        path
    };
    let mut record = Check::canary();
    record.record = large("big-record", 16 * 1024 * 1024 + 1);
    expect(&record.run(), 1, "the record is over its size limit");
    let mut key = Check::canary();
    key.operator = large("big-operator", 4097);
    if STAND_IN_BUILD {
        expect(
            &key.run(),
            1,
            "the operator's public key is over its size limit",
        );
    }
    let mut notary = Check::canary();
    notary.notary = large("big-notary", 4097);
    expect(
        &notary.run(),
        1,
        "the notary's public key is over its size limit",
    );
    let mut guest = Check::canary();
    guest.guest = Some(large("big-guest", 16 * 1024 * 1024 + 1));
    expect(&guest.run(), 1, "the guest is over its size limit");
    if STAND_IN_BUILD {
        let copy = Temp::new("s-03-6-salt");
        let saved = copy.canary();
        fs::File::create(copy.path("record.json.salt"))
            .unwrap()
            .set_len(4097)
            .unwrap();
        expect(
            &Check::of(saved, at("evidence/ledger")).run(),
            1,
            "the salt is over its size limit",
        );
        let links = Temp::new("s-03-6-link");
        let dir = links.ledger();
        fs::File::create(format!("{dir}/00003.json"))
            .unwrap()
            .set_len(64 * 1024 + 1)
            .unwrap();
        let mut link = Check::canary();
        link.links = dir;
        expect(&link.run(), 1, "link 3: it is over its size limit");
    }
}

/// Runs a check that must end by itself, so a read that blocks fails here instead of hanging.
fn run_bounded(one: Check) -> Output {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || done.send(one.run()));
    finished
        .recv_timeout(std::time::Duration::from_secs(30))
        .expect("the verifier hung on a FIFO")
}

#[test]
fn local_3_3_a_fifo_among_the_evidence_is_inconclusive_and_does_not_hang() {
    let temp = Temp::new("local-3-3-fifo");
    let mkfifo = |path: &str| assert!(Command::new("mkfifo").arg(path).status().unwrap().success());
    let record = temp.path("fifo-record");
    mkfifo(&record);
    let mut one = Check::canary();
    one.record = record;
    expect(&run_bounded(one), 2, "cannot read");
    let copy = temp.canary();
    fs::remove_file(temp.path("record.json.salt")).unwrap();
    mkfifo(&temp.path("record.json.salt"));
    let salted = Check::of(copy, at("evidence/ledger"));
    expect(&run_bounded(salted), 2, "the salt cannot be read");
}

/// Every way the audit can stop, with the exit code the design gives it.
#[test]
fn local_3_3_every_audit_failure_is_refused_or_inconclusive() {
    let temp = Temp::new("local-3-3");
    let plain = |file: &str| temp.path(file);
    fs::write(plain("not-a-key"), "not a key\n").unwrap();
    fs::write(plain("not-a-record"), "not json").unwrap();
    fs::write(plain("not-a-program"), "").unwrap();
    let other_guest = plain("other-guest");
    fs::write(&other_guest, b"another guest").unwrap();
    type Change = fn(&mut Check, &Temp);
    let rows: [(&str, Change, i32, &str); 10] = [
        (
            "record missing",
            |c, _| c.record = "/nonexistent/record".into(),
            2,
            "cannot read",
        ),
        (
            "record unparsable",
            |c, t| c.record = t.path("not-a-record"),
            1,
            "cannot parse",
        ),
        (
            "record is a directory",
            |c, _| c.record = "/".into(),
            2,
            "cannot read",
        ),
        (
            "operator key missing",
            |c, _| c.operator = "/nonexistent/key".into(),
            2,
            "operator's public key",
        ),
        (
            "operator key not a key",
            |c, t| c.operator = t.path("not-a-key"),
            1,
            "operator's public key",
        ),
        (
            "notary key missing",
            |c, _| c.notary = "/nonexistent/key".into(),
            2,
            "notary's public key",
        ),
        (
            "notary key not a key",
            |c, t| c.notary = t.path("not-a-key"),
            1,
            "not a signing public key",
        ),
        (
            "guest not given",
            |c, _| c.guest = None,
            2,
            "the guest is not given",
        ),
        (
            "guest missing",
            |c, _| c.guest = Some("/nonexistent/guest".into()),
            2,
            "not a readable file",
        ),
        (
            "guest is another's",
            |c, t| c.guest = Some(t.path("other-guest")),
            1,
            "the guest is not this record's",
        ),
    ];
    for (name, change, code, says) in rows {
        let mut one = Check::canary();
        change(&mut one, &temp);
        let output = one.run();
        assert_eq!(
            output.status.code(),
            Some(code),
            "{name}: {}",
            stderr(&output)
        );
        expect(&output, code, says);
    }
    if !stand_in("local_3_3 evidence rows") {
        return;
    }
    let salt = Temp::new("local-3-3-salt");
    let record = salt.canary();
    fs::remove_file(salt.path("record.json.salt")).unwrap();
    expect(
        &Check::of(record, at("evidence/ledger")).run(),
        1,
        "no salt",
    );
    let answer = Temp::new("local-3-3-answer");
    let record = answer.canary();
    fs::remove_file(answer.path("record.json.attest/000.presentation")).unwrap();
    expect(
        &Check::of(record, at("evidence/ledger")).run(),
        1,
        "answer 0: no attestation",
    );
}

#[test]
fn s_04_4_e1_the_verify_option_is_rejected_as_unknown() {
    let one = Check::canary();
    let output = Command::new(env!("CARGO_BIN_EXE_hyalos-verify"))
        .arg(&one.record)
        .arg(&one.links)
        .args(["--operator-public", &one.operator])
        .args(["--notary-public", &one.notary])
        .args(["--verify", "/bin/true"])
        .env_clear()
        .output()
        .unwrap();
    expect(&output, 2, "unknown option");
}

#[test]
fn s_04_4_e2_without_the_option_it_runs_normally() {
    if !stand_in("s_04_4_e2") {
        return;
    }
    assert_eq!(Check::canary().run().status.code(), Some(0));
}

#[test]
fn local_3_cli_unknown_options_and_missing_arguments_are_inconclusive() {
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_hyalos-verify"))
            .args(args)
            .env_clear()
            .output()
            .unwrap()
    };
    expect(&run(&[]), 2, "usage");
    expect(&run(&["only-a-record"]), 2, "usage");
    expect(&run(&["a", "b", "--unknown"]), 2, "unknown option");
    expect(&run(&["a", "b", "--guest"]), 2, "--guest needs a value");
}

#[test]
fn local_3_cli_version_names_what_this_build_reads() {
    let output = Command::new(env!("CARGO_BIN_EXE_hyalos-verify"))
        .arg("--version")
        .env_clear()
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        concat!("hyalos-verify ", env!("CARGO_PKG_VERSION"))
    );
    assert!(
        lines[1] == "commit unknown" || (lines[1].len() == 47 && lines[1].starts_with("commit "))
    );
    assert_eq!(
        &lines[2..],
        ["records 1-5", "profiles hyalos.profile/1 hyalos.profile/2"]
    );
}

#[test]
fn local_3_7_an_altered_chain_or_answer_is_refused() {
    if !stand_in("local_3_7") {
        return;
    }
    let chain = Temp::new("local-3-7-chain");
    let dir = chain.ledger();
    let path = format!("{dir}/00002.json");
    let mut link = fs::read(&path).unwrap();
    link[10] ^= 1;
    fs::write(&path, link).unwrap();
    let mut altered = Check::canary();
    (altered.links, altered.log) = (dir.clone(), dir);
    let output = altered.run();
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    no_pass(&output);
    let answer = Temp::new("local-3-7-answer");
    let record = answer.canary();
    let text = fs::read_to_string(&record).unwrap();
    let swapped = text.replacen("\"label\": 0", "\"label\": 1", 1);
    assert_ne!(text, swapped);
    fs::write(&record, swapped).unwrap();
    let output = Check::of(record, at("evidence/ledger")).run();
    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    no_pass(&output);
}

/// A build without `test-trust`, made in its own target directory.
fn release_without_test_trust() -> PathBuf {
    let target = root().join("target/no-test-trust");
    let mut build = Command::new(env::var_os("CARGO").unwrap());
    build
        .current_dir(root())
        .args([
            "build",
            "--release",
            "--locked",
            "-p",
            "hyalos-verify",
            "--target-dir",
        ])
        .arg(&target);
    for (name, _) in env::vars_os() {
        if name
            .to_str()
            .is_some_and(|n| n.starts_with("CARGO") && n != "CARGO_HOME" || n == "RUSTFLAGS")
        {
            build.env_remove(name);
        }
    }
    assert!(build.status().unwrap().success());
    target.join("release/hyalos-verify")
}

/// All five stand-in settings aim at a log key that would refuse every real link. A build that
/// read them would stop at `the reply is not from the log's key`.
#[test]
fn s_03_7_e1_a_release_build_ignores_every_stand_in_setting() {
    let program = release_without_test_trust();
    let one = Check::canary();
    let output = Command::new(program)
        .arg(&one.record)
        .arg(&one.links)
        .args(["--operator-public", &one.operator])
        .args(["--notary-public", &one.notary])
        .args(["--guest", one.guest.as_ref().unwrap()])
        .env_clear()
        .env("PATH", env::var("PATH").unwrap())
        .env("HYALOS_TRUST_LOG_DIR", "/nonexistent/log")
        .env("HYALOS_TRUST_LOG_KEY", &one.operator)
        .env("HYALOS_TRUST_ROOT", "/nonexistent/root")
        .env("HYALOS_TRUST_SERVER_NAME", "stand-in.test")
        .env("HYALOS_TRUST_PROVIDER_ADDRESS", "127.0.0.1:9")
        .output()
        .unwrap();
    let said = stderr(&output);
    assert!(!said.contains("not from the log's key"), "{said}");
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(
        !report.contains("stand-in") && !report.contains("test trust"),
        "{report}"
    );
    // With the network this is the real log's pass, and without it the check cannot finish.
    assert!(
        output.status.code() == Some(0)
            || (output.status.code() == Some(2) && said.contains("public log")),
        "{:?}: {said}",
        output.status.code()
    );
}

/// The library's own proof, in a build without the feature, that the child gets none of them.
#[test]
fn s_03_7_e2_provider_settings_never_reach_the_child_in_a_release_build() {
    let target = root().join("target/no-test-trust");
    let mut test = Command::new(env::var_os("CARGO").unwrap());
    test.current_dir(root())
        .args([
            "test",
            "--release",
            "--locked",
            "-p",
            "hyalos-audit",
            "--test",
            "no_stand_in",
            "--target-dir",
        ])
        .arg(&target);
    for (name, _) in env::vars_os() {
        if name
            .to_str()
            .is_some_and(|n| n.starts_with("CARGO") && n != "CARGO_HOME" || n == "RUSTFLAGS")
        {
            test.env_remove(name);
        }
    }
    let output = test.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
}
