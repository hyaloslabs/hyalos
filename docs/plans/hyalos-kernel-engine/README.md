# hyalOS: the v1 engine runs hyalOS tasks

| | |
|---|---|
| **Status** | done |
| **Type** | Feature |
| **Size** | L — 10 slices |
| **Modifiers** | security, integration, data, public-api |
| **Issues** | #588–#597 (Slices 1–10) · epic #598 |
| **Owner** | retroboot |
| **Opened** | 2026-12-04 |

## Brief

This is the last child pack of [`../hyalos-kernel/README.md`](../hyalos-kernel/README.md), planned from its brief in [`../hyalos-kernel/pack-briefs.md`](../hyalos-kernel/pack-briefs.md) (`hyalos-kernel-engine`). Every earlier child is `done`: notary, record, canary, verifier, core, the Python guest spike, capsules and connectors. Discovery was skipped because the parent's brief and its ADR-003 already state the problem, the outcome and the scope; the Facilitator took that choice for the developer, who delegated planning checkpoints.

**Problem.** hyalOS and v1 are still two products. A hyalOS task runs only when the operator starts the monitor by hand from `hyalos-os/`, with the inputs file, the contract and each credential passed to it by the operator. The v1 engine does not know the run happened: no event in the signed log names it, Cedar policy and the operator's approval rule never admit its contract, and the credentials it uses do not come from v1's store. That leaves the four duplications parent ADR-003 names, two permission languages, two credential holders, two unlinked accounts of one run and two admission paths, and the connectors pack built only the monitor's receiving end of the credential handoff (`../hyalos-kernel-connectors/README.md`, Out).

**Outcome.** One control plane, as parent ADR-003 decides:

- The v1 engine admits, starts, tracks and ends a hyalOS task as a distinct kind of step. A small adapter in the engine process starts the monitor as its own process; it does not implement `Substrate`.
- Cedar policy and the operator's approval rule decide whether a signed contract may run. The contract states what the task may do; the manifest does not grow task fields.
- Provider and connector credentials stay in v1's store, and each process the step starts receives only the credential it uses (the monitor forwards each unread), through the handoff the connectors pack built, never through its environment.
- The event log records the run's record hash and outcome, never its task data, and a verifier still never needs the event log.
- A first joint use runs end to end. Parent ADR-003 names v1's reader step as the candidate; this pack confirms or replaces it.

**Scope.** In: the adapter that runs a task as a step, policy admission of a signed contract, the log events that record a program's signature and link a record, credential handoff from v1's store to the monitor, how a credential reaches the TLS prover for attested calls, what happens to the v1 coding workflow, and the first joint use. Out (from the parent brief and ADR-001, ADR-003): moving hyalOS into `core/`; making hyalOS a `Substrate` driver; building and test jobs, which stay on the microVM substrate; a connector catalogue; private task data.

**Constraint.** The trusted core is at 28,594 of 30,000 lines (`cargo xtask lines`, 2026-12-04), 1,406 left. Parent ADR-003 says the adapter counts toward that budget, so this integration must stay small or pay for itself by removing code. hyalOS is at 11,141 of 12,000 lines.

**To settle in this pack** (parent brief and Open questions): whether v1's reader step is the first joint use; how a credential reaches the TLS prover; and where the kernel and monitor code lands relative to core (parent Open questions, "Where the code lands", already narrowed by ADR-001 to its own workspace in this repository).

## Route

Confirmed on 2026-12-04 by the Facilitator for the developer, who delegated planning checkpoints.

- **Feature:** it joins the existing v1 engine and the existing hyalOS with a new kind of step, without replacing either.
- **L — 7–12 slices:** the step adapter, Cedar admission of a contract, a log event that links a record (a schema bump), credential handoff from v1's store to the monitor, a credential reaching the TLS prover, the coding workflow's place, staying within the core-line cap, and a live first joint use.
- **security, integration, data, public-api:** it moves credentials across a trust boundary and adds an admission path; it starts the monitor, the notary and a model provider as outside parts; it adds an event to the signed log and may change what the state keeps; and the event, the CLI and any MCP command are interfaces operators and verifiers depend on.

## Read order

1. This file, including **How to execute this pack** below
2. [`prd.md`](prd.md): problem, goals, non-goals, stories and acceptance criteria
3. [`context.md`](context.md): what exists today, with file citations, conventions and glossary
4. [`decisions/`](decisions/): the decisions and the options rejected
5. [`design.md`](design.md): architecture, contracts and modifier sections
6. [`plan.md`](plan.md): the slices, their order and acceptance criteria per slice
7. `progress/`: one file per slice once execution starts
8. [`cold-read.md`](cold-read.md): results of the cold-read review of this pack

## How to execute this pack

These rules are the same in every pack. They live here so an executor needs nothing but this
folder and the repository.

