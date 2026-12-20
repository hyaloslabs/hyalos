//! Schema 27 (ADR-0148): the operator signs and revokes a hyalOS program with `program.decided`, a
//! hyalOS job's record is linked with `record.linked`, and every hyalOS job carries the
//! `descriptor_held` tier. Only their `Engine` calls write the two new events, and a log written at
//! version 26 still loads.

use std::path::PathBuf;

use hyalos_engine::{
    Admission, ApprovalError, Decider, Engine, EngineError, RecordLink, RuleViolation, State,
    TaskStatus, approvals, replay,
};
use hyalos_log::{Log, LogKey};
use hyalos_types::snapshot::StateImage;
use hyalos_types::{
    Attestation, CredentialTier, Digest, Event, JobId, JobOutcome, OperatorKey, Origin, ReasonCode,
    Resolution, Signed, SubstrateName, TaskId, Timestamp,
};

type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn key() -> LogKey {
    LogKey::from_seed([9; 32])
}

fn operator() -> OperatorKey {
    OperatorKey::from_seed(&[0x0e; 32])
}

fn at(n: u64) -> Timestamp {
    Timestamp::from_millis(1_000 * n)
}

fn d(byte: u8) -> Digest {
    Digest::from_bytes([byte; 32])
}

fn code(text: &str) -> Res<ReasonCode> {
    Ok(ReasonCode::new(text).ok_or("a reason code")?)
}

fn path(name: &str) -> Res<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("os-programs-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("events.db"))
}

fn engine(name: &str) -> Res<(PathBuf, Engine)> {
    let p = path(name)?;
    let e = Engine::open(&p, key())?.with_operator(operator());
    Ok((p, e))
}

fn sign(e: &mut Engine, n: u64, program: Digest) -> Result<hyalos_log::Head, EngineError> {
    let reason = ReasonCode::new("os.program_signed").unwrap_or_else(ReasonCode::unavailable);
    e.decide_program(at(n), program, true, Decider::Human, reason)
}

fn revoke(e: &mut Engine, n: u64, program: Digest) -> Result<hyalos_log::Head, EngineError> {
    let reason = ReasonCode::new("os.program_revoked").unwrap_or_else(ReasonCode::unavailable);
    e.decide_program(at(n), program, false, Decider::Human, reason)
}

fn stands(e: &Engine, program: Digest) -> Option<bool> {
    e.state()
        .programs()
        .iter()
        .find(|p| p.program == program)
        .map(|p| p.stands)
}

fn link(record: u8) -> Res<RecordLink> {
    Ok(RecordLink {
        task: d(0x71),
        program: d(0x72),
        record: d(record),
        outcome: code("os.ok")?,
    })
}

fn rows(p: &std::path::Path) -> Res<Vec<(u64, Timestamp, String)>> {
    Ok(Log::open(p, key())?
        .events()?
        .into_iter()
        .map(|e| (e.seq, e.at, e.kind))
        .collect())
}

// ---- 2.1 and S-02.9: the operator's decision ----------------------------------------------------

#[test]
fn engine_2_1_engine_side_signing_a_program_that_stands_is_refused_os_already_signed() -> Res {
    let (p, mut e) = engine("already-signed")?;
    sign(&mut e, 1, d(1))?;
    let before = rows(&p)?;
    let refused = sign(&mut e, 2, d(1));
    assert!(
        matches!(
            &refused,
            Err(EngineError::Rule(RuleViolation::AlreadySigned(program))) if *program == d(1)
        ),
        "{refused:?}"
    );
    let message = refused.err().ok_or("refused")?.to_string();
    assert!(message.contains("os.already_signed"), "{message}");
    assert_eq!(rows(&p)?, before, "nothing was written");
    Ok(())
}

