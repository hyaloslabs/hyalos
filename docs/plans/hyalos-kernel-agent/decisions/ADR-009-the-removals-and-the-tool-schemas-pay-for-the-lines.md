# ADR-009: The removals and the tool schemas as data pay for the lines

**Status:** accepted (developer, 2026-12-06); amended by ADR-010, which corrects the schema move to about 120 and raises Slice 1's target to about 430

**Proposed by:** developer

## Context

This amends ADR-008, whose sweep was to name about 380 removable `core/` lines. The sweep (at
`5523b6a`) found about 205 lines of real removals: duplicated helpers (`code()` in seven files,
flag-value loops, the token-revoke text in `merge_cmd.rs`, the `Stamps` and open-task check, the
broker's admission blocks, the substrates' `Ending` choice, `submit_checked` wrappers,
`tier_group`), `Engine::reevaluate_hold` with no production caller, and the bare Cedar evaluator
used only by tests. `///` comments are not counted (`crates/xtask/src/main.rs:479-491`), and the
old-log upcasts must stay. A ~1,000-line separate binary was examined and rejected in ADR-0154.

## Options

1. **Also move `doctor` into a separate binary (~125).** Rejected: the command users see changes,
   for room this pack does not need.
2. **Park the pack for the client/daemon split.** Rejected: a redesign of every command's path.
3. **Shrink the feature by dropping the wait.** Rejected: it reverses ADR-003.
4. **The ~205 real removals, and the MCP tool schemas moved to a JSON file loaded with
   `include_str!` (~170).** Chosen: the schemas are data a client reads; the server checks every
   argument itself (`core/hyalos/src/mcp_cmd.rs:412`, `:756`), and `workflow_run.rs:29` already
   loads the fix-issue workflow this way.

## Decision

The first slice makes the real removals and moves the tool schemas to JSON, and its repository
ADR records both, including one in place of ADR-0025's re-evaluation path. Together they pay for
about 375 lines; each later slice keeps the core at or below 29,521 lines.

## Consequences

- The removal of `reevaluate_hold` needs a repository ADR that supersedes that part of ADR-0025,
  and its engine tests are rewritten or removed; `hold.refused` and its replay stay for old logs.
- The bare Cedar evaluator goes only if the errored-`forbid` fail-closed test survives under
  `load_with`; otherwise it stays, and the slice stops for the developer.
- There is almost no margin: a later slice that exceeds its estimate must find its own removal or
  stop.
