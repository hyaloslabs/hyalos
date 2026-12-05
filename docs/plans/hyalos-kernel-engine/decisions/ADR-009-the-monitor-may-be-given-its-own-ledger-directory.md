# ADR-009: The monitor may be given its own ledger directory inside v1's config directory

**Status:** accepted (developer, 2026-12-04); amended by ADR-011, the monitor's one bindings line names its own credential's path, which it never opens

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec design checkpoint

## Context

This amends ADR-003, which says the monitor "is never given a path into v1's config directory". ADR-006 puts the ledger key and ledger in a directory of their own inside v1's config directory, holding no other key. The monitor signs public-log links with that key through `openssl`, which needs a path (`hyalos-os/monitor/src/ledger.rs:36-45`).

## Options

1. **Pass the ledger directory as an open directory descriptor.** Rejected: more hyalOS lines, and `openssl` still needs a path.
2. **Place the ledger directory outside v1's config directory.** Rejected: it splits the operator's keys across two places, against ADR-006.
3. **Give the monitor the path of the ledger directory only.** Chosen.

## Decision

The monitor may be given exactly one path inside v1's config directory: the hyalOS ledger directory (`<config>/hyalos-ledger`), which holds the ledger key and ledger and nothing else. It is never given a path to `<config>/hyalos-os/`, to any credential file, or to any of v1's own keys.

## Consequences

- ADR-003's Status line gains "amended by ADR-009, the monitor may be given the hyalOS ledger directory".
- The ledger directory must hold no other key; `hyalos os ledger init` refuses a non-empty directory.