#[test]
fn engine_2_1_engine_side_revoking_a_program_that_does_not_stand_is_refused_os_not_signed() -> Res {
    let (p, mut e) = engine("not-signed")?;
    // Never signed.
    let refused = revoke(&mut e, 1, d(2));
    assert!(
        matches!(
            &refused,
            Err(EngineError::Rule(RuleViolation::NotSigned(program))) if *program == d(2)
        ),
        "{refused:?}"
    );
    let message = refused.err().ok_or("refused")?.to_string();
    assert!(message.contains("os.not_signed"), "{message}");
    assert!(rows(&p)?.is_empty(), "nothing was written");
    // Revoked already: revoked to revoked is refused as unsigned to revoked is.
    sign(&mut e, 2, d(2))?;
    revoke(&mut e, 3, d(2))?;
    assert!(matches!(
        revoke(&mut e, 4, d(2)),
        Err(EngineError::Rule(RuleViolation::NotSigned(_)))
    ));
    assert_eq!(rows(&p)?.len(), 2);
    Ok(())
}

#[test]
fn engine_2_1_engine_side_a_decider_other_than_a_human_is_refused() -> Res {
    let (p, mut e) = engine("not-human")?;
    for decider in [Decider::Policy, Decider::Verifier] {
        let refused = e.decide_program(at(1), d(3), true, decider, code("os.program_signed")?);
        assert!(
            matches!(
                refused,
                Err(EngineError::Rule(RuleViolation::ProgramNeedsAHuman { .. }))
            ),
            "{decider:?}: {refused:?}"
        );
    }
    // Nor may anyone but a human revoke one: the decision is the operator's either way.
    sign(&mut e, 2, d(3))?;
    let refused = e.decide_program(at(3), d(3), false, Decider::Policy, code("os.x")?);
    assert!(matches!(
        refused,
        Err(EngineError::Rule(RuleViolation::ProgramNeedsAHuman {
            by: Resolution::Policy
        }))
    ));
    assert_eq!(rows(&p)?.len(), 1);
    Ok(())
}

#[test]
fn engine_s_02_9_decision_side_a_signature_stands_until_a_later_decision_revokes_it() -> Res {
    let (p, mut e) = engine("stands")?;
    assert_eq!(stands(&e, d(4)), None, "unsigned");
    sign(&mut e, 1, d(4))?;
    assert_eq!(stands(&e, d(4)), Some(true));
    // Other events do not touch it.
    e.submit(at(2), Origin::Engine, Event::TaskCreated { request: d(9) })?;
    assert_eq!(stands(&e, d(4)), Some(true));
    revoke(&mut e, 3, d(4))?;
    assert_eq!(stands(&e, d(4)), Some(false));
    sign(&mut e, 4, d(4))?;
    assert_eq!(stands(&e, d(4)), Some(true));
    // Each decision is signed by the operator, and the log check accepts every one.
    let found = approvals(&p, &[], &key().public(), Some(&operator().public()))?;
    assert_eq!(found.signed, vec![1, 3, 4]);
    drop(e);
    // The decision survives a reopen, as replay rebuilds it.
    let reopened = Engine::open(&p, key())?;
    assert_eq!(stands(&reopened, d(4)), Some(true));
    assert_eq!(
        reopened.state().programs().len(),
        1,
        "one entry per program"
    );
    Ok(())
}

#[test]
fn engine_s_02_9_e3_a_program_decision_signed_with_another_key_fails_the_approvals_check() -> Res {
    let p = path("other-key")?;
    let mut e = Engine::open(&p, key())?.with_operator(OperatorKey::from_seed(&[0x5a; 32]));
    sign(&mut e, 1, d(5))?;
    drop(e);
    let refused = approvals(&p, &[], &key().public(), Some(&operator().public()));
    assert!(
        matches!(refused, Err(ApprovalError::WrongOperator { seq: 1 })),
        "{refused:?}"
    );
    // And one the engine writes with its own key alone, unsigned, fails too.
    let p = path("unsigned")?;
    let event = Event::ProgramDecided {
        program: d(5),
        stands: true,
        by: Resolution::Human,
        reason: code("os.program_signed")?,
        signed: Signed::None,
    };
    Log::open(&p, key())?.append(
        at(1),
        Origin::Engine,
        event.kind(),
        hyalos_types::event::SCHEMA_VERSION,
        &event.encode()?,
    )?;
    let refused = approvals(&p, &[], &key().public(), Some(&operator().public()));
    assert!(
        matches!(refused, Err(ApprovalError::Unsigned { seq: 1 })),
        "{refused:?}"
    );
    Ok(())
}

// ---- 2.2: what the state refuses of a link ------------------------------------------------------

