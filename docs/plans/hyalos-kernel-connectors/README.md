# hyalOS: connectors outside the kernel

| | |
|---|---|
| **Status** | done |
| **Type** | Feature |
| **Size** | L — 7–12 slices |
| **Modifiers** | security, integration, data, public-api |
| **Issues** | #560–#570 (Slices 1–11) · epic #571 |
| **Owner** | retroboot |
| **Opened** | 2026-11-30 |

## Brief

This is a child pack of [`../hyalos-kernel/README.md`](../hyalos-kernel/README.md), planned from its brief in [`../hyalos-kernel/pack-briefs.md`](../hyalos-kernel/pack-briefs.md) (`hyalos-kernel-connectors`). Every earlier child is `done`, the capsule contract included.

**Problem.** A hyalOS task can reach only one real system, and not the way the parent promises. Its `read` call copies records from an inputs file the operator framed by hand before the run (`hyalos-os/monitor/src/inputs.rs`, `hyalos-os/ABI.md` `hyalos.abi/2`). Its one effect, kind `0`, posts a GitHub issue comment by running `gh` under whatever login the operator's machine holds (`hyalos-os/monitor/src/live.rs`, `Live::notify`). That holder process is unconfined (ADR-0132). Nothing is scoped to the task, nothing names the credential, and the audit, the SDK generator and the contract each know exactly one effect kind (`hyalos-os/audit/src/contract.rs` `KINDS`, `hyalos-os/generate/generate.py` `KINDS`). The parent lists a second, non-GitHub job as untested (`../hyalos-kernel/coverage.md`, "A second, non-GitHub job").

**Outcome.** A task reaches real sources and channels while neither the kernel nor the monitor ever holds a credential:

```text
connect (before the run)     run                         effect
source connector tool        kernel + monitor            effect connector tool
its source credential        no credential               the one credential its kind needs
fixed query, no model        typed answers               operator-bound destination, fixed template
writes the framed inputs     records everything          the record holds the body
```

A second, non-GitHub job proves it end to end on KVM with a real model, a real notary and a real channel, and its record replays and audits like the triage task's.

**Scope.** In:

- **Connector tools.** Each source and each effect kind is a small program of its own in `hyalos-os/`, which reads its one credential from a file descriptor the caller hands it, never from its environment or argument list. An effect tool makes one fixed-shape request; the source connector makes one batch query and then one fetch per distinct advisory id. The monitor starts the effect tool; it never reads the credential itself.
- **Operator bindings.** The operator binds each effect kind to a destination and a credential. A contract names only a kind, never a destination, so a task cannot redirect an effect. A run whose contract grants a kind with no binding is refused before the guest loads.
- **Kind `0` moves to the same form.** The GitHub comment stops using the operator's ambient `gh` login and receives a token through the same handoff.
- **A new effect kind:** one message to a chat webhook, in a fixed template the task cannot break out of. The audit, the record's reading of effects, the generator and the SDK learn it.
- **A source connector** that runs before the run with no model and writes the framed inputs: OSV advisories for a declared package list.
- **The outsider rule for hyalOS**, as an ADR: it governs who wrote the task, not who wrote its inputs, and what this pack enforces of it.
- **The second job:** dependency-advisory triage. Read the OSV advisories for a declared package list, ask closed questions about each, and post one summary to a chat webhook. Its contract, script, generated SDK, a committed live record on KVM, and its audit report.

