//! Slice 6 of `docs/plans/hyalos-kernel-engine` (C3, C8, C10, C16): `hyalos os run` runs a hyalOS
//! task as a v1 task of one job. A host that is not set up is refused before anything is written;
//! an admitted program's monitor, the stub install directory's `task-kernel`, starts from the
//! install directory with C8's environment on the run directory's copies, and its exit alone
//! decides how the job ends; a readable record is linked by its hash, and the task completes in the
//! same write.
//!
//! The runs are made in this process against a KVM stand-in file, and the operator's decisions with
//! a throwaway operator key, except S-02.9's, which run the `hyalos` binary as the operator does.
//! S-01.7.e1 and S-09.1.e1 run their own test again in a child process whose environment holds
//! variables the monitor must not see. No test here passes without running.
//!
//! Slice 8's tests (at the end) give v1's store made-up credentials and read what the stubs saw:
//! the descriptors the monitor and `attest pinned` hold, their offsets and their contents' digests.
//! inotify watches show what no process opened or read. The tests of this file run one at a time
//! (the fixture's lock, 8.2).
//!
//! Slice 9's tests (at the end) fetch with the fixture's stub `hyalos-source-osv`, in this process,
//! with a short connector limit where the limit is what is tested (9.4), and run `hyalos os show`
//! as the operator does, through the `hyalos` binary.

use std::fs::File;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use hyalos::interrupt::Interrupt;
use hyalos::os_launch::FETCH_LIMIT;
use hyalos::run_cmd::os::{Facts, KINDS, os_request};
use hyalos::run_cmd::request_digest_of;
use hyalos_log::{Log, LogKey};
use hyalos_types::{
    CredentialTier, Digest, Event, Gate, JobOutcome, Origin, ReasonCode, Resolution, Signed,
    SubstrateName, Timestamp,
};
use rustix::fs::inotify::{self, CreateFlags, WatchFlags};

mod os_fixture;

use os_fixture::*;

/// A permit for programs that forbids effect kind 1 (S-02.4.e1).
const FORBID_KIND_1: &str = r#"permit (principal, action == Action::"run_program", resource);
forbid (principal, action == Action::"run_program", resource) when { resource.name == "effect.1" };"#;

/// A permit for programs that forbids effect kind 0 (S-02.1.e1).
const FORBID_KIND_0: &str = r#"permit (principal, action == Action::"run_program", resource);
forbid (principal, action == Action::"run_program", resource) when { resource.name == "effect.0" };"#;

/// A permit for programs that forbids every effect kind (S-02.4.e2).
const FORBID_EVERY_KIND: &str = r#"permit (principal, action == Action::"run_program", resource);
forbid (principal, action == Action::"run_program", resource) when { resource.name like "effect.*" };"#;

/// The variable that makes a test's own process its child half (S-01.7.e1, S-09.1.e1).
const CHILD: &str = "HYALOS_OS_RUN_CHILD_ROOT";

fn digest(hex: &str) -> Res<Digest> {
    Ok(Digest::parse(hex).ok_or("a digest")?)
}

fn code(text: &str) -> Res<ReasonCode> {
    Ok(ReasonCode::new(text).ok_or("a reason code")?)
}

/// The events of the run, without the operator's decisions made before it.
fn run_events(m: &Machine) -> Res<Vec<Event>> {
    Ok(m.events()?
        .into_iter()
        .filter(|e| {
            !matches!(
                e,
                Event::PolicyApproved { .. } | Event::ProgramDecided { .. }
            )
        })
        .collect())
}

fn kinds(events: &[Event]) -> Vec<&'static str> {
    events.iter().map(Event::kind).collect()
}

/// Each `job.ended`'s outcome and reason.
fn ended(events: &[Event]) -> Vec<(JobOutcome, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::JobEnded {
                outcome, reason, ..
            } => Some((*outcome, reason.as_str().to_string())),
            _ => None,
        })
        .collect()
}

/// Each `record.linked`'s record hash and outcome.
fn links(events: &[Event]) -> Vec<(Digest, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::RecordLinked {
                record, outcome, ..
            } => Some((*record, outcome.as_str().to_string())),
            _ => None,
        })
        .collect()
}

/// Prints the log's events in order, for the dry run (`-- --nocapture`).
fn print_events(title: &str, events: &[Event]) {
    println!("{title}");
    for e in events {
        match e {
            Event::JobEnded {
                outcome, reason, ..
            } => println!("  {} {outcome:?} {reason}", e.kind()),
            _ => println!("  {}", e.kind()),
        }
    }
}

/// A run that ended its job: exit 0 with the report when it succeeded, else exit 1 with it.
fn report(result: Result<String, (u8, String)>) -> String {
    match result {
        Ok(said) | Err((1, said)) => said,
        Err((code, said)) => format!("exit {code}: {said}"),
    }
}

/// A run refused before anything is written: exit 1 naming `reason`, no event, no monitor.
fn refused_before_anything(m: &Machine, reason: &str) -> Res {
    let before = m.events()?;
    let result = m.os_run();
    let said = match result {
        Err((1, said)) => said,
        other => return Err(format!("the run was not refused: {other:?}").into()),
    };
    assert!(said.starts_with(&format!("{reason}: ")), "{said}");
    assert_eq!(m.events()?, before);
    assert!(m.lives().is_empty(), "the monitor never starts");
    Ok(())
}

/// A ready, signed machine whose run ends with the stub's `live` doing `scenario`.
fn run_scenario(name: &str, scenario: &str) -> Res<(Machine, String, Vec<Event>)> {
    let m = Machine::new(name)?;
    m.signed()?;
    m.live(scenario)?;
    let said = report(m.os_run());
    let events = run_events(&m)?;
    Ok((m, said, events))
}

/// This process's process group, from `/proc/self/stat`: the third field after the command name.
fn own_process_group() -> Res<String> {
    let stat = std::fs::read_to_string("/proc/self/stat")?;
    let (_, rest) = stat.rsplit_once(')').ok_or("a stat line")?;
    Ok(rest
        .split_whitespace()
        .nth(2)
        .ok_or("a process group")?
        .to_string())
}

/// The value of `name` in one start the stub recorded.
fn line<'a>(start: &'a str, name: &str) -> Option<&'a str> {
    start
        .lines()
        .find_map(|l| l.strip_prefix(&format!("{name} ")))
}

/// Runs the test `test` again in a child process, whose environment holds `HYALOS_TRUST_LOG_DIR`, a
/// `HYALOS_TEST_*` variable, a provider key variable and a `PATH` that finds a decoy `task-kernel`
/// first. The child runs `hyalos os run` on `m`, and writes its report to `<root>/child`.
fn respawned(m: &Machine, test: &str) -> Res<String> {
    let decoy = m.root.join("decoy");
    std::fs::create_dir_all(&decoy)?;
    let ran = m.root.join("decoy-ran");
    std::fs::write(
        decoy.join("task-kernel"),
        format!("#!/bin/sh\ntouch '{}'\nexit 0\n", ran.display()),
    )?;
    std::fs::set_permissions(
        decoy.join("task-kernel"),
        std::fs::Permissions::from_mode(0o755),
    )?;
    let status = Command::new(std::env::current_exe()?)
        .args([test, "--exact", "--test-threads=1"])
        .env(CHILD, &m.root)
        .env("HYALOS_TRUST_LOG_DIR", m.root.join("trust"))
        .env("HYALOS_TEST_MARKER", "set-in-the-engine")
        .env("ANTHROPIC_API_KEY", "not-a-real-key")
        .env("PATH", format!("{}:/usr/bin:/bin", decoy.display()))
        .status()?;
    assert!(status.success(), "the child run failed");
    assert!(!ran.exists(), "the decoy on PATH never runs");
    Ok(std::fs::read_to_string(m.root.join("child"))?)
}

/// The child half of [`respawned`]: the run, in a process whose environment the parent chose.
fn child_run(root: &str) -> Res {
    let m = Machine::at(root.into());
    std::fs::write(m.root.join("child"), report(m.os_run()))?;
    Ok(())
}

// S-01: the step runs, ends and is tracked.

#[test]
fn engine_s_01_1_run_side_a_signed_program_that_needs_no_credential_runs_as_a_hyalos_step() -> Res {
    // The dry run: exit 0 with a record, then exit 1 with none (`-- --nocapture` prints them).
    let (_m, said, events) = run_scenario("s-01-1-ok", "ok")?;
    print_events("exit 0 with a record:", &events);
    assert!(said.contains("outcome Succeeded"), "{said}");
    assert_eq!(
        kinds(&events),
        [
            "task.created",
            "job.started",
            "job.ended",
            "record.linked",
            "task.completed"
        ]
    );
    let substrate = SubstrateName::new("hyalos").ok_or("a substrate name")?;
    assert!(events.iter().any(|e| matches!(
        e,
        Event::JobStarted { substrate: s, .. } if *s == substrate
    )));
    let (_m, _, events) = run_scenario("s-01-1-fail", "fail")?;
    print_events("exit 1 with no record:", &events);
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_failed".to_string())]
    );
    assert!(links(&events).is_empty());
    Ok(())
}

#[test]
fn engine_s_01_2_e1_run_side_exit_0_ends_the_job_succeeded_then_the_task_completes() -> Res {
    let (_m, said, events) = run_scenario("s-01-2", "ok")?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    let Some(Event::TaskCompleted { task }) = events.last() else {
        return Err(format!("the task did not complete: {:?}", kinds(&events)).into());
    };
    assert!(
        said.starts_with(&format!("task {}\n", task.seq())),
        "{said}"
    );
    Ok(())
}

#[test]
fn engine_s_01_3_e1_run_side_a_refusal_ends_failed_and_its_text_is_not_in_the_log() -> Res {
    let (m, said, events) = run_scenario("s-01-3-refused", "fail")?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_failed".to_string())]
    );
    assert!(
        !said.contains(STUB_REFUSAL),
        "the report holds none of the monitor's text"
    );
    let bytes = m.log_bytes();
    assert!(holds(&bytes, "job.ended"), "the search reads the log");
    assert!(
        !holds(&bytes, STUB_REFUSAL),
        "the refusal text is not in the log"
    );
    Ok(())
}

#[test]
fn engine_s_01_3_e2_run_side_a_monitor_killed_by_a_signal_ends_failed_never_unended() -> Res {
    let (_m, _, events) = run_scenario("s-01-3-signal", "signal")?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_signalled".to_string())]
    );
    assert!(matches!(events.last(), Some(Event::TaskCompleted { .. })));
    Ok(())
}

#[test]
fn engine_s_01_7_e1_run_side_no_hyalos_trust_or_test_variable_reaches_the_monitor() -> Res {
    match std::env::var(CHILD) {
        Ok(root) => child_run(&root),
        Err(_) => {
            let m = Machine::new("s-01-7-e1")?;
            m.signed()?;
            let said = respawned(
                &m,
                "engine_s_01_7_e1_run_side_no_hyalos_trust_or_test_variable_reaches_the_monitor",
            )?;
            assert!(said.contains("outcome Succeeded"), "{said}");
            let lives = m.lives();
            assert_eq!(lives.len(), 1);
            let env = env_of(&lives[0]);
            assert!(!env.iter().any(|v| v.starts_with("HYALOS_TRUST_")));
            assert!(!env.iter().any(|v| v.starts_with("HYALOS_TEST_")));
            assert!(!env.iter().any(|v| v.starts_with("ANTHROPIC_")));
            assert_eq!(env, m.monitor_env());
            Ok(())
        }
    }
}

