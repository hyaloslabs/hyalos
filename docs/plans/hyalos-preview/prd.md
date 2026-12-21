# PRD — A repeatable hyalOS preview

## Problem

The first live demonstration depended on a prepared host, private scripts and one person playing three roles. Disconnecting killed the notary. Archon can show the same status while waiting for permission and while running. Even a failed job produced a record that passed audit. A new user needs to reproduce the run and distinguish these outcomes (context.md §§1–4).

## Users and jobs

- **Developer** drives the advisory task from Archon or Hermes.
- **Operator** maintains the v1 installation and decides which programs may run.
- **Customer** controls the notary, authorisation and verification.
- **Author** writes a bounded task.

**Jobs.**

- Developer — “When progress stops, I want to see who can act and reconnect to the same task so I can retrieve its result.”
- Operator — “When I try the preview, I want a matched install and a way back so I can keep using v1.”
- Customer — “When I allow one task, I want to check what actually ran under my own keys.”
- Author — “When I change a task, I want to test its limits locally without editing Rust.”

## Goals

- G1. Reproduce installation, upgrade and rollback from public instructions on x86-64 Linux KVM.
- G2. Submit from either client, recover a wait and verify the resulting record under the existing division of authority.
- G3. Test a second task with the existing SDK and publish enough evidence to assess the preview.

## Non-goals

No new substrate, daemon architecture, inference protocol, older MCP revision, trust boundary or change to v1 coding. Exclude other platforms under #618, production distribution and independent review. External review remains separate in #63 and #491.

## Success measures

- M1. On a prepared host, each demonstrated client takes under ten minutes from launching the documented submission to receiving the v1 task id, task identity and program digest. Record clean-host setup through readiness separately.
- M2. Ten consecutive installed advisory runs in one documented controlled environment satisfy S-07.1. Keep failed attempts visible and restart the count after a failure.
- M3. A reader can follow the published guide through both client paths, a reconnect, customer verification, rollback and a second task test without private scripts.

## Non-functional requirements

| Quality | Target |
|---|---|
| Performance | M1, with separate elapsed times for setup, submission and completion |
| Reliability | M2 and no second job from reconnecting to a waiting task |
| Security | Zero agent decisions, automated customer resets or sessions admitted with stale canary state |
| Privacy | Only public task inputs and a dedicated test destination. No credentials, passphrases or handoff identifiers in model prompts, logs or published evidence |
| Accessibility | Every wait and recovery action is readable in terminal text without colour |
| Observability | Each trial identifies the candidate, client, task, job if started, result and verification outcome or reason unavailable |
| Compatibility / portability | x86-64 Linux KVM only. Existing v1 coding checks and wait exit codes remain valid (context.md §§1, 2, 4) |
| Maintainability | A second task passes SDK and local behaviour checks with zero Rust changes. Keep core growth at zero per ADR-0154 |

Automated behaviour checks use isolated fixtures with no live calls. Only explicitly opted-in trials may contact services, incur provider costs or deliver test effects. A skipped live check earns no credit.

## Assumptions