fn apply(state: &mut State, seq: u64, event: &Event) -> Result<(), RuleViolation> {
    state.apply_written(
        seq,
        at(seq),
        Origin::Engine,
        hyalos_types::event::SCHEMA_VERSION,
        event,
    )
}

fn started(task: u64, credentials: CredentialTier) -> Event {
    Event::JobStarted {
        task: TaskId::from_seq(task),
        substrate: SubstrateName::new("hyalos").unwrap_or_else(SubstrateName::unrecorded),
        credentials,
        attestation: Attestation::no_hardware_root(),
    }
}

fn linked(job: u64) -> Res<Event> {
    Ok(Event::RecordLinked {
        job: JobId::from_seq(job),
        task: d(0x71),
        program: d(0x72),
        record: d(0x73),
        outcome: code("os.ok")?,
    })
}

fn ended(job: u64) -> Res<Event> {
    Ok(Event::JobEnded {
        job: JobId::from_seq(job),
        outcome: JobOutcome::Succeeded,
        reason: code("os.ok")?,
    })
}

#[test]
fn engine_2_2_state_side_refuses_a_link_for_an_unknown_running_v1_or_linked_job() -> Res {
    let mut state = State::default();
    apply(&mut state, 1, &Event::TaskCreated { request: d(1) })?;
    apply(&mut state, 2, &started(1, CredentialTier::DescriptorHeld))?;
    let refused = |state: &mut State, seq, job| -> Res {
        let before = state.clone();
        let result = apply(state, seq, &linked(job)?);
        assert_eq!(
            result,
            Err(RuleViolation::LinkRefused(JobId::from_seq(job))),
            "job {job}"
        );
        assert_eq!(*state, before, "a refused event changes nothing");
        Ok(())
    };
    // An unknown job.
    refused(&mut state, 3, 99)?;
    // A hyalOS job that has not ended.
    refused(&mut state, 3, 2)?;
    // A v1 job, ended, that is not a hyalOS job.
    apply(&mut state, 3, &ended(2)?)?;
    apply(&mut state, 4, &Event::TaskCreated { request: d(2) })?;
    apply(&mut state, 5, &started(4, CredentialTier::BrokerHeld))?;
    apply(&mut state, 6, &ended(5)?)?;
    refused(&mut state, 7, 5)?;
    assert_eq!(state.os_jobs(), [JobId::from_seq(2)]);
    // The ended hyalOS job takes one link, and only one.
    apply(&mut state, 7, &linked(2)?)?;
    assert_eq!(state.links().len(), 1);
    assert_eq!(state.links()[0].job, JobId::from_seq(2));
    refused(&mut state, 8, 2)?;
    Ok(())
}

// ---- 2.3: the one-write sequences ----------------------------------------------------------------

#[test]
fn engine_2_3_engine_side_start_os_job_writes_task_created_and_job_started_in_one_write() -> Res {
    let (p, mut e) = engine("start")?;
    // Another task first, so the new task's id is not 1.
    e.submit(at(1), Origin::Engine, Event::TaskCreated { request: d(8) })?;
    let job = e.start_os_job(at(2), d(9))?;
    assert_eq!(job, JobId::from_seq(3));
    let written = rows(&p)?;
    assert_eq!(
        written[1..],
        [
            (2, at(2), "task.created".to_string()),
            (3, at(2), "job.started".to_string()),
        ]
    );
    let events = Log::open(&p, key())?.events()?;
    let started = Event::decode(
        &events[2].kind,
        events[2].schema_version,
        &events[2].payload,
    )?;
    assert_eq!(
        started,
        Event::JobStarted {
            task: TaskId::from_seq(2),
            substrate: SubstrateName::new("hyalos").ok_or("substrate")?,
            credentials: CredentialTier::DescriptorHeld,
            attestation: Attestation::None(code("attestation.hyalos_record")?),
        }
    );
    assert_eq!(e.state().jobs()[&job].task, TaskId::from_seq(2));
    assert_eq!(e.state().tasks()[&TaskId::from_seq(2)].request, d(9));
    assert_eq!(e.state().os_jobs(), [job]);
    Ok(())
}

