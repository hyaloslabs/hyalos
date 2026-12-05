# Cold read

| | |
|---|---|
| **Model** | Haiku (Agent tool, model: haiku, Explore) |
| **Input** | Pack path and repository read access only; no conversation context |
| **Rounds** | 8 |
| **Result** | Pass |

_Guidance: append one `## Round N` section per round and never overwrite an earlier one. Each round
uses a new reader that has not seen the pack before. At most 3 rounds; blocking questions left
after the third go to the developer._

## Round 1 — 2026-12-04

Four readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` (`f11959f`) with the pack copied in, under the checksum guard, which held for all four:
- Reader a read Slices 1, 2 and 3. It checked 29 citations: 24 held and 5 held in part.
- Reader b read Slices 4, 5 and 6. It checked 32 citations: 26 held, 5 held in part and 1 did not hold (`os_cmd.rs`, which Slice 2 creates).
- Reader c read Slices 7, 8 and 9. It checked 30 citations: 27 held and 3 held in part.
- Reader d read Slice 10. It checked 28 citations: 21 held, 5 held in part and 2 did not hold (the host clock check, and a Retro row that Slice 10 writes).

Every reader flagged the nine `mermaid` fences, and the two `bash` fences in `context.md` §4. The reader prompt carried one added line, required on this host: run no build, test or script command, and write no file. Running them had crashed the machine.

Review panel before the readers, three passes:
- **Panel pass:**
  - Fact-checker (sonnet): 30 findings, 6 blocking.
  - Test engineer (sonnet): 17 findings, 8 blocking.
  - Editor (sonnet): 18 findings, 7 blocking.
  - Trust reviewer (opus): 12 findings, 5 blocking.
- **Re-check 1** (all four roles): 7 blocking findings, all fixed.
- **Re-check 2** (all four roles, the last allowed): 9 blocking findings, held for this round and listed below as `P…` rows.

Every developer-only item was answered by the Facilitator for the developer, who delegated planning checkpoints, on 2026-12-04.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1–aQ11, bQ2, bQ3, cF1–cF11, dQ2–dQ12 | n | reader | design.md §1, §3, §4, §5; plan.md Dependency graph; context.md §4 | Nine `mermaid` fences, and two `bash` fences that are not under a Verify heading. | `mermaid` fences are allowed (pack-format §6), so these were re-classed non-blocking. The two `bash` fences in context.md §4 were not under a Verify heading, so they became lists of inline commands. |
| PT1, dQ19 | y, developer-only | trust | design.md C7; plan.md Slice 10 | Where the notary's public keys come from on `bot1`, where `notary.pub` lives, and how long an authorisation stays valid. | Answered: `notary.pub` is the customer's verifier input and sits outside v1's store, holding the keys from the file the customer hands over. C6's two notary values are copied from that same file. How long an authorisation lasts is the notary's rule, and a refusal ends the job `failed os.monitor_failed` (C7). |
| PT3 | y, developer-only | trust | design.md C3, C18; prd.md Failure modes | No outcome for a guest or inputs file that is missing, unreadable or too large, or for a failed copy or rename. | Answered: `os.inputs_unreadable` (group A), with a limit of 64 MiB, and `os.run_dir_failed` (group B). Added to C3, C18 and a new failure-mode row. |
| PT4 | y, developer-only | trust | design.md C13 | No outcome for a record file that cannot be hashed. | Answered: the record is opened `O_NOFOLLOW` and must be a regular file of at most 64 MiB. Otherwise the job ends `failed os.record_unreadable` with no link (C13, C18, a failure-mode row). |
| PT5 | y, developer-only | trust | design.md R8; prd.md M3; plan.md 7.3 | After `engine.restarted`, is the leftover record linked, and is the task completed? | Answered: no link, because the engine never saw the monitor's exit, and the task is completed as for any failed job. M3 now covers only runs whose exit the engine saw (R8, 7.3, M3, a failure-mode row). |
| PV1, aS1-4, aK2, dQ13, dX2 | y | test | plan.md Verify rule 1 | Rule 1 fails on a correct build for an ID proven without a test (a grep, a git check, a document check, the developer's run). | Rule 1 now leaves out an ID whose line names another proof. The progress file lists each such ID with its proof. `$TMPDIR` is defined, and every new test takes the `engine_` form. Checklist line proposed for test: V7 For each Verify rule that loops over IDs, name an ID in the pack that the loop cannot pass on a correct build. |
| PV2, PE1, dQ15, dX3 | y | editor | plan.md Slice 10 Verify | The item notes used the command numbers from before three commands were added. | Renumbered: items 1 to 10 and 12 to 18, `cargo tree` is 11, and the public-log test is 19. |
| PV3 | y | test | plan.md Verify rule 4 | The skip grep matched `return Ok(());` in production code. | The grep now covers only test files (`tests/` and `*_tests.rs`), looks for `skip` and `#[ignore`, and is backed by reading each new test for an early return. |
| PV4, PE6, dQ14, dX1 | y | test | plan.md Slice 10 Files | The Files line told the new test to skip, which rule 4 forbids. | Files now says the test never skips, and an unreachable public log fails it. |
| PE2 | y | editor | plan.md Slices 6 and 8; Traceability | S-01.1.e1, S-02.1.e1 and S-02.6.e1 need the kind `1` credential, which Slice 6 refuses. | Those three rows moved to Slice 8's Acceptance and Verify. Slice 6 shows S-02.1 and S-02.6 with a program that needs no credential. Traceability updated. |
| bQ1, bX1, PE7 | y | editor | design.md C3; plan.md 6.2 | When `staging/` becomes the run directory: after `job.started`, or after the monitor starts? | Right after `job.started` and before the monitor starts (C3, 6.2, Flow 3). The marker's pid, start time and boot id are written after the spawn. Checklist line proposed for editor: E7 For every rename or move of a path the pack describes, check that each use of the new path comes after the move in every flow and criterion. |
| dQ1, dX5 | y | fact | prd.md Failure modes; plan.md 10.2 | The pack said the monitor refuses a run when the host clock is far from the public log's time. No such check exists (`hyalos-os/monitor/src/live.rs:131-145`). | Claim removed from the prd row and from 10.2. Checklist line proposed for fact: F8 For every failure-mode row that says an existing component refuses, quote the code that refuses. |
| cS7-1, cX2 | n | editor | design.md Flow 4 | "The monitor group" is undefined before the monitor calls `setsid`. | Flow 4 now signals the pid and the group whose id is that pid, and a note after it explains why the engine never signals its own group. |
| cS7-2, PE8 | n | editor | design.md C3, R8 | The marker's encoding, and a marker that has a job but no pid. | One `key value` line per field (C3). A marker with no pid kills nothing (R8, 7.3). |
| cS7-4 | n | reader | design.md C3 | The `--minutes` default. | 30, as `hyalos run` (`core/hyalos/src/run_cmd/mod.rs:98`). |
| cS7-5, cX4 | n | editor | design.md Flow 3 | The order of the lock, the marker and preflight. | Flow 3 now takes the lock, settles the marker, then runs preflight A. |
| cS8-1, cX1 | n | editor | design.md Flow 3 | The transport key is opened whatever `questions` is. | Flow 3 opens the model and transport files only when `questions` is above 0. |
| cS8-2 | n | reader | design.md C8 | Whether the bindings memfd ends with a newline. | Yes, as the parser needs (`hyalos-os/monitor/src/bindings.rs:68-70`). |
| cS8-3, cX6 | n | editor | design.md R6 | Which slice owns the security page. | R6 now says Slice 10 writes it. |
| cS8-4, cX5, PE3 | n | editor | design.md C18; plan.md Slices 6 and 8 | `os.helper_timeout` is listed in groups A and B with no rule. | C18 now says group A for `task-kernel task`, B for `attest pinned` and C for the ledger helpers. Slice 6 leaves out `os.marker_unreadable`. Slice 8 names `os.helper_timeout`. |
| cS9-1, cX3 | n | editor | design.md C4 | `os show` has no program digest for a held job. | It is taken from `hold.opened` (C4, P6). |
| cS9-2, cX7 | n | editor | design.md C1 | The connector's environment. | Exactly `PATH` and `HOME`, standard streams only, 300 seconds (C1). |
| cS9-3, cS9-4 | n | reader | design.md C1, C4 | A non-zero exit from `task-kernel task`, and `os show` on a v1 task. | `os.facts_unreadable` (C10), and `os.no_such_task` (C4). |
| cS9-5 | n | reader | plan.md Slice 9 Files | Where the S-07.5.e2 test goes. | The pack stands: either place is allowed. The reader's default, `forgery_tests.rs`, is the natural one. |
| cX8, aS3-5 | n | reader | plan.md rule 4 | `CLAUDE.md:44` lets tests skip. | Rule 4 now says the existing tests keep that convention, and this pack's new tests take the stricter rule. |
| bQ4, bX3 | n | editor | plan.md Slice 4 | The stop condition on `ledger.rs` seemed to forbid the change Files asks for. | The stop now applies only if the hand-run default would behave differently. A path-taking open added beside it is expected. |
| bQ5, bX4 | n | reader | plan.md Slice 4 Files | `os_cmd.rs` does not exist yet. | The pack stands: Slice 2 creates it, and Slice 4 depends on Slice 2. |
| bQ7, bX5 | n | editor | plan.md Slice 6 Contracts | Group A "except `os.busy`" included the marker's code. | Slice 6 now also leaves out `os.marker_unreadable`. |
| bQ8 | n | reader | ADR-004 | A run that exits 0 with no record. | The pack stands: `job.ended succeeded` with no link (ADR-004). |
| bQ9, bX2 | n | editor | plan.md Slice 6 Pattern | `launch_confined` sets `.process_group(0)`, which C8 forbids. | The Pattern now says to copy everything except `:203`. |
| bQ10, bQ11, bX9 | n | reader | design.md C9 | How children get the descriptors, and at which numbers. | C9 now says the monitor places each descriptor at the child's number in that child alone, as `hand_over` does. |
| bQ12, bX7 | n | reader | plan.md rule 1 | The rule appeared to use raw IDs in the loop. | The pack stands: rule 1 already says to write the IDs as test-name prefixes. |
| bQ13, bX8, PV12 | n | test | plan.md Slices 2, 3, 6, 9 | `git diff --exit-code f11959f`, a fixed base. | All four now diff against `git merge-base HEAD origin/main`. |
| bQ14 | n | reader | design.md C6 | The forms of the notary values. | The pack stands: "the values `attest` reads today" (`NOTARY_SETTINGS`). |
| bQ15 | n | editor | design.md C18 | `os.ledger_missing` on `public` is listed in group A. | C18 group C now lists it too, for `public`. |
| bQ16, bX6 | n | editor | ADR-008 | "The run directory" meant `staging/`. | The pack stands: ADR-008's Status line already says so. |
| aS1-1 | n | reader | design.md C11 | Which profile name the program digest hashes. | `hyalos_profile::CURRENT.name` (C11). |
| aS1-2 | n, developer-only (security) | trust | design.md C10 | A contract that grants two kinds. | Answered: `task` exits 1 and prints nothing, as the monitor refuses it, so Cedar is never under-asked (C10). |
| aS1-3 | n | reader | design.md C10 | Output for an unparseable contract. | Nothing, exit 1 (C10). |
| aS2-1 | n | editor | design.md C12, C18 | Reason codes for sign and revoke. | `os.program_signed` and `os.program_revoked` (C12, C18). |
| aS2-3 | n | fact | design.md C2 | `tools_cmd::DECISIONS` length. | It goes from 13 to 15 (C2). |
| aS3-2, aK3 | n | fact | design.md C15; plan.md 3.1 | `RunProgram` must join `Action::DECISIONS`, or `shipped.rs:212` fails. | Added to C15, 3.1 and the Suggested path. |
| aS3-1, aS3-3, aS3-4, aS2-2 | n | reader | design.md C15, C16 | The effect action, the proof property, the check order, and the tier on raw `job.started`. | The pack stands: C15 gives `effect.<kind>`. The proof loop covers every `@id` rule. C16 checks the decision first. Its engine-origin rule governs `job.started`. |
| aX-1, aX-3 | n | reader | prd.md; plan.md | The DN and PT labels, and `$IDS`. | The pack stands: prd.md explains the labels. `$TMPDIR` is now defined. |
| aX-2 | n | editor | plan.md Slice 2 Files | "Slice 6's command 13". | Now names Slice 6's `git diff --exit-code` command. |
| aK4 | n | editor | design.md §4 | "Refused by the state" for a wrong key. | The state refuses a non-`Human` decider, and the approvals check refuses the key. |
| aK1, aK5, aK6 | n | reader | context.md §2.6, §2.7; `hyalos-os/RECORD.md:3` | context names the reader step, groups the tools rows together, and RECORD.md says "version 4". | The pack stands: context records the repository as it is at `f11959f`, and ADR-001 decides the joint use. RECORD.md is not this pack's to edit, and Slice 1's new section states its own version. |
| dQ16, dX4 | n | editor | plan.md Slice 10 | S-07.4.e1 and S-07.5.e1 are checked in Slice 10 but not listed in its Acceptance. | Added on their live side, with Traceability 9, 10 and 6, 9, 10. |
| dQ17 | n | reader | plan.md Slice 10 item 4 | The source of a real `events.db`. | A file of fixed bytes, which the verifier must not open. |
| dQ18 | n | reader | plan.md Slice 10 | The policy file's text. | The pack stands: C15 and the shipped policies give the shape, and the operations page shows it (10.2). |
| dQ20, dX7 | n | editor | plan.md 10.2 | The literal "106 or 108 bytes". | 10.2 now uses it. |
| dQ21, dQ22, dQ24 | n | reader | plan.md Slice 10 | The security page, the Retro row and the progress files. | The new page is linked from `threat-model.md`. The other two stand as the pack says. |
| dQ23, dX6 | n | reader | ADR-004 vs ADR-010 | Can an operator hold make a hyalOS job `held`? | The pack stands: ADR-004's Status line already records ADR-010's amendment. |
| PT7, PT12 | n | trust | plan.md Slice 10 | Log backup in the developer's run, and who records the results. | `hyalos log backup` is now a step before the first run. The results recorded are those the developer reports, quoting their output. |
| PE4, PE5, PE9–PE12, PT2, PT6, PT8–PT11, PT13, PV5–PV11, PF1–PF11 | n | panel | various | Re-check 2's non-blocking findings. | Fixed where cheap: the prd row cells, C1 and C5 errors, `paths.rs` `:17` and `:19` restored, and the C10 timeout rule. The rest stand as listed in re-check 2. Each is a hardening option or a citation within its section, not a gap. |