1. **Work one slice at a time.** A slice is one issue and one PR. Its issue body carries a line
   `Plan: docs/plans/hyalos-kernel-engine · Slice: N`.
2. **Preflight before editing.** Confirm that every path and symbol `context.md` cites, and that
   your slice touches, still exists as described. Record anything that differs in your slice's
   progress file as a deviation. If the difference touches your slice's **Contracts**, stop.
3. **Mandatory beats guide.** In `plan.md`, every slice's **Outcome**, **Acceptance**,
   **Contracts**, **Stop conditions** and **Verify** are mandatory. **Pattern to follow**,
   **Suggested path** and **Files** are guidance. You may leave the suggested path if every
   mandatory item still holds. Record why in your progress file.
4. **Trace acceptance.** Every acceptance criterion ID in your slice (for example `S-04.2`), and
   every example row under it in the PRD's **Rules and examples** (for example `S-04.3.e1`), must be
   shown to hold. Use a test that names the ID or, where the repo has no test runner, a verification
   step recorded against the ID in your progress file. Follow the levels in the design's **Test
   strategy**.
5. **Stop conditions are hard stops.** When one triggers, stop, leave the branch intact, write the
   blocking question into your progress file with status `blocked`, and report. Do not work around it.
6. **Do not silently edit the plan.** If the PRD, an ADR, `design.md` or another slice turns out to
   be wrong, record it as a deviation. If it changes a contract, that is a stop.
7. **Write your progress file** at `progress/slice-NN.md` (`NN` is the slice number, zero-padded)
   and commit it in the same PR as the slice. Give it these sections, in order:
   - **Header:** Status (`in-progress`, `blocked` or `done`), Issue, PR, Executor model if known,
     Date.
   - **Preflight:** each citation checked, and whether it holds.
   - **Acceptance:** each criterion ID and example ID, and how it was shown.
   - **Deviations:** a table of plan said / reality / why / contract affected (y/n).
   - **Decisions:** choices the plan left open.
   - **Discoveries:** what the next slice or the retro should know.
   - **Blocked on:** only when blocked; the question and the stop condition that triggered.

   If this README's Status is `published`, change it to `executing` in the same commit.
8. **Close the pack when you finish the last slice.** If every other slice's progress file says
   `done`, add a **Retro** section to this README in the same PR and set **Status** to `done`.

## Open questions

- **The first joint use.** Answered by spec on 2026-12-04: the OSV advisory-triage job, not v1's reader step, which is deferred to a follow-up issue (ADR-001).
- **A credential inside the TLS prover.** Answered by spec on 2026-12-04: the model bearer credential and the transport key are files in v1's config directory, opened by the engine and handed to `attest` by descriptor through the monitor, unread (ADR-003, amending parent ADR-003).
- **Line budget.** Answered by spec on 2026-12-04: at most 1,000 counted core lines net (ADR-007); the design estimates about 865.
- **Where the code lands.** Answered by spec on 2026-12-04: the engine side in `core/hyalos` with small additions to types, policy and engine; everything that parses task bytes or reads credential contents stays in `hyalos-os/`; the engine reads no task byte and no credential's contents: it copies the guest and inputs, hashes the record file and parses only its own settings, bindings lines and fact lines (design.md §1).

## Retro

_Written by the final slice. Guidance: compare what the cold read predicted with what really
diverged, using the deviations in every progress file._

| Cold read predicted | What diverged | Slice | Lesson for the next pack |
|---|---|---|---|
| Per-slice trusted-core ceilings would hold as planning figures | Slices 7, 8 and 9 each passed their planning ceiling (29,368, 29,449, 29,521) and stayed within the binding 1,000-line cap of 29,594 | 7, 8, 9 | Say in the plan that the cap binds and the ceilings are guidance, so an executor does not stop on a ceiling |
| S-07.5.e2: the notary refuses inputs one byte different from those authorised | The notary checks only the authorisation, its round and budget; the audit refuses such a record afterwards, when an effect may already have been sent. Restated by the developer on 2026-12-05 (pack ADR-014); the notary check before serving is #611 | 9 | Trace each refusal a criterion promises to the code that makes it, at spec time |
| Slice 10's run would continue the advisories evidence's ledger key | That key lived in a temporary measurement home and was gone; a fresh ledger was made, by the developer's choice | 10 | Keep a run's long-lived keys out of temporary homes, or record where they live with the evidence |
| A test could pass descriptors and environment checks as planned | Stubs and test worlds held descriptors or events of their own (the setup's `policy.approved`, the stub's redirect into its record), each fixed in the test | 6, 9 | Have a stub record from a process the check does not inspect |
| No `cargo` would run on the developer's workstation | Every slice compiled first in CI; clippy's `type_complexity` and a few test assumptions were the only fixes | 1-10 | A slice written without a compiler needs a tight brief on lint idioms and fixture behaviour |
