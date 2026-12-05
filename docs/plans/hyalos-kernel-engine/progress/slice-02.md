# Slice 2 — Schema 27, and the operator signs and revokes a program

| | |
|---|---|
| **Status** | done |
| **Issue** | #589 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `6c74f44`.

| Citation | Holds? |
|---|---|
| `core/types/src/event.rs` `plugin.index_accepted` as the last event added: the variant, `KINDS`, `may_come_from`, and the in-file `samples()` checked against `Event::KINDS` | Holds |
| `SCHEMA_VERSION` 26, `STATE_VERSION` 19 | Holds |
| `core/engine/src/engine.rs:262` `through_the_api` | Holds |
| `core/engine/src/engine.rs:856` `Engine::issue_agent`, a decision signed by `submit_checked` with the operator's key | Holds |
| `core/engine/src/approvals.rs:20-30` `DECISIONS`, 9 kinds | Holds |
| `core/types/src/snapshot.rs:424-450` image upgrade rows | Holds |
| `core/hyalos/src/tools_cmd.rs` `DECISIONS`, 13 entries | Holds |
| `core/hyalos/src/agent_cmd.rs:35-53`, dispatched at `core/hyalos/src/main.rs:34` | Holds |
| Trusted core at `f11959f`: 28,594 counted lines | Holds (the same at `6c74f44`) |

No difference touches this slice's Contracts.

## Acceptance

No `cargo` build, test, clippy or xtask command was run on the developer's host, because compiling crashes the WSL VM. Only `cargo fmt --all` (rustfmt) ran. Every Verify command, and the claim that each test below passes and none skips, has this PR's CI run as its evidence. The line count below was made by a script that reimplements `cargo xtask lines`' rule: non-blank, non-`//` lines before the first `#[cfg(test)]` in `core/*/src`.

