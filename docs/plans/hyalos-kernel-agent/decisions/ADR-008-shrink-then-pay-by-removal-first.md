# ADR-008: Move the start's work into hyalOS, and pay for the rest with a removal slice first

**Status:** accepted (developer, 2026-12-06); amended by ADR-009, which names what pays for the lines

**Proposed by:** developer

## Context

The design adds about 460 lines to `core/` (design.md §1, Line budget). ADR-0154 requires each to
be paid for by a removal elsewhere in `core/`, and sends new work to hyalOS by default.

## Options

1. **Each slice pays for its own lines as it lands.** Rejected: a slice that finds nothing to remove
   stalls mid-pack.
2. **The developer names removals.** Rejected: the developer delegated it.
3. **Move the setup check, fetch and facts into a hyalOS helper, then sweep `core/` for removals
   and remove them in the first slice.** Chosen.

## Decision

A hyalOS helper in the install checks the task setup file, runs the connector and reads the facts;
`core/` only starts it and reads its two digests or its reason code. Before anything is added, the
first slice removes at least as many `core/` lines as the remaining slices add, from candidates a
sweep names.

## Consequences

- The helper is counted in hyalOS's operator-side budget, not the notary's.
- If the sweep finds too little, the pack stops at the first slice (ADR-0154: the work waits).