#[test]
fn engine_2_3_engine_side_end_os_job_writes_ended_linked_and_completed_in_one_write() -> Res {
    let (p, mut e) = engine("end-linked")?;
    let job = e.start_os_job(at(1), d(1))?;
    let head = e.end_os_job(
        at(2),
        job,
        JobOutcome::Succeeded,
        code("os.ok")?,
        Some(link(0x73)?),
    )?;
    assert_eq!(head.seq, 5);
    assert_eq!(
        rows(&p)?[2..],
        [
            (3, at(2), "job.ended".to_string()),
            (4, at(2), "record.linked".to_string()),
            (5, at(2), "task.completed".to_string()),
        ]
    );
    let state = e.state();
    assert!(state.tasks()[&TaskId::from_seq(1)].completed_at.is_some());
    assert_eq!(state.links()[0].job, job);
    assert_eq!(state.links()[0].task, d(0x71));
    assert_eq!(state.links()[0].program, d(0x72));
    assert_eq!(state.links()[0].record, d(0x73));
    // A second end, with a link or without, is refused and writes nothing.
    let again = e.end_os_job(
        at(3),
        job,
        JobOutcome::Failed,
        code("os.monitor_failed")?,
        Some(link(0x74)?),
    );
    assert!(again.is_err(), "{again:?}");
    assert_eq!(rows(&p)?.len(), 5);
    Ok(())
}

#[test]
fn engine_2_3_engine_side_end_os_job_without_a_link_writes_ended_and_completed() -> Res {
    let (p, mut e) = engine("end-unlinked")?;
    let job = e.start_os_job(at(1), d(1))?;
    e.end_os_job(
        at(2),
        job,
        JobOutcome::Failed,
        code("os.record_unreadable")?,
        None,
    )?;
    assert_eq!(
        rows(&p)?[2..],
        [
            (3, at(2), "job.ended".to_string()),
            (4, at(2), "task.completed".to_string()),
        ]
    );
    assert!(e.state().links().is_empty());
    assert_eq!(
        e.state().jobs()[&job].ended.as_ref().map(|e| &e.reason),
        Some(&code("os.record_unreadable")?)
    );
    Ok(())
}

#[test]
fn engine_2_3_engine_side_a_refused_link_leaves_the_job_running_with_nothing_written() -> Res {
    // A v1 job is not a hyalOS job, so its link is refused, and with it the end and the completion
    // written in the same write: none of the three is half written.
    let (p, mut e) = engine("end-refused")?;
    let task = TaskId::from_seq(
        e.submit(at(1), Origin::Engine, Event::TaskCreated { request: d(1) })?
            .seq,
    );
    let job = JobId::from_seq(
        e.submit(
            at(2),
            Origin::Engine,
            started(task.seq(), CredentialTier::BrokerHeld),
        )?
        .seq,
    );
    let before = rows(&p)?;
    let refused = e.end_os_job(
        at(3),
        job,
        JobOutcome::Succeeded,
        code("os.ok")?,
        Some(link(0x73)?),
    );
    assert!(
        matches!(
            refused,
            Err(EngineError::Rule(RuleViolation::LinkRefused(j))) if j == job
        ),
        "{refused:?}"
    );
    assert_eq!(rows(&p)?, before);
    assert!(e.state().jobs()[&job].is_running());
    // An unknown job is refused at its end.
    let unknown = e.end_os_job(
        at(3),
        JobId::from_seq(99),
        JobOutcome::Failed,
        code("os.x")?,
        None,
    );
    assert!(
        matches!(
            unknown,
            Err(EngineError::Rule(RuleViolation::UnknownJob(_)))
        ),
        "{unknown:?}"
    );
    assert_eq!(rows(&p)?, before);
    Ok(())
}

// ---- 2.4: the image ------------------------------------------------------------------------------

