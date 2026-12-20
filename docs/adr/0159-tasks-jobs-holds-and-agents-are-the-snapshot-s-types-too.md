# ADR-0159: Tasks, jobs, holds and agents are the snapshot's types too

**Status:** Accepted. Supersedes [ADR-0125](0125-the-state-holds-the-snapshot-s-record-types.md)'s rule that tasks, jobs, holds and agents are converted field by field.

## Context

[ADR-0154](0154-v1s-trusted-core-stays-at-30000-lines.md) makes a change to `core/` pay for its lines. Slice 5 of the `hyalos-kernel-agent` pack needs about 140, and at `d2b8d93` the trusted core was 29,508 lines, 13 below the pack's cap of 29,521 ([ADR-0155](0155-removals-and-the-tool-schemas-pay-for-the-agents-lines.md)).

ADR-0125 made eleven plain records of the state the snapshot's own types. It left tasks, jobs, holds and agents, and the cancels, resolutions and revocations within them, as two sets of types with a conversion each way, because they "differ in shape from their images". The differences are small:

- The images' times were `u64` and the state's `Timestamp`, which writes the same JSON.
- An image carries its id, which the state had only as its map key.
- A task's open holds were a list in the image and an ordered set in the state. Both write the same JSON array in id order.
- A job's end was one optional record in the image, and in the state two optional fields that were always set together.
- A cancel, a resolution and a revocation were each the same three fields (`at`, `by`, `reason`), defined six times.

## Decision

**The state holds the image's types for tasks, jobs, holds and agents.** `Task`, `Job`, `Hold` and `Agent` are aliases of `TaskImage`, `JobImage`, `HoldImage` and `AgentImage`, as the eleven records already are. Each carries its id and is keyed by it. Their times are `Timestamp`, and a task's open holds are a `BTreeSet`.

**A cancel, a resolution and a revocation are one type,** `DecisionImage`, under the names they had.

**A job's end is one value.** `Job::ended` is the time, the outcome and the reason together, so a job cannot have one without the others. `Job::outcome` gives the outcome alone.

**The stored form does not change.** Field names, their order and their JSON are as before, so `STATE_VERSION` stays 20 and no pinned byte is edited. `from_image` still refuses an id that appears twice, with the same message, and still checks the rebuilt state against its invariants.

**Two repetitions go with it:** the `hyalos run` commands share one mapping from a run's result to its exit code (`hyalos::exit`), and a typed step ends as failed in one place (`Run::failed`). Exit codes, messages and recorded reasons are unchanged.

## Consequences

- The trusted core is 29,269 lines, 239 fewer. Slice 5 has 252 lines below the pack's cap, which does not change.
- A field added to a task, job, hold or agent changes the stored form with no compile error. The pinned bytes in `core/types/tests/snapshot.rs` catch it: their rows hold a held, a completed and a cancelled task, a running and an ended job with values, an open and a resolved hold, and a live and a revoked agent. A test is weaker than a type error, the trade ADR-0125 made for the other records. `State::to_image` still names every field of `State`.
- `hyalos log audit` no longer tells apart a snapshot whose list of open holds is out of order or repeats an id, since it is read into a set. The engine never writes one, and such a list always led to the same state.
- Code that builds an image by hand writes `Timestamp::from_millis`, and tests that read a job's end name its fields.

Tests: `core/types/tests/snapshot.rs` (`the_current_version_writes_exactly_the_pinned_bytes`, `every_released_version_still_reads`), `core/engine/tests/image_records.rs`, `core/engine/tests/compaction.rs`, `core/engine/tests/audit.rs`.