#[test]
fn engine_s_01_7_e2_run_side_the_monitor_gets_exactly_c8s_variables() -> Res {
    let (m, _, _) = run_scenario("s-01-7-e2", "ok")?;
    let lives = m.lives();
    assert_eq!(lives.len(), 1);
    assert_eq!(env_of(&lives[0]), m.monitor_env());
    Ok(())
}

#[test]
fn engine_s_01_8_e1_run_side_no_hyalos_install_named_is_refused_before_task_created() -> Res {
    let m = Machine::new("s-01-8-e1")?;
    m.ready()?;
    std::fs::remove_file(m.config().join("hyalos-os/settings"))?;
    refused_before_anything(&m, "os.not_set_up")?;
    // A missing binary or kernel image is refused the same way.
    let m = Machine::new("s-01-8-e1-attest")?;
    m.ready()?;
    std::fs::remove_file(m.install().join("attest"))?;
    refused_before_anything(&m, "os.binary_missing")?;
    let m = Machine::new("s-01-8-e1-kernel")?;
    m.ready()?;
    std::fs::remove_file(m.install().join("hyalos-kernel"))?;
    refused_before_anything(&m, "os.kernel_missing")?;
    assert!(!m.log_path().exists(), "nothing is written");
    Ok(())
}

#[test]
fn engine_s_01_8_e2_run_side_a_host_with_no_kvm_is_refused_before_task_created() -> Res {
    let m = Machine::new("s-01-8-e2")?;
    m.ready()?;
    std::fs::remove_file(m.kvm())?;
    refused_before_anything(&m, "os.no_kvm")?;
    assert_eq!(m.stub_log(), "", "task-kernel never starts");
    Ok(())
}

#[test]
fn engine_s_01_9_e1_exit_side_a_non_zero_exit_is_the_one_generic_code() -> Res {
    let (_m, said, events) = run_scenario("s-01-9-e1", "fail")?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_failed".to_string())]
    );
    assert!(said.contains("reason os.monitor_failed"), "{said}");
    Ok(())
}

#[test]
fn engine_s_01_9_e2_exit_side_a_sigkill_is_the_signal_code() -> Res {
    let (_m, said, events) = run_scenario("s-01-9-e2", "signal")?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_signalled".to_string())]
    );
    assert!(said.contains("reason os.monitor_signalled"), "{said}");
    Ok(())
}

// S-02: admission.

#[test]
fn engine_s_02_1_run_side_an_admitted_program_with_no_kind_and_no_question_starts_its_monitor()
-> Res {
    let (m, _, events) = run_scenario("s-02-1", "ok")?;
    assert_eq!(m.lives().len(), 1);
    assert_eq!(
        ended(&events),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_02_2_e1_run_side_an_unsigned_program_is_held_through_the_manifest_gate() -> Res {
    let m = Machine::new("s-02-2")?;
    m.ready()?;
    m.approve(PERMIT_PROGRAMS)?;
    let said = report(m.os_run());
    assert!(m.lives().is_empty(), "the monitor never starts");
    let events = run_events(&m)?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Held, "os.program_unsigned".to_string())]
    );
    let program = digest(PROGRAM)?;
    assert!(events.iter().any(|e| matches!(
        e,
        Event::HoldOpened { gate: Gate::Manifest, inputs, .. } if *inputs == program
    )));
    assert!(links(&events).is_empty());
    assert!(
        !kinds(&events).contains(&"task.completed"),
        "held, not completed"
    );
    assert!(said.contains("outcome Held"), "{said}");
    Ok(())
}

#[test]
fn engine_s_02_3_e1_run_side_a_changed_program_digest_is_held() -> Res {
    let m = Machine::new("s-02-3-e1")?;
    m.signed()?;
    let changed = format!("{}c", &PROGRAM[..63]);
    m.facts(TASK, &changed, "none", 0)?;
    let said = report(m.os_run());
    assert!(m.lives().is_empty());
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Held, "os.program_unsigned".to_string())]
    );
    assert!(said.contains(&format!("program {changed}")), "{said}");
    Ok(())
}

#[test]
fn engine_s_02_3_e2_run_side_fresh_data_records_under_a_signed_program_are_admitted() -> Res {
    let m = Machine::new("s-02-3-e2")?;
    m.signed()?;
    report(m.os_run());
    // Freshly fetched records: other inputs and another task identity, the same program.
    std::fs::write(m.inputs(), "framed inputs, fetched again\n")?;
    let task = "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd";
    m.facts(task, PROGRAM, "none", 0)?;
    report(m.os_run());
    assert_eq!(m.lives().len(), 2);
    assert_eq!(
        ended(&run_events(&m)?),
        [
            (JobOutcome::Succeeded, "os.ok".to_string()),
            (JobOutcome::Succeeded, "os.ok".to_string())
        ]
    );
    Ok(())
}

#[test]
fn engine_s_02_4_e1_run_side_a_forbidden_kind_ends_failed_and_the_monitor_never_starts() -> Res {
    let m = Machine::new("s-02-4-e1")?;
    m.ready()?;
    m.approve(FORBID_KIND_1)?;
    m.decide(PROGRAM, true)?;
    m.facts(TASK, PROGRAM, "1", 0)?;
    report(m.os_run());
    assert!(m.lives().is_empty());
    let events = run_events(&m)?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.policy_forbids".to_string())]
    );
    assert!(links(&events).is_empty());
    Ok(())
}

#[test]
fn engine_s_02_4_e2_run_side_an_empty_may_touch_asks_about_no_kind() -> Res {
    let m = Machine::new("s-02-4-e2")?;
    m.ready()?;
    m.approve(FORBID_EVERY_KIND)?;
    m.decide(PROGRAM, true)?;
    report(m.os_run());
    assert_eq!(m.lives().len(), 1);
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_02_4_policy_unavailable_run_side_policies_that_do_not_load_end_failed() -> Res {
    let m = Machine::new("s-02-4-unavailable")?;
    m.ready()?;
    // A policy an older schema accepted and this one does not, written as an upgrade leaves it.
    {
        let mut log = Log::open(&m.log_path(), LogKey::from_seed(SEED))?;
        let stale = Event::PolicyApproved {
            document: "permit (principal, action, resource) when { principal.admin };".into(),
            by: Resolution::Human,
            reason: code("policy.approved")?,
            signed: Signed::Unrecorded,
        };
        let at = Timestamp::from_millis(1_000);
        log.append(at, Origin::Engine, stale.kind(), 12, &stale.encode()?)?;
    }
    m.decide(PROGRAM, true)?;
    report(m.os_run());
    assert!(m.lives().is_empty());
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Failed, "os.policy_unavailable".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_02_6_run_side_a_signed_program_over_strangers_records_is_admitted() -> Res {
    let m = Machine::new("s-02-6")?;
    m.ready()?;
    m.approve(&format!(
        r#"{PERMIT_PROGRAMS}
forbid (principal, action == Action::"run_program", resource) unless {{ principal.tainted && !context.writers_only }};"#
    ))?;
    m.decide(PROGRAM, true)?;
    std::fs::write(m.inputs(), "framed records a stranger wrote\n")?;
    report(m.os_run());
    assert_eq!(m.lives().len(), 1);
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

/// The operator's commands, run as the operator runs them: `operator init`, then `policy approve`.
fn operator_ready(m: &Machine) -> Res {
    let out = m.decision(&["operator", "init"])?;
    assert!(out.status.success(), "{:?}", text(&out));
    let policy = m.root.join("policy.cedar");
    std::fs::write(&policy, PERMIT_PROGRAMS)?;
    let out = m.decision(&["policy", "approve", &policy.display().to_string()])?;
    assert!(out.status.success(), "{:?}", text(&out));
    Ok(())
}

#[test]
fn engine_s_02_9_e1_run_side_after_os_sign_the_run_is_admitted() -> Res {
    let m = Machine::new("s-02-9-e1")?;
    m.ready()?;
    operator_ready(&m)?;
    let out = m.decision(&["os", "sign", PROGRAM])?;
    assert!(out.status.success(), "{:?}", text(&out));
    report(m.os_run());
    assert_eq!(m.lives().len(), 1);
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_02_9_e2_run_side_after_os_revoke_the_run_is_held() -> Res {
    let m = Machine::new("s-02-9-e2")?;
    m.ready()?;
    operator_ready(&m)?;
    for verb in ["sign", "revoke"] {
        let out = m.decision(&["os", verb, PROGRAM])?;
        assert!(out.status.success(), "{:?}", text(&out));
    }
    report(m.os_run());
    assert!(m.lives().is_empty());
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Held, "os.program_unsigned".to_string())]
    );
    Ok(())
}

// S-04: the tier and the notary's settings.

#[test]
fn engine_s_04_4_e1_run_side_a_hyalos_job_started_is_never_broker_held() -> Res {
    let (_m, _, admitted) = run_scenario("s-04-4-admitted", "ok")?;
    let m = Machine::new("s-04-4-held")?;
    m.ready()?;
    m.approve(PERMIT_PROGRAMS)?;
    report(m.os_run());
    for events in [admitted, run_events(&m)?] {
        let tiers: Vec<CredentialTier> = events
            .iter()
            .filter_map(|e| match e {
                Event::JobStarted { credentials, .. } => Some(*credentials),
                _ => None,
            })
            .collect();
        assert_eq!(tiers, [CredentialTier::DescriptorHeld]);
    }
    Ok(())
}

#[test]
fn engine_s_04_6_settings_side_the_notarys_address_and_keys_reach_the_monitor_from_c6() -> Res {
    let (m, _, _) = run_scenario("s-04-6", "ok")?;
    let env = env_of(&m.lives()[0]);
    for wanted in [
        format!("HYALOS_NOTARY_ADDRESS={NOTARY_ADDRESS}"),
        format!("HYALOS_NOTARY_TRANSPORT_PUBLIC={NOTARY_TRANSPORT_PUBLIC}"),
        format!("HYALOS_NOTARY_SIGNER_PUBLIC={NOTARY_SIGNER_PUBLIC}"),
    ] {
        assert!(env.contains(&wanted), "{wanted}");
    }
    Ok(())
}

#[test]
fn engine_s_04_6_e2_settings_side_no_notary_address_is_refused_before_task_created() -> Res {
    let m = Machine::new("s-04-6-e2")?;
    m.ready()?;
    let settings: String = m
        .settings()
        .lines()
        .filter(|l| !l.starts_with("notary_address"))
        .map(|l| format!("{l}\n"))
        .collect();
    m.write_settings(&settings)?;
    refused_before_anything(&m, "os.notary_unset")?;
    assert!(!m.log_path().exists(), "nothing is written");
    Ok(())
}

// S-05: the record's link, and what the log never holds.

#[test]
fn engine_s_05_1_e1_run_side_one_link_names_the_job_task_program_record_hash_and_os_ok() -> Res {
    let (m, _, events) = run_scenario("s-05-1", "ok")?;
    let record = std::fs::read(m.run_dir(4).join("record"))?;
    assert_eq!(record, STUB_RECORD.as_bytes());
    let job = events
        .iter()
        .find_map(|e| match e {
            Event::JobEnded { job, .. } => Some(*job),
            _ => None,
        })
        .ok_or("a job")?;
    let linked: Vec<&Event> = events
        .iter()
        .filter(|e| matches!(e, Event::RecordLinked { .. }))
        .collect();
    assert_eq!(
        linked,
        [&Event::RecordLinked {
            job,
            task: digest(TASK)?,
            program: digest(PROGRAM)?,
            record: digest(STUB_RECORD_SHA256)?,
            outcome: code("os.ok")?,
        }]
    );
    Ok(())
}

#[test]
fn engine_s_05_1_run_side_a_record_the_engine_cannot_read_ends_failed_with_no_link() -> Res {
    for scenario in ["fifo", "dir", "link"] {
        let (_m, _, events) = run_scenario(&format!("s-05-1-{scenario}"), scenario)?;
        assert_eq!(
            ended(&events),
            [(JobOutcome::Failed, "os.record_unreadable".to_string())],
            "{scenario}"
        );
        assert!(links(&events).is_empty(), "{scenario}");
        assert!(matches!(events.last(), Some(Event::TaskCompleted { .. })));
    }
    Ok(())
}

#[test]
fn engine_s_05_2_e1_input_side_a_canary_in_the_inputs_is_nowhere_in_the_log() -> Res {
    let (m, said, events) = run_scenario("s-05-2", "ok")?;
    assert!(said.contains("outcome Succeeded"), "{said}");
    let job = events
        .iter()
        .find_map(|e| match e {
            Event::JobEnded { job, .. } => Some(job.seq()),
            _ => None,
        })
        .ok_or("a job")?;
    // The run has returned and closed the log. The search covers the WAL, and finds the job.
    let bytes = m.log_bytes();
    assert!(
        holds(&bytes, &format!("\"job\":{job}")),
        "the search reads the log"
    );
    assert!(!holds(&bytes, CANARY), "the canary is not in the log");
    let copy = std::fs::read(m.run_dir(job).join("inputs"))?;
    assert!(holds(&copy, CANARY), "the canary is in the run's inputs");
    Ok(())
}

#[test]
fn engine_s_05_7_e1_run_side_a_refusal_before_any_record_writes_no_link() -> Res {
    let (_m, _, events) = run_scenario("s-05-7", "fail")?;
    assert!(links(&events).is_empty());
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_failed".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_05_8_e1_run_side_a_record_then_exit_1_links_it_with_the_generic_code() -> Res {
    let (_m, _, events) = run_scenario("s-05-8-e1", "fail-record")?;
    let record = digest(STUB_RECORD_SHA256)?;
    assert_eq!(links(&events), [(record, "os.monitor_failed".to_string())]);
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_failed".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_05_8_e2_run_side_exit_0_with_a_record_links_it_with_os_ok() -> Res {
    let (_m, _, events) = run_scenario("s-05-8-e2", "ok")?;
    let record = digest(STUB_RECORD_SHA256)?;
    assert_eq!(links(&events), [(record, "os.ok".to_string())]);
    // Exit 0 with no record file: no link.
    let (_m, _, events) = run_scenario("s-05-8-e2-bare", "bare")?;
    assert!(links(&events).is_empty());
    assert_eq!(
        ended(&events),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

// S-07 and S-09: the joint use's run, and where the monitor starts from.

#[test]
fn engine_s_07_3_e1_engine_side_exit_1_with_no_record_claims_no_success() -> Res {
    let (_m, said, events) = run_scenario("s-07-3", "fail")?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "os.monitor_failed".to_string())]
    );
    assert!(links(&events).is_empty());
    assert!(matches!(events.last(), Some(Event::TaskCompleted { .. })));
    assert!(said.contains("outcome Failed"), "{said}");
    Ok(())
}

