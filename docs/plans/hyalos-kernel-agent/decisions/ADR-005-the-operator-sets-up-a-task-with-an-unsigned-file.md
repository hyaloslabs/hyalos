# ADR-005: The operator sets up an agent-startable task with an unsigned file

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** author (spec); accepted by the developer at the acceptance checkpoint (GT10)

## Context

The agent names "a task the operator set up". What it may start must be the operator's choice, and
nothing records that choice today: `<config>/hyalos-os/settings` holds the install directory and
the notary's keys (`core/hyalos/src/os_settings.rs:47-50`).

## Options

1. **A signed decision event per task.** Rejected: setting up a task decides nothing that runs;
   the program's signature (`os sign`) and the customer's authorisation still gate every run, and a
   new decision event costs schema and core lines.
2. **A file per task under `<config>/hyalos-os`, checked like `bindings`.** Chosen.

## Decision

A task an agent may start is a file the operator writes under `<config>/hyalos-os`, naming its
guest and the task's files, checked by `fstat` like `bindings` (owned by the operator, mode 600 or
400, no symbolic link). It is not signed. For this pack the only task is advisories.

## Consequences

- A setting-up mistake can at most let an agent trigger a fetch from OSV; nothing runs before the
  operator signs.
- The file's form is fixed in design.md and the operations page.
