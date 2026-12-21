# Cold read

| | |
|---|---|
| **Model** | Default Codex subagents in detached worktrees |
| **Input** | Pack and repository only, without conversation history |
| **Rounds** | 3 |
| **Result** | Pass |

## Round 1 — 2026-12-20

Three readers reviewed slices 1–3, 4–6 and 7–8 respectively. Each inspected 16 citations. Reader a found one partial reference, b and c confirmed all. No implementation fences. Automated planning review provides no independent security assurance.

The fact, trust, test and editorial reviews used the default model. The final panel found one blocking build prerequisite, no open trust questions, one blocking and two smaller test gaps and two wording issues. All were addressed before the first read.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PF1 | y | fact | Slice 4 | Incomplete test binaries | Include the CI build prerequisite in an isolated test target. |
| PV1 | y | test | Slice 6 | Invalid input could masquerade as SDK drift | Require successful generation on the altered contract before comparing. |
| PV2, PV3 | n | test | Context §4 and Slice 4 | Skipped checks and boundary coverage | Require enabled suites, captured outcomes and the fixed-time library test. |
| PE1, PE2 | n | editor | Shared contract and Slice 7 | Publication and retry scope | Restrict only receipt details and specified actions. |
| aQ1 | y | reader | Slice 3 | Establish the hand-run chain separately from its key | Require original launch path, independently retained inventory, public verification and wrong-chain fixtures. |
| aQ2, aQ3 | n | reader | Slice 3 | Destination and coding-only setup | Owner verifies destination privately. First ledger setup is separate. |
| aQ4, aQ5 | n | reader | Slices 1–2 | Build overrides and unsafe text | Isolate flags and display only validated messages. |
| bQ1 | y | reader | Slice 4 | Continuity of customer-managed state across restart | Compare against customer-retained state and hold for reconciliation on any unexplained change. |
| bQ2–bQ4 | n | reader | Slice 4 | Fixture names, bootstrap files and timer evidence | Name both tests, require prior state and timestamp an actual invocation. |
| bQ5–bQ7 | n | reader | Slices 5–6 | Id binding, refetch and malformed records | Restrict fixed commands to returned id, recheck identity, separate raw limits from decoded count. |
| cQ1–cQ3 | n | reader | Slices 7–8 | Reader selection, timing and post matching | Exercise state replay, report each submission and compare body privately. |
| cQ4, cQ5 | n | reader | Slices 7–8 | Reused evidence and walkthrough proof | Reject gaps and duplicate proof. Require dated replay. |

### Contradictions

| Item | Resolution |
|---|---|
| aC1, aC2 (reader) — spike path and ledger prerequisites | Design §2 and Slice 3 distinguish launch path from key path and exempt coding-only installs. |
| bC1, bC2 (reader) — network and handoff output | Permit loopback for fixtures and distinguish private customer output from public diagnostics. |
| cC1 (reader) — rollback compatibility | Stop activation while allowing isolated rehearsal. |

### Citations checked

| Reader and citations | Holds |
|---|---|
| a — Archon wait 22–44, workflow 10–50, Archon guide 45–76, os_agent test 882–899, mcp_cmd 455–465 and 1101–1149, OS manifest 1–6, task guide 21–40 and 228–238, verifier build 14–25, CI 296–320, os_settings 53–72, key recovery 26–49, event 17, run_job 1–11 | yes |
| a — task guide 120–162 | partial, no proof of link continuity |
| b — notary 1–23 and 1294–1304, canary 1–14 and 351–422, attest 703–720, notary test 823, ADR-0073, spike 92 line 29, MCP guide 28–57, Archon guide 26–35 and 49–59, mcp_cmd 441–452, 468–499 and 1101–1149, task guide 183 and 251–253, generator, generator test 61–85, advisory contract | yes |
| c — previous Slice 6 lines 28–35, 84, 97–115 and 127, key recovery 26–49, verifier guide 5–27, 54–79 and 76–80, task guide 17, 42–50 and 212–220, event 17, mcp_cmd 1101–1149, advisory replay test 1–9, contract, root README 7–29 | yes |

## Round 2 — 2026-12-20