#[test]
fn engine_s_07_5_run_side_the_authorisation_reaches_the_monitor_only_as_its_variable() -> Res {
    let (m, said, _) = run_scenario("s-07-5", "ok")?;
    let lives = m.lives();
    let start = &lives[0];
    let carrying: Vec<&str> = start
        .lines()
        .filter(|l| l.contains(AUTHORISATION))
        .collect();
    assert_eq!(
        carrying,
        [format!("env HYALOS_NOTARY_AUTHORISATION={AUTHORISATION}").as_str()]
    );
    assert!(
        !said.contains(AUTHORISATION),
        "the report does not repeat it"
    );
    assert!(
        !holds(&m.log_bytes(), AUTHORISATION),
        "it is not in the log"
    );
    // One that is not 64 letters and digits is a usage error, and nothing is written.
    let m = Machine::new("s-07-5-bad")?;
    m.ready()?;
    for bad in [
        &AUTHORISATION[..63],
        format!("{}-", &AUTHORISATION[..63]).as_str(),
    ] {
        let mut args = m.run_args();
        args[3] = bad.to_string();
        assert!(matches!(m.os_run_with(&args), Err((2, _))));
    }
    assert!(!m.log_path().exists());
    Ok(())
}

#[test]
fn engine_s_09_1_e1_start_side_the_monitor_starts_from_the_install_directory_not_path() -> Res {
    match std::env::var(CHILD) {
        Ok(root) => child_run(&root),
        Err(_) => {
            let m = Machine::new("s-09-1-e1")?;
            m.signed()?;
            let said = respawned(
                &m,
                "engine_s_09_1_e1_start_side_the_monitor_starts_from_the_install_directory_not_path",
            )?;
            assert!(said.contains("outcome Succeeded"), "{said}");
            let lives = m.lives();
            assert_eq!(lives.len(), 1);
            let argv0 = m.task_kernel().display().to_string();
            assert_eq!(line(&lives[0], "argv0"), Some(argv0.as_str()));
            assert!(env_of(&lives[0]).contains(&"PATH=/usr/bin:/bin".to_string()));
            // `task` started from there too.
            let task = format!("argv0 {argv0}\nargv task ");
            assert!(m.stub_log().starts_with(&task), "{}", m.stub_log());
            Ok(())
        }
    }
}

// 6.2 to 6.8 (Slice 8's 8.1 replaces 6.1).

#[test]
fn engine_6_2_run_side_the_monitor_is_given_the_copies_the_facts_were_read_from() -> Res {
    let (m, _, _) = run_scenario("6-2", "ok")?;
    let staging = m.staging();
    assert!(!staging.exists(), "staging became the run directory");
    let run = m.run_dir(4);
    for (name, original) in [("guest", m.guest()), ("inputs", m.inputs())] {
        let copy = run.join(name);
        let mode = std::fs::metadata(&copy)?.permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{name}");
        assert_eq!(std::fs::read(&copy)?, std::fs::read(&original)?, "{name}");
    }
    // `task` read the staging copies, which the rename made the run directory's.
    let task = format!(
        "argv task {} {}\n",
        staging.join("guest").display(),
        staging.join("inputs").display()
    );
    assert!(m.stub_log().contains(&task), "{}", m.stub_log());
    let lives = m.lives();
    let live = format!(
        "live {} {} {} none",
        run.join("guest").display(),
        run.join("inputs").display(),
        run.join("record").display()
    );
    assert_eq!(line(&lives[0], "argv"), Some(live.as_str()));
    let cwd = run.display().to_string();
    assert_eq!(line(&lives[0], "cwd"), Some(cwd.as_str()));
    // The monitor stays in the engine's process group, so it can make its own session (C8).
    let group = own_process_group()?;
    assert_eq!(line(&lives[0], "pgrp"), Some(group.as_str()));
    Ok(())
}

#[test]
fn engine_6_3_run_side_fact_lines_out_of_their_forms_are_refused_os_facts_unreadable() -> Res {
    let good = format!("{TASK}\nguest {GUEST}\nprogram {PROGRAM}\nmay_touch none\nquestions 0\n");
    assert!(Facts::parse(&good).is_some(), "the fixed forms parse");
    let upper = TASK.to_uppercase();
    let bad = [
        good.trim_end().to_string(),
        format!("{good}extra\n"),
        good.replacen(TASK, &upper, 1),
        good.replace("may_touch none", "may_touch 2"),
        good.replace("may_touch none", "may_touch  none"),
        good.replace("questions 0", "questions 01"),
        good.replace("guest ", "guest: "),
        good.replace(PROGRAM, &PROGRAM[..63]),
        "not facts\n".to_string(),
    ];
    for (n, text) in bad.iter().enumerate() {
        assert!(Facts::parse(text).is_none(), "case {n}");
        let m = Machine::new(&format!("6-3-{n}"))?;
        m.ready()?;
        m.facts_text(text)?;
        refused_before_anything(&m, "os.facts_unreadable")?;
        assert!(!m.log_path().exists(), "case {n}: nothing is written");
    }
    // A `task` that fails is refused the same way.
    let m = Machine::new("6-3-fail")?;
    m.ready()?;
    m.scenario("fail")?;
    refused_before_anything(&m, "os.facts_unreadable")?;
    Ok(())
}

#[test]
fn engine_6_4_r10_side_tasks_learnings_and_status_answer_over_a_hyalos_task() -> Res {
    let (m, _, events) = run_scenario("6-4", "ok")?;
    let task = events
        .iter()
        .find_map(|e| match e {
            Event::TaskCompleted { task } => Some(task.seq()),
            _ => None,
        })
        .ok_or("a task")?;
    let commands: [&[&str]; 3] = [&["tasks"], &["tasks", "--json"], &["learnings"]];
    for args in commands {
        let out = m.run(args)?;
        assert!(out.status.success(), "{args:?}: {:?}", text(&out));
    }
    let (listed, _) = text(&m.run(&["tasks", "--json"])?);
    let listed: serde_json::Value = serde_json::from_str(&listed)?;
    assert_eq!(listed["tasks"][0]["task"], task, "{listed}");
    assert_eq!(listed["tasks"][0]["status"], "completed", "{listed}");
    // `status` answers a task the MCP server did not start as it answers any such task.
    let out = m.run(&["status", &task.to_string()])?;
    let (said, _) = text(&out);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("there is no such task"), "{said}");
    Ok(())
}

#[test]
fn engine_6_5_run_side_a_held_runs_output_prints_the_program_digest() -> Res {
    let m = Machine::new("6-5")?;
    m.ready()?;
    m.approve(PERMIT_PROGRAMS)?;
    let result = m.os_run();
    let said = match result {
        Err((1, said)) => said,
        other => return Err(format!("the run was not held: {other:?}").into()),
    };
    assert!(said.contains(&format!("program {PROGRAM}\n")), "{said}");
    assert!(said.contains("reason os.program_unsigned"), "{said}");
    Ok(())
}

#[test]
fn engine_6_6_request_side_the_v1_request_is_the_tagged_sha256_of_task_and_program() -> Res {
    // printf 'hyalos.os-request/1' followed by 32 bytes 0xaa and 32 bytes 0xbb, through sha256sum.
    let expected = "07fa60d534c4e2dbb2ceeeadf97e08df6ca6dcf73764cacbcbfbd5acdf58acd9";
    let request = os_request(digest(TASK)?, digest(PROGRAM)?);
    assert_eq!(request, digest(expected)?);
    // And the run's `task.created` holds it.
    let (_m, _, events) = run_scenario("6-6", "ok")?;
    assert_eq!(
        events.first(),
        Some(&Event::TaskCreated {
            request: digest(expected)?
        })
    );
    Ok(())
}

