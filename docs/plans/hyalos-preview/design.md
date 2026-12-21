# Design

## 1. Architecture

Keep the preview in repository scripts, Linux service templates, fixtures and operator guides. This pack chooses zero edits to `core/`, stricter than the balanced budget in ADR-0154 (`docs/adr/0154-v1s-trusted-core-stays-at-30000-lines.md:25-29`). Reuse the two workspaces, CLI, MCP server, runner, notary and audit path in context.md §§1–4. No new storage in either engine or changes to the coding workflow.

- The operator builds a versioned directory, verifies it, then points the client and engine at that same set. The customer independently obtains matching tools and supervises them on their host (S-02.1, S-03.1, S-03.2, S-04.1, S-04.2).
- Archon and Hermes submit public inputs and follow a v1 task. The agent’s user relays the identifier outside the model. The customer compares the record with the authorised inputs and verifies it. Publish a sanitised account of each attempt (S-01.1, S-01.2, S-05.1, S-05.2, S-07.1, S-07.2, S-08.1).
- An author exercises a second task entirely offline with Python (S-06.1).

## 2. Contracts

### Installation and services

Use context.md §§1–3 for workspace boundaries, install rules, config, backups and customer commands.

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| Local build and check (S-02.1) | Clean checkout at full commit, empty target directories, locked release builds | Staged files and inventory with revision, platform, toolchain, build options, relative paths, modes and SHA-256 | Nonzero with offending check or path for incomplete, extra, unsafe, mixed or test-enabled sets | Fixed build commands, no optional test features, separate targets from tests. Compare against the builder's retained inventory and fixed file list again after copying. Keep checked-in kernel target and flags. Reject inherited overrides. Never regenerate expected hashes from installed files |
| Readiness (S-03.1) | Checked set, Linux x86-64 with usable KVM and required host isolation, customer pins, operator files | Matching CLI on PATH, absolute install path, settings, public ledger key and named advisories setup | Stop before submission on failed prerequisite. Report check and owner only | Check all four settings, ownership and modes, transport enrolment, model pin, binding to test Discord and ordered task files. Initialise only absent ledger. Operator approves program and effect permissions. Keep descriptor handoff |
| Upgrade and return (S-03.2, S-07.2) | Quiescent installation, prior paths and config, externally saved log head, separate key backup and ledger pin | Verified backup, retained installation, checked switch and coding smoke result | Block activation on backup, head, continuity or compatibility failure. Continue isolated recovery tests | Move spike credentials privately and ledger key with chain. Compare public key before use. Keep the current ledger through rollback |
| Customer supervision (S-04.1, S-04.2) | Absolute customer binaries, enrolled operator key, listener, private persistent directory and separate customer credential file | Linux systemd service with restart on failure, oneshot check and 12-hour timer, status and last check exit | A start with a missing signing key, transport key or sequences file exits nonzero and creates nothing; systemd stops after its start limit. A pin mismatch blocks sessions. Unhealthy listener or nonfresh pass blocks readiness | Customer bootstraps once in the foreground and records pins. The unit runs `notary --existing`, so a restart can only reopen the same state. Omit `--stop-on-stdin-close`. Never schedule reset, authorisation or new budget |

Build `hyalos`, `task-kernel`, `hyalos-kernel`, `attest`, `hyalos-source-osv`, `hyalos-task-start`, both `hyalos-effect-discord` and `hyalos-effect-github`, `hyalos-verify`, `notary` and `canary`. Pin the checked-in `spikes/438/guests/micropython.wasm` and advisories packages, contract, SDK and script to that checkout (context.md §2, `docs/operations/hyalos-tasks.md:231-238`). A local checksum checks copying. The customer obtains the verifier separately (`docs/operations/verify-a-hyalos-record.md:5-27`). Protect the notary directory: a start without `--existing` creates missing keys (`hyalos-os/notary/src/bin/notary.rs:1294-1304`).

### Continuity checks for installation and restart