### Contradictions

| Item | Resolution |
|---|---|
| bX1 (editor): plan.md 6.2 vs design.md C3, the rename timing | design.md C3 changed, and 6.2 now matches it. See bQ1. |
| cX1 (editor): plan.md Slice 8 Outcome vs design.md Flow 3, the transport key | Flow 3 changed. See cS8-1. |
| cX2 (editor): design.md Flow 4 vs C8, the monitor's group | Flow 4 changed. See cS7-1. |
| cX3 (editor): design.md C4 vs P6, the held job's digest | C4 changed. See cS9-1. |
| dX5 (fact): plan.md 10.2 vs `live.rs:131-145`, the clock check | 10.2 and the prd row changed. See dQ1. |
| dX1, dX2, dX3 (test, editor): Slice 10 Files and items vs rules 1 and 4 | Slice 10 changed. See PV1, PV2 and PV4. |

### Citations checked

| Citation | Holds |
|---|---|
| a: `hyalos-os/audit/src/record.rs:343`, `hyalos-os/audit/src/contract.rs:78-93`, `core/engine/src/approvals.rs:20-30`, `core/types/src/event.rs:17`, `:462`, `core/types/src/snapshot.rs:43`, `core/policy/src/shipped.rs:27-62`, `core/policy/tests/shipped.rs:114`, `core/hyalos/src/github.rs:102`, `core/engine/src/engine.rs:262`, `:932`, `:497`, `crates/policy-proof/tests/proofs.rs:75`, `core/policy/policies/baseline.cedar:27-34`, `hyalos-os/attest/probes/advisories.sh:119`, `hyalos-os/monitor/src/contract_tests.rs:404-405`, `hyalos-os/monitor/tests/audit_cli.rs:281-290`, `hyalos-os/monitor/src/live_tests.rs:830`, `core/hyalos/src/tools_cmd.rs:19-26`, `:34-48`, `hyalos-os/RECORD.md:46`, `crates/xtask/src/hyalos.rs:25-26`, `core/hyalos/src/launch.rs:197`, `:203`, `.github/workflows/ci.yml:253-255`, `core/hyalos/tests/setup_ask.rs:511-518`, `hyalos-os/monitor/src/main.rs:1010-1020` | yes |
| a: `core/engine/src/engine.rs:856`, `core/hyalos/src/run_cmd/mod.rs:254`, `hyalos-os/RECORD.md:22` | partly |
| a: `hyalos-os/RECORD.md:3` (not cited by the pack) | no |
| b: `core/hyalos/src/main.rs:34`, `hyalos-os/monitor/src/ledger.rs:42-45`, `hyalos-os/monitor/src/live.rs:200`, `:226`, `:76-110`, `hyalos-os/attest/src/main.rs:174-199`, `hyalos-os/attest/src/lib.rs:483-494`, `core/hyalos/src/run_cmd/drive.rs:229-244`, `core/hyalos/src/run_cmd/step.rs:9`, `:187-194`, `crates/xtask/src/main.rs:27`, `crates/xtask/src/hyalos.rs:14`, `:123-131`, `core/hyalos/tests/setup_ask.rs:90-100`, `core/engine/src/engine.rs:668`, `hyalos-os/monitor/src/main.rs:791`, `:723`, `hyalos-os/monitor/src/runner.rs:501-511`, `core/hyalos/Cargo.toml:25`, `.github/workflows/ci.yml:286-298`, `core/hyalos/src/tools_cmd.rs:34-48`, `hyalos-os/monitor/tests/advisories_evidence.rs:160` | yes |
| b: `hyalos-os/monitor/src/bindings.rs:128-164`, `core/hyalos/src/paths.rs:5-22`, `core/hyalos/src/launch.rs:154-205`, `.github/workflows/ci.yml:136-139`, `core/hyalos/src/run_cmd/mod.rs:254`, `hyalos-os/attest/probes/advisories.sh:119` | partly |
| b: `core/hyalos/src/os_cmd.rs` (Slice 2 creates it) | no |
| c: `core/hyalos/src/interrupt.rs:17-28`, `core/hyalos/tests/run_interrupt.rs:75-93`, `hyalos-os/monitor/src/live.rs:245-249`, `:200-224`, `hyalos-os/monitor/src/bindings.rs:68-90`, `:128-164`, `Cargo.toml:13-14`, `core/hyalos/src/run_cmd/mod.rs:383`, `:405-410`, `hyalos-os/monitor/src/ledger.rs:38`, `hyalos-os/monitor/src/main.rs:1010-1020`, `crates/xtask/src/hyalos.rs:25-26`, `core/hyalos/src/launch.rs:203`, `core/engine/src/engine.rs:856`, `:262`, `rust-toolchain.toml`, `.github/workflows/ci.yml:171-175`, `:286-298`, `CLAUDE.md:44`, `hyalos-os/RECORD.md:61-70`, `docs/plans/hyalos-kernel-connectors/progress/slice-10.md:81`, `hyalos-os/monitor/src/forgery_tests.rs`, `crates/xtask/src/main.rs:421` | yes |
| c: `core/hyalos/src/run_cmd/mod.rs:254`, `hyalos-os/attest/probes/advisories.sh:119`, `core/types/src/reason.rs:27` | partly |
| d: `hyalos-os/monitor/src/ledger.rs:4`, `:27`, `:44-45`, `crates/xtask/src/main.rs:421`, `core/hyalos/src/log_cmd.rs:90`, `hyalos-os/monitor/src/main.rs:872`, `hyalos-os/attest/src/lib.rs:59`, `hyalos-os/monitor/src/live.rs:249`, `CLAUDE.md:20`, `.github/workflows/ci.yml:332-350`, `:294-298`, `core/types/src/event.rs:17`, `:462`, `core/types/src/snapshot.rs:43`, `core/hyalos/src/launch.rs:154-205`, `hyalos-os/monitor/src/main.rs:1010-1020`, `docs/plans/hyalos-kernel-connectors/progress/slice-11.md:40`, `hyalos-os/evidence/advisories/README.md:9-13`, `crates/xtask/src/hyalos.rs:14`, `hyalos-os/monitor/src/live.rs:76-82` | yes |
| d: `hyalos-os/attest-check/src/lib.rs:156-172`, `hyalos-os/verify/tests/real.rs:44-50`, `core/hyalos/src/paths.rs:16-18`, `CLAUDE.md:19`, `core/types/src/event.rs:107-118` | partly |
| d: the clock refusal in 10.2; the parent README Retro row (Slice 10 writes it) | no |

