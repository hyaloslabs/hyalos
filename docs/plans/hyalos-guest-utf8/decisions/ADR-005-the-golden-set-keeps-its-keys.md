# ADR-005: The golden set is regenerated in place and keeps its keys

**Status:** accepted (developer, 2026-11-29)

**Proposed by:** author (spec); accepted for the developer by the Facilitator at the spec ADR checkpoint, the developer having delegated every checkpoint answer but a real security issue on 2026-11-29

## Context

`capsules_make_golden_v5` makes each stand-in key whose file is absent and reads each one present (`hyalos-os/monitor/src/live_tests.rs:1162-1167`). Clearing the directory would mint a new stand-in key set.

## Options

1. **Clear the directory and regenerate.** Rejected: new stand-in keys change `log.pub`, `notary.pub`, `operator.pub` and `provider-root.der` for no reason, and widen the diff a reviewer must read.
2. **Regenerate in place.** Every key file stays; records, salts, attestations, replies and reports are rewritten, with the system clock at regeneration. Chosen.

## Decision

The golden set is regenerated in place, and every key file under `hyalos-os/audit/tests/golden/v5/` is byte-for-byte unchanged.

## Consequences

The golden reports carry a new canary time; the replay and verify tests check the regenerated set as they do today.
