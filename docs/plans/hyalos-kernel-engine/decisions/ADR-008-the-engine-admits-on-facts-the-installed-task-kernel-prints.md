# ADR-008: The engine admits a program on facts the installed `task-kernel` prints

**Status:** accepted (developer, 2026-12-04); "the run directory" here means `staging/` before `job.started` (design C3)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec design checkpoint

## Context

Admission (ADR-002) needs the program digest, the contract's `may_touch` kind and its `questions` count. Those come from parsing the framed inputs and the canonical contract, which `hyalos-os/audit` already does (context.md §2.2, `Contract::parse`, `task_v5`). The trusted core has a 1,000-line cap for this pack (ADR-007), and `core/` may not depend on a `hyalos-os/` crate (ADR-001 of the parent). The same parser runs inside the monitor, which already enforces the contract at run time.

## Options

1. **Parse the framed inputs and the contract in `core/hyalos`.** Rejected: about 200 to 300 more core lines against the cap, a second copy of `Contract::parse` that can drift from hyalOS's, and no less trust: a flaw in hyalOS's parser already defeats the monitor that runs the same bytes.
2. **Trust facts printed by the operator's installed `task-kernel task`, strictly parsed, over copies the monitor then runs.** Chosen.

## Decision

The engine runs `<install>/task-kernel task` (design.md C10) on copies of the guest and inputs in the run directory, accepts exactly its five fixed-form lines, and gives the monitor those same copies. Anything else is `os.facts_unreadable`. The install directory is the operator's (ADR-006).

## Consequences

- The hyalOS install is part of the trusted base for admission, as it already is for enforcement; the security page says so.
- The program digest's bytes are specified in `hyalos-os/RECORD.md` so a verifier can recompute them without the engine.
