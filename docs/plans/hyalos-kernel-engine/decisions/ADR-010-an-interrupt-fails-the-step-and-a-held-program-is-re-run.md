# ADR-010: An interrupt ends a hyalOS step failed, and a held program is run again after signing

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec design checkpoint

## Context

The prd asked that an operator hold stop a running step and end it `held` (prd S-01.4, before revision). v1 has no command that holds a running task: holds come only from gates (`core/hyalos/src/run_cmd/actor.rs:354`), and an interrupt ends a v1 job `failed` with `run.interrupted` (`core/hyalos/src/interrupt.rs:19-26`). An unsigned program is held through a gate (prd S-02.2), and a new `Gate` variant would touch the engine–broker wire type (`core/types/src/wire.rs:521`).

## Options

1. **Treat an interrupt as the operator's hold.** Rejected: it gives one signal two meanings across v1 and hyalOS jobs.
2. **A new operator hold command.** Rejected: a new decision event and more core lines for no case the joint use needs.
3. **Resume a held task when `hyalos os sign` names its program.** Rejected: resume logic in the trusted core; a re-run costs one command.
4. **A new `Gate::Program`.** Rejected: a wire-version bump for a label.
5. **An interrupt ends the step `failed` with `run.interrupted`, as every v1 job; an unsigned program is held through `Gate::Manifest` with the program digest as its inputs, stays held until `hyalos cancel`, and the operator runs `hyalos os run` again after signing.** Chosen.

## Decision

As option 5. prd S-01.4, S-01.4.e1 and S-01.9 are revised to match, at the design checkpoint on 2026-12-04.

## Consequences

- `held` on a hyalOS job means only "unsigned program".
- No wire change, and no new gate.
