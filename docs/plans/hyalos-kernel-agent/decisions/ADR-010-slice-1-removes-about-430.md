# ADR-010: Slice 1 removes about 430 lines, or stops for the developer

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** author (cold-read); accepted by the developer in cold-read round 1

## Context

This amends ADR-009, which counted about 170 net lines from moving the MCP tool schemas to JSON and
about 375 in all. The cold read found the schema move saves about 120 net, not 170. The schemas
are the `json!` values at `core/hyalos/src/mcp_cmd.rs:261-392`, with `approval_schema`
(`:792-810`) and `learnings_schema` (`:897-937`). Only `Tool`'s `input_schema` and `output_schema`
move (`core/hyalos/src/mcp/mod.rs:73-79`): each tool keeps a `Tool { … }` value in Rust with its
name, title, description, `requires` and `task`, about 54 lines for the six tools. The loader also
needs a fallible path, because `unwrap_used` and `expect_used` are denied for the workspace
(`Cargo.toml:18-19`). With about 202 real removals (ADR-009's about 205, less
`core/engine/src/learnings.rs`'s test-only `fn code`), the supply is about 330, against about 380
that Slices 3 to 5 add. Under ADR-009 a short Slice 1 still merged and the first later slice that
would pass 29,521 stopped, which would leave the feature unfinished after work had been spent on it.

## Options

1. **Slice 1 finds about 50 more lines.** It sweeps `core/` for candidates beyond context.md §2.8,
   and its target becomes at least about 430 removed: about 50 to close the gap to the 380 added,
   and about 50 of margin for estimates that run over. Chosen.
2. **Shrink Slices 3 to 5.** Rejected: it reopens the design that the design checkpoint settled.
3. **Leave the gap and stop at Slice 5.** Rejected: it leaves the feature unfinished, with the run
   and the result unbuilt.

## Decision

Slice 1 removes at least about 430 `core/` lines, taking the trusted core to 29,091 or below
(29,521 less 430), sweeping `core/` beyond context.md §2.8 for the rest. If it cannot reach 430,
it stops and asks the developer before any later slice starts.

## Consequences

- The target is n at or below 29,091 in `cargo xtask lines`, and the progress file records n and
  the lines removed.
- A Slice 1 below its target is a hard stop for the developer, not a merge that defers the stop to
  a later slice; the plan's rule under ADR-009 that a short Slice 1 still merges no longer holds.
- The sweep's extra candidates, each with what happened to it, are recorded in the repository ADR
  Slice 1 writes (0155), beside context.md §2.8's.
- Slices 3 to 5 keep their estimates and the rule that the trusted core stays at or below 29,521.