#[test]
fn engine_6_7_usage_side_minutes_out_of_range_exit_2_and_write_nothing() -> Res {
    let m = Machine::new("6-7")?;
    m.ready()?;
    for minutes in ["0", "1441", "ten", ""] {
        let mut args = m.run_args();
        args.extend(["--minutes".to_string(), minutes.to_string()]);
        assert!(matches!(m.os_run_with(&args), Err((2, _))), "{minutes:?}");
    }
    // The binary exits 2 the same way, before it looks for a KVM device.
    let guest = m.guest().display().to_string();
    let inputs = m.inputs().display().to_string();
    let out = m.run(&[
        "os",
        "run",
        &guest,
        &inputs,
        "--authorisation",
        AUTHORISATION,
        "--minutes",
        "0",
    ])?;
    assert_eq!(out.status.code(), Some(2));
    assert!(!m.log_path().exists(), "nothing is written");
    assert_eq!(m.stub_log(), "", "task-kernel never starts");
    // From 1 to 1440 is no usage error: this unsigned program is held.
    let mut args = m.run_args();
    args.extend(["--minutes".to_string(), "1440".to_string()]);
    let said = report(m.os_run_with(&args));
    assert!(said.contains("outcome Held"), "{said}");
    Ok(())
}

#[test]
fn engine_6_8_kinds_side_the_engines_kinds_are_the_monitors() -> Res {
    let audit = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../hyalos-os/audit/src");
    let contract = std::fs::read_to_string(audit.join("contract.rs"))?;
    let record = std::fs::read_to_string(audit.join("record.rs"))?;
    let kinds = contract
        .lines()
        .find_map(|l| l.strip_prefix("pub const KINDS: "))
        .ok_or("contract.rs has no pub const KINDS line")?;
    let (_, names) = kinds.split_once("= [").ok_or("a KINDS array")?;
    let names = names.strip_suffix("];").ok_or("a KINDS array")?;
    let mut values = Vec::new();
    for name in names.split(',').map(str::trim) {
        let prefix = format!("pub const {name}: i32 = ");
        let value = record
            .lines()
            .find_map(|l| l.strip_prefix(prefix.as_str()))
            .and_then(|v| v.strip_suffix(';'))
            .ok_or("a kind record.rs does not define")?;
        values.push(value.parse::<u32>()?);
    }
    assert_eq!(values, KINDS);
    Ok(())
}

// Slice 7: a step always ends (Flow 4, R8, C3's lock).

/// A clock that stands still, the first instant it was asked for (7.4).
fn still() -> Instant {
    static AT: OnceLock<Instant> = OnceLock::new();
    *AT.get_or_init(Instant::now)
}

/// A clock that jumps an hour ahead after the first time it is asked (S-01.9).
fn jumping() -> Instant {
    static AT: OnceLock<Instant> = OnceLock::new();
    static ASKED: AtomicBool = AtomicBool::new(false);
    let at = *AT.get_or_init(Instant::now);
    if ASKED.swap(true, Ordering::SeqCst) {
        at + Duration::from_secs(3600)
    } else {
        at
    }
}

/// A ready, signed machine whose stub's `live` does `scenario`, and a guard for what it starts.
fn stopping(name: &str, scenario: &str) -> Res<(Machine, Reaper)> {
    let m = Machine::new(name)?;
    m.signed()?;
    m.live(scenario)?;
    let reaper = m.reaper(vec![]);
    Ok((m, reaper))
}

/// The stub's session, its runner and its tool are all gone from `/proc`, zombies included.
fn session_gone(m: &Machine) -> Res {
    let session = m.pid("session").ok_or("the stub never led a session")?;
    let runner = m.pid("runner").ok_or("the stub started no runner")?;
    let tool = m.pid("tool").ok_or("the stub started no tool")?;
    wait_for("the stub's session to be gone", || {
        in_session(session).is_empty() && [session, runner, tool].iter().all(|&p| !alive(p))
    })
}

/// Each `job.ended` of job `job`.
fn ended_job(events: &[Event], job: u64) -> Vec<(JobOutcome, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::JobEnded {
                job: j,
                outcome,
                reason,
            } if j.seq() == job => Some((*outcome, reason.as_str().to_string())),
            _ => None,
        })
        .collect()
}

/// Whether the task of job `job` (the event before it) completed.
fn completed(events: &[Event], job: u64) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::TaskCompleted { task } if task.seq() == job - 1))
}

/// A marker naming `job` and the process `pid`, on `boot`.
fn marker_for(job: u64, pid: i32, boot: &str) -> Res<String> {
    let start = stat_of(pid).ok_or("the process has no stat")?.3;
    Ok(format!(
        "job {job}\npid {pid}\nstart {start}\nboot {boot}\n"
    ))
}

#[test]
fn engine_s_01_4_run_side_an_interrupt_stops_the_monitor_and_ends_the_job_failed() -> Res {
    // The operator's cancel file, one of `Interrupt`'s three ways (core/hyalos/src/interrupt.rs).
    let (m, _reaper) = stopping("s-01-4", "sleep")?;
    let began = Instant::now();
    let result = m.os_run_while(Duration::from_secs(60), || {
        std::fs::write(m.root.join("cancel"), "")?;
        Ok(())
    })?;
    let said = report(result);
    assert!(began.elapsed() < Duration::from_secs(30), "{said}");
    assert!(said.contains("reason run.interrupted"), "{said}");
    let events = run_events(&m)?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::Failed, "run.interrupted".to_string())]
    );
    // The record the stopped monitor left is linked as signalled, and the task completes.
    let record = digest(STUB_RECORD_SHA256)?;
    assert_eq!(
        links(&events),
        [(record, "os.monitor_signalled".to_string())]
    );
    assert!(matches!(events.last(), Some(Event::TaskCompleted { .. })));
    session_gone(&m)?;
    assert!(
        !m.marker().exists(),
        "the marker is removed after job.ended"
    );
    Ok(())
}

#[test]
fn engine_s_01_5_run_side_the_deadline_stops_the_monitor_and_ends_the_job_deadline_exceeded() -> Res
{
    let (m, _reaper) = stopping("s-01-5", "sleep")?;
    let began = Instant::now();
    let said = report(m.os_run_until(&Interrupt::none(), Instant::now, Duration::from_secs(2)));
    let took = began.elapsed();
    assert!(said.contains("outcome DeadlineExceeded"), "{said}");
    // Polled every 100 ms on the monotonic clock, then 1 s for the monitor to go.
    assert!(took >= Duration::from_secs(2), "stopped early: {took:?}");
    assert!(took < Duration::from_secs(8), "stopped late: {took:?}");
    let events = run_events(&m)?;
    assert_eq!(
        ended(&events),
        [(JobOutcome::DeadlineExceeded, "os.deadline".to_string())]
    );
    assert!(matches!(events.last(), Some(Event::TaskCompleted { .. })));
    session_gone(&m)
}

#[test]
fn engine_s_01_5_e1_run_side_the_monitor_its_runner_and_its_tools_are_stopped_at_the_deadline()
-> Res {
    // The dry run (`-- --nocapture`): a stub that sleeps past a 2-second deadline, with a
    // grandchild in a process group of its own.
    let (m, _reaper) = stopping("s-01-5-e1", "sleep")?;
    let said = report(m.os_run_until(&Interrupt::none(), Instant::now, Duration::from_secs(2)));
    let events = run_events(&m)?;
    print_events("a monitor still running at its deadline:", &events);
    assert_eq!(
        ended(&events),
        [(JobOutcome::DeadlineExceeded, "os.deadline".to_string())]
    );
    let record = digest(STUB_RECORD_SHA256)?;
    assert_eq!(
        links(&events),
        [(record, "os.monitor_signalled".to_string())]
    );
    session_gone(&m)?;
    let session = m.pid("session").ok_or("a session")?;
    println!("no process of session {session} remains: {said}");
    Ok(())
}

#[test]
fn engine_s_01_9_deadline_side_the_deadline_is_read_from_the_engines_monotonic_clock() -> Res {
    // A 30-minute deadline, and a clock that jumps an hour: the run ends at once, by that clock.
    let (m, _reaper) = stopping("s-01-9-deadline", "sleep")?;
    let began = Instant::now();
    let said = report(m.os_run_until(&Interrupt::none(), jumping, Duration::from_secs(1800)));
    assert!(began.elapsed() < Duration::from_secs(20), "{said}");
    assert!(said.contains("reason os.deadline"), "{said}");
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::DeadlineExceeded, "os.deadline".to_string())]
    );
    Ok(())
}

#[test]
fn engine_7_1_sweep_side_a_grandchild_in_its_own_group_is_gone_at_a_normal_end_and_at_the_deadline()
-> Res {
    // A normal end: the stub exits 0 and leaves its runner and its tool's grandchild behind.
    let (m, _reaper) = stopping("7-1-quick", "quick")?;
    let said = report(m.os_run());
    assert!(said.contains("outcome Succeeded"), "{said}");
    session_gone(&m)?;
    // At the deadline, with the grandchild seen in a group of its own while the step runs.
    let (m, _reaper) = stopping("7-1-deadline", "sleep")?;
    let result = m.os_run_while(Duration::from_secs(3), || {
        let session = m.pid("session").ok_or("a session")?;
        let tool = m.pid("tool").ok_or("a tool")?;
        wait_for("the grandchild's own group", || {
            stat_of(tool).is_some_and(|s| s.1 == tool && s.2 == session)
        })?;
        assert_ne!(tool, session, "the grandchild is not the monitor");
        Ok(())
    })?;
    let said = report(result);
    assert!(said.contains("outcome DeadlineExceeded"), "{said}");
    session_gone(&m)
}

#[test]
fn engine_7_2_lock_side_a_second_run_is_refused_os_busy_before_task_created() -> Res {
    let (m, _reaper) = stopping("7-2", "sleep")?;
    let result = m.os_run_while(Duration::from_secs(30), || {
        let second = m.os_run();
        let refused = matches!(&second, Err((1, said)) if said.starts_with("os.busy: "));
        // Then the operator stops the first.
        std::fs::write(m.root.join("cancel"), "")?;
        assert!(refused, "the second run was not refused: {second:?}");
        Ok(())
    })?;
    let said = report(result);
    assert!(said.contains("reason run.interrupted"), "{said}");
    let events = run_events(&m)?;
    let created = events
        .iter()
        .filter(|e| matches!(e, Event::TaskCreated { .. }))
        .count();
    assert_eq!(created, 1, "the refused run wrote no task.created");
    assert_eq!(m.lives().len(), 1, "the refused run started no monitor");
    session_gone(&m)
}

