# Plan

## Dependency graph

```mermaid
flowchart LR
    S1[1 Archon wait] --> S5[5 Both clients]
    S2[2 Matched build] --> S3[3 Install and upgrade]
    S2 --> S4[4 Customer services]
    S3 --> S5
    S4 --> S5
    S5 --> S7[7 Trials and rollback]
    S7 --> S8[8 Guide and evidence]
    S6[6 Offline authoring] --> S8
```

Use numbered merge order for overlapping edits. Rebase each on the preceding merge. Slice 3 uses the existing foreground customer commands for readiness. Slice 4 can exercise an isolated enrolment independently.

Estimated effort is `size:m` for Slices 1, 5, 6 and 8 and `size:l` for Slices 2, 3, 4 and 7. Arrange owners and disposable hosts before starting the installed checks.

## Traceability

| Criterion | Slices |
|---|---|
| S-01.1, S-01.2 | 1 |
| S-02.1 | 2 |
| S-03.1, S-03.2 | 3 |
| S-04.1, S-04.2 | 4 |
| S-05.1, S-05.2 | 5 |
| S-06.1 | 6 |
| S-07.1, S-07.2 | 7 |
| S-08.1 | 8 |

Example rows (S-NN.k.eN) follow their criterion's slices.

## Shared contract

| Scope | Invariant and source |
|---|---|
| Every merge | Keep `core/` unchanged and preserve v1 coding, CLI JSON, MCP and workflow interfaces (design.md §1 and public-api). Run relevant context.md §4 checks with history, outside packaging targets. Record skips separately. Require nonzero matching test counts, inspect named cases, and treat every skipped, ignored or unavailable required check as blocked. |
| Checks | Run from the repository root. Before implementation, each new script or guide check would fail because its target is absent. New fixture commands below are delivered by their slice, use isolated state and fail on a missed assertion. Expect exit 0 and no failures unless specified. Exercise each listed example at the level in design.md §6. |
| Owners | Only consenting owners perform installation, service changes, decisions, credential handling, paid calls and deliveries on disposable Linux systems. No unattended trials or automatic retries of submissions, handoffs, authorisations or deliveries. Use only public inputs and the dedicated test destination (design.md integration, infra and security). |
| CI | Every new test script runs in CI from the slice that adds it (design.md §6). Checks that need KVM, root systemd, a live customer or a paid call run on the project's test host and are recorded against their IDs. |
| Layout | `preview/` holds the operator's build, readiness and trial scripts: not trusted core, not in the binary. Slice 2 adds its row to CLAUDE.md's "Where things are". The notary's unit files live in `hyalos-os/notary/systemd/` (ADR-0130). |
| Evidence | Keep raw evidence private. Record sanitised verdicts and required fields from design.md §2 Trial and guide and observability, including separate setup, submission, completion and job times, available inference counts and costs. No secrets, handoff values, raw inputs or replies in logs or published results. Skipped live proof earns no credit. |

---

## Slice 1 — Explain Archon waits and reconnect by id

Issue: #647 · Depends on: none · Stories: S-01 · Map: Follow and recover

### Outcome

Archon shows who can act even while status stays working. A user can resume observation and distinguish completion from success.

### Acceptance

- **S-01.1**
- **S-01.2**

### Contracts

See `design.md` §2 Archon wait, §4 v1 task, integration and public-api. The waiting messages the script parses are ADR-0158's fixed set. Poll by numeric id every 30 seconds up to 120 times by default. Preserve both overrides.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if recovery needs a new start, automatic cancellation or a workflow output change (design.md §§2, 4).

### Verify

```bash
bash -n .archon/scripts/hyalos-wait.sh
WAIT_INTERVAL=0 WAIT_POLLS=2 bash .archon/scripts/test-wait.sh
cargo test --locked -p hyalos --test os_agent
```

Expect clean syntax, successful fixture assertions and passing runner tests.

- S-01.1.e1–e3 — Stub the CLI on PATH. Assert one timestamped stderr update per changed pair, no duplicates, signature then customer and human relay, status alone for absent message, distinct ledger, leftover retry and running job id. Accept known reason forms with validated embedded ids or digests. Suppress arbitrary text with a safe diagnostic. Malformed status data exits 4.
- S-01.2.e1–e3 — Reconnect after both stopped-runner replies. Assert automatic resume or operator action and only same-id polls. Check completed and cancelled stdout with exits 0 and 3, empty stdout and reconnect instructions for unreadable and exhausted exits 4 and 5. Assert that the report prompt requires job_result and permits success only for a succeeded outcome. Use a stub result to test the expected interpretation offline. Record actual client behaviour separately in Slice 5.