Editor pass on round 1's diff (sonnet): 10 findings, 3 blocking (PE1 a leftover clock claim in 10.1; PE2 Slice 7's Flow 4 paraphrase; PE3 Slice 6's bare S-01.1), all fixed, with the 7 non-blocking ones: Slice 9's C1 codes and `os_launch.rs`, Slice 2's decision reasons, 1.2's wording, the `ledger.rs` merge order, `notary.pub` on the operations page, Slice 3's test filter and Slice 4's hyalOS test file, and ADR-013 (an unreadable record is not linked), which amends ADR-004.

Touched: Slice 1, Slice 2, Slice 3, Slice 4, Slice 6, Slice 7, Slice 8, Slice 9, Slice 10.

## Round 2 — 2026-12-04

Three readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` (`f11959f`) with the pack copied in. The guard held for all three. They read the slices round 1's fixes touched:
- Reader a read Slices 1, 2 and 3. It checked 27 citations: 24 held, 1 held in part and 2 did not hold. One was the design's stated reason for adding `RunProgram` to `DECISIONS`; the other was the RECORD.md section that Slice 1 writes.
- Reader b read Slices 4, 6 and 7. It checked 37 citations: 30 held and 7 held in part.
- Reader c read Slices 8, 9 and 10. It checked 28 citations: 27 held, and 1, the Retro row Slice 10 writes, is not there yet.

Readers a and b listed the nine `mermaid` fences again, and reader c did not count them. None found other code.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1–aQ9, bQ12–bQ20, cFENCE-1 | n | reader | design.md, plan.md | The nine `mermaid` fences. | Allowed by pack-format §6, as in round 1. |
| bQ1, bK2 | y | trust | design.md R8; plan.md 7.3 | The restart sweep "waits until none remains", with no bound and no outcome for a process that survives. | R8 now waits at most 5 seconds, polling `/proc`. A survivor refuses the run `os.busy` and leaves the marker. Checklist line proposed for trust: T7 For every wait on an outside process, name its bound and the code given when the bound passes. |
| bK3 | y | editor | design.md §4 hyalOS job | The state machine gave `succeeded` for exit 0 whatever the record, against ADR-013. | `succeeded` now needs a readable record. An unreadable record gives `failed os.record_unreadable` with no link. Checklist line proposed for editor: see E7 (round 1). |
| bQ8, bK7 | n | trust | design.md Flow 3 | The sweep after exit matched session id only, so a reused pid could match. | The sweep now also requires a start time not before the monitor's, as R8's does. |
| bQ6, bK4, bK5 | n | editor | plan.md Slice 6 Verify; design.md §6 | The run-side S-01.1, S-02.1, S-02.6 and S-07.5 had no Slice 6 Verify line, and the level table put the e1 rows nowhere. | Slice 6 Verify item 8 added (credential-free program). The level table now places S-01.1.e1, S-02.1.e1 and S-02.6.e1 in Slice 8. |
| bK8 | n | editor | plan.md merge order | The merge note orders 7, 8 and 9, but the graph has no S7→S8 edge. | The note now says the order is for the shared files only. |
| bK6 | n | fact | design.md C6 | C6 said "the values attest reads today", but `NOTARY_SETTINGS` has five names. | C6 now names the three it takes, and where the other two come from. |
| aX1 | n | fact | design.md C15 | The reason given for adding `RunProgram` to `DECISIONS` was inverted, because the test leaves decision actions out. | Reworded; the change itself stands. This is round 1's F8 again. |
| aX2 | n | editor | prd.md S-04.1 | The prd put `model.key` beside `provider.keys`, but C7 puts it in `hyalos-os/`. | The prd now names `hyalos-os/model.key`. |
| aX3 | n | editor | prd.md G5, S-07.5 | "Two commands" left out setup and signing. | Both now say "after one-time setup and signing". |
| aX4 | n | editor | prd.md S-01.1 | "A workflow with a hyalOS step". | Now "a v1 task whose one step is a hyalOS step". |
| cC-03 | n | editor | README; design.md §1 | "The engine only copies and hashes" was too strong. | Both now say the engine reads no task byte and no credential's contents, and parses only its own settings, the bindings lines and the fact lines. |
| cS8-Q2, cS8-Q3, cS8-Q4, cS8-Q5, cS8-Q7, cC-07 | n | trust | design.md C8; plan.md Slice 8; prd.md S-03.4 | Open flags, path containment, `may_touch` none, a kind with no line, the memfd sealing flag, and the S-03.4 code. | C8 opens with `O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK`. A `..` or an outside path, or a kind with no line, is `os.bindings_unusable`. `bindings` is not read for `none`. The memfd uses `ALLOW_SEALING`. S-03.4 names its codes. |
| cS8-Q6 | n | test | plan.md Slice 8 Verify | S-04.6.e1 was missing from Slice 8's Verify. | Added to item 3. |
| cS9-Q1, cC-10, cS9-Q3, cC-11 | n | editor | plan.md Slice 9 | The connector's environment, and "from the log alone". | 9.1 now names C1's two-variable environment. The Outcome now says the state the log rebuilds. |
| cS10-Q2, cS10-Q4 | n | reader | plan.md Slice 10 | `$TMPDIR` in item 3, and the `sign` placeholder. | `TMPDIR` is now set on the same command line, so there are still 19 commands. The placeholder now names the digest `os fetch` prints. |
| aQ10–aQ18, bQ2–bQ5, bQ7, bQ9–bQ11, bQ21, bQ22, cS8-Q1, cS8-Q8, cS8-Q9, cS9-Q2, cS9-Q4, cS10-Q1, cS10-Q3, cS10-Q5, cC-01, cC-02, cC-04, cC-05, cC-06, cC-08, cC-09 | n | reader | various | Questions a stated rule, contract or default already settles. | The pack stands, and each reader's default matches it. The shared Verify rules bind every slice. `bindings` is not a credential (ADR-003 covers credential files). Closing the handed descriptors at spawn is stricter than ADR-003's "life of a step". `File::try_lock` is the reading of "refused `os.busy`". C8 and C9 give the variables per process. S-05.6.e1 is proven by the developer's run item 7. |

### Contradictions

| Item | Resolution |
|---|---|
| bK2 (trust): design.md R8 vs plan.md 7.3 and C18, the unbounded wait | R8 changed in round 2; 7.3 and Slice 7 Verify item 4 followed in the Editor pass. See bQ1. |
| bK3 (editor): design.md §4 vs ADR-013 | The state machine changed. See bK3. |
| aX1 (fact): design.md C15 vs `core/policy/src/shipped.rs:206-218` | C15 changed. |

### Citations checked

| Citation | Holds |
|---|---|
| a: `core/types/src/event.rs:17`, `:462`, `core/types/src/snapshot.rs:43`, `core/policy/src/shipped.rs:44`, `:62`, `:132`, `core/hyalos/src/tools_cmd.rs:34`, `core/engine/src/approvals.rs:20`, `hyalos-os/audit/src/record.rs:343`, `:286`, `hyalos-os/monitor/src/main.rs:1010-1020`, `hyalos-os/monitor/src/contract_tests.rs:404-405`, `hyalos-os/monitor/tests/audit_cli.rs:281-292`, `hyalos-os/monitor/src/live_tests.rs:830`, `core/policy/policies/baseline.cedar:27-34`, `crates/policy-proof/tests/proofs.rs:75`, `core/policy/policies/schema.cedarschema:19`, `core/engine/src/engine.rs:932`, `:497`, `:262`, `:1080`, `core/types/tests/schema.rs:768-807`, `core/engine/tests/origin_and_time.rs:427`, `:464`, `core/hyalos/src/github.rs:102`, `core/hyalos/src/paths.rs:22`, `hyalos-os/attest/src/lib.rs:59`, `hyalos-os/monitor/src/ledger.rs:45`, `hyalos-os/tasks/advisories/contract`, `spikes/438/guests/micropython.wasm`, `.github/workflows/ci.yml:469`, `crates/policy-proof/tests/proofs.rs:12`, `core/hyalos/Cargo.toml:25` | yes |
| a: `core/policy/src/shipped.rs:206-218` (the reason given); `hyalos-os/RECORD.md` "Program digest" (Slice 1 writes it) | no |
| b: `core/hyalos/src/launch.rs:203`, `:197`, `:163-164`, `core/hyalos/src/run_cmd/mod.rs:383`, `:405-411`, `core/types/src/event.rs:17`, `:462`, `:451`, `:136-144`, `:173`, `core/hyalos/src/run_cmd/step.rs:187-194`, `core/hyalos/src/run_cmd/drive.rs:229`, `:239`, `:136`, `core/engine/src/engine.rs:668`, `:932`, `:1145`, `:262`, `core/hyalos/src/run_cmd/actor.rs:354`, `core/hyalos/src/interrupt.rs:19-26`, `:71`, `crates/xtask/src/main.rs:27`, `crates/xtask/src/hyalos.rs:14`, `:18`, `:26`, `hyalos-os/monitor/src/live.rs:249`, `:26`, `hyalos-os/monitor/src/ledger.rs:42-45`, `:38`, `hyalos-os/monitor/src/main.rs:723`, `:826`, `:1`, `hyalos-os/attest/src/lib.rs:59`, `hyalos-os/attest/src/main.rs:174-181`, `core/types/src/snapshot.rs:43`, `core/policy/src/shipped.rs:62`, `core/hyalos/src/tools_cmd.rs:34`, `core/engine/src/approvals.rs:20`, `core/hyalos/src/paths.rs:22`, `rust-toolchain.toml`, `Cargo.toml:13-14`, `hyalos-os/RECORD.md:61-70`, `docs/adr/0147-the-hyalos-outsider-rule.md:61`, `docs/adr/README.md:163`, `core/hyalos/src/main.rs:34`, `hyalos-os/audit/src/record.rs:286`, `:292`, `:343` | yes |
| b: `hyalos-os/monitor/src/live.rs:76-82`, `hyalos-os/monitor/src/main.rs:744`, `core/hyalos/src/paths.rs:3`, `core/hyalos/src/run_cmd/mod.rs:98`, `core/hyalos/tests/setup_ask.rs:511-518`, `core/hyalos/Cargo.toml:25` | partly |
| c: `hyalos-os/monitor/src/bindings.rs:68-90`, `:128-164`, `:16`, `hyalos-os/monitor/src/live.rs:200-224`, `:26`, `:249`, `Cargo.toml:13-14`, `core/hyalos/Cargo.toml:25`, `hyalos-os/attest/src/main.rs:174-199`, `:557`, `hyalos-os/attest/src/lib.rs:59`, `:483-494`, `hyalos-os/monitor/src/main.rs:826`, `:1010-1020`, `:1`, `hyalos-os/monitor/src/ledger.rs:4`, `:27`, `core/hyalos/src/paths.rs:22`, `core/types/src/event.rs:17`, `core/types/src/snapshot.rs:43`, `crates/xtask/src/main.rs:27`, `:421`, `crates/xtask/src/hyalos.rs:14`, `core/hyalos/tests/setup_ask.rs:511-518`, `hyalos-os/attest/probes/advisories.sh:111`, `:119`, `.github/workflows/ci.yml:253-255`, `:286-298`, `:332-350`, `CLAUDE.md:19`, `:20`, `:44`, `docs/plans/hyalos-kernel-connectors/progress/slice-10.md:81`, `hyalos-os/evidence/advisories/README.md:9-13`, `core/hyalos/src/log_cmd.rs:90`, `hyalos-os/verify/tests/real.rs:47`, `docs/operations/provider-keys.md`, `docs/operations/verify-a-hyalos-record.md`, `docs/security/threat-model.md` | yes |
| c: `docs/plans/hyalos-kernel/README.md` "reader step" (Slice 10 writes it) | no |

Editor pass on round 2's diff (sonnet): 6 findings, none blocking, all fixed. 7.3 and its Verify now carry R8's 5-second bound and `os.busy` (a zombie leftover is the test). The sweep's start-time guard is in Flow 4, §5's prose and Slice 7. S-01.2 names ADR-013's exception. G5 and S-07.5 put the signature between the fetch and the run. Slice 6's duplicate item 8 was folded into item 7. C7 and Slice 8 list C8's new `os.bindings_unusable` cases.

Touched: Slice 6, Slice 7, Slice 8, Slice 9, Slice 10.

## Round 3 — 2026-12-04

Two readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` (`f11959f`) with the pack copied in. The guard held for both. They read the slices round 2's fixes touched.
- Reader a read Slices 6, 7 and 8. It checked 49 citations: 45 held, 3 held in part and 1 did not hold (Slice 7 cites R8 as `design.md` §8).
- Reader b read Slices 9 and 10. It checked 40 citations: 34 held, 2 held in part and 4 did not hold yet; each of those 4 is a file or row an earlier slice or Slice 10 creates.

