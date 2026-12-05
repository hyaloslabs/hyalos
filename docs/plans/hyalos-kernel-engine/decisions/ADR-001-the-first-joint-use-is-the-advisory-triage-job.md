# ADR-001: The first joint use is the advisory-triage job, started from the hyalos CLI

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

Parent ADR-003 names v1's reader step as the candidate first joint use, and says the engine work confirms or replaces it. The reader runs inside the broker as one plain-TLS model call (context.md §2.7, `core/broker/src/reader.rs`). `fix_issue`'s `triage` returns four values over five, three and two choices, where the hyalOS triage contract asks one four-way question, and no hyalOS source connector reads a GitHub issue (context.md §2.7). The workflow runner accepts only workflows that end in one actor (context.md §2.1, `Runnable::new`). The connectors pack's advisory-triage job already has its contract, script, source connector, effect tool and a live record that replays and audits (`hyalos-os/tasks/advisories/`). The trusted core has 1,406 lines left.

## Options

1. **The reader step, inside `fix_issue`.** Rejected: it needs a GitHub-issue source connector and a contract equal to the reader's outputs (hyalOS lines, 859 left), it makes every coding run need KVM and a notary, and it turns a broker call into a second credential path for the same job.
2. **The issue-triage task over the fixture.** Rejected: its inputs are a committed fixture, so it proves no source connector, and it posts to GitHub with the ambient effect the connectors pack replaced.
3. **The advisory-triage job, as a v1 task of one hyalOS step, started by `hyalos` commands only.** Chosen.

## Decision

The first joint use is the OSV advisory-triage job (`hyalos-os/tasks/advisories/`), run by the engine as a v1 task whose one step is a hyalOS step, started by `hyalos` CLI commands. `fix_issue` is unchanged and needs no hyalOS part. Starting a hyalOS task has no MCP tool. Moving the reader step onto hyalOS is a follow-up issue, not this pack.

## Consequences

- The run loop must accept a v1 task that is one hyalOS step and no actor; design decides whether that is a workflow shape or its own command path.
- The MCP part budget (931 of 1,000) is untouched.
- Parent ADR-003's candidate is replaced as the first joint use; the parent's Retro should say so.
