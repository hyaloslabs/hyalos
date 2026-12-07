# ADR-003: An agent-started task waits for the signature and the authorisation before its run

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** author (spec); accepted by the developer at the spec ADR checkpoint

## Context

Today `os run` never waits: an unsigned program ends the job `Held`, and the operator cancels, signs
and runs again; a run without an accepted authorisation fails `os.monitor_failed` (context.md §1).
An agent that started a run would be left with a held job only the operator's `cancel` clears, and
the runner's resume skips a task whose last job is `Held` (`core/hyalos/src/runs.rs:416-420`).

## Options

1. **Keep today's end states.** The agent sees `Held` or `failed`, and someone starts again.
   Rejected: every agent-started task would need an operator `cancel`, and the agent could not
   follow a task to its end.
2. **Hold the job, and resume it on the signature.** Rejected: a held job's resume is skipped today,
   and changing that touches the fix-issue path.
3. **The task waits with no job until both are in place, then its one job runs.** Chosen.

## Decision

An agent-started task has no hyalOS job while it waits. Its status says which it waits on: the
operator's signature of its program, or the customer's authorisation. When both are in place, the
runner starts its one job, as `os run` would, with the 30-minute deadline. The wait has no time
limit; the operator's `cancel` or the agent's stop ends it.

## Consequences

- The wait needs its own resume after a runner stops, from the log alone.
- `os show` shows the task only once its job exists; `hyalos tasks` and the status tool show it
  throughout.
- It adds `core/` lines, which ADR-0154 requires paid for by removal.
