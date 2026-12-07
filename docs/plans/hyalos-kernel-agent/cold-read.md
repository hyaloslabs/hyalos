# Cold read

| | |
|---|---|
| **Model** | Haiku (Agent tool, model: haiku, Explore) |
| **Input** | Pack path and repository read access only; no conversation context |
| **Rounds** | 10 |
| **Result** | COLD READ PASSED after round 10 |

## Round 1 — 2026-12-06

Reader a (Haiku, Slices 1 to 3) spot-checked 31 citations: 28 held, 2 held partly, 1 was not
opened. Reader b (Haiku, Slices 4 to 6) spot-checked 39 citations: 32 held, 6 held partly, 1 did
not hold (`hyalos-os/connect/src/osv.rs:23` is a doc comment, not the input limits). Both readers
reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. Reader
trees from `origin/main` at 5523b6a.

Panel before the readers: Fact-checker sonnet 6 findings (1 blocking), Test engineer sonnet 12 (9
blocking), Editor sonnet 12 (0 blocking), Trust reviewer opus 6 (2 blocking). Re-check 1: Editor,
Fact-checker, Test engineer, Trust reviewer — 21 findings (3 blocking) | checked 31, held 0.
Re-check 2: Editor, Fact-checker, Test engineer, Trust reviewer — 20 findings (2 blocking) | checked
14, held 2 (PV17 blocking, PF13 blocking and developer-only). Panel run by the Facilitator's
dispatches; each role on its own card.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PF13 | y, developer-only | fact | design.md §1, plan.md line ledger, context.md §2.8 | The schema move saves about 120 lines, not 170; supply about 330 against about 380 added, so Slice 5 would stop. F6. | Developer, 2026-12-06: Slice 1 removes at least about 430, sweeping beyond §2.8, and stops for the developer below that. New pack ADR-010 amends ADR-009; ledger, Slice 1, design §1 and R1 and context §2.8 brought into line. |
| PV17 | y | test | plan.md Slices 3, 4, 5 Verify | The fixture's "no removed line" check fails on a correct append (the comma line). V1, V6. | Replaced by `jq` data compares: the old entries are an identical prefix, and the entry count is 7, then 8. |
| PF1 | y | fact | plan.md Slice 2; design.md §2.3 | The helper needed `libc` under `forbid(unsafe_code)` with an unchanged lockfile. F4. | Fixed before the readers: std-only look, open, compare device and inode; owner compared with the setup directory's owner. |
| PT1 | y | trust | plan.md Shared contract; design.md §2.3 | How the helper finds its binaries. T1, T4. | Fixed before the readers: beside its own executable, with `install_safe`'s rule. |
| PT2 | y | trust | plan.md Slice 6 | Who handles the proof's credential. T2, T5. | Fixed before the readers: the developer exports it and launches the workflow. |
| PV1–PV7, PV10, PV11, PV13 | y | test | plan.md Verify sections | Checks that could not fail. V1, V6. | Fixed before the readers: named tests, counts and anchored greps. |
| PF7, PF8 | y | fact | design.md §1; plan.md Slice 3 | The input-schema-only move paid too little; a second cancel test breaks. F3, F6. | Fixed before the readers: both schemas move; the second test is named. |
| aQ1 | y | test | plan.md Slice 1, 1.6 and Suggested path | How a wrong hand-written fixture is corrected before the first-commit check. | The first commit is pushed alone and its CI result recorded; on failure it is amended and force-pushed before any later commit. Verify adds `gh run list --commit`. Checklist line proposed for test: **V7** A fixture written by hand names how a wrong one is corrected before the check that pins it. |
| aQ2 | y | reader | plan.md 3.2; design.md §2.1, §2.3 | Who removes a start entry left by a runner that died before `task.created`. | The runner removes its own on every exit path; the next start removes one older than 390 s with no `task.created`. Test `local_3_2_a_stale_start_entry_is_removed`. |
| aQ3 | y | editor | prd.md S-02.3.e1; design.md R8 | "No further command" against the reboot case. | S-02.3.e1 now says no further command from the operator or customer, and that after a reboot the next server start or status read picks it up. Checklist line proposed for editor: **E7** Every "with no further command" promise names its exceptions where the risks state them. |
| aQ4 | y | fact | plan.md Slice 6; context.md §1 | The spike's workflow exists only on bot1 and the pack gave no way to read it. | Context §1 and Slice 6 name both files on bot1 and the read-only `ssh hivrr-bot cat` command; a stop if either file holds a credential value. Checklist line proposed for fact: **F8** Every file the pack says to copy or follow is in the repository, or the pack gives the command that reads it. |
| bQ10 | y | fact | plan.md Slice 6 | Same as aQ4. | See aQ4 (F8). |
| aQ5, bQ1 | n | reader | context.md §4 | A bash fence not under a Verify heading. | Re-classed non-blocking: the context template's §4 is that file's verify section (spec Phase 2: "§4 gives the exact verify commands"). |
| aQ6, aQ7, bQ2–bQ9 | n | reader | design.md and plan.md Mermaid fences | Diagram fences read as code. | Re-classed non-blocking: pack-format §6 allows `mermaid` for diagrams. |
| aQ8, bQ18 | n | fact | plan.md line ledger | The target was above the supply. | See PF13. |
| aQ9 | n | editor | design.md §1 Repository ADRs | Three ADRs against the plan's four. | Design lists 0155 to 0158 as the plan does. Checklist line proposed for editor: see aQ3 (E7); no new line. |
| aQ10 | n | reader | ADR-005; design.md §2.3 | ADR-005's wording against the design's check. | Stands: design §2.3 says how it reads ADR-005. |
| aQ11 | n | reader | design.md DR4; prd.md S-05.3.e2 | No recovery after `--again`. | The operations page says the operator cancels and the agent starts again. |
| aQ12 | n | editor | prd.md Non-goals | "Cancels" against the agent's stop. | Non-goal reworded: nothing cancels for the operator or the customer; the agent may stop its own task. |
| aQ13 | n | reader | design.md §5 Start | The flow read `hyalos_task` from the log. | The server reads it from the start document. |
| aQ14, bQ21 | n | reader | design.md §2.3 | Owner reference for the sibling check. | Stands: the directory's owner or root, relying on core's check. |
| aQ15, bQ13 | n | reader | plan.md Slice 1 Files | The schema file's name. | `core/hyalos/tools.json`, in every slice. |
| aQ16 | n | reader | plan.md Shared contract | No record that the helper name was settled. | Noted as settled at the slice checkpoint, 2026-12-06. |
| aQ17 | n | editor | design.md §2.1 COMMANDS | One step against two slices. | Design says 7 in Slice 3 and 8 in Slice 4. |
| aQ18, bQ11 | n | reader | plan.md Slice 6 | What the operator sees when the example's node gives up; the poll shape. | Poll every 30 s, at most 120 polls, parse `hyalos status --json`; the Archon page says the task keeps waiting and is cancelled by the operator or agent. |
| aQ19 | n | editor | prd.md S-02.6.e2; README GT5 | "A task the agent's server did not start" against GT5. | S-02.6.e2 now names a task id that is not an agent-started hyalOS task. |
| bQ12 | n | reader | plan.md Slice 6 Verify | Key paths on bot1. | The developer names them in the progress file. |
| bQ14 | n | reader | design.md §2.1 `pass_authorisation` | A second identical identifier. | Refused `os.authorisation_given` too. |
| bQ15 | n | reader | design.md §2.1 | `pass_authorisation`'s output schema. | `{task, waiting_on}`. |
| bQ16 | n | reader | plan.md Slice 4 Pattern | The identifier check is a local closure. | The new code repeats it; the progress file records the line. |
| bQ17, bQ19, bQ23 | n | reader | plan.md Slices 4, 5 | Description text; the split's signatures; feature names. | The readers' defaults stand. |
| bQ20 | n | reader | design.md §2.4 | The ledger lock's retry cadence. | 500 ms. |
| bQ22 | n | reader | design.md §1 | Pack and repository ADR numbers look alike. | New repository ADRs cite "pack ADR-00N". |
| PT9 | n | trust | plan.md 5.2 | The engine test cannot show the runner maps Unsigned to Failed. T3. | Held at re-check 2; now a runner-level test `local_5_2_the_agent_path_maps_unsigned_to_failed`. |
| PV18, PV20–PV22 | n | test | plan.md Slices 2, 3, 6 Verify | Weak greps and missing cases. | Adopted: four sibling-binary tests, the feature clippy line, the replay sub-case grep, the wait-node status grep. |
| PE7–PE11 | n | editor | design.md, plan.md | Wording left behind by fixes. | Adopted. |
| PF14, PF15 | n | fact | context.md §2.8; design.md §2.3 | Two ranges; the `bindings` wording. | Ranges `:261-392` and `:792-810`; `bindings` uses `libc::O_NOFOLLOW` and `& 0o022`. |

