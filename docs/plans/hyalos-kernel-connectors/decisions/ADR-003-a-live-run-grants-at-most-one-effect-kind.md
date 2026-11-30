# ADR-003: A live run's contract grants at most one effect kind

**Status:** accepted (developer, 2026-11-30); amended by ADR-011, the operator names the expected kind on each run

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

A run performs at most one effect (`MAX_EFFECTS` 1, context §2), but `may_touch` may list several kinds. The pack's rule is that the monitor holds at most one connector credential during a run (README Key insights).

## Options

1. **Bind every granted kind and open only the sent kind's credential at effect time.** Rejected: the task would still choose between destinations at run time, and binding checks would run twice.
2. **Hold every granted kind's credential for the whole run.** Rejected: it breaks the one-credential rule for no job that needs it.
3. **`live` refuses a contract that grants more than one kind, before the guest loads.** Chosen.

## Decision

The `live` command refuses, before the guest loads, a contract whose `may_touch` names more than one kind. Such a contract still parses, so the corpus and the contract's form are unchanged (prd S-01.4, S-02.3).

## Consequences

A task that wants a choice of channel is two tasks. If a real job ever needs two kinds in one run, a new ADR revisits this.