#[test]
fn engine_2_4_engine_side_a_version_19_image_restores_a_state_with_no_hyalos_records() -> Res {
    let (_, mut e) = engine("image")?;
    let job = e.start_os_job(at(1), d(1))?;
    e.end_os_job(
        at(2),
        job,
        JobOutcome::Succeeded,
        code("os.ok")?,
        Some(link(3)?),
    )?;
    sign(&mut e, 3, d(0x72))?;
    let image = e
        .state()
        .to_image()
        .map_err(|j| format!("job {j} pending"))?;
    assert_eq!(hyalos_types::snapshot::STATE_VERSION, 20);
    // Today's image round-trips with every hyalOS record.
    let back = State::from_image(StateImage::decode(20, &image.encode()?)?)?;
    assert_eq!(back, *e.state());
    // The same image as version 19 wrote it, without the three fields, which are the last, loads
    // with none.
    let text = String::from_utf8(image.encode()?)?;
    let cut = text.find(r#","programs":"#).ok_or("no programs field")?;
    assert!(text[cut..].contains(r#""links":"#) && text[cut..].contains(r#""os_jobs":"#));
    let old = format!("{}}}", &text[..cut]);
    let restored = State::from_image(StateImage::decode(19, old.as_bytes())?)?;
    assert!(restored.programs().is_empty());
    assert!(restored.links().is_empty());
    assert!(restored.os_jobs().is_empty());
    assert_eq!(restored.tasks(), e.state().tasks());
    assert_eq!(restored.jobs(), e.state().jobs());
    Ok(())
}

// ---- S-05.4: only the engine calls write the two events ------------------------------------------

#[test]
fn engine_s_05_4_e1_a_raw_submit_of_either_new_event_is_refused() -> Res {
    let (p, mut e) = engine("raw")?;
    let job = e.start_os_job(at(1), d(1))?;
    e.submit(at(2), Origin::Engine, ended(job.seq())?)?;
    let before = (rows(&p)?, e.state().clone());
    let decided = Event::ProgramDecided {
        program: d(5),
        stands: true,
        by: Resolution::Human,
        reason: code("os.program_signed")?,
        signed: Signed::None,
    };
    for event in [decided, linked(job.seq())?] {
        let kind = event.kind();
        for result in [
            e.submit(at(3), Origin::Engine, event.clone()),
            e.submit_all(at(3), &[(Origin::Engine, event.clone())]),
        ] {
            assert!(
                matches!(
                    &result,
                    Err(EngineError::Rule(RuleViolation::ThroughTheEngineApi { kind: k })) if *k == kind
                ),
                "{kind}: {result:?}"
            );
        }
        assert_eq!((rows(&p)?, e.state().clone()), before, "{kind}");
    }
    Ok(())
}

#[test]
fn engine_s_05_4_e2_the_broker_sending_either_new_event_is_refused() -> Res {
    let (p, mut e) = engine("broker")?;
    let job = e.start_os_job(at(1), d(1))?;
    e.submit(at(2), Origin::Engine, ended(job.seq())?)?;
    let before = (rows(&p)?, e.state().clone());
    let decided = Event::ProgramDecided {
        program: d(5),
        stands: true,
        by: Resolution::Human,
        reason: code("os.program_signed")?,
        signed: Signed::None,
    };
    for event in [decided, linked(job.seq())?] {
        let kind = event.kind();
        assert!(!event.may_come_from(Origin::Broker), "{kind}");
        for result in [
            e.submit(at(3), Origin::Broker, event.clone()),
            e.submit_all(at(3), &[(Origin::Broker, event.clone())]),
        ] {
            assert!(
                matches!(
                    &result,
                    Err(EngineError::Rule(RuleViolation::OriginNotAllowed {
                        kind: k,
                        origin: Origin::Broker
                    })) if *k == kind
                ),
                "{kind}: {result:?}"
            );
        }
        assert_eq!((rows(&p)?, e.state().clone()), before, "{kind}");
    }
    Ok(())
}

// ---- S-05.5: a version 26 log ---------------------------------------------------------------------

/// A log as a version 26 build wrote it: each row raw, at version 26, the payloads in that version's
/// form. Nothing in it was made by this build's code.
fn version_26_log(name: &str) -> Res<PathBuf> {
    let p = path(name)?;
    let mut log = Log::open(&p, key())?;
    let h = |b: u8| format!("{b:02x}").repeat(32);
    let rows = [
        ("task.created", format!(r#"{{"kind":"task.created","request":"{}"}}"#, h(1))),
        (
            "job.started",
            r#"{"kind":"job.started","task":1,"substrate":"container.podman","credentials":"broker_held","attestation":{"none":"attestation.no_hardware_root"}}"#.to_string(),
        ),
        (
            "gate.answered",
            format!(
                r#"{{"kind":"gate.answered","job":2,"gate":"egress","inputs":"{}","answer":"allow","reason":"egress.allowed"}}"#,
                h(2)
            ),
        ),
        (
            "job.values",
            r#"{"kind":"job.values","job":2,"values":[{"choice":1},{"bool":true}]}"#.to_string(),
        ),
        (
            "job.ended",
            r#"{"kind":"job.ended","job":2,"outcome":"succeeded","reason":"step.submitted"}"#.to_string(),
        ),
        ("task.completed", r#"{"kind":"task.completed","task":1}"#.to_string()),
        ("task.created", format!(r#"{{"kind":"task.created","request":"{}"}}"#, h(3))),
        (
            "plugin.snapshot_imported",
            format!(
                r#"{{"kind":"plugin.snapshot_imported","digest":"{}","signed_at":1794878463000}}"#,
                h(4)
            ),
        ),
        (
            "plugin.index_accepted",
            format!(
                r#"{{"kind":"plugin.index_accepted","location":"https://plugins.example/v1","digest":"{}","signed_at":1794950000000}}"#,
                h(5)
            ),
        ),
    ];
    for (n, (kind, payload)) in (1..).zip(rows) {
        log.append(at(n), Origin::Engine, kind, 26, payload.as_bytes())?;
    }
    Ok(p)
}

#[test]
fn engine_s_05_5_e1_a_version_26_log_loads_and_replays_to_the_same_state() -> Res {
    let p = version_26_log("v26")?;
    let stored = Log::open(&p, key())?.events()?;
    assert!(stored.iter().all(|e| e.schema_version == 26));
    let e = Engine::open(&p, key())?;
    let state = e.state();

    // The state, field by field, as the rows above say it is.
    assert_eq!(state.last_seq(), 9);
    assert_eq!(state.last_at(), Some(at(9)));
    assert_eq!(state.tasks().len(), 2);
    let first = &state.tasks()[&TaskId::from_seq(1)];
    assert_eq!(first.request, d(1));
    assert_eq!(first.created_at, at(1));
    assert_eq!(first.completed_at, Some(at(6)));
    assert!(first.open_holds.is_empty());
    assert!(first.cancelled.is_none());
    let second = &state.tasks()[&TaskId::from_seq(7)];
    assert_eq!(second.request, d(3));
    assert_eq!(second.completed_at, None);
    assert_eq!(state.jobs().len(), 1);
    let job = &state.jobs()[&JobId::from_seq(2)];
    assert_eq!(job.task, TaskId::from_seq(1));
    assert_eq!(job.started_at, at(2));
    let ended = job.ended.as_ref().ok_or("an ended job")?;
    assert_eq!((ended.at, ended.outcome), (at(5), JobOutcome::Succeeded));
    assert_eq!(ended.reason, code("step.submitted")?);
    assert_eq!(
        job.values,
        Some(vec![
            hyalos_types::TypedValue::Choice(1),
            hyalos_types::TypedValue::Bool(true)
        ])
    );
    assert!(state.holds().is_empty());
    let root = state.trusted_root().ok_or("a trusted root")?;
    assert_eq!((root.seq, root.digest), (8, d(4)));
    assert_eq!(root.signed_at, Timestamp::from_millis(1_794_878_463_000));
    let location = hyalos_types::IndexLocation::new("https://plugins.example/v1").ok_or("index")?;
    let index = state.accepted_index(&location).ok_or("an index")?;
    assert_eq!((index.seq, index.digest), (9, d(5)));
    assert!(state.policy().is_none());
    assert!(state.agents().is_empty());
    // A version 26 log holds no hyalOS record, and its job is not a hyalOS job.
    assert!(state.programs().is_empty());
    assert!(state.links().is_empty());
    assert!(state.os_jobs().is_empty());

    // It replays to the same state, and reopens to it.
    assert_eq!(replay(&stored)?, *state);
    let state = state.clone();
    drop(e);
    let mut e = Engine::open(&p, key())?.with_operator(operator());
    assert_eq!(*e.state(), state);

    // The log carries on at version 27, and the mixed log still loads.
    sign(&mut e, 10, d(6))?;
    let job = e.start_os_job(at(11), d(7))?;
    drop(e);
    let versions: Vec<u32> = Log::open(&p, key())?
        .events()?
        .iter()
        .map(|e| e.schema_version)
        .collect();
    assert_eq!(versions, [vec![26; 9], vec![27; 3]].concat());
    let reopened = Engine::open(&p, key())?;
    assert_eq!(reopened.state().os_jobs(), [job]);
    assert_eq!(stands(&reopened, d(6)), Some(true));
    Ok(())
}

/// `docs/plans/hyalos-kernel-agent` Slice 5, 5.5 (design.md §2.4): `start_os_job_on` starts a hyalOS
/// job on a task that is already open, an agent-started task, in one write of `job.started` alone,
/// with the tier and attestation `start_os_job` gives; the job joins `os_jobs`, so its record can be
/// linked; and a second job, while the first runs, or a job on a task that is not open, is refused.
#[test]
fn local_5_5_start_os_job_on_starts_a_job_on_an_open_task() -> Res {
    let (p, mut e) = engine("start-on")?;
    e.submit(at(1), Origin::Engine, Event::TaskCreated { request: d(9) })?;
    let task = TaskId::from_seq(1);
    let job = e.start_os_job_on(at(2), task)?;
    assert_eq!(job, JobId::from_seq(2));
    assert_eq!(rows(&p)?[1..], [(2, at(2), "job.started".to_string())]);
    let events = Log::open(&p, key())?.events()?;
    let started = Event::decode(
        &events[1].kind,
        events[1].schema_version,
        &events[1].payload,
    )?;
    assert_eq!(started, started_on(1)?);
    assert_eq!(e.state().jobs()[&job].task, task);
    assert_eq!(e.state().os_jobs(), [job]);
    assert!(
        e.start_os_job_on(at(3), task).is_err(),
        "one running job per task"
    );
    e.end_os_job(
        at(4),
        job,
        JobOutcome::Succeeded,
        code("os.ok")?,
        Some(link(0x73)?),
    )?;
    assert_eq!(e.state().links().len(), 1, "its record is linked");
    assert!(
        e.start_os_job_on(at(5), task).is_err(),
        "the task has ended"
    );
    assert!(
        e.start_os_job_on(at(6), TaskId::from_seq(99)).is_err(),
        "no such task"
    );
    assert_eq!(rows(&p)?.len(), 5, "nothing written by a refusal");
    // `start_os_job` keeps its one write of both events.
    let job = e.start_os_job(at(7), d(10))?;
    assert_eq!(e.state().jobs()[&job].task, TaskId::from_seq(job.seq() - 1));
    Ok(())
}

/// `job.started` of a hyalOS job on task `task`, as both engine calls write it.
fn started_on(task: u64) -> Res<Event> {
    Ok(Event::JobStarted {
        task: TaskId::from_seq(task),
        substrate: SubstrateName::new("hyalos").ok_or("substrate")?,
        credentials: CredentialTier::DescriptorHeld,
        attestation: Attestation::None(code("attestation.hyalos_record")?),
    })
}

/// Slice 5, 5.2 (design.md §2.5, §4): a revoke recorded after `job.started` and before the second
/// admission makes that admission `Unsigned`, and the agent's runner ends the job `failed
/// os.program_unsigned`, never `Held`. The engine orders the events, so no thread race is needed.
#[test]
fn local_5_2_a_revoke_after_job_started_fails_the_job() -> Res {
    let (_, mut e) = engine("revoke-after-start")?;
    let program = d(0x72);
    sign(&mut e, 1, program)?;
    e.submit(at(2), Origin::Engine, Event::TaskCreated { request: d(9) })?;
    let task = TaskId::from_seq(2);
    let job = e.start_os_job_on(at(3), task)?;
    revoke(&mut e, 4, program)?;
    assert_eq!(e.admit_program(program, &[]), Admission::Unsigned);
    let reason = code("os.program_unsigned")?;
    e.end_os_job(at(5), job, JobOutcome::Failed, reason.clone(), None)?;
    let ended = e.state().jobs()[&job]
        .ended
        .clone()
        .ok_or("the job ended")?;
    assert_eq!((ended.outcome, ended.reason), (JobOutcome::Failed, reason));
    assert_eq!(e.state().tasks()[&task].status(), TaskStatus::Completed);
    assert!(e.state().holds().is_empty(), "nothing is held");
    Ok(())
}
