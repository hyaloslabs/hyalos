# ADR-004: Two new tools; `job_status` and `job_result` read agent-started hyalOS tasks

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** author (spec); accepted by the developer at the spec ADR checkpoint

## Context

The agent needs to start a hyalOS task, hand it the customer's identifier (ADR-001), follow it and
read its result. `core/hyalos/src/mcp` has 69 lines left of its 1,000, and the core 479 of 30,000,
with every added line paid for by removal (ADR-0154). Each tool needs a thin-CLI command (ADR-0075).

## Options

1. **A separate set: start, authorise, status and result for hyalOS.** Rejected: two tools and two
   commands duplicate what `job_status` and `job_result` do, at a line cost the budget cannot carry.
2. **Two new tools, start and authorise, with `job_status` and `job_result` widened.** Chosen.

## Decision

Add two tools with their thin-CLI commands: one starts a set-up hyalOS task by name with its
inputs, and one hands a waiting task the customer's identifier. `job_status`, `job_result`,
`hyalos status` and `hyalos result` read agent-started hyalOS tasks as well as fix-issue tasks; an
operator's `os run` task stays `os show`'s. Names are fixed in design.md.

## Consequences

- The fix-issue answers of `job_status` and `job_result` must not change (prd S-03.5).
- The tool list test and `COMMANDS` grow by two each.
