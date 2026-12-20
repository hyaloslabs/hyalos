# Slice 5 — Run the task once both are in place, and read its result

| | |
|---|---|
| **Status** | done |
| **Issue** | #630 |
| **PR** | #642 |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-20 |

The trusted core is **29,459 / 30,000** (CI's `lint` job, `cargo xtask lines`), within this pack's cap of 29,521 (62 to spare). `part core/hyalos/src/mcp` is 931, unchanged. This slice adds 190 counted lines against the ledger's estimate of about 140 (see Discoveries).

## The budget question, answered

This slice stopped on 2026-12-07 because only 13 lines were left under 29,521 (the blocked record is in this file's history). The developer answered it with a removal sweep outside this pack: PR #640 (merge `625e212`), under [ADR-0159](../../../adr/0159-tasks-jobs-holds-and-agents-are-the-snapshot-s-types-too.md), took the trusted core from 29,508 to 29,269, which left 252 lines under the cap. The cap itself is unchanged.

## Preflight

The worktree was rebased onto `main` at `625e212`. CI on `625e212` was green before this branch was pushed. The trusted core there is 29,269 and `part core/hyalos/src/mcp` is 931.

`run_cmd::os::run`, `prepare`, `credentials`, `monitor`, `restart` and `start_os_job` match `context.md` in what they do. Slice 4 and #640 moved their line numbers. No difference touches this slice's Contracts.

| Slice | Estimated | Actual | Trusted core after |
|---|---|---|---|
| 1 | at least 430 removed | 444 removed | 29,077 |
| 3 | about 140 added | 303 added | 29,380 |
| 4 | about 101 added | 128 added | 29,508 |
| #640 (ADR-0159) | — | 239 removed | 29,269 |
| 5 | about 140 added | 190 added | 29,459 |

## Acceptance

`cargo` does not run on the developer's host, so CI run `50642792800` at `7cedbf5` is the evidence. Every job passed with its `HYALOS_REQUIRE_*` variables set: lint, both test jobs, simulation (every seed), job spec, mcp conformance, dependency audit, `hyalos-os` and the sandbox image. `os_agent` ran 64 tests, 64 passed and none ignored or skipped. The two new notary tests passed in the `hyalos-os` job. An earlier run on `c8f0b19` failed only `lint`, on a clippy `type_complexity` in a test helper, which `7cedbf5` names.

| ID | How it is shown |
|---|---|
| S-02.3, S-02.3.e1 | `s_02_3_e1_signing_last_starts_the_run_and_the_identity_is_unchanged`: nothing runs until the signature, then the monitor starts once with no further command. The helper is not run again. |
| S-02.3.e2 | `s_02_3_e2_the_authorisation_last_starts_the_run_with_the_starts_identity` |
| S-02.3.e3 | `s_02_3_e3_a_held_ledger_is_waited_for_then_the_run_starts`: the ledger row while the lock is held, no job, then the run |
| S-02.4, S-02.4.e1 | `s_02_4_e1_no_tool_or_command_signs_or_starts_the_run`: every tool and thin-CLI command, then no `program.decided` and no monitor |
| S-02.7, S-02.7.e1 | `s_02_7_e1_a_revoke_before_the_job_puts_the_task_back_to_waiting` |
| S-02.8 | `agent_s_02_8_e1_revoking_the_agents_credential_stops_nothing` |
| S-03.1, S-03.1.e1 | `s_03_1_e1_the_result_names_the_record_and_where_it_is`: the fields, the record path, and the hash `sha256sum` reads. The result is not marked untrusted. |
| S-03.2, S-03.2.e1 | `s_03_2_e1_a_failed_run_is_an_error_with_no_record_and_no_monitor_text` |
| S-03.4, S-03.4.e1 | `s_03_4_e1_a_poller_that_missed_every_state_reads_the_end_and_the_result` |
| S-03.5 (`job_result` side), S-06.3 (result side) | `view` tries the fix-issue `task_view` first, unchanged. The `mcp.rs` result tests pass unedited, and `git diff main...HEAD -- core/hyalos/tests/mcp.rs` is empty. |
| S-04.2, S-04.2.e1 | `s_04_2_e1_os_show_shows_the_agents_task_as_an_operators`: `os.no_such_task` before the job, then the operator's form |
| S-04.3, S-04.3.e1 | `s_04_3_e1_the_credential_arrives_by_descriptor_and_the_agents_is_nowhere`: the run is driven from a child process whose environment holds `HYALOS_AGENT_CREDENTIAL`. Kind 0 arrives as `HYALOS_EFFECT_FD`. No `HYALOS_AGENT*` variable, credential or token is in the monitor's arguments or environment. |
| S-04.3.e2 | `s_04_3_e2_a_symlinked_credential_is_refused_unusable`: `failed os.effect_credential_unusable`, no monitor |
| S-04.5 | 29,459 ≤ 29,521 |
| S-05.2 (run side) | `s_05_2_e1_run_side_the_identifier_reaches_the_monitor_unchanged`: the monitor's environment is exactly C8's, holding `HYALOS_NOTARY_AUTHORISATION` |
| S-05.3, S-05.4 (core side) | `s_05_3_e1_core_side_a_refusing_monitor_fails_the_job_and_links_nothing` |
| S-05.3.e1 (notary side) | The existing `adr_0152_an_intent_naming_another_task_is_refused_task_and_spends_nothing` |
| 5.1 | `local_5_1_changed_waiting_files_end_the_task_inputs_changed` and `local_5_1_forbidden_at_the_first_admission_starts_no_job`: `task-<id>.refused` holds the code, no job, `completed`, `ended failed (<code>)`, and `job_result` is an error carrying it |
| 5.2 | `local_5_2_each_admission_maps_as_the_table_says`, `local_5_2_a_refusal_before_the_job_discards_the_copy_and_releases_the_lock`, `local_5_2_a_revoke_before_the_job_returns_the_task_to_waiting`, `local_5_2_the_runner_ends_the_job_on_a_revoke_after_it_started`, and the engine's `local_5_2_a_revoke_after_job_started_fails_the_job` |
| 5.3 | `local_5_3_a_held_ledger_is_waited_for` and `local_5_3_a_busy_job_is_retried_and_the_status_stays_waiting` |
| 5.4 | `local_5_4_a_killed_running_job_ends_engine_restarted` and `local_5_4_a_malformed_file_never_starts_the_monitor` |
| 5.5 | `local_5_5_start_os_job_on_starts_a_job_on_an_open_task` (`core/engine/tests/os_programs.rs`) |
| 5.6 (S-05.3.e2) | `adr_0152_an_older_round_after_again_is_refused_before_any_session` (`hyalos-os/attest/tests/notary.rs`) |
| 5.7 (S-05.4.e1) | `adr_0152_an_identifier_never_issued_is_refused_before_any_session` |

`git diff --stat main...HEAD -- core/hyalos/tests/mcp.rs hyalos-os/notary/` is empty. `core/hyalos/tools.json` is unchanged. Only `job_result`'s `description` changed in `core/hyalos/tests/fixtures/tools_list.json`. In `core/hyalos/tests/os_run.rs` the only change is `marker_for`, moved unchanged into `os_fixture`.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI is the evidence | No local cargo | n |
| The tests' monitor refusal text is `STUB-MONITOR-TEXT` | The fixture's existing `STUB_REFUSAL` (`STUB-REFUSAL-TEXT`) | The stub `live fail` already prints it | n |
| `drive` returns the job's end | `drive` returns `Result<(), String>`, the runner's own error | The job's end is in the log. An `Err` marks the runner failed for the status rows, as a fix-issue runner's does. | n |
| `local_4_1_each_waiting_row_reads_its_fixed_status` unchanged | It now holds the ledger lock while it steps the rows | Once both are in place, the spawned runner would otherwise run the task and leave the ledger row behind | n |
| — | The runner catches up with the log after `prepare` | A revoke during `prepare` must reach the first admission | n |
| — | A failure to catch up after `after_start` ends the job `failed os.policy_unavailable` | Fail closed: the second admission cannot be trusted on a stale log | n |
| — | The stub `task-kernel task` waits while `<root>/hold-task` exists | `local_5_2_a_revoke_before_the_job_returns_the_task_to_waiting` revokes while `prepare` runs | n |
| — | The tests sign, revoke and approve with the `hyalos` binary through the fixture's throwaway passphrase | As the operator does. These are test machines. | n |

## Decisions

- The discard-and-release step is `os_agent::release`, and the pure mapping is `os_agent::next`, returning `Next::{Go, Wait, End(code)}`.
- `run_cmd::os::begin` does the run directory's rename and the `job` marker for both paths, so the operator's `run` is unchanged in behaviour.
- The busy file is written only if absent and removed only once `restart` passes, so the status does not flicker during `restart`'s one-second wait.
- The repository decision is [ADR-0160](../../../adr/0160-the-agent-started-task-runs-once-signed-and-authorised.md). It went in Proposed and is set Accepted in this PR's last commit, with the developer's approval.

## Discoveries

- This slice cost 190 lines against about 140: `drive` and `attempt` with the busy-file and refusal paths, `next`, `release`, `refuse`, and the ended rows in `os_task_view`. 62 lines remain under 29,521 for Slice 6, which estimates none in `core/`.
