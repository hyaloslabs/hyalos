# ADR-006: One waiting or running agent-started task per task identity

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** author (spec); accepted by the developer at the acceptance checkpoint (GT2)

## Context

The notary binds an authorisation to a task identity, not to a v1 task. Two waiting v1 tasks with
one identity would leave it unclear which one an identifier is for, and would let a second start
take an authorisation the customer gave for the first.

## Options

1. **Allow duplicates, the first waiting task takes the identifier.** Rejected: an agent could race
   another run for the customer's attempts.
2. **Refuse a second start while one task with that identity waits or runs.** Chosen.

## Decision

A start whose fetched task identity matches a waiting or running agent-started task is refused with
a reason code, and nothing waits. Once that task has ended, the same inputs may be started again.

## Consequences

- The check is made after the fetch, since the identity is known only then.