### Pattern to follow

`.archon/scripts/hyalos-wait.sh:22`, `.archon/workflows/hyalos-os-task.yaml:37`, `core/hyalos/tests/os_agent.rs:882`, `docs/adr/0158-the-agent-hands-a-waiting-task-the-customers-authorisation.md` (the waiting messages).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Capture both streams and command arguments in fixtures.
2. Wire the offline fixture into the existing lint job. Parse the status and optional safe message together. Document same-id wait and result commands.

### Files

- Create `.archon/scripts/test-wait.sh`.
- Modify `.github/workflows/ci.yml`, `.archon/scripts/hyalos-wait.sh`, `docs/operations/archon.md`.

---

## Slice 2 — Build and verify one local release set

Issue: #648 · Depends on: none · Stories: S-02 · Map: Prepare

### Outcome

A builder can stage a pinned preview and detect a changed or incomplete copy before anyone activates it.

### Acceptance

- **S-02.1**

### Contracts

See `design.md` §2 Local build and check including the entire named file list, §§3–4 Preview and infra. Preserve a separate trusted inventory and its digest. Customer checks use independent sources. The set is built locally because `release.yml` publishes only the engine and the verifier (ADR-0111, ADR-0131).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if build inputs, test isolation, revision or retained inventory cannot be established (design.md §7 R1 and §2).

### Verify

```bash
git rev-parse HEAD
python3 -I preview/test_build.py
export HYALOS_REQUIRE_KVM=1 HYALOS_REQUIRE_LANDLOCK=1
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
```

Expect the full source commit, passing build and rejection assertions and all default release tests green. Use the CI prerequisites in context.md §4.

- S-02.1.e1 — From clean committed source with dependencies cached, stage locked release builds in fresh targets, check the revision, options, paths, modes and hashes, copy and recheck against the original inventory. Isolate Cargo configuration, reject unexpected flags or wrappers, set HYALOS_BUILD_COMMIT from the checkout, check the verifier version and reject an injected test flag.
- S-02.1.e2 — Separately remove the helper, swap kernel, substitute a monitor built with test features, add an extra file and loosen permissions. Require nonzero with offending check or path and no activation.

### Pattern to follow

`docs/operations/hyalos-tasks.md:21`, `.github/scripts/build-verifier.sh:14`, `.github/workflows/ci.yml:296`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Define the fixed layout and isolate engine, OS and kernel builds. Pin guest and task bytes to the checkout.
2. Stage only listed files. Keep tests and all private state outside the set. Document builder and customer checks.

### Files

- Create `preview/build.py`, `preview/test_build.py`.
- Modify `docs/operations/hyalos-tasks.md`, `.github/workflows/ci.yml` (run `test_build.py`), `CLAUDE.md` (a "Where things are" row for `preview/`).

---

## Slice 3 — Rehearse clean installation and safe upgrade

Issue: #649 · Depends on: Slice 2 · Stories: S-03 · Map: Prepare, Verify and restore

### Outcome

An operator can prepare advisories from scratch or upgrade v1 and spike copies while retaining a checked route back.

### Acceptance

- **S-03.1**
- **S-03.2**

### Contracts

See `design.md` §2 Readiness and Upgrade and return, §4 Preview, §5 Prepare and restore, infra and security. Keep descriptor handoff and require the operator's policy decision.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop before switching if a private helper is needed, PATH or hashes differ, or backup, pin or chain continuity is unproven (design.md §§2, 7–8 R1, R5, P1).

### Verify

```bash
python3 -I preview/test_readiness.py
HYALOS_REQUIRE_GIT=1 cargo test --locked -p hyalos --test run_job --test log_backup --test os_setup
```

Expect all refusal and coding, backup and setup tests to pass. For each owner-led rehearsal below, use the isolated config and data directories, externally recorded current head and checked absolute installation. After setup run the first two checks. Run the ledger comparison only on configured hyalOS hosts with an independently pinned ledger.

