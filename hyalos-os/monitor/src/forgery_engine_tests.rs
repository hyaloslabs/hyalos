//! S-07.5.e2 of `docs/plans/hyalos-kernel-engine` (that pack's ADR-014): the notary never sees a
//! run's inputs. A run on inputs one byte different from those the customer authorised is served,
//! every session of it, and the audit refuses its record, because the ticket the notary signed names
//! the authorised task, not the record's. Refusing before serving is a planned hyalOS change.
//!
//! It uses `forgery_tests.rs`'s world: a real test notary, the stand-in provider and the stand-in
//! log, with every key made up in a directory of the test's own.

use super::*;

#[test]
fn engine_s_07_5_e2_audit_side_a_record_served_on_inputs_one_byte_different_is_refused() {
    let _one = crate::live_tests::locked();
    // The customer authorised the task of this guest over the contract and the input.
    let mut world = v5_world("s-07-5-e2");
    let task = |world: &World| {
        crate::task_for(
            world.version,
            world.profile(),
            &crate::sha(&world.guest),
            &world.inputs(),
        )
        .unwrap()
    };
    let authorised = task(&world);
    // The run is given an input one byte different: "one input" becomes "one inpuT".
    let last = world.input.len() - 1;
    world.input[last] ^= 0x20;
    assert_eq!(world.input, b"one inpuT");
    assert_ne!(task(&world), authorised);
    let intent = world.declare();
    let before = now() - 1;
    // The notary serves both questions under the original authorisation: `ask` fails this test if
    // a session is refused.
    let answers = world.honest(&intent, &QUESTIONS[..2]);
    world.close(&intent, answers, before, now() + 1);
    assert_eq!(world.refused(), "the ticket's task is not this record's");
}