| Assumption | How to validate | If false | Probe |
|---|---|---|---|
| A clean Linux KVM host can meet the documented prerequisites and produce the complete release set. | Follow setup in an empty environment and record required host features and any unlisted steps. | Correct prerequisites and rerun cold setup. | Not run. Needs the build and a clean KVM environment. |
| The installed Hermes speaks MCP 2026-07-28. | Record its version, its MCP SDK version, the tools it discovers and the absence of an `initialize` fallback in its log. | Withhold the Hermes demonstration and support claim (ADR-0073). There is no other path. | Held on 2026-12-20: Hermes Agent 1.0.3 with MCP SDK 2.3.0 discovered all 8 tools and ran advisories task 180 against `main` at `03f4ccf` ([#656](https://github.com/hyaloslabs/hyalos/pull/656)). Re-check on the candidate. |
| The public inputs fit the contract and the customer and operator can reach the live dependencies for repeated trials. | Check current input bounds, notary freshness, provider, test destination and public log access before the series. | Record the blocker and withhold the repeatability claim. | Not run against live services. Archived inputs hit all four bounds in context §2, so check each fetch. |

## Story map

| Prepare | Submit | Follow and recover | Verify and restore | Adapt | Share |
|---|---|---|---|---|---|
| S-02, S-03, S-04 | S-05 | S-01 | S-07 | S-06 | S-08 |

## Stories

### S-01 Understand a wait

As a developer, I want to know what changed so I can take the right next step.

- **S-01.1** Given an Archon wait, when the reported reason changes, then show the task, current reason and responsible party or automatic next step even if status stays the same (context.md §§2–3).
- **S-01.2** Given an interrupted wait, when I reconnect by task id, then I can follow the existing task without resubmission. Preserve wait exits and use the result to judge success (context.md §§2–3).

### S-02 Obtain a matched candidate

As an operator, I want to know exactly which local artifacts belong together.

- **S-02.1** Given a source revision, when I build locally, then I can identify and check the release engine, kernel, monitor, helpers, connectors, effects, guest, task files and customer tools against that revision before use. Reject missing, mixed or test-enabled sets (context.md §§1–3).

### S-03 Install or upgrade

As an operator, I want a safe path from either a clean host or an existing setup.

- **S-03.1** Given a clean host, when I follow the guide, then I can check host support, install safety, settings, credentials, bindings, ledger, policy and advisory setup, with each decision left to its owner (context.md §§2–3).
- **S-03.2** Given existing v1 or spike state, when I upgrade, then I retain the prior installation, a verified pre-change log backup, existing keys and ledger continuity, and can still use v1 coding (context.md §§1–3).

### S-04 Maintain customer services

As a customer, I want my notary and canary to outlast a shell session.

- **S-04.1** Given an enrolled operator, when I enable Linux supervision and disconnect, then service health, restart and recurring canary checks remain under my control with the same keys and authorisations (context.md §§1–3).
- **S-04.2** Given the latest canary state, when a session is requested, then only a fresh pass satisfies the canary prerequisite and any reset remains my decision (context.md §§2, 5).

### S-05 Drive both clients

As a developer, I want a demonstrated path for the versions I use.

- **S-05.1** Given installed Hermes, when I test compatibility before submission, then record the version, its MCP SDK and the revision it speaks, and demonstrate it only over MCP 2026-07-28. A version that opens with `initialize` is refused and recorded as unsupported, with no other path (context.md §3, ADR-0073).
- **S-05.2** Given Archon or the selected Hermes path, when I submit the public advisory example, then I receive the three identifiers in M1 and can follow the task through result retrieval. The operator signs and the agent’s user controls handoff, the customer authorises the exact identity, and the user passes the actual identifier outside model prompts. Keep secrets and decisions with their owners. Any agent credential can still call pass_authorisation, so a client with a tool allowlist leaves it off (context.md §§2–3, 5).

### S-06 Test another task

As an author, I want to check a different bounded task locally.

- **S-06.1** Given a second example, when I follow the authoring instructions, then I can generate and check its SDK and test normal and out-of-bounds behaviour with local fixtures, without live effects or Rust edits (context.md §§2–4).

### S-07 Prove the installed candidate and rollback

As a customer, I want evidence of a successful job tied to my authorised inputs. As an operator, I want a tested way back.

- **S-07.1** Given the installed candidate, when I run the controlled series, then count only successful jobs with the expected test effect, matching record hash, guest and ordered framed inputs and a passing customer audit using separately obtained verifier and keys. Demonstrate refusal of an altered copy (context.md §§2, 4).
- **S-07.2** Given a completed trial, when I rehearse rollback, then I can recover a compatible installation and verified log, account for later events, preserve keys and ledger, and confirm v1 coding still works (context.md §§1–3).

### S-08 Publish the evidence

As a prospective user, I want to see exactly what was demonstrated.

- **S-08.1** Given the preview guide and evidence linked from the repository entry point, when I inspect them, then I can reproduce the steps, identify versions, roles and client limits, and check M1–M3 against dated, sanitised results. Label any single-maintainer simulation and retain the independent review caveat (context.md §§1–2, 4).

## Rules and examples

### S-01 Understand a wait

Report observed changes and preserve the distinction between a stopped wait and a successful job.

| ID | Given | When | Then |
|---|---|---|---|
| S-01.1.e1 | Status remains working | Signature arrives before authorisation | The wait identifies the outstanding customer action |
| S-01.1.e2 | No statusMessage | A valid status arrives | Show status alone without inventing a reason |
| S-01.1.e3 | Both prerequisites stand | The runner reports ledger contention, a leftover job, or a running job | Distinguish the three and identify the job when supplied |
| S-01.2.e1 | A waiting runner stopped | I query its id | Show automatic resumption or the reported operator recovery step, with no duplicate fetch or job |
| S-01.2.e2 | Cancelled, unreadable or exhausted wait | Polling ends | Exit 3, 4 or 5 respectively, with no success claim or automatic cancellation |
| S-01.2.e3 | A failed job completes | Wait exits 0 | Report the failed result |

### S-02 Obtain a matched candidate

The operator retains a separate local build manifest before transfer and checks the entire release set against it. Customer tools are checked against the customer’s own build or independently trusted release.

| ID | Given | When | Then |
|---|---|---|---|
| S-02.1.e1 | Isolated locked builds | I check the set | All required files match the recorded source and contents |
| S-02.1.e2 | A missing helper, substituted kernel or test monitor | I check the set | Identify the mismatch and stop before activation |

### S-03 Install or upgrade

Prepare only a valid installation and preserve existing state.

| ID | Given | When | Then |
|---|---|---|---|
| S-03.1.e1 | Empty host with prerequisites | Owners complete documented setup | Named advisory task and public ledger key are ready |
| S-03.1.e2 | Unavailable KVM or unsafe credential mode | I check readiness | Name the failed check without printing the secret or starting a run |
| S-03.2.e1 | Existing ledger and log | I upgrade | Backup verifies, pinned public key matches, chain continues and coding works |
| S-03.2.e2 | Backup fails or pinned key differs | I attempt upgrade | Stop before activation and retain prior state. Isolated checks on copies are allowed |

### S-04 Maintain customer services

Supervision preserves the customer's authority through disconnects and failures.

| ID | Given | When | Then |
|---|---|---|---|
| S-04.1.e1 | Services enabled | I log out and return | Notary remains available and scheduled check status is visible |
| S-04.1.e2 | Notary interrupted | Service restarts | Same keys and authorisation state, no fresh budget issued |
| S-04.1.e3 | Signing key, transport key or sequences file missing | The supervised service starts | The notary exits nonzero, creates nothing and names the customer action |
| S-04.2.e1 | Pass within 24 hours | I check status | Fresh, with all other authorisation checks still required |
| S-04.2.e2 | Missing, malformed, future, stale, held or latched state | A session is requested | Refuse and identify the customer action without automatic reset |

### S-05 Drive both clients

Use only the demonstrated client interface and keep human decisions outside the model.

| ID | Given | When | Then |
|---|---|---|---|
| S-05.1.e1 | The installed Hermes check passes | I run the example | Document the tested MCP path, Hermes version and MCP SDK version |
| S-05.1.e2 | A client version opens with `initialize` | The server refuses it (-32601) | Record that version as unsupported in `docs/operations/mcp.md` and demonstrate nothing for it |
| S-05.2.e1 | Each demonstrated client | Humans complete the required steps | One job runs and its result identifies the record on success |
| S-05.2.e2 | Customer supersedes an identifier already handed over | I need the latest round | Explain the first identifier stands and guide stopping the waiting task and starting afresh |

### S-06 Test another task

Local checks must expose violations of the task's declared bounds.

| ID | Given | When | Then |
|---|---|---|---|
| S-06.1.e1 | Matching SDK and in-bounds fixture | I run the local example | Expected output and finish are observed without external effects |
| S-06.1.e2 | Changed contract or oversized fixture | I run the corresponding checks | Detect stale SDK or reject the excess before a live run |

### S-07 Prove the installed candidate and rollback

Count only fully verified successes and restore only compatible state. The operator matches each returned Discord message id to one receipt at the dedicated destination, retaining only a trial reference and verdict in public. Absent, ambiguous or duplicate delivery breaks the streak. Pause for operator reconciliation before another trial. Never resend automatically.

| ID | Given | When | Then |
|---|---|---|---|
| S-07.1.e1 | Ten consecutive qualifying trials | I inspect the evidence | Each has a task, job, matching evidence and audit exit 0 |
| S-07.1.e2 | Passing audit but failed job | I score the trial | Record the failure and reset the streak |
| S-07.1.e3 | One altered record copy | Customer verifies it | Exit 1, original preserved |
| S-07.2.e1 | Compatible prior installation | I roll back | Verified log and coding checks pass |
| S-07.2.e2 | Prior engine cannot read schema 27 events | I rehearse recovery | Preserve later history separately and verify a compatible backup before switching |

### S-08 Publish the evidence

Public claims must be traceable to recorded trials.

| ID | Given | When | Then |
|---|---|---|---|
| S-08.1.e1 | Completed trials | I follow the guide | Versions, timings, streak, verification, rollback and limits are reproducible |
| S-08.1.e2 | One maintainer played all roles or a target was missed | I read the summary | Simulation or shortfall is explicit and no independent review is implied |

## Failure modes

| Failure | Trigger | Expected behaviour | What the user sees | Criterion |
|---|---|---|---|---|
| Lost wait | Disconnect or poll limit | Resume by id | Task id and recovery step | S-01.2 |
| Unsafe candidate | Missing or mismatched artifact | Refuse activation | Affected file | S-02.1 |
| Setup blocked | Unsafe files, missing host support or backup failure | Preserve existing state | Failed prerequisite and remedy | S-03.1, S-03.2 |
| Notary unavailable | Service interruption or stale canary | Withhold readiness | Service status and customer action | S-04.1, S-04.2 |
| Unclear compatibility | Probe cannot establish revision | Withhold MCP claim | Probe failure and version | S-05.1 |
| Invalid handoff | Superseded identifier | Avoid retrying the same waiting task | Recovery instructions | S-05.2 |
| Invalid task | SDK drift or excess input | Fail local check | Violated constraint | S-06.1 |
| Unproven trial | Failed job, mismatched evidence or unreachable public log | Break the streak | Job failure, refusal or inconclusive audit | S-07.1 |
| Incompatible rollback | Newer event schema | Keep recoverable copies | Backup requirement and history gap | S-07.2 |
| Missing proof | Incomplete trial evidence | Withhold affected claim | Explicit limitation | S-08.1 |