```bash
command -v hyalos
hyalos log verify --expect-head "$HEAD_PIN"
hyalos os ledger public | cmp - "$PINNED_LEDGER_PUBLIC"
```

Expect the candidate path, verified head and silent equality. Check the pre-change head separately before any new events.

- S-03.1.e1–e2 — Time empty-host setup through readiness. Check KVM and isolation, inventory, four settings, private file rules, transport enrolment, customer pins, model pin, Discord binding and policy. Operator privately confirms the webhook destination before readiness. Initialise only an absent ledger, deliver the public key separately and verify ordered advisories files. Simulate missing KVM and unsafe credential mode. Name the failed check and owner with no secret or run.
- S-03.2.e1–e2 — Freeze each existing installation, retain binaries and config, back up keys separately and verify a restored log copy against the saved head before upgrade. Move spike secrets privately and ledger key with links. Use design §2 Continuity checks. Require rejection with a correct key but missing, ambiguous, truncated or substituted links. Compare prior chain and public key. On a separate v1 fixture without a notary or KVM dependency, exercise the installed v1 coding path on a disposable test issue before and after switching, checking job outcome and log continuity. Inject backup failure and wrong pin separately. Both must preserve the active installation.

### Pattern to follow

`docs/operations/keys-and-recovery.md:26`, `docs/operations/hyalos-tasks.md:120`, `docs/operations/getting-started.md:9`, `core/hyalos/tests/run_job.rs:1`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Document owner steps in rollout order. Check metadata and existing public outputs without reading secrets.
2. Rehearse each path on copies and save timings, heads and coding verdicts privately.

### Files

- Create `preview/readiness.py`, `preview/test_readiness.py`.
- Modify `docs/operations/hyalos-tasks.md`, `.github/workflows/ci.yml` (run `test_readiness.py`).

---

## Slice 4 — Keep customer services healthy across logout

Issue: #650 · Depends on: Slice 2 · Stories: S-04 · Map: Prepare, Follow and recover

### Outcome

A Linux customer can supervise the same enrolled notary and see whether scheduled checks and stored freshness permit service.

### Acceptance

- **S-04.1**
- **S-04.2**

### Contracts

See `design.md` §2 Customer supervision and Continuity checks, §4 Canary, §5 Prepare and restore and infra. Add `notary --existing`: a start that refuses to make the signing key, the transport key or the sequences file and exits nonzero without writing. Record it in ADR-0162 (the next free number at the time of writing), Proposed with the slice and Accepted in its last commit, with its row in `docs/adr/README.md` and in CLAUDE.md's `hyalos-os/` row. Units: absolute binaries, `--existing`, persistent private state, separate customer credential file, restart on failure and a 12-hour oneshot timer for `canary check`. This is the Linux part of #618 only: no launchd and no release binary.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop rollout if keys, pins, enrolment or spent budget cannot be preserved, or a unit could initialise missing state, authorise or reset (design.md §§2, 7 R2).
- Stop if `--existing` would need a change to the record, the wire between operator and notary, or the attest protocol.

### Verify

```bash
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p attest -p hyalos-notary --bins
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-testkit --bin standin
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-testkit --features forge-ticket --bin forging-notary
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p attest --test notary canary_
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p attest --test notary existing_
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p attest --lib canary_freshness_has_no_tolerance
python3 -I hyalos-os/notary/systemd/test_units.py
```

Expect successful test builds and passing `--existing`, clock-boundary, session and unit-file tests outside the candidate. CI's `hyalos-os` job runs the cargo tests; the lint job runs `test_units.py`. On an isolated customer system with rendered system units enabled, run before and after logout and restart:

```bash
systemctl is-active hyalos-notary.service
systemctl is-active hyalos-canary.timer
systemctl show hyalos-canary.service -p Result -p ExecMainStatus
canary status --dir "$NOTARY_DIR"
```

Expect two active units, the last scheduled exit and separately fresh (0) or not fresh (1).

