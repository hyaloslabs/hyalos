//! Cedar admits a hyalOS program only when the operator signed it (ADR-0149): `admit_program` asks
//! `run_program` for the program and for each effect kind its contract may touch, with `approved`
//! set to whether the operator's decision on the program stands, and writes nothing.

use std::path::{Path, PathBuf};

use hyalos_engine::{Admission, Decider, Engine};
use hyalos_log::{Log, LogKey};
use hyalos_types::{Digest, Event, OperatorKey, Origin, ReasonCode, Resolution, Signed, Timestamp};

type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

const PERMIT_ALL: &str = "permit (principal, action, resource);";

/// The permit an operator writes for hyalOS programs: the program and every effect kind.
const PERMIT_PROGRAMS: &str = r#"permit (principal, action == Action::"run_program", resource);"#;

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

fn forbidden(text: &str) -> Res<Admission> {
    Ok(Admission::Forbidden(code(text)?))
}

fn path(name: &str) -> Res<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("os-admission-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("events.db"))
}

/// An engine whose operator approved `policy`.
fn engine(name: &str, policy: &str) -> Res<(PathBuf, Engine)> {
    let p = path(name)?;
    let mut e = Engine::open(&p, key())?.with_operator(operator());
    e.approve_policy(at(1), policy, Decider::Human, code("policy.approved")?)?;
    Ok((p, e))
}

fn sign(e: &mut Engine, n: u64, program: Digest) -> Res {
    e.decide_program(
        at(n),
        program,
        true,
        Decider::Human,
        code("os.program_signed")?,
    )?;
    Ok(())
}

fn revoke(e: &mut Engine, n: u64, program: Digest) -> Res {
    e.decide_program(
        at(n),
        program,
        false,
        Decider::Human,
        code("os.program_revoked")?,
    )?;
    Ok(())
}

fn rows(p: &Path) -> Res<Vec<(u64, Timestamp, String)>> {
    Ok(Log::open(p, key())?
        .events()?
        .into_iter()
        .map(|e| (e.seq, e.at, e.kind))
        .collect())
}

/// `admit_program`, checked to have written nothing.
fn admit(p: &Path, e: &Engine, program: Digest, may_touch: &[u32]) -> Res<Admission> {
    let before = rows(p)?;
    let state = e.state().clone();
    let admission = e.admit_program(program, may_touch);
    assert_eq!(rows(p)?, before, "admission wrote nothing");
    assert_eq!(e.state(), &state, "admission changed no state");
    Ok(admission)
}

#[test]
fn engine_s_02_1_e1_policy_side_a_signed_program_whose_kind_the_policy_allows_is_admitted() -> Res {
    let (p, mut e) = engine("admitted", PERMIT_PROGRAMS)?;
    sign(&mut e, 2, d(1))?;
    assert_eq!(admit(&p, &e, d(1), &[1])?, Admission::Admitted);
    // A permit for the kind itself, beside one for the program, admits it as well.
    let (p, mut e) = engine(
        "admitted-by-name",
        r#"permit (principal, action == Action::"run_program", resource)
             when { ["program", "effect.1"].contains(resource.name) };"#,
    )?;
    sign(&mut e, 2, d(1))?;
    assert_eq!(admit(&p, &e, d(1), &[1])?, Admission::Admitted);
    // A permit of the routine tier covers it too.
    let (p, mut e) = engine(
        "admitted-by-tier",
        r#"permit (principal, action in Action::"routine", resource);"#,
    )?;
    sign(&mut e, 2, d(1))?;
    assert_eq!(admit(&p, &e, d(1), &[1])?, Admission::Admitted);
    Ok(())
}

#[test]
fn engine_s_02_2_e1_policy_side_a_program_no_one_signed_is_unsigned() -> Res {
    let (p, mut e) = engine("unsigned", PERMIT_PROGRAMS)?;
    let kinds: [&[u32]; 3] = [&[], &[0], &[1]];
    for may_touch in kinds {
        assert_eq!(admit(&p, &e, d(2), may_touch)?, Admission::Unsigned);
    }
    // Another program's signature does not sign this one.
    sign(&mut e, 2, d(3))?;
    assert_eq!(admit(&p, &e, d(2), &[1])?, Admission::Unsigned);
    assert_eq!(admit(&p, &e, d(3), &[1])?, Admission::Admitted);
    Ok(())
}