#[test]
fn engine_7_3_restart_side_a_job_a_killed_engine_left_is_stopped_and_ended_before_preflight() -> Res
{
    let today = boot_id()?;

    // The marker names a job with no end, today: its monitor's session is killed and the job ends
    // `failed engine.restarted`, all before preflight, which here refuses for want of KVM.
    let m = Machine::new("7-3-marker")?;
    m.signed()?;
    let job = m.leftover()?;
    let monitor = orphan(&m.root, true)?;
    let _reaper = m.reaper(vec![monitor]);
    m.write_marker(&marker_for(job, monitor, &today)?)?;
    std::fs::remove_file(m.kvm())?;
    let said = report(m.os_run());
    assert!(said.starts_with("os.no_kvm: "), "{said}");
    wait_for("the leftover monitor to be killed", || !alive(monitor))?;
    let events = m.events()?;
    assert_eq!(
        ended_job(&events, job),
        [(JobOutcome::Failed, "engine.restarted".to_string())]
    );
    assert!(completed(&events, job), "its task completes");
    assert!(links(&events).is_empty(), "the ended job gets no link");
    assert!(!m.marker().exists(), "the marker is removed");

    // After a reboot nothing is killed, and the job still ends.
    let m = Machine::new("7-3-reboot")?;
    m.signed()?;
    let job = m.leftover()?;
    let other = orphan(&m.root, true)?;
    let _reaper = m.reaper(vec![other]);
    m.write_marker(&marker_for(
        job,
        other,
        "00000000-0000-0000-0000-000000000000",
    )?)?;
    let said = report(m.os_run());
    assert!(said.contains("outcome Succeeded"), "{said}");
    assert!(alive(other), "after a reboot nothing is killed");
    let events = m.events()?;
    assert_eq!(
        ended_job(&events, job),
        [(JobOutcome::Failed, "engine.restarted".to_string())]
    );

    // A leftover that cannot be removed from /proc, a zombie this test does not reap: the run
    // waits its 1 second, is refused `os.busy`, and keeps the marker; the job is not ended yet.
    let m = Machine::new("7-3-zombie")?;
    m.signed()?;
    let job = m.leftover()?;
    let mut child = Command::new("/usr/bin/setsid")
        .args(["sleep", "30"])
        .stdin(std::process::Stdio::null())
        .spawn()?;
    let zombie = i32::try_from(child.id())?;
    let _reaper = m.reaper(vec![zombie]);
    wait_for("the child to lead its session", || {
        stat_of(zombie).is_some_and(|s| s.2 == zombie)
    })?;
    let marker = marker_for(job, zombie, &today)?;
    m.write_marker(&marker)?;
    let before = m.events()?;
    let began = Instant::now();
    let result = m.os_run_until(&Interrupt::none(), Instant::now, Duration::from_secs(1800));
    assert!(
        matches!(&result, Err((1, said)) if said.starts_with("os.busy: ")),
        "{result:?}"
    );
    assert!(began.elapsed() >= Duration::from_secs(1), "the run waited");
    assert_eq!(
        std::fs::read_to_string(m.marker())?,
        marker,
        "the marker is kept"
    );
    assert_eq!(m.events()?, before, "nothing is written");
    assert!(m.lives().is_empty(), "the monitor never starts");
    // Reaped, it is gone, and the next run ends the job.
    let _ = child.kill();
    child.wait()?;
    let said = report(m.os_run());
    assert!(said.contains("outcome Succeeded"), "{said}");
    assert_eq!(
        ended_job(&m.events()?, job),
        [(JobOutcome::Failed, "engine.restarted".to_string())]
    );
    assert!(!m.marker().exists(), "the marker is removed");

    // A marker with a job and no pid has nothing to kill; a monitor found by its working
    // directory, leading its own session with no terminal, is killed with that session, and a
    // process there that leads no session, as an operator's shell would not, is left alone.
    let m = Machine::new("7-3-cwd")?;
    m.signed()?;
    let job = m.leftover()?;
    let run_dir = m.run_dir(job);
    let leader = orphan(&run_dir, true)?;
    let bystander = orphan(&run_dir, false)?;
    let _reaper = m.reaper(vec![leader, bystander]);
    m.write_marker(&format!("job {job}\n"))?;
    let said = report(m.os_run());
    assert!(said.contains("outcome Succeeded"), "{said}");
    wait_for("the monitor found by its directory to be killed", || {
        !alive(leader)
    })?;
    assert!(
        alive(bystander),
        "a process that leads no session is left alone"
    );
    assert_eq!(
        ended_job(&m.events()?, job),
        [(JobOutcome::Failed, "engine.restarted".to_string())]
    );

    // A marker that does not parse is refused, and kept for the operator.
    let m = Machine::new("7-3-unreadable")?;
    m.signed()?;
    m.write_marker("job three\n")?;
    refused_before_anything(&m, "os.marker_unreadable")?;
    assert!(m.marker().exists(), "the marker is kept");

    // A marker naming a job that has ended is removed, and the run goes on.
    let m = Machine::new("7-3-ended")?;
    m.signed()?;
    assert!(report(m.os_run()).contains("outcome Succeeded"));
    m.write_marker("job 4\n")?;
    let said = report(m.os_run());
    assert!(said.contains("outcome Succeeded"), "{said}");
    assert!(!m.marker().exists(), "the marker is removed");
    Ok(())
}

#[test]
fn engine_7_4_clock_side_a_clock_that_stands_still_never_reaches_the_deadline() -> Res {
    // The stub sleeps 5 seconds under a 2-second deadline; the deadline is read from the injected
    // clock alone, never from `Stamps` or the wall clock, so the step runs to its end.
    let (m, _reaper) = stopping("7-4", "still")?;
    let said = report(m.os_run_until(&Interrupt::none(), still, Duration::from_secs(2)));
    assert!(said.contains("outcome Succeeded"), "{said}");
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

// Slice 8: the step's credentials come from v1's store by descriptor.

/// A signed machine with v1's store written, whose program may touch `may_touch` and ask
/// `questions`.
fn stored(name: &str, may_touch: &str, questions: u32) -> Res<Machine> {
    let m = Machine::new(name)?;
    m.signed()?;
    m.store_credentials()?;
    m.facts(TASK, PROGRAM, may_touch, questions)?;
    Ok(m)
}

/// The SHA-256 of `bytes` in hex, as `sha256sum` prints it.
fn sha(bytes: &[u8]) -> String {
    request_digest_of(bytes).to_string()
}

/// The one `live` start of a run, which must have started its monitor once.
fn one_live(m: &Machine) -> Res<String> {
    let mut lives = m.lives();
    match lives.len() {
        1 => Ok(lives.remove(0)),
        n => Err(format!("{n} monitor starts").into()),
    }
}

/// The descriptor the variable `name` named in `start`: its `pos:`, its contents' digest and the
/// file it is open on.
fn handed(start: &str, name: &str) -> Res<(String, String, String)> {
    let found = handed_of(start).into_iter().find(|h| h.0 == name);
    let found = found.ok_or_else(|| format!("no descriptor for {name}"))?;
    Ok((found.1, found.2, found.3))
}

/// The variables named in `start`'s `fd` lines, in the stub's order.
fn handed_names(start: &str) -> Vec<String> {
    handed_of(start).into_iter().map(|h| h.0).collect()
}

/// The value of the variable `name` in one start's environment.
fn var(start: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}=");
    env_of(start)
        .into_iter()
        .find_map(|v| v.strip_prefix(&prefix).map(String::from))
}

/// The files one start's descriptors are open on.
fn targets(start: &str) -> Vec<String> {
    fds_of(start).into_iter().map(|f| f.1).collect()
}

/// No made-up credential is in `said` or the log.
fn no_credential_in(m: &Machine, said: &str) {
    let log = m.log_bytes();
    let model = model_key();
    for (n, secret) in [TOKEN_KIND0, TOKEN_KIND1, TRANSPORT_KEY, model.as_str()]
        .into_iter()
        .enumerate()
    {
        assert!(!said.contains(secret), "credential {n} is in the report");
        assert!(!holds(&log, secret), "credential {n} is in the log");
    }
}

/// A run that ended `failed` for `reason` before its monitor started: no monitor, no link, the
/// task completed, the report names the reason, and no credential is in the report or the log.
fn failed_before_monitor(m: &Machine, said: &str, reason: &str) -> Res {
    assert!(m.lives().is_empty(), "the monitor started despite {reason}");
    let events = run_events(m)?;
    assert_eq!(ended(&events), [(JobOutcome::Failed, reason.to_string())]);
    assert!(links(&events).is_empty());
    assert!(matches!(events.last(), Some(Event::TaskCompleted { .. })));
    assert!(
        said.contains(&format!("reason {reason}\n")),
        "the report names {reason}"
    );
    no_credential_in(m, said);
    Ok(())
}

/// An inotify watch for `events` on each of `paths`.
fn watch(paths: &[PathBuf], events: WatchFlags) -> Res<File> {
    let fd = inotify::init(CreateFlags::NONBLOCK | CreateFlags::CLOEXEC)?;
    for path in paths {
        inotify::add_watch(&fd, path.as_path(), events)?;
    }
    Ok(File::from(fd))
}

/// Whether an event is waiting on `watch`.
fn fired(watch: &File) -> Res<bool> {
    let mut reader = watch;
    let mut buf = [0u8; 4096];
    match reader.read(&mut buf) {
        Ok(n) => Ok(n > 0),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(false),
        Err(e) => Err(e.into()),
    }
}

#[test]
fn engine_s_01_6_e1_run_side_the_kind_0_token_is_in_neither_the_monitors_environment_nor_cmdline()
-> Res {
    let m = stored("s-01-6-e1", "0", 0)?;
    report(m.os_run());
    let start = one_live(&m)?;
    assert!(
        line(&start, "cmdline").is_some(),
        "the stub read its command line"
    );
    assert_eq!(
        handed_names(&start),
        ["HYALOS_BINDINGS_FD", "HYALOS_EFFECT_FD"]
    );
    assert!(
        !started_lines(&start).contains(TOKEN_KIND0),
        "the kind 0 token is in the monitor's environment or command line"
    );
    assert!(
        !start.contains(TOKEN_KIND0),
        "the kind 0 token is in what the stub saw"
    );
    Ok(())
}

#[test]
fn engine_s_01_6_e2_run_side_an_anthropic_key_the_operators_shell_exports_is_not_in_the_monitors_environment()
-> Res {
    match std::env::var(CHILD) {
        Ok(root) => child_run(&root),
        Err(_) => {
            let m = stored("s-01-6-e2", "none", 1)?;
            let said = respawned(
                &m,
                "engine_s_01_6_e2_run_side_an_anthropic_key_the_operators_shell_exports_is_not_in_the_monitors_environment",
            )?;
            assert!(
                said.contains("outcome Succeeded"),
                "the child's run did not succeed"
            );
            let start = one_live(&m)?;
            let attests = m.attests();
            assert_eq!(attests.len(), 1, "attest pinned ran once");
            for (who, lines) in [
                ("the monitor", started_lines(&start)),
                ("attest pinned", started_lines(&attests[0])),
            ] {
                assert!(
                    !lines.contains("ANTHROPIC"),
                    "an Anthropic variable reached {who}"
                );
                assert!(
                    !lines.contains("not-a-real-key"),
                    "the exported key reached {who}"
                );
            }
            Ok(())
        }
    }
}

