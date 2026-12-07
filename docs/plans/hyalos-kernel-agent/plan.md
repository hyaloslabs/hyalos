# Plan

Six slices. Slice 1 makes room in `core/` for the new lines before anything adds to it (ADR-008, ADR-009, ADR-010). Slice 2 builds the hyalOS start helper that takes the fetch out of `core/`. Slices 3 to 5 then build the agent's path in order: start and wait, then follow and hand over the identifier, then run and result. Slice 6 writes the operations pages and runs the Archon proof on bot1. Slices 1 and 2 do not depend on each other.

**No cargo runs on this machine.** The owner's rule for this machine is that no `cargo` command runs locally, by the executor or by anything it starts. Every `cargo` command in a slice's Verify block is proven by the PR's CI run, through the checks `.github/workflows/ci.yml` names (`lint`, `test`, `simulation`, `job spec`, `hyalos-os`, `mcp conformance` and the rest). The executor records the CI run id and the result of each relevant job in its progress file. `grep` and `git` commands may run locally. Where Verify runs `cargo test --workspace --locked`, the expectation is the CI job's result with the `HYALOS_REQUIRE_*` variables CI sets (`.github/workflows/ci.yml:171-175`), and the executor records from the CI log which tests ran and that none was skipped (`CLAUDE.md`: a skip is not a pass).

## Dependency graph

```mermaid
flowchart LR
  S1["Slice 1: pay for the lines first"] --> S3["Slice 3: start a task and let it wait"]
  S2["Slice 2: the hyalOS start helper"] --> S3
  S3 --> S4["Slice 4: follow it and hand it the identifier"]
  S4 --> S5["Slice 5: run it and read the result"]
  S5 --> S6["Slice 6: the operations pages and the Archon proof"]
```

Slices 1 and 2 touch no common lines: Slice 1 changes `core/`, `docs/adr/` and core tests, and Slice 2 changes `hyalos-os/` and the install step of `docs/operations/hyalos-tasks.md`. They can merge in either order.

## Traceability

| Criterion | Slices |
|---|---|
| S-01.1, S-01.2, S-01.5 | 2, 3 |
| S-01.3, S-01.4 | 3 |
| S-02.1, S-02.2, S-03.3, S-04.4 | 4 |
| S-02.3, S-02.4, S-02.7, S-02.8, S-03.1, S-03.2, S-03.4, S-04.3, S-05.3, S-05.4 | 5 |
| S-02.5, S-02.6, S-04.1, S-06.1, S-06.2 | 3, 4 |
| S-03.5 | 4, 5 |
| S-04.2 | 3, 5 |
| S-04.5 | 1, 3, 4, 5 |
| S-05.1 | 3, 6 |
| S-05.2 | 4, 5, 6 |
| S-05.5, S-06.4, S-07.1, S-07.2, S-07.3, S-07.4, S-07.5, S-07.6 | 6 |
| S-06.3 | 1, 3, 4, 5 |

Example rows (S-NN.k.eN) follow their criterion's slices.

## Shared contract

### The task start helper (Slices 2 and 3)

The helper is a hyalOS binary in the install, a `[[bin]]` in the existing `hyalos-os/connect` crate (no new workspace member). `core/` starts it and reads back its answer, as ADR-008 and design.md §1 (*Line budget*, item 1) say. Slice 2 builds it and Slice 3 calls it. The runner writes only `packages` into the waiting directory, then starts the helper; the helper does the rest.

Name settled at the slice checkpoint (2026-12-06).

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `<install>/hyalos-task-start` (the name accepted at the slice checkpoint) | Four arguments, in this order: `hyalos-task-start <setup-dir> <name> <packages-file> <waiting-dir>`. `<setup-dir>` is `<config>/hyalos-os/tasks`, passed because a hyalOS binary runs with only `PATH` (`core/hyalos/src/os_launch.rs:50-58`). `<name>` is the task's name. `<packages-file>` is the waiting directory's `packages`, the agent's input lines, which the runner wrote. `<waiting-dir>` is the waiting directory (design.md §2.3). It finds `hyalos-source-osv` and `task-kernel` in the directory of its own executable, the install directory `core/` already checked with `OsSettings::binary` (`core/hyalos/src/os_settings.rs:85-93`) when it resolved the helper: no `PATH` lookup, no fifth argument, no environment variable (GT8). | On success it exits 0 and prints two lines on stdout, `task <64 hex>` then `program <64 hex>`. It has also written `guest`, a copy of the setup's guest, and `inputs`, the connector's framed output, into the waiting directory, beside `packages` (design.md §2.3, *Waiting directory*). | It exits 1 and prints one stdout line holding only a reason code from design.md §2.5 whose "Task written?" is "no": `os.task_unknown`, `os.task_unusable`, `os.fetch_failed`, `os.fetch_empty` or `os.facts_unreadable`, `os.helper_timeout` when `task-kernel task` outlives the helper's 30-second limit (as core's `read_facts` gives it, `core/hyalos/src/run_cmd/os.rs:397`), or `os.binary_missing` or `os.install_unsafe` when `hyalos-source-osv` or `task-kernel` beside it is missing or fails the same rule as `install_safe(path, dir, user)` with `user` the helper's own effective uid (`core/hyalos/src/os_settings.rs:99-104`: not a symbolic link, owned by that uid or root, writable by neither group nor others). `core/` reads stdout alone (`os_launch::waited` pipes only stdout, `core/hyalos/src/os_launch.rs:70-90`); stderr is not read. If `core/` reads anything else, or cannot start or wait for the helper, the start is refused with the existing `os.helper_failed` (`core/hyalos/src/os_launch.rs:50-58`, `:71`; fail closed, `CLAUDE.md:25`). | The helper relies on core's `OsSettings::binary(…, user)` check of the same directory (`core/hyalos/src/os_settings.rs:85-93`), made just before it starts; its own check of the siblings adds only the not-a-link, owner or root, and not-group-or-other-writable rule against its own effective uid, which it reads from `/proc/self/status` (the `Uid:` line's second field; standard library only, hyalOS being Linux-only). It refuses `os.install_unsafe` when that line's real and effective uids (its first and second fields) differ, so a setuid run does nothing. It checks its own binaries, then the setup file, then runs the connector, then `task-kernel task`, in that order, and nothing runs after a failure (design.md §2.4, `hyalos run --mcp-start` row). It adds no dependency, so `hyalos-os/Cargo.lock` is unchanged and `#![forbid(unsafe_code)]` holds. It cannot link `core/`, so it re-implements two of core's rules with the standard library alone: the same rule as `install_safe` (`core/hyalos/src/os_settings.rs:99-104`) for its siblings and their directory, and the same rule as `read_facts` (`core/hyalos/src/run_cmd/os.rs:392-400`) for `task-kernel task`'s output, which is the fact lines only when it exits 0 and the lines are in their forms (`Facts::parse`, `core/hyalos/src/run_cmd/os.rs:105`), a `may_touch` kind being one of its own `KINDS`, else `os.facts_unreadable`. That `KINDS` is a third copy of the monitor's list (`hyalos-os/audit/src/contract.rs:32`; core's copy is `core/hyalos/src/run_cmd/os.rs:50`): `hyalos-connect` does not depend on `hyalos-audit`, though both are members of the `hyalos-os` workspace (`hyalos-os/Cargo.toml:3`), because the dependency would change `hyalos-connect`'s entry in `hyalos-os/Cargo.lock` and bring `wasmi` and `p256` into the connector crate (2.3), so a test pins the copy equal, as `core/hyalos/tests/os_run.rs:972-993` pins core's (2.7). It checks the setup file with the standard library alone: `symlink_metadata` (not a symbolic link, a regular file, mode 600 or 400, owned by the helper's own effective uid), then it opens the file and compares the open file's `metadata()` device and inode with the first look, refusing on any difference (design.md §2.3, *Task setup file*; ADR-005, whose operator is that user). The guest and each whole file the setup file names get the setup file's full check except its mode-600-or-400 rule: not a symbolic link, a regular file, owned by its own effective uid, `mode & 0o022 == 0`, and the look-open-compare; a guest or whole file that is missing or fails any of these is refused `os.task_unusable` before the connector starts (design.md §2.3, *Task setup file*). The setup file's owner must equal that uid: a root-owned one is refused `os.task_unusable` (a root-owned mode-600 file is unreadable to the engine's user anyway); "that uid or root" is the install directory's rule alone. `core/` first checks that the setup directory exists, refusing `os.task_unknown` if it does not, and then checks it with `install_safe(dir, true, user)` before starting the helper, refusing `os.task_unusable` if that fails. It runs the connector as `hyalos-source-osv <packages> <out> <whole-file>…` (`hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-5`), `<out>` being the waiting directory's `inputs` and the whole files those of the setup file in order, then `task-kernel task <guest> <inputs>` (`core/hyalos/src/run_cmd/os.rs:395-396`), as `hyalos os fetch` does, under the helper's own 30-second limit, the value of core's `HELPER_LIMIT` (`core/hyalos/src/os_launch.rs:36`), a parameter of the helper's run-with-limit as `FETCH_LIMIT` is; at the limit it kills `task-kernel` and waits for it, as for the connector, and prints `os.helper_timeout`, pinned by the unit test `local_2_5_a_slow_task_kernel_is_killed`. Core's wait for the helper, 330 s, is `FETCH_LIMIT + HELPER_LIMIT` (300 + 30): a connector at its limit ends the helper `os.fetch_failed` at about 300 s with `task-kernel` never started, and a helper that overruns 330 s only because both ran near their limits is killed by core with the same `os.helper_timeout` it would have printed. The connector runs under the helper's own `FETCH_LIMIT` constant of 300 seconds, pinned by its unit test `local_2_5_the_fetch_limit_is_300_seconds` (core's 300-second constant is in `core/`, which a hyalOS binary does not link; core's wait for the helper stays 330 s, Slice 3), passed in as a parameter of the helper's run-with-limit, so a test can pass a shorter one; at the limit it kills the connector child and waits for it, as `os_launch::waited` does (`core/hyalos/src/os_launch.rs:84`), with the environment `hyalos os fetch` gives it today, `PATH` plus `HOME=/nonexistent` (`core/hyalos/src/os_launch.rs:60-66`; `core/hyalos/src/os_cmd.rs:115-139`). The connector's exit code is mapped as `core/hyalos/src/os_cmd.rs:127-135` maps it: 0 goes on to `task-kernel task`, 2 is `os.fetch_empty`, and any other code, including 1, a code above 2 and the end of a signal, is `os.fetch_failed`; the helper removes a partial `inputs` file on every failure path (a failed or killed connector, `os.fetch_empty`, a failed or timed-out `task-kernel task`). It writes no event, opens no credential and prints no input value (prd Privacy). It runs the connector and `task-kernel` with stderr set to null, so nothing they write reaches its own output, and prints only its two lines or one reason code (prd Privacy). It is counted in hyalOS's 12,000-line operator-side budget (`crates/xtask/src/hyalos.rs:17`; ADR-008 Consequences). |

### The files, statuses and reason codes (Slices 3, 4 and 5)

Three slices share these, and none of them restates them:

- the start document, the waiting directory, the authorisation file, the refusal file `task-<id>.refused`, the busy file `task-<id>.busy` and the cancel file: design.md §2.3;
- the `statusMessage` forms: design.md §2.2;
- the reason codes: design.md §2.5;
- the task's state machine and its illegal transitions: design.md §4.

### The line ledger (Slices 1, 3, 4 and 5)

One budget rule holds everywhere: Slice 1 must take the trusted core strictly below 29,521 lines, the count at `5523b6a`, and after every later slice `cargo xtask lines` shows it at or below 29,521. Slice 1 pays in advance. Its target is to remove at least 430 lines, taking the trusted core to 29,091 or below: the later slices' estimate of about 380, plus about 50 of margin. It records the number it reached. If it cannot reach 430, it stops and asks the developer before any later slice starts (ADR-010). Any later slice that would take the trusted core above 29,521 also stops (ADR-009 Consequences).

