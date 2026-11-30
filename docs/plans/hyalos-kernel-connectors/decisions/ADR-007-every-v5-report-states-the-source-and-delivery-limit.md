# ADR-007: Every version 5 audit report states the source and delivery limit

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

A record proves how a task handled its inputs, not that its source served them, and not that its effect was delivered. A record cannot tell connector-fed inputs from hand-framed ones. The version 5 golden reports and the verifier's pinned text are compared byte for byte (`hyalos-os/verify/tests/cli.rs`).

## Options

1. **Only when the record marks its inputs as fetched.** Rejected: it needs a new record field, and an unmarked hand-framed run has the same limit.
2. **Only in the second job's committed report, outside `audit`.** Rejected: every auditor of every version 5 record needs to read it.
3. **One line in every version 5 report; golden version 5 reports and the pinned text updated.** Chosen.

## Decision

Every version 5 audit report carries one line stating that the record does not show that its inputs came from their source, or that its effect was delivered. Reports for versions 1 to 4 do not change (prd S-07).

## Consequences

A verifier built before this change prints reports without the line; publishing a new verifier release is the operator's decision (CLAUDE.md, Two principals).