| Case | Slice | Evidence required before activation | Refuse when | Never |
|---|---|---|---|---|
| Spike ledger (hand runs) | 3 | Freeze writes. The operator names the launch directory of the old runs and supplies its `ledger/` apart from the key under `~/.config/hyalos-spike/` (`hyalos-os/monitor/src/main.rs:906-914`, `hyalos-os/monitor/src/ledger.rs:45-48`); correct the migration guide's assumption. Require the operator's independent key pin, an inventory kept outside the install of the whole chain through the last run (ordered file names, count, hashes), and a passing customer verification of the latest prior evidence against those links and the public log (§5). Compare the frozen source and destination to that inventory byte for byte. | Any evidence missing, ambiguous or disagreeing | Bootstrap a new ledger to repair a lost one |
| Used engine ledger (`<config>/hyalos-ledger`) | 3 | The same checks for every chain used before: a complete link inventory kept separately and an independent key pin. Without that evidence, leave the original in place and demonstrate on disposable fixtures. | Missing prior evidence, unexpected links, a changed key, a missing or mismatched link | Append during Slice 3 |
| Initialised, unused engine ledger | 3 | Its original out-of-band pin and an empty inventory kept from initialisation: no links, no runs. No latest audit applies. | A used ledger presented as empty | Infer "unused" from absent files |
| Coding-only v1 | 3 | The log and the coding path alone. A ledger is initialised and pinned only at first hyalOS setup. | Log head or coding check fails | Create a ledger |
| First live run on a migrated ledger | 5 | The original prefix and the next link, confirmed before continuing | Any change to the prefix | Continue past a mismatch |
| Supervised notary start | 4 | The customer bootstraps once in the foreground in a private directory and records the public pins. The unit runs `notary --existing` (ADR-0162, added by Slice 4). | Signing key, transport key or sequences file missing: the notary exits nonzero and writes nothing. A signing key without its sequences is already refused (`hyalos-os/notary/src/bin/notary.rs:176-186`). | Derive expected state from the running service; schedule a reset, an authorisation or new budget |

Exercise each refusal and each valid state on isolated copies. Check host isolation with the installed `task-kernel machine-runner --check` as the operator (`hyalos-os/monitor/tests/release_switches.rs:90-94`). Allow isolated preflight on copies with verified binaries before activation. Slice 3 runs the customer check by hand; only Slice 4 needs the timer. Supervision gives continuity across clean restarts and refuses missing state. It makes no claim of recovery from malicious state loss, which stays the customer's: the notary is the customer's own program (ADR-0153).

### Clients, authoring and proof

