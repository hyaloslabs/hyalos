//! S-07.5.e2 of `docs/plans/hyalos-kernel-engine`, as ADR-0152 settles it: the notary refuses a run
//! on inputs one byte different from those the customer authorised before it serves any session,
//! because the intent link the operator sends names another task. Nothing is spent, the run ends
//! refused and no record is written. The audit's own refusal of a record whose ticket names another
//! task stays shown by `record_s_05_3_e1_…` and `record_s_05_7_e2_…`.
//!
//! It uses `forgery_tests.rs`'s world: a real test notary, the stand-in provider and the stand-in
//! log, with every key made up in a directory of the test's own.

use super::*;
use crate::live::{Attest, Live};

#[test]
fn engine_s_07_5_e2_a_run_on_inputs_one_byte_different_is_refused_before_it_is_served() {
    let _one = crate::live_tests::locked();
    // The customer authorised the task of this guest over the contract and the input.
    let mut world = v5_world("s-07-5-e2");
    let authorised = world.declared_task();
    // The run is given an input one byte different: "one input" becomes "one inpuT".
    let last = world.input.len() - 1;
    world.input[last] ^= 0x20;
    assert_eq!(world.input, b"one inpuT");
    assert_ne!(world.declared_task(), authorised);
    let notary = world.rig.root.join("notary-v5");
    let spent = fs::read_to_string(notary.join("sequences")).unwrap();
    // The run through the monitor's own path: its intent link, the guest, its result link.
    let record = world.record();
    let attest = Attest {
        tool: built("attest").display().to_string(),
        dir: format!("{record}.attest"),
        settings: world.settings.clone(),
    };
    let contract = hyalos_audit::Contract::parse(world.contract.as_ref().unwrap());
    let live = Live::new(Some(attest), contract, None);
    let key = public_der(&fs::read_to_string(world.rig.path("operator.pub")).unwrap()).unwrap();
    let ledger = world.rig.root.join("ledger");
    let mut append = |link: Value| {
        let hash = world.rig.push(&world.log, &world.ledger_key, link);
        let logged = (0..)
            .take_while(|seq| ledger.join(format!("{seq:05}.json")).exists())
            .count();
        Ok((logged - 1, world.link_of(&hash)))
    };
    let (outcome, _) = crate::declared_run_as(
        5,
        &mut append,
        &Backend::Process,
        &world.guest,
        world.inputs(),
        Mode::Live(live),
        &random_salt(),
        &record,
        &sha(&key),
        &|_| Some(0),
    )
    .unwrap();
    // The first call is refused at the link's first line: the run ends refused, with no record.
    assert_eq!(outcome.unwrap_err(), crate::Reason::NoAuthorisation);
    let result: Value =
        serde_json::from_slice(&fs::read(ledger.join("00001.json")).unwrap()).unwrap();
    assert_eq!(result["outcome"], "refused:NoAuthorisation");
    assert!(!Path::new(&record).exists(), "a record was written");
    assert!(
        !Path::new(&format!("{record}.attest/000.presentation")).exists(),
        "a session was served"
    );
    // The notary said why, and spent nothing: no ticket and no sequence number. It writes the
    // session's line once the link has closed, so it is waited for.
    let waited = std::time::Instant::now();
    while !fs::read_to_string(notary.join("sessions.log"))
        .unwrap_or_default()
        .lines()
        .any(|line| line.ends_with("refused task"))
    {
        assert!(
            waited.elapsed() < std::time::Duration::from_secs(30),
            "the notary logged no `task` refusal"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let sessions = fs::read_to_string(notary.join("sessions.log")).unwrap();
    assert_eq!(sessions.lines().count(), 1, "{sessions}");
    assert_eq!(fs::read_to_string(notary.join("sequences")).unwrap(), spent);
    // The authorised input's run is served by the same notary.
    world.input[last] ^= 0x20;
    let intent = world.declare();
    fs::create_dir_all(format!("{record}.attest")).unwrap();
    let said = world.ask(&world.presentation(0), &intent, 0, QUESTIONS[0], None);
    assert_eq!(said["sequence"], 0);
}