Fresh default readers a, b and c reviewed slices 1–3, 4–6 and 7–8. No code defects. Two blocking questions concerned the shared continuity contract.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1 | y | reader | Design §2 | Previously used and unused engine ledgers | Specify independent evidence for both, negative fixtures and the first subsequent append check. |
| aQ2–aQ5 | n | reader | Design §2 | Task ids, Cargo flags, isolation and first append | Reject mismatched ids, keep repository flags, check machine readiness and defer append to live proof. |
| bQ1 | y | reader | Design §2 | Restart versus interrupted administrative change | Distinguish healthy automatic restart from pending customer reconciliation. |
| bQ2–bQ4 | n | reader | Design §2, §4 | Missing state and timer evidence | Block on missing marker, correlate timestamps and test listener refusal. |
| bQ5–bQ7 | n | reader | Design §2 and verification | CLI scope, cancellation and count size | Check MCP calls separately, wait for cancellation and exercise independent result overflow. |
| cQ1–cQ5 | n | reader | Design verification | Identifier reuse, post count, proof binding, timing and altered copies | Check each id and all posts, bind identities, report missed timings and alter a single copy. |

### Contradictions

| Item | Resolution |
|---|---|
| aC1–aC2 (reader) — service ordering and preflight | Use manual checks before supervision and allow isolated preflight before activation. |
| bC1–bC2 (reader) — restart and canary recovery | Block on pending changes or marker loss. Automatic restart requires a clean guard. |

### Citations checked

| Reader and citations | Holds |
|---|---|
| a — wait 22–44, workflow 10–50, os_agent 410–441, os_agent tests 882–899, mcp_cmd 1101–1149, OS manifest 1–6, task guide 21–40 and 228–238, verifier build 14–24, CI 296–320, key recovery 26–49, os_settings 53–72, monitor main 906–914 and ledger 45–48 | yes |
| a — ADR-0154 lines 25–29 | partial, zero edits is this pack’s stricter choice |
| b — notary 1–23 and 1294–1304, canary 1–14 and 351–422, attest 704–720, notary test 823, ADR-0073, spike 92 line 29, Archon guide 49–59 and workflow 10–50, mcp_cmd 441–452 and 468–499, task guide 242–253, generator, generator test 61–85, contract | yes |
| c — prior Slice 6 lines 28–35, 84, 97–115 and 127, verifier guide 5–27 and 54–80, key recovery 26–49, task guide 17, 42–50 and 212–220, event 17, advisory replay 1–9, README 7–29 | yes |

## Round 3 — 2026-12-20

The shared rules changed after Round 2. An editor aligned Slice 7 with the requirement that task and job ids each stay unique, making it the only changed slice. A fresh default reader checked it and 14 citations. All held. No forbidden code or blocking questions.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1 | n | reader | Slice 7 | Which runs count | Start a new series on one fixed demonstrated path. |
| aQ2 | n | reader | Slice 7 | Expected post | Use existing Discord formatting and privately reconcile the receipt. |
| aQ3 | n | reader | Slice 7 | Prior engines | Pin compatible and older fixtures and demonstrate successful baseline reads. |
| aQ4 | n | reader | Slice 7 | Timing and delivery | Score separately. Missing timing prevents a timing claim. |

### Contradictions

None.

### Citations checked

| Reader and citations | Holds |
|---|---|
| a — prior Slice 6 lines 28–35 and 84, 97–115, 127, verifier guide 5–27 and 54–80, key recovery 26–49, event 17, task guide 42–50, 212–220 and 242–253, advisory replay 1–9, advisory contract 1, attest 704–720, mcp_cmd 1101–1149 | yes |

## Revision after the ADR review — 2026-12-21

Not cold-read. The pack was revised after a review against the ADRs ([PR #655 comments](https://github.com/hyaloslabs/hyalos/pull/655)):

- Hermes: the CLI-only branch is gone. Hermes 1.0.3 speaks MCP 2026-07-28 and ran the advisories task live (#656), so ADR-0073 stands and Slice 5 shrinks to a re-check on the candidate.
- Notary: Slice 4 adds `notary --existing` (ADR-0162) instead of an external guard with bootstrap and pending-change markers. Round 2's bQ1 and bC1–bC2 resolutions about markers are superseded by it.
- Every new test script runs in CI from the slice that adds it.
- `preview/` gets a CLAUDE.md row; the notary's units move to `hyalos-os/notary/systemd/`.
- Slice 6's harness takes its limits from `generate.parse`.
- Design §2's continuity checks are a table. README rules 7–8 leave Status alone (ADR-0129).

## Result

Pass after 3 rounds (3 in this run).

### Checklist proposals

None.
