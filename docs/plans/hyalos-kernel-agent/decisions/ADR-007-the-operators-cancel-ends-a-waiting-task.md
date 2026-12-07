# ADR-007: The operator's cancel ends a waiting agent-started task

**Status:** accepted (developer, 2026-12-06); amended by ADR-011, which limits the cancel of a task that is not held to agent-started tasks, checked inside each write

**Proposed by:** developer

## Context

ADR-003 gives a waiting agent-started task no job and no hold. Today `task.cancelled` is legal only
for a held task (`core/engine/src/state.rs:778-785`, ADR-0029), so `hyalos cancel` could not end a
waiting task (design.md R4, DR1).

## Options

1. **Open a manifest-gate hold while the task waits on a signature.** Rejected: `hyalos approve`
   would release it without signing anything, and the hold would have to be resolved before the job.
2. **The operator ends it with `hyalos stop`.** Rejected: the operator's end would not be a signed
   decision.
3. **Widen `task.cancelled`'s rule to an open task with no job, decided by a human.** Chosen.

## Decision

`task.cancelled`, by a human through `Engine`'s cancel method, is also legal for an open task with
no job. Its payload does not change. A task with a running job still cannot be cancelled.

## Consequences

- A repository ADR (0155 or later) amends ADR-0029's rule in the slice that builds the wait.
- `spec/Job.tla` and the simulator's invariants are checked against the widened rule in that slice.