Both listed the nine `mermaid` fences again. Neither found other code.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ7–aQ15, bQ-C1–bQ-C9 | n | reader | design.md, plan.md | The nine `mermaid` fences. | Allowed by pack-format §6, as in rounds 1 and 2. |
| aQ1, aK1 | y | trust | design.md C3, C16, R8, Flow 3; plan.md 7.3 | An engine killed after `task.created` or `job.started` but before the marker is written leaves a job that nothing ends. | `Engine::start_os_job` now writes `task.created` and `job.started` in one write (C16, 2.3). Under the lock, the next run ends every job in `os_jobs` that has no `job.ended`, marker or not. It first kills every process whose working directory is that job's run directory, together with each one's session. This also finds a monitor whose pid never reached the marker (R8, 7.3, the prd row). Fixed after the third round, so no cold reader has read it. Checklist line proposed for trust: T8 For every crash-recovery record the pack writes, name each window between the events it guards and the record's write, and what recovers a crash in that window. |
| aQ2, aK4 | n | editor | design.md Flow 3 | The lock is on a directory that may not exist yet, but Slice 6 refuses before writing anything. | Flow 3 now checks that C6 and the ledger directory exist before taking the lock. |
| aQ3 | n | trust | plan.md Slice 8 | A bound credential file that does not exist had no stated code. | `*_missing` for a file that does not exist, and `*_unusable` for any other failure (Slice 8 step 3). |
| aK2 | n | fact | plan.md Slice 7 Contracts | R8 was cited as `design.md` §8. | Now §7. |
| aK5 | n | editor | plan.md Slice 8 step 3 | Step 3 left out C19's second open of `model.key`. | Added. |
| aQ5 | n | editor | plan.md Slice 6 Verify item 7 | "Commands 1, 2 and 6" collided with the numbered items. | Now says the first, second and sixth lines of the command block. |
| bQ-02, bC-2 | n | editor | design.md §4 diagram | The deadline and interrupt arrows showed no link. | Both now add `record.linked os.monitor_signalled` when the record is readable. |
| bQ-09 | n | reader | plan.md Slice 10 step 1 | The spike-to-store file mapping was not listed. | Listed in step 1. |
| bQ-01, bC-1 | n | reader | design.md §4 | "held → `record.linked`" read as a rule. | The pack stands: that line is in the list of forbidden transitions. |
| aQ4, aQ6, aK3, aK6, aK7, bQ-03–bQ-08, bQ-10–bQ-14, bC-3–bC-5 | n | reader | various | Defaults that the pack's contracts already settle, or wording a reader flagged as minor. | The pack stands. Each reader's default matches the contract it names. ADR-004's body is amended through its Status line (ADR-010, ADR-013), and an accepted ADR's body is never edited. |

### Contradictions

| Item | Resolution |
|---|---|
| aK1 (trust): design.md C3, marker written after `job.started`, vs the Slice 7 Outcome and R8 | R8, C16, 7.3 and the prd row changed. See aQ1. |
| aK2 (fact): plan.md Slice 7 Contracts vs design.md §7 | The citation changed. |

### Citations checked

| Citation | Holds |
|---|---|
| a: `core/hyalos/src/run_cmd/drive.rs:229-244`, `:248-283`, `:348-360`, `core/hyalos/src/run_cmd/step.rs:9`, `:187-194`, `core/hyalos/src/run_cmd/mod.rs:383`, `:405-411`, `:98`, `core/hyalos/src/run_cmd/report.rs:6`, `core/engine/src/engine.rs:668`, `:856`, `:262`, `core/hyalos/src/run_cmd/actor.rs:354`, `core/hyalos/src/launch.rs:154-205`, `hyalos-os/monitor/src/live.rs:249`, `:200-224`, `hyalos-os/monitor/src/main.rs:791`, `:795-796`, `:826`, `:1010-1020`, `:836`, `hyalos-os/monitor/src/bindings.rs:68-90`, `:128-164`, `hyalos-os/monitor/src/runner.rs:501-511`, `hyalos-os/monitor/src/ledger.rs:38`, `:45`, `hyalos-os/audit/src/record.rs:292`, `:343`, `core/hyalos/src/interrupt.rs:19-26`, `core/hyalos/tests/run_interrupt.rs:75-93`, `core/hyalos/tests/setup_ask.rs:511-518`, `:90-100`, `core/types/src/event.rs:17`, `core/types/src/snapshot.rs:43`, `:297-303`, `:424`, `core/engine/src/state.rs:64-73`, `core/policy/src/shipped.rs:44`, `:62`, `core/hyalos/src/tools_cmd.rs:34`, `core/engine/src/approvals.rs:20`, `core/hyalos/src/paths.rs:3`, `core/hyalos/Cargo.toml:25`, `rust-toolchain.toml`, `crates/xtask/src/hyalos.rs:25-26`, the `xtask` subcommands, `hyalos-os/attest/probes/advisories.sh:111`, `:119`, `.github/workflows/ci.yml:253-255`, `:286-298`, `:136-139`, `CLAUDE.md:44`, `docs/adr/0147`, no `setsid` in `hyalos-os/` | yes |
| a: `Cargo.toml:13-14`, `crates/policy-proof/src/lib.rs:24`, `hyalos-os/attest-check/src/lib.rs:26` | partly |
| a: R8 cited as `design.md` §8 | no |
| b: `hyalos-os/monitor/src/main.rs:1010-1020`, `:826`, `hyalos-os/attest/probes/advisories.sh:119`, `hyalos-os/attest/src/lib.rs:59`, `core/hyalos/tests/setup_ask.rs:511-518`, `:90-100`, `hyalos-os/monitor/src/live.rs:200-224`, `crates/xtask/src/hyalos.rs:123-131`, `crates/xtask/src/main.rs:421`, `core/hyalos/src/run_cmd/mod.rs:98`, `core/hyalos/src/paths.rs:3`, `core/engine/src/engine.rs:262`, `core/types/src/reason.rs:27`, `core/policy/src/shipped.rs:206-218`, `core/engine/src/state.rs:64-73`, `core/types/src/snapshot.rs:297-303`, `:424`, `core/types/src/event.rs:208-214`, `hyalos-os/monitor/src/ledger.rs:4`, `:27`, `hyalos-os/attest-check/src/lib.rs:156-172`, `hyalos-os/audit/src/record.rs:292`, `:343`, `.github/workflows/ci.yml:253-255`, `:286-298`, `:171-175`, `:332-350`, `CLAUDE.md:19`, `:20`, `:44`, `hyalos-os/monitor/tests/release_switches.rs`, the advisory task files and guest, `hyalos-os/evidence/advisories/README.md:9-13`, `docs/plans/hyalos-kernel-connectors/progress/slice-10.md:81`, `hyalos-os/connect/src/bin/hyalos-source-osv.rs:2`, `hyalos-os/monitor/tests/advisories_evidence.rs:160`, `docs/adr` next number 0148 | yes |
| b: `crates/xtask/src/hyalos.rs:25-26`, `core/hyalos/src/run_cmd/mod.rs:254` | partly |
| b: `hyalos-os/verify/tests/no_events_db.rs`, the Slice 9 "Modify" files, the parent README "reader step" (each made by an earlier slice or by Slice 10) | no |