### Contradictions

| Item | Resolution |
|---|---|
| aC1 (editor): prd Non-goals against S-02.6 and DN6 | Non-goals changed (see aQ12). |
| aC2, bK2 (editor): design R1 "about 460 added" against §1 "about 380" | R1 now says about 460 before the helper shrink, about 380 after. |
| aC3, bK1, bK6 (fact): the target against the supply | See PF13; ADR-010. |
| aC4 (editor): three repository ADRs against four | See aQ9. |
| aC5 (reader): ADR-005 against design §2.3 | Stands (see aQ10). |
| aC6 (editor): R8 against S-02.3.e1 | See aQ3. |
| aC7 (reader): S-05.3.e2 against DR4 | Stands; the operations page gives the recovery (see aQ11). |
| aC8 (reader): spec/Job.tla already allows the widened cancel; the engine does not | Plan 3.4 notes the engine catches up to the spec. |
| aC9 (editor): design COMMANDS in one step against two slices | See aQ17. |
| aC10 (reader): the pack's `s_02_8_e1_` against an existing `engine_s_02_8_e1_…` | The pack's tests use the prefix `agent_s_02_8_e1_`. |
| bK3 (reader): "seven commands" against `COMMANDS` of six | Says six pairs plus `stop`. |
| bK4 (reader): the example's 60-minute node against the task's unlimited wait | Stands; the Archon page says the task keeps waiting (see aQ18). |
| bK5 (reader): the helper's owner rule against `install_safe`'s `user` | Stands (see aQ14). |

### Citations checked

| Citation | Holds |
|---|---|
| a `core/hyalos/src/mcp_cmd.rs:393` | partly (the tool vector starts at 397) |
| a `core/hyalos/tests/os_mcp.rs:156-222` | partly (its name collides; see aC10) |
| a `core/hyalos/src/tools_cmd.rs:19-26`, `:34-50`; `mcp_cmd.rs:52`, `:485-505`, `:1023-1028`; `mcp/mod.rs:73-79`; `tests/mcp.rs:941-963` | yes |
| a `core/engine/src/state.rs:778-785`; `engine.rs:601`; `os_launch.rs:36`, `:40`, `:50-58`, `:60-66`; `runs.rs:40`, `:343`; `os_settings.rs:85-104` | yes |
| a `run_cmd/os.rs:79-94`, `:169`, `:428`; `release.rs:121`; `os_cmd.rs:115-139`; `workflow_run.rs:29`; `event.rs:17`; `xtask/src/main.rs:28` | yes |
| a `hyalos-os/notary/src/bin/notary.rs:237-248`; `attest/tests/notary.rs:1035`; `connect/src/bin/hyalos-source-osv.rs`; `connect/Cargo.toml`; `hyalos-tasks.md:183`, `:212`; ADR README `:170`; ADR-0025, ADR-0029; `spec/Job.tla:235-241` | yes |
| a CLAUDE.md, CODEOWNERS, `hyalos-os/review/scope.toml` | not opened |
| b `run_cmd/os.rs:92` | partly (a closure in `parse_args`; see bQ16) |
| b `runs.rs:40` | partly (90 s; the 390 s is the sum) |
| b `tools_cmd.rs:19`, `:31` | partly (see bK3) |
| b `core/hyalos/src/mcp/` at 931 | partly (not recounted) |
| b `docs/operations/mcp.md:22-34`, `:102-146`; `os_launch.rs:50-58` | partly (not read in full) |
| b `hyalos-os/connect/src/osv.rs:23` | no (a doc comment, not the limits; non-blocking, no contract rests on it) |
| b `mcp_cmd.rs:460-474`, `:1033`, `:52`; `engine.rs:1252`, `:1272`; `run_cmd/os.rs:230-231`, `:387`; `os_launch.rs:36`, `:40`; `os_settings.rs:85-104`; `state.rs:748-756`, `:778-785` | yes |
| b `tests/mcp.rs:956-963`; `os_fixture/mod.rs:80-84`, `:424-471`; `attest/tests/notary.rs:1035`; `tools_cmd.rs:292-311`; `cancel.rs:311-341`, `:537`; `spec/Job.tla:235-241`; `xtask/src/main.rs:28`, `:36` | yes |
| b `event.rs:17`; `mcp/mod.rs:73-79`; `runs.rs:343`, `:412`, `:455`; `hyalos-tasks.md:9`, `:183`, `:212`, `:217`; `os_cmd.rs:145-171`; `release.rs:121-157`; ADR README `:170`; ADR-0154 Status; the files the pack creates are absent | yes |

## Round 2 — 2026-12-06

Reader a (Haiku, Slices 1 to 3) spot-checked 31 citations: 27 held, 4 held partly. Reader b (Haiku,
Slices 4 to 6) spot-checked 43 citations: 39 held, 4 held partly. Both again reported the Mermaid
fences and context.md §4's bash fence as code; no other code was found. Reader trees from
`origin/main` at 5523b6a. Editor pass on round 1's diff: Editor sonnet — 4 findings (1 blocking),
all fixed before the readers (PE12 to PE15; PE13 left as ADR-010 is accepted, its figures stated
in context §2.8 and the plan).

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PE12 | y | editor | prd.md S-02.6.e2 | The reworded Given made a fix-issue stop look refused. | Fixed before the readers: an unknown id or an operator-started hyalOS task is refused; a fix-issue task keeps today's stop. |
| PE14, PE15 | n | editor | prd.md S-04.1; design.md §2.3 Start lock | Unqualified "cancels"; the stale sweep missing from the lock row. | Fixed before the readers. |
| PE13 | n | editor | ADR-010 Options | "About 50 more" against the 100 the target needs. | Stands: ADR-010 is accepted; context §2.8 and the plan state the figure. |
| bQ1 | y | reader | design.md §2.3, §2.4; plan.md Slice 4 stop | `resume_if_stopped` returns before a hyalOS task, and the pack forbade changing the gate. | `resume_if_stopped` gains a hyalOS branch before the gate; `Runs::request` stays unchanged; the stop condition says so. |
| bQ2 | y | fact | design.md §2.4; plan.md Slice 5 | Admission needs `may_touch`, which only `prepare` gives (run_cmd/os.rs:155, :167). | Order is restart, prepare, admit (Unsigned returns to waiting), start, admit again (Unsigned fails the job), credentials, monitor, end. Checklist line proposed for fact: **F9** Every ordered list of existing calls is checked against each call's inputs. |
| aQ15 | y | trust | design.md §2.3; plan.md Slice 2; ADR-005 | The helper's owner rule differed from ADR-005 and `install_safe`. | The helper reads its effective uid from `/proc/self/status` and applies `install_safe`'s rule with that uid; ADR-005 holds as written. Checklist line proposed for trust: **T7** A check the pack says mirrors an existing one uses the same principal as that one. |
| aQ1–aQ9, bF1–bF9 | n | reader | design.md, plan.md, context.md fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| aQ10 | n | reader | plan.md Slice 1 | 430 cannot be met from the named candidates alone. | Re-classed non-blocking: the developer chose the sweep and the stop in round 1 (ADR-010). |
| bQ3–bQ14, aQ11–aQ24 | n | reader | various | Defaults and wording. | Adopted as listed in the round's resolutions: the status rule for an agent stop, the authorisation file's creation, the 30-minute deadline parameter, the developer pasting the proof's output, the bot1 alias, the wait-node check by reading, the guest path, the sweep only after the helper, the tools.json shape, the helper's own fetch limit and argument orders, two more 2.1 tests, the duplicate scan, the simulator invariant, the failure-mode citation, task names on the operations page. |

### Contradictions

| Item | Resolution |
|---|---|
| bC1 (reader): `Runs::request` never accepts the document, yet resume must | See bQ1. |
| bC2 (editor): "reading never starts a run" against R8 | The invariant now says a read may resume a stopped runner. |
| bC3 (fact): the mandatory order against `may_touch` | See bQ2. |
| bC4, aC3 (editor): 330 against 202 + 120 | The supply is about 322; the sweep needs about 108. |
| bC5 (editor): any next start against only one past the helper | Only a start past the helper sweeps. |
| bC6, aC1, aC2 (trust): ADR-005 and `install_safe` against the design's owner | See aQ15. |
| bC7 (reader): two `task` lines | The design says which is which. |
| bC8 (reader): `cancelled` against `list_tasks`' `completed` | Stands; mcp.md says so. |
| bC9 (test): the unscoped status grep | Replaced by reading the wait node. |
| aC4 (editor): the line table against item 1 | The table marks the setup reader as leaving core. |
| aC5 (reader): strictly below against at or below | Stands: Slice 1's 29,091 target makes it moot. |
| aC6 (editor): the failure mode cites S-03.4 | Cites the Reliability NFR and plan 3.1. |
| aC7 (reader): `output_schema` is an `Option` | A missing `outputSchema` is `None`. |