#[test]
fn engine_s_02_4_e1_a_signed_program_whose_kind_the_policy_forbids_is_forbidden_os_policy_forbids()
-> Res {
    let (p, mut e) = engine(
        "forbidden-kind",
        &format!(
            r#"{PERMIT_ALL}
               forbid (principal, action == Action::"run_program", resource)
                 when {{ resource.name == "effect.1" }};"#
        ),
    )?;
    sign(&mut e, 2, d(4))?;
    let refused = forbidden("os.policy_forbids")?;
    assert_eq!(admit(&p, &e, d(4), &[1])?, refused);
    assert_eq!(admit(&p, &e, d(4), &[0, 1])?, refused);
    assert_eq!(admit(&p, &e, d(4), &[0])?, Admission::Admitted);
    // A kind the policy does not permit is forbidden as one it forbids.
    let (p, mut e) = engine(
        "unpermitted-kind",
        r#"permit (principal, action == Action::"run_program", resource)
             when { resource.name == "program" };"#,
    )?;
    sign(&mut e, 2, d(4))?;
    assert_eq!(admit(&p, &e, d(4), &[1])?, refused);
    Ok(())
}

#[test]
fn engine_s_02_4_e2_an_empty_may_touch_asks_about_no_kind() -> Res {
    // Every kind forbidden: a program that may touch none is asked only about itself.
    let (p, mut e) = engine(
        "no-kind",
        &format!(
            r#"{PERMIT_PROGRAMS}
               forbid (principal, action == Action::"run_program", resource)
                 when {{ resource.name like "effect.*" }};"#
        ),
    )?;
    sign(&mut e, 2, d(5))?;
    assert_eq!(admit(&p, &e, d(5), &[])?, Admission::Admitted);
    assert_eq!(admit(&p, &e, d(5), &[0])?, forbidden("os.policy_forbids")?);
    // With no kind, admission still depends on the signature and on the rest of the policy.
    assert_eq!(admit(&p, &e, d(6), &[])?, Admission::Unsigned);
    let (p, mut e) = engine("no-kind-no-permit", "")?;
    sign(&mut e, 2, d(5))?;
    assert_eq!(admit(&p, &e, d(5), &[])?, forbidden("os.policy_forbids")?);
    Ok(())
}

#[test]
fn engine_s_02_5_e1_engine_side_a_permit_all_policy_still_holds_an_unsigned_or_revoked_program()
-> Res {
    let (p, mut e) = engine("permit-all", PERMIT_ALL)?;
    let kinds: [&[u32]; 4] = [&[], &[0], &[1], &[0, 1]];
    for may_touch in kinds {
        assert_eq!(admit(&p, &e, d(7), may_touch)?, Admission::Unsigned);
    }
    sign(&mut e, 2, d(7))?;
    assert_eq!(admit(&p, &e, d(7), &[1])?, Admission::Admitted);
    // Revoked, it waits for the operator again.
    revoke(&mut e, 3, d(7))?;
    assert_eq!(admit(&p, &e, d(7), &[1])?, Admission::Unsigned);
    Ok(())
}

#[test]
fn engine_s_02_6_e1_policy_side_who_wrote_the_data_records_is_not_asked() -> Res {
    // The request names the program and its kinds only. The job is asked as tainted, as data written
    // by strangers makes it, and that does not stop a signed program the policy permits.
    let (p, mut e) = engine(
        "strangers",
        &format!(
            r#"{PERMIT_PROGRAMS}
               forbid (principal, action == Action::"run_program", resource)
                 unless {{ principal.tainted && !context.writers_only }};"#
        ),
    )?;
    sign(&mut e, 2, d(8))?;
    assert_eq!(admit(&p, &e, d(8), &[0])?, Admission::Admitted);
    // The same program over freshly fetched records is the same digest, and admitted again.
    assert_eq!(admit(&p, &e, d(8), &[0])?, Admission::Admitted);
    Ok(())
}

#[test]
fn engine_3_4_policies_that_do_not_load_forbid_os_policy_unavailable_and_write_nothing() -> Res {
    // The log holds a policy an older schema accepted and this one does not, as an upgrade leaves
    // it: written straight into the log at version 12, before decisions were signed (ADR-0070).
    let p = path("unavailable")?;
    {
        let mut log = Log::open(&p, key())?;
        let stale = Event::PolicyApproved {
            document: "permit (principal, action, resource) when { principal.admin };".into(),
            by: Resolution::Human,
            reason: code("policy.approved")?,
            signed: Signed::Unrecorded,
        };
        log.append(at(1), Origin::Engine, stale.kind(), 12, &stale.encode()?)?;
    }
    let mut e = Engine::open(&p, key())?.with_operator(operator());
    assert!(e.policies().is_err(), "the stale policy does not load");
    sign(&mut e, 2, d(10))?;
    let refused = forbidden("os.policy_unavailable")?;
    let kinds: [&[u32]; 3] = [&[], &[0], &[1]];
    for may_touch in kinds {
        assert_eq!(admit(&p, &e, d(10), may_touch)?, refused);
        // An unsigned program is not admitted either.
        assert_eq!(admit(&p, &e, d(11), may_touch)?, refused);
    }
    Ok(())
}
