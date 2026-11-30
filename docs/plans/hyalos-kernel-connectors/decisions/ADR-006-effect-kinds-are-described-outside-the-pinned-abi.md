# ADR-006: Effect kinds are described in `EFFECTS.md`, outside the pinned interface

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

The `hyalos.abi/2` section says "Kind `0` sends one notification", and its digest is pinned: a section is never edited once a backend implements it (context §2, `ABI.md`, `abi_tests.rs`). The call's signature, limits and refusals do not change with a new kind.

## Options

1. **A new `hyalos.abi/3` section.** Rejected: the guest interface does not change, and a new name would make every task and record change version for no new call.
2. **Describe the kind only in an ADR.** Rejected: a verifier author needs one document that lists every kind.
3. **A new `hyalos-os/EFFECTS.md` listing each kind, its body rules, template and receipt.** Chosen.

## Decision

`hyalos-os/EFFECTS.md` describes kinds `0` and `1`. `hyalos.abi/2` and its digest do not change. The contract, the audit's `KINDS` and the generator's kind table name the same kinds, held together by the corpus (prd S-05).

## Consequences

A later kind is a new row in `EFFECTS.md` and in both kind tables, not a new interface.
