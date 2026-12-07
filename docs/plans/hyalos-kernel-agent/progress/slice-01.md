# Slice 1 — Pay for the lines first

| | |
|---|---|
| **Status** | done |
| **Issue** | #626 |
| **PR** | this PR (#634) |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-07 |

**The figure Slices 3 to 5 spend from:** the trusted core is **29,077** lines, down from 29,521 at `5523b6a`, so **444 lines were removed**. That is 14 more than the 430 target (ADR-010). `part core/hyalos/src/mcp` is unchanged at 931.

The counts come from the rule in `count_rust` and `count_cedar` (`crates/xtask/src/main.rs`), replayed with a script over the tree, because no cargo runs on this machine. The script gives 29,521 at `5523b6a`, the figure the plan quotes. CI's `lint` job runs `cargo xtask lines` on the PR and passes. The figures after each step:

| Step | Trusted core | Removed |
|---|---|---|
| `5523b6a` | 29,521 | |
| Tool schemas moved to `core/hyalos/tools.json` | 29,409 | 112 |
| `Engine::reevaluate_hold` removed | 29,355 | 54 |
| `fn code` helper and flag-value helper | 29,327 | 28 |
| `merge_cmd` uses `run_cmd`'s `Failure` and `revoke` | 29,304 | 23 |
| `Stamps::after` and `open_task` | 29,296 | 8 |
| `Engine::by_engine` | 29,278 | 18 |
| `Ending::of` | 29,273 | 5 |
| `tier_group` into its test | 29,264 | 9 |
| Sweep: `text_type!` for four name types | 29,171 | 93 |
| Sweep: `hyalos::fail` for 22 error exits | 29,118 | 53 |
| Sweep: `shared_prompt!` | 29,101 | 17 |
| Sweep: `decision!` pattern | 29,088 | 13 |
| Sweep: `is_code` | 29,077 | 11 |

## Preflight

Checked against the branch's tree at `0303248` (`5523b6a` plus the pack). No difference touches this slice's Contracts.

| Citation | Holds? |
|---|---|
| `core/hyalos/src/mcp_cmd.rs:261-392` tool values, `:792-810` `approval_schema`, `:897-937` `learnings_schema` | Holds (`EngineTools::new` at 259, `approval_schema` at 792, `learnings_schema` at 897) |
| `core/hyalos/src/mcp_cmd.rs:58` `MAX_TASKS`; `:273`, `:344`, `:386` the `limit` maxima | Holds |
| `core/hyalos/src/mcp_cmd.rs:81`, `core/hyalos/src/tools_cmd.rs:116`, `:137` callers of `EngineTools::new` | Holds |
| `core/hyalos/src/mcp/mod.rs:73-79` `Tool`; `:718-719` `outputSchema` left out when `None` | Holds (`describe`, 711-722) |
| `core/hyalos/src/workflow_run.rs:29` `include_str!` | Holds |
| `core/hyalos/src/tools_cmd.rs:19-26` `COMMANDS`, `:31` `TASK_METHODS` | Holds |
| `core/engine/src/engine.rs:206-217` `Reevaluation`, `:773-809` `reevaluate_hold`, `:1312-1320` `open_hold`; `core/engine/src/state.rs:144-152`, `:174` | Holds |
| `core/engine/tests/cancel.rs:176`, `:377`, `:449`, `:473-486`, `:505`, `:524` | Holds |
| `core/engine/tests/holds.rs:145` `ask_again`, `:470-479`, `:948-1004`, `:1068` | Holds, but `:470-479` is in the macro `the_verifier_cannot_release_a_hold_touching`, not `each_tier_is_decided_by_its_own_decider_or_a_human` (deviation 1) |
| `core/engine/tests/compaction.rs:118`, `:301`; `origin_and_time.rs:49`, `:56`, `:778`; `projections.rs:70`, `:229`, `:560-581` | Holds |
| `core/policy/src/cedar.rs:51-74`, `:122-125`, `:157-164`, `:186-198`, `:241-331`; `core/policy/tests/cedar.rs:56-77` | Holds |
| `core/hyalos/src/merge_cmd.rs:146-163`, `:382-400`; `run_cmd/mod.rs:401-418`; `run_cmd/drive.rs:472-488` | Holds (`revoke` at 380-397) |
| The six `fn code` lines (`run_cmd/mod.rs:401`, `merge_cmd.rs:161`, `broker/src/serve.rs:368`, `engine/src/mint.rs:31`, `plugin/src/lib.rs:66`, `policy/src/cedar.rs:212`) | Holds |
| Flag-value loops: `log_cmd.rs:290-300`, `:446-456`, `:552-562`; `run_cmd/parse.rs:28`; `merge_cmd.rs:76`; `plugin_cmd.rs:164-169`, `:375-380`; `mcp_cmd.rs:153`; the test at `log_cmd.rs:1011` | Holds |
| `run_cmd/drive.rs:117-124`, `:149-160`; `run_cmd/release.rs:22-40` | Holds |
| 16 `submit_checked(at, Origin::Engine, …)` calls in `engine.rs` | Holds (15 written with `at`, plus the public `submit`) |
| `core/broker/src/serve.rs:177-212`, `:220` | Holds |
| `core/substrate/src/container.rs:446-455`, `microvm.rs:751-762` | Holds |
| `core/policy/src/shipped.rs:16-23`, `core/policy/src/lib.rs:13` | Holds |
| `docs/adr/README.md:170` (last row 0154) | Holds |

## Acceptance

CI evidence: run `47733593520` is the first commit `353ec87`, pushed alone; every job passed. Run `47734591276` is `d32ad1f`, the schema move, the engine removal and the §2.8 helpers; every job passed. The sweep commit `7baf873` passed in run `47735201710`; every job passed, and its test logs show no ignored or skipped test. The `test` jobs run with CI's `HYALOS_REQUIRE_*` variables, so a test that needs a tool fails rather than skips.

| ID | How it is shown |
|---|---|
| S-04.5 | CI's `lint` job ran `cargo xtask lines` and passed: the core and every part are within budget. The core is 29,077, below 29,521 (table above). |
| S-06.3 | `tools_list_matches_the_base_commit_fixture` (`core/hyalos/tests/mcp.rs`) passed in run `47733593520` against the base code ("test tools_list_matches_the_base_commit_fixture ... ok") and in every later run against `tools.json`. `mcp.rs`'s and `os_mcp.rs`'s existing assertions are unedited: `git diff origin/main...HEAD -- core/hyalos/tests/mcp.rs \| grep -E '^-[^-]'` and `git diff --stat … os_mcp.rs` print nothing. The seven commands go through `EngineTools`, unchanged apart from propagating its `Result`. CI's `mcp conformance` job passed. |
| 1.1 | Trusted core 29,077, at or below 29,091; 444 lines removed (table above) |
| 1.2 | ADR-0155's table names every §2.8 candidate and every sweep candidate, with what happened to each. The bare Cedar evaluator is kept: no errored-`forbid` test was moved, so its stop does not apply. The broker's admitted-and-live check is kept, with the reason recorded. The plan's two `for w in …` greps on the ADR print nothing. |
| 1.3 | `core/hyalos/tools.json` holds an object keyed by tool name, each entry with `inputSchema` and, where the tool has one, `outputSchema`, plus top-level `approval_schema` and `learnings_schema`. `grep -n include_str core/hyalos/src/mcp_cmd.rs` prints one line (`SCHEMAS`). `grep -nE '"(type\|properties\|required)":' core/hyalos/src/mcp_cmd.rs` prints nothing. `EngineTools::new` returns `Result<Self, String>`, and `mcp_cmd::run` and both `tools_cmd` callers propagate it. `local_1_3_the_schema_limits_match_max_tasks` checks that the file's three `maximum`s equal `MAX_TASKS`. |
| 1.4 | `an_old_log_holding_hold_refused_still_replays` and `an_old_log_with_a_reevaluated_release_still_replays` (`core/engine/tests/cancel.rs`) pass in CI. The engine tests that called `reevaluate_hold` were handled as 1.4 lists them (see the deviations). `grep -rn "reevaluate_hold\|ReevaluatedAnotherRequest" core/*/src` and `grep -rn "reevaluate_hold\|ask_again" core/engine/tests` print nothing. |
| 1.5 | `docs/adr/0155-removals-and-the-tool-schemas-pay-for-the-agents-lines.md`, with its row in `docs/adr/README.md`. It went in Proposed and is set Accepted in the PR's last commit. That commit also sets the Status lines and rows of ADR-0025 and ADR-0029. |
| 1.6 | The first commit `353ec87` adds only `core/hyalos/tests/mcp.rs` (+20) and `core/hyalos/tests/fixtures/tools_list.json`. `git show --stat … -- core ':!core/hyalos/tests'` and `… -- core/hyalos/src/mcp_cmd.rs` print nothing. `git diff --stat 353ec87..HEAD -- core/hyalos/tests/fixtures/tools_list.json` prints nothing. That commit's CI run passed. |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| `holds.rs:470-479` is the gate-allow check of `each_tier_is_decided_by_its_own_decider_or_a_human` | Those lines are in the macro `the_verifier_cannot_release_a_hold_touching`. Its gate-allow check was removed and its decision assertions kept. | Only the name was wrong. The lines and what they assert are as the plan describes. | n |
| `origin_and_time.rs`'s `accept` appends `hold.refused` with that file's `raw` (`:778`) | `accept` appends it with `Log::append` at `SCHEMA_VERSION`, then reopens the engine. Its callers pass the log's path. | That file's `raw` writes schema version 1, and `hold.refused` arrived in version 4. | n |
| In `no_random_sequence_…` only the re-evaluation arm goes | The arm went, and the random choice is now `below(3)` instead of `below(4)`, so the decision arm keeps its share of steps | Without that, the removed arm's share would fall through to "advance the clock" | n |
| `Ending` shared in the substrate's `lib.rs` | `Ending::of` sits beside `Ending` in `core/substrate/src/spec.rs`, exported as `hyalos_substrate::Ending` | `Ending` is defined there | n |
| `projections.rs`'s `route` gives each `reevaluated` event a decider `decide_hold` accepts | Line 229 and the random events now use `Policy`, not `Reevaluated`. `route` maps a `Reevaluated` it is given to `Decider::Policy`. | Nothing sends one any more. Policy is allowed at the same stakes. | n |
| The sweep finds about 148 lines | It found 187: `text_type!` 93, `fail` 53, `shared_prompt!` 17, `decision!` 13, `is_code` 11 | The sweep went further than estimated | n |

## Decisions

- **ADR-0029 is superseded in part too.** Its rule that `Engine::reevaluate_hold` writes `hold.refused` names the removed call. Its Status line and row say so, in the same last commit as ADR-0025's.
- **The broker's admitted-and-live check is kept.** A helper that returns the manifest holds a borrow of `self` across `handles::hold(&mut self.held, …)`. A field-level helper plus the refusal it needs costs more lines than the three copies, so this kept the code as it was.
- **`list_learnings` has no `outputSchema` key in `tools.json`.** Its output schema is the top-level `learnings_schema`, attached in code, as 1.3 places it. `list_approvals`' `approvals.items` holds the string `"approval_schema"`, which the loader replaces. A missing or different placeholder is an error, so the schema is never served without it.
- **The server fails before it resumes runs.** `mcp_cmd::run` builds `EngineTools` before `resume_all`, so a schema file that cannot be read stops the server with nothing started.

## Discoveries

- **For Slices 3 to 5:** spend from 29,077, and keep the core at or below 29,521 after each slice. `part core/hyalos/src/mcp` stays at 931.
- **For Slices 3 and 4:** a new tool's schemas go in `core/hyalos/tools.json`, and its entry goes in `core/hyalos/tests/fixtures/tools_list.json`, appended after the six pinned tools. The fixture test compares only the served list's first tools, in order.
- **For any later core slice:** `hyalos::fail(code, why)` and `hyalos::value(&mut args, flag)` are the shared exit and flag helpers, and `hyalos_types::reason::code` is the shared reason-code helper.
- **No local line count:** `cargo xtask lines` builds xtask, which this machine does not run. A Python replay of `count_rust` and `count_cedar` matched CI's figure at the base commit.