#[test]
fn engine_s_03_1_e1_run_side_the_kind_1_credential_reaches_the_monitor_on_its_descriptor() -> Res {
    // The descriptor level; the tool's post with it is Slice 10's developer run.
    let m = stored("s-03-1-e1", "1", 0)?;
    report(m.os_run());
    let start = one_live(&m)?;
    let (pos, sum, file) = handed(&start, "HYALOS_EFFECT_FD")?;
    assert_eq!(file, m.kind_file(1).display().to_string());
    assert_eq!(pos, "0");
    assert_eq!(sum, sha(format!("{TOKEN_KIND1}\n").as_bytes()));
    // The variable names the descriptor the monitor holds on it.
    let n = var(&start, "HYALOS_EFFECT_FD").ok_or("the variable")?;
    assert!(fds_of(&start).contains(&(n, file)));
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_03_2_e1_run_side_with_may_touch_0_only_kind_0s_credential_is_opened() -> Res {
    // The dry run (`-- --nocapture` prints the monitor's descriptors).
    let m = stored("s-03-2-e1", "0", 0)?;
    let opened = watch(&[m.kind_file(1)], WatchFlags::OPEN | WatchFlags::ACCESS)?;
    let said = report(m.os_run());
    assert!(
        said.contains("outcome Succeeded"),
        "the run did not succeed"
    );
    let start = one_live(&m)?;
    println!("the monitor's descriptors:");
    for (fd, target) in fds_of(&start) {
        println!("  {fd} -> {target}");
    }
    let (pos, sum, file) = handed(&start, "HYALOS_EFFECT_FD")?;
    assert_eq!(file, m.kind_file(0).display().to_string());
    assert_eq!(pos, "0");
    assert_eq!(sum, sha(format!("{TOKEN_KIND0}\n").as_bytes()));
    let (_, sum, file) = handed(&start, "HYALOS_BINDINGS_FD")?;
    assert!(
        file.starts_with("/memfd:"),
        "the bindings descriptor is not a memfd"
    );
    assert_eq!(sum, sha(m.binding_line(0).as_bytes()));
    let held = targets(&start);
    let kind1 = m.kind_file(1).display().to_string();
    let bindings = m.store().join("bindings").display().to_string();
    assert!(!held.contains(&kind1), "kind 1's credential is handed");
    assert!(
        !held.contains(&bindings),
        "the bindings file itself is handed"
    );
    let store = m.store().display().to_string();
    assert!(
        !started_lines(&start).contains(&store),
        "the monitor is told a store path"
    );
    assert!(!fired(&opened)?, "a process opened kind 1's credential");
    assert!(m.attests().is_empty(), "attest pinned ran with no question");
    Ok(())
}

#[test]
fn engine_s_03_3_e1_run_side_no_kind_1_credential_fails_closed_before_the_monitor() -> Res {
    let m = stored("s-03-3-e1", "1", 0)?;
    std::fs::remove_file(m.kind_file(1))?;
    let said = report(m.os_run());
    failed_before_monitor(&m, &said, "os.effect_credential_missing")
}

#[test]
fn engine_s_03_3_e2_run_side_an_unusable_kind_0_credential_fails_closed_and_is_never_echoed() -> Res
{
    for case in ["empty", "large", "group", "link", "fifo", "dir"] {
        let m = stored(&format!("s-03-3-e2-{case}"), "0", 0)?;
        let file = m.kind_file(0);
        std::fs::remove_file(&file)?;
        match case {
            "empty" => m.private(&file, "")?,
            // Over 4,096 bytes.
            "large" => m.private(&file, &TOKEN_KIND0.repeat(200))?,
            "group" => {
                m.private(&file, TOKEN_KIND0)?;
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640))?;
            }
            "link" => {
                let real = m.root.join("kind0.real");
                m.private(&real, TOKEN_KIND0)?;
                std::os::unix::fs::symlink(&real, &file)?;
            }
            "fifo" => {
                let made = Command::new("/usr/bin/mkfifo").arg(&file).status()?;
                assert!(made.success(), "mkfifo failed");
            }
            _ => std::fs::create_dir(&file)?,
        }
        let said = report(m.os_run());
        failed_before_monitor(&m, &said, "os.effect_credential_unusable")?;
    }
    Ok(())
}

#[test]
fn engine_s_03_4_e1_run_side_a_token_only_under_hyalos_spike_is_never_used() -> Res {
    for case in ["no-bindings", "outside", "dot-dot", "no-line"] {
        let m = stored(&format!("s-03-4-e1-{case}"), "0", 0)?;
        let spike = m.root.join("home/.config/hyalos-spike");
        std::fs::create_dir_all(&spike)?;
        let token = spike.join("kind0.token");
        m.private(&token, TOKEN_KIND0)?;
        let bindings = m.store().join("bindings");
        let bind = |path: &Path| format!("0 {DESTINATION_KIND0} {}\n", path.display());
        match case {
            "no-bindings" => {
                m.private(&spike.join("bindings"), &bind(token.as_path()))?;
                std::fs::remove_file(&bindings)?;
            }
            "outside" => m.private(&bindings, &bind(token.as_path()))?,
            "dot-dot" => {
                let back = m
                    .store()
                    .join("../../home/.config/hyalos-spike/kind0.token");
                m.private(&bindings, &bind(back.as_path()))?;
            }
            _ => m.private(&bindings, &m.binding_line(1))?,
        }
        let opened = watch(&[token], WatchFlags::OPEN)?;
        let said = report(m.os_run());
        failed_before_monitor(&m, &said, "os.bindings_unusable")?;
        assert!(!fired(&opened)?, "the hyalos-spike credential was opened");
    }
    Ok(())
}

#[test]
fn engine_s_03_5_e1_run_side_an_empty_may_touch_and_no_question_open_no_credential() -> Res {
    let m = stored("s-03-5-e1", "none", 0)?;
    let files = [
        m.kind_file(0),
        m.kind_file(1),
        m.store().join("model.key"),
        m.store().join("transport.key"),
        m.store().join("bindings"),
    ];
    let opened = watch(&files, WatchFlags::OPEN)?;
    report(m.os_run());
    let start = one_live(&m)?;
    assert!(handed_names(&start).is_empty(), "a descriptor is handed");
    assert_eq!(env_of(&start), m.monitor_env());
    assert!(!fired(&opened)?, "a credential or the bindings was opened");
    assert!(m.attests().is_empty(), "attest pinned ran with no question");
    Ok(())
}

#[test]
fn engine_s_03_6_engine_side_each_credential_is_opened_and_never_read() -> Res {
    let m = stored("s-03-6", "1", 1)?;
    let credentials = [
        m.kind_file(1),
        m.store().join("model.key"),
        m.store().join("transport.key"),
    ];
    let read = watch(&credentials, WatchFlags::ACCESS)?;
    // Stubs that read nothing: then no process, the engine included, may read a credential.
    m.quiet(true)?;
    let said = report(m.os_run());
    assert!(
        said.contains("outcome Succeeded"),
        "the quiet run did not succeed"
    );
    assert_eq!(m.lives().len(), 1);
    assert!(!fired(&read)?, "a credential was read");
    // The positive control: the recording stubs read each credential through an open of their own,
    // and the watch sees it.
    m.quiet(false)?;
    let said = report(m.os_run());
    assert!(
        said.contains("outcome Succeeded"),
        "the recording run did not succeed"
    );
    assert!(fired(&read)?, "the watch did not see a stub's read");
    // Nothing was read through a handed descriptor: each is still at offset 0.
    let lives = m.lives();
    let start = lives.last().ok_or("the recording run's start")?;
    for name in ["HYALOS_EFFECT_FD", "HYALOS_MODEL_FD", "HYALOS_TRANSPORT_FD"] {
        assert_eq!(handed(start, name)?.0, "0", "{name}");
    }
    // `attest pinned` read an open of its own, from its start.
    let attests = m.attests();
    assert_eq!(attests.len(), 2);
    assert!(attests.iter().all(|a| line(a, "pos") == Some("0")));
    Ok(())
}

#[test]
fn engine_s_03_6_e1_run_side_the_monitor_holds_kind_1s_credential_and_line_and_no_store_path() -> Res
{
    let m = stored("s-03-6-e1", "1", 0)?;
    report(m.os_run());
    let start = one_live(&m)?;
    let held = targets(&start);
    let kind1 = m.kind_file(1).display().to_string();
    let store = m.store().display().to_string();
    assert_eq!(held.iter().filter(|t| **t == kind1).count(), 1);
    assert_eq!(held.iter().filter(|t| t.starts_with(&store)).count(), 1);
    assert_eq!(held.iter().filter(|t| t.starts_with("/memfd:")).count(), 1);
    // The bindings descriptor holds kind 1's line alone, byte for byte.
    let (_, sum, _) = handed(&start, "HYALOS_BINDINGS_FD")?;
    assert_eq!(sum, sha(m.binding_line(1).as_bytes()));
    assert!(
        !started_lines(&start).contains(&store),
        "the monitor is told a store path"
    );
    Ok(())
}

#[test]
fn engine_s_04_1_e1_engine_side_model_key_is_the_only_model_credential_handed_over() -> Res {
    let m = stored("s-04-1-e1", "none", 1)?;
    let provider = m.config().join("provider.keys");
    m.private(&provider, "anthropic = TOKEN-PROVIDER-stub\n")?;
    let opened = watch(&[provider], WatchFlags::OPEN)?;
    report(m.os_run());
    let start = one_live(&m)?;
    let model = m.store().join("model.key").display().to_string();
    let transport = m.store().join("transport.key").display().to_string();
    let (_, sum, file) = handed(&start, "HYALOS_MODEL_FD")?;
    assert_eq!(file, model);
    assert_eq!(sum, sha(format!("{}\n", model_key()).as_bytes()));
    let attests = m.attests();
    assert_eq!(attests.len(), 1);
    assert_eq!(line(&attests[0], "stdin"), Some(sum.as_str()));
    let store = m.store().display().to_string();
    let mut in_store: Vec<String> = targets(&start)
        .into_iter()
        .filter(|t| t.starts_with(&store))
        .collect();
    in_store.sort();
    assert_eq!(in_store, [model, transport]);
    assert!(!fired(&opened)?, "provider.keys was opened");
    Ok(())
}

#[test]
fn engine_s_04_2_e1_start_side_no_credential_bytes_start_the_monitor_or_attest_pinned() -> Res {
    let m = stored("s-04-2-e1", "1", 1)?;
    report(m.os_run());
    let start = one_live(&m)?;
    let attests = m.attests();
    assert_eq!(attests.len(), 1);
    assert_eq!(line(&attests[0], "argv"), Some("pinned"));
    assert_eq!(env_of(&attests[0]), ["PATH=/usr/bin:/bin"]);
    let model = model_key();
    for (who, lines) in [
        ("the monitor", started_lines(&start)),
        ("attest pinned", started_lines(&attests[0])),
    ] {
        for (n, secret) in [TOKEN_KIND1, TRANSPORT_KEY, model.as_str()]
            .into_iter()
            .enumerate()
        {
            assert!(
                !lines.contains(secret),
                "credential {n} is in {who}'s start"
            );
        }
    }
    Ok(())
}

#[test]
fn engine_s_04_3_e1_run_side_a_key_attest_pinned_refuses_fails_closed_before_the_monitor() -> Res {
    let m = stored("s-04-3-e1", "none", 3)?;
    let key = format!("sk-ant-api03-{}", "x".repeat(20));
    m.private(&m.store().join("model.key"), &format!("{key}\n"))?;
    m.pinned(1)?;
    let said = report(m.os_run());
    failed_before_monitor(&m, &said, "os.model_credential_refused")?;
    assert_eq!(m.attests().len(), 1, "attest pinned ran once");
    assert!(!said.contains(&key), "the refused key is in the report");
    assert!(
        !holds(&m.log_bytes(), &key),
        "the refused key is in the log"
    );
    // Any other end of `attest pinned` is the helper's failure (C18).
    let m = stored("s-04-3-e1-other", "none", 3)?;
    m.pinned(3)?;
    let said = report(m.os_run());
    failed_before_monitor(&m, &said, "os.helper_failed")
}