## Round 4 — 2026-12-04

A second run of `cold-read`, at the developer's request, so that cold readers read round 3's fix. Four readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` (`f11959f`) with the pack copied in. The guard held for all four. This is the first round of the run, so the readers covered every slice.
- Reader a read Slices 1, 2 and 3. It checked 37 citations: 31 held, 5 held in part, and 1 did not hold (a test variable it missed, which `hyalos-os/verify/tests/real.rs:47` reads).
- Reader b read Slices 4, 5 and 6. It checked 28 citations: 21 held, 5 held in part, and 2 were not checked.
- Reader c read Slices 7 and 8. It checked 27 citations: 22 held, 4 held in part, and 1 did not hold yet (files earlier slices create).
- Reader d read Slices 9 and 10. It checked 27 citations: 24 held and 3 held in part.

Each reader listed the nine `mermaid` fences; none found other code.

Panel: Editor Sonnet (Agent tool, model: sonnet, Explore) — 6 findings (0 blocking); Fact-checker Sonnet — 8 (0); Trust reviewer Opus (Agent tool, model: opus, Explore) — 7 (2); Test engineer Sonnet — 10 (3) | fixed 7, held 0.
Re-check 1: Editor, Fact-checker, Trust reviewer, Test engineer — 27 findings (5 blocking) | checked 7, held 0.
Re-check 2: Editor, Fact-checker, Trust reviewer, Test engineer — 24 findings (2 blocking) | checked 5, held 2 (new, open: PV22, PV23).
Developer-only items were answered by the Facilitator for the developer, who delegated planning checkpoints.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PT2 | y developer-only | trust | plan.md Slice 10 developer's run; design.md C7 | T2: on `bot1` the developer is the customer, so "the file the customer handed over, never from the notary's output" left no key source for `notary.pub`. | Answered by the Facilitator for the developer, who delegated planning checkpoints, 2026-12-04: the customer records the notary's `notary public` output once, before any run, and keeps that copy outside `<config>`; on `bot1` the developer does this acting as the customer (S-07.6); no run step reads the key back from the notary. Changed in design C7 and the Slice 10 run prose. |
| PT3 | y developer-only | trust | prd.md S-02.9.e3; design.md C16 | T3: what a run does with a `program.decided` signed by a key other than `operator.key` was open. | Answered by the Facilitator for the developer, 2026-12-04, following v1's model for every human decision (ADR-0070): admission reads only the state; `os sign` writes a decision only under `operator.key`; `hyalos log verify`'s approvals check (`core/hyalos/src/log_cmd.rs:192`) refuses a log holding one under another key. S-02.9.e3's outcome and Slice 2 Verify item 4 now say so. |
| PV1 | y | test | plan.md Slice 5 S-03.6 | V6: the monitor-never-reads grep was not in the Verify block, and the `pos:` probe misses `pread` and `/proc/self/fd`. | The grep is now Verify command 9 with a fail rule, and a pipe case was added: the stub tool must read every credential byte from a pipe, so a read by the monitor through any call fails it. |
| PV3 | y | test | plan.md Slice 10 10.1 | V6: no Verify line could fail on a missing or wrong security page. | The page is named `docs/security/hyalos-engine-trust.md`, and Verify item 6 greps it for close-on-exec, Rekor, OpenTimestamps and "trusted for admission", and greps the threat model for its link. |
| PV4 | y | test | plan.md Slice 4 S-09.1 | V6: the install permission refusal had no named test. | New 4.4 (`os.install_unsafe` for group-writable, other-writable and wrongly owned cases), in Verify item 2. |
| PT1 | n | trust | plan.md Slice 10 run | T2: `operator.pub` was derived from the ledger being verified. | Adopted: on `bot1` the derived key is compared with `hyalos-os/evidence/advisories/operator.pub`; a difference is a stop. |
| PT4 | n | trust | design.md R7 | T4: nothing checks the install holds release builds. | The pack stands: ADR-008 trusts the install, the operations page carries the instruction, and C8's cleared environment keeps `HYALOS_TRUST_*` out. |
| PT5 | n | trust | design.md C3 | T1: no retention for run directories. | The operations page (10.2) now says they are kept until the operator removes them. Owner and mode of `<data>` are v1's, as for `events.db`. |
| PT6 | n | trust | design.md C2 | T3: no code for a passphrase or key failure. | C2 now says it is reported as `agent_cmd.rs` reports one, with no new code. |
| PT7 | n | trust | design.md C7 | T3: whether the `fstat` rule covers `bindings`. | Yes; C7 now says so. |
| PV2 | n | test | plan.md Slice 2 Verify | V1: item 11 had no command. | Removed. |
| PV5 | n | test | plan.md Verify rule 3 | V2: commands carry no REQUIRE variables. | The pack stands: rule 3 sends the proof to the PR's CI run, which sets them. |
| PV6 | n | test | plan.md Verify rule 4 | V2: the skip grep misses inline test sections. | The pack stands: rule 4's reading of each new test covers them, and widening the grep to `src/` would match non-test code. |
| PV7 | n | test | plan.md Slice 3 Verify 2 | V1: no note for a missing cvc5. | Added: without one the test fails, as it should. |
| PV8 | n | test | plan.md Slice 10 | V1, V6: deny commands, parent ADR-003 line and others. | The pack stands: item 5 lists the hyalOS deny commands; the parent ADR-003 Status line is set by the planning PR (this tree is `origin/main`, before it). |
| PV9 | n | test | plan.md Slices 1 and 5 | V4: clippy with and without features split across blocks. | The pack stands: Verify rule 5 requires both, and it governs every slice. |
| PV10 | n | test | plan.md Slices 7, 9 | V5: weak oracles. | Slice 9 item 1 now takes the S-07.4.e1 hash from `sha256sum` of fixed bytes. The `Instant` grep stays beside the S-01.5.e1 timing test, which is the proof. |
| PE1 | n | editor | plan.md graph, Slice 5 | E4: Slice 5 uses Slice 4's ledger open. | `S4 --> S5` added, and Slice 5 depends on Slice 4. |
| PE2 | n | editor | design.md §1, plan.md allocation | E3: `start_os_job` missing from the method list and allocation. | Added; "four `Engine` methods". |
| PE3 | n | editor | plan.md 10.3 | E1: backticks in the parent ADR-003 string. | The pack stands: the planning PR's Status line carries the backticks Slice 10 greps for; pack ADR-003 is accepted and its body is not edited. |
| PE4 | n | editor | design.md C17 | E3, E4: no slice owned the state accessors. | C17 and Slice 2 now name `programs()`, `links()` and `os_jobs()`. |
| PE5 | n | editor | prd.md G2, S-02 | E1: "signed contract" against "program". | The pack stands: S-02.1 and ADR-002 define what is signed; the heading wording is the brief's. |
| PE6 | n | editor | README.md Route | E6: "paying for the core lines". | Now "staying within the core-line cap". |
| PF1–PF8 | n | fact | various | F1: drifted or loose citations. | Fixed in the pack: `run_cmd/parse.rs:14`, `approvals.rs:20-30`, `bindings.rs:16`, `CLAUDE.md:12`, and the `RECORD.md:22` scope. ADR-005 (`live.rs:79`, now `:80`) and ADR-010 (`wire.rs:521`; `Gate` is `event.rs:136`) are accepted, so their bodies stand. PF7 is the planning PR's edit. |
| PT8 | y developer-only | trust | design.md C6, C7; plan.md Slice 10 run | Re-check 1, T2: `notary public` prints only the signing key, so C6's `notary_transport_public` had no source. | Answered by the Facilitator for the developer, 2026-12-04: the customer's record, made once before any run, holds both the `notary public` output and the `transport <hex>` line the notary prints at start (`notary.rs:1302`); C6 takes both from it; `bot1`'s notary `--dir` keeps its keys. |
| PT9 | y developer-only | trust | plan.md Slice 10 run | Re-check 1, T1, T5: how the operator transport public key reaches the notary in engine mode. | Answered by the Facilitator for the developer, 2026-12-04: moving `transport.key` keeps the key, so `bot1`'s enrolment stands; on a new host the developer runs `<install>/attest link-key <config>/hyalos-os/transport.key` in their own terminal and gives the output to the customer. |
| PT10 | y developer-only | trust | design.md R7; plan.md 10.2 | Re-check 1, T4: nothing kept a test-feature build out of `install`. | Answered by the Facilitator for the developer, 2026-12-04: the operations page gives the build command (`--release`, no `--features`, its own `--target-dir`, never `hyalos-os/target/release`); Slice 10 Verify item 6 greps the page for `--target-dir`; R7 and the run prose say the same. |
| PT11 | n | trust | plan.md Slice 10 run | Re-check 1, T2: the `cmp` against the repository copy of `operator.pub` is mechanism only. | The pack stands: the developer is the customer on `bot1` (S-07.6), and the evidence folder records that. |
| PT12 | n | trust | prd.md Failure modes; design.md C3 | Re-check 1, T3: clock skew, the `ledger` directory and `--minutes` had no row. | A failure row (`failed os.monitor_failed`) was added, and C3 bounds `--minutes` to 1–1440 (exit 2 otherwise). Fact output is bounded by C10's five fixed-form lines and the 30 s helper limit. |
| PT13 | n | trust | plan.md 5.3 | Re-check 1, T4: network scope of the Slice 5 tests. | 5.3 now says its tests stop before the public log, as `live_tests.rs:1454` does. |
| PE7 | y | editor | plan.md 4.4 vs design.md C6 | Re-check 1, E2: 4.4 refused a root-owned install that C6 allows (with PF9, the same from the Fact-checker). | 4.4 now refuses an owner that is neither the user nor root, and tests the owner case on the check's function. |
| PE8 | y | editor | plan.md S-03.6 vs 5.1 | Re-check 1, E2: the pipe case contradicted 5.1's regular-file rule. | The pipe case was removed; the grep (Verify command 9) now compares only the lines the slice adds, with a fixed expected output. |
| PE9–PE13 | n | editor | various | Re-check 1: S-02.9 wording, ADR-002's cite, Slice 8's C7 restatement, the component table, merge-order wording. | S-02.9 and Slice 8 C7 now match; "independent" dropped. ADR-002 is accepted and its body stands. The component table lists components, and each Files list carries its files. |
| PV11–PV21 | n | test | plan.md | Re-check 1: Slice 5 grep oracle, Slice 10 numbering and row shape, Slice 8 item 5 mapping, and repeats of PV5, PV6 and PV9. | The grep compares only added lines with a fixed expected output; Slice 10's progress row shape is stated; Slice 8 item 5 now says which command runs which test. The rest stand as in the panel pass. |
| PF9–PF12 | n | fact | various | Re-check 1, F1, F4: the `installed` range, ADR-009's quotation, parent ADR-003, the deny argument order. | `bindings.rs:119-123` cited for `installed`. ADR-009 is accepted. The parent ADR-003 line is the planning PR's. The deny form is CI's arguments in the same order. |
| PV22 | y (held: re-check 2, open) | test | plan.md Slice 8 S-03.6 engine side | Re-check 2, V6: "the engine never reads a credential" rests only on `pos:` 0, which a `pread` or a second `open` does not move. | Open after the second re-check; fixed after round 4. |
| PV23 | y (held: re-check 2, open) | test | plan.md Slice 7 S-01.9 | Re-check 2, V6: the monotonic-deadline check is a grep that cannot tell the clocks apart. | Open after the second re-check; fixed after round 4. |
| PT14–PT19, PE14–PE19, PV24–PV31, PF13–PF15 | n | various | various | Re-check 2's non-blocking findings: notary.pub pin, settings-file mode, the R8 cwd sweep reaching an operator shell, reap and stdout bounds, the KVM path in release, the customer exchange channel; C7 record/file wording, "verdict" vs outcome, S-05.8 vs ADR-013, the `--minutes` range untested, the component table, merge-order detail; rule 1 `$IDS` for another slice's IDs, rule 6 N, rule 4 pathspec, the Slice 5 grep allowed lines, 10.3 paths, `HYALOS_REQUIRE_PUBLIC_LOG`, timing tolerance, the Slice 1 dry-run guest; `hand_over` handing one descriptor, `complete`'s held check. | Resolved after round 4 (see Round 4 fixes). |
| dQ1 | y | reader | design.md C15; plan.md 10.2 | The `run_program` request's principal, resource and fields were not given, so no permit could be written. | C15 now gives the shape: principal the job's `Job`, resource a `Target` whose `name` is `program` or `effect.<kind>`, and `resource.name` testable in a `when`. 10.2 states the permit for the joint use. Prose only, by the pack's no-code rule. Checklist line proposed for trust: T9 For every policy action the pack adds, name the request's principal, resource and the attributes a permit can test. |
| aD1–aD9, bQ-M1–M9, dQ2–dQ10 | n | reader | design.md, plan.md | The nine `mermaid` fences. | Allowed by pack-format §6. |
| bQ5.1, bK4 | n | reader | plan.md Slice 5 | `Attest::from_env` requires `HYALOS_OPERATOR_TRANSPORT_KEY`, which C8 does not pass. | New 5.6: engine mode takes the transport key from `HYALOS_TRANSPORT_FD`; a hand run keeps the five-name check. |
| bQ5.4 | n | reader | design.md C8 | A memfd starts at mode 0777, which the monitor's check refuses. | C8: the engine `fchmod`s it to 0600 before sealing. |
| bQ5.5, bK7 | n | reader | plan.md 5.2 | Where the monitor's new `unsafe` calls go. | 5.2: in `live.rs` only; other files open `/proc/self/fd/<n>`. |
| bK5 | n | reader | plan.md Slice 5 Verify 3 | The command named does not print "replay identical". | Item 3 now says what the `advisories_evidence` tests check. |
| bK2, bQ6.1 | n | reader | plan.md Slice 6 Pattern | The pattern pointed at broker machinery that writes `BrokerHeld`. | Reworded to the shape of `end` and `complete` only, through C16. |
| cK1, cQ1 | n | reader | design.md Flow 4 | The diagram wrote no link after a deadline or interrupt. | It now writes `record.linked os.monitor_signalled` when a readable record exists. |
| cK4, cQ10 | n | reader | plan.md 8.1 | Slice 8 replaces 6.1, and the 6.1 test was left orphaned. | 8.1 says the 6.1 test is rewritten as the 8.1 test. |
| dK1 | n | reader | design.md R6 vs plan.md 10.1 | R6 held descriptors for the life of the step. | R6 now matches C8: dropped when the spawn returns. |
| dK2, aQ5, aK1 | n | reader | README.md, prd.md | "verdict" in the log, and M3 against ADR-013. | "outcome" throughout; M3 and S-05.8 say "readable record (ADR-013)". |
| aK3 | n | reader | design.md C15 | The schema's `approved` comment. | Slice 3 rewords it (C15). |
| PV22 | y | test | plan.md S-03.6 engine side | See above. | Fixed after this round: the test watches each credential with inotify `IN_ACCESS` while non-reading stubs run, with a positive control. |
| PV23 | y | test | plan.md S-01.9 | See above. | Fixed after this round: the wait takes the monotonic clock as a parameter, and new 7.4 freezes it to show the deadline reads it alone. |
| re-check 2 held items | n | various | various | Listed above. | The R8 sweep now takes only session leaders with no terminal; `--minutes` has test 6.7; rule 1 excludes another slice's IDs; C7's leftover wording is removed. The rest stand as recorded. |
| other reader items | n | reader | various | Defaults the contracts already settle, or minor wording. | The pack stands; each reader's default matches the contract it names. |

Editor pass on this round's diff: Editor Sonnet (Agent tool, model: sonnet, Explore) — 8 findings (0 blocking), all fixed. R6 and 10.1 now say the copies are dropped well within ADR-003's life of a step. C13 and Flow 4 now say an unreadable record is `failed os.record_unreadable` whatever the exit (ADR-013). Slice 7's clock is passed in `run_cmd/os.rs`. 5.2 and Verify 9 now agree on adopting descriptors in `live.rs`. C9 now carries 5.6. The inotify clause now matches C19. Rule 6's "unchanged" is now the merge-base figure. A stray ",." and the last "verdict" are gone.

Touched: Slices 3, 5, 6, 7, 8 and 10.

### Contradictions

| Item | Resolution |
|---|---|
| cK1 (reader): Flow 4 vs C13 | Flow 4 changed. |
| bK4 (reader): C8 vs `Attest::from_env` | 5.6 added. |
| dK1 (reader): R6 vs 10.1 | R6 changed. |
| aK1 (reader): M3 vs ADR-013 | M3 changed. |

### Citations checked

| Citation | Holds |
|---|---|
| a, b, c, d: about 110 citations across `core/`, `hyalos-os/`, `crates/xtask`, `.github/workflows/ci.yml`, `CLAUDE.md` and `docs/adr` | yes, apart from the rows below |
| `core/hyalos/src/run_cmd/mod.rs:254`, `core/hyalos/src/interrupt.rs:19-26`, `hyalos-os/monitor/src/live.rs:79`, `ledger.rs:42-45`, `main.rs:1010-1020`, `notary.rs:1302`, `runner.rs:501-511`, `live_tests.rs:1454` | partly (within a line or two) |
| `core/hyalos/src/run_cmd/os.rs`, `os_launch.rs` (made by Slices 4 and 6) | no, not yet |

## Round 5 — 2026-12-04

Two readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` (`f11959f`) with the pack copied in. The guard held for both. They read the slices round 4's fixes touched.
- Reader a read Slices 3, 5 and 6. It checked 33 citations: 27 held and 6 held in part.
- Reader b read Slices 7, 8 and 10. It checked 42 citations: 39 held, 2 held in part, and 1 did not hold (it reported `HYALOS_REQUIRE_PUBLIC_LOG` as read by no code; `hyalos-os/verify/tests/real.rs:47` reads it).