Out: a connector catalogue (the parent's Ruled out entry "Competing on connectors"); v1's credential store and the engine-side handoff, Cedar admission of a contract, and minting per-task GitHub tokens (the `hyalos-kernel-engine` pack, parent ADR-003); more than one effect per run; private task data (Parked in `../hyalos-kernel/coverage.md`); attested source reads (Open questions).

## Ruled out

- **A support mailbox as the second job.** The capsules design used it to check the contract's field list (`../hyalos-kernel-capsules/design.md`, "What a second job would need"). As a real job it needs IMAP or mail OAuth access, which reads the whole mailbox and can send as the user, so the narrowest credential is still very broad. It also puts third parties' personal mail into a record that every verifier replays, which reopens the parked privacy item at once. Sorting a mailbox for real also wants one effect per message, not one summary.
- **Connectors inside v1's broker or plugin runtime.** The effect must be performed by the mechanism that records it, so replay can refuse a different body; the parent's key insight is that the enforcer and the record are the same mechanism. An effect performed by the broker would sit outside the record.
- **The monitor holding the credential itself.** The parent's Key insights say the monitor "holds the credential and performs the effect", and parent ADR-003 says the monitor "receives only the one credential that task needs". This pack narrows that: the monitor receives the credential only to pass it on to the one effect tool, never reads it, and today it already keeps the model credential out of its own memory by leaving it to the `attest` tool. The monitor is the trusted part, so the less it holds, the less a flaw in it exposes.
- **A credential in the environment or the argument list.** Parent ADR-003 forbids the environment. An argument list is readable by other processes through `/proc`. A webhook URL is itself the credential, so it may appear in neither.
- **A contract field naming the destination.** It would let the task's author choose where an effect goes. The capsules design already found that a new kind needs no new field (`../hyalos-kernel-capsules/design.md`), and the destination belongs to the operator.
- **Gating a run on who wrote its input text, as ADR-0103 does for v1.** In v1 the actor is a general agent, so a stranger's issue text can steer it. In hyalOS, input text reaches only closed answers (capsules ADR-004) and the body of one templated effect, and the audit report already states the hostile-input limit (Python ADR-008). A public advisory feed has no "writers of this repository" anyway.
- **Building the credential store and handoff from v1 here.** Parent ADR-003 gives it to `hyalos-kernel-engine`. This pack builds only the monitor's receiving end, which the engine pack then feeds.
- **A looser authorisation for recurring inputs.** Each run's freshly fetched inputs are authorised before that run, as capsules ADR-001 requires. A recurring job means the customer's own tooling authorises each run; the re-roll defence is unchanged.

## Key insights

- **Sealed `read` turns "connect" into a step before the run.** Inputs are fixed and covered by the task identity before the guest loads, so a source connector runs first, alone, with no model and no guest. During the run the monitor holds at most one connector credential, the one for the granted effect. That is what "one credential per task" means here.
- **The customer's authorisation already covers the inputs.** Capsules ADR-001 has the customer authorise the exact task, inputs included, so the customer sees what was fetched before the run. The record proves how the task handled those inputs. It does not prove that the source served them. That limit belongs in the audit report until attested source reads exist.
- **A chat webhook is the narrowest real credential.** Its URL reaches one channel and nothing else, unlike a mailbox password or a broad API token. That makes it the right first non-GitHub effect.
- **The destination is the operator's, and the kind is the task's.** Splitting them is what stops a task from redirecting an effect, and it keeps the contract's form unchanged, so this pack adds no new permission language (parent ADR-003, "Two permission languages").
- **A new effect kind reaches further than the monitor.** The audit's `KINDS`, the record's effects, the verifier, the generator's `KINDS` and the SDK all name kinds. Whether the meaning of a kind belongs in a new `hyalos.abi` section or outside the pinned ABI text is a decision for spec.
- **Budget.** hyalOS is at 10,448 of 12,000 lines (`cargo xtask lines`, 2026-11-30). An HTTPS client and two or three tools must fit in about 1,550 lines, or the pack needs a new ADR against ADR-0133.
- **Past packs' lessons apply directly.** Probe the real channel and source with each wire shape before a slice spends live calls on them (capsules Retro). Run the largest input once before fixing `accepts` (capsules and guest-utf8 Retros). Cite a symbol beside every line number (capsules Retro). Plan developer-only live steps as their own short slice (capsules Retro). A security pack needs its own adversarial read before slicing (notary Retro).

## Route

Confirmed on 2026-11-30 by the Facilitator for the developer, who delegated planning checkpoints.

- **Feature:** it adds connectors, a new effect kind and a second job to an existing hyalOS, without replacing what is there.
- **L — 7–12 slices:** the credential handoff, the move of kind `0`, the new kind through audit, record and generator, a webhook tool, a source tool, operator bindings, the outsider ADR, and the live second job with its evidence.
- **security, integration, data, public-api:** it handles credentials and a new trust boundary; it calls outside services (a chat webhook, OSV, GitHub); a new effect kind changes what a record holds; and the contract's kinds and the generated SDK are interfaces task authors and verifiers depend on.

## Read order

1. This file, including **How to execute this pack** below
2. [`prd.md`](prd.md): problem, goals, non-goals, stories and acceptance criteria
3. [`context.md`](context.md): what exists today, with file citations, conventions and glossary
4. [`decisions/`](decisions/): the decisions and the options rejected
5. [`design.md`](design.md): architecture, contracts and modifier sections
6. [`plan.md`](plan.md): the slices, their order and acceptance criteria per slice
7. `progress/`: one file per slice once execution starts
8. [`cold-read.md`](cold-read.md): results of the cold-read review of this pack

Fences in this pack: `mermaid` holds a diagram, `text` a layout or table, and `bash` holds shell commands only under a Verify heading or in `context.md` §4, which records how verification runs. None holds code.

## How to execute this pack

These rules are the same in every pack. They live here so an executor needs nothing but this
folder and the repository.

1. **Work one slice at a time.** A slice is one issue and one PR. Its issue body carries a line
   `Plan: docs/plans/hyalos-kernel-connectors · Slice: N`.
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

- **The second job's exact questions.** Answered by spec on 2026-11-30: one `choice` per data record, that is per (entry, advisory) pair (ADR-012) (`patch-now`, `patch-this-week`, `track`), and a summary of counts and `patch-now` ids (prd S-09.1).
- **Which chat webhook.** Answered by spec on 2026-11-30: Discord, with `wait=true` so the receipt is the message id, the body in a code block and every mention turned off (prd S-04). Slack was dropped because its webhook replies only `ok`.
- **Where a kind's meaning lives.** Answered by spec on 2026-11-30: in a new `hyalos-os/EFFECTS.md`, outside every pinned section; `hyalos.abi/2` and its digest do not change (prd S-05.6).
- **An HTTPS client in hyalOS.** Answered by spec on 2026-11-30: `ureq` 2 is already a covered dependency of the monitor and the audit, so the tools reuse it and the question is line cost only (prd Non-functional requirements).
- **Attested source reads.** A notary attestation of the OSV fetch would let a verifier check that the inputs really came from the source. TLSNotary is built around the model call's request shape (notary ADR-010) and costs about 1.9 s and 650 MB a call. Not in this pack unless spec finds it cheap.
- **What an effect's delivery proves.** Nothing attests delivery, or that it was the only message. Answered by spec on 2026-11-30 as a stated limit: every version 5 audit report says so in one line (prd S-07.1).
- **Developer-only live steps.** The webhook and token probes and the live second-job run need the developer on `bot1`; prd S-10.1 and S-10.4 make them developer slices of their own.

## Retro

_Written by the final slice. Guidance: compare what the cold read predicted with what really
diverged, using the deviations in every progress file._

| Cold read predicted | What diverged | Slice | Lesson for the next pack |
|---|---|---|---|
| Line citations, now with a symbol beside each (dQ16), would let preflight find moved code | Slices 7, 8, 10 and 11 found cited lines moved by the slices before them (`main.rs` arms, `live_tests.rs`, `cli.rs`), none a contract; the symbols made each a one-search fix | 7, 8, 10, 11 | Keep the symbol beside every line number; a line number alone is stale by the third slice that edits the file |
| Success paths that drive `live` past preflight need KVM and run only in CI | Most ran in process (`Backend::Process` with a stand-in tool); one family, `connectors_8_2_…`, reaches `runner::check` and stayed CI-only, skipped by name on the workstation in Slices 8 and 10 | 7, 8, 10 | Say in each slice which tests reach the machine runner, so the local skip list is in the plan, not found by reading code |
| The probes would fix the wire shapes before the tools were written (capsules Retro) | They did: OSV's batch reply carries a `modified` field beside each id, which Slice 4 judged metadata, not "more than ids", and Slice 9's exact shape check accepts | 4, 9 | Probe first, as planned, and write the reply's exact shape into the next slice's contract |
| Nothing; tests that copy the built monitor beside a stand-in tool were not discussed | In a multithreaded test process another test's forked child could still hold the descriptor that wrote the copy, so its start failed with `ETXTBSY`; `connectors_7_6` failed this way twice in CI on #584, and #585, apart from the slices, starts each copy through `output_retrying` | 7, 9 | When a test runs a binary it has just written, retry a start refused as busy, from the first slice that does it |
| The stub `live` run of 10.8 is an executor step | A stub run still writes the operator's chain to the public log and asks for a timestamp, so the executor left it to the developer; on `bot1` it then failed on a fresh `HOME` without `.config/hyalos-spike` (`Ledger::open` makes no such directory) until the script made it | 10, 11 | Mark every step that reaches a public log as the developer's, and give a fresh home the directories the monitor writes into |
| The live second job is the developer's slice of its own (Open questions) | It was; its first attempt stopped at the canary on a rejected provider key, before any authorisation, ticket, link or message was spent, and the second passed every step; the record replays on the process backend and its real links audit offline as their own stand-in log | 11 | Run the canary before authorising, as the setup does; commit a live run's links with their log replies, and its tests need no separate log or KVM |
| Credential searches over every committed file and saved output would find nothing (M3) | They found nothing in Slices 4 and 11 | 4, 11 | Keep searching the whole URL and each of its segments, and print file names only |

What shipped: the effect and source connector tools (`hyalos-os/connect/`: `hyalos-effect-discord`, `hyalos-effect-github`, `hyalos-source-osv`), each effect tool reading its one credential from a file descriptor and the OSV connector needing none; operator bindings, with kind `0` moved onto the same handoff; effect kind `1`, a Discord message in a fixed template, through the audit, the record, the generator and the SDK (`hyalos-os/EFFECTS.md`); the source and delivery limit on every version 5 report; the hyalOS outsider rule (ADR-0147); the dependency-advisory triage task; and its live record on KVM in `hyalos-os/evidence/advisories/`, which replays and audits. hyalOS stays at 11,141 of 12,000 lines.

To carry forward: attested source reads remain open, so a record still does not show that its inputs came from their source; kind `0`'s real tool has not posted to the real GitHub; the probe scripts were not run again after Slice 7; and the engine-side credential store and handoff belong to `hyalos-kernel-engine`.