#[test]
fn engine_s_04_3_e2_run_side_a_107_byte_credential_fails_closed_and_is_never_echoed() -> Res {
    let m = stored("s-04-3-e2", "none", 3)?;
    let key = format!("TOKEN-MODEL-{}", "s".repeat(95));
    assert_eq!(key.len(), 107);
    m.private(&m.store().join("model.key"), &format!("{key}\n"))?;
    m.pinned(1)?;
    let said = report(m.os_run());
    failed_before_monitor(&m, &said, "os.model_credential_refused")?;
    assert!(
        !said.contains(&key),
        "the refused credential is in the report"
    );
    assert!(
        !holds(&m.log_bytes(), &key),
        "the refused credential is in the log"
    );
    Ok(())
}

#[test]
fn engine_s_04_6_e1_engine_side_the_transport_key_comes_from_v1s_store_on_its_descriptor() -> Res {
    let m = stored("s-04-6-e1", "none", 1)?;
    report(m.os_run());
    let start = one_live(&m)?;
    let (pos, sum, file) = handed(&start, "HYALOS_TRANSPORT_FD")?;
    assert_eq!(file, m.store().join("transport.key").display().to_string());
    assert_eq!(pos, "0");
    assert_eq!(sum, sha(format!("{TRANSPORT_KEY}\n").as_bytes()));
    let n = var(&start, "HYALOS_TRANSPORT_FD").ok_or("the variable")?;
    assert!(fds_of(&start).contains(&(n, file)));
    Ok(())
}

#[test]
fn engine_s_04_7_e1_run_side_questions_with_no_usable_model_credential_or_transport_key_fail_closed()
-> Res {
    for (case, reason) in [
        ("model-missing", "os.model_credential_missing"),
        ("model-open", "os.model_credential_unusable"),
        ("transport-missing", "os.transport_key_missing"),
        ("transport-open", "os.transport_key_unusable"),
    ] {
        let m = stored(&format!("s-04-7-e1-{case}"), "none", 17)?;
        let model = case.starts_with("model");
        let file = m
            .store()
            .join(if model { "model.key" } else { "transport.key" });
        if case.ends_with("missing") {
            std::fs::remove_file(&file)?;
        } else {
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644))?;
        }
        let said = report(m.os_run());
        failed_before_monitor(&m, &said, reason)?;
        assert_eq!(m.attests().is_empty(), model, "{case}");
    }
    Ok(())
}

#[test]
fn engine_s_04_7_e2_run_side_no_question_needs_no_model_credential() -> Res {
    let m = stored("s-04-7-e2", "none", 0)?;
    std::fs::remove_file(m.store().join("model.key"))?;
    let said = report(m.os_run());
    assert!(
        said.contains("outcome Succeeded"),
        "the run did not succeed"
    );
    let start = one_live(&m)?;
    assert!(handed_names(&start).is_empty(), "a descriptor is handed");
    assert!(m.attests().is_empty(), "attest pinned ran with no question");
    Ok(())
}

#[test]
fn engine_s_05_2_e2_destination_side_neither_the_webhook_url_nor_the_effect_body_is_in_the_log()
-> Res {
    let m = stored("s-05-2-e2", "1", 0)?;
    m.live("effect")?;
    let said = report(m.os_run());
    assert!(
        said.contains("outcome Succeeded"),
        "the run did not succeed"
    );
    let job = run_events(&m)?
        .iter()
        .find_map(|e| match e {
            Event::JobEnded { job, .. } => Some(job.seq()),
            _ => None,
        })
        .ok_or("a job")?;
    // The run has returned and closed the log. The search covers the WAL, and finds the job.
    let log = m.log_bytes();
    assert!(
        holds(&log, &format!("\"job\":{job}")),
        "the search reads the log"
    );
    // Each needle is where the run left it, so the search is not vacuous.
    let bindings = std::fs::read(m.store().join("bindings"))?;
    let body = std::fs::read(m.run_dir(job).join("effect-body"))?;
    let token = std::fs::read(m.kind_file(1))?;
    assert!(
        holds(&bindings, "discord"),
        "the destination is not in the bindings"
    );
    assert!(
        holds(&body, EFFECT_BODY),
        "the body is not in the run directory"
    );
    assert!(
        holds(&token, TOKEN_KIND1),
        "the webhook URL is not in its file"
    );
    assert!(!holds(&log, "discord"), "the destination is in the log");
    assert!(!holds(&log, EFFECT_BODY), "the effect body is in the log");
    no_credential_in(&m, &said);
    Ok(())
}

/// The advisory-triage program's facts: effect kind 1 and questions, as its contract grants.
fn triage(m: &Machine) -> Res<String> {
    m.store_credentials()?;
    m.facts(TASK, PROGRAM, "1", 17)?;
    let said = report(m.os_run());
    assert!(
        said.contains("outcome Succeeded"),
        "the run did not succeed"
    );
    let start = one_live(m)?;
    assert_eq!(
        handed_names(&start),
        [
            "HYALOS_BINDINGS_FD",
            "HYALOS_EFFECT_FD",
            "HYALOS_MODEL_FD",
            "HYALOS_TRANSPORT_FD"
        ]
    );
    Ok(said)
}

#[test]
fn engine_s_01_1_e1_credential_side_the_advisory_triage_program_starts_its_monitor() -> Res {
    let m = Machine::new("s-01-1-e1")?;
    m.signed()?;
    triage(&m)?;
    let events = run_events(&m)?;
    assert_eq!(
        kinds(&events),
        [
            "task.created",
            "job.started",
            "job.ended",
            "record.linked",
            "task.completed"
        ]
    );
    let substrate = SubstrateName::new("hyalos").ok_or("a substrate name")?;
    assert!(events.iter().any(|e| matches!(
        e,
        Event::JobStarted { substrate: s, .. } if *s == substrate
    )));
    Ok(())
}