The estimated supply from context.md §2.8 is about 282 lines: about 162 of real removals (ADR-009's about 205, less `core/engine/src/learnings.rs`'s `fn code`, which is test code, and less the bare Cedar evaluator, about 40, which stays) and about 120 net from the schema move, since each tool keeps its `Tool { … }` value in Rust and the loader needs a fallible path (context.md §2.8; ADR-010). ADR-009's figures of about 170 and about 375 were made before that correction. ADR-010's 430 target and its stop govern; its supply figures (about 330, about 50 more) were written before the bare Cedar evaluator was found to stay, and this ledger's about 282 and about 148 replace them. Slices 3 to 5 are estimated to add about 380. Slice 1 closes the gap of about 98, and finds about 50 more as margin, about 148 in all, by sweeping `core/` beyond context.md §2.8 for candidates of its own; if it cannot reach 430 it stops, as above (ADR-010). The busy file (`task-<id>.busy`, design.md §2.3; about 10 lines in the run and the view) is not itemised in these rows: it comes out of the about 50 of margin, leaving about 40. Nor is `hyalos cancel`'s agent-started check in `core/hyalos/src/operator_cmd.rs` (about 5 lines, Slice 3; design.md §2.4, *Operator's cancel of a waiting task*): it comes out of the margin too, leaving about 35. Nor is the finishing of an interrupted rename in `core/hyalos/src/runs.rs` (about 15 lines, Slice 3; design.md §2.3, *Start document* row): it comes out of the margin too, leaving about 20. Each core slice's PR and progress file state the lines it added and removed, and the trusted-core count after it (ADR-0154; `docs/adr/0154-v1s-trusted-core-stays-at-30000-lines.md:27-28`). ADR-0154's second bullet makes the plan pack the unit that "states the lines it adds and what it removes to pay for them" (`docs/adr/0154-v1s-trusted-core-stays-at-30000-lines.md`, Decision, second bullet), so this pack states them in this ledger and in design.md §1, *Line budget*: Slice 1's removals pay for Slices 3 to 5, and repository ADR 0155 records it.

`part core/hyalos/src/mcp` is a separate matter. design.md adds nothing under `core/hyalos/src/mcp/`, so the plan keeps that part at 931 of its 1,000 lines (context.md §1 *Line budgets*). The prd's 1,000 is the hard limit. A count above 931 is a stop to check the design against the change, not a budget failure.

| Slice | `core/` lines, estimated | Source of the estimate |
|---|---|---|
| 1 | at least 430 removed as its target; about 282 from context.md §2.8 (about 162 real removals and about 120 net from the schema move), and about 148 more from its own sweep of `core/` | ADR-009 Decision; ADR-010; context.md §2.8 |
| 2 | 0 | ADR-008: the helper is in `hyalos-os/` |
| 3 | about 140 added | design.md §1 *Line budget*, after the shrink: `os_agent.rs`'s start 20 and wait 20; `runs.rs` 40 (start document, launcher, resume branch, the cancel lookup); `start_os_task`'s `Tool` value and handler in `mcp_cmd.rs` 45; one command (`start-os`) 10; the cancel rule in `state.rs` and `cancel_task`'s argument in `engine.rs` 5 |
| 4 | about 101 added | design.md §1: `os_agent.rs`'s log-only view of the waiting rows 25; `pass_authorisation`'s `Tool` value and handler 45 and `os_task_view`'s waiting rows 20 in `mcp_cmd.rs` (with the `task_id` widening that gives `job_status` and `job_result` their waiting answers); one command (`pass-authorisation`) 11 |
| 5 | about 140 added | design.md §1: `os_agent.rs`'s run 70 and the view's running and ended rows 15; `os_task_view`'s running and ended rows and `job_result`'s ended answer in `mcp_cmd.rs` 25; the `run_cmd/os.rs` split 20; `start_os_job_on` 10 |

---

## Slice 1 — Pay for the lines first

Issue: #626 · Depends on: none · Stories: S-04, S-06 · Map: Agent starts, Agent reads

### Outcome

The trusted core gets smaller with no change in behaviour, by at least 430 lines as its target (**Shared contract**, *The line ledger*). ADR-009 and ADR-010 name how: the real removals, the candidates Slice 1's own sweep of `core/` finds beyond context.md §2.8, and the MCP tool schemas moved to `core/hyalos/tools.json`, loaded with `include_str!`. The JSON file holds every tool's `inputSchema` and `outputSchema` (both `serde_json::Value` fields of `Tool`, `core/hyalos/src/mcp/mod.rs:73-79`), keyed by tool name, plus `approval_schema` (`core/hyalos/src/mcp_cmd.rs:792-810`) and `learnings_schema` (`:897-937`) as named entries. This is what ADR-009's "tool schemas moved to JSON" and context.md §2.8's about 187 counted lines measure; it saves about 120 net (ADR-010). `Tool`'s name, title and description stay `&'static str` in Rust, and `core/hyalos/src/mcp/mod.rs` is not changed. Before the move, a new test pins the whole `tools/list` answer against a fixture written by hand from the base commit's values. The six tools and seven commands (the six pairs of `COMMANDS`, `core/hyalos/src/tools_cmd.rs:19-26`, and `stop`, which is `TASK_METHODS`' `tasks/cancel` at `:31` and no tool) still answer exactly as they did. ADR-010 restores a stop at the first slice: a Slice 1 that cannot remove 430 lines stops and asks the developer before any later slice starts.

### Acceptance

- **S-04.5** (this slice's change set; the removal ADR-008 requires before anything is added): `cargo xtask lines` shows the trusted core and every part within budget, with the core smaller than at `5523b6a`.
- **S-06.3** (the schema move): the six existing tools and seven commands (the six pairs of `COMMANDS`, `core/hyalos/src/tools_cmd.rs:19-26`, and `stop`, which is `TASK_METHODS`' `tasks/cancel` at `:31` and no tool) keep their names, arguments and answers. The new test `tools_list_matches_the_base_commit_fixture` in `core/hyalos/tests/mcp.rs` proves it for the tool list.
- **1.1** `cargo xtask lines` prints `trusted core: <n> / 30000` with n at or below 29,091, that is 29,521 less 430 (ADR-010). The PR and the progress file record the count n and the lines removed, which become the figure Slices 3 to 5 spend from.
- **1.2** Every candidate in context.md §2.8 is either removed or shared as that table says, or kept with the reason recorded. So is every further candidate the slice's own sweep of `core/` finds (ADR-010). The repository ADR of 1.5 lists each candidate, from context.md §2.8 and from the sweep, with what happened to it. The bare Cedar evaluator is the one candidate whose removal depends on a test: no errored-`forbid` test runs under `load_with` today (`core/policy/src/cedar.rs:241-331`; the errored-`forbid` tests at `core/policy/tests/cedar.rs:56-77` call the bare `parse`), so by default it stays and is recorded as kept; the stop condition applies only if the executor moves those tests under `load_with` and one fails (stop conditions). This plan reads ADR-009's stop on the bare evaluator (ADR-009 Consequences) as applying only if those tests move.
- **1.3** Each tool's `inputSchema` and `outputSchema`, and the `approval_schema` and `learnings_schema` entries, are read from one JSON file, `core/hyalos/tools.json`, loaded with `include_str!("../tools.json")` from `mcp_cmd.rs`. The file is one object keyed by tool name, each entry holding `inputSchema` and, where the tool has one, `outputSchema`, plus the top-level keys `approval_schema` and `learnings_schema`. It is read once, through a fallible path; a tool with no `outputSchema` entry has `None` and is served with no `outputSchema` key, as the serialiser in `core/hyalos/src/mcp/mod.rs:718-719` already omits it, and `mcp_cmd.rs` no longer builds any of these schemas with `json!`. `approval_schema` stays attached where it is used today, inside `list_approvals`'s output schema (`core/hyalos/src/mcp_cmd.rs:351`), and `learnings_schema` as the output schema of the tool that uses it (`:389`). `EngineTools::new` (`core/hyalos/src/mcp_cmd.rs:260`), which builds the tool list, returns `Result<Self, String>` so a failed read reaches its callers, and its three callers propagate it: `core/hyalos/src/tools_cmd.rs:116`, `:137` and `core/hyalos/src/mcp_cmd.rs:81`. `Tool`'s name, title and description stay `&'static str` in Rust, and `core/hyalos/src/mcp/mod.rs` is not changed. `MAX_TASKS` (`core/hyalos/src/mcp_cmd.rs:58`), which the three `limit` schemas use as their `maximum` today (`:273`, `:344`, `:386`), appears in `tools.json` as the literal 100. Test: the unit test `local_1_3_the_schema_limits_match_max_tasks` in `mcp_cmd.rs`, which reads `tools.json` and checks that every `maximum` in it equals `MAX_TASKS`. `tools.json` is not counted in the trusted core: `cargo xtask lines` counts only `.rs` files under a crate's `src/` (by `count_rust`) and Cedar files (`crates/xtask/src/main.rs:396-408`, `:478-491`), so the schemas leave the count when they move.
- **1.4** Given an old log holding `hold.refused`, when the engine replays it, then it replays as before. Only the re-evaluation path goes (ADR-009 Consequences). The test `an_old_log_holding_hold_refused_still_replays` in `core/engine/tests/cancel.rs` proves it: it writes a held task and a `hold.refused` with the raw writer, opens the engine, and asserts after replay that the task stays `Held` and the hold stays open; it also carries the raw and broker assertions of `a_refusal_is_for_an_open_hold_and_its_own_request_and_goes_through_the_call` (`cancel.rs:473-486`), that `hold.refused` submitted raw through the API is refused `ThroughTheEngineApi` and by the broker `OriginNotAllowed`, with the head and state unchanged. Given an old log holding a `hold.resolved` by `reevaluated`, the engine replays it too: the test `an_old_log_with_a_reevaluated_release_still_replays` in `core/engine/tests/cancel.rs` writes a held task and that `hold.resolved` with the raw writer, opens the engine, and asserts the hold is released by `Reevaluated`. `Engine::reevaluate_hold` is the only writer of `hold.refused` (`core/engine/src/engine.rs:804`) and of `hold.resolved` by `reevaluated` (`:787-797`), so the engine tests that call it are decided one by one (read at `5523b6a`):
  - **Deleted, their subject being `reevaluate_hold` itself:** `a_refusal_is_recorded_as_a_fact_and_releases_and_ends_nothing` (`core/engine/tests/cancel.rs:377`, calling it at `:389` and `:409`; its closing replay check is `an_old_log_holding_hold_refused_still_replays`'s), `a_refusal_is_for_an_open_hold_and_its_own_request_and_goes_through_the_call` (`cancel.rs:449`); in `core/engine/tests/holds.rs`, the helper `World::ask_again` (`:145`, calling `reevaluate_hold` at `:159`) with `a_fresh_on_time_allow_releases_the_hold_as_reevaluated`, `unknown_a_timeout_and_a_late_allow_leave_the_hold_open_and_write_nothing`, `an_allow_for_another_gate_or_other_inputs_does_not_release_the_hold`, `only_an_open_hold_can_be_asked_again` and `a_gate_allow_cannot_release_a_hold_that_needs_a_decision`. In two mixed tests only the re-evaluation part goes, since it asserts `reevaluate_hold`'s own answers: `each_tier_is_decided_by_its_own_decider_or_a_human`'s gate-allow check (`holds.rs:470-479`), and `no_random_sequence_releases_a_hold_without_an_allow_or_an_authorized_decision`'s re-evaluation arm (`:948-1004`) with the `released_by_allow > 0` part of its final check (`:1068`); their decision assertions stay. In `a_held_task_is_ended_by_a_recorded_decision_and_replay_agrees` only the `reevaluate_hold` check after the cancel goes (`cancel.rs:176`); its `decide_hold` check of the same fact stays.
  - **Kept, using it only to reach a state, `hold.refused` then written with the test's raw writer (as `fn raw`, `core/engine/tests/cancel.rs:524`, appends it) and every assertion kept:** `after_a_refusal_a_decision_ends_the_task_and_only_a_decider_allowed_at_its_stakes` (`cancel.rs:505`, calling it at `:510`), which writes its held task and the refusal raw, then opens the engine; `core/engine/tests/compaction.rs:118`, the random driver's `Op::Refuse`, for which the driver drops both engines, appends `hold.refused` raw to each log file (`events.db` and `twin.db`), and reopens both, so `refusals >= 2` (`:301`) still counts from the twin log; and `core/engine/tests/origin_and_time.rs:56`, a `reevaluate_hold` call inside `accept`'s `HoldRefused` branch (`:49`), which that call's replacement turns into appending `hold.refused` with that file's `raw` (`:778`).
  - **Kept, its `Reevaluated` branch removed:** `core/engine/tests/projections.rs:70`, `route`, which sends a `hold.resolved` by `reevaluated` through `reevaluate_hold`; the events that reach it (`:229`, and the random events of `:560-581`) are given a decider `decide_hold` accepts at their stakes, or appended raw, and their assertions stay.
  The stop condition fires only if a test of other behaviour must change an assertion.
- **1.5** One repository ADR, numbered from 0155 (`docs/adr/README.md:170`), records the removals and the schema move, and that they pay for the lines Slices 3 to 5 add (ADR-0154's second bullet). It replaces the re-evaluation part of ADR-0025, whose Status line says so, and it has its row in `docs/adr/README.md`. It goes in Proposed and is set Accepted in the PR's last commit (`CLAUDE.md:11-12`).
- **1.6** The test `tools_list_matches_the_base_commit_fixture` in `core/hyalos/tests/mcp.rs` and its fixture `core/hyalos/tests/fixtures/tools_list.json` are committed in the slice's first commit, before the schemas move. The fixture holds the `tools/list` result object, `{"tools": [ … ]}`, written by hand from the base commit's values: every tool's name, title, description, input schema and output schema, in order. A tool with no output schema has no `outputSchema` key, as the serialiser omits it (`core/hyalos/src/mcp/mod.rs:718-719`); `approval_schema` appears inside `list_approvals`'s output schema and `learnings_schema` as its tool's output schema, where they are used (`core/hyalos/src/mcp_cmd.rs:351`, `:389`). After the move the test passes unchanged.

### Contracts

None new. Two existing contracts must not move, and one set of strings is expected to change:

- **The tool list.** `tools/list` answers with the same six tools, in the same order, with the same names, titles, descriptions, input schemas and output schemas. `tools_list_matches_the_base_commit_fixture` pins the whole answer. `core/hyalos/tests/mcp.rs:941-963` and `core/hyalos/tests/os_mcp.rs:156-222` pin the names, unedited. The test compares the fixture's tools with the answer's first tools, in order, so a later slice that appends a tool does not need to edit it. The fixture's first commit is pushed alone, and the fixture does not change again in this slice; later slices change it only as their Contracts say (Slices 3, 4 and 5). Those edits are these: Slices 3 and 4 must each add their one tool's entry (`start_os_task`, `pass_authorisation`) and nothing else, in the same change that appends the tool's name to `mcp.rs`'s list; Slice 4 changes `job_status`'s `description` and Slice 5 `job_result`'s. design.md §2.1 does not widen `job_result`'s output schema (it has none, `core/hyalos/src/mcp_cmd.rs:334`), so Slice 5 edits neither the schema file `core/hyalos/tools.json` nor the fixture's schemas for it.
- **The `reevaluate_hold` strings.** Removing `Engine::reevaluate_hold` also rewrites the strings and doc comments that name it: the `ResolveThroughTheEngineApi` doc comment and error text (`core/engine/src/state.rs:144-147`), the `ReevaluatedAnotherRequest` variant (`:152`), which goes, and the `ThroughTheEngineApi` error text (`:174`). This is expected. No test pins those strings.
- **Reason codes and error text.** Each helper that replaces a copy keeps the text it replaces. That includes `ReasonCode::new(text).unwrap_or_else(ReasonCode::unavailable)` and the flag-value loop's error text (context.md §2.8; `core/hyalos/src/log_cmd.rs:1011` checks it).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That includes any context.md §2.8 line range that no longer holds the code it names.
- Stop if the executor moves the errored-`forbid` tests under `load_with` and one fails; by default the bare evaluator stays and this stop does not apply (ADR-009 Consequences).
- Stop if the removals, the sweep's included, leave the trusted core above 29,091, that is fewer than 430 lines removed. Record n in the progress file and ask the developer before any later slice starts (ADR-010; **Shared contract**, *The line ledger*).
- Stop if `tools_list_matches_the_base_commit_fixture` fails after the move, or if the fixture must change in this slice after its first commit.
- Stop if any existing assertion in `core/hyalos/tests/mcp.rs`, `core/hyalos/tests/os_mcp.rs` or `core/hyalos/src/log_cmd.rs`'s tests must change. This slice only adds a test to `mcp.rs`. Only the engine tests that call `reevaluate_hold` may change, as 1.4 decides them one by one: a test whose subject is `reevaluate_hold` itself is deleted (in a mixed test, only its re-evaluation part), and a test that uses it only to reach a state writes `hold.refused` with its raw writer (`core/engine/tests/cancel.rs:524`) and keeps its assertions. Stop only if a test of other behaviour must change an assertion (ADR-009 Consequences).
- Stop if the schema move needs a change under `core/hyalos/src/mcp/` that takes that part over 931 lines. That is a stop to check the design, not a budget failure (**Shared contract**, *The line ledger*).
- Stop if any removal changes an event, the wire, the manifest or `SCHEMA_VERSION` (`CLAUDE.md:58-63`).

### Verify

```bash
cargo fmt --all --check
# expect: exit 0; CI's lint job
cargo clippy --workspace --all-targets --locked -- -D warnings
# expect: exit 0; CI's lint job
cargo test -p hyalos --locked --test mcp tools_list_matches_the_base_commit_fixture
# expect: CI's test job passes it, at the slice's first commit and at its last (S-06.3, 1.6)
cargo test -p hyalos-engine --locked --test cancel an_old_log_
# expect: CI's test job passes an_old_log_holding_hold_refused_still_replays and an_old_log_with_a_reevaluated_release_still_replays (1.4)
cargo test --workspace --locked
# expect: CI's test job passes with its HYALOS_REQUIRE_* variables; the existing mcp.rs, os_mcp.rs and log_cmd tests pass unedited; the progress file records from the CI log which tests ran and that none was skipped
cargo xtask layout
cargo xtask lines
# expect: exit 0; "  part core/hyalos/src/mcp: <n> / 1000" with n <= 931; "trusted core: <n> / 30000 lines" with n <= 29091; the progress file records n and the lines removed (1.1)
cargo xtask docs
# expect: exit 0 (the threat model still finds tools_cmd::COMMANDS, docs/security/threat-model.md:118)
git log --format=%H --reverse main..HEAD | head -1 | xargs -I{} git show --stat {} -- core/hyalos/tests/mcp.rs core/hyalos/tests/fixtures/tools_list.json
# expect: the slice's first commit adds the test and the fixture (1.6)
gh run list --commit "$(git log --format=%H --reverse main..HEAD | head -1)" --workflow ci.yml --json conclusion --jq '.[0].conclusion'
# expect: success, read after the run finishes; the CI run of the first commit, pushed alone, passed, so the hand-written fixture holds (1.6)
git log --format=%H --reverse main..HEAD | head -1 | xargs -I{} git show --stat --format= {} -- core/hyalos/src/mcp_cmd.rs
# expect: no output; the fixture is written by hand from the base commit's values before any schema moves (1.6)
git diff --stat "$(git log --format=%H --reverse main..HEAD | head -1)"..HEAD -- core/hyalos/tests/fixtures/tools_list.json
# expect: no output; within this slice the fixture does not change after its first commit, which is pushed alone (1.6)
git show --stat --format= "$(git log --format=%H --reverse main..HEAD | head -1)" -- core ':!core/hyalos/tests'
# expect: no output; the first commit touches only tests (1.6)
git diff main...HEAD -- core/hyalos/tests/mcp.rs | grep -E '^-[^-]'
# expect: no output; mcp.rs only gains the new test
git diff --stat main...HEAD -- core/hyalos/tests/os_mcp.rs
# expect: no output
grep -rn "reevaluate_hold\|ReevaluatedAnotherRequest" core/*/src
# expect: no output
grep -rn "reevaluate_hold\|ask_again" core/engine/tests
# expect: no output; each test that called it is deleted or writes hold.refused raw, as 1.4 decides (1.4)
grep -n "fn code(" core/hyalos/src/run_cmd/mod.rs core/hyalos/src/merge_cmd.rs core/broker/src/serve.rs core/engine/src/mint.rs core/plugin/src/lib.rs core/policy/src/cedar.rs
# expect: no output
grep -n "include_str" core/hyalos/src/mcp_cmd.rs
# expect: one line loading core/hyalos/tools.json (1.3)
grep -n "fn local_1_3_the_schema_limits_match_max_tasks" core/hyalos/src/mcp_cmd.rs
# expect: one line (1.3)
grep -nE '"(type|properties|required)":' core/hyalos/src/mcp_cmd.rs
# expect: no output; no input schema, output schema, approval_schema or learnings_schema is built with json! any more (1.3)
grep -n "fn an_old_log_holding_hold_refused_still_replays" core/engine/tests/cancel.rs
# expect: one line (1.4)
grep -n "fn an_old_log_with_a_reevaluated_release_still_replays" core/engine/tests/cancel.rs
# expect: one line (1.4)
grep -n "fn tools_list_matches_the_base_commit_fixture" core/hyalos/tests/mcp.rs
# expect: one line (1.6)
ls docs/adr/0155-*.md
# expect: one file, the repository ADR (1.5)
grep -n "^\*\*Status:\*\* Accepted" docs/adr/0155-*.md
# expect: one line, at the PR's last commit (1.5)
grep -n "^| \[0155\].*| Accepted |$" docs/adr/README.md
# expect: one row for the ADR, Accepted at the PR's last commit (1.5)
grep -n '^\*\*Status' docs/adr/0025-*.md | grep 0155
# expect: one line; its Status line names the ADR that replaces the re-evaluation part (1.5)
for w in include_str reevaluate_hold merge_cmd ReasonCode log_cmd Stamps submit_checked serve.rs tier_group; do grep -qi "$w" docs/adr/0155-*.md || echo "missing $w"; done
# expect: no output; the ADR names each candidate of context.md §2.8 with what happened to it (1.2)
for w in cedar.rs hyalos_substrate::Ending; do grep -qF "$w" docs/adr/0155-*.md || echo "missing $w"; done
# expect: no output; matched case-sensitively, so the bare Cedar evaluator and the shared Ending choice are each named by file or type path (1.2)
```

Extra, not required: with a built `hyalos`, follow `docs/operations/mcp.md:80-91` and send `tools/list` before and after the slice. CI's MCP conformance job runs because `core/` changed (context.md §4).

### Pattern to follow

- `core/hyalos/src/workflow_run.rs:29`: a JSON file in the crate, loaded with `include_str!`.
- `core/hyalos/src/mcp_cmd.rs:261-392`, `:792-810`, `:897-937`: the tool values whose input and output schemas move, and `approval_schema` and `learnings_schema`.
- context.md §2.8: each candidate, with its lines and the evidence that it can go.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Record the starting figures from the last CI `lint` run on `main` (the `cargo xtask lines` step).
2. In the first commit, write the base commit's `tools/list` answer into `core/hyalos/tests/fixtures/tools_list.json` and add `tools_list_matches_the_base_commit_fixture` to `core/hyalos/tests/mcp.rs`. No cargo runs locally, so the fixture, the `tools/list` result object `{"tools": [ … ]}`, is written by hand from the base commit's values: the `json!` values at `core/hyalos/src/mcp_cmd.rs:261-392`, with `approval_schema` and `learnings_schema` where they are used. The first commit touches nothing in `core/` outside `core/hyalos/tests/`. Push the first commit alone and open the PR, then record the CI `test` job's result for that SHA in the progress file. If it fails, amend the first commit and force-push the slice branch (it is not protected) before adding any later commit, so the first commit stays the only one that writes the fixture.
3. Move each tool's `inputSchema` and `outputSchema` to `core/hyalos/tools.json`, one object keyed by tool name (each entry `inputSchema` and, where the tool has one, `outputSchema`), with `approval_schema` and `learnings_schema` as top-level keys, keeping key order; read it once through a fallible path, a missing `outputSchema` being `None` and left out of the tool's JSON as `core/hyalos/src/mcp/mod.rs:718-719` does; make `EngineTools::new` return `Result<Self, String>` and propagate it at `core/hyalos/src/tools_cmd.rs:116`, `:137` and `core/hyalos/src/mcp_cmd.rs:81`; names, titles and descriptions stay in Rust: `preserve_order` is on for the whole build (`CLAUDE.md:53`). The pin test and the `mcp.rs` and `os_mcp.rs` tests must pass unchanged in CI.
4. Make the shared helpers in context.md §2.8's order (`ReasonCode` helper, flag-value loop, `merge_cmd.rs`'s copy, `Stamps`, `submit_checked`, the broker's checks, `Ending`, `tier_group`), with the affected crate's tests in CI after each push.
5. Remove `Engine::reevaluate_hold` and what only it uses, with the strings and doc comments that name it. Delete the engine tests whose subject is `reevaluate_hold` itself, and in the kept ones write `hold.refused` with the test's raw writer (`core/engine/tests/cancel.rs:524`), each as 1.4 decides it (stop only if a test of other behaviour must change an assertion), keep `hold.refused` and its replay, and add `an_old_log_holding_hold_refused_still_replays` (with `cancel.rs:473-486`'s raw and broker assertions) and `an_old_log_with_a_reevaluated_release_still_replays`.
6. Leave the bare Cedar evaluator by default (its stop applies only if the executor moves the errored-`forbid` tests under `load_with` and one fails): no errored-`forbid` test runs under `load_with` today (`core/policy/src/cedar.rs:241-331`), so it stays unless the developer decides otherwise.
7. Count what is left to 430. Sweep `core/` beyond context.md §2.8 for more code that can go with no loss of behaviour, remove it, and record each candidate. If the count still falls short of 430, stop and ask the developer (ADR-010).
8. Write the repository ADR and the ADR-0025 Status clause, then set the ADR Accepted in the last commit.

### Files

- Create: `core/hyalos/tools.json` (the schema file), `core/hyalos/tests/fixtures/tools_list.json`, `docs/adr/0155-<kebab>.md`
- Modify: `core/hyalos/src/mcp_cmd.rs`, `core/hyalos/src/tools_cmd.rs` (the two `EngineTools::new` callers propagate its `Result`), `core/types/src/reason.rs`, the six files with a counted `fn code` (context.md §2.8): `core/hyalos/src/run_cmd/mod.rs` (`:401`), `core/hyalos/src/merge_cmd.rs` (`:161`), `core/broker/src/serve.rs` (`:368`), `core/engine/src/mint.rs` (`:31`), `core/plugin/src/lib.rs` (`:66`) and `core/policy/src/cedar.rs` (`:212`) (`core/engine/src/learnings.rs`'s, `:200`, is test code and stays), `core/hyalos/src/log_cmd.rs`, `core/hyalos/src/run_cmd/parse.rs`, `core/hyalos/src/merge_cmd.rs`, `core/hyalos/src/plugin_cmd.rs`, `core/hyalos/src/run_cmd/drive.rs`, `core/hyalos/src/run_cmd/release.rs`, `core/engine/src/engine.rs`, `core/engine/src/state.rs`, `core/engine/src/lib.rs`, `core/broker/src/serve.rs`, `core/substrate/src/lib.rs`, `core/substrate/src/container.rs`, `core/substrate/src/microvm.rs`, `core/policy/src/cedar.rs`, `core/policy/src/lib.rs`, `core/policy/src/shipped.rs`, `core/policy/tests/shipped.rs`, `core/hyalos/tests/mcp.rs` (the new pin test only; no existing assertion changes), the engine tests that call `reevaluate_hold`, deleted or given a raw `hold.refused` as 1.4 decides each (`core/engine/tests/holds.rs`, `cancel.rs`, `compaction.rs`, `projections.rs`, `origin_and_time.rs`; `cancel.rs` also gains `an_old_log_holding_hold_refused_still_replays` and `an_old_log_with_a_reevaluated_release_still_replays`), `docs/adr/0025-releasing-a-hold-stakes-authority-and-evidence.md` (Status line only), `docs/adr/README.md`, and whatever further `core/` files the sweep's candidates are in (ADR-010)

---

## Slice 2 — The hyalOS start helper

Issue: #627 · Depends on: none · Stories: S-01 · Map: Operator sets up, Agent starts

### Outcome

The install gains `hyalos-task-start`, a `[[bin]]` in the existing `hyalos-os/connect` crate. Given a task the operator set up and a package list, it checks the setup file, fetches with the connector, reads the facts with `task-kernel`, and prints the task identity and the program digest, or a reason code. Nothing in `core/` changes.

### Acceptance

- **S-01.1** (helper side): for a well-formed setup file and package list, the helper prints `task <64 hex>` and `program <64 hex>` taken from `task-kernel task`'s facts over the fetched records, and leaves `guest` and `inputs` in the waiting directory.
- **S-01.2** (helper side): for a name with no setup file (a setup directory that does not exist is the same case), or a name outside `[a-z0-9-]{1,32}`, it prints `os.task_unknown`, and the connector never starts.
- **S-01.5** (helper side): the connector's exit code is mapped as `core/hyalos/src/os_cmd.rs:127-135` maps it: 0 goes on to `task-kernel task`, 2 prints `os.fetch_empty`, and any other code, including 1, a code outside 0 to 2 and the end of a signal (a kill at its limit too), prints `os.fetch_failed`. The helper removes a partial `inputs` file on every failure path, so none of these leaves an `inputs` file.
- **2.1** Given a setup file that is a symbolic link, not a regular file, owned by another user, of a mode other than 600 or 400, empty or over 4,096 bytes, or with a line outside the grammar (one `guest <absolute path>`, then one or more `file <absolute path>`, no `..`; a first word other than `guest` or `file` is outside it), when the helper runs, then it prints `os.task_unusable` and the connector never starts (design.md §2.3; ADR-005). Given a name of `../x`, one holding an uppercase letter, one of 33 characters, or an empty one, then it prints `os.task_unknown` (test `local_2_1_a_bad_name_is_unknown`). Given a setup line whose path holds `..`, a path that is not absolute, or a `guest` line that is not first, then `os.task_unusable` (test `local_2_1_a_bad_line_is_unusable`). Given a guest or a whole file that is a symbolic link, is owned by another uid, or, for the guest, does not exist, then `os.task_unusable` (test `local_2_1_a_linked_or_foreign_guest_is_unusable`). Given a directory where the setup file should be, a group-writable guest, a group-writable whole file, or a whole file that does not exist, then `os.task_unusable` (tests `local_2_1_a_directory_is_unusable`, `local_2_1_a_group_writable_guest_is_unusable`, `local_2_1_a_group_writable_whole_file_is_unusable` and `local_2_1_a_missing_whole_file_is_unusable`). Given a setup file of mode 400 and otherwise well formed, then it is accepted (test `local_2_1_mode_400_is_accepted`).
- **2.2** No line under `core/` changes, and `cargo xtask lines` prints hyalOS's operator side within 12,000.
- **2.3** The helper is a `[[bin]]` in `hyalos-os/connect`, not a new workspace member, so `hyalos-os/Cargo.toml` and `hyalos-os/Cargo.lock` are unchanged. It reads no environment variable that a release build reads (GT8). It has `#![forbid(unsafe_code)]`.
- **2.4** The install step of `docs/operations/hyalos-tasks.md` (`:36`, `:40`) installs `hyalos-task-start` and lists it among the programs the engine starts from `<install>`.
- **2.5** Given a connector that outlives the limit it is run with, when the helper runs, then it is killed and waited for, as `os_launch::waited` does (`core/hyalos/src/os_launch.rs:84`), and the helper prints `os.fetch_failed` and no `inputs` file is left, the stand-in having written part of one before it slept. Given a `task-kernel` that outlives the limit it is run with, then it is killed and waited for the same way, and the helper prints `os.helper_timeout` (as core's `read_facts` gives it, `core/hyalos/src/run_cmd/os.rs:397`). The helper's run-with-limit takes the limit as a parameter; production passes the helper's own `FETCH_LIMIT` constant, 300 seconds, for the connector, and 30 seconds, the value of core's `HELPER_LIMIT` (`core/hyalos/src/os_launch.rs:36`), for `task-kernel task`; core's wait for the helper stays 330 s, 300 + 30 (Slice 3). Tests: the unit test `local_2_5_a_fetch_past_its_limit_is_killed` in the helper's source, which runs a stand-in that writes part of `inputs` and sleeps under a 1-second limit, and asserts the helper prints `os.fetch_failed` and that `inputs` is gone; the unit test `local_2_5_a_slow_task_kernel_is_killed` in the helper's source, which runs a stand-in `task-kernel` that sleeps under a 1-second limit; and the unit test `local_2_5_the_fetch_limit_is_300_seconds`, which pins the constant.
- **2.6** Given a temporary install where `hyalos-source-osv` or `task-kernel` beside the helper is missing, or is writable by its group, when the helper runs, then it prints `os.binary_missing` or `os.install_unsafe` respectively, and neither the connector nor `task-kernel` starts (design.md §2.3, *Install directory*). Tests, one per binary and condition, in `hyalos-os/connect/tests/task_start.rs`: `local_2_6_a_missing_source_osv_is_refused`, `local_2_6_a_missing_task_kernel_is_refused`, `local_2_6_a_group_writable_source_osv_is_refused` and `local_2_6_a_group_writable_task_kernel_is_refused`. Given a run whose real and effective uids, on `/proc/self/status`'s `Uid:` line, differ (a setuid run), then the helper prints `os.install_unsafe` before anything starts. Test: the unit test `local_2_6_a_setuid_run_is_refused` in the helper's source, of a function taking the two uids as parameters.
- **2.7** The helper's `KINDS`, which its facts check uses for `may_touch`, equals the monitor's (`hyalos-os/audit/src/contract.rs:32`, `KINDS: [i32; 2] = [NOTIFY, CHAT]`, whose two names the test resolves through `hyalos-os/audit/src/record.rs:17-18`), compared as integers, since the helper's list is core's `[u32; 2]` (`core/hyalos/src/run_cmd/os.rs:50`) and the monitor's is `[i32; 2]`, so a contract whose kind the monitor knows is not refused `os.facts_unreadable` at the start. The helper takes no dependency on `hyalos-audit` (2.3). Test: the unit test `local_2_7_the_helpers_kinds_are_the_monitors` in the helper's source (a `[[bin]]` cannot be imported by an integration test), which reads the two source files as `core/hyalos/tests/os_run.rs:977-990` does, resolves `NOTIFY` and `CHAT` through `record.rs:17-18`, and compares the integers with the helper's.

### Contracts

The helper is the **Shared contract**, *The task start helper*. The setup file's form and its checks are design.md §2.3, *Task setup file*; it is not signed (GT10). How the helper finds `hyalos-source-osv` and `task-kernel` is design.md §2.3, *Install directory*: in the directory of its own executable, each, and the directory, checked by the same rule as `install_safe(path, dir, user)`, re-implemented with the standard library alone, with `user` the helper's own effective uid from `/proc/self/status` (`core/hyalos/src/os_settings.rs:99-104`) before it starts, else `os.binary_missing` or `os.install_unsafe`. No `PATH` lookup, no fifth argument and no environment variable (GT8). Both children run under a limit passed to the helper's run-with-limit: the connector under `FETCH_LIMIT`, 300 s (`os.fetch_failed` at the limit), and `task-kernel task` under 30 s, the value of core's `HELPER_LIMIT` (`core/hyalos/src/os_launch.rs:36`; `os.helper_timeout` at the limit), each killed and waited for at its limit. Both run with stderr set to null, and the helper prints only its two lines or one reason code (prd Privacy). The guest and each whole file the setup file names get the setup file's full check except its mode-600-or-400 rule: not a symbolic link, a regular file, owned by its own effective uid, `mode & 0o022 == 0`, and the look-open-compare; a missing one, or one that fails, is `os.task_unusable` (design.md §2.3, *Task setup file*).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That includes the connector's arguments and exit codes (`hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-5`) and `task-kernel task`'s fact lines, which `hyalos os fetch` reads at `core/hyalos/src/os_cmd.rs:136` and prints at `:138`.
- Stop if the helper needs a new crate dependency, or a dependency `hyalos-connect` does not already have (`hyalos-os/connect/Cargo.toml`). `cargo xtask review-scope` would need a new reviewed row (`hyalos-os/review/scope.toml:14-17`), and `hyalos-os/Cargo.lock` would change.
- Stop if the helper cannot find the setup file from the setup-directory argument (design.md §2.3, *Task setup file*).
- Stop if hyalOS's operator side would go over 12,000 lines (`crates/xtask/src/hyalos.rs:17`).

### Verify

```bash
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
# expect: exit 0; CI's hyalos-os job (.github/workflows/ci.yml:274-285)
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches -- -D warnings
# expect: exit 0; CI's hyalos-os job, with the test features (.github/workflows/ci.yml:279)
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
# expect: exit 0; CI's hyalos-os job, without them (.github/workflows/ci.yml:280)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
# expect: CI's hyalos-os job passes; the helper's tests in hyalos-os/connect/tests/task_start.rs ran and none was skipped, from the CI log (the command is CI's, .github/workflows/ci.yml:297)
cargo xtask hyalos-unsafe
cargo xtask review-scope
cargo xtask lines
# expect: each exits 0; "hyalOS: <n> / 12000 lines" with n within budget
cargo xtask docs
# expect: exit 0
git diff --stat main...HEAD -- core/ hyalos-os/Cargo.toml hyalos-os/Cargo.lock
# expect: no output (2.2, 2.3)
grep -n 'name = "hyalos-task-start"' hyalos-os/connect/Cargo.toml
# expect: one line (2.3)
grep -n '#!\[forbid(unsafe_code)\]' hyalos-os/connect/src/bin/hyalos-task-start.rs
# expect: one line (2.3)
grep -oE 'fn (s_01_[125]_e1|local_2_1)_[a-z0-9_]+' hyalos-os/connect/tests/task_start.rs | sort -u
# expect: at least one test each for s_01_1_e1, s_01_2_e1, s_01_5_e1, and local_2_1 tests for a symbolic link, mode 644, an unknown key and a missing guest, and local_2_1_a_bad_name_is_unknown, local_2_1_a_bad_line_is_unusable, local_2_1_a_directory_is_unusable, local_2_1_a_group_writable_guest_is_unusable, local_2_1_a_group_writable_whole_file_is_unusable, local_2_1_a_missing_whole_file_is_unusable and local_2_1_mode_400_is_accepted
grep -ohE 'fn local_2_1_[a-z0-9_]+' hyalos-os/connect/src/bin/hyalos-task-start.rs hyalos-os/connect/tests/task_start.rs | sort -u | wc -l
# expect: at least 15, including local_2_1_another_owner_is_refused, local_2_1_empty_is_refused, local_2_1_oversize_is_refused and local_2_1_a_linked_or_foreign_guest_is_unusable in the helper's source (2.1)
grep -nE 'fn local_2_1_(a_bad_name_is_unknown|a_bad_line_is_unusable|a_directory_is_unusable|a_group_writable_guest_is_unusable|a_group_writable_whole_file_is_unusable|a_missing_whole_file_is_unusable|mode_400_is_accepted)' hyalos-os/connect/tests/task_start.rs
# expect: seven lines (2.1)
grep -n 'fn local_2_1_a_linked_or_foreign_guest_is_unusable' hyalos-os/connect/src/bin/hyalos-task-start.rs
# expect: one line (2.1)
grep -nE 'fn local_2_5_(a_fetch_past_its_limit_is_killed|a_slow_task_kernel_is_killed|the_fetch_limit_is_300_seconds)' hyalos-os/connect/src/bin/hyalos-task-start.rs
# expect: three lines (2.5)
grep -nE 'fn local_2_6_a_(missing|group_writable)_(source_osv|task_kernel)_is_refused' hyalos-os/connect/tests/task_start.rs
# expect: four lines, one per binary and condition (2.6)
grep -n 'fn local_2_6_a_setuid_run_is_refused' hyalos-os/connect/src/bin/hyalos-task-start.rs
# expect: one line (2.6)
grep -n 'fn local_2_7_the_helpers_kinds_are_the_monitors' hyalos-os/connect/src/bin/hyalos-task-start.rs
# expect: one line (2.7)
grep -n "hyalos-task-start" docs/operations/hyalos-tasks.md
# expect: the install line and the list of programs the engine starts from <install> (2.4)
```

The helper's integration tests are in `hyalos-os/connect/tests/task_start.rs`. They copy the built helper (the test's `CARGO_BIN_EXE_hyalos-task-start`) into a temporary install beside stand-in `hyalos-source-osv` and `task-kernel` scripts, so the helper finds them beside its own executable. The core fixture shows the pattern (`core/hyalos/tests/os_fixture/mod.rs:33-38`, `:873-880`). Setup-file parsing is tested here, in the connect crate, and not in `core/`. The tests prove:

- S-01.1.e1 (`s_01_1_e1_…`): four package lines give the two digest lines.
- S-01.2.e1 (`s_01_2_e1_…`): `nosuch` gives `os.task_unknown`, as does a setup-directory argument naming a directory that does not exist, and the stand-in connector's log is empty.
- S-01.5.e1 (`s_01_5_e1_…`): the stand-in connector's `fail` gives `os.fetch_failed`, `empty` gives `os.fetch_empty`, and, for the mapping of `core/hyalos/src/os_cmd.rs:127-135`, a stand-in that exits 3 and one that ends by a signal give `os.fetch_failed`; in every case, the stand-in having written part of `inputs` first, the waiting directory holds no `inputs` file afterwards.
- 2.1 (`local_2_1_…`): in `tests/task_start.rs`, a symbolic link, mode 644, an unknown key (a line whose first word is neither `guest` nor `file`: `os.task_unusable`) and a missing guest; a file changed between the look and the open is not tested. The "owned by another user" case cannot be made without root, so the owner comparison is a function of the helper that takes the file's owner and the effective uid as two uids passed as parameters, and `local_2_1_another_owner_is_refused` is its unit test in the helper's source. Also in the helper's source, `local_2_1_empty_is_refused` and `local_2_1_oversize_is_refused` (a file of 0 bytes and one of 4,097 bytes). In `tests/task_start.rs`: `local_2_1_a_bad_name_is_unknown` (`../x`, uppercase, 33 characters, empty: `os.task_unknown`), `local_2_1_a_bad_line_is_unusable` (`..` in a path, a path that is not absolute, `guest` not first: `os.task_unusable`), `local_2_1_a_directory_is_unusable` (a directory at the setup file's path), `local_2_1_a_group_writable_guest_is_unusable` (a guest of mode 664), `local_2_1_a_group_writable_whole_file_is_unusable` (a whole file of mode 664) and `local_2_1_a_missing_whole_file_is_unusable` (a `file` line naming no file), each `os.task_unusable`, and `local_2_1_mode_400_is_accepted`. In the helper's source, `local_2_1_a_linked_or_foreign_guest_is_unusable`, on the guest and whole-file check, which takes the effective uid as a parameter as the owner comparison does: a guest and a whole file that are symbolic links, one whose owner differs from the uid passed, and a guest path that does not exist each give `os.task_unusable`. In each `local_2_1_` case that refuses, the stand-in connector's log is empty.
- 2.5 (`local_2_5_…`): three unit tests in the helper's source; a stand-in connector that writes part of `inputs` and sleeps, run with a 1-second limit, gives `os.fetch_failed` and leaves no `inputs` file; a stand-in `task-kernel` that sleeps, run with a 1-second limit, gives `os.helper_timeout`, and is killed and waited for; and the helper's `FETCH_LIMIT` is 300 seconds.
- 2.6 (`local_2_6_…`): in `tests/task_start.rs`, four tests: a temporary install with `hyalos-source-osv` removed, and one with `task-kernel` removed, each give `os.binary_missing`; one with the stand-in `hyalos-source-osv` made mode 775, and one with the stand-in `task-kernel` made mode 775, each give `os.install_unsafe`. In all four, the stand-in connector's log is empty. In the helper's source, `local_2_6_a_setuid_run_is_refused` passes a real and an effective uid that differ and gets `os.install_unsafe`.
- 2.7 (`local_2_7_…`): in the helper's source, the helper's `KINDS` (`[u32; 2]`) equals the list `hyalos-os/audit/src/contract.rs:32` names (`[i32; 2]`), compared as integers: `NOTIFY` and `CHAT` resolved through `hyalos-os/audit/src/record.rs:17-18`.

### Pattern to follow

- `hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-40`: a hyalOS binary with a documented argument list and exit codes, `forbid(unsafe_code)`, which prints nothing on failure.
- `core/hyalos/src/os_cmd.rs:115-139`: connector, then facts, with the exit-code mapping to `os.fetch_empty` (exit 2) and `os.fetch_failed` (any other code but 0, a signal included; `:127-135`).
- `core/hyalos/src/os_settings.rs:85-104`: `OsSettings::binary` and `install_safe`, the rule the helper applies to its own binaries.
- `core/hyalos/src/run_cmd/os.rs:333-345`: `credential`, the fstat check of a file (not a link, the owner, mode) that the setup-file check mirrors with the standard library's look-open-compare (design.md §2.3, *Task setup file*).
- `hyalos-os/monitor/src/bindings.rs:96`, `:101-102`: `bindings` opens with `libc::O_NOFOLLOW`, and checks the mode with `& 0o022 == 0` and the owner against the effective user. The helper cannot open that way, since `hyalos-connect` has neither `libc` nor `rustix` and either would be a new dependency, so it uses the look-open-compare instead, and compares the owner with its own effective uid, read from `/proc/self/status`, as `bindings` compares it with the effective user.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add the `[[bin]]` entry `hyalos-task-start` to `hyalos-os/connect/Cargo.toml`, beside `hyalos-source-osv`.
2. Write the setup-file reader and its checks (`symlink_metadata`, then open and compare device and inode), with unit tests, including the owner comparison as a function of two uids (the file's owner and the effective uid read from `/proc/self/status`), and the empty and oversize cases.
3. Find `hyalos-source-osv` and `task-kernel` beside the helper's own executable and check them and the directory with `install_safe`'s rule against the effective uid. Start them as processes, the connector and `task-kernel task` each under a limit passed as a parameter (300 s and 30 s in production), and copy the guest.
4. Write the stand-in-driven tests, copying the built helper into a temporary install beside the stand-ins.
5. Add the helper to the install step of `docs/operations/hyalos-tasks.md`.

### Files

- Create: `hyalos-os/connect/src/bin/hyalos-task-start.rs`, `hyalos-os/connect/tests/task_start.rs`
- Modify: `hyalos-os/connect/Cargo.toml` (the `[[bin]]` entry only), `docs/operations/hyalos-tasks.md` (install step)

---

## Slice 3 — Start a hyalOS task and let it wait

Issue: #628 · Depends on: Slice 1, Slice 2 · Stories: S-01, S-02, S-04, S-05, S-06 · Map: Operator sets up, Agent starts

### Outcome

A driving agent calls `start_os_task`, or runs `hyalos start-os`, with a set-up task's name and its inputs, and gets back the v1 task id, the task identity and the program. The task then waits, open, in `hyalos tasks` until the agent stops it or the operator's `hyalos cancel` ends it.

### Acceptance

- **S-01.1**
- **S-01.2** (core side): a setup directory that does not exist is refused `os.task_unknown` before the helper starts, then one that fails `install_safe` `os.task_unusable` (test `local_3_6_a_missing_setup_directory_is_unknown`, 3.6).
- **S-01.3**
- **S-01.4**
- **S-01.5**
- **S-02.5** (operator side): `hyalos cancel <task>` on a waiting task is accepted, the runner ends, and `hyalos tasks` lists the task `cancelled`. Slice 4 proves that the agent's status reads `cancelled`.
- **S-02.6** (stop side): `tasks/cancel` and `hyalos stop <task>` end a waiting task with `task.completed` and no job, and the runner exits. S-02.6.e1 holds for the stop itself. Slice 4 proves the status reading.
- **S-04.1** (`start_os_task` and `start-os`): no tool or command added here signs, revokes, authorises, approves, releases, or cancels for the operator or the customer. The word check in `tools_cmd`'s unit test gains `sign`.
- **S-04.2** (S-04.2.e2): `hyalos tasks` lists a waiting agent-started task as open, with no jobs.
- **S-04.5** (this slice's change set): the trusted core stays at or below 29,521 (**Shared contract**, *The line ledger*).
- **S-05.1** (reply side): the start reply carries `hyalos_task` and `program`, so the agent's user can relay the identity.
- **S-06.1** (`start-os`): the command makes the same call as `start_os_task`, and `COMMANDS` and the tool list stay equal, in order.
- **S-06.2** (`start-os`): S-06.2.e2 holds. A missing input line exits 2 with usage.
- **S-06.3** (start side): `start_job` and `hyalos start <owner/repo> <n>` behave as before (S-06.3.e1).
- **3.1** Given a runner killed while its task waits, when the server starts again (`resume_all`) or `hyalos run --resume <id>` runs, then the task is resumed and still waits, with the same identity (prd Reliability; design.md §2.4, `--resume` row). Test: `local_3_1_a_killed_runner_is_resumed_and_honours_a_cancel` in `core/hyalos/tests/os_agent.rs`, whose oracle is a live runner: after the kill and the server's start, `task-<id>.lock` is held again (a `try_lock` from the test fails), and a cancel file written afterwards ends the task within a deadline loop of up to 10 s that polls every 500 ms, as the agent's stop does (`task.completed` with no job, which `job_status` reads `cancelled`, `cancelled (agent)`).
- **3.2** Given any refused start, then no `task.created` is written, nothing waits, and no `start-*` file or directory is left in `<data>/runs/` (design.md §2.1, `start_os_task` Invariants). Test: `local_3_2_a_refused_start_leaves_no_task_and_no_start_file` in `core/hyalos/tests/os_agent.rs`. A runner removes its own `start-<nonce>.json` and `start-<nonce>.os/` on every exit path before `task.created`. Given a `start-*` entry left by a runner that died, older than 390 s (`FETCH_LIMIT` 300 plus `START_WAIT` 90), naming no `task.created`, and whose `start-<nonce>.lock` no live runner holds, when the next `start_os_task` or `hyalos start-os` passes the helper and takes `os-start.lock`, then it removes that entry; a start refused before the helper succeeds sweeps nothing. An entry's age is its start document's mtime compared with the system clock at the sweep; a clock step can only delay or hasten the removal of an entry that names no `task.created`, and a live runner holds `start-<nonce>.lock`, taken first as `runs::start` takes it today (`core/hyalos/src/runs.rs:219`), which the sweep skips. Tests in `core/hyalos/tests/os_agent.rs`, each setting the entry's mtime with `File::set_modified` (std): `local_3_2_a_stale_start_entry_is_removed`, `local_3_2_a_young_entry_is_kept` (an entry whose mtime is 100 s ago), `local_3_2_an_entry_naming_a_task_is_kept` (an old entry whose document names an ended task in `task.created` is kept; one naming an open task with no `task-<id>.json` is not kept but renamed, which is the new `local_3_2_an_interrupted_rename_is_finished_and_resumed` below), `local_3_2_a_locked_entry_is_kept` (an old entry whose `start-<nonce>.lock` the test holds with `File::try_lock` survives the sweep) and `local_3_2_a_start_refused_before_the_helper_sweeps_nothing` (an old entry is still there after a start the helper refuses). The start lock's limit (design.md §2.3, *Start lock*): `local_3_2_a_held_start_lock_refuses_busy_lock` (the test holds `os-start.lock`; the start is refused `os.busy: lock` after its 30 s of retries, with no `task.created` and no start file left). An interrupted rename (design.md §2.3, *Start document* row): given a runner that died after `task.created` and before its last rename, leaving `start-<nonce>.json` of the hyalOS kind whose `os_request(hyalos_task, program)` equals the request of an open task's `task.created`, with no `task-<id>.json`, when the next start's sweep (under `os-start.lock`, before the duplicate check) or `resume_all` (`core/hyalos/src/runs.rs:448`) runs, then the entry is renamed to `task-<id>.…`, lock first and the document last, the task is resumed as any waiting task, and the sweep never removes the entry, whatever its age; until then `hyalos cancel` refuses the task as not agent-started. The sweep and `resume_all`'s finishing run only under `os-start.lock`, which a live runner holds from before `task.created` until its own rename is finished (design.md §2.3, *Start lock*), so neither sees a rename in progress. Test: `local_3_2_an_interrupted_rename_is_finished_and_resumed` in `core/hyalos/tests/os_agent.rs`.
- **3.3** Repository ADRs, numbered from the next free number after Slice 1's, are added Proposed and set Accepted in the PR's last commit (`CLAUDE.md:11-12`). One (0156) records the agent's start and wait and the task setup file, from ADR-003, ADR-004, ADR-005 and ADR-006. One (0157) amends ADR-0029's rule so that `task.cancelled` by a human is legal for a held task, as today, or for an open task that has had no job at all, ADR-007 as amended by ADR-011, and records the engine rule, `cancel_task`'s `agent_started` argument, checked inside each write attempt against the caught-up state, and the command's check: `hyalos cancel` refuses a task that is not held unless it is an agent-started hyalOS task, told by its `task-<id>.json` start document of the hyalOS kind, so a fix-issue task whose only hold was released, which has no job yet, is still refused by the command, and the fix-issue path is unchanged. Its Status clause goes on ADR-0029 (ADR-007; design.md §1 *Repository ADRs*; design.md §2.4, *Operator's cancel of a waiting task*). Shown by the ADR greps in Verify.
- **3.4** `spec/Job.tla`'s `Cancel` and the simulator's invariants are checked against the widened rule (ADR-007 Consequences). `Cancel(t)` already needs only an open task with no running job (`spec/Job.tla:235-241`), so the spec is expected to need no change: `spec/Job.tla:235-237` already allows the widened rule (ADR-0029), and the engine, which stays stricter (no job at all), catches up to it within what the spec allows. CI's `job spec` job (`.github/workflows/ci.yml:387`), which runs `.github/scripts/check-spec.sh` (`.github/workflows/ci.yml:406`), proves it, and the progress file records that job's result by CI run id. The simulator sweep is CI's `simulation` job, recorded the same way. No simulator invariant encodes the held-only cancel rule (`crates/sim` and `crates/world` searched; `crates/world/src/spec.rs:98` only drops a cancelled task from the open set), so this slice changes none, and CI's `simulation` job confirms it. The engine rule is ADR-007 as amended by ADR-011 (design.md §2.4, *Operator's cancel of a waiting task*): a human's `task.cancelled` is legal for a held task, or for an open task that has had no job at all, which `check_rules` tells from the task's jobs, with the same `self.jobs.values().any(|j| j.task == *task)` scan as `core/engine/src/state.rs:751` (merge tasks only today). `TaskNotHeld`'s text, "only a held task can be cancelled", becomes "only a held task, or an open task with no job, can be cancelled" (`core/engine/src/state.rs:159-161`); the variant keeps its name (renaming it is the executor's choice, recorded in the progress file). Under the state rule a fix-issue task whose only hold was released (no job, so open) is now legal, which is why the `released` case moves below. The fix-issue path stays unchanged because `Engine::cancel_task` takes the command's condition as an argument, whether the task is agent-started: `hyalos cancel` (`core/hyalos/src/operator_cmd.rs:147`) passes true only when its `task-<id>.json` is a start document of the hyalOS kind matching its `task.created` request, and inside each write attempt, against the caught-up state, `cancel_task` accepts a held task, or, only when the argument is true, an open task that has had no job; otherwise it gives the existing not-held refusal (exit 1, `task <id>: ` and `TaskNotHeld`'s text), writing nothing. The state rule on replay stays "held, or open with no job". So a fix-issue task released between the command's check and the append is refused. The engine tests in `core/engine/tests/cancel.rs` change: `only_a_held_task_can_be_cancelled` (`core/engine/tests/cancel.rs:311-341`) loses its `open` case and its `released` case (a task with no job whose only hold was released, so `Open`, `:319-321`, `:327`), which the engine now accepts; both move into the new test `local_3_4_an_open_task_with_no_job_is_cancelled`, whose `open` case, an agent-started task with no job, calls `cancel_task` with the argument true and is accepted, and whose `released` case, the released fix-issue task, calls it with the argument false and is refused `TaskNotHeld` with nothing written, and the old test keeps only its `done` (`Completed`) case and its unknown-task check. Three new tests prove what the engine still refuses: `local_3_4_a_task_with_a_running_job_is_still_refused`, `local_3_4_a_task_that_had_a_job_is_refused` (an open task whose one job has ended, so it has had a job, refused `TaskNotHeld`), and `local_3_4_a_release_between_check_and_write_is_refused` (the argument false, the task's only hold released before the call, so open with no job: refused `TaskNotHeld`, nothing written). Every other existing `cancel_task` call, in `cancel.rs`, `compaction.rs` (`:109`) and `origin_and_time.rs` (`:47`), passes `false`, which accepts exactly what today's rule accepts. A second existing test breaks too: `a_log_that_cancels_what_could_not_be_cancelled_does_not_open` (`core/engine/tests/cancel.rs:537-538`) replays, in its "not held" case (`:569-580`), an open task with no job and a human `task.cancelled`, now legal. That case keeps its name, `"not held"`, and changes to an open task whose job is running, which is still refused; its expected substring, "only a held task", is still in the new text, so it stays. The doc comments that say "held" change with the rule: the `Cancelled` variant's (`core/engine/src/state.rs:28`, "Ended by a decision while held") and the struct's (`:32`, "A held task that was ended by a decision"), and `cancel_task`'s (`core/engine/src/engine.rs:811-814`, "the task must be held"). Beyond these moves, that one case and the added `false` argument, neither existing test changes. The command's check has its own test, `local_3_4_the_operator_cannot_cancel_a_released_fix_issue_task` in `core/hyalos/tests/os_agent.rs`: a task with no job whose only hold was released and no start document of the hyalOS kind, cancelled with the fixture's signed `hyalos cancel <task>`, exits 1 with the not-held refusal, and the log gains no event; and the same task with a planted hyalOS-kind `task-<id>.json` whose request does not match its `task.created` request is still refused, exit 1, with no event. The spec is not changed for the agent's stop or for a refusal before the job either: `spec/Job.tla` models jobs, and its `Complete(t)` needs a succeeded job (`spec/Job.tla:229-233`), so it does not model a task that ends with no job, while `task.completed` with no job is already legal in the engine (`core/engine/src/state.rs:744-746`).
- **3.5** Given `start_os_task` called with an unknown key, an empty `inputs`, an `inputs` line holding a newline, a non-string `inputs` line, no `task`, or a non-string `task`, then each is refused `os.arguments_refused`, the helper is never started (the stand-in helper's log stays empty), no `task.created` is written, and the reply holds none of the values (design.md §2.1, `start_os_task` row; §2.5). Test: `local_3_5_bad_arguments_are_refused_before_the_helper` in `core/hyalos/tests/os_agent.rs`, one case each.
- **3.6** Given a setup directory `<config>/hyalos-os/tasks` that does not exist, when `start_os_task` is called with a well-formed name, then it is refused `os.task_unknown`, the helper is never started (the stand-in helper's log stays empty) and no `task.created` is written; given one that exists but is group-writable, then `os.task_unusable`, with the same effects (design.md §2.3, *Task setup file*). Test: `local_3_6_a_missing_setup_directory_is_unknown` in `core/hyalos/tests/os_agent.rs`, one case each.

### Contracts

- The wait loop is `os_agent::drive` (design.md §2.4, wait-and-run row); in this slice it checks only the cancel file and `task.cancelled`.
- `start_os_task`'s schema entry is in `core/hyalos/tools.json`, the schema file Slice 1 made.
- `start_os_task`, `hyalos start-os`, `COMMANDS` and `INSTRUCTIONS`: design.md §2.1, rows `start_os_task`, `hyalos start-os`, `COMMANDS and DECISIONS` (`start-os` only, appended as the seventh pair) and `INSTRUCTIONS` (`start_os_task` only).
- The start document and the waiting directory: design.md §2.3, including how leftover start entries are removed: a runner removes its own on every exit path before `task.created`, and the next start that passes the helper, under `os-start.lock`, removes one older than 390 s (its start document's mtime against the system clock; an entry whose `start-<nonce>.lock` a live runner holds is skipped) that names no `task.created`; a start refused before the helper succeeds sweeps nothing. A runner that dies between `task.created` and its last rename leaves a start entry that names an open task's `task.created` with no `task-<id>.json`: the sweep (under `os-start.lock`, before the duplicate check) and `resume_all` (`core/hyalos/src/runs.rs:448`) first finish that rename, lock first and the document last, then resume the task as any waiting task; both run only under `os-start.lock`, which the runner holds from before `task.created` until its own rename is finished, so no sweep sees a rename in progress, and `resume_all` takes it with `runs::lock` and leaves the entry for the next sweep or server start if another start holds it; the sweep never removes such an entry; until then `hyalos cancel` refuses the task as not agent-started (fails closed). About 15 lines in `runs.rs`, from the line margin (*The line ledger*).
- `hyalos run --mcp-start`, the `Launcher` wait of 390 s, `--resume`, the agent's stop, and the operator's cancel: design.md §2.4, those rows. `Launcher` gains a `start_os` method that shares `start`'s spawn code; the fix-issue `start` is unchanged. The runner writes `packages` from the start document's `inputs`, one line each, unchanged. `os-start.lock` is taken through the existing `runs::lock` (`core/hyalos/src/runs.rs:194-207`), which is private today and becomes `pub(crate)` so `os_agent` can call it, which locks with `File::try_lock` as the ledger lock does (`core/hyalos/src/run_cmd/os.rs:148-151`), retrying every 500 ms while another start holds it, for at most 30 s (the helper's 330 s plus 30 s stays inside the `Launcher`'s 390 s wait); then the start is refused `os.busy: lock` (the existing code, `core/hyalos/src/run_cmd/os.rs:151`) before `task.created`, its start files removed as on any refusal (design.md §2.3, *Start lock*). Once taken, it is held through `task.created` and the rename of the start files, and released when the last rename is done, before the runner prints `task <id>`. The ledger lock, which the run waits for with no limit (DN7), is a different lock. In this slice the wait loop checks only the cancel file and `task.cancelled`. Slice 5 adds the run.
- The hyalOS runner renames its own start files in `os_agent::start` after `task.created` and before it prints `task <id>` (the server reads `task-<id>.json` after that line): `start-<nonce>.lock`, `.log`, the waiting directory `start-<nonce>.os/` and `.json` become `task-<id>.…`, lock first as the fix-issue loop does (`core/hyalos/src/runs.rs:231-233`), which stays unchanged, and the document last, so `task-<id>.json` exists only once the rest have moved (design.md §2.3, *Waiting directory*), all under `os-start.lock`, which the runner releases after the last rename. A runner that dies in between is finished by the sweep or `resume_all` (the previous contract), which run only under that lock. It counts inside `os_agent.rs`'s start 20.
- The helper: **Shared contract**, *The task start helper*.
- How `core/` starts the helper: through the existing launcher, `os_launch::helper` (`core/hyalos/src/os_launch.rs:56`), with the path `OsSettings::binary` checks (`core/hyalos/src/os_settings.rs:85`), the four arguments of the **Shared contract**, standard input from `/dev/null`, and a `wait` of `FETCH_LIMIT + HELPER_LIMIT` (330 s, `core/hyalos/src/os_launch.rs:36`, `:40`), inside the `Launcher` wait of 390 s. `helper` already clears the environment to `PATH` alone, gives the exit code and the first 64 KiB printed, kills the helper at the wait (`os.helper_timeout`) and answers `os.helper_failed` when it cannot start or wait for it. `wait` is a parameter, so `os_launch.rs` is expected not to change. Before starting the helper, `core/` checks that the setup directory `<config>/hyalos-os/tasks` exists and refuses `os.task_unknown` if it does not, then checks it with `install_safe(dir, true, user)` (`core/hyalos/src/os_settings.rs:96-104`) and refuses `os.task_unusable` if that fails, about 3 lines inside this slice's 140 (design.md §2.3, *Task setup file*).
- `tasks/cancel` and `hyalos stop`: design.md §2.1, that row. `Tools::cancel` finds an agent-started hyalOS task as well as a fix-issue run (`core/hyalos/src/mcp_cmd.rs:1005-1019`): today it answers an unknown task unless `runs::view` (`core/hyalos/src/runs.rs:542`) reads a fix-issue run, so this slice adds a hyalOS-kind lookup in `runs`, beside `view`, which reads `task-<id>.json` of the hyalOS kind whose `os_request(hyalos_task, program)` equals the task's `task.created` request, and `Tools::cancel` uses it when `view` finds nothing. So the agent's stop finds a waiting agent-started task in this slice; widening `task_id`, for `job_status` and `job_result`, stays Slice 4's. The lookup counts inside `runs.rs`'s 40. Any agent credential may read or stop a task, as for fix-issue today (GT5).
- `task.cancelled`'s rule in `check_rules` and `hyalos cancel`'s check: design.md §2.4, *Operator's cancel of a waiting task*. The state rule accepts a human's `task.cancelled` for a held task or an open task that has had no job at all, and refuses a task with a running or ended job; it is the rule on replay; no payload changes. `Engine::cancel_task(at, task, decider, reason, agent_started)` takes the command's condition as its new last argument; inside each write attempt, against the caught-up state, it accepts a held task, or, only when `agent_started` is true, an open task that has had no job, and otherwise refuses `TaskNotHeld`, writing nothing. `cancel_with` (`core/hyalos/src/operator_cmd.rs:147`) passes true only when the hyalOS-kind lookup in `runs` (the one `Tools::cancel` uses, below) finds the task's start document; about 5 lines, taken from the margin (**Shared contract**, *The line ledger*). The doc comments that say "held" change with it: `core/engine/src/state.rs:28` and `:32` (the `Cancelled` variant and struct) and `core/engine/src/engine.rs:811-814` (`cancel_task`, which also gains the argument), which Files lists.
- Resume: `resume_if_stopped` (`core/hyalos/src/runs.rs:412-420`) gains one branch before its `Runs::request` gate, which today returns early unless a fix-issue request reads: when the task's start document `task-<id>.json` is of the hyalOS kind (`"os_start": 1`), it restarts the runner with `hyalos run --resume <id>`, which goes to `os_agent`; `Runs::request` itself stays unchanged (design.md §2.4, `--resume` row). About 5 lines, inside this slice's 140. The other conditions of `resume_if_stopped` (open task, last job not held, not failed, not running) apply to it unchanged.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That includes `Launcher::start`, `resume_if_stopped` and `cancel` (`core/hyalos/src/runs.rs:322-390`, `:412-470`) and the `task.cancelled` rule (`core/engine/src/state.rs:778-785`).
- Stop if `cargo xtask lines` shows the trusted core above 29,521 (**Shared contract**, *The line ledger*; design.md §8 P1; ADR-009 Consequences).
- Stop if `cargo xtask lines` shows `part core/hyalos/src/mcp` above 931, to check the design (**Shared contract**, *The line ledger*).
- Stop if `hyalos cancel` on a waiting agent-started task is still refused once the rule is widened (design.md §8 P2; R4).
- Stop if the widened cancel rule would need a payload or `SCHEMA_VERSION` change (design.md §1: no event changes).
- Stop if `cancel_task` would accept a fix-issue task that is not held: `hyalos cancel` passes false for it, and the fix-issue path is unchanged (3.4; design.md §2.4, *Operator's cancel of a waiting task*).
- Stop if CI's `job spec` or `simulation` job fails on a task ended with no job (the agent's stop or a refusal before the job); the spec is not changed for them (3.4).
- Stop if `core/hyalos/tests/mcp.rs` needs any edit other than appending `"start_os_task"` to the tool-name list at `core/hyalos/tests/mcp.rs:956-963`, whose `assert_eq!` is at `:954` (design.md §8 P5; public-api *Compatibility*).
- Stop if `core/hyalos/tests/fixtures/tools_list.json` needs any edit other than adding `start_os_task`'s one entry (Slice 1, *Contracts*).
- Stop if the runner would need a new environment variable to reach a stand-in install or KVM file (GT8; design.md §7 R5).
- Stop if anything would put the agent credential in the runner's environment (`core/hyalos/src/runs.rs:343`).
- Stop if `Runs::request` must change to resume a hyalOS task: it stays unchanged, while `resume_if_stopped` gains the hyalOS branch (design.md §2.4, `--resume` row; §7 R10).
- Stop if the sweep or `resume_all`'s finishing step can run without `os-start.lock`, or while a live runner is renaming (it holds the lock until its rename is done), or if the start sweep can remove a `start-<nonce>.json` that matches an open task's `task.created`, or if `hyalos cancel` can end a task whose rename was interrupted before the finishing step has run (3.2; design.md §2.3, *Start document* row): the entry is renamed, never removed, and the cancel fails closed.

### Verify

```bash
cargo fmt --all --check
# expect: exit 0; CI's lint job
cargo clippy --workspace --all-targets --locked -- -D warnings
# expect: exit 0; CI's lint job
cargo test -p hyalos --locked --test os_agent
# expect: CI's test job passes them, none skipped, from the CI log
cargo test -p hyalos-engine --test cancel --locked
# expect: the CI log shows the four local_3_4_ tests of cancel.rs ran and passed, and the two changed existing tests, only_a_held_task_can_be_cancelled and a_log_that_cancels_what_could_not_be_cancelled_does_not_open, passed (3.4)
grep -nE 'fn local_3_4_(an_open_task_with_no_job_is_cancelled|a_task_with_a_running_job_is_still_refused|a_task_that_had_a_job_is_refused|a_release_between_check_and_write_is_refused)' core/engine/tests/cancel.rs
# expect: four lines (3.4)
grep -n 'only a held task, or an open task with no job, can be cancelled' core/engine/src/state.rs
# expect: one line, TaskNotHeld's new text (3.4)
grep -n 'fn local_3_4_the_operator_cannot_cancel_a_released_fix_issue_task' core/hyalos/tests/os_agent.rs
# expect: one line; the command refuses a released fix-issue task, also with a planted hyalOS-kind task-<id>.json whose request does not match (3.4)
grep -n '"sign"' core/hyalos/src/tools_cmd.rs
# expect: one line; the decision-word test gains sign (S-04.1)
cargo test -p hyalos --locked --test mcp --test os_mcp --test os_run
# expect: CI's test job passes them; the tool list now ends start_os_task, and tools_list_matches_the_base_commit_fixture passes unedited
cargo test --workspace --locked
# expect: CI's test job passes with its HYALOS_REQUIRE_* variables; the progress file records which tests ran and that none was skipped
cargo xtask layout
cargo xtask lines
# expect: exit 0; "trusted core: <n> / 30000 lines" with n <= 29521; "part core/hyalos/src/mcp: <n> / 1000" with n <= 931
cargo xtask docs
# expect: exit 0
cargo run --release --locked -p hyalos-world --bin sim -- --sweep 0 10000
# expect: CI's simulation job passes, every seed (.github/workflows/ci.yml:378); recorded by run id
.github/scripts/check-spec.sh "${RUNNER_TEMP}/tla2tools.jar"
# runs in CI's spec job only; locally RUNNER_TEMP and the jar are missing
# expect: CI's job spec job passes (.github/workflows/ci.yml:387, :406); recorded by run id (3.4)
grep -oE 'fn (s_0[1-6]_[0-9]+_e[0-9]+|local_3_[0-9])_' core/hyalos/tests/os_agent.rs | sort -u
# expect: at least s_01_1_e1, s_01_1_e2, s_01_1_e3, s_01_2_e1, s_01_3_e1, s_01_3_e2, s_01_4_e1, s_01_5_e1, s_02_5_e1, s_02_6_e1, s_02_6_e2, s_04_2_e2, s_06_2_e2, local_3_1, local_3_2, local_3_4, local_3_5, local_3_6 (S-06.3.e1 is the existing mcp.rs tests, not a test here)
grep -n 'fn local_3_5_bad_arguments_are_refused_before_the_helper' core/hyalos/tests/os_agent.rs
# expect: one line (3.5)
grep -n 'fn local_3_6_a_missing_setup_directory_is_unknown' core/hyalos/tests/os_agent.rs
# expect: one line (3.6)
grep -nE 'fn local_3_1_a_killed_runner_is_resumed_and_honours_a_cancel' core/hyalos/tests/os_agent.rs
# expect: one line (3.1)
grep -nE 'fn local_3_2_(a_refused_start_leaves_no_task_and_no_start_file|a_stale_start_entry_is_removed|a_young_entry_is_kept|an_entry_naming_a_task_is_kept|a_locked_entry_is_kept|a_start_refused_before_the_helper_sweeps_nothing|a_held_start_lock_refuses_busy_lock|an_interrupted_rename_is_finished_and_resumed)' core/hyalos/tests/os_agent.rs
# expect: eight lines (3.2)
git diff main...HEAD -- core/hyalos/tests/mcp.rs | grep -E '^[-+][^-+]'
# expect: only one added line, "start_os_task", inside the tool-name list at core/hyalos/tests/mcp.rs:956-963, and no removed line
diff <(git show main:core/hyalos/tests/fixtures/tools_list.json | jq -c '.tools[]') <(jq -c '.tools[]' core/hyalos/tests/fixtures/tools_list.json | head -n 6)
# expect: no output; the first six entries are main's, unchanged (Slice 1, Contracts); valid once Slice 1 has merged, which Slice 3 depends on, so main holds the fixture
jq '.tools | length' core/hyalos/tests/fixtures/tools_list.json
# expect: 7; the fixture gains only start_os_task's entry
ls docs/adr/0156-*.md docs/adr/0157-*.md
# expect: two files; the numbers follow Slice 1's 0155 (3.3)
grep -n "^\*\*Status:\*\* Accepted" docs/adr/0156-*.md docs/adr/0157-*.md
# expect: one line per file, at the PR's last commit (3.3)
grep -nE "^\| \[015[67]\].*\| Accepted \|$" docs/adr/README.md
# expect: two rows, both Accepted (3.3)
grep -n "^\*\*Status:\*\*.*015[67]" docs/adr/0029-*.md
# expect: one line; the Status line names the ADR that amends its rule (3.3)
```

These dry runs use the `hyalos` binary over stdio with an issued agent credential, against `os_fixture::Machine` with a stand-in `hyalos-task-start` in its install (design.md §6, *integration, over stdio*):

- S-01.1.e1, S-05.1: the start reply holds a v1 task id, a 64-hex `hyalos_task` and `program`, and `waiting_on` with `signature` and `authorisation`. No decision event is logged.
- S-01.1.e2: a second start with the same stand-in identity is refused `os.task_waiting: task <id>`.
- S-01.1.e3: the agent stops the first task, then starts again, and gets a new task id.
- S-01.2.e1, S-01.5.e1: the stand-in helper's `os.task_unknown` and `os.fetch_failed` reach the agent as reason codes, and nothing waits.
- S-01.3.e1, S-01.3.e2: an extra key `program` is refused `os.arguments_refused` before the helper starts. A bad line's refusal does not contain the line.
- S-01.4.e1: a revoked credential is refused, and no task is created.
- S-02.5.e1 (operator side): `decide(program, true)`, then the fixture's signed `hyalos cancel <task>`. The runner exits, and `hyalos tasks` lists it `cancelled`.
- S-02.6.e1, S-02.6.e2 (stop side).
- S-04.2.e2.
- S-06.2.e2: `hyalos start-os advisories` with no input line exits 2.
- S-06.3.e1: the existing `mcp.rs` start tests pass unedited.
- 3.1 (`local_3_1_a_killed_runner_is_resumed_and_honours_a_cancel`): kill the runner, start the server, then assert a runner is alive again: `task-<id>.lock` is held (the test's `try_lock` fails), `hyalos tasks` still lists the task as open with no job, and a cancel file written afterwards ends the task within a deadline loop of up to 10 s that polls every 500 ms, as the agent's stop does (`task.completed` with no job, which `job_status` reads `cancelled`, `cancelled (agent)`).
- 3.2 (`local_3_2_…`): after each refusal, `<data>/runs/` holds no `start-*` entry; a `start-*` entry whose mtime, set with `File::set_modified`, is older than 390 s and which names no `task.created`, left as a dead runner would leave it, is gone after the next start that passes the helper; one whose mtime is 100 s ago is kept; an old one naming an ended task in `task.created` is kept, and one naming an open task with no `task-<id>.json` is renamed, not kept (below); an old one whose `start-<nonce>.lock` the test holds is kept (`local_3_2_a_locked_entry_is_kept`); and an old one is still there after a start the helper refuses; with `os-start.lock` held by the test, a start is refused `os.busy: lock` (`local_3_2_a_held_start_lock_refuses_busy_lock`); and a start entry whose document matches an open task's `task.created`, with no `task-<id>.json`, left as a runner that died before its last rename would leave it (the test plants it with the task's `task.created` request, and ages its mtime past 390 s with `File::set_modified` as a positive control that the sweep spares it), is renamed to `task-<id>.…` with the lock first, survives the sweep, and the task is resumed: `task-<id>.lock` is held by a live runner, and before the rename a signed `hyalos cancel <task>` is refused exit 1 with the not-held refusal and the log gains no event (`local_3_2_an_interrupted_rename_is_finished_and_resumed`).
- 3.4 (`local_3_4_the_operator_cannot_cancel_a_released_fix_issue_task`): a task with no job whose only hold the fixture released, with no start document of the hyalOS kind, is refused by the fixture's signed `hyalos cancel <task>` with exit 1 and the not-held refusal; the log gains no event. Then the test plants a hyalOS-kind `task-<id>.json` for that task whose request does not match its `task.created` request: the cancel is still refused, exit 1, and the log gains no event.
- 3.6 (`local_3_6_a_missing_setup_directory_is_unknown`): with `<config>/hyalos-os/tasks` removed, a start is refused `os.task_unknown`; with it group-writable, `os.task_unusable`; the stand-in helper's log stays empty and no task is created.
- 3.5 (`local_3_5_bad_arguments_are_refused_before_the_helper`): an unknown key, an empty `inputs`, a line holding a newline, a non-string line, a missing `task` and a non-string `task` are each refused `os.arguments_refused`; the stand-in helper's log stays empty, and no task is created.

### Pattern to follow

- `core/hyalos/src/runs.rs:322-390`: `Launcher::start`, the detached runner with the credential removed.
- `core/hyalos/src/runs.rs:412-470`: resume and the cancel file.
- `core/hyalos/src/mcp_cmd.rs:267-391`, `:412-456`: a tool value, its order, and the argument check.
- `core/hyalos/src/tools_cmd.rs:19-26`, `:292-311`: `COMMANDS` and the decision-word test.
- `core/engine/src/state.rs:778-785`: the rule to widen; `:751`, which tells whether a task has had a job.
- `core/hyalos/src/operator_cmd.rs:147-164`: `cancel_with`, which gains the agent-started check.
- `core/hyalos/tests/os_mcp.rs:20-143`: an over-stdio test with an issued credential.
- `core/hyalos/tests/os_fixture/mod.rs:33-38`, `:873-880`: a stand-in program in the fixture install.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Widen `task.cancelled`'s rule to a held task or an open task that has had no job at all, and change the `TaskNotHeld` error text to "only a held task, or an open task with no job, can be cancelled" (`core/engine/src/state.rs:159-161`), keeping the variant's name. In `core/engine/tests/cancel.rs`, move `only_a_held_task_can_be_cancelled`'s `open` and `released` cases into `local_3_4_an_open_task_with_no_job_is_cancelled` (the `open` case an agent-started task, `cancel_task` with `agent_started` true, accepted; the `released` case the released fix-issue task, with `agent_started` false, refused `TaskNotHeld`), keep only its `done` case and its unknown-task check, and add `local_3_4_a_task_with_a_running_job_is_still_refused`, `local_3_4_a_task_that_had_a_job_is_refused` and `local_3_4_a_release_between_check_and_write_is_refused`. Give `cancel_task` its `agent_started` argument, checked inside each write attempt against the caught-up state, and pass `false` at every other existing call. Change `a_log_that_cancels_what_could_not_be_cancelled_does_not_open`'s "not held" case to an open task whose job is running; its expected substring stays. Check the spec and simulator. The command's check in `operator_cmd.rs` follows step 4, once `runs` has the hyalOS-kind lookup, with `local_3_4_the_operator_cannot_cancel_a_released_fix_issue_task`.
2. Add the start document and the waiting directory to `runs.rs`. Dispatch `--mcp-start` and `--resume` by document kind, add the 390-second wait, and give `resume_if_stopped` its hyalOS branch before the `Runs::request` gate, leaving `Runs::request` unchanged. Add the finishing step for an interrupted rename (about 15 lines), which `resume_all` runs before its loop under `os-start.lock` and which step 3's sweep calls.
3. Write `os_agent::start`: write `packages` into the waiting directory, start the helper through `os_launch::helper`, then catch up under `os-start.lock`, finish any interrupted rename (an entry matching an open task's `task.created` with no `task-<id>.json`, which the sweep never removes; `resume_all` does the same first), remove any stale start entry, refuse a duplicate (scan the agent-started start documents under `<data>/runs/` for the same `hyalos_task` whose task is open in the log), write `task.created` with `os_request(identity, program)` (`core/hyalos/src/run_cmd/os.rs:125`), rename the start files to `task-<id>.…`, lock first and the document last, release `os-start.lock` (held since before `task.created`), and only then print `task <id>`. Add the wait loop, `os_agent::drive`, that ends on a cancel file or `task.cancelled`.
4. Add `start_os_task`'s entry (its input schema, and its output schema `{task, hyalos_task, program, waiting_on}`) to `core/hyalos/tools.json` and its `Tool` value (name, title and description) to `mcp_cmd.rs`, dispatch it in `Tools::call`, and widen `Tools::cancel` through the hyalOS-kind lookup in `runs` (Contracts).
5. Add `start-os` to `COMMANDS`, `main.rs` and the usage text, and add `sign` to the word test.
6. Add the fixture's stand-in helper and setup-file writer, then `core/hyalos/tests/os_agent.rs`.
7. Write the two repository ADRs and the ADR-0029 Status clause, then set the ADRs Accepted in the last commit.

### Files

- Create: `core/hyalos/src/os_agent.rs`, `core/hyalos/tests/os_agent.rs`, `docs/adr/<next>-<kebab>.md` (start, wait and setup), `docs/adr/<next+1>-<kebab>.md` (the cancel rule)
- Modify: `core/hyalos/src/runs.rs` (the start document, the launcher's wait, `resume_if_stopped`'s hyalOS branch, the hyalOS-kind lookup beside `view` that `Tools::cancel` uses, and the finishing of an interrupted rename, which `resume_all` runs; `Runs::request` unchanged), `core/hyalos/src/run_cmd/mod.rs`, `core/hyalos/src/mcp_cmd.rs`, `core/hyalos/tools.json` (`start_os_task`'s entry), `core/hyalos/tests/fixtures/tools_list.json` (`start_os_task`'s entry is added, and nothing else), `core/hyalos/src/tools_cmd.rs`, `core/hyalos/src/main.rs`, `core/hyalos/src/lib.rs` (module), `core/engine/src/state.rs` (the rule, the `TaskNotHeld` text, and the doc comments of the `Cancelled` variant and struct, `:28` and `:32`, which say "while held" and "A held task", updated with the rule), `core/engine/src/engine.rs` (only `cancel_task`: its `agent_started` argument, checked inside each write attempt, and its doc comment, `:811-814`, which says "the task must be held", updated with the rule), `core/engine/tests/cancel.rs` (the `open` and `released` cases of `only_a_held_task_can_be_cancelled` move to `local_3_4_an_open_task_with_no_job_is_cancelled`, the `open` case called with `agent_started` true and accepted and the `released` case with false and refused `TaskNotHeld`, and the old test keeps only its `done` case; `local_3_4_a_task_with_a_running_job_is_still_refused`, `local_3_4_a_task_that_had_a_job_is_refused` and `local_3_4_a_release_between_check_and_write_is_refused` are added; every other `cancel_task` call passes `false`; and the "not held" case of `a_log_that_cancels_what_could_not_be_cancelled_does_not_open` becomes an open task with a running job), `core/hyalos/src/operator_cmd.rs` (only `cancel_with`'s agent-started check, passed to `cancel_task`, about 5 lines), `core/engine/tests/compaction.rs` and `core/engine/tests/origin_and_time.rs` (only `false` added to their `cancel_task` calls, `:109` and `:47`), `core/hyalos/tests/os_fixture/mod.rs`, `core/hyalos/tests/mcp.rs` (only `"start_os_task"` appended to the tool-name list at `:956-963`), `core/hyalos/src/os_launch.rs` (only if it must change, which is not expected; record why), `docs/adr/0029-cancelling-a-held-task-and-recording-a-refusal.md` (Status line only), `docs/adr/README.md` (no simulator file: none encodes the held-only rule, 3.4)

---

## Slice 4 — Follow a waiting task and hand it the customer's identifier

Issue: #629 · Depends on: Slice 3 · Stories: S-02, S-03, S-04, S-05, S-06 · Map: People sign and authorise, Agent reads

### Outcome

The agent reads what its waiting task waits on with `job_status` or `hyalos status`: the operator's signature of the named program, the customer's authorisation of the named identity, or both. It hands the task the customer's identifier with `pass_authorisation` or `hyalos pass-authorisation`, and sees the status move on. Nothing it calls signs, authorises or decides.

### Acceptance

- **S-02.1**
- **S-02.2**
- **S-02.5** (read side): after the operator's cancel, the agent's status reads `cancelled`, with the `statusMessage` `cancelled (operator, <reason>)` (design.md §2.2), here `cancelled (operator, cancelled.operator)`. Test: `local_4_1_a_cancelled_waiting_task_reads_cancelled` in `core/hyalos/tests/os_agent.rs`, which also checks that `job_result` then answers `task <id> was cancelled`.
- **S-02.6** (read side): after the agent's stop of a waiting task, its status reads `cancelled`, with the `statusMessage` `cancelled (agent)` (design.md §2.2). Test: `local_4_1_a_stopped_waiting_task_reads_cancelled` in `core/hyalos/tests/os_agent.rs`.
- **S-03.3**
- **S-03.5** (`job_status` side): a fix-issue task's `job_status` answer is unchanged.
- **S-04.1** (`pass_authorisation` and `pass-authorisation`): neither is a decision, and the tool list still holds no tool that signs or admits a program. `pass_authorisation` hands over the customer's identifier and decides nothing: the customer authorised at the notary, and the tool only keeps what they issued (ADR-001). The word check in `tools_cmd`'s unit test gains only `sign` (Slice 3), not `authorise` or `authorisation`, because `authorisation` in the tool's name names the customer's act, not the tool's. S-04.1 is shown by the tool-list test (`core/hyalos/tests/mcp.rs:941-963` and the word check, `core/hyalos/src/tools_cmd.rs:292-311`) and by review.
- **S-04.4**: `list_approvals` has no entry for a waiting agent-started task (design.md §2.1, `list_approvals` row; DS4), pinned by the test `s_04_4_list_approvals_has_no_entry_for_a_waiting_task`.
- **S-04.5** (this slice's change set): the trusted core stays at or below 29,521.
- **S-05.2** (handoff side): `pass_authorisation` checks only the identifier's form, keeps it once in `task-<id>.authorisation`, writes no event and never echoes it.
- **S-06.1** (`pass-authorisation`, and S-06.1.e1 for `status`): the command makes the same call as its tool. `hyalos status <task> --json` gives the same structured content as `job_status`.
- **S-06.2** (`pass-authorisation`): S-06.2.e1 holds for `hyalos pass-authorisation` and for `hyalos result` on an unknown task id, which exit 1 with the tool's error. Bad usage exits 2.
- **S-06.3** (status side): `job_status` and `hyalos status` keep their names, arguments and fix-issue answers.
- **4.1** Given each row of design.md §2.2 up to "Both in place, no job yet", and the row after it, "waits on a leftover job" (both in place, no job, and a busy file `task-<id>.busy` holding `os.busy`, written by the test; design.md §2.3), when the agent reads status, then the MCP state and `statusMessage` are that row's fixed form. Test: `local_4_1_each_waiting_row_reads_its_fixed_status` in `core/hyalos/tests/os_agent.rs`. The runner writes the busy file in Slice 5 (5.3).
- **4.2** Given a runner that stopped while its task waits, when the agent reads status, then the server resumes it (design.md §2.1, `job_status` Invariants; §7 R8), and the message reads `its runner stopped, so it is resuming`. Test: `local_4_2_a_status_call_resumes_a_stopped_runner`.
- **4.3** `pass_authorisation` checks in this order and answers the first that fails: the task exists as an agent-started hyalOS task (`there is no such task`), the identifier's form (`os.authorisation_malformed`), the task still waits (`os.task_not_waiting`; in this slice it is answered once the task has ended, and Slice 5 adds "once a job exists"), then no well-formed identifier already kept (`os.authorisation_given`) (design.md §2.1). Given `pass_authorisation` with a malformed identifier, a second identifier (whether it differs from the first or is identical to it), or a task that is not an agent-started hyalOS task, then it answers `os.authorisation_malformed`, `os.authorisation_given` or `there is no such task`, and no file changes. The reply never contains the identifier. Test: `local_4_3_a_refused_authorisation_changes_no_file_and_echoes_nothing`. Its success half: given a well-formed identifier for a waiting agent-started task, the reply holds no identifier, the file `task-<id>.authorisation` holds it once, and the log gains no event. Test: `local_4_3_pass_authorisation_keeps_the_identifier_once` in `core/hyalos/tests/os_agent.rs`. It writes through `task-<id>.authorisation.tmp` and a hard link, so the final name never holds a partial file (design.md §2.3). Given a final `task-<id>.authorisation` not in the form (mode 600, exactly 64 characters and a newline, as design.md §2.3), then the runner and `job_status` treat it as absent, and `pass_authorisation` with a well-formed identifier replaces it the same way and is not answered `os.authorisation_given`. Test: `local_4_3_a_malformed_file_is_replaced` in `core/hyalos/tests/os_agent.rs`. Given a final `task-<id>.authorisation` of the wrong length, one with no newline, or one of mode 644, written by the test, then each leaves `job_status` at the row waiting on the customer's authorisation. Test: `local_4_3_a_malformed_file_reads_as_waiting_on_authorisation` in `core/hyalos/tests/os_agent.rs`. Given a task that has ended (cancelled, so `task.cancelled`) and, in a second case, an ended task that already keeps a well-formed identifier, when `pass_authorisation` is called with a well-formed identifier, then each answers `os.task_not_waiting` (not `os.authorisation_given`, by the order above) and no file changes. Test: `local_4_3_an_ended_task_answers_task_not_waiting` in `core/hyalos/tests/os_agent.rs`.
- **4.4** A repository ADR records the authorisation handoff (from ADR-001 and ADR-002; design.md §1 *Repository ADRs*). It goes in Proposed and is set Accepted in the PR's last commit. Shown by the ADR greps in Verify.

### Contracts

- `pass_authorisation`'s schema entry, its input schema and its output schema `{task, waiting_on}`, is in `core/hyalos/tools.json`. `job_status`'s description, which this slice changes, stays in Rust in `mcp_cmd.rs`.
- `pass_authorisation`, `hyalos pass-authorisation` and `COMMANDS`: design.md §2.1, those rows (`pass-authorisation` appended as the eighth pair), with its refusal order: task existence, then form, then `os.task_not_waiting`, then `os.authorisation_given` (4.3). In this slice `os.task_not_waiting` is answered once the task has ended. Slice 5 adds "once a job exists".
- `job_status` and `hyalos status`: design.md §2.1, that row, with the `statusMessage` forms of design.md §2.2.
- `list_approvals`: design.md §2.1, that row.
- `INSTRUCTIONS` and descriptions: design.md §2.1, that row (`pass_authorisation`, and `job_status`'s description naming `start_os_task`). Descriptions are free text, not pinned beyond what the slice writes into the fixture.
- The authorisation file: design.md §2.3. `pass_authorisation` writes `task-<id>.authorisation.tmp`, mode 600, holding the 64 characters and a newline, syncs it, then hard-links it to `task-<id>.authorisation` (failing if that name exists) and unlinks the tmp, before the reply, so the final name never holds a partial file. A final file not in that form is treated as absent by the runner, and `pass_authorisation` replaces it the same way instead of answering `os.authorisation_given`; a well-formed one answers `os.authorisation_given`. If the link after the unlink finds a file again, `pass_authorisation` re-reads it once: a well-formed one then answers `os.authorisation_given`; a malformed one again fails the call `os.authorisation_unwritable`, keeping no identifier and never echoing it; the same new code answers any failure to write, sync or link the file (design.md §2.3, *Authorisation file*; §2.5).
- `os_task_view`: it turns an agent-started hyalOS task into an MCP task, apart from the fix-issue `task_view` (design.md §1, *Tools*; `core/hyalos/src/mcp_cmd.rs:1033`). Its structured content has `task_view`'s field set, the `TaskView` that function returns, with the `statusMessage` of design.md §2.2.
- `job_result`'s waiting answer (S-03.3): this slice widens `task_id` (`core/hyalos/src/mcp_cmd.rs:467-474`), which `job_result`'s handler calls (`:975`), so `job_result` on an agent-started hyalOS task with no ended job answers the existing `task <id> is still working…` error, and on a cancelled one the existing `task <id> was cancelled` error (design.md §2.1, `job_result` row). The handler's match itself is unchanged; these answers come from the shared `task_id` widening, counted in this slice's `mcp_cmd.rs` lines (**Shared contract**, *The line ledger*). Slice 5 adds only the ended answer.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). The preflight also records that Slice 1 created `core/hyalos/tools.json`; stop if it is missing. That includes `view`, `task_id` and `task_view` (`core/hyalos/src/mcp_cmd.rs:460-474`, `:1033-1119`) and `open_holds` (`:770-780`).
- Stop if `cargo xtask lines` shows the trusted core above 29,521 (**Shared contract**, *The line ledger*; design.md §8 P1).
- Stop if `cargo xtask lines` shows `part core/hyalos/src/mcp` above 931, to check the design (**Shared contract**, *The line ledger*).
- Stop if `core/hyalos/tests/mcp.rs` needs any edit other than appending `"pass_authorisation"` to the tool-name list at `core/hyalos/tests/mcp.rs:956-963` while `job_status` and `task_id` are widened (design.md §8 P5).
- Stop if `core/hyalos/tests/fixtures/tools_list.json` needs any edit other than `job_status`'s `description` and adding `pass_authorisation`'s one entry (Slice 1, *Contracts*).
- Stop if `Runs::request` must change to read the new document: it stays unchanged, and the resume of a hyalOS task is `resume_if_stopped`'s own branch, from Slice 3 (design.md §2.3, *Start document* Invariants; §2.4, `--resume` row; §7 R10).
- Stop if `pass_authorisation` would need to contact the notary, write an event, or start a run (ADR-001; design.md §2.1).

### Verify

```bash
cargo fmt --all --check
# expect: exit 0; CI's lint job
cargo clippy --workspace --all-targets --locked -- -D warnings
# expect: exit 0; CI's lint job
cargo test -p hyalos --locked --test os_agent --test mcp --test os_mcp
# expect: CI's test job passes them; the tool list ends start_os_task, pass_authorisation; tools_list_matches_the_base_commit_fixture passes
cargo test --workspace --locked
# expect: CI's test job passes with its HYALOS_REQUIRE_* variables; the progress file records which tests ran and that none was skipped
cargo xtask layout
cargo xtask lines
# expect: exit 0; trusted core <= 29521; part core/hyalos/src/mcp <= 931
cargo xtask docs
# expect: exit 0
grep -nE 'fn local_4_1_(each_waiting_row_reads_its_fixed_status|a_cancelled_waiting_task_reads_cancelled|a_stopped_waiting_task_reads_cancelled)' core/hyalos/tests/os_agent.rs
# expect: three lines (4.1; S-02.5 and S-02.6 read side)
grep -oE 'fn (s_0[2-6]_[0-9]+_e[0-9]+|s_04_4|local_4_[0-9])_' core/hyalos/tests/os_agent.rs | sort -u
# expect: also s_02_1_e1, s_02_2_e1, s_03_3_e1, s_06_1_e1, s_06_2_e1, s_04_4, local_4_1, local_4_2, local_4_3
grep -nE 'fn local_4_3_(a_refused_authorisation_changes_no_file_and_echoes_nothing|pass_authorisation_keeps_the_identifier_once|a_malformed_file_is_replaced|a_malformed_file_reads_as_waiting_on_authorisation|an_ended_task_answers_task_not_waiting)' core/hyalos/tests/os_agent.rs
# expect: five lines (4.3)
git diff main...HEAD -- core/hyalos/tests/mcp.rs | grep -E '^[-+][^-+]'
# expect: only one added line, "pass_authorisation", inside the tool-name list at core/hyalos/tests/mcp.rs:956-963, and no removed line
diff <(git show main:core/hyalos/tests/fixtures/tools_list.json | jq -c '.tools[] | if .name == "job_status" then del(.description) else . end') <(jq -c '.tools[] | if .name == "job_status" then del(.description) else . end' core/hyalos/tests/fixtures/tools_list.json | head -n 7)
# expect: no output; apart from job_status's description, the first seven entries are main's (Slice 1, Contracts); here main is the integration branch with Slices 1 to 3 merged, so it holds seven tools and head -n 7 reads the same seven entries from the working tree
jq '.tools | length' core/hyalos/tests/fixtures/tools_list.json
# expect: 8; the fixture gains only pass_authorisation's entry
ls docs/adr/0158-*.md
# expect: one file; the number follows Slice 3's 0157 (4.4)
grep -n "^\*\*Status:\*\* Accepted" docs/adr/0158-*.md
# expect: one line, at the PR's last commit (4.4)
grep -n "^| \[0158\].*| Accepted |$" docs/adr/README.md
# expect: the handoff ADR's row, Accepted (4.4)
```

These dry runs go over stdio against `os_fixture::Machine`:

- S-02.1.e1: a fresh task reads `working`, waiting on the signature of `program` and the authorisation of the identity. `hyalos tasks` shows no `Held` job.
- S-02.2.e1: after `decide(program, true)`, it reads the authorisation row.
- 4.1 (`local_4_1_…`): after `pass_authorisation` with the fixture's `AUTHORISATION` (`core/hyalos/tests/os_fixture/mod.rs:80-84`), it reads the signature-only row, and after signing, "waits for the hyalOS ledger, then runs"; with a busy file the test writes, "waits on a leftover job".
- S-02.5.e1 and S-02.6.e1 (read side; `local_4_1_a_cancelled_waiting_task_reads_cancelled`, `local_4_1_a_stopped_waiting_task_reads_cancelled`): the status reads `cancelled`; the message is `cancelled (operator, cancelled.operator)` after the operator's cancel and `cancelled (agent)` after the agent's stop.
- S-03.3.e1: `job_result` says the task is still working.
- S-04.4 (`s_04_4_…`): `list_approvals` is empty for the waiting task.
- S-06.1.e1: `status --json` equals the tool's structured content.
- S-06.2.e1: an unknown id exits 1.
- 4.2 (`local_4_2_…`): kill the runner, call `job_status`, and the runner is back.
- 4.3 (`local_4_3_…`): each refusal, including a second identifier identical to the first, and no echo; then a well-formed identifier is kept once in `task-<id>.authorisation`, the reply holds no identifier, and the log gains no event; and a malformed final file, written by the test, is replaced by the next `pass_authorisation`; and a final file of the wrong length, with no newline, or of mode 644 leaves `job_status` at the authorisation row (`local_4_3_a_malformed_file_reads_as_waiting_on_authorisation`); and an ended task, with and without a kept identifier, answers `os.task_not_waiting` (`local_4_3_an_ended_task_answers_task_not_waiting`).
- S-03.5.e1 (status side): the existing fix-issue status tests pass unedited.

### Pattern to follow

- `core/hyalos/src/mcp_cmd.rs:1033-1119`: `task_view`, the fix-issue mapping to an MCP task.
- `core/hyalos/src/mcp_cmd.rs:460-474`: `view` and `task_id`, the readers to widen.
- `core/hyalos/src/run_cmd/os.rs:92`: the identifier's form check, a closure inside `parse_args` and not a function to call, so the new code repeats it (64 ASCII letters and digits); the progress file records the line of the new check.
- `core/hyalos/src/os_cmd.rs:145-171`: reading a task from the log's state alone.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add the log-only view of an agent-started task to `os_agent.rs`, and `os_task_view` to `mcp_cmd.rs`.
2. Widen `view` and `task_id` so that a fix-issue task still goes to `task_view` first, unchanged. Through `task_id`, `job_result`'s handler (`core/hyalos/src/mcp_cmd.rs:975`) now answers a waiting agent-started task `task <id> is still working…` (S-03.3.e1) and a cancelled one `task <id> was cancelled`.
3. Add `pass_authorisation`'s entry (its input schema, and its output schema `{task, waiting_on}`) to `core/hyalos/tools.json` and its `Tool` value (name, title and description) to `mcp_cmd.rs`, dispatch it in `Tools::call`, writing the authorisation file once, through its tmp and a hard link, and replacing a malformed one (Contracts).
4. Add `pass-authorisation` to `COMMANDS`, `main.rs` and the usage text, and update `INSTRUCTIONS` and the descriptions.
5. Extend `os_agent.rs`'s tests, including the `list_approvals` pin.
6. Write the handoff ADR, then set it Accepted in the last commit.

### Files

- Create: `docs/adr/<next>-<kebab>.md` (the authorisation handoff)
- Modify: `core/hyalos/src/os_agent.rs`, `core/hyalos/src/mcp_cmd.rs` (including `task_id`, which `job_result`'s handler calls, for its waiting answer), `core/hyalos/tools.json` (`pass_authorisation`'s entry), `core/hyalos/src/tools_cmd.rs`, `core/hyalos/src/main.rs`, `core/hyalos/tests/os_agent.rs`, `core/hyalos/tests/mcp.rs` (only `"pass_authorisation"` appended to the tool-name list at `:956-963`), `core/hyalos/tests/fixtures/tools_list.json` (`job_status`'s description, and `pass_authorisation`'s one entry, added), `docs/adr/README.md`

---

## Slice 5 — Run the task once both are in place, and read its result

Issue: #630 · Depends on: Slice 4 · Stories: S-02, S-03, S-04, S-05, S-06 · Map: Run, Agent reads

### Outcome

Once the operator has signed the program and the customer's identifier is kept, the runner starts the task's one hyalOS job with no further command. It hands the monitor the identifier unchanged and the credentials by descriptor, and ends the job with its link. The agent's `job_result` and `hyalos result`, and the operator's `hyalos os show`, then give the outcome, the reason and where the record is.

### Acceptance

- **S-02.3**
- **S-02.4**
- **S-02.7**: a program revoked while the task waits puts it back to waiting on the signature, never `Held` and never ended. Test: `s_02_7_e1_…` in `core/hyalos/tests/os_agent.rs`.
- **S-02.8**: revoking the agent credential that started a task does not stop or change it, since the runner never holds it. Test: `agent_s_02_8_e1_…` in `core/hyalos/tests/os_agent.rs` (the prefix keeps it apart from the existing `engine_s_02_8_e1_…` at `core/hyalos/tests/os_mcp.rs:156`), in-process: the credential is revoked while `os_agent::drive` waits, and the run still starts and ends as it would have.
- **S-03.1**
- **S-03.2**
- **S-03.4**
- **S-03.5** (`job_result` side): a fix-issue task's `job_result` answer is unchanged, still marked untrusted.
- **S-04.2** (S-04.2.e1): once the job exists, `hyalos os show <task>` shows the task as it shows an operator-started one.
- **S-04.3**
- **S-04.5** (this slice's change set): the trusted core stays at or below 29,521.
- **S-05.2** (run side): the identifier reaches the monitor unchanged as `HYALOS_NOTARY_AUTHORISATION`, and the run is served.
- **S-05.3** and **S-05.4**: the core side is proven by the stub monitor. The identifier reaches the monitor unchanged, and a refusal ends the job `failed os.monitor_failed` with no link. The notary side is the notary's own tests in `hyalos-os/attest/tests/notary.rs`: the existing `adr_0152_an_intent_naming_another_task_is_refused_task_and_spends_nothing` (`hyalos-os/attest/tests/notary.rs:1035`) for another task's identity (S-05.3.e1), and the two new tests of 5.6 and 5.7 (S-05.3.e2, S-05.4.e1).
- **S-06.3** (result side): `job_result` and `hyalos result` keep their names, arguments and fix-issue answers. The operator's `os run` keeps its arguments, output and tests.
- **5.1** After `prepare`, the runner compares `os_request(facts.task, facts.program)`, from the facts `prepare` re-read, with `task.created`'s request; a mismatch is `os.inputs_changed` (design.md §2.5). Given a waiting directory whose files changed after the start, when the run prepares, then no job starts: the runner writes `task-<id>.refused` holding `os.inputs_changed`, then `task.completed` with no job; the status reads `completed`, `ended failed (os.inputs_changed)`, `job_result` is an error carrying that code, and nothing is linked (design.md §2.2, §2.5; §8 P7). Test: `local_5_1_changed_waiting_files_end_the_task_inputs_changed` in `core/hyalos/tests/os_agent.rs`. Given the policy forbids the program at the first admission, then likewise no job starts and the task ends with `os.policy_forbids` in `task-<id>.refused`. Test: `local_5_1_forbidden_at_the_first_admission_starts_no_job`. `Admission::Forbidden` at the second admission, after `job.started`, ends the job `failed` with its reason (design.md §2.4, wait-and-run row), proven by 5.2's `local_5_2_each_admission_maps_as_the_table_says`.
- **5.2** Given a program revoked while the task waits, up to the admission check before `job.started` (which runs after `restart` and `prepare`, with `prepare`'s `may_touch`; `core/hyalos/src/run_cmd/os.rs:153-155`, `:167`), then the staged copy is discarded, the lock released, no job is started, and the task goes back to waiting on the signature and never ends `Held`. A revoke recorded before the admission check that follows `job.started` (and after the one before it) ends the job `failed os.program_unsigned`, never `Held`, and does not return the task to a wait; one recorded after that check does not stop the run or the monitor (GT11; design.md §4; §7 R7; prd M2). GT11's "back to waiting" covers a revoke before the job starts; one after `job.started` ends the job `failed os.program_unsigned`, never `Held` (design.md §2.5). Tests: `local_5_2_a_revoke_before_the_job_returns_the_task_to_waiting` in `core/hyalos/tests/os_agent.rs`, and `local_5_2_a_revoke_after_job_started_fails_the_job` in `core/engine/tests/os_programs.rs`, a deterministic engine test that records `job.started`, then the revoke, and checks the end is `failed os.program_unsigned` (the engine orders the events, so no thread race is needed). The runner maps each admission through one pure function of (stage, admission), the stage being `before_job` or `after_job`: `Admitted` goes on; `Unsigned` before the job returns the task to waiting; `Unsigned` after the job ends it `failed os.program_unsigned`; `Forbidden` before the job ends the task with no job and its reason; `Forbidden` after the job ends the job `failed` with its reason; never `Held`, unlike the operator's `os run`, which ends an unsigned program's job `Held` (`core/hyalos/src/run_cmd/os.rs:169`). Test: `local_5_2_each_admission_maps_as_the_table_says` in `core/hyalos/tests/os_agent.rs`, covering the four (stage, result) pairs beyond `Admitted`. The runner itself ends the job on a revoke after it started: test `local_5_2_the_runner_ends_the_job_on_a_revoke_after_it_started` in `core/hyalos/tests/os_agent.rs`, in-process, whose `after_start` hook (design.md §6, *integration, in-process runner*) revokes the program between `start_os_job_on` and the second admission; the job ends `failed os.program_unsigned`, `job.started` is recorded, and nothing is `Held`. The discard-and-release step (the staged copy removed, the ledger lock released) is its own function. Test: `local_5_2_a_refusal_before_the_job_discards_the_copy_and_releases_the_lock` in `core/hyalos/tests/os_agent.rs`: after it, the staged copy is gone and the test can take the ledger lock.
- **5.3** Given another run holds the ledger lock, when both are in place, then the runner waits for the lock and never answers `os.busy` (DN7; design.md §2.4, wait-and-run row). Tests: `local_5_3_a_held_ledger_is_waited_for` for the wait and the absent `os.busy`, and, for S-02.3.e3 (the status row and the run starting once the lock is released), the separate `s_02_3_e3_…` (Verify), one test per ID. `restart` answers `os.busy: job` only when it cannot kill a leftover process of the marker's monitor (`core/hyalos/src/run_cmd/os.rs:226-231`). Given such a leftover, then the runner writes `task-<id>.busy`, releases the lock and retries at every poll with no limit (ADR-003), `job_status` and `hyalos status` read the waiting row "waits on a leftover job" (design.md §2.2), no job of the task starts and nothing is `Held`; once the leftover is gone, the next poll's `restart` ends the leftover job `failed engine.restarted`, the runner removes the busy file, and the run starts. Test: `local_5_3_a_busy_job_is_retried_and_the_status_stays_waiting` in `core/hyalos/tests/os_agent.rs`. The stand-in is one `kill_session` cannot end, made as `core/hyalos/tests/os_run.rs`'s `engine_7_3_restart_side_a_job_a_killed_engine_left_is_stopped_and_ended_before_preflight` makes it (`:1249-1263`), with no new code and no stubbed seam: `Machine::leftover` leaves a running hyalOS job in the log (`core/hyalos/tests/os_fixture/mod.rs:651`); the test spawns `/usr/bin/setsid sleep 30` and does not reap it, so the child leads its own session (`stat_of`, `core/hyalos/tests/os_fixture/mod.rs:684-694`); and it writes the `job` marker for that job with the child's pid, start time and this boot (`marker_for`, today `core/hyalos/tests/os_run.rs:1058`, which this slice moves unchanged into `core/hyalos/tests/os_fixture/mod.rs` beside `stat_of`, so `os_run.rs` and `os_agent.rs` both use it from there; `Machine::write_marker`, `core/hyalos/tests/os_fixture/mod.rs:643`). `kill_session`'s `SIGKILL` turns the child into a zombie the test has not reaped, which stays in `/proc` in that session at that start time, so `kill_session` returns false at its wait (`core/hyalos/src/os_launch.rs:146-160`) and `restart` answers `os.busy: job` (`core/hyalos/src/run_cmd/os.rs:226-231`). A mismatched start time would not serve: `kill_session` skips such a process and reports the session empty. The test reaps the child (`Child::wait`) to end the wait.
- **5.4** Given a runner killed while its job runs, when it resumes, then `restart` ends the job `failed engine.restarted` under the ledger lock (design.md §2.4, `--resume` row). Test: `local_5_4_a_killed_running_job_ends_engine_restarted`. Given the program signed and a final `task-<id>.authorisation` not in the form (design.md §2.3), when `os_agent::drive` polls, then it treats the file as absent and never starts the monitor. Test: `local_5_4_a_malformed_file_never_starts_the_monitor` in `core/hyalos/tests/os_agent.rs`, in-process: the stub monitor's log stays empty; then, as a positive control, the test writes a well-formed identifier in its place and the stub monitor's log gains one entry.
- **5.5** `Engine::start_os_job_on` starts a hyalOS job on an existing open task, and `start_os_job` keeps its behaviour and callers (design.md §2.4). Test: `local_5_5_start_os_job_on_starts_a_job_on_an_open_task` in `core/engine/tests/os_programs.rs`, which holds `start_os_job`'s tests.
- **5.6** Given the authorised task's run presents an older round of its authorisation after the customer's `--again`, then the notary refuses it before any session and spends nothing. Test (new, test code, in no budget): `adr_0152_an_older_round_after_again_is_refused_before_any_session` in `hyalos-os/attest/tests/notary.rs` (S-05.3.e2).
- **5.7** Given a well-formed identifier the customer never issued, then the notary refuses it before any session and spends nothing. Test (new, test code, in no budget): `adr_0152_an_identifier_never_issued_is_refused_before_any_session` in `hyalos-os/attest/tests/notary.rs` (S-05.4.e1).

### Contracts

- The wait-and-run loop `os_agent::drive`, `Engine::start_os_job_on`, and `--resume` for a running job: design.md §2.4, those rows. The loop is a library function, so a test can call it in-process; its `after_start` hook, an `FnOnce` called once between `start_os_job_on` and the second admission, is the one test seam, and `hyalos run` passes a no-op (design.md §6, *integration, in-process runner*). `drive` reads `task-<id>.authorisation` and passes its 64 characters as `prepare`'s `id`, the argument `run` fills from `parse_args` (`core/hyalos/src/run_cmd/os.rs:145-146`, `:153`), so `prepare`'s signature does not change.
- The runner's order under the ledger lock (design.md §2.4, wait-and-run row; §4): `restart`; `prepare`, which re-reads the facts and gives `may_touch` (`core/hyalos/src/run_cmd/os.rs:153-155`), followed by the comparison of `os_request(facts.task, facts.program)` with `task.created`'s request (5.1); `admit_program(program, may_touch)`, a first admission that is new (today `run` admits only after the job starts, `core/hyalos/src/run_cmd/os.rs:167`), where `Unsigned` discards the staged copy, releases the lock and returns the task to waiting on the signature, no job having started, and a `prepare` refusal or `Forbidden` ends the task with no job (the reason codes bullet below); `start_os_job_on`; the two existing steps that follow it, the rename of the staged copy `staging` to `runs/<job seq>` and the write of the `job` marker (`core/hyalos/src/run_cmd/os.rs:160-166`); `admit_program` again, the existing call (`:167`), where `Unsigned` ends the job `failed os.program_unsigned`, never `Held`, and `Forbidden` ends it `failed` with its reason; then `credentials`, `monitor` and `end_os_job`. `start_os_job`'s doc comment (`core/engine/src/engine.rs:1250-1251`), which says no hyalOS task exists without its job, is updated.
- The reused `restart` answers `os.busy: job` only when it cannot kill a leftover process of the marker's monitor (`core/hyalos/src/run_cmd/os.rs:226-231`). Then the runner writes the busy file `task-<id>.busy`, releases the lock and tries again at the next poll, as for the ledger lock (DN7), with no limit on the retries (ADR-003). The agent's status reads "waits on a leftover job" (design.md §2.2, §2.3), and the operator or the agent may cancel (design.md §2.4, wait-and-run row). The runner removes the busy file once `restart` passes.
- `job_result` and `hyalos result`: design.md §2.1, that row. Slice 4 already answers a waiting or cancelled agent-started task through `task_id`; this slice adds only the ended answer: the outcome, the reason and, on success, the record fields and path, built in `os_task_view`'s ended rows. Its description names `start_os_task` and stays in Rust in `mcp_cmd.rs`; its entry in the schema file `core/hyalos/tools.json` does not change.
- `pass_authorisation`'s `os.task_not_waiting` once a job exists: design.md §2.1. It stays third in the order (task existence, form, `os.task_not_waiting`, `os.authorisation_given`; Slice 4, 4.3).
- The `statusMessage` rows "Job running", "Ended", "Refused before its job started" and the runner notes: design.md §2.2. An agent stop while the job runs interrupts the monitor, and the job ends `failed run.interrupted`, read as `completed`, `ended failed (run.interrupted)`; the two "Cancelled" rows are only for a task cancelled by the operator, or one that ended with no job and no `task-<id>.refused`.
- The run-time reason codes: design.md §2.5. A refusal before `start_os_job_on`, from `prepare` (a group A code), from the runner's `os.inputs_changed` comparison after `prepare` returns, or `Admission::Forbidden` at the first admission, starts no job: the runner writes `task-<id>.refused` (the reason code only), then `task.completed` with no job, as an agent stop does (legal today, `core/engine/src/state.rs:744-746`); the status reads `completed`, `ended failed (<reason>)`, and `job_result` is an error carrying the code. `Admission::Forbidden` at the second admission ends the job `failed` with its reason. The agent path builds its own `Stop` with 30 minutes (as `core/hyalos/src/run_cmd/os.rs:137-138` builds the operator's; the monitor reads it at `:407-425`) and so passes the monitor a fixed 30-minute deadline, counted from the run's start, which is when the monitor starts; the operator's `os run` keeps `--minutes`. The wait before it has no limit (GT6).
- `run_cmd::os::run` is split for reuse. `restart`, `prepare`, `credentials` and `monitor` (`core/hyalos/src/run_cmd/os.rs:209`, `:351`, `:268`, `:407`), private today, become `pub(crate)` so `os_agent` can call them; `runs::lock` became `pub(crate)` in Slice 3. The operator's `os run` keeps its behaviour, arguments and output (design.md §1, *hyalOS run path*).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That includes `run_cmd::os::run`, `prepare`, `credentials` and `monitor` (`core/hyalos/src/run_cmd/os.rs:145-203`, `:268-292`, `:351-390`, `:407-455`) and `start_os_job` (`core/engine/src/engine.rs:1252`).
- Stop if `cargo xtask lines` shows the trusted core above 29,521 (**Shared contract**, *The line ledger*; design.md §8 P1; ADR-009 Consequences: find a removal of its own, or stop).
- Stop if `cargo xtask lines` shows `part core/hyalos/src/mcp` above 931, to check the design (**Shared contract**, *The line ledger*).
- Stop if `core/hyalos/tests/mcp.rs` needs any edit while `job_result` is widened. This slice adds no tool, so the tool-name list at `:956-963` does not change either (design.md §8 P5).
- Stop if `core/hyalos/tests/fixtures/tools_list.json` or the schema file `core/hyalos/tools.json` needs any edit other than `job_result`'s `description` in the fixture. design.md §2.1 does not widen `job_result`'s output schema, which stays none, so its JSON entry does not change (Slice 1, *Contracts*).
- Stop if either new notary test of 5.6 or 5.7 cannot pass without a change to `hyalos-os/notary` (design.md §1: the notary does not change).
- Stop if any existing `core/hyalos/tests/os_run.rs` assertion must change for the split of `run` (prd Non-goals: the operator's `os` commands are unchanged).
- Stop if the in-process runner tests cannot run a job through `os_agent::drive` with the stand-in KVM file. Tests that stop at the wait do not prove the run (design.md §8 P6; §7 R5).
- Stop if any path would end an agent-started job `Held`, or start a second job on one task (design.md §4, illegal transitions).
- Stop if the agent credential, or any credential, would reach the monitor other than by descriptor (ADR-0151; S-04.3).

### Verify

```bash
cargo fmt --all --check
# expect: exit 0; CI's lint job
cargo clippy --workspace --all-targets --locked -- -D warnings
# expect: exit 0; CI's lint job
cargo test -p hyalos --locked --test os_agent --test os_run --test mcp --test os_mcp
# expect: CI's test job passes them; os_run.rs and mcp.rs assertions unedited; no test skipped (core/hyalos/tests/os_run.rs:11), from the CI log
cargo test --workspace --locked
# expect: CI's test job passes with its HYALOS_REQUIRE_* variables; the progress file records which tests ran and that none was skipped
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
# expect: CI's hyalos-os job passes, including the notary tests of 5.6 and 5.7 and adr_0152_an_intent_naming_another_task_is_refused_task_and_spends_nothing, none skipped
cargo xtask layout
cargo xtask lines
# expect: exit 0; trusted core <= 29521; part core/hyalos/src/mcp <= 931
cargo xtask docs
# expect: exit 0
cargo run --release --locked -p hyalos-world --bin sim -- --sweep 0 10000
# expect: CI's simulation job passes, every seed (.github/workflows/ci.yml:378), because Engine::start_os_job_on is new; recorded by run id
grep -oE 'fn (s_0[2-6]_[0-9]+_e[0-9]+|local_5_[0-9])_' core/hyalos/tests/os_agent.rs | sort -u
# expect: also s_02_3_e1, s_02_3_e2, s_02_3_e3, s_02_4_e1, s_02_7_e1, s_03_1_e1, s_03_2_e1, s_03_4_e1, s_04_2_e1, s_04_3_e1, s_04_3_e2, s_05_2_e1, s_05_3_e1, local_5_1, local_5_2, local_5_3, local_5_4; S-05.3.e2 and S-05.4.e1 are not in this file, their tests being the notary's, 5.6 and 5.7, which the grep on `hyalos-os/attest/tests/notary.rs` below finds
grep -n "fn agent_s_02_8_e1_" core/hyalos/tests/os_agent.rs
# expect: one line (S-02.8)
grep -nE "fn local_5_2_(each_admission_maps_as_the_table_says|a_refusal_before_the_job_discards_the_copy_and_releases_the_lock|a_revoke_before_the_job_returns_the_task_to_waiting|the_runner_ends_the_job_on_a_revoke_after_it_started)" core/hyalos/tests/os_agent.rs
# expect: four lines (5.2; the second-admission Forbidden of 5.1 is `each_admission_maps_as_the_table_says`'s)
grep -nE "fn local_5_1_(changed_waiting_files_end_the_task_inputs_changed|forbidden_at_the_first_admission_starts_no_job)" core/hyalos/tests/os_agent.rs
# expect: two lines (5.1)
grep -nE "fn local_5_3_(a_held_ledger_is_waited_for|a_busy_job_is_retried_and_the_status_stays_waiting)" core/hyalos/tests/os_agent.rs
# expect: two lines (5.3, the ledger wait and the os.busy: job retry)
grep -nE "fn local_5_4_(a_killed_running_job_ends_engine_restarted|a_malformed_file_never_starts_the_monitor)" core/hyalos/tests/os_agent.rs
# expect: two lines (5.4)
grep -n "fn local_5_5_" core/engine/tests/os_programs.rs
# expect: one line (5.5)
grep -n "fn local_5_2_a_revoke_after_job_started_fails_the_job" core/engine/tests/os_programs.rs
# expect: one line (5.2)
grep -nE "fn adr_0152_(an_intent_naming_another_task_is_refused_task_and_spends_nothing|an_older_round_after_again_is_refused_before_any_session|an_identifier_never_issued_is_refused_before_any_session)\(" hyalos-os/attest/tests/notary.rs
# expect: three lines (5.6: S-05.3.e2; 5.7: S-05.4.e1; and the existing adr_0152 test)
git diff --stat main...HEAD -- core/hyalos/tests/mcp.rs hyalos-os/notary/
# expect: no output
git diff main...HEAD -- core/hyalos/tests/os_run.rs | grep -E '^[-+][^-+]'
# expect: only the marker_for move: the lines of fn marker_for and its doc comment removed, and at most an import of it from os_fixture added; no assertion changes (5.3)
grep -n "fn marker_for" core/hyalos/tests/os_fixture/mod.rs core/hyalos/tests/os_run.rs
# expect: one line, in os_fixture/mod.rs (5.3)
diff <(git show main:core/hyalos/tests/fixtures/tools_list.json | jq -c '.tools[] | if .name == "job_result" then del(.description) else . end') <(jq -c '.tools[] | if .name == "job_result" then del(.description) else . end' core/hyalos/tests/fixtures/tools_list.json | head -n 8)
# expect: no output; apart from job_result's description, the entries are main's (Slice 1, Contracts); here main is the integration branch with Slices 1 to 4 merged, so it holds eight tools, Slice 4's change to job_status's description is already on it and is not masked, and head -n 8 reads the same eight entries from the working tree
jq '.tools | length' core/hyalos/tests/fixtures/tools_list.json
# expect: 8; this slice adds no tool
git diff --stat main...HEAD -- core/hyalos/tools.json
# expect: no output; job_result's schema entry does not change
```

These dry runs call `os_agent::drive` in-process on a thread, with `Machine::live(scenario)`, `kvm()` and a short `Stop` (design.md §6, *integration, in-process runner*), then read over stdio:

- S-02.3.e1: the identifier is kept, then `decide(program, true)`, and the stub monitor starts.
- S-02.3.e2: the program is signed, then the identifier is written, and it starts. The recorded identity equals the start's.
- S-02.4.e1: with the program unsigned, every tool and command is called in turn. The stub monitor log stays empty, and the program stays unsigned.
- S-03.1.e1: the `job_result` fields, with `record_sha256` equal to `STUB_RECORD_SHA256` (`core/hyalos/tests/os_fixture/mod.rs:80-84`) and the record path `<data>/hyalos-os/runs/<job>/record`.
- S-03.2.e1, S-05.3.e1 (core side): a refusing stub monitor, which prints the marker `STUB-MONITOR-TEXT` before it exits non-zero, ends the job `failed os.monitor_failed`, with no link; neither `job_result`'s answer nor `job_status`'s contains `STUB-MONITOR-TEXT`.
- S-03.4.e1: read only at the start and after the end.
- S-04.2.e1: `hyalos os show <task>` shows the job and link with `descriptor_held`.
- S-04.3.e1, S-04.3.e2: for S-04.3.e1 the test runs itself again in a child process whose environment holds `HYALOS_AGENT_CREDENTIAL`, and the child calls `drive`; the planted `HYALOS_AGENT_CREDENTIAL` is there only to show that it never reaches the monitor, the runner never reading it (GT11), as `core/hyalos/tests/os_run.rs`'s S-01.7.e1 does (an ID of the hyalOS run tests, not this pack's; its child-process note at `:10-11`, the `CHILD` variable at `:58-59`, the re-run with `Command::new(std::env::current_exe()?)` and `.env(…)` at `:190-196`, and the test at `:292-300`), since edition 2024 makes `std::env::set_var` unsafe and the workspace forbids `unsafe`; the parent then checks the stub's recorded descriptors, environment and arguments: the contract's credential arrives as a descriptor, and neither the agent credential's value nor `HYALOS_AGENT_CREDENTIAL` is in the environment or the arguments; and a symlinked credential refused `os.*_credential_unusable`.
- S-05.2.e1: the stub's recorded `HYALOS_NOTARY_AUTHORISATION` equals the passed identifier.
- 5.1 to 5.5: the tests named in Acceptance: two for 5.1; for 5.2 `local_5_2_a_revoke_before_the_job_returns_the_task_to_waiting`, `local_5_2_each_admission_maps_as_the_table_says` (which also covers `Admission::Forbidden` at the second admission), `local_5_2_a_refusal_before_the_job_discards_the_copy_and_releases_the_lock`, `local_5_2_the_runner_ends_the_job_on_a_revoke_after_it_started` (its `after_start` hook revokes; the job ends `failed os.program_unsigned` with `job.started` recorded, never `Held`) and the engine test; two for 5.3 and two for 5.4; one for 5.5.
- S-02.7.e1 (`s_02_7_e1_…`): with the identifier kept and the program signed, the operator revokes before the ledger lock is taken. The status reads the signature-only row, no job exists, and nothing is `Held`.
- S-02.8.e1 (`agent_s_02_8_e1_…`): the agent credential is revoked while the task waits; the test then signs, and the run starts.
- S-02.3.e3 (`s_02_3_e3_…`, with 5.3, separate from `local_5_3_a_held_ledger_is_waited_for`): the test holds the ledger lock, both are in place, the status reads "waits for the hyalOS ledger, then runs", and the run starts once the lock is released.
- The `os.busy: job` retry (`local_5_3_a_busy_job_is_retried_and_the_status_stays_waiting`): a leftover job in the log and a marker naming an unreaped `setsid sleep 30` child of the test, which `kill_session` turns into a zombie it cannot remove (5.3), make the reused `restart` answer `os.busy: job`; the runner writes `task-<id>.busy`, releases the lock and tries again at every poll, the status reads "waits on a leftover job", no job of the task is started and nothing is `Held`; after the test reaps the child, `restart` ends the leftover job `failed engine.restarted`, the busy file is gone, and the run starts.
- S-03.5.e1 and S-06.3 (result side): the existing `mcp.rs` and `os_run.rs` tests pass, `mcp.rs` unedited and `os_run.rs` edited only by the `marker_for` move (5.3).

The notary's own refusal is proven by the notary's tests (ADR-0152; GT4): the existing `adr_0152_an_intent_naming_another_task_is_refused_task_and_spends_nothing` and the two new tests of 5.6 and 5.7, which follow its pattern (`hyalos-os/attest/tests/notary.rs:1030-1050`). The real run is Slice 6.

### Pattern to follow

- `core/hyalos/src/run_cmd/os.rs:145-203`: `run`, the sequence to split and reuse.
- `core/hyalos/src/run_cmd/release.rs:121-157`: a runner's polling wait with `catch_up`.
- `core/hyalos/tests/os_fixture/mod.rs:424-471`: `os_run_with` and `os_run_while`, which drive a run in-process while the test acts.
- `core/hyalos/tests/os_run.rs:2215-2222`: the operator's fetch, sign and run path end to end.
- `core/hyalos/src/os_cmd.rs:141-171`: the result facts from the job and its `LinkImage`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add `Engine::start_os_job_on`, with engine tests, and update `start_os_job`'s doc comment (`core/engine/src/engine.rs:1250-1251`), which says no hyalOS task exists without its job: an agent-started task exists before its job, and may end with none.
2. Split `run_cmd::os::run` so the lock, `restart`, `prepare`, `credentials`, `monitor` and the job's end can be called alone. Run `os_run.rs` unchanged.
3. Extend `os_agent::drive` past the wait: take the ledger lock by polling, then `restart`, `prepare` with the facts re-read (it gives `may_touch`; pass the kept identifier as its `id`), the `os_request` comparison of 5.1 (`os.inputs_changed` on a mismatch), `admit_program(program, may_touch)` (on `Unsigned`, discard the staged copy, release the lock and wait again on the signature; on a `prepare` refusal, an `os.inputs_changed` mismatch or `Forbidden`, discard the copy, write `task-<id>.refused` and `task.completed` with no job, and exit), start the job with `start_os_job_on`, rename the staged copy to `runs/<job seq>` and write the `job` marker as `run` does (`core/hyalos/src/run_cmd/os.rs:160-166`), admit again (on `Unsigned`, end the job `failed os.program_unsigned`; on `Forbidden`, end it `failed` with its reason), `credentials`, `monitor`, then end.
4. Extend `os_task_view` with the running and ended rows, and give `job_result` its ended answer (outcome, reason, and on success the record fields and path); its waiting answer is Slice 4's.
5. Write the in-process tests and the over-stdio result tests.

### Files

- Modify: `core/hyalos/src/os_agent.rs`, `core/hyalos/src/run_cmd/os.rs`, `core/hyalos/src/mcp_cmd.rs` (including `job_result`'s description, which stays in Rust), `core/hyalos/tests/fixtures/tools_list.json` (`job_result`'s description only), `core/hyalos/src/runs.rs`, `core/engine/src/engine.rs`, `core/engine/tests/os_programs.rs`, `core/hyalos/tests/os_agent.rs`, `core/hyalos/tests/os_fixture/mod.rs` (including `marker_for`, moved from `os_run.rs`), `core/hyalos/tests/os_run.rs` (only the `marker_for` move, 5.3), `hyalos-os/attest/tests/notary.rs` (the two new tests of 5.6 and 5.7 only). Not modified: the schema file `core/hyalos/tools.json`.

---

## Slice 6 — The operations pages and the Archon proof on bot1

Issue: #631 · Depends on: Slice 5 · Stories: S-05, S-06, S-07 · Map: Operator sets up, Agent starts, People sign and authorise, Run, Agent reads, Customer verifies

### Outcome

`docs/operations/mcp.md` and `docs/operations/hyalos-tasks.md` describe the agent's path. Two committed Archon workflows, the task workflow and the hand-launched pass workflow whose bash node hands over the customer's identifier, the wait node's script, their MCP config and an operations page drive the advisories task on bot1 from start to a record that the customer's own `hyalos-verify` accepts. The run's ids are recorded in this slice's progress file.

### Acceptance

- **S-05.1** (verifier side): after the run, the customer's verifier passes the record, which it refuses if the record's task is not the one its guest and inputs give (`hyalos-os/audit/src/record.rs:259`). The verifier prints no input-record lines (`docs/operations/verify-a-hyalos-record.md` §6; `hyalos-os/audit/src/report.rs:30-116`), but the record it accepts is JSON whose `inputs_hex` holds every input record (`hyalos-os/audit/src/record.rs:144`), and it refuses the record unless those inputs and the guest give the record's task (`:248-261`). So the customer reads the exact input records from the record their own verifier accepted (DN3): step 4 of the end-to-end run decodes each `inputs_hex` entry (`jq -r '.inputs_hex[]' <record> | xxd -r -p`) and records that those decoded entries, in order, are the records framed in the run directory's one `inputs` file (the `hyalos.inputs/2` form, `hyalos-os/ABI.md:136-141`: the whole files byte-for-byte, then the data records, as the connector writes them, `hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-5`), checked by the developer, and that the record's `sha256sum` equals `job_result`'s `record_sha256`. Printing them from the verifier itself would change `hyalos-verify` and its release (ADR-0131), which this pack does not do.
- **S-05.2** (end to end): on bot1, the customer's real identifier, passed by the pass workflow's bash node through `hyalos pass-authorisation`, gets the run served.
- **S-05.5**
- **S-06.4**
- **S-07.1**
- **S-07.2**
- **S-07.3**
- **S-07.4**
- **S-07.5**
- **S-07.6**
- **6.1** `docs/operations/hyalos-tasks.md` sets out the task setup file and the agent's path. It replaces the statement at `:212` with design.md §2.6's wording, and gives one sentence for each point design.md §2.6 lists for the page. It says that a waiting task blocks `log compact` and `prune` until it is cancelled (design.md §7 R2; §8 P3), and that after a reboot a waiting task resumes on the next server start or status call (R8). The rule at `:9` stays. It lists the task names an agent may start (for this pack, `advisories`); no tool lists them (design.md §2.1).
- **6.2** `docs/operations/mcp.md` lists `start_os_task`, `pass_authorisation`, `hyalos start-os` and `hyalos pass-authorisation`, and the statuses of design.md §2.2. It says that a cancelled end names who ended it, `cancelled (operator, <reason>)` or `cancelled (agent)`, and that a task the agent stopped while it waited (`task.completed` with no job) reads `cancelled`, `cancelled (agent)` in `job_status` and is listed `completed` by `list_tasks`, which is unchanged (design.md §2.1); that a task refused before its job started reads `completed`, `ended failed (<reason>)`; and that a stop while the job runs ends it `failed run.interrupted` (design.md §2.2). It says that any agent credential may pass the identifier for any waiting task, as for stop (GT5), that the first kept stands (DR4), and that a wrong one fails the run at the notary once the program is signed (ADR-001, S-05.3), and, while the program is still unsigned, the operator may end the task with `hyalos cancel` (design.md §2.6).
- **6.3** The Archon page names the model provider as an outside party (GT11), in the words "the model provider is an outside party", and says that the pass workflow's node is a bash node with no model, so no model provider sees the identifier. It says, as `docs/operations/mcp.md` does, that any agent credential may pass the identifier for any waiting task, as for stop (GT5), that the first kept stands (DR4), and that a wrong one fails the run at the notary once the program is signed (ADR-001, S-05.3), and, while the program is still unsigned, the operator may end the task with `hyalos cancel`.
- **6.6** The wait node's logic is checked off bot1: the node runs the committed script `.archon/scripts/hyalos-wait.sh <task>`, which reads `.status` of `hyalos status <task> --json` every `WAIT_INTERVAL` seconds (default 30) for at most `WAIT_POLLS` polls (default 120). Its exit codes are 0 for `completed`, 3 for `cancelled`, 4 for a status it cannot read, and 5 when the limit is reached, and its header comment states them. Against a stub `hyalos` on `PATH` that prints a scripted status and appends one line per call to `$stub/calls`, with `WAIT_POLLS=2 WAIT_INTERVAL=0` set for every run but `completed`: `completed` exits 0 after 1 call; `cancelled` exits 3 after 1 call; an unreadable status exits 4 after 1 call; and `working` exits 5 after 2 calls, the limit. The script decides only on a terminal status and reads no result: the `report` node reads `job_result`, and the workflow reports success only when it says `succeeded` (S-07.1.e2). Shown by the wait-script lines in Verify (S-07.3.e2, S-07.4).
- **6.4** The developer issued the proof's agent credential and revokes it afterwards (GT9). The progress file records both by date, never the credential.
- **6.5** The reason-code table of `docs/operations/hyalos-tasks.md` (`:236-248`) gains `os.monitor_signalled` and `os.record_unreadable`, which `core/hyalos/src/run_cmd/os.rs:429-446` gives and the page lacks today (design.md §2.5). Their two rows: `os.monitor_signalled`, the monitor was stopped by the engine's interrupt or deadline (`core/hyalos/src/run_cmd/os.rs:437`); `os.record_unreadable`, a record is present but the engine cannot read it (`:446`).

### Contracts

- The documents and the example: design.md §2.6, all three rows. The reason-code table of `docs/operations/hyalos-tasks.md` adds `os.monitor_signalled` and `os.record_unreadable` (design.md §2.5; 6.5).
- The example has four nodes across two files. `.archon/workflows/hyalos-os-task.yaml` has the spike's three nodes (README, *What the Archon spike showed*): `start` (MCP-only), `wait` (a bash poll of `hyalos status`) and `report` (reads `job_result`). The `start` node's prompt carries the four package lines of `hyalos-os/tasks/advisories/packages`, unchanged. No node of that workflow can pass the identifier: it exists only after the start, once the agent's user has relayed the task identity to the customer, who authorises it and returns the identifier. So `.archon/workflows/hyalos-os-pass.yaml` has one node, a bash node with no model, which runs `hyalos pass-authorisation <task> <identifier>` from its two workflow inputs, assigned unquoted (finding 2); the thin CLI needs no credential (`docs/operations/mcp.md:40`), and no model provider sees the identifier. The developer, as the agent's user, launches it in their own terminal on bot1 with two inputs, the v1 task id and the identifier; the first workflow's `wait` node keeps polling meanwhile. The identifier is not a secret (`docs/operations/hyalos-tasks.md:183`), but the workflow never echoes it. Both workflows run as the developer's user on bot1, as the spike did. How Archon launches a workflow with inputs, and the key of each of the pass workflow's two inputs, are read on bot1 from the spike's workflow file and from Archon's own CLI help, both read-only (`ssh hivrr-bot`), and copied, not invented; `docs/plans/hyalos-kernel-agent/progress/slice-06.md` records the launch form, the two keys and which source gave each, on lines starting `Workflow input mechanism:` and `Workflow input keys:`. The `wait` and `pass` bash nodes inherit the developer's shell environment, so `hyalos` finds the data and config directories as the developer's own terminal does (`HYALOS_DATA_DIR`, `HYALOS_CONFIG_DIR`, `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `core/hyalos/src/paths.rs:78-82`); the progress file records the names (never values of anything secret) of the variables the two nodes relied on. The wait decides only on a terminal status, `completed` or `cancelled` (design.md §2.2: an agent-started task never reads `failed`; a failed run reads `completed`, `ended failed (<reason>)`); it does not read the result. The `report` node reads `job_result`, and the workflow reports success only when it says `succeeded` (S-07.1.e2). The `wait` node runs `.archon/scripts/hyalos-wait.sh <task>`, committed beside the workflows, which polls every 30 seconds, at most 120 polls, those two read from `WAIT_INTERVAL` and `WAIT_POLLS` with 30 and 120 as defaults (6.6), and reads `.status` of `hyalos status <task> --json`, the structured field written at `core/hyalos/src/mcp/mod.rs:615`; a status it cannot read fails the node. Its exit codes are 0 for `completed`, 3 for `cancelled`, 4 for a status it cannot read and 5 at the limit (6.6). The wait node needs no credential: `hyalos status` runs as the user and decides nothing (`docs/operations/mcp.md:40`), and neither does the pass node, for the same reason, so only the driving nodes, `start` and `report`, reach Hyalos through the MCP config that names `$HYALOS_AGENT_CREDENTIAL`. At the limit of 120 polls, 60 minutes, it exits 5, so the workflow does not report success and S-07.1.e2 ends without success. The wait node's own Archon timeout is set above its 60-minute poll loop, so the loop's limit is what ends it. The node and timeout key names are copied from the spike's files (*Pattern to follow*), not invented.
- `docs/operations/archon.md` says how the developer launches the pass workflow with the v1 task id and the identifier once the customer returns it, while the task workflow's `wait` node keeps polling. It says that when the example's 60-minute wait node gives up, the Hyalos task keeps waiting, and the operator or the agent cancels it. It says the pass node is a bash node with no model, and that any agent credential may pass the identifier for any waiting task, as for stop (GT5): the first kept stands (DR4), and a wrong one fails the run at the notary once the program is signed (ADR-001, S-05.3), and, while the program is still unsigned, the operator may end the task with `hyalos cancel` (6.3). `docs/operations/hyalos-tasks.md` says that after the customer's `--again`, a waiting task keeps its first identifier (DR4), so the operator cancels it and the agent starts again.
- The MCP config's top-level key is copied from the bot1 file `~/projects/archon-spike/.archon/mcp/hyalos.json`, not invented, and the progress file records it on a line `MCP config top-level key: <key>`. The expected form is `mcpServers`, as `spikes/92/README.md:46` writes an MCP config; the Verify `jq` line reads that key, and if the recorded key differs, the `jq` line uses the recorded key instead, a deviation the progress file records.
- Where the example lives: `.archon/workflows/` (both workflows) and `.archon/mcp/` at the repository root, with the page at `docs/operations/archon.md` (design.md §1, *Settled at the design checkpoint*, DR7).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight), including `docs/operations/hyalos-tasks.md:9`, `:165-220` and `:212`.
- Stop if bot1 lacks Archon or `~/projects/archon-spike` (A1), `/dev/kvm` (A2), a built install with `hyalos-task-start`, or a notary with a fresh canary (design.md §7 R11). The developer prepares bot1 before this slice; the executor does not set it up.
- Stop if either committed workflow is not found by Archon from a fresh worktree of the repository (design.md §8 P8; spike finding 1).
- Stop before any decision: `hyalos os sign`, `agent issue|revoke`, `cancel`, or the notary's `authorize`. The developer runs each in a terminal of their own (`CLAUDE.md:19-20`; GT9). The executor never reads or prints the agent credential.
- Stop before any step that would put the proof's agent credential in the executor's hands. The developer exports the issued credential and launches the committed workflows in their own terminal on bot1. The executor writes and commits the workflow. The developer pastes Archon's run output, the record path and `hyalos-verify`'s output into this slice's progress file, and the executor reads them there; it never runs the workflow with the credential and never reads it.
- Stop if the 30-second poll misses the terminal status (A8); the `report` node reads the result. The wait step changes, and that is a deviation to record.
- Stop if the proof needs a code change. That is a deviation against Slices 3 to 5, not a fix in this slice.
- Stop if neither the spike's workflow file nor Archon's own CLI help (read-only, on bot1) shows how a workflow is launched with inputs and what an input's key is: the pass workflow cannot receive the task id and the identifier, and the executor does not guess a mechanism. Ask the developer, and record the answer in the progress file.
- Stop if `ssh hivrr-bot cat` cannot read either spike file. Ask the developer to paste both files into this slice's progress file, and read them there; do not guess Archon's keys.
- Stop if either spike file, `~/projects/archon-spike/.archon/workflows/hyalos-fix-issue.yaml` or `~/projects/archon-spike/.archon/mcp/hyalos.json`, holds a credential value rather than `$HYALOS_AGENT_CREDENTIAL`. Do not copy it; tell the developer.

### Verify

```bash
cargo xtask docs
# expect: exit 0
grep -n "do not show a hyalOS task" docs/operations/hyalos-tasks.md
# expect: no output (S-06.4.e1)
grep -n "start_os_task" docs/operations/mcp.md
# expect: at least one line (6.2)
grep -n "pass_authorisation" docs/operations/mcp.md
# expect: at least one line (6.2)
grep -n "hyalos start-os" docs/operations/mcp.md
# expect: at least one line (6.2)
grep -n "hyalos pass-authorisation" docs/operations/mcp.md
# expect: at least one line (6.2)
grep -nF -e "cancelled (agent)" -e "cancelled (operator," docs/operations/mcp.md
# expect: at least two lines, one naming each who-ended-it form (6.2)
grep -in "never give the driving agent" docs/operations/hyalos-tasks.md
# expect: the rule at :9 is still there (6.1, S-06.4)
grep -nE "log compact|prune" docs/operations/hyalos-tasks.md
# expect: a line saying a waiting task blocks them until it is cancelled (6.1)
grep -niE "reboot" docs/operations/hyalos-tasks.md
# expect: a line saying a waiting task resumes on the next server start or status call (6.1)
grep -oE "os\.monitor_signalled|os\.record_unreadable" docs/operations/hyalos-tasks.md | sort -u
# expect: two lines, os.monitor_signalled and os.record_unreadable, both in the reason-code table (6.5)
grep -n "HYALOS_AGENT_CREDENTIAL" .archon/mcp/hyalos.json
# expect: at least one line (S-07.2)
grep -n "HYALOS_AGENT_CREDENTIAL" .archon/mcp/hyalos.json | grep -vF '"HYALOS_AGENT_CREDENTIAL": "$HYALOS_AGENT_CREDENTIAL"'
# expect: no output; every line naming it has the value "$HYALOS_AGENT_CREDENTIAL" (S-07.2.e1)
grep -nE '"[A-Z_]*(CREDENTIAL|TOKEN|KEY|SECRET|PASS)[A-Z_]*": *"[^$]' .archon/mcp/hyalos.json .archon/workflows/hyalos-os-task.yaml .archon/workflows/hyalos-os-pass.yaml
# expect: no output; in the config and both workflows, no credential-like variable holds anything but a $ reference (S-07.2.e1)
cat .archon/workflows/hyalos-os-task.yaml .archon/workflows/hyalos-os-pass.yaml | grep -c "allowed_tools: \[\]"
# expect: 2 across the two files, one for each driving node, start and report; the pass node is a bash node with no model (S-07.6.e1)
cat .archon/workflows/hyalos-os-task.yaml .archon/workflows/hyalos-os-pass.yaml | grep -c 'mcp:'
# expect: 2 across the two files, the start and report nodes' MCP config; the pass and wait nodes reach Hyalos through the thin CLI with no credential (S-07.6)
grep -c '^[^#]*hyalos pass-authorisation' .archon/workflows/hyalos-os-pass.yaml
# expect: at least 1, comment lines not counted; the pass node runs the thin-CLI command, with no model (S-05.2)
grep -nE "echo|printf" .archon/workflows/hyalos-os-pass.yaml
# expect: no output; the pass workflow never echoes the identifier
while read -r line; do grep -qF "$line" .archon/workflows/hyalos-os-task.yaml || echo "missing $line"; done < hyalos-os/tasks/advisories/packages
# expect: no output; the start node's prompt carries the four package lines of the file
grep -n "^MCP config top-level key: " docs/plans/hyalos-kernel-agent/progress/slice-06.md
# expect: one line, the key copied from the bot1 file; expected mcpServers (spikes/92/README.md:46)
jq -r '.mcpServers | keys | join(",")' .archon/mcp/hyalos.json
# expect: hyalos; the config names only Hyalos's server, under the recorded top-level key (Contracts; if the recorded key is not mcpServers, this line uses it) (S-07.6)
grep -c '\$[a-z_]*\.output' .archon/workflows/hyalos-os-task.yaml
# expect: at least 1; the workflow substitutes node output, so the next grep cannot pass vacuously (S-07.3.e1)
grep -nE '="\$[a-z_]+\.output' .archon/workflows/hyalos-os-task.yaml .archon/workflows/hyalos-os-pass.yaml
# expect: no output; no substituted node output is assigned inside quotes, in either workflow (S-07.3.e1)
grep -nE '="\$' .archon/workflows/hyalos-os-pass.yaml
# expect: no output; the pass workflow assigns none of its two inputs inside quotes, whatever the form of Archon's input substitution (S-07.3.e1; Contracts)
grep -nE '\.output' .archon/workflows/hyalos-os-pass.yaml
# expect: no output; the pass workflow's one node reads no other node's output (S-07.3.e1)
grep -n '^Workflow input mechanism: \|^Workflow input keys: ' docs/plans/hyalos-kernel-agent/progress/slice-06.md
# expect: two lines, copied from bot1's spike file or Archon's CLI help (Contracts)
grep -nE "DO_NOT_TRACK=1|ARCHON_TELEMETRY_DISABLED=1" docs/operations/archon.md
# expect: at least one line (S-07.5.e1)
grep -ci "the model provider is an outside party" docs/operations/archon.md
# expect: at least 1; the page names the model provider as an outside party (6.3)
grep -ci "no model provider sees the identifier" docs/operations/archon.md
# expect: at least 1; the pass node has no model (6.3)
grep -ci "any agent credential" docs/operations/archon.md
# expect: at least 1; any agent credential may pass the identifier for any waiting task, as for stop (6.3)
grep -ci "any agent credential" docs/operations/mcp.md
# expect: at least 1; the same, on the MCP page (6.2)
grep -n 'status.*result.*agent-started\|agent-started.*status' docs/operations/hyalos-tasks.md
# expect: at least one line; status and result show an agent-started task (6.1, S-06.4)
grep -n "hyalos-os-pass" docs/operations/archon.md
# expect: at least one line; the page says how the developer launches the pass workflow with the v1 task id and the identifier (Contracts)
grep -niE "agent credential.*(issued|revoked)" docs/plans/hyalos-kernel-agent/progress/slice-06.md
# expect: one line for the issue and one for the revoke, each with a date and no credential (6.4)
grep -n "hyalos-wait.sh" .archon/workflows/hyalos-os-task.yaml
# expect: at least one line; the wait node runs the committed script (6.6)
stub=$(mktemp -d) && printf '#!/bin/sh\necho call >> "$(dirname "$0")/calls"\ncat "$(dirname "$0")/answer"\n' > "$stub/hyalos" && chmod 700 "$stub/hyalos"
# expect: exit 0; a stub hyalos that appends one line to the file calls beside it and prints the file answer, whatever it is asked
printf '{"status":"completed"}\n' > "$stub/answer"; : > "$stub/calls"; PATH="$stub:$PATH" bash .archon/scripts/hyalos-wait.sh 131; rc=$?; echo "exit $rc calls $(wc -l < "$stub/calls")"
# expect: prints exit 0 calls 1 (6.6)
printf '{"status":"cancelled"}\n' > "$stub/answer"; : > "$stub/calls"; WAIT_POLLS=2 WAIT_INTERVAL=0 PATH="$stub:$PATH" bash .archon/scripts/hyalos-wait.sh 131; rc=$?; echo "exit $rc calls $(wc -l < "$stub/calls")"
# expect: prints exit 3 calls 1; cancelled ends the wait without success at once (6.6)
printf '{"status":"working"}\n' > "$stub/answer"; : > "$stub/calls"; WAIT_POLLS=2 WAIT_INTERVAL=0 PATH="$stub:$PATH" bash .archon/scripts/hyalos-wait.sh 131; rc=$?; echo "exit $rc calls $(wc -l < "$stub/calls")"
# expect: prints exit 5 calls 2; the limit ends the wait without success (6.6, S-07.1.e2, S-07.4)
printf 'not json\n' > "$stub/answer"; : > "$stub/calls"; WAIT_POLLS=2 WAIT_INTERVAL=0 PATH="$stub:$PATH" bash .archon/scripts/hyalos-wait.sh 131; rc=$?; echo "exit $rc calls $(wc -l < "$stub/calls")"
# expect: prints exit 4 calls 1; a status that cannot be read fails the node at once (6.6, S-07.3.e2)
grep -nE 'WAIT_POLLS:-120|WAIT_INTERVAL:-30' .archon/scripts/hyalos-wait.sh
# expect: two lines; the defaults are 120 polls and 30 seconds (6.6)
```

The wait node's status branches (S-07.4) are checked off bot1 by the wait-script lines above, against a stub `hyalos` (6.6): only `completed` exits 0; `cancelled` exits 3 and an unreadable status 4, each after one call; and the limit exits 5 after two. The executor also reads the wait node's block in `.archon/workflows/hyalos-os-task.yaml` and records in the progress file that it only runs the script.

These dry runs and end-to-end runs are on bot1. The developer plays operator and customer (GT9), and the progress file records each result against its ID (README rule 4; design.md §6):

- S-07.1.e1, S-05.2.e1, S-05.1.e1, S-05.5.e1:
  1. The developer exports the issued credential and runs the committed workflow against the advisories task in their own terminal on bot1, then pastes Archon's run output into this slice's progress file. The executor reads it there.
  2. The developer signs the printed program and authorises the relayed identity with `--attempts 1`. Then, as the agent's user, in their own terminal on bot1, the developer launches `.archon/workflows/hyalos-os-pass.yaml` with the v1 task id and the identifier, and its bash node runs `hyalos pass-authorisation`, with no model, while the task workflow's `wait` node keeps polling. The progress file records the pass workflow's run id, never the identifier.
  3. The workflow reaches `completed`, and `report` reads `succeeded` with the record path.
  4. `env -i PATH=/usr/bin:/bin hyalos-verify <run dir>/record <config>/hyalos-ledger/ledger --operator-public <absolute path>/operator.pub --notary-public <absolute path>/notary.pub --guest <guest>` exits 0 (`docs/operations/hyalos-tasks.md`, the Customer item under step 7, `:214-217`). Then the `jq -r '.inputs_hex[]' <run dir>/record` entries, each decoded with `xxd -r -p`, are in order the records framed in `<run dir>/inputs`, the one framed file the run directory holds, not one file per record: the whole files byte-for-byte, then the data records; the developer checks it and the progress file records the result (S-05.1.e1). `<guest>` is the run directory's guest file on bot1, `<run dir>` being `<data>/hyalos-os/runs/<job id>/`, which keeps the copy of the guest that ran (`docs/operations/hyalos-tasks.md:230`); the task's waiting directory, `<data>/runs/task-<id>.os/`, is removed when the task ends. The page does not name the file, so its name is checked there, in the run directory on bot1, and the progress file records it. The developer runs it, passes absolute paths for both keys and records those paths, and pastes the record path and the verifier's output into the progress file, which records them. The customer's `notary.pub` comes from the customer's own copy, out of band, like the operator key (`docs/operations/hyalos-tasks.md` step 5), never from the run's host. The progress file records the verifier's report lines as printed. The verifier prints no input-record lines (`docs/operations/verify-a-hyalos-record.md` §6 lists the report's lines; `hyalos-os/audit/src/report.rs:30-116` builds them), so the customer reads the input records from the record their verifier accepted, as S-05.1 (verifier side) says: the decoded `inputs_hex` entries above are those records, the verifier's pass binds them and the guest to the relayed identity (`hyalos-os/audit/src/record.rs:248-261`), and the developer also pastes `sha256sum <run dir>/record`, which must equal `job_result`'s `record_sha256`. This meets DN3 without a change to `hyalos-verify`.
  5. Record the workflow run id, the v1 task id and the job id.
- S-05.5.e2: change one byte of a copy of the record, and the verifier refuses it.
- S-07.1.e2: the developer runs the workflow again, in their own terminal, without signing. The workflow reports the task still waiting, or stops at its own limit, and never reports success. The developer then cancels it.
- S-07.3.e1: a dry run of the wait node with a substituted task id assigns `131`, not `'131'`.
- S-07.3.e2: run the wait node against a task id that does not exist. `hyalos status` answers `there is no such task` and exits 1, and the node fails. Its logic is also checked off bot1 by the wait-script line for an unreadable status (6.6).
- S-07.4.e1: the developer runs the workflow for a task whose program is already signed and whose identifier the developer passes with the pass workflow within one poll interval, so the wait passes through a state the 30-second poll does not see. The workflow still reaches the terminal status and reports the result. That only a terminal status ends the wait is also checked off bot1 (6.6).
- prd M2: no proof run's task ended `Held os.program_unsigned`.

### Pattern to follow

- `docs/operations/mcp.md:22-34`, `:102-146`: the command table and "Jobs the agent starts".
- `docs/operations/hyalos-tasks.md:165-220`: the operator's procedure, whose steps the agent's path replaces.
- README, *What the Archon spike showed*: the three nodes and findings 1 to 6.
- The spike's workflow `~/projects/archon-spike/.archon/workflows/hyalos-fix-issue.yaml` and its MCP config `~/projects/archon-spike/.archon/mcp/hyalos.json` on bot1, read with `ssh hivrr-bot cat <path>` (read-only; `hivrr-bot` is bot1's SSH alias). They hold no credential, only `$HYALOS_AGENT_CREDENTIAL`. This slice writes `.archon/workflows/hyalos-os-task.yaml`, `.archon/workflows/hyalos-os-pass.yaml` and `.archon/mcp/hyalos.json` in the same shape.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Update `docs/operations/hyalos-tasks.md` and `docs/operations/mcp.md`, and run `cargo xtask docs`.
2. Write the two workflows, the wait node's script `.archon/scripts/hyalos-wait.sh`, their MCP config and `docs/operations/archon.md` from the spike's two files on bot1 (*Pattern to follow*), with findings 1 to 6 in their text, and run the wait-script check against the stub `hyalos` (6.6).
3. On bot1, check A1, A2 and A8, then run the proof with the developer, and record the ids and results.
4. After the proof, ask the developer to revoke the agent credential, and record that it was done.

### Files

- Create: `.archon/workflows/hyalos-os-task.yaml`, `.archon/workflows/hyalos-os-pass.yaml`, `.archon/scripts/hyalos-wait.sh` (the wait node's script, 6.6), `.archon/mcp/hyalos.json`, `docs/operations/archon.md`
- Modify: `docs/operations/hyalos-tasks.md` (including `os.monitor_signalled` and `os.record_unreadable` in its reason-code table, 6.5), `docs/operations/mcp.md`
