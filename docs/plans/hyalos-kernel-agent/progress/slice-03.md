# Slice 3 — Start a hyalOS task and let it wait

| | |
|---|---|
| **Status** | done |
| **Issue** | #628 |
| **PR** | #636 |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-07 |

The trusted core is **29,380 / 30,000** at `aa59f0e` (CI's `lint` job, `cargo xtask lines`), within this slice's limit of 29,521. `part core/hyalos/src/mcp` is 931, unchanged. This slice adds 303 counted lines against the ledger's estimate of about 165. Slices 4 and 5 have 141 lines left, against their estimate of about 241 (see Discoveries).

## Preflight

Checked against `main` at `5523b6a` plus Slices 1 and 2. No difference touches this slice's Contracts.

| Citation | Holds? |
|---|---|
| `core/hyalos/src/runs.rs` `Launcher::start`, `resume_if_stopped`, `resume_all`, `cancel`, `lock` | Holds. The line numbers moved after Slice 1's removals. |
| `core/engine/src/state.rs`: the `task.cancelled` rule in `check_rules` | Holds |
| `core/hyalos/src/os_launch.rs:36`, `:40`, `helper` | Holds |
| `core/hyalos/src/os_settings.rs` `binary`, `install_safe` | Holds |
| `core/hyalos/src/mcp_cmd.rs` `INSTRUCTIONS`, `call`, `cancel` | Holds. The line numbers moved after Slice 1. |
| `core/hyalos/src/tools_cmd.rs` `COMMANDS` (6 pairs) and the decision-word test | Holds |
| `core/hyalos/tests/mcp.rs` tool-name list; `tests/fixtures/tools_list.json` (6 entries) | Holds |

## Acceptance

`cargo` does not run on the developer's host. CI run `47744446189` at `aa59f0e` is the evidence. Every job passed, including `test (the hyalos crate)`, `test (the rest of the workspace)`, `lint`, `job spec` (job `146382973683`) and `simulation` (job `146382973706`). No test in `os_agent` or `cancel` was skipped.

| ID | How it is shown |
|---|---|
| S-01.1, S-01.1.e1, S-05.1 | `s_01_1_e1_a_start_answers_the_task_its_identity_and_program_and_decides_nothing`: the reply holds the v1 task id, `hyalos_task`, `program` and `waiting_on` `["signature", "authorisation"]`. The log gains only `task.created` with `os_request(task, program)`. The helper got the four lines and the four arguments in order, and a runner holds the task's lock. |
| S-01.1.e2 | `s_01_1_e2_…`: `os.task_waiting: task <id>`, one `task.created`, no start entry left |
| S-01.1.e3 | `s_01_1_e3_…`: after `hyalos stop`, a new start gives a new task id |
| S-01.2, S-01.2.e1 | `s_01_2_e1_…` (the helper's `os.task_unknown`, nothing waits) and `local_3_6_a_missing_setup_directory_is_unknown` (core's own `os.task_unknown: tasks`, then `os.task_unusable: tasks` for mode 770, with the helper never started) |
| S-01.3, S-01.3.e1, S-01.3.e2 | `s_01_3_e1_…` and `s_01_3_e2_…`: `os.arguments_refused` before the helper, and the helper's `os.fetch_failed` for a line it refuses. Neither reply contains the value. |
| S-01.4, S-01.4.e1 | `s_01_4_e1_…`: after `agent revoke`, stdio refuses at start (exit 1, nothing answered), the helper never starts, and no task is created |
| S-01.5, S-01.5.e1 | `s_01_5_e1_…`: `os.fetch_failed`, no task, no start entry, no runner |
| S-02.5 (operator side), S-02.5.e1 | `s_02_5_e1_…`: once the program is signed (`os sign`), `waiting_on` is `["authorisation"]`. The signed `hyalos cancel` succeeds, the task lists `cancelled`, the runner exits and the waiting directory is removed. |
| S-02.6 (stop side), S-02.6.e1 | `s_02_6_e1_…`: `tasks/cancel` ends the task with `task.completed` and no job, the runner exits, and nothing is fetched again |
| S-02.6.e2 | `s_02_6_e2_…`: `hyalos stop 999`, and of an open task with no start document, each exit 1 with "there is no such task" |
| S-04.1 | `COMMANDS` gains only `("start-os", "start_os_task")`; `DECISIONS` is unchanged. The word test in `tools_cmd` gains `"sign"`, and `approvals_are_shown_with_the_operators_commands_and_the_server_cannot_decide_them` passed. |
| S-04.2.e2 | `s_04_2_e2_…`: `hyalos tasks --json` lists the task `open` with no jobs |
| S-04.5 | 29,380 ≤ 29,521 (CI's `lint`) |
| S-06.1 | `start-os` calls `start_os_task` through `tools_cmd::run`. The server's tool list equals `COMMANDS` in order (`mcp.rs`, passed), and `tools_list_matches_the_base_commit_fixture` passed with the fixture's first six entries unchanged. |
| S-06.2.e2 | `s_06_2_e2_…`: `hyalos start-os advisories` exits 2 with usage. With a line it prints the tool's reply. |
| S-06.3.e1 | The existing `mcp.rs` start tests passed unedited |
| 3.1 | `local_3_1_a_killed_runner_is_resumed_and_honours_a_cancel` |
| 3.2 | All eight `local_3_2_` tests |
| 3.3 | ADR-0156 and ADR-0157 were Proposed; they are set Accepted in this PR's last commit. ADR-0029's Status line names ADR-0157. |
| 3.4 | `cancel.rs`: the four `local_3_4_` tests, `only_a_held_task_can_be_cancelled` and `a_log_that_cancels_what_could_not_be_cancelled_does_not_open` all passed. `os_agent.rs`: `local_3_4_the_operator_cannot_cancel_a_released_fix_issue_task`. `job spec` and `simulation` passed. |
| 3.5 | `local_3_5_bad_arguments_are_refused_before_the_helper` |
| 3.6 | `local_3_6_a_missing_setup_directory_is_unknown` |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI is the evidence for every `cargo` line | No local cargo: a cold build crashes the developer's WSL VM | n |
| `mcp.rs` gains one added line and no removed line | It gains `"start_os_task"`, and the line `"list_learnings"` gains a trailing comma: one removed line, two added | The array literal had no trailing comma, so appending an element must change its last line | n |
| Slice 3 adds about 165 lines | It adds 303 (29,077 → 29,380) | `os_agent.rs` is 146 counted lines, against an estimate of 40: the start lock, the helper's answer, the duplicate check and the wait. `runs.rs` adds 72 (estimated 40 plus 15), and the tool 46. Repeated trimming took it down from 347. | n |
| 3.4's fixture-signed cancel of "a task whose only hold the fixture released" | The test uses an open task with no job, no hold and no hyalOS start document, then the same task with a planted, mismatched document | A hold needs a job, and a task with a job is already refused by the engine rule. What 3.4 needs is "open, no job, not agent-started", and that is what is tested. | n |
| The server writes `{"os_start", "name", "inputs", "nonce"}` | It writes those four keys. The runner's rewrite adds `hyalos_task` and `program`, and a document read back without them reads them as absent. | — | n |

## Decisions

- When the `Launcher`'s wait ends with no `task <id>` line, its clean-up leaves a start entry whose document already holds the program. Removing it could strand an open task the runner had just recorded. The start sweep removes or renames such an entry under `os-start.lock`, as for a dead runner.
- `tasks/cancel` and `hyalos stop` find an agent-started task through `Runs::os_start` when `runs::view` finds nothing, as the Contracts say. `job_status` and `job_result` are left to Slice 4.
- The test fixture finds the runners a test leaves through `/proc/locks`, by the locks they hold on `<data>/runs` files, because `hyalos` marks itself not dumpable and its environment cannot be read.

## Discoveries

- **Line budget for Slices 4 and 5.** After this slice, 141 lines remain under 29,521, against the ledger's estimate of about 241 for Slices 4 and 5. Either those slices are written well under their estimates, or they hit their `cargo xtask lines` stop condition. rustfmt's default widths (chains split at 60 characters) cost most of the gap.
- On stdio, a revoked credential is refused when the server starts, before any message is read. On HTTP it is refused per call.