| ID | How it is shown |
|---|---|
| S-02.8 | `core/hyalos/tests/os_mcp.rs`: `engine_s_02_8_e1_the_tool_list_is_the_commands_and_no_tool_signs_or_admits_a_program` (`tools/list` equals `tools_cmd::COMMANDS`, `DECISIONS` holds `os sign` and `os revoke`, and no tool or tool command is one of them); `engine_s_02_8_e2_an_mcp_call_that_would_sign_or_admit_a_program_is_refused` (six approving tool names are refused with -32602, nothing is written, and the program does not stand). No file under `core/hyalos/src/mcp/` changed |
| S-02.9 (decision side) | `core/engine/tests/os_programs.rs`: `engine_s_02_9_decision_side_a_signature_stands_until_a_later_decision_revokes_it` (sign, other events, revoke, re-sign, reopen; `approvals` accepts all three signatures); `engine_s_02_9_e3_a_program_decision_signed_with_another_key_fails_the_approvals_check` (`WrongOperator`, and `Unsigned` for one written raw with no signature). `core/hyalos/tests/os_mcp.rs`: `engine_s_02_9_decision_side_os_sign_and_revoke_record_the_operators_signed_decision` (the binary with `--passphrase-stdin`; exit 1 with `os.already_signed` and `os.not_signed`; exit 2 for bad usage) |
| S-05.3 | `core/types/tests/schema.rs`: the version 27 rows and `engine_s_05_3_e1_schema_27_pins_program_decided_record_linked_and_the_descriptor_held_tier`; `core/engine/tests/origin_and_time.rs`: both kinds in `ready` and `accept`, and `engine_s_05_3_e2_the_all_kinds_loop_reaches_program_decided_and_record_linked`; `core/engine/tests/image_records.rs`: `PINNED` holds a program, a link and an os job, and `engine_s_05_3_e2_the_pinned_image_holds_a_program_a_link_and_an_os_job` |
| S-05.4 | `engine_s_05_4_e1_a_raw_submit_of_either_new_event_is_refused` (`submit` and `submit_all`, `ThroughTheEngineApi`); `engine_s_05_4_e2_the_broker_sending_either_new_event_is_refused` (`OriginNotAllowed`); also `the_broker_may_submit_nothing_but_a_gate_answer` in `origin_and_time.rs`, which now reaches both kinds |
| S-05.5 | `engine_s_05_5_e1_a_version_26_log_loads_and_replays_to_the_same_state`: nine rows written raw at version 26, with the payloads in that version's form, and the state asserted field by field by hand. `replay` gives the same state, and so does a reopen. The log then carries on at version 27 |
| 2.1 | `engine_2_1_engine_side_signing_a_program_that_stands_is_refused_os_already_signed`, `engine_2_1_engine_side_revoking_a_program_that_does_not_stand_is_refused_os_not_signed`, `engine_2_1_engine_side_a_decider_other_than_a_human_is_refused` |
| 2.2 | `engine_2_2_state_side_refuses_a_link_for_an_unknown_running_v1_or_linked_job` |
| 2.3 | `engine_2_3_engine_side_start_os_job_writes_task_created_and_job_started_in_one_write`, `engine_2_3_engine_side_end_os_job_writes_ended_linked_and_completed_in_one_write`, `engine_2_3_engine_side_end_os_job_without_a_link_writes_ended_and_completed`, `engine_2_3_engine_side_a_refused_link_leaves_the_job_running_with_nothing_written` (the log rows' sequence numbers, times and kinds) |
| 2.4 | `core/types/tests/snapshot.rs`: the version 20 row and `engine_2_4_state_version_is_20_and_a_version_19_image_loads_with_empty_programs_links_and_os_jobs`; `core/engine/tests/os_programs.rs`: `engine_2_4_engine_side_a_version_19_image_restores_a_state_with_no_hyalos_records` |
| 2.5 | `docs/adr/0148-schema-27-signed-programs-and-linked-records.md` with its row in `docs/adr/README.md`. It is left **Proposed**; the operator sets it Accepted in the PR's last commit |

Trusted core: 243 counted lines added, so 28,837 in all, which is within the 28,839 ceiling for this slice. CI's `cargo xtask lines` is the binding count.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI's run is the evidence for every `cargo` line | Compiling crashes the developer's WSL VM | n |
| C16 `start_os_job(at, request, job, task_identity)` | `start_os_job(at, request) -> JobId`: the engine names the job (the `job.started` sequence number) and returns it, and the hyalOS task identity is not passed | Schema 27 stores no task identity at start; it arrives in the link (C13). A job id cannot be chosen by the caller in one write | y (signature only; Slice 6 calls it this way) |
| A version 26 `events.db` fixture file under `core/engine/tests/` | The fixture is built at test time by raw `Log::append` rows at version 26, with hand-written payloads | Committing a binary SQLite file the host cannot produce without running a build. The rows are not made by the new code, as Verify rule 5 requires | n |
| C2 reports refusals "as `agent_cmd.rs` does" | `os_cmd.rs` prints the engine's error text, which names the code (`os.already_signed`, `os.not_signed`), through `operator_cmd::finish` | No new mapping code | n |
| 2.5: the ADR is set Accepted in the PR's last commit | Left Proposed | Setting it Accepted is the operator's step at merge | n |

## Decisions

- **An unknown job's link** is refused as `LinkRefused(job)`, the same as a running, linked or v1 job. The state answers "not linkable" without telling an unknown job apart from the rest. At `end_os_job`, an unknown job is refused first, as `UnknownJob`, by its `job.ended`.
- **One write.** `start_os_job` and `end_os_job` go through a private `write_retrying`, which `submit_all` now shares. On each attempt it builds the events from the caught-up state, so `start_os_job`'s `job.started` names the sequence number its `task.created` will have. If a link is refused, the whole write is refused: the job stays running and nothing is written.
- **Attestation.** A hyalOS `job.started` carries `Attestation::None(attestation.hyalos_record)`. The record, not the substrate, is the evidence.
- **Revoking a revoked program** is refused with `os.not_signed`, like revoking one that was never signed.

## Discoveries

- For Slice 6: `end_os_job` takes the job's task from the state. A caller passes only the job id.
- The ceiling leaves two counted lines. Later slices must count against 28,837, not the estimate.
- `skills/set-up-hyalos/SKILL.md` lists the decisions an agent must not run, and `os sign|revoke` is not in that list yet. CLAUDE.md now lists them. The skill is left for the slice that tells the operator to sign.