Both listed the nine `mermaid` fences, and neither found other code.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| bQ1, bX3 | y | editor | design.md C7 | C7 made a malformed `bindings` file `os.bindings_unusable`, but never said what the engine checks; it cannot use the monitor's parser. | C7 now lists the structure checks the monitor's `parse` makes (`bindings.rs:68-90`): three fields and a newline, a known kind, an absolute path, one line per kind. The place field is copied unchecked, and a bad place fails in the monitor as `os.monitor_failed`. Checklist line proposed for editor: E8 For every error code a contract gives for a malformed input, check that the pack names what is parsed and by which process. |
| aQ1–aQ9, b Mermaid | n | reader | design.md, plan.md | The nine `mermaid` fences. | Allowed by pack-format §6. |
| aQ10, aK6 | n | reader | plan.md Slice 5 | `bindings::prepare` opens the credential path today (`bindings.rs:154`), and the slice did not name the line. | Slice 5 step 2 now names it: skipped when `HYALOS_EFFECT_FD` is set. |
| bQ2, bX2 | n | reader | plan.md Slice 7 step 3 | `File::lock` blocks, but 7.2 refuses at once. | `File::try_lock` on the directory opened read-only (step 3 and C3). |
| aQ23 | n | reader | design.md C3 | The lock's place, given that ADR-009 keeps the ledger directory clean. | C3: the lock is on the directory's own descriptor, so no lock file is made. |
| aQ15, aK7 | n | reader | plan.md 3.4 | `os.policy_unavailable` called a refusal, against C16's `Admission`. | 3.4: `Forbidden(os.policy_unavailable)`, and Slice 6 ends the job `failed` with it. |
| bQ7, bX1 | n | reader | plan.md Slice 10 Verify 2 | The ceiling is 29,594, not 29,459. | The pack stands: the ceilings are planning figures, and the cap binds (Shared contract). |
| bQ8, bX6 | n | reader | plan.md Slice 10 command 19 | It said the variable is read by no code. | The pack stands: `hyalos-os/verify/tests/real.rs:47` reads it. |
| other reader items | n | reader | various | Defaults the contracts already settle, ADR bodies amended through their Status lines, or minor wording. | The pack stands. Each reader's default matches the contract it names, and an accepted ADR's body is never edited. |

