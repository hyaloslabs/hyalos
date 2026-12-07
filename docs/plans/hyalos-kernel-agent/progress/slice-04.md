# Slice 4 — Follow a waiting task and hand it the customer's identifier

| | |
|---|---|
| **Status** | done |
| **Issue** | #629 |
| **PR** | #637 |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-07 |

The trusted core is **29,508 / 30,000** (CI's `lint` job, `cargo xtask lines`), within this slice's limit of 29,521. `part core/hyalos/src/mcp` is 931, unchanged. This slice adds 128 counted lines against the ledger's estimate of about 101. That leaves **13** for Slice 5, against its estimate of about 140 (see Discoveries).

## Preflight

Checked against `main` at `020fff3` (Slices 1 to 3 merged). `core/hyalos/tools.json` exists (Slice 1). `view`, `task_id`, `task_view` and `open_holds` in `core/hyalos/src/mcp_cmd.rs` hold, at lines moved by Slices 1 and 3. No difference touches this slice's Contracts.

## Acceptance

`cargo` does not run on the developer's host, so CI run `47752882272` at `30feafe` is the evidence: every job passed, and the 40 `os_agent` tests ran, none skipped. No `os_agent` test was skipped.

| ID | How it is shown |
|---|---|
| S-02.1, S-02.1.e1 | `s_02_1_e1_a_fresh_task_waits_on_the_signature_and_the_authorisation`: `working`, the both-row message, no job |
| S-02.2, S-02.2.e1 | `s_02_2_e1_once_signed_it_waits_on_the_authorisation` |
| S-02.5 (read side) | `local_4_1_a_cancelled_waiting_task_reads_cancelled`: `cancelled`, `cancelled (operator, cancelled.operator)`; `job_result` answers `task <id> was cancelled` |
| S-02.6 (read side) | `local_4_1_a_stopped_waiting_task_reads_cancelled`: `cancelled`, `cancelled (agent)` |
| S-03.3, S-03.3.e1 | `s_03_3_e1_job_result_says_a_waiting_task_is_still_working` |
| S-03.5 (`job_status` side), S-06.3 (status side) | `view` tries the fix-issue `task_view` first, unchanged. The existing `mcp.rs` status tests passed unedited. |
| S-04.1 | `COMMANDS` gains only `("pass-authorisation", "pass_authorisation")`; `DECISIONS` is unchanged. The tool-list and word tests passed (`approvals_are_shown_with_the_operators_commands_and_the_server_cannot_decide_them`). |
| S-04.4 | `s_04_4_list_approvals_has_no_entry_for_a_waiting_task`: `approvals`, `releases` and `released` are all empty |
| S-04.5 | 29,508 ≤ 29,521 |
| S-05.2 (handoff side) | The `local_4_3_` tests below |
| S-06.1, S-06.1.e1 | `s_06_1_e1_status_json_is_the_tools_structured_content`: `status --json` equals `job_status`'s structured content, and `pass-authorisation --json` prints the tool's reply |
| S-06.2, S-06.2.e1 | `s_06_2_e1_an_unknown_task_exits_1_with_the_tools_error`: `pass-authorisation 999` and `result 999` exit 1 with `there is no such task`; a missing identifier exits 2 |
| 4.1 | `local_4_1_each_waiting_row_reads_its_fixed_status` steps through the rows: both; then, once the identifier is passed, the signature row; then `waits for the hyalOS ledger, then runs`; then `waits on a leftover job` with a busy file. Plus the two `local_4_1_` cancelled tests. |
| 4.2 | `local_4_2_a_status_call_resumes_a_stopped_runner` (through `hyalos status`; see Deviations) |
| 4.3 | `local_4_3_a_refused_authorisation_changes_no_file_and_echoes_nothing`, `local_4_3_pass_authorisation_keeps_the_identifier_once`, `local_4_3_a_malformed_file_is_replaced`, `local_4_3_a_malformed_file_reads_as_waiting_on_authorisation` and `local_4_3_an_ended_task_answers_task_not_waiting` |
| 4.4 | ADR-0158 went in Proposed and is set Accepted in this PR's last commit |

The identifier's form check is `os_agent::well_formed` (`core/hyalos/src/os_agent.rs`), which repeats the check of `core/hyalos/src/run_cmd/os.rs:92`.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI is the evidence | No local cargo | n |
| `mcp.rs` gains one added line and no removed one | `"start_os_task"` gains a trailing comma: one removed line, two added | The list has no trailing comma (as in Slice 3) | n |
| 4.2 kills the runner and calls `job_status` over stdio | The test calls `hyalos status`, the same call through the thin CLI | `hyalos mcp` runs `resume_all` as it starts, so over stdio the runner is back before any call is read. The read itself reports "stopped" from before it resumes the runner (`view` reads `is_running` first). | n |
| A key other than `task` or `authorisation` | It is refused `this tool takes only task and authorisation` before the existence check | Matches `task_id`'s existing refusal of other keys. The ordered checks apply to well-shaped calls. | n |

## Decisions

- `os_agent::waiting` takes `stopped`, which `view` reads before `resume_if_stopped`. Otherwise a runner resumed by the read itself would hide the "resuming" note.
- `os_agent::stands` is shared by the start reply, `pass_authorisation`'s `waiting_on` and the status rows.

## Discoveries

- **Slice 5 cannot fit the line budget.** It estimates about 140 lines, and 13 remain under 29,521. Its `cargo xtask lines` stop condition will trigger unless lines are paid for first. That needs a removal, or an ADR amending ADR-0155's 29,521 cap.