#[test]
fn engine_s_02_1_e1_credential_side_a_signed_program_whose_kind_1_the_policy_allows_is_admitted()
-> Res {
    let m = Machine::new("s-02-1-e1")?;
    m.ready()?;
    m.approve(FORBID_KIND_0)?;
    m.decide(PROGRAM, true)?;
    triage(&m)?;
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

#[test]
fn engine_s_02_6_e1_credential_side_the_signed_program_over_strangers_records_is_admitted() -> Res {
    let m = Machine::new("s-02-6-e1")?;
    m.ready()?;
    m.approve(&format!(
        r#"{PERMIT_PROGRAMS}
forbid (principal, action == Action::"run_program", resource) unless {{ principal.tainted && !context.writers_only }};"#
    ))?;
    m.decide(PROGRAM, true)?;
    std::fs::write(m.inputs(), "OSV records strangers wrote\n")?;
    triage(&m)?;
    assert_eq!(
        ended(&run_events(&m)?),
        [(JobOutcome::Succeeded, "os.ok".to_string())]
    );
    Ok(())
}

#[test]
fn engine_8_1_run_side_a_program_with_its_credentials_in_v1s_store_reaches_the_monitor() -> Res {
    for (may_touch, questions, names) in [
        ("0", 0, ["HYALOS_BINDINGS_FD", "HYALOS_EFFECT_FD"]),
        ("1", 0, ["HYALOS_BINDINGS_FD", "HYALOS_EFFECT_FD"]),
        ("none", 2, ["HYALOS_MODEL_FD", "HYALOS_TRANSPORT_FD"]),
    ] {
        let m = stored(
            &format!("8-1-{may_touch}-{questions}"),
            may_touch,
            questions,
        )?;
        let said = report(m.os_run());
        assert!(
            said.contains("outcome Succeeded"),
            "{may_touch} {questions}"
        );
        assert_eq!(handed_names(&one_live(&m)?), names);
        let events = run_events(&m)?;
        assert_eq!(
            ended(&events),
            [(JobOutcome::Succeeded, "os.ok".to_string())]
        );
        assert_eq!(links(&events).len(), 1);
    }
    Ok(())
}

#[test]
fn engine_8_2_descriptor_side_only_the_monitor_inherits_the_handed_descriptors() -> Res {
    let m = stored("8-2", "1", 1)?;
    report(m.os_run());
    let start = one_live(&m)?;
    let store = m.store().display().to_string();
    let held = |start: &str| -> Vec<(String, String)> {
        let mut held: Vec<(String, String)> = fds_of(start)
            .into_iter()
            .filter(|(_, t)| t.starts_with(&store) || t.starts_with("/memfd:"))
            .collect();
        held.sort();
        held
    };
    // `attest pinned` started while the bindings line and kind 1's credential were open, and holds
    // none of them: only its standard input, its own open of the model credential.
    let attests = m.attests();
    assert_eq!(attests.len(), 1);
    let model = m.store().join("model.key").display().to_string();
    assert_eq!(held(attests[0].as_str()), [("0".to_string(), model)]);
    // The monitor holds exactly the four its variables name.
    let mut named: Vec<(String, String)> = handed_of(&start)
        .into_iter()
        .map(|(name, _, _, file)| (var(&start, &name).unwrap_or_default(), file))
        .collect();
    named.sort();
    assert_eq!(named.len(), 4);
    assert_eq!(held(start.as_str()), named);
    // In safe code: `core/` has no `pre_exec` and no `unsafe` for it.
    for source in [
        include_str!("../src/os_launch.rs"),
        include_str!("../src/run_cmd/os.rs"),
    ] {
        let code = source.lines().filter(|l| !l.trim_start().starts_with("//"));
        assert!(!code.clone().any(|l| l.contains("pre_exec")));
        assert!(!code.clone().any(|l| l.contains("unsafe")));
    }
    Ok(())
}

#[test]
fn engine_8_3_engine_side_once_the_run_returns_the_engine_holds_no_credential_descriptor() -> Res {
    for (name, pinned, said_what) in [
        ("8-3-ran", 0, "outcome Succeeded"),
        ("8-3-refused", 1, "reason os.model_credential_refused"),
    ] {
        let m = stored(name, "1", 1)?;
        m.pinned(pinned)?;
        let said = report(m.os_run());
        assert!(said.contains(said_what), "{name}");
        let store = m.store().display().to_string();
        let held: Vec<String> = std::fs::read_dir("/proc/self/fd")?
            .flatten()
            .filter_map(|e| std::fs::read_link(e.path()).ok())
            .map(|t| t.display().to_string())
            .filter(|t| t.starts_with(&store) || t.starts_with("/memfd:bindings"))
            .collect();
        assert!(
            held.is_empty(),
            "{name}: the engine holds {} descriptors",
            held.len()
        );
    }
    Ok(())
}

// Slice 9: `hyalos os fetch` and `hyalos os show` (C1, C4).

/// A machine ready to fetch, with no log.
fn fetching(name: &str) -> Res<Machine> {
    let m = Machine::new(name)?;
    m.fetch_ready()?;
    Ok(m)
}

/// What a fetch of the stub prints: the stub `task-kernel`'s task identity and program.
fn fetch_said() -> String {
    format!("task {TASK}\nprogram {PROGRAM}\n")
}

/// `result` is exit 1 naming `reason` first.
fn refused_with(result: Result<String, (u8, String)>, reason: &str) -> Res {
    match result {
        Err((1, said)) if said.starts_with(&format!("{reason}: ")) => Ok(()),
        other => Err(format!("not refused {reason}: {other:?}").into()),
    }
}

/// The v1 task the run's events completed.
fn task_of(events: &[Event]) -> Res<u64> {
    let task = events.iter().find_map(|e| match e {
        Event::TaskCompleted { task } => Some(task.seq()),
        _ => None,
    });
    Ok(task.ok_or("a completed task")?)
}

/// `hyalos os show <task>` through the binary: its exit code, standard output and error.
fn show(m: &Machine, task: &str) -> Res<(Option<i32>, String, String)> {
    let out = m.run(&["os", "show", task])?;
    let (said, error) = text(&out);
    Ok((out.status.code(), said, error))
}

#[test]
fn engine_s_07_4_e1_show_side_os_show_names_the_task_identity_the_outcome_and_the_record() -> Res {
    // The dry run (`-- --nocapture` prints what `hyalos os show` printed).
    let (m, _, events) = run_scenario("s-07-4-e1", "ok")?;
    let task = task_of(&events)?;
    let (code, said, error) = show(&m, &task.to_string())?;
    println!("hyalos os show {task}:\n{said}");
    assert_eq!(code, Some(0), "{error}");
    // The record's hash is `printf 'STUB-RECORD\n' | sha256sum`.
    let expected = format!(
        "task {task} Completed\njob {} Succeeded os.ok descriptor_held\nhyalos task {TASK}\nprogram {PROGRAM}\nrecord 54e3a2a12ebd352e3e8bbd79351527b6302c1c15b437f02cd955d7fbc3d77852\nlink os.ok\n",
        task + 1
    );
    assert_eq!(said, expected);
    // A run that failed says so, and links no record.
    let (m, _, events) = run_scenario("s-07-4-e1-fail", "fail")?;
    let task = task_of(&events)?;
    let (code, said, _) = show(&m, &task.to_string())?;
    assert_eq!(code, Some(0));
    let job = format!(
        "job {} Failed os.monitor_failed descriptor_held\n",
        task + 1
    );
    assert_eq!(said, format!("task {task} Completed\n{job}"));
    Ok(())
}

#[test]
fn engine_s_07_4_show_side_a_task_with_no_hyalos_job_is_os_no_such_task() -> Res {
    let m = Machine::new("s-07-4")?;
    m.ready()?;
    // With no log there is no task, and none is made.
    let (code, _, error) = show(&m, "1")?;
    assert_eq!(code, Some(1));
    assert!(error.contains("os.no_such_task: "), "{error}");
    assert!(!m.log_path().exists(), "show makes no log");
    // A v1 task with no hyalOS job, and a task the log does not hold.
    let request = digest(TASK)?;
    let at = Timestamp::from_millis(1_000);
    let created = Event::TaskCreated { request };
    let seq = m.engine()?.submit(at, Origin::Engine, created)?.seq;
    for task in [seq, seq + 1] {
        let (code, _, error) = show(&m, &task.to_string())?;
        assert_eq!(code, Some(1), "task {task}");
        assert!(error.contains("os.no_such_task: "), "task {task}: {error}");
    }
    // A task that is not a number is bad usage.
    let (code, _, _) = show(&m, "first")?;
    assert_eq!(code, Some(2));
    Ok(())
}

#[test]
fn engine_s_07_5_fetch_side_the_fetch_writes_the_inputs_and_prints_the_identity() -> Res {
    let m = fetching("s-07-5-fetch")?;
    assert_eq!(m.os_fetch(FETCH_LIMIT), Ok(fetch_said()));
    assert_eq!(std::fs::read_to_string(m.fetched())?, FETCHED);
    // The connector started from the install directory on the package list, the output, the
    // contract and its code file, in order.
    let sources = m.sources();
    let bin = m.source_bin().display().to_string();
    assert_eq!(line(&sources, "argv0"), Some(bin.as_str()));
    let named = m.fetch_args()[..4].join(" ");
    assert_eq!(line(&sources, "argv"), Some(named.as_str()));
    // Then `task-kernel task` read the guest and what the connector wrote.
    let task = format!(
        "argv0 {}\nargv task {} {}\n",
        m.task_kernel().display(),
        m.guest().display(),
        m.fetched().display()
    );
    assert!(m.stub_log().contains(&task), "{}", m.stub_log());
    Ok(())
}

#[test]
fn engine_s_07_5_e1_fetch_side_the_customers_identifier_for_the_fetched_task_lets_the_run_proceed()
-> Res {
    let m = fetching("s-07-5-e1")?;
    let said = m.os_fetch(FETCH_LIMIT).map_err(|e| format!("{e:?}"))?;
    let task = line(&said, "task").ok_or("a task line")?;
    let program = line(&said, "program").ok_or("a program line")?;
    // The operator signs the printed program; the customer authorises the printed task and gives
    // the operator its identifier, `AUTHORISATION`.
    m.approve(PERMIT_PROGRAMS)?;
    m.decide(program, true)?;
    let args = [
        m.guest().display().to_string(),
        m.fetched().display().to_string(),
        "--authorisation".to_string(),
        AUTHORISATION.to_string(),
    ];
    let ran = report(m.os_run_with(&args));
    assert!(ran.contains("outcome Succeeded"), "{ran}");
    assert!(ran.contains(&format!("hyalos task {task}\n")), "{ran}");
    let lives = m.lives();
    let identifier = format!("HYALOS_NOTARY_AUTHORISATION={AUTHORISATION}");
    assert!(env_of(&lives[0]).contains(&identifier));
    // The monitor ran on a copy of exactly what the fetch wrote.
    assert_eq!(
        std::fs::read_to_string(m.run_dir(4).join("inputs"))?,
        FETCHED
    );
    Ok(())
}

#[test]
fn engine_9_1_fetch_side_no_event_no_credential_and_exactly_c1s_environment() -> Res {
    let m = fetching("9-1")?;
    m.store_credentials()?;
    let keys = [
        m.store().join("bindings"),
        m.kind_file(0),
        m.kind_file(1),
        m.store().join("model.key"),
        m.store().join("transport.key"),
        m.config().join("engine.key"),
        m.ledger().join("ledger-key.pem"),
    ];
    let opened = watch(&keys, WatchFlags::OPEN | WatchFlags::ACCESS)?;
    let said = m.os_fetch(FETCH_LIMIT);
    assert_eq!(said, Ok(fetch_said()));
    assert!(!fired(&opened)?, "no credential or key was opened");
    assert!(!m.log_path().exists(), "no event was written");
    let sources = m.sources();
    assert_eq!(
        env_of(&sources),
        ["HOME=/nonexistent", "PATH=/usr/bin:/bin"]
    );
    // Standard input is `/dev/null`, and no descriptor the engine opened reached the connector:
    // beyond its standard streams it holds only its shell's own open of the script, and the
    // stub's own redirect into the file it records its descriptors in.
    let fds = fds_of(&sources);
    let null = ("0".to_string(), "/dev/null".to_string());
    assert!(fds.contains(&null), "{fds:?}");
    let (root, script) = (m.root.display().to_string(), m.source_bin());
    let script = script.display().to_string();
    let record = m.root.join("source.fds").display().to_string();
    let ours: Vec<&(String, String)> = fds
        .iter()
        .filter(|(_, t)| t.starts_with(&root) && *t != script && *t != record)
        .collect();
    assert!(ours.is_empty(), "{ours:?}");
    Ok(())
}

#[test]
fn engine_9_2_fetch_side_connector_exits_and_unreadable_facts_give_their_codes() -> Res {
    for (case, reason) in [
        ("fail", "os.fetch_failed"),
        ("empty", "os.fetch_empty"),
        ("other", "os.fetch_failed"),
        ("signal", "os.fetch_failed"),
    ] {
        let m = fetching(&format!("9-2-{case}"))?;
        m.source(case)?;
        refused_with(m.os_fetch(FETCH_LIMIT), reason)?;
        assert!(!m.sources().is_empty(), "{case}: the connector started");
        assert!(m.stub_log().is_empty(), "{case}: task-kernel never started");
        assert!(!m.log_path().exists(), "{case}: nothing is written");
    }
    // Fact lines out of their forms, and a `task-kernel task` that fails.
    let m = fetching("9-2-junk")?;
    m.facts_text("not facts\n")?;
    refused_with(m.os_fetch(FETCH_LIMIT), "os.facts_unreadable")?;
    let m = fetching("9-2-kernel")?;
    m.scenario("fail")?;
    refused_with(m.os_fetch(FETCH_LIMIT), "os.facts_unreadable")?;
    assert!(!m.log_path().exists(), "nothing is written");
    Ok(())
}

#[test]
fn engine_9_3_show_side_never_opens_the_record_and_a_held_job_prints_its_program() -> Res {
    let (m, _, events) = run_scenario("9-3", "ok")?;
    let task = task_of(&events)?.to_string();
    let record = m.run_dir(4).join("record");
    let opened = watch(
        &[record.clone(), m.run_dir(4)],
        WatchFlags::OPEN | WatchFlags::ACCESS,
    )?;
    let (code, said, error) = show(&m, &task)?;
    assert_eq!(code, Some(0), "{error}");
    assert!(
        said.contains(&format!("record {STUB_RECORD_SHA256}\n")),
        "{said}"
    );
    assert!(
        !fired(&opened)?,
        "the run directory and record were never opened"
    );
    // With the record gone it prints the same: it reads the log alone.
    std::fs::remove_file(&record)?;
    assert_eq!(show(&m, &task)?.1, said);
    // A held job has no link: its program comes from its hold (P6).
    let m = Machine::new("9-3-held")?;
    m.ready()?;
    m.approve(PERMIT_PROGRAMS)?;
    let ran = report(m.os_run());
    let task = line(&ran, "task").ok_or("a task line")?;
    let (code, said, error) = show(&m, task)?;
    assert_eq!(code, Some(0), "{error}");
    let job = format!(
        "job {} Held os.program_unsigned descriptor_held\n",
        line(&ran, "job").ok_or("a job line")?
    );
    assert_eq!(
        said,
        format!("task {task} Held\n{job}held program {PROGRAM}\n")
    );
    Ok(())
}

#[test]
fn engine_9_4_fetch_side_a_connector_past_its_limit_is_killed_and_is_os_fetch_failed() -> Res {
    let m = fetching("9-4")?;
    m.source("hang")?;
    let began = Instant::now();
    let result = m.os_fetch(Duration::from_secs(2));
    let took = began.elapsed();
    let said = format!("{result:?}");
    refused_with(result, "os.fetch_failed")?;
    assert!(!said.contains("os.helper_timeout"), "{said}");
    assert!(took >= Duration::from_secs(2), "{took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    let pid = m.pid("source.pid").ok_or("the connector's pid")?;
    assert!(!alive(pid), "the connector was killed");
    assert!(m.stub_log().is_empty(), "task-kernel never started");
    Ok(())
}