Editor pass on this round's diff: Editor Sonnet (Agent tool, model: sonnet, Explore). It found 5 items, none blocking. Two were fixed: Flow 3 now ends a `Forbidden` job with its own reason, and Slice 6's S-02.4 covers `os.policy_unavailable`; Slice 8 now points to C7's definition of malformed. Three stand: ADR-004's event order is accepted text, and C13 fixes the order; the docs pages and `hyalos-os/verify` test are Slice 10's Files with no new contract; and the one-run lock is mandatory through 7.2 and R9.

Touched: Slices 3, 5, 6, 7 and 8.

### Contradictions

| Item | Resolution |
|---|---|
| bX3 (editor): C7 vs C8 on what the engine parses | C7 changed. See bQ1. |
| bX2 (reader): Slice 7 step 3 vs 7.2 | Step 3 changed. |
| aK7 (reader): 3.4 vs C16 | 3.4 changed. |

### Citations checked

| Citation | Holds |
|---|---|
| a, b: 75 citations across `core/`, `hyalos-os/`, `crates/`, `.github/workflows/ci.yml` and `CLAUDE.md` | yes, apart from the rows below |
| `core/hyalos/src/run_cmd/mod.rs:254`, `core/policy/tests/shipped.rs:114`, `core/hyalos/src/run_cmd/actor.rs:354`, `hyalos-os/monitor/src/live_tests.rs:1454`, `core/types/src/reason.rs:27`, `hyalos-os/evidence/advisories/README.md:9-13` | partly (within a line or two) |
| `HYALOS_REQUIRE_PUBLIC_LOG` | b: no, but it is read at `hyalos-os/verify/tests/real.rs:47` |

## Round 6 — 2026-12-04