Follow context.md §§2–5 for the CLI/tool pairs, wait messages, first identifier, verifier inputs and proof format.

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| Archon wait (S-01.1, S-01.2) | Numeric task id, existing interval and poll limit, status JSON | On each changed status or message print time, task, status and validated reason to stderr. Replace unknown text with a safe diagnostic. Preserve terminal stdout | Completed 0, cancelled 3, unreadable 4, exhausted 5. Give reconnect command on 4/5 | Missing message shows status alone. Accept legacy absence of taskId. A mismatched taskId or recovery target exits 4 without echo. Poll by id only. Display automatic retry for leftover job, customer plus human relay for authorisation and operator action for signature or recovery. Report node reads result |
| Hermes check (S-05.1) | Installed Hermes version, its MCP SDK version and its log, before submission | Version, SDK, tools discovered and verdict | A refused `initialize`, or an `initialize` fallback in the log, means unsupported: record it and demonstrate nothing for that version. Ambiguous evidence stops the demonstration | ADR-0073: stateless 2026-07-28 with `_meta` on every request. Never change server negotiation. Set `protocol: stateless` in the Hermes profile so a rejected `server/discover` is an error, not a fallback. Baseline: Hermes 1.0.3 on 2026-12-20 (#656); repeat on the candidate |
| Client actions (S-05.2) | Fixed advisories start with four public package lines, status and result for returned id | Task id, identity and program, progress, outcome, linked record hash and path on success | Lost reply requires reconciliation before another start. Superseded handoff requires ending the wait and starting afresh | Use these three calls in the driving workflow. MCP still exposes the existing agent tools including pass_authorisation. Check the actual MCP workflow calls. The Hermes profile has no terminal or file tools and leaves `pass_authorisation` off its allowlist. Wait for confirmed cancellation before resubmission after a stop. Agent user passes identifier privately via existing CLI or isolated bash node outside model access. Operator signs, customer authorises |
| Offline example (S-06.1) | Canonical contract, generated SDK, script counting public fixture records | Checked SDK and exactly one expected finish | Reject stale bytes or excess records, per-record bytes, total bytes or result size | The harness takes every limit from `generate.parse` on the contract's bytes, never from a copy of its own; it stubs reads and finish and rejects inference and effects. No Rust or network. A pass shows the script keeps within the contract; it proves nothing about what the monitor enforces live. SDK exposes grants, monitor enforces live limits (`hyalos-os/generate/generate.py:181-196`, `hyalos-os/generate/generate.py:213-218`) |
| Trial and guide (S-07.1, S-08.1) | Dated candidate and environment, client version and path, roles, timings, ids, job outcome, effect receipt, comparisons and audit exit | Ordered attempt rows including failures and unavailable fields with reasons, streak, rollback evidence and README link to guide | Any missing proof or mismatch breaks streak and limits claims | Record cold setup through readiness, launch to all three identifiers and launch to completion separately. M1 below 600 seconds per demonstrated client. M2 requires ten consecutive qualifying runs on one installed candidate in one environment. M3 requires guide replay. Label simulation, shortfalls and pending independent review |

## 3. Domain model

The inventory and evidence describe the Preview outside v1 (S-02.1, S-05.2, S-07.1, S-08.1). A refused start may have no task. A record can exist even for a failed job (context.md §§4–5).

```mermaid
erDiagram
    Preview ||--o{ "v1 task" : demonstrates
    "v1 task" ||--o| job : starts
    job ||--o| Record : produces
    Preview {
        string commit
        string inventory_sha256
    }
```

## 4. State machines

### Preview (S-02.1, S-03.1, S-03.2, S-07.2)

```mermaid
stateDiagram-v2
    [*] --> Staged
    Staged --> Checked: inventory passes
    Checked --> Active: readiness and applicable backup pass
    Active --> Retired: verified switch or rollback
    Retired --> Checked: revalidate retained set
```

Illegal transitions include activation from staged or retired, going back to staged under the same identity after mutation, and retiring the only working installation before restore verification. A change starts a new candidate.

### v1 task (S-01.1, S-01.2, S-05.2, S-07.1)

```mermaid
stateDiagram-v2
    [*] --> Waiting: fetched once
    Waiting --> Waiting: status, recovery, contention or prerequisite change
    Waiting --> Running: signed, identifier kept, ledger acquired and admitted
    Waiting --> Cancelled: human cancellation or stop
    Waiting --> Completed: refused before job
    Running --> Completed: read result
```

These are observed states (context.md §§3, 5, `docs/operations/hyalos-tasks.md:242-253`). No direct start into running, cancellation by poll timeout, running back to waiting, second job or transition out of either terminal state. Running jobs may fail. A reconnect can miss intermediate observations.

### Canary (S-04.1, S-04.2)

```mermaid
stateDiagram-v2
    [*] --> Unready
    Unready --> Fresh: recorded pass
    Fresh --> Fresh: renewed pass
    Fresh --> Unready: expired, future or recorded inconclusive
    Fresh --> Blocked: latch or lost state
    Unready --> Blocked: latch or damaged state
    Blocked --> Unready: customer reset to held
```

No automatic exit from blocked, reset to fresh, or admission from unready or blocked. Restart and failed check startup grant no freshness. Read stored status separately from the last check exit. Age must be 0 through 86,400 seconds inclusive (`hyalos-os/attest/src/lib.rs:703-720`, `hyalos-os/notary/src/bin/canary.rs:351-422`).

## 5. Flows

### Prepare and restore (S-02.1, S-03.1, S-03.2, S-04.1, S-04.2, S-07.2)

```mermaid
sequenceDiagram
    Operator->>Builder: Stage and check locked release
    opt Existing install
        Operator->>Engine: Freeze writes and verify pre-change backup against saved head
    end
    Customer->>Services: Enrol once or reopen same state and confirm pins
    Services->>Services: Check manually or by timer when supervised
    Customer-->>Operator: Supply trusted public keys
    Operator->>Engine: Verify setup, ledger continuity and coding smoke
    opt Return after trials
        Operator->>Engine: Archive later history and record new head
        Operator->>Prior: Verify current copy or restore pre-change backup in isolation
        Prior-->>Operator: Confirm compatible head, history gap if any and coding smoke before switch
    end
```

Never truncate history in place or silently discard newer events. Retain the newer binary to read the archive (context.md §§2–3).

### Submit, reconnect and verify (S-01.1, S-01.2, S-05.1, S-05.2, S-07.1, S-08.1)

```mermaid
sequenceDiagram
    Client->>Engine: Select demonstrated path and submit once
    Engine-->>Client: Task id, identity and program
    Operator->>Engine: Sign program if needed
    Customer->>Notary: Authorise exact identity
    Customer-->>User: Private relay
    User->>Engine: Pass once
    Client->>Engine: Follow or reconnect by same id
    Engine->>Notary: Request sessions under existing checks
    Engine-->>Client: Status then result
    Operator->>Customer: Supply evidence, guest, framed inputs and links
    Customer->>Verifier: Check under separate keys and clean environment
    Customer-->>Guide: Record sanitised verdict alongside job and effect
```

Compare the authorised identity and program to the result, hash the record, compare guest bytes, decode every recorded input against the complete ordered framing without trailing bytes and compare the embedded files with the candidate. Require successful job, one test post confirmed by the operator at the destination per PRD S-07, all comparisons and audit 0. Preserve original evidence and require refusal 1 on a separately altered readable copy. Inconclusive exit 2 proves neither success nor refusal (context.md §4, `docs/operations/verify-a-hyalos-record.md:76-80`).

### Author locally (S-06.1)

```mermaid
sequenceDiagram
    Author->>Generator: Generate and check SDK from contract
    Author->>Harness: Validate fixture against contract
    Harness->>Script: Supply SDK with stubbed host
    Script-->>Harness: Finish once with count
    Harness-->>Author: Compare output and calls or report limit
```

## 6. Test strategy

Run applicable repository checks in context.md §4 in separate build directories. A fixture can prove branch selection only. Record actual installed versions and runs for support claims.

Every new test script runs in CI from the slice that adds it, as a step of the lint job (`python3 -I preview/test_*.py`, `python3 -I hyalos-os/notary/systemd/test_units.py`, `python3 -I hyalos-os/tasks/count/test_count.py`). Checks that need KVM, root systemd, a live customer or a paid call run on the project's test host and are recorded against their IDs in the progress file, with every skip named.

| Level | Proves | How | Fixtures and test data |
|---|---|---|---|
| Integration | S-01.1.e1, S-01.1.e2, S-01.1.e3, S-01.2.e1, S-01.2.e2, S-01.2.e3 | Stub CLI, assert both streams, exits and report | Stopped-runner replies, same-status changes, duplicates, missing reason, bad JSON, timeout, cancellation, completed failure |
| Integration | S-02.1.e1, S-02.1.e2, S-03.1.e2, S-03.2.e2 | Exercise staging and readiness refusals before activation | Clean build, missing helper, swapped kernel, test monitor, no KVM, bad mode, failed backup, wrong pin |
| E2E | S-03.1.e1, S-03.2.e1, S-07.2.e1, S-07.2.e2 | Rehearse setup, upgrade and restore with coding checks | Empty host, existing v1 and spike copies, compatible and pre-schema-27 engines |
| E2E | S-04.1.e1, S-04.1.e2, S-04.2.e1, S-04.2.e2 | Logout, interrupt and inspect pins, budget, timer and session admission | Isolated customer state with fresh, stale and latched cases |
| E2E and existing unit test | S-05.1.e1, S-05.1.e2 | Record the installed Hermes check; cite the server's existing refusal of `initialize` | Installed Hermes, `core/hyalos/src/mcp/mod.rs:973` |
| E2E | S-05.2.e1, S-05.2.e2, S-07.1.e1, S-07.1.e3 | Reconnect, test supersession separately, run series and verify | Installed clients, public packages, dedicated destination, altered copy |
| Integration | S-06.1.e1, S-06.1.e2, S-07.1.e2 | Run local harness and score synthetic attempt history | Valid, stale and oversized cases, successful audit with failed job between successes |
| Dry run | S-08.1.e1, S-08.1.e2 | Follow README links and reproduce claims from rows | Completed, simulated and missed-target reports |

## 7. Risks

| # | Risk or assumption | Mitigation |
|---|---|---|
| R1 | Old executable remains on PATH or binaries share a test target | Compare resolved paths and installed hashes to isolated build before use |
| R2 | A healthy process hides stale trust or missing customer state | Compare pins, check budget privately and test fresh status and session refusal |
| R3 | Client logs capture handoff or the installed revision is unclear | Test restrictions with dummy values first. Withhold unsupported paths and use private human relay |
| R4 | Public data exceeds bounds or dependencies fail | Preflight current inputs and services. Keep every failure visible and restart streak |
| R5 | Rollback separates later actions from the restored log | Preserve both heads, later archive, keys and continuous ledger, record the gap |

## 8. Pre-mortem

| # | Failure story | Maps to |
|---|---|---|
| P1 | Only the original host could run the guide because it silently used a private helper | R1 and empty-host rehearsal |
| P2 | The notary restarted with different keys and the operator trusted a green service indicator | R2 |
| P3 | A client upgrade exposed the handoff or invalidated the support claim | R3 |
| P4 | Ten audit passes hid a failed delivery and recovery lost its history | R4, R5 and separate outcome checks in §5 |

## Modifier: integration

Poll every 30 seconds up to 120 times unless overridden by the documented test settings. Timeout ends observation only. Rediscover the task by id after a lost connection. For a lost start reply, inspect the task list and reconcile locally before submitting again. Preserve the agent job’s 30-minute deadline and the separate unbounded pre-job wait (context §5). No wrapper retries a submission, handoff, authorisation or delivery. Keep native network timeouts. Isolate simulated client transcripts, fake executables, timer fixtures and test destinations from production. Fixtures permit isolated loopback only, with no real credentials. Live dependencies include OSV, model provider, customer notary, public log and Discord. Record outages as failed or inconclusive attempts. Only claim the client path exercised live.

## Modifier: infra

Target one disposable x86-64 Linux KVM installation and a customer-controlled Linux systemd environment. Build from clean, pinned source with release switches only. Never package a test target, state, secrets or service credentials. Install into a new versioned directory. Keep the old paths until the upgrade and restore rehearsals pass. On refusal, leave the active version in place. On a failed rollout stop the new service, restore prior units and compatible binaries with the same persistent customer state and follow §5. If compatibility is unknown, remain stopped. Test rollback on copies only. A pre-schema restore is an isolated demonstration, never permission to fork an active history. Keep v1 coding usable without KVM or notary prerequisites.

## Modifier: security

Keep signing keys, ledger, engine head, provider and agent credentials and customer state under their existing owners. Use the customer’s own notary pin and an independently delivered operator public key. Check the release inventory against a trusted copy before execution. Treat paths, client messages and records as data. No shell evaluation or raw response logs. The human relays the identifier outside the model. Do not infer tool isolation from a prompt. A local CLI runs with user authority. Demonstrate Hermes only over MCP, from a profile with no terminal or file tools and without `pass_authorisation` on its allowlist. No client takes operator or customer decisions. Only owners run credential, payment, service, signing and effect steps with explicit authorisation. No unattended paid trial loop.

## Modifier: observability

Use terminal text and existing service logs. Info reports changed status and safe reason, warning reports timeout, error reports unreadable status, failed check or failed job. Exclude secrets, handoff values, raw inputs and provider replies from diagnostics, model output and evidence summaries. Customer authorisation and ticket output stays in the customer’s private terminal. Keep evidence private by default. Publish only sanitised fields from §2. A single failed service check or missing receipt needs owner attention. Treat a pass older than 86,400 seconds as stale. Record M1–M3 separately, including elapsed setup, submission, job time and available inference counts and cost per run (#411). Ten audits cannot substitute for ten observed successful jobs and deliveries.

## Modifier: public-api

Keep CLI JSON, MCP revision, workflow stdout and exit semantics unchanged. No deprecations. Treat missing statusMessage as normal. Validate stream separation and old response fixtures, the current Archon path, the Hermes check and the v1 coding smoke test. Version preview inventories by source commit and document exact client versions. Repeat compatibility checks before extending support claims.


## Additional verification details

- **Services.** Record LastTriggerUSec on the timer and ExecMainStartTimestamp and ExecMainExitTimestamp for the corresponding oneshot after reboot. In isolated fixtures remove the canary state after listener start and observe refusal with unchanged ticket balance. Remove the signing key, the transport key and the sequences file in turn from a copy and check `notary --existing` exits nonzero with the directory unchanged.
- **Authoring.** Exercise result overflow independently, for example with a one-byte decimal result and nine versus ten small valid records.
- **Trials.** Match the customer-authorised identity across start, result, link evidence and verified task. Confirm program against trusted guest and code files. Reconcile every new test post between private before and after destination checkpoints. Reuse of either task or job id across the series disqualifies a trial even after a reset. Demonstrate altered-copy refusal once separately from the ten original audits.
- **Timing.** Any unmeasured submission or miss prevents a blanket M1 pass. Report phase and client, excluding cold setup and labelled isolation tests.
