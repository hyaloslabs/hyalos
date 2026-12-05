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

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use hyalos::run_cmd::os::{Facts, KINDS, os_request};
use hyalos_log::{Log, LogKey};
use hyalos_types::{
    CredentialTier, Digest, Event, Gate, JobOutcome, Origin, ReasonCode, Resolution, Signed,
    SubstrateName, Timestamp,
};

mod os_fixture;

use os_fixture::*;

/// A permit for programs that forbids effect kind 1 (S-02.4.e1).
const FORBID_KIND_1: &str = r#"permit (principal, action == Action::"run_program", resource);
forbid (principal, action == Action::"run_program", resource) when { resource.name == "effect.1" };"#;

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

// 6.1 to 6.8.

#[test]
fn engine_6_1_run_side_a_program_that_needs_a_credential_fails_closed_before_its_monitor() -> Res {
    for (may_touch, questions, reason) in [
        ("0", 0, "os.effect_credential_missing"),
        ("1", 0, "os.effect_credential_missing"),
        ("none", 2, "os.model_credential_missing"),
    ] {
        let m = Machine::new(&format!("6-1-{may_touch}-{questions}"))?;
        m.signed()?;
        m.facts(TASK, PROGRAM, may_touch, questions)?;
        report(m.os_run());
        assert!(m.lives().is_empty(), "{reason}");
        let events = run_events(&m)?;
        assert_eq!(ended(&events), [(JobOutcome::Failed, reason.to_string())]);
        assert!(links(&events).is_empty());
    }
    Ok(())
}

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