### Citations checked

| Citation | Holds |
|---|---|
| a `core/hyalos/src/mcp_cmd.rs:393`; `os_settings.rs:96-104`; `mcp/mod.rs:73-98` | partly |
| a `tools_cmd.rs:19-26`, `:34-50`; `state.rs:160`, `:744-747`, `:778-785`; `notary.rs:237-248`; `monitor/src/live.rs:261-263`; `run_cmd/os.rs:79-94`; `os_launch.rs:36`, `:40`; `runs.rs:40`, `:412-420`; `os_settings.rs:85-93`; `xtask/src/main.rs:28`; `core/hyalos/src/mcp/` 931; trusted core 29,521; `tests/mcp.rs:941-963`; `mcp_cmd.rs:52`; `cancel.rs:311-341`, `:537-538`; `spec/Job.tla:235-241`; `hyalos-tasks.md:9`, `:212`; `workflow_run.rs:29`; `os_cmd.rs:115-139`; `hyalos-source-osv.rs:1-5`; the `fn code` copies; `CLAUDE.md:11` | yes |
| b `os_fixture/mod.rs:424-471`; `os_launch.rs:50-58`; `ci.yml:378`; `hyalos-tasks.md` step 5 | partly |
| b `runs.rs:40`, `:114-115`, `:343`, `:416-420`; `state.rs:160`, `:744-746`, `:778-785`; `run_cmd/os.rs:92`, `:155`, `:167`, `:169`, `:230-231`; `tests/mcp.rs:941-963`; `os_mcp.rs:156`; `os_fixture/mod.rs:80-84`; `mcp_cmd.rs:332-336`, `:460-474`, `:483-506`, `:770-780`, `:1005`, `:1033`; `mcp/mod.rs:73-79`; `workflow_run.rs:29`; `os_launch.rs:36`, `:40`; `os_cmd.rs:136-138`; `os_settings.rs:85-104`; `engine.rs:601`, `:1252`; `os_programs.rs`; `notary.rs:237-248`; `attest/tests/notary.rs:1035`; `os_run.rs:11`; `ci.yml:171-175`, `:386-406`; `hyalos-tasks.md:9`, `:212`, `:217`; `mcp.md:22-34`, `:102-146`; ADR README `:170`; `tasks/advisories/packages`; `xtask/src/main.rs:28`, `hyalos.rs:17` | yes |

## Round 3 — 2026-12-06

