# ADR-002: The operator signs a program digest by a v1 decision, and Cedar requires it

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

ADR-0147 says a task the operator did not write or sign waits for the operator, and hands this pack the job of applying that in Cedar to "a signed contract" (`docs/adr/0147-the-hyalos-outsider-rule.md:61`). No code signs a contract: it is canonical bytes, and its task identity covers every input record, data included (context.md §2.2, `task_v5`). A recurring job runs over fresh data every time, and ADR-0147 says who wrote the data does not gate the task. v1 already has operator-signed decision events whose signatures the log check verifies (context.md §2.2, `approvals.rs` `DECISIONS`), and Cedar admission by an `Engine` method (`release_issue_by_policy`).

## Options

1. **Sign the whole task identity.** Rejected: it covers the data records, so every fresh fetch would need a new signature, and ADR-0147 says data does not gate the task.
2. **Cedar over facts from the contract, with no signature.** Rejected: an operator policy that permits everything would then run any outsider's program, which ADR-0147 forbids.
3. **A detached signature file beside the task.** Rejected: a second signing scheme outside the log, which parent ADR-003 forbids as a second admission path.
4. **A v1 operator decision naming the program digest, required by a new Cedar baseline rule; the operator's policy governs effect kinds.** Chosen.

## Decision

A **program** is the guest, the contract (input record 0) and the contract's `code` records (`hyalos-os/RECORD.md:22`); its **digest** covers those bytes and no data record. The operator signs a program by a `hyalos` decision command, an operator-signed decision event naming the digest, listed in `tools_cmd::DECISIONS` with no MCP twin. It stands until a later operator decision revokes it. A new Cedar action for running a program carries, as context, whether such a decision stands; a new baseline rule forbids it otherwise, so no operator policy can remove it. The operator's policy decides the contract's effect kinds. A program with no standing decision is held for the operator.

## Consequences

- Adds one Cedar action (the closed `Action` set and its schema test change, and `permissions_for` gains an arm), one baseline rule, and one decision event, which bumps `SCHEMA_VERSION` and joins `approvals.rs` `DECISIONS`.
- The program digest is new to hyalOS; design states its exact bytes so an operator and a verifier compute the same one.
- A fresh fetch needs no new signature, but each run still needs the customer's authorisation of its exact task identity (ADR-005).
