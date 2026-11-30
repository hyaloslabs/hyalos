# ADR-004: The limits stay, and every fill must reach them

**Status:** accepted (developer, 2026-11-29)

**Proposed by:** author (spec); accepted for the developer by the Facilitator at the spec ADR checkpoint, the developer having delegated every checkpoint answer but a real security issue on 2026-11-29

## Context

ADR-0139 set `record_bytes` 720 and `bytes` 144,000 from an all-ASCII search (R_max 960, margin 0.75). ADR-0140's live measurement used 200 records of 720 bytes as the largest accepted input. A non-ASCII input was never measured.

## Options

1. **Re-derive the limits from the lowest fill's R_max**, raising or lowering `record_bytes`. Rejected: a rise would make ADR-0140's measurement of the largest input stale and need a live provider run again; a fall narrows a public contract.
2. **Keep the limits, and require every fill to reach them.** Each of four fills (ASCII; `é`, `一` and `😀` after the `<n>\tsecurity: ` prefix, any remainder padded with `a`) is searched separately; each R_max must give `floor(0.75 × R_max)` at least 720, or the slice stops. Chosen.

## Decision

The triage contract is unchanged. A new repository ADR supersedes ADR-0139 with the whole table and each fill's R_max, and the tests that read ADR-0139's table read it instead. `largest.record` stays the ASCII declared run, re-recorded, and a new `largest-wide.record` from `data/largest-wide.tsv` pins the 4-byte fill's declared run; the 2- and 3-byte fills' declared runs are shown by a test on both backends.

## Consequences

ADR-0140 needs no new run. The margin is zero for ASCII today (0.75 × 960 = 720), so a small fuel rise from unicode `str` is a stop for the developer's decision. The evidence set grows from eight records to nine.