- S-04.1.e1–e3 — Confirm listener and timer execution after logout and reboot. Require a recorded trigger and completed invocation timestamp before interpreting its exit. Interrupt the service in the test environment. Check restored listener, both public pins and unchanged private ticket balances. Remove the signing key, the transport key and the sequences file one at a time from a copy: `notary --existing` exits nonzero, the directory is unchanged and systemd stops after its start limit. Remove both canary files: sessions are refused until a recorded pass.
- S-04.2.e1–e2 — Request sessions in isolated enrolled fixtures. A fresh pass permits remaining checks only. Check inclusive ages 0 and 86,400 at fixed time. Independently compare CANARY_WINDOW_SECONDS in hyalos-os/attest/src/lib.rs to literal 86,400. Require refusal at 86,401. Missing, malformed, future, older, held and latched states refuse without spending. Show customer action, distinguish failed check startup from stored freshness and never schedule reset.

### Pattern to follow

`hyalos-os/notary/src/bin/notary.rs:9`, `hyalos-os/notary/src/bin/notary.rs:176` (the existing refusal of a key without its sequences), `hyalos-os/notary/src/bin/canary.rs:3`, `hyalos-os/attest/tests/notary.rs:823`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add `--existing` and its tests first. Separate one-time foreground bootstrap from supervised starts. Omit stdin-close. Document safe status and customer-only recovery.
2. Rehearse unit replacement and rollback with the same state. Leave stopped on unknown compatibility.

### Files

- Create `hyalos-os/notary/systemd/` with notary service, canary service and timer templates and `test_units.py` (rendered units name absolute paths, pass `--existing`, omit `--stop-on-stdin-close` and schedule no reset or authorisation).
- Create `docs/adr/0162-the-supervised-notary-starts-only-on-existing-state.md`, `docs/operations/hyalos-customer-services.md`.
- Modify `hyalos-os/notary/src/bin/notary.rs`, `hyalos-os/attest/tests/notary.rs`, `docs/adr/README.md`, `CLAUDE.md`, `.github/workflows/ci.yml`.

---

## Slice 5 — Demonstrate Archon and the installed Hermes path

Issue: #651 · Depends on: Slice 1, Slice 3, Slice 4 · Stories: S-05 · Map: Submit, Follow and recover

### Outcome

A developer can submit and retrieve an advisory result from Archon and from Hermes over MCP on the installed candidate, with dated versions.

### Acceptance

- **S-05.1**
- **S-05.2**

### Contracts

See `design.md` §2 Hermes check and Client actions, §5 Submit, reconnect and verify, integration, security and public-api. Keep ADR-0073: Hermes is demonstrated over MCP 2026-07-28 only, with no CLI path. The workflow uses start, status and result. Any agent credential still has access to pass_authorisation; the Hermes profile leaves it off its allowlist.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop the demonstration on an `initialize` fallback, an ambiguous revision, an exposed handoff or unapproved live dependencies (design.md §7 R3 and security).
- Stop before another start on a lost reply until reconciled locally (design.md integration).

### Verify

```bash
cargo test --locked -p hyalos --test os_mcp
```

Expect passing tool tests. In the Hermes host, before any submission:

```bash
hermes --version
hermes -p hyalos mcp test hyalos
```

Expect the recorded version, every server tool discovered, and no `server/discover rejected` or `initialize` fallback in the profile's log. For the opted-in Archon demonstration launch once, then use the returned numeric task in another terminal:

```bash
DO_NOT_TRACK=1 archon workflow run hyalos-os-task --workflow-source . --no-worktree
bash .archon/scripts/hyalos-wait.sh "$TASK"
hyalos result "$TASK" --json
```

Expect three identifiers, same-id completion and a succeeded result with matching identity, program, record digest and path.

- S-05.1.e1 — Record Hermes's version, its MCP SDK version and the tools it discovers, and check its log for an `initialize` fallback. The 2026-12-20 check (Hermes 1.0.3, MCP SDK 2.3.0, 8 tools, task 180; #656 and the PR #655 comment) is the baseline. Repeat it on the candidate, and change `docs/operations/mcp.md` only if a result differs. Demonstrate from Hermes itself.
- S-05.1.e2 — Cite the server's existing refusal of `initialize` (-32601, `core/hyalos/src/mcp/mod.rs:418-423`, unit test at `:973`). Nothing new is built.
- S-05.2.e1 — For each client time launch to all identifiers and to completion separately. Use the four public package lines once. Check operator signature, customer authorisation of exact identity, private human relay, reconnect and one job. Compare submission with 600 seconds strictly.
- S-05.2.e2 — In a fresh, isolated operator setup with a separate unsigned waiting task supersede the passed round. Confirm first identifier stands, have the user stop the underlying task and start afresh. Compare the newly returned identity and have the customer authorise that exact task before any new handoff. No automatic retry.