Reader a (Haiku, Slices 1 to 3) spot-checked 50 citations: 44 held, 5 held partly, 1 did not hold
(context.md §2.8's grep claim for `reevaluate_hold`). Reader b (Haiku, Slices 4 to 6) spot-checked
33 citations: 30 held, 2 held partly, 1 did not hold (`core/hyalos/tools.json`, which Slice 1
creates). Both again reported the Mermaid fences and context.md §4's bash fence as code; no other
code was found. Reader trees from `origin/main` at 5523b6a. Editor pass on round 2's diff: Editor
sonnet — 2 findings (0 blocking); PE16 fixed, PE17 left (ADR-010 is accepted; its Decision stands).

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1 | y | editor | design.md §1 Line budget | The table's rows summed to about 431 staying in core, against 380, because the start's 50 that left for the helper were still counted. | `os_agent.rs` is 150 (start 20); the total reads about 410 listed, about 380 staying (sum 381). Checklist line proposed for editor: **E8** Every table of estimates sums to the figure the text gives. |
| bQ1 | y | fact | design.md §2.2, §2.5; plan.md 5.1 | A refusal from `prepare` or a forbidden first admission comes before any job, yet ended "a started job". | The runner writes `task.completed` with no job and a `task-<id>.refused` reason file; the status reads ended failed with that reason; `Forbidden` is mapped at both admissions. See bQ2 in round 2 (F9). |
| bQ2 | y | editor | design.md §2.2 against §4 | An agent stop during a run read `cancelled` and `failed run.interrupted`. | It reads `completed`, ended failed `run.interrupted`; `cancelled` is only for an end with no job. See aQ3 in round 1 (E7). |
| bQ3 | y | reader | design.md §2.3; plan.md Slice 4 | A malformed authorisation file blocked a new one yet counted as absent. | Written to a tmp file, synced, hard-linked into place; a malformed file is replaced; test `local_4_3_a_malformed_file_is_replaced`. |
| bQ4 | y | trust | plan.md Slice 6 | No fallback if the spike files cannot be read over SSH. | A stop: the developer pastes both files into the progress file. See aQ4 in round 1 (F8). |
| aQ2–aQ2.9, bQ5–bQ7 | n | reader | design.md, plan.md, context.md fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| aQ5 | n | reader | plan.md Slice 1 | No candidates named for the sweep. | Re-classed non-blocking: ADR-010's stop below 430 is the rule. |
| aQ3, aQ4, aQ6–aQ13, bQ8–bQ13 | n | reader | various | Defaults. | Adopted: `EngineTools::new` returns a `Result`; the fixture omits an absent `outputSchema`; the setup file's owner is the helper's uid, not root; a 30-second facts limit; `packages` from `inputs`; `Launcher::start_os`; `runs::lock` for the start lock; the identifier passed unchanged; absolute key paths; `failed` terminal for the wait node; `stands` from `state.programs()`; the agent path's own 30-minute `Stop`; Slice 4's preflight records `tools.json`. |

### Contradictions

| Item | Resolution |
|---|---|
| aX1 (editor): ADR-010's supply against the plan's 282 | Stands: ADR-010 is accepted and its Decision (430, stop below) holds; context §2.8 and the plan state the corrected supply. |
| aX2 (editor): the line table against 380 | See aQ1. |
| aX3 (fact): the `reevaluate_hold` grep claim | context §2.8 says no production caller and names each `src` line. |
| aX4 (trust): a root-owned setup file | Refused: the owner must be the helper's own uid. |
| aX5 (editor): Slice 3 cited S-02.6.e2 for the stop | Cites S-02.6.e1. |
| aX6 (reader): `list_tasks` shows `completed` | Stands; design and mcp.md say so. |
| aX7 (reader): the `start_os_job` doc comment | Slice 5 updates it. |
| bC1, bC2, bC3 | See bQ1, bQ2, bQ3. |
| bC4 (editor): S-07.1.e1's terminal status | Reads `completed` with the outcome `succeeded`. |

### Citations checked

| Citation | Holds |
|---|---|
| a context.md §2.8 `reevaluate_hold` grep claim | no (fixed, aX3) |
| a `os_launch.rs:51-55`; `os_settings.rs:99-104`; `hyalos-source-osv.rs:1-4` as the identity; `os_mcp.rs:156-222` pinning names; the trusted-core count | partly |
| a `os_launch.rs:36`, `:40`, `:50-58`, `:60-66`, `:71-81`; `os_settings.rs:85-93`; `state.rs:160`, `:744-756`, `:778-785`; `runs.rs:40`, `:74`, `:343`, `:412-420`; `run_cmd/os.rs:92`, `:125`, `:167-168`, `:387`, `:395-396`; `os_cmd.rs:136`, `:138`; `hyalos-source-osv.rs:1-5`; `tests/mcp.rs:941-963`; `mcp/mod.rs:73-79`; `workflow_run.rs:29`; `mcp_cmd.rs:52`, `:259-261`, `:330-340`, `:397`, `:1005`, `:1023-1028`; `tools_cmd.rs:19-26`, `:292-311`; `cancel.rs:312`, `:538`, `:569`; `spec/Job.tla:235-241`; `policy/src/cedar.rs:241-331`; `policy/tests/cedar.rs:56-77`; the six `fn code`; `hyalos-tasks.md:36`, `:40`, `:212`; `hyalos.rs:17`; ADR README `:170`; `tasks/advisories/packages`; `Cargo.toml:18-19`; `CLAUDE.md:53`; `ci.yml:274-285`; `core/hyalos/src/mcp/` 931 | yes |
| b `core/hyalos/tools.json` | no (Slice 1 creates it; bQ13) |
| b `state.rs:160`; `os_mcp.rs:156` | partly (off by one) |
| b `run_cmd/os.rs:92`, `:137-138`, `:153`, `:158`, `:167-169`, `:230-231`, `:407-425`; `mcp_cmd.rs:52`, `:460-474`, `:986`, `:1033`; `mcp/mod.rs` `task_fields`; `tests/mcp.rs:956-963`; `os_fixture/mod.rs:80-84`, `:424-471`; `state.rs:778-785`; `engine.rs:601`, `:1024`, `:1252`, `:1272`; `runs.rs:40`, `:343`, `:412-420`; `os_launch.rs:40`, `:60-66`; `os_settings.rs:99-104`; `tools_cmd.rs:292-311`; `os_run.rs:11`; `hyalos-tasks.md:9`, `:212`, `:217`; `mcp.md:22-34`, `:102`; `attest/tests/notary.rs:1035`; `hyalos.rs:17`; `ci.yml:171-175`, `:297`; ADR-0154 and the README row form; `crates/world/src/bin/sim.rs` | yes |

## Round 4 — 2026-12-06

A new run of cold-read (cap 3 rounds), opened with a fresh panel pass (Fact-checker, Test engineer and Editor on Sonnet, Trust reviewer on Opus) and one re-check by all four. Reader a (Haiku, Slices 1 to 3) spot-checked 45 citations: 41 held, 4 held partly, none failed. Reader b (Haiku, Slices 4 to 6) spot-checked 31: 29 held, 2 held partly. Both again reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. Reader trees from `origin/main` at 5523b6a. Editor pass on round 4's diff: Editor sonnet — 2 findings (0 blocking), both fixed (PE9, PE10).

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PF1 | y | fact | plan.md 3.4; design.md §2.4 | `only_a_held_task_can_be_cancelled`'s `released` case (an open task with no job) is accepted by the widened rule. | Fixed before the readers: the `open` and `released` cases move into `local_3_4_an_open_task_with_no_job_is_cancelled`; the old test keeps `done`. |
| PV1 | y | test | plan.md 3.1 | The resume test passed with no resume. | Fixed: `local_3_1_a_killed_runner_is_resumed_and_honours_a_cancel` (lock held again; a later cancel honoured within 3 polls). |
| PV2 | y | test | plan.md 5.2 | No seam reached the revoke windows between admissions. | Fixed: a pure (stage, admission) mapping tested per pair, a discard-and-release test, and `drive`'s `after_start` hook for an end-to-end revoke after the job started. |
| PV3 | y | test | plan.md 5.1, 5.3 | Forbidden at the second admission and the `os.busy: job` retry had no test. | Fixed: the mapping test and `local_5_3_a_busy_job_is_retried_and_the_status_stays_waiting` (a zombie stand-in as os_run.rs's `engine_7_3_…` uses). |
| PV4 | y | test | plan.md 4.3, 5.4 | The malformed authorisation file was half tested. | Fixed: read-side and runner-side tests, with a positive control. |
| PV5 | y | test | plan.md 3.2 | The stale sweep had no test that it keeps what it should. | Fixed: young, task-naming, locked and refused-before-helper entries each kept. |
| PT1–PT4, PV6–PV14, PE1–PE8, PF2–PF8 | n | panel | various | Non-blocking panel findings. | Adopted: the sweep's clock (mtime against the system clock); a setuid run refused; a "waits on a leftover job" status; the credential test in a child process; the line split 140/101/140; the runner order with the rename and `job` marker; `pub(crate)` visibility; `MAX_TASKS` pinned in `tools.json`; ledger note on ADR-010's figures; the Archon config key recorded from bot1; and others. |
| bQ5 | y | editor | prd.md NFR; design.md §2.2 | A cancelled end carried no reason, against "every end carries a reason code". | The status reads `cancelled (operator, <reason>)` (the reason `task.cancelled` already carries) or `cancelled (agent)`; the NFR reads "Every failed end carries a reason code, and a cancelled end names who ended it." Checklist line proposed for editor: **E9** Every status the design defines is checked against each NFR it must meet. |
| aF1–aF9, bQ1–bQ3 | n | reader | design.md, plan.md, context.md fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| bQ4 | n | reader | plan.md Slice 6 | The spike files are on bot1. | Re-classed non-blocking: Slice 6's stop condition (the developer pastes them) answers it. |
| aS1-Q1–aS3-Q4, bQ6–bQ13 | n | reader | various | Defaults. | Adopted: the rename loop gains `os`; the spec is unchanged for a task ended with no job, with a stop if `spec` or `sim` fails; the start lock retried for at most 30 s then `os.busy: lock` (330 s plus 30 s stays inside the `Launcher`'s 390 s); `TaskNotHeld`'s new text; the helper's exit and stdout form; `waiting_on` after an identifier; `drive`'s inputs. |

### Contradictions

| Item | Resolution |
|---|---|
| bX3 (editor): Slice 4 proved `job_result`'s waiting answer, which Slice 5 added | Blocking. Slice 4 widens `task_id`, so `job_result`'s waiting and cancelled answers are Slice 4's; Slice 5 adds the ended answer. Checklist line proposed for editor: **E10** A slice's Acceptance uses only behaviour that slice or an earlier one builds. |
| bX1 (editor) | See bQ5. |
| bX2 (reader): `list_tasks` shows `completed` | Stands; mcp.md says so. |
| aC1 (editor): ADR-010's supply | Stands: the plan's ledger note replaces its figures. |
| aC2, aC3 (reader): ADR-008's 460, ADR-005's owner | Stand: design §1 (R1) and §2.3 reconcile each. |
| aC4 (editor): the fixture "does not change" | Reworded: later slices change it only as their Contracts say. |
| aC5 (fact): the rename loop has no `os` | Adopted: it gains `os`. |
| aC6 (fact): the spec's `Complete` needs a job | Adopted: see aS3-Q4 above. |
| aC7 (reader): `git show main:` before Slice 1 merges | Noted in Verify. |

### Citations checked

| Citation | Holds |
|---|---|
| a `core/policy/tests/cedar.rs:56-77`; `core/policy/src/cedar.rs:241-331`; `runs.rs:228-232` (no `os`); `docs/adr/README.md:170` | partly |
| a `os_launch.rs:36`, `:40`, `:50-58`, `:60-66`; `os_settings.rs:85-93`, `:99-104`; `runs.rs:40`, `:194-207`, `:219`, `:343`, `:412-420`, `:455`; `run_cmd/os.rs:92`, `:125`, `:148-151`, `:395-396`; `os_cmd.rs:115-139`; `mcp/mod.rs:73-79`, `:718-719`; `mcp_cmd.rs:58`, `:260`, `:334`, `:792-810`, `:897-937`, `:1005`; `tests/mcp.rs:956-963`; `tools_cmd.rs:19-26`, `:292-311`; `state.rs:160`, `:778-785`; `cancel.rs:311-341`, `:537-580`; `spec/Job.tla:235-241`; `hyalos-source-osv.rs:1-5`; `xtask/src/hyalos.rs:17`; `xtask/src/main.rs:479-491`; the six `fn code`; `hyalos-tasks.md:212`; `ci.yml:378`; `workflow_run.rs:29`; `CLAUDE.md:11-12` | yes |
| b `os_run.rs:1249-1263`; `os_cmd.rs:144` | partly |
| b `mcp_cmd.rs:52`, `:467-474`, `:1005`; `tests/mcp.rs:954`; `state.rs:160`, `:744-746`, `:778-785`; `run_cmd/os.rs:92`, `:145`, `:161-167`, `:209`, `:226-231`, `:268`, `:351`, `:407`, `:429-446`; `mcp/mod.rs:718-719`; `runs.rs:40`, `:343`, `:412-420`; `os_launch.rs:36`, `:40`, `:146`; `os_fixture/mod.rs:80-84`; `notary.rs:1035`; `engine.rs:1024`, `:1250-1251`; `tools_cmd.rs:19-26`; `hyalos-tasks.md:9`, `:212`, `:217`, `:236-248`; `spikes/92/README.md:46`; `workflow_run.rs:29`; ADR README `:170` | yes |

## Round 5 — 2026-12-06

Reader a (Haiku, Slices 1 to 3) spot-checked 30 citations: 26 held, 3 held partly, 1 did not hold (design.md R3's "about 6.5 minutes", an internal figure). Reader b (Haiku, Slices 4 to 6) spot-checked 47: 43 held, 4 held partly. Both again reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. Reader trees from `origin/main` at 5523b6a. Editor pass on round 5's diff: see Round 6.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aF1–aF9, bF1–bF9 | n | reader | fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| bQ-S6-1 | n | reader | plan.md Slice 6 | The spike's keys are on bot1. | Re-classed non-blocking: Slice 6's stop condition answers it. |
| aQ1–aQ12, bQ-S2-1–bQ-X3 | n | reader | various | Defaults. | Adopted: R3 reads about 5.5 minutes plus `START_WAIT`; the stale doc comments (`state.rs:28`, `:32`; `engine.rs:811-814`) in Slice 3's Files; `drive` passes the kept identifier as `prepare`'s `id`; the server reads `task-<id>.json`; the helper re-implements `install_safe`'s and `read_facts`'s rules with std; the wait node reads `.status` with no credential; `pass_authorisation`'s refusal order; `os_task_view`'s field set; the `os.inputs_changed` comparison; `after_start` is `FnOnce`; 6.5's two rows. aX2, aX4, bK8 and bQ-X3 stand. |

### Contradictions

| Item | Resolution |
|---|---|
| bK9 (editor): the helper's limits (Slice 2: only the connector's 300 s; design §2.4: also 30 s on `task-kernel`) | Blocking. The helper runs `task-kernel task` under its own 30 s limit and prints `os.helper_timeout`; test `local_2_5_a_slow_task_kernel_is_killed`. Checklist line proposed for editor: **E11** Each limit a design row states is restated in the slice that builds it. |
| bK1 (editor): Slice 1's Files omit three `fn code` files | Adopted: all six listed. |
| bK2 (fact): ADR-009's "seven" | context §2.8 says the seventh is test code. |
| bK3, aX1 (editor): ADR-010's supply | Stand: the ledger note. |
| bK4 (fact): 29,521 at 5523b6a against ADR-0154's 9978ff9 | context says the recount gives the same figure. |
| bK5 (editor): DR6's lead clause | Reworded: a refusal before `start_os_job_on` starts no job. |
| bK6 (editor): the authorisation file's form | Mode 600 is part of it everywhere. |
| bK7 (reader): S-04.1 "authorises" against the word check | Slice 4 says `pass_authorisation` hands over the customer's identifier and decides nothing. |
| aX3 (fact): R3's 6.5 minutes | Fixed. |

### Citations checked

| Citation | Holds |
|---|---|
| a design.md R3 "about 6.5 minutes" | no (fixed, aX3) |
| a `mcp_cmd.rs:393`; `os_run.rs:1249-1263`; ADR-0154's 29,521 at 5523b6a | partly |
| a `tools_cmd.rs:19-26`; `run_cmd/os.rs:92`, `:151`, `:169`, `:226-231`; `state.rs:159-161`, `:778-785`; `runs.rs:40`, `:194-207`, `:412-420`; `notary.rs:237-248`; `xtask/src/main.rs:28`; `os_launch.rs:36`, `:40`; `mcp/mod.rs:718-719`; `mcp_cmd.rs:52`, `:58`, `:485-505`, `:756`; `Cargo.toml:18-19`; `event.rs:17`; `os_cmd.rs:144`, `:170`; `hyalos-tasks.md:212`; ADR README `:170`; ADR-0074; `tests/mcp.rs:941-963`; `spec/Job.tla:235-241`; `tasks/advisories/packages`; `spikes/92/README.md:46` | yes |
| b `os_fixture/mod.rs:392`, `:33-38`; ADR-0154 line 7 | partly |
| b `run_cmd/os.rs:92`, `:151`, `:153-155`, `:167`, `:169`, `:209`, `:226-231`, `:268`, `:351`, `:407`; `os_launch.rs:36`, `:40`, `:146-160`; `runs.rs:40`, `:343`, `:412-420`; `os_settings.rs:85-93`, `:99-104`; `state.rs:159-161`, `:778-785`; `engine.rs:1250-1251`; `mcp_cmd.rs:52`, `:466-473`, `:1033`; `mcp/mod.rs:73-79`, `:718-719`; `tests/mcp.rs:954`; `tools_cmd.rs:17-26`, `:292-311`; `workflow_run.rs:29`; `hyalos-source-osv.rs:1-5`; `connect/Cargo.toml`; `bindings.rs:96`, `:101-102`; `notary.rs:1035`, `:259-264`; `xtask/src/hyalos.rs:17`; `os_fixture/mod.rs:80-84`; `os_run.rs:11`, `:1249-1263`; `cancel.rs:311-341`, `:537-580`; `os_programs.rs`; `hyalos-tasks.md:9`, `:36`, `:40`, `:212`, `:230`, `:236-248`; `spikes/92/README.md:46`; `CLAUDE.md`; `run_cmd/mod.rs:401`; `cedar.rs:212`; `mcp.md:40` | yes |

## Round 6 — 2026-12-06

Reader a (Haiku, Slices 1 to 3) spot-checked 42 citations: 38 held, 4 held partly, none failed. Reader b (Haiku, Slices 4 to 6) spot-checked 26: 23 held, 3 held partly. Both again reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. Reader trees from `origin/main` at 5523b6a. Editor pass on round 5's diff (before this round's readers): Editor sonnet — 4 findings (0 blocking), all fixed: PE11 (`pass_authorisation`'s refusal order puts `os.task_not_waiting` before `os.authorisation_given`, with `local_4_3_an_ended_task_answers_task_not_waiting`), PE12 (`os.inputs_changed` comes from the runner's comparison after `prepare`), PE13 (R3's sum), PE14 (Slice 3 names its doc-comment edits).

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| bQ1 | y | editor | plan.md Slice 6 | No Archon node passed the identifier, yet S-05.2 and the walkthrough said the workflow passes it. | A second example workflow, `.archon/workflows/hyalos-os-pass.yaml`, launched by the developer with the task id and the identifier; its one MCP-only node calls `pass_authorisation`. Verify counts 3 MCP-only nodes across both files. Checklist line proposed for editor: see E10. |
| aQ-01 | y, developer-only | reader | plan.md 3.4; ADR-007; prd.md Non-goals | The widened rule reaches a fix-issue task that is open with no job, against "fix-issue unchanged". | Answered by the author under the developer's standing delegation for planning questions (2026-12-06; not a security matter): the rule stays generic, as ADR-007's Decision reads; the decision stays the operator's, signed. prd Non-goals names the exception; S-03.5 is unchanged (it makes no claim about the operator's cancel). |
| aF-1–aF-9, bQ12–bQ20 | n | reader | fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| aQ-02–aQ-10, bQ2–bQ11, bQ21 | n | reader | various | Defaults. | Adopted: a hyalOS-kind lookup in `runs` for `Tools::cancel`; the helper's children's stderr is null; the guest and whole files get the setup file's link and owner checks; `EngineTools::new` returns `Result<Self, String>`; tests move to `Engine::decide_hold`; no simulator invariant changes; GT11 covers a revoke before the job; the start node's prompt carries the package lines; the guest path from the run directory; a second malformed collision answers the new `os.authorisation_unwritable`; the workflow runs as the developer's user. Others stand. |

### Contradictions

| Item | Resolution |
|---|---|
| bK3 (editor) | See bQ1. |
| aC-1, aC-2 (reader) | See aQ-01. |
| aC-3 (fact): `Tools::cancel` cannot find an agent task today | Adopted: Slice 3's `runs` lookup. |
| aC-4, aC-5, aC-6, bK2, bK4, bK5 | Stand (stated in the pack). |
| bK1 (reader): GT11 against a revoke after the job started | Adopted: the note in design §2.5 and plan 5.2. |
| aC-7 (reader): one timeout code, two triggers | Stands. |

### Citations checked

| Citation | Holds |
|---|---|
| a `runs.rs:542` (cited 543); `os_cmd.rs:144`; `cedar.rs:241-331`; `review/scope.toml:14-17` | partly |
| a `os_launch.rs:36`, `:70-90`, `:84`; `os_settings.rs:85-93`, `:99-104`; `hyalos-source-osv.rs:1-5`; `xtask/src/main.rs:28`, `:32`, `:396-408`, `:479`; `xtask/src/hyalos.rs:17`; `mcp/mod.rs:73-79`, `:615`, `:718-719`; `mcp_cmd.rs:58`, `:81`, `:260`, `:351`, `:389`, `:485-505`, `:792`, `:897`; `tools_cmd.rs:19-26`, `:116`, `:137`, `:292-311`; `workflow_run.rs:29`; `runs.rs:40`, `:194-207`, `:343`, `:412-420`; `state.rs:28`, `:32`, `:159-161`, `:778-785`; `engine.rs:811-814`; `spec/Job.tla:229-241`; `cancel.rs:311-341`, `:537-580`; `tests/mcp.rs:941-963`; `run_cmd/os.rs:125`, `:151`; `os_cmd.rs:115-139`; `Cargo.toml:18-19`; `hyalos-tasks.md:9`, `:36`, `:40`, `:183`, `:212`; `ci.yml:171-175`; `notary.rs:237-248`; `bindings.rs:96` | yes |
| b `mcp/mod.rs:615`; `run_cmd/os.rs:437`, `:446` (off by one); `ci.yml:378` (off by one) | partly |
| b `engine.rs:1024`; `run_cmd/os.rs:92`, `:169`; `runs.rs:40`, `:194`; `mcp_cmd.rs:460-474`, `:975`, `:984-986`; `tools_cmd.rs:19`, `:34`; `os_launch.rs:36`, `:146`; `mcp/mod.rs:718`; `notary.rs:237-248`, `:1035`; `os_mcp.rs:156`; `os_fixture/mod.rs:80-84`; `hyalos-tasks.md:9`, `:212`, `:236-248`; `xtask/src/main.rs:28`; `os_settings.rs:85`, `:99`; `state.rs:744-746`, `:778-785`; `tasks/advisories/packages`; ADR-0029, ADR-0152; ADR README `:170`; `CLAUDE.md:19-21`, `:25-26` | yes |

## Round 7 — 2026-12-06

A third run of cold-read (cap 3 rounds), opened with a fresh panel pass (Fact-checker, Test engineer and Editor on Sonnet, Trust reviewer on Opus) and one re-check by all four. Reader a (Haiku, Slices 1 to 3) spot-checked 29 citations: 26 held, 3 held partly. Reader b (Haiku, Slices 4 to 6) spot-checked 47: 45 held, 2 held partly. Both again reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. Reader trees from `origin/main` at 5523b6a.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PT2 | y | trust | design.md §2.4; plan.md 3.4 | The widened cancel reached a live fix-issue run between its jobs, with no defined end for its runner. | Fixed before the readers: round 6's aQ-01 answer reversed (author, under the developer's delegation): the engine accepts a held task or an open task that has had no job; `hyalos cancel` reaches a non-held task only if agent-started; prd's exception removed. Then PT5 (re-check): `Engine::cancel_task` takes `agent_started` and checks it inside each write attempt. Checklist line proposed for trust: **T7** A rule widened in the engine is checked against every live runner of each task kind it reaches. |
| PV1, PV2, PV3/PV8 | y | test | plan.md 3.5, 2.1, 6.6 | Bad start arguments, the helper's path checks and the wait script's terminal-only rule had no test that could fail. | Fixed: `local_3_5_…`; eleven, then fifteen `local_2_1_…` cases; the wait script run against a stub `hyalos` with exit codes 0, 3, 4, 5 and call counts. |
| PF1 | y | fact | plan.md 1.4 | `reevaluate_hold` is the only writer of `hold.refused`; tests depend on it. | Fixed: decided per test (deleted with the API, raw `hold.refused`, or branch removed); two replay tests keep the checks the deleted tests made (PV9, PV10). |
| PT1, PT3–PT6, PV4–PV14, PE1–PE8, PF2–PF7 | n | panel | various | Non-blocking panel findings. | Adopted: the pass step is a bash node, no model; the guest and whole files get the full check; any credential may pass (pages say so); a planted start document cannot match; `KINDS` pinned by a unit test; citations fixed. PV14: the verifier reads `inputs_hex` from the record and refuses it unless they give the task, so the customer reads the input records from the record their verifier accepted (DN3). |
| bQ3 | y | editor | plan.md Slice 6 step 4 | A leftover "stop and ask if the developer wants the input records shown" contradicted the S-05.1 proof. | Removed; step 4 says the decoded `inputs_hex` entries meet DN3 without a change to `hyalos-verify`. Checklist line proposed for editor: see E2 (a fix's restatements). |
| bQ4 | y, developer-only | editor | decisions/ADR-007; design DR1 | The command's agent-started check narrows accepted ADR-007, which the design called "read literally". | New pack ADR-011, accepted under the developer's standing delegation, amends ADR-007; ADR-007's Status line points to it; design and plan cite "ADR-007 as amended by ADR-011". |
| aQ2, aQ3, bQ1, bQ2 | n | reader | fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| aQ1 | n | reader | plan.md Slice 1 | No named sweep candidates. | Re-classed non-blocking: ADR-010's stop. |
| bQ5 | n | reader | plan.md Slice 6 | The spike files are on bot1. | Re-classed non-blocking: Slice 6's stop condition. |
| aQ4–aQ12, bQ6–bQ14 | n | reader | various | Defaults. | Adopted: the runner renames its start files before printing `task <id>`; `start_os_task` has an output schema; any first word other than `guest` or `file` is `os.task_unusable`; `KINDS` compared as integers; a wrong identifier fails at the notary once signed, and the operator may cancel before; prd Observability prose; resume reads the log and the runner's files. Others stand. |

### Contradictions

| Item | Resolution |
|---|---|
| bC1 (editor) | See bQ3. |
| bC2, aK1 (editor) | See bQ4. |
| aK5 (reader): a wrong identifier's end | Both outcomes stated everywhere. |
| aK2, aK3, aK4, bC4, bC5, bC6 | Stand, or clarified in prose (Observability; resume). |
| aK6, bC3, aK7 | Stand (ledger note; ADR-005 reconciled in design §2.3). |

### Citations checked

| Citation | Holds |
|---|---|
| a `cancel.rs:311`; `mcp_cmd.rs:393`; `run_cmd/os.rs:50` against `contract.rs:32` | partly |
| a `tools_cmd.rs:19-26`; `tests/mcp.rs:941-963`; `run_cmd/os.rs:79-94`, `:92`, `:148-151`, `:169`; `os_settings.rs:85-93`, `:99-104`; `os_launch.rs:36`, `:40`, `:70-90`; `runs.rs:40`, `:194-207`, `:343`, `:412-420`, `:455-470`; `mcp_cmd.rs:467-474`; `state.rs:159-161`, `:778-785`; `mcp/mod.rs:73-79`, `:718-719`; `notary.rs:237-248`; `operator_cmd.rs:147`; `engine.rs:811-814`; `connect/Cargo.toml`; `hyalos-source-osv.rs:27-29`; `spec/Job.tla:235-241`; `bindings.rs:96`, `:101-102`; `tasks/advisories/packages`; `xtask/src/main.rs:28`; `xtask/src/hyalos.rs:17`; `hyalos-tasks.md:212`; `ci.yml` hyalos-os job | yes |
| b `mcp/mod.rs:615`; `os_run.rs:1249-1263` | partly |
| b `os_launch.rs:36`, `:40`, `:146-160`; `os_settings.rs:85-93`, `:99-104`; `run_cmd/os.rs:151`, `:209`, `:226-231`, `:268`, `:351`, `:395-397`, `:407`, `:429-446`; `runs.rs:40`, `:194-207`, `:343`, `:542`; `engine.rs:773`, `:804`, `:1024`, `:1250-1251`; `state.rs:778-785`; `mcp/mod.rs:73-79`, `:718-719`; `mcp_cmd.rs:50`, `:52`, `:58`, `:81`, `:260`, `:467-474`, `:485-505`, `:975`, `:1005-1019`, `:1033`; `tools_cmd.rs:19-26`, `:116`, `:137`; `os_cmd.rs:115`, `:141-172`; `operator_cmd.rs:147`; `workflow_run.rs:29`; `tests/mcp.rs:941-963`; `os_run.rs:1058`; `os_fixture/mod.rs:80`; `xtask/src/main.rs:28`; `hyalos-source-osv.rs:1-5`; `hyalos-tasks.md:9`, `:212`; `mcp.md:40`; `spikes/92/README.md:46`; `spec/Job.tla`; `notary.rs:1035`; `cancel.rs:311-341`; ADR-0029 | yes |

## Round 8 — 2026-12-06

Reader a (Haiku, Slices 1 to 3) spot-checked 56 citations: 49 held, 7 held partly. Reader b (Haiku, Slices 4 to 6) spot-checked 43: 40 held, 3 held partly. Both again reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. The Editor checked round 7's diff (PE9 to PE12, all non-blocking, fixed or standing). Reader trees from `origin/main` at 5523b6a.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1 | y | trust | design.md §2.3, §2.4; plan.md Slice 3 | A runner that dies between `task.created` and the rename of its start files leaves a task that resume, the duplicate check and cancel all miss. | Fixed: the start sweep (under `os-start.lock`, before the duplicate check) and `resume_all` first finish an interrupted rename, matching the start document's `os_request` against an open task's `task.created`; the rename puts `.json` last; until then `hyalos cancel` refuses (fails closed); test `local_3_2_an_interrupted_rename_is_finished_and_resumed`; about 15 lines from the margin. Checklist line proposed for trust: **T8** Every two-step write across the log and a file names what a crash between the steps leaves, and who finishes it. |
| aK1 | y | test | plan.md Slice 5 Verify | The fixture diff masked only `job_result`'s description, but Slice 4 changes `job_status`'s too. | Fixed: both masked. Checklist line proposed for test: **V8** A later slice's diff against `main` masks every change an earlier slice made. |
| b6.1 | n (re-classed) | reader | plan.md Slice 6 | How Archon launches a workflow with inputs. | Re-classed non-blocking: it is on bot1; Slice 6 now reads it there from the spike and Archon's CLI help, records it, and stops if neither shows it. |
| aQ2–aQ10, bF-1–bF-9 | n | reader | fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| bC-3 | n | author | prd.md Observability | Round 7's prose said a waiting task is listed `completed`; the design lists it `open`. | Fixed: `open` while waiting, `completed` when ended with no job. |
| aK4, aQ19 | n | trust | plan.md 3.4 | The engine test used the released fix-issue case with `agent_started` true. | Fixed: that case is called with false and refused; an agent-started case with true is accepted. |
| aQ13, aQ14 | n | reader | plan.md Slice 2 | Other connector exit codes; a partial `inputs`. | Adopted: other codes give `os.fetch_failed`; the helper removes a partial `inputs` on every failure; 2.5 asserts it. |
| aK3 | n | editor | plan.md Slice 1 | "Six pairs plus `stop`" mixed `COMMANDS` and `TASK_METHODS`. | Fixed wording. |
| b6.4, bC-7, bC-6 | n | reader | plan.md Slice 6; prd S-05.5; design §2.1 | Pass file not quoting-checked; step 6 mis-cited; credential refusal on the thin CLI. | Fixed: the grep covers `hyalos-os-pass.yaml`; cites the Customer item under step 7 (`:214-217`); the refusal is the MCP tool's. |
| others | n | reader | various | Defaults. | Stand: two `os.helper_timeout` limits (aK5); ledger figures (aK2); DN3 kept as the developer's answer, with prd and plan saying how it is met (b6.5, bC-1); the proof's pass is the thin CLI, and the MCP path is tested over stdio in Slice 4 (bC-2); GT11 read with design §2.5 (bC-4); the proof's 60-minute cap is the workflow's, not the task's (bC-5). |

### Contradictions

| Item | Resolution |
|---|---|
| aK1 (test): Slice 5's diff against Slice 4's change | See aK1. |
| aK4 (trust): the engine test's argument | See aK4. |
| bC-3 (author): `list_tasks` status | See bC-3. |
| aK2, aK3, aK5, bC-1, bC-2, bC-4, bC-5, bC-6, bC-7 | As in Questions. |

### Citations checked

| Citation | Holds |
|---|---|
| a `os_cmd.rs:115-139`; `state.rs:778-785`; `mcp_cmd.rs:260`; `tools_cmd.rs:19-26`; `tests/mcp.rs:941-963`; `os_mcp.rs:156` | partly |
| a every other line cited in `os_launch.rs`, `os_settings.rs`, `connect`, `run_cmd/os.rs`, `contract.rs`, `record.rs`, `runs.rs`, `state.rs`, `engine.rs`, `operator_cmd.rs`, `mcp/mod.rs`, `mcp_cmd.rs`, `os_run.rs`, `os_fixture`, `cancel.rs`, `cedar.rs`, the `fn code` sites, `workflow_run.rs`, `Cargo.toml`, `xtask`, `CLAUDE.md`, ADRs 0025, 0029, 0154, `ci.yml`, `notary.rs`, `hyalos-tasks.md` | yes |
| b `mcp_cmd.rs:756`; `run_cmd/os.rs:395-397`; `spikes/92/README.md:46` | partly |
| b every other line cited in `mcp/mod.rs`, `mcp_cmd.rs`, `tools_cmd.rs`, `tests/mcp.rs`, `run_cmd/os.rs`, `os_launch.rs`, `runs.rs`, `os_settings.rs`, `operator_cmd.rs`, `state.rs`, `engine.rs`, `os_run.rs`, `os_fixture`, `os_mcp.rs`, `contract.rs`, `record.rs`, `notary.rs`, `attest/tests/notary.rs`, `xtask`, `tasks/advisories/packages`, `hyalos-tasks.md`, `mcp.md`, `verify-a-hyalos-record.md`, `report.rs`, the ADR README, `ci.yml` | yes |

## Round 9 — 2026-12-06

Reader a (Haiku, Slices 1 to 3) spot-checked 48 citations: 44 held, 4 held partly. Reader b (Haiku, Slices 4 to 6) spot-checked 37: 35 held, 1 held partly, 1 not checked (on bot1); four planned-new paths were absent, as expected. Both again reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. The Editor checked rounds 7 and 8's diff (PE13 to PE19, none blocking). Reader trees from `origin/main` at 5523b6a. The checklist proposals of rounds 7 and 8 reused **T7**; the closing list renumbers them **T8** and **T9**.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| bQ10 | y | fact | plan.md Slice 6, S-05.1 and step 4 | The check compared each decoded `inputs_hex` entry with a separate input file, but the run directory holds one framed `inputs` file (`hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-5`). | Fixed: the decoded entries, in order, are the records framed in `<run dir>/inputs`, checked by the developer and recorded. Checklist line proposed for fact: **F10** Every check on a file the pack names is read against that file's format. |
| bC6 | y | test | plan.md Slice 5 Verify | The grep expected `s_05_3_e2` and `s_05_4_e1` in `os_agent.rs`; 5.6 and 5.7 put them in `hyalos-os/attest/tests/notary.rs`. | Fixed: removed from that grep. Checklist line proposed for test: see V8 (each Verify grep names the file its criterion's test is in). |
| bQ11 | n (re-classed) | editor | README DN3 | DN3's wording against Slice 6's way of meeting it. | Re-classed non-blocking: plan Slice 6 S-05.1 says how DN3 is met (decided under the developer's delegation); DN3's line now points there. |
| bC1, bC2 | n (re-classed) | reader | plan.md Slices 4 and 5 Verify | `head -n 7` and `head -n 8` against a six-tool `main`. | Re-classed non-blocking: `main` at Slice 4 holds Slice 3's merge; each diff now says so. Slice 5 masks only its own change. |
| aQ1 | n (re-classed) | reader | plan.md Slice 1 | No named sweep candidates. | ADR-010's stop. |
| aF1–aF9, bQ01–bQ09 | n | reader | fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1. |
| PE14 | n | editor | design.md §2.3 | The sweep could race a runner mid-rename once its lock file is renamed. | Fixed: the runner holds `os-start.lock` from before `task.created` until the rename is done; the sweep and `resume_all` finish a rename only under it. |
| PE13, PE15–PE19 | n | editor | various | Restatements of round 8's fixes. | Fixed: entry-naming test split (ended kept, open renamed); `cancelled` in Observability; §6 fixtures; 0157's content; ADR-011's 5 lines stand (same total). DN3 as bQ11. |
| bQ15/bC4, bQ20/bC8, aQ5/aK4, aK2, aK5, aQ4 | n | reader | various | `Unsigned` mislabelled; planted credential; missing setup directory; fixture "may"; a citation; `origin_and_time.rs:56`. | Fixed: `Unsigned`; the runner never reads the planted variable; a missing directory is `os.task_unknown` (new 3.6, test `local_3_6_a_missing_setup_directory_is_unknown`); "must add"; cites design §2.4; described as a call in `accept`'s branch. |
| others | n | reader | various | Defaults. | Stand: two lock codes (aK3); ADR-010's figures (aK1, aQ10); DS4's held run is today's behaviour (bC5); GT10's path is `tasks/` under it (bC7); the thin CLI's lack of a credential (aQ9, aK8), as ADR-0075 says. |

### Contradictions

| Item | Resolution |
|---|---|
| bC6 (test) | See bC6. |
| bC3 (editor) | See bQ11. |
| bC1, bC2, bC4, bC5, bC7, bC8, aK1–aK8 | As in Questions. |

### Citations checked

| Citation | Holds |
|---|---|
| a `os_launch.rs:56`; `run_cmd/os.rs:146`; `mcp_cmd.rs:393`; `origin_and_time.rs:56` | partly |
| a every other line cited in `tools_cmd.rs`, `runs.rs`, `state.rs`, `engine.rs`, `operator_cmd.rs`, `os_cmd.rs`, `os_settings.rs`, `os_launch.rs`, `run_cmd/os.rs`, `mcp_cmd.rs`, `mcp/mod.rs`, `workflow_run.rs`, `tests/mcp.rs`, `os_mcp.rs`, `cancel.rs`, `holds.rs`, `cedar.rs`, `xtask`, the 29,521 recount, `event.rs`, `notary.rs`, `connect`, `tasks/advisories/packages`, ADRs 0154, `hyalos-tasks.md`, `mcp.md`, `live.rs`, `interrupt.rs` | yes |
| b `os_run.rs:1249-1263` | partly |
| b the bot1 spike files and Archon's CLI help | not checked (bot1) |
| b every other line cited in `mcp_cmd.rs`, `run_cmd/os.rs`, `release.rs`, `runs.rs`, `engine.rs`, `state.rs`, `os_launch.rs`, `mcp/mod.rs`, `os_fixture`, `os_mcp.rs`, `tests/mcp.rs`, `tools_cmd.rs`, `hyalos-tasks.md`, `mcp.md`, `record.rs`, `hyalos-source-osv.rs`, `parse.rs`, `attest/tests/notary.rs`, `spikes/92/README.md`, `crates/world` | yes |

## Round 10 — 2026-12-06

A fourth run of cold-read (cap 3 rounds), at the developer's choice: fresh readers only, with no panel pass. Reader a (Haiku, Slices 1 to 3) spot-checked 28 citations: 26 held, 2 held partly. Reader b (Haiku, Slices 4 to 6) spot-checked about 45 and tabled 58: 53 held, 5 held partly; bot1 was not checked. Both again reported the Mermaid fences and context.md §4's bash fence as code; no other code was found. Reader trees from `origin/main` at 5523b6a.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1–aQ9, bF1–bF9 | n (re-classed) | reader | fences | Mermaid and context §4 fences read as code. | Re-classed non-blocking, as in round 1: pack-format §6 allows `mermaid`, and context §4 records the repository's commands. |
| aQ10 | n (re-classed) | reader | plan.md Slice 3 Acceptance | Bare bold criterion IDs. | Re-classed non-blocking: pack-format §4 lists a PRD criterion as its bold ID; the prd's text and example rows are the criterion. |
| aQ11, aK1 | n (re-classed) | reader | plan.md line ledger; ADR-0154 | ADR-0154's per-change rule against Slice 1 paying for Slices 3 to 5. | Re-classed non-blocking: ADR-0154's second bullet makes the pack the unit that states what it adds and removes; the ledger and design §1 now cite it, and repository ADR 0155 records it. |
| bS6-1 | n (re-classed) | reader | plan.md Slice 6 | Archon's input form for the pass workflow. | Re-classed non-blocking: Slice 6's stop condition reads it on bot1, as in round 8. |
| aQ12 | n | reader | plan.md Slice 1 | No named sweep candidates. | ADR-010's stop. |
| bC2 | n | editor | plan.md Slice 6; design §2.6 | The wait node read only `.status`, and `completed` covers a failed run. | Fixed: the wait node decides only on a terminal status; `report` reads `job_result`, and the workflow reports success only on `succeeded` (S-07.1.e2, S-07.4). |
| aK4, bC1, bC3, bC4, bC5, bC6, bC7, aK6 | n | editor | various | Restatements. | Fixed: `job_status` names who cancelled; 4.3 is Slice 4's condition; §2.5's column is "What is written"; the Forbidden test is 5.2's; one `s_02_3_e3_…` test; the notary's two tests in §6; DN3's note names the verifier part; S-01.7.e1 is another file's ID. |
| others | n | reader | various | Defaults. | Stand: ADR-005's owner is the engine's user (aK5, aQ13); fact parsing mirrors `Facts::parse` (aQ14); no "authoris" word test, since ADR-001 says the handoff is not a decision (aQ17, aK3); ADR numbers as design §1 gives them (aQ20); Slice 5's `setsid` and drive's hook type (bS5-1, bS5-3); bot1's tools and access (bS6-4, bS6-5, bS6-7); example rows traced by their criterion (bS6-6). |

### Contradictions

| Item | Resolution |
|---|---|
| bC2 (editor): the wait node and the result | See bC2. |
| aK1 (reader): ADR-0154 per change | See aQ11. |
| aK2–aK6, bC1, bC3–bC7 | As in Questions. |

### Citations checked

| Citation | Holds |
|---|---|
| a `mcp_cmd.rs:393`; `bindings.rs:101-102` | partly |
| a `tools_cmd.rs:19-26`; `state.rs:159-161`, `:778-785`; `run_cmd/os.rs:50`, `:169`; `notary.rs:237-248`; `xtask/src/main.rs:28`; `os_launch.rs:36`, `:40`; `event.rs:17`; `mcp_cmd.rs:58`, `:273`, `:344`, `:467-474`; `runs.rs:40`, `:412-420`; `hyalos-tasks.md:212`; `mcp/mod.rs:73-79`; `tests/mcp.rs:941-963`; `os_settings.rs:96-104`; `hyalos-source-osv.rs:27-29`; `contract.rs:32`; `Cargo.toml:18-19`; ADR-0154 line 27; `connect/Cargo.toml`; `ci.yml:387`, `:406`; `workflow_run.rs:29`; `tasks/advisories/packages`; no `.archon/` | yes |
| b `os_launch.rs:54-56`; `os_fixture/mod.rs:684-685`, `:33-38`; `os_mcp.rs:156`; `hyalos-tasks.md:214-217` | partly |
| b every other line cited in `mcp_cmd.rs`, `mcp/mod.rs`, `tools_cmd.rs`, `tests/mcp.rs`, `run_cmd/os.rs`, `os_launch.rs`, `runs.rs`, `os_cmd.rs`, `paths.rs`, `os_settings.rs`, `state.rs`, `engine.rs`, `os_programs.rs`, `cancel.rs`, `os_run.rs`, `os_fixture`, `release.rs`, `attest/tests/notary.rs`, `hyalos-source-osv.rs`, `tasks/advisories/packages`, `record.rs`, `ABI.md`, `xtask/src/hyalos.rs`, `crates/world`, `ci.yml`, `mcp.md`, `hyalos-tasks.md`, the ADR README and ADRs 0029, 0068, 0074, 0075, 0152, 0154, `spikes/92/README.md`, `docs/prd/hyalos.md` | yes |

## Result

COLD READ PASSED after round 10 (10 rounds, 1 in this run).

- Round 10 found no blocking gap. Its re-classed items (the Mermaid and context §4 fences, bare criterion IDs, ADR-0154's per-pack reading, Slice 6's bot1 reads) are answered where an executor looks first.
- The Editor checked round 10's fixes: no blocking contradiction; PE20 to PE22 fixed in wording (plan.md Slice 6 stop on the poll, 1.5's ADR 0155 records the payment, Slice 5's notary grep comment).
- Questions this pack's author answered under the developer's standing delegation, for the Approve step: the input records from the accepted record (DN3, Slice 6 S-05.1); ADR-011's cancel of a task not held; the crash-window rule for an interrupted rename.

### Checklist proposals

- aQ1 → test-engineer.md: **V7** A fixture written by hand names how a wrong one is corrected before the check that pins it.
- aQ3 → editor.md: **E7** Every "with no further command" promise names its exceptions where the risks state them.
- aQ4 → fact-checker.md: **F8** Every file the pack says to copy or follow is in the repository, or the pack gives the command that reads it.
- bQ2 → fact-checker.md: **F9** Every ordered list of existing calls is checked against each call's inputs.
- aQ15 → trust-reviewer.md: **T7** A check the pack says mirrors an existing one uses the same principal as that one.
- aQ1 → editor.md: **E8** Every table of estimates sums to the figure the text gives.
- bQ5 → editor.md: **E9** Every status the design defines is checked against each NFR it must meet.
- bX3 → editor.md: **E10** A slice's Acceptance uses only behaviour that slice or an earlier one builds.
- bK9 → editor.md: **E11** Each limit a design row states is restated in the slice that builds it.
- PT2 → trust-reviewer.md: **T8** A rule widened in the engine is checked against every live runner of each task kind it reaches.
- aQ1 → trust-reviewer.md: **T9** Every two-step write across the log and a file names what a crash between the steps leaves, and who finishes it.
- aK1 → test-engineer.md: **V8** A later slice's diff against `main` masks every change an earlier slice made.
- bQ10 → fact-checker.md: **F10** Every check on a file the pack names is read against that file's format.