Two readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` (`f11959f`) with the pack copied in. The guard held for both. They read the slices round 5's fixes touched.
- Reader a read Slices 3, 5 and 6. It checked 27 citations: 24 held and 3 held in part.
- Reader b read Slices 7 and 8. It checked 38 citations: 32 held, 4 held in part, and 2 were not checkable (planned files, and a registry read it was not allowed).

Both listed the nine `mermaid` fences, and neither found other code. This is the last round of this run.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| bQP-1 | y | editor | design.md C10, C7 | The engine checks `may_touch` against `KINDS`, which lives only in `hyalos-os/audit/src/contract.rs:32`; `core/` cannot depend on `hyalos-os/`, and the pack never said where the engine's copy comes from. Round 5's C7 fix pointed at `EFFECTS.md`, which widened the gap. | C10 now keeps the list `[1, 2]` as a constant in `run_cmd/os.rs`; new 6.8 pins it with a test that reads `contract.rs` as text. C7 points to C10. Fixed after the last round, so no reader has seen it. Checklist line proposed for editor: E9 For every list or constant the engine checks against, name the copy `core/` keeps and the test that pins it to its `hyalos-os/` source. |
| aQ-01, aK-01 | n (re-classed) | reader | prd.md S-03.6.e1, Security row | Which process holds the model and transport descriptors. | S-03.6, the criterion Slice 5 cites, already says the monitor holds each descriptor only to forward it unread. Wording tightened: S-03.6.e1 and S-03.5.e1 now give `questions` 0, and the Security row names the forwarding exception. |
| aQ-02–aQ-10, bQ-F1–bQ-F9 | n | reader | design.md, plan.md | The nine `mermaid` fences. | Allowed by pack-format §6. |
| bQ8-2, bX2 | n | reader | design.md C8 | The memfd recipe left out `MFD_CLOEXEC`, against C8's own invariant. | `CLOEXEC` added to the recipe. |
| bQ7-2, bX5 | n | trust | design.md R8 | A monitor killed before its `setsid` matched neither sweep. | R8 now also kills the process whose pid and start time are the marker's own. Checklist line proposed for trust: T10 For every sweep that finds processes by session or working directory, check the window before the process changes either. |
| bQ8-1, bX1 | n | reader | plan.md Slice 8 Outcome | Whether `bindings` is read with `may_touch` none. | Outcome now says it is not (C8). |
| aQ-11, aK-02 | n | reader | design.md §4 | Exit 0 with no record had no transition. | The transition now reads "record readable or absent". |
| other reader items | n | reader | various | Defaults the contracts already settle, ADR bodies amended through their Status lines, or minor wording. | The pack stands. Each reader's default matches the contract it names, and an accepted ADR's body is never edited. |

### Contradictions

| Item | Resolution |
|---|---|
| bX2 (reader): C8 invariant vs its memfd recipe | Recipe changed. |
| bX5 (trust): R8 vs the pre-`setsid` window | R8 changed. |
| bX1 (reader): Slice 8 Outcome vs C8 | Outcome changed. |
| aK-02 (reader): S-01.2 vs §4 | §4 changed. |

### Citations checked

| Citation | Holds |
|---|---|
| a, b: 65 citations across `core/`, `hyalos-os/`, `crates/`, `.github/workflows/ci.yml`, `rust-toolchain.toml` and `CLAUDE.md` | yes, apart from the rows below |
| `crates/policy-proof/src/lib.rs:24`, `hyalos-os/monitor/src/live_tests.rs:1454`, `core/engine/tests/image_records.rs:184`, `core/hyalos/src/interrupt.rs:19-26`, `core/types/src/snapshot.rs:424`, `hyalos-os/monitor/src/contract_tests.rs:404-405` | partly (within a line or a few) |

## Round 7 — 2026-12-04

Third run, first round. Panel pass (`references/panel.md`) before the readers, on one guarded tree of `origin/main` (`f11959f`); the guard held on every pass.
- Panel: Editor Sonnet (Agent tool, model: sonnet, Explore) — 7 findings (1 blocking); Fact-checker Sonnet — 2 (1 blocking); Test engineer Sonnet — 10 (3 blocking); Trust reviewer Opus (Agent tool, model: opus, Explore) — 9 (3 blocking). Fixed 7, held 0.
- Re-check 1: all four roles — 6 new blocking (connector and helper limits had no test hook; the monitor's model and transport reads were checked only by a grep; the install build made no kernel image) and non-blocking leftovers. All fixed.
- Re-check 2: all four roles — 4 new blocking findings, unfixed by rule (no fix after the second re-check), so they count as Blocking for this round: PT-r2a, PT-r2b, PE-r2a, PE-r2b below.
- Developer batch: one item (PT1, below), answered by the developer on 2026-12-04.

Readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree with the pack copied in; the guard held for both.
- Reader a read Slices 5, 6 and 7. It checked 28 citations: 23 held, 4 held in part, 1 named a planned file.
- Reader b read Slices 8, 9 and 10. It checked 31 citations: 28 held, 2 held in part, 1 named planned files.

Both listed the nine `mermaid` fences, and neither found other code.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PT1 | y, developer-only | trust | prd.md S-03.2 | S-03.2 promised an ungranted credential is reachable by no process the step started, but the monitor, `attest` and the tools run as the engine's user, unconfined (T1). | Developer, 2026-12-04: reword and document. S-03.2 now says the credential is handed to no process and opened by none, and that same-user processes could reach it by path; 10.1's security page must say only the guest is confined, and confining the rest is a follow-up issue. Fixed before the readers. |
| PE1, PF1, PT3 | y | editor, fact, trust | design.md C10, plan.md 6.8 | Round 6's fix gave the engine's `KINDS` as `[1, 2]`; the kinds are `NOTIFY` 0 and `CHAT` 1, and 6.8 compared a line of names against numbers. | C10 and 6.8: `[0, 1]`, the test resolving the names through `record.rs`. Fixed before the readers. |
| PT2 | y | trust | design.md C1 | A connector killed at 300 s had two codes. | `os.fetch_failed`; `os.helper_timeout` is only for the 30 s helpers; new 9.4. |
| PV1 | y | test | plan.md Slice 7 Verify 7 | Grepped `Instant::now()` while the contract passes `Instant::now`. | Grep fixed; 7.4 stays the proof. |
| PV2 | y | test | plan.md Slice 10 Verify 6 | The document greps could not fail on most of 10.2 and S-09.3. | Greps now cover the permit shape, the release path, the kernel target, run directories, the bindings edit and "same user". |
| PV3, PE3 | y | test, editor | plan.md 10.3 | The parent ADR-003 check named no file. | The grep names `docs/plans/hyalos-kernel/decisions/ADR-003-…md`; its Status line carries the amendment in this pack's PR. |
| PT-r1a | y | trust | design.md C18 | No test hook or release gate for the 30 s and 300 s limits (re-check 1). | Both are `Duration` parameters, as the deadline is; the commands pass the constants. |
| PV-r1a | y | test | plan.md Slice 5 | The monitor's model and transport reads were checked only by a grep that missed `.read(` (re-check 1). | Stub `attest` records `pos:` for each inherited descriptor, 0; grep widened; exit status stated. |
| PF-r1a | y | fact | plan.md Slice 10 | The install build made no `hyalos-kernel`; the kernel image is its own workspace (re-check 1). | The build adds the `x86_64-unknown-none` target and the kernel-image build, and copies `hyalos-kernel` into `install`. |
| PT-r2a | y | trust | design.md C16, Flow 3 | A crash between `job.ended` and `task.completed` left a task nothing completes (re-check 2, held). | `end_os_job` now writes `job.ended`, `record.linked` and `task.completed` in one write; the restart path and the held path are one write each. Checklist line proposed for trust: T11 For every pair of events written one after the other, check what a crash between them leaves. |
| PT-r2b | y | trust | design.md C5, C18 | Some helper failures (spawn failure, other exits, a signal) had no code (re-check 2, held). | New `os.helper_failed`, in the same group as the helper's `os.helper_timeout`; added to C5, C18 and the Slice 4, 8 and 9 code lists. |
| PE-r2a | y | editor | design.md C10 vs C18 | The engine's own 30 s kill of `task-kernel task` was both `os.facts_unreadable` and `os.helper_timeout` (re-check 2, held). | C10 carves out that kill as `os.helper_timeout`. |
| PE-r2b | y | editor | plan.md 5.4 vs Verify 9 | The widened grep fails on `live.rs`'s own test section, which 5.4 requires (re-check 2, held). | Test-section lines are allowed in the output, each listed in the progress file. |
| bQ2 | y | trust | plan.md Slice 10 | Nobody rewrites each bindings line's credential path after the move, which C7 then refuses. | The developer rewrites only the third field to `<config>/hyalos-os/<file name>`; the page gives the edit; Verify greps for it. Same as re-check 2's PT6. |
| bQ3 | y | reader | design.md C19 | Whether `attest pinned` measures raw `model.key` bytes or the parsed value; a 107-byte key plus a newline would measure 108. | C19: `pinned` takes no arguments and applies today's `credential()` parse before `pinned_credential`. Checklist line proposed for editor: E10 For every helper that reads a secret on standard input, name the parse applied before any measure. |
| a/b Q (mermaid) | n | reader | design.md, plan.md | The nine `mermaid` fences. | Allowed by pack-format §6. |
| aQ10, aC-1 | n | reader | plan.md Slice 5 step 2 | "Takes the credential" read as a read. | Now "adopts … without reading it". |
| aQ11, aC-2 | n | reader | design.md C9 | `hand_over` places one descriptor; `attest ask` needs two. | C9: one `pre_exec` in `live.rs` places both, through a high number first. |
| aQ19, aC-5 | n | reader | design.md R8, plan.md 7.3 | The 5 s wait had no clock. | A `Duration` parameter. |
| aQ18, aC-6 | n | reader | design.md Flow 3 | Flow 3 made the memfd for every admitted program. | Only when `may_touch` names a kind (C8). |
| aQ17, aC-4 | n | reader | plan.md Slice 4 Files | `os_cmd.rs` labelled Modify. | The pack stands: Slice 2 creates it. |
| other panel and reader items | n | various | various | Non-blocking hardening, drifted citations and wording. | The pack stands, or the reader's default matches the contract it names; an accepted ADR's body is never edited. |

Editor pass on this round's diff: Editor Sonnet (Agent tool, model: sonnet, Explore) — 7 findings (2 blocking), 6 fixed. Slice 2's 2.3 and Slice 6 now put `task.completed` in `end_os_job`'s one write. C1 now lists `os.helper_failed`, and C18 says only a spawn failure of `task-kernel task` is `os.helper_failed`. C18's group B list, the `attest pinned` integration row, 10.2's bindings rewrite, the 5-second wait as a parameter, and S-04.3's parse case are in. ADR-008's "anything else" stands: it is accepted text, and C18 already gave the timeout.

Touched: Slices 2, 5, 6, 7, 8, 9 and 10.

### Contradictions

| Item | Resolution |
|---|---|
| PE-r2a (editor): C10 vs C18 on the helper kill | C10 changed. |
| aC-2 (reader): C9 vs `hand_over` | C9 changed. |
| aC-6 (reader): Flow 3 vs C8 | Flow 3 changed. |

### Citations checked

| Citation | Holds |
|---|---|
| a, b: 59 citations across `core/`, `hyalos-os/`, `crates/`, `.github/workflows/ci.yml` and `CLAUDE.md` | yes, apart from the rows below |
| `hyalos-os/monitor/src/live_tests.rs:1454`, `core/engine/src/engine.rs:938-953`, `hyalos-os/monitor/src/bindings.rs:128-164` ("never reads": true of the credential, not the bindings file) | partly |
| `core/hyalos/src/os_*.rs`, `docs/operations/hyalos-tasks.md` | planned files, created by Slices 2, 4, 6 and 10 |

## Round 8 — 2026-12-04

Three readers on Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` (`f11959f`) with the pack copied in. The guard held for all three. They read the slices round 7's fixes and its Editor pass touched.
- Reader a read Slices 2, 5 and 6. It checked 46 citations: 39 held, 6 held in part, 1 not checked (the line count, which needs cargo).
- Reader b read Slices 7, 8 and 9. It checked 32 citations: 25 held and 7 held in part.
- Reader c read Slice 10. It checked 37 citations: 32 held, 3 held in part, 1 was the parent ADR-003 amendment this pack's PR makes, and 1 named planned files.

All three listed the nine `mermaid` fences, and none found other code.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| cQ10, cC3 | n (re-classed) | reader | plan.md Slice 10 Acceptance | Bare IDs (S-04.5, S-07.1, S-07.2, S-07.6, S-08.1 to S-08.4, S-09.3) named no proof, which Verify rule 1 needs. | Re-classed: Slice 10's Verify items 1 to 3 and 6 and the developer's run steps 2, 4, 6 and 7 name each ID with its proof, where an executor checks them. The Acceptance lines now name the proof too. |
| cQ11 | n (re-classed) | reader | plan.md Slice 10 | Which progress Status to keep while the developer's run is pending. | Re-classed: Suggested path steps 4 and 5 hand the run over and set `done` only once every row exists, and README rule 7 gives the Status values. Step 4 now says `in-progress` outright. |
| a, b, c mermaid | n | reader | design.md, plan.md | The nine `mermaid` fences; reader a did not class them blocking, and readers b and c did. | Allowed by pack-format §6. |
| aQ-01, aK-01 | n | editor | design.md C13 | C13 still said a "two-event write" after `end_os_job` gained `task.completed`. | C13 now names the three events. 2.3 is mandatory and already said three, so an executor could satisfy both. Same as E2 (restatements a fix left unchanged). |
| aQ-05, aK-03 | n | reader | plan.md 5.6 | "Takes the transport key" read as a read, against C9. | 5.6: forwards it unread (C9). |
| aQ-04, aK-02 | n | reader | plan.md Slice 5 Outcome | The Outcome described engine behaviour that Slices 6 and 8 build. | The Outcome now says the monitor and `attest` accept the variables, set by hand in this slice's tests. |
| bQ10 | n | reader | plan.md 7.3 | A marker with a job and no pid. | The pack stands: R8 says such a marker has nothing to kill. |
| bK1, aK-07 | n | reader | plan.md Slices 5 and 9 Verify | Rule 2's attest builds are not repeated in those blocks. | The pack stands: the Verify rules are "part of every slice's Verify". |
| cC1 | n | reader | ADR-003 vs R6 | Life of a step vs until the spawn returns. | The pack stands: R6 and 10.1 say the descriptors drop well within the life of a step that ADR-003 allows (Editor pass after round 4). |
| other reader items | n | reader | various | Defaults the contracts already settle, ADR bodies amended through their Status lines, drifted lines and wording. | The pack stands; each reader's default matches the contract it names. |

### Contradictions

| Item | Resolution |
|---|---|
| aK-01 (editor): C13 vs C16 and 2.3 | C13 changed; non-blocking, since writing the three events satisfies both. |
| aK-03 (reader): 5.6 vs C9 | 5.6 changed. |
| aK-02 (reader): Slice 5 Outcome vs Slices 6 and 8 | Outcome changed. |

### Citations checked

| Citation | Holds |
|---|---|
| a, b, c: 115 citations across `core/`, `hyalos-os/`, `crates/`, `docs/`, `.github/workflows/ci.yml` and `CLAUDE.md` | yes, apart from the rows below |
| `core/types/src/reason.rs:27`, `core/types/src/event.rs:950`, `hyalos-os/monitor/src/live.rs:76-110`, `:79`, `hyalos-os/attest/probes/advisories.sh:119`, `hyalos-os/monitor/src/live_tests.rs:1454`, `.github/workflows/ci.yml:286-298`, `hyalos-os/monitor/src/bindings.rs:128-164`, `Cargo.toml:13-14`, `hyalos-os/attest/src/main.rs:181-199`, `core/hyalos/src/run_cmd/mod.rs:254`, `core/hyalos/src/run_cmd/parse.rs:14`, connectors `progress/slice-10.md:81`, `core/engine/src/engine.rs:932-953`, `core/hyalos/src/run_cmd/mod.rs:405-410` | partly (within a few lines, or the range is right but the field sits just outside it) |
| Parent ADR-003 Status line | c: no on `origin/main`; this pack's PR amends it |
| `cargo xtask lines` baseline | a: not checked (needs cargo); the Fact-checker recounted 28,594 by the counting rules in round 7 |

## Result

Pass after 8 round(s) (2 in this run). Round 8 had no item classed Blocking; its non-blocking fixes are in the pack.

### Checklist proposals

- V7 (Test engineer): For each Verify rule that loops over IDs, name an ID in the pack that the loop cannot pass on a correct build.
- E10 (Editor): For every helper that reads a secret on standard input, name the parse applied before any measure.
- T11 (Trust): For every pair of events written one after the other, check what a crash between them leaves.
- E9 (Editor): For every list or constant the engine checks against, name the copy `core/` keeps and the test that pins it to its `hyalos-os/` source.
- T10 (Trust): For every sweep that finds processes by session or working directory, check the window before the process changes either.
- E8 (Editor): For every error code a contract gives for a malformed input, check that the pack names what is parsed and by which process.
- E7 (Editor): For every rename or move of a path the pack describes, check that each use of the new path comes after the move in every flow and criterion.
- F8 (Fact-checker): For every failure-mode row that says an existing component refuses, quote the code that refuses.
- T7 (Trust reviewer): For every wait on an outside process, name its bound and the code given when the bound passes.
- T9 (Trust reviewer): For every policy action the pack adds, name the request's principal, resource and the attributes a permit can test.
- T8 (Trust reviewer): For every crash-recovery record the pack writes, name each window between the events it guards and the record's write, and what recovers a crash in that window.