### Pattern to follow

`docs/operations/mcp.md:52`, `docs/operations/archon.md:26`, `docs/plans/hyalos-kernel-agent/progress/slice-06.md:84`, [#656](https://github.com/hyaloslabs/hyalos/pull/656).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Check Hermes without submission. Document the profile: its MCP server entry with `protocol: stateless`, its tool allowlist without `pass_authorisation`, and no terminal or file tools.
2. Test dummy values for leakage before real handoff. Record both demonstrations and limitations.

### Files

- Create `docs/operations/hermes.md`.
- Modify `docs/operations/archon.md`, and `docs/operations/mcp.md` only if the re-check differs.

---

## Slice 6 — Test a second bounded task offline

Issue: #652 · Depends on: none · Stories: S-06 · Map: Adapt

### Outcome

An author can generate a Python SDK and test a record counter with public fixtures without editing Rust or calling live services.

### Acceptance

- **S-06.1**

### Contracts

See `design.md` §2 Offline example and §5 Author locally. The harness takes every limit from `generate.parse` on the contract's bytes, enforces them locally, stubs reads and finish and rejects inference and effects. Its README says a pass proves nothing about what the monitor enforces in a live run.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if the example requires new SDK semantics, Rust changes or external calls (design.md §§1–2).

### Verify

```bash
d=hyalos-os/tasks/count
python3 -I hyalos-os/generate/generate.py --check "$d/contract" "$d/sdk.py"
python3 -I "$d/test_count.py"
git diff --exit-code origin/main -- '*.rs'
```

Expect SDK equality, passing harness assertions and no Rust diff. Also inspect the complete PR file list.

- S-06.1.e1 — Generate from canonical bytes in temporary storage, compare SDKs and assert exactly one finish with the expected count and no other grants used. Bound all raw records first. Include malformed UTF-8 and count only records the SDK decodes.
- S-06.1.e2 — Change one valid bound on a canonical copy. Generate the replacement SDK successfully, then check against the old SDK and require exit 1 with “the SDK is not the one this contract generates”. A parse failure does not count. Separately exceed record count, per-record bytes, total bytes and result bytes. Each must identify the violated limit.

### Pattern to follow

`hyalos-os/generate/generate.py:3`, `hyalos-os/monitor/tests/generate.rs:61`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Choose independently testable bounds. Generate the SDK and count records using its read and finish operations.
2. Add fixtures and a walkthrough distinguishing harness checks from live enforcement.

### Files

- Create `hyalos-os/tasks/count/` with contract, SDK, script, fixtures, test_count.py and README.
- Modify `.github/workflows/ci.yml` (run `test_count.py` and the SDK check).

---

## Slice 7 — Prove consecutive deliveries and rehearse rollback

Issue: #653 · Depends on: Slice 5 · Stories: S-07 · Map: Submit, Follow and recover, Verify and restore

### Outcome

A customer can validate ten consecutive installed jobs and detect altered evidence. An operator can demonstrate recovery with a verifiable history.

### Acceptance

- **S-07.1**
- **S-07.2**

### Contracts

See `design.md` §2 Trial and guide and Upgrade and return, §§3–5, infra and observability. Start a fresh numbered series after Slice 5 on one demonstrated client path. Freeze that path, candidate and environment for the series. Score M1 independently from delivery. Keep the current ledger and both log heads.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop before another trial on absent, ambiguous or duplicate delivery until operator reconciliation. Never resend automatically (design.md §5 and integration, PRD S-07).
- Stop before switching if compatibility, archives, keys, ledger or recovery cannot be verified (design.md §7 R5).

### Verify

```bash
python3 -I preview/test_trials.py
HYALOS_REQUIRE_GIT=1 cargo test --locked -p hyalos --test run_job --test log_backup
```

Expect passing comparison, scoring, coding and backup tests. For each opted-in trial the operator checks the linked job. The customer uses their own absolute verifier, trusted guest and independently obtained keys on the evidence copy:

```bash
hyalos os show "$TASK"
sha256sum "$RUN/record"
cmp "$RUN/guest" "$GUEST"
env -i PATH=/usr/bin:/bin "$VERIFIER" "$RUN/record" "$LINKS" --operator-public "$OPERATOR_PUBLIC" --notary-public "$NOTARY_PUBLIC" --guest "$GUEST"
```

Expect one successful job, matching linked hash, silent guest equality and audit passed (0).

- S-07.1.e1 — Check current input bounds, services, freshness, provider, destination and public log. Record each attempt in order. Require matching authorised identity and program, every decoded input equal to complete ordered framing with no trailing bytes, first three files equal to candidate contract, SDK and script, and exactly one expected Discord receipt matched by message id privately. For receipt details publish only trial reference and receipt verdict. Use the existing formatter in `hyalos-os/connect/src/discord.rs:32-43`. Compare the post body privately with the expected formatted effect at the destination. Require consecutive attempt numbers, individually unique job ids and v1 task ids across the entire series including after resets, unique receipt ids and unique record hashes. Any gap or reuse breaks the streak. The advisory identity may recur. Require ten consecutive qualifying rows.
- S-07.1.e2–e3 — Inject a failed job with audit 0 between synthetic successes. It and each missing proof or inconclusive result (2) reset the streak. Preserve failures. Repeat customer audit on a separately altered readable copy with sidecars. Require refusal (1) and unchanged original hash.
- S-07.2.e1–e2 — Pin two prior revisions with successful baseline task listings, one compatible and one requiring a schema-specific replay refusal. On copies only, freeze and archive later history with its reader and head. Recheck retained binaries. Verify the current copy under a compatible prior engine. Use an actual task listing with the old engine on a later log copy to exercise replay. Use the retained preview CLI for current ledger checks. For pre-schema-27 refusal verify the earlier backup against its own head in isolation and document the gap. Repeat Slice 3 head, key, ledger and installed coding checks before switching. Never truncate or fork live history.

### Pattern to follow

`docs/plans/hyalos-kernel-agent/progress/slice-06.md:97`, `docs/operations/verify-a-hyalos-record.md:54`, `docs/operations/keys-and-recovery.md:26`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Test local comparisons and streak scoring against synthetic histories.
2. Conduct supervised trials, preserve dated rows and rehearse both returns.

### Files

- Create `preview/trials.py`, `preview/test_trials.py`, `docs/operations/hyalos-preview-evidence.md`.
- Modify `.github/workflows/ci.yml` (run `test_trials.py`).

---

## Slice 8 — Publish the guide and evidence

Issue: #654 · Depends on: Slice 6, Slice 7 · Stories: S-08 · Map: Share

### Outcome

A reader can follow the README through the preview and independently reconstruct all three measures from dated evidence.

### Acceptance

- **S-08.1**

### Contracts

See `design.md` §2 Trial and guide, §6 Dry run, observability and public-api. Preserve the independent review caveat and scope support to tested versions.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop publication of unsafe evidence or unsupported claims (design.md §§2, 7 R3–R5 and security).

### Verify

```bash
cargo xtask docs
grep -F 'docs/operations/hyalos-preview.md' README.md
grep -F 'hyalos-preview-evidence.md' docs/operations/hyalos-preview.md
```

Expect clean documentation checks and both links. Follow all guide links manually.

- S-08.1.e1 — Dry-run the README journey through clean setup, upgrade, services, both client paths, reconnect, customer audit, rollback and the offline example. Recompute M1 for each client excluding setup and M2 from ordered rows. List all submissions separately by phase and disclose every miss at or above 600 seconds. Record a dated M3 walkthrough against the owner rehearsals. Withhold M3 for any irreproducible step.
- S-08.1.e2 — Compare simulated, incomplete and missed-target cases. Require dates, roles, exact versions and path limits, explicit shortfalls, unavailable fields with reasons, simulation label where applicable and pending independent review (#63 and #491).

### Pattern to follow

`README.md:7`, `docs/operations/hyalos-tasks.md:17`, `docs/plans/hyalos-kernel-agent/progress/slice-06.md:84`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Link the owner procedures and dated sanitised evidence from a single guide.
2. Reconcile every claim, add the entry link and close the pack under README rule 8.

### Files

- Create `docs/operations/hyalos-preview.md`.
- Modify `README.md`, `docs/operations/hyalos-preview-evidence.md`.
