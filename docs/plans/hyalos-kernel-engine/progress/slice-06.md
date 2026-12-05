# Slice 6 — The engine runs a hyalOS task as a step and links its record

| | |
|---|---|
| **Status** | done |
| **Issue** | #593 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `f04aaa4`.

| Citation | Holds? |
|---|---|
| `core/hyalos/src/run_cmd/drive.rs:229-244` (`job_started`, `BrokerHeld` at 239), `:248-283` (`end`), `:348-360` (`complete`) | Holds |
| `core/hyalos/src/run_cmd/step.rs:9` (`typed_step`) | Holds |
| `core/hyalos/src/run_cmd/mod.rs:383` (`Stamps`), `:405-411` (`Failure::new`) | Holds (384, and `new` at 412) |
| `core/hyalos/src/run_cmd/report.rs:6` (`Ended`) | Holds |
| `core/engine/src/engine.rs:668` (`rule_gate`) | Holds (now 706, after Slices 2 and 3) |
| `core/hyalos/src/run_cmd/actor.rs:354` (`hold_lost`, its `rule_gate` at 373) | Holds |
| `core/hyalos/src/launch.rs:154-205` (`launch_confined`), `:203` (`process_group(0)`) | Holds |
| Slice 2 and 3's C16: `Engine::start_os_job`, `end_os_job` (`job.ended`, `record.linked`, `task.completed` in one write), `admit_program`, `RecordLink`, `Admission` | Holds |
| Slice 4's `os_settings` (`OsSettings::load`, `binary`, `ledger_key_safe`, `refused`) and `os_launch::helper` | Holds |
| C10: `hyalos-os/audit/src/contract.rs:32` (`KINDS = [NOTIFY, CHAT]`), `record.rs:17-18` (`NOTIFY = 0`, `CHAT = 1`) | Holds |
| `core/types/src/workflow.rs:26` (`WORKFLOW_VERSION = 2`), `core/substrate/src/lib.rs` (`Substrate`) | Holds, and neither changes |

No difference touches this slice's Contracts.

## Acceptance

No `cargo` build, test, check, clippy or xtask command ran on the developer's host, because compiling crashes the WSL VM, and no `hyalos`, `task-kernel` or `attest` binary was run. Only `cargo fmt --all` (rustfmt) ran. Every Verify command, and the claim that each test below compiles, passes and is not skipped, has this PR's CI run as its evidence.

The non-cargo Verify lines ran here:

- Verify command 13, the `git diff --exit-code` over `drive.rs`, `actor.rs`, `step.rs`, `workflow_run.rs`, `draft.rs` and `core/hyalos/tests` but `os_*`: no output, exit 0.
- Verify rule 4's no-skip grep over the added test lines: no output.
- `git diff --exit-code` of `core/hyalos/src/mcp/`, `core/hyalos/tests/mcp.rs` and `core/types/tests/manifest.rs`: no output, exit 0.
- Trusted core, counted by a script that applies `crates/xtask`'s rule (lines before the first column-0 `#[cfg(test)]`, no blank line, no line starting `//`) and reproduces the base's 29,044: 29,250, at or below 29,254. Added: 206, of which `run_cmd/os.rs` 191, `os_launch.rs` 9, `os_cmd.rs` 5, `run_cmd/mod.rs` 1 and `main.rs` 0 (the usage line grows). CI's `cargo xtask lines` is the binding count.

The tests are in `core/hyalos/tests/os_run.rs` and `core/hyalos/tests/os_tier.rs`, on the stub install directory of `core/hyalos/tests/os_fixture/mod.rs`. Each run is made in the test's process through `hyalos::run_cmd::os::run`, against a KVM stand-in file; S-02.9's decisions and 6.4's and 6.7's commands run the `hyalos` binary.

| ID | How it is shown |
|---|---|
| S-01.1 (run side) | `engine_s_01_1_run_side_a_signed_program_that_needs_no_credential_runs_as_a_hyalos_step`, the dry run: exit 0 with a record prints `task.created`, `job.started` (substrate `hyalos`), `job.ended Succeeded os.ok`, `record.linked`, `task.completed`; exit 1 with no record prints `job.ended Failed os.monitor_failed` and no `record.linked`. S-01.1.e1 is Slice 8's |
| S-01.2.e1 | `engine_s_01_2_e1_run_side_exit_0_ends_the_job_succeeded_then_the_task_completes` |
| S-01.3.e1 | `engine_s_01_3_e1_run_side_a_refusal_ends_failed_and_its_text_is_not_in_the_log`: the stub prints `refused: STUB-REFUSAL-TEXT` and exits 1; the text is in neither the report nor `events.db` and its WAL, whose search finds `job.ended` |
| S-01.3.e2 | `engine_s_01_3_e2_run_side_a_monitor_killed_by_a_signal_ends_failed_never_unended` |
| S-01.7.e1 | `engine_s_01_7_e1_run_side_no_hyalos_trust_or_test_variable_reaches_the_monitor`: the test runs itself again with `HYALOS_TRUST_LOG_DIR`, `HYALOS_TEST_MARKER` and `ANTHROPIC_API_KEY` set; the monitor's environment is exactly C8's |
| S-01.7.e2 | `engine_s_01_7_e2_run_side_the_monitor_gets_exactly_c8s_variables` |
| S-01.8.e1 | `engine_s_01_8_e1_run_side_no_hyalos_install_named_is_refused_before_task_created`: no settings (`os.not_set_up`), no `attest` (`os.binary_missing`), no kernel image (`os.kernel_missing`), each with no event and no monitor |
| S-01.8.e2 | `engine_s_01_8_e2_run_side_a_host_with_no_kvm_is_refused_before_task_created` (`os.no_kvm`, and `task-kernel` never starts) |
| S-01.9.e1, e2 | `engine_s_01_9_e1_exit_side_a_non_zero_exit_is_the_one_generic_code`, `engine_s_01_9_e2_exit_side_a_sigkill_is_the_signal_code` |
| S-02.1 (run side) | `engine_s_02_1_run_side_an_admitted_program_with_no_kind_and_no_question_starts_its_monitor`. S-02.1.e1 is Slice 8's |
| S-02.2.e1 | `engine_s_02_2_e1_run_side_an_unsigned_program_is_held_through_the_manifest_gate`: no monitor, `job.ended Held os.program_unsigned`, `hold.opened` on `Gate::Manifest` with the program digest as inputs, no link, no `task.completed` |
| S-02.3.e1, e2 | `engine_s_02_3_e1_run_side_a_changed_program_digest_is_held`, `engine_s_02_3_e2_run_side_fresh_data_records_under_a_signed_program_are_admitted` |
| S-02.4.e1, e2 | `engine_s_02_4_e1_run_side_a_forbidden_kind_ends_failed_and_the_monitor_never_starts`, `engine_s_02_4_e2_run_side_an_empty_may_touch_asks_about_no_kind` |
| S-02.4 (3.4) | `engine_s_02_4_policy_unavailable_run_side_policies_that_do_not_load_end_failed` |
| S-02.6 (run side) | `engine_s_02_6_run_side_a_signed_program_over_strangers_records_is_admitted`. S-02.6.e1 is Slice 8's |
| S-02.9.e1, e2 | `engine_s_02_9_e1_run_side_after_os_sign_the_run_is_admitted`, `engine_s_02_9_e2_run_side_after_os_revoke_the_run_is_held`: `operator init`, `policy approve`, `os sign` and `os revoke` run as the binary, under a throwaway passphrase |
| S-04.4.e1 | `engine_s_04_4_e1_run_side_a_hyalos_job_started_is_never_broker_held` (admitted and held runs: `DescriptorHeld`) |
| S-04.4.e2 | `os_tier.rs`: `engine_s_04_4_e2_tier_side_a_v1_reader_step_still_writes_broker_held` |
| S-04.6 (settings side) | `engine_s_04_6_settings_side_the_notarys_address_and_keys_reach_the_monitor_from_c6` |
| S-04.6.e2 | `engine_s_04_6_e2_settings_side_no_notary_address_is_refused_before_task_created` (`os.notary_unset`) |
| S-05.1.e1 | `engine_s_05_1_e1_run_side_one_link_names_the_job_task_program_record_hash_and_os_ok`: the hash is the literal from `printf 'STUB-RECORD\n' \| sha256sum` (`54e3a2a1…7852`). The unreadable cases: `engine_s_05_1_run_side_a_record_the_engine_cannot_read_ends_failed_with_no_link` (a FIFO, a directory, a link: `failed os.record_unreadable`, no link, the task completed) |
| S-05.2.e1 | `engine_s_05_2_e1_input_side_a_canary_in_the_inputs_is_nowhere_in_the_log`: after the run returned, `events.db`, `-wal` and `-shm` hold no `CANARY-7f3a` but hold `"job":<the job>`, and the run directory's inputs copy holds the canary |
| S-05.7.e1 | `engine_s_05_7_e1_run_side_a_refusal_before_any_record_writes_no_link` |
| S-05.8.e1, e2 | `engine_s_05_8_e1_run_side_a_record_then_exit_1_links_it_with_the_generic_code`, `engine_s_05_8_e2_run_side_exit_0_with_a_record_links_it_with_os_ok` (and exit 0 with no record: no link) |
| S-06.1.e1 | `os_tier.rs`: `engine_s_06_1_e1_coding_side_fix_issue_runs_as_today_with_no_hyalos_settings`: the shipped `fix_issue` over a missing issue, with no hyalOS settings, ends as before with one `BrokerHeld` job and no link. The existing `fix_issue`, actor and workflow tests are unchanged (Verify command 13) |
| S-06.2.e1 | CI's microVM job, running the existing substrate tests with `HYALOS_REQUIRE_MICROVM=1` (Verify rule 5's exemption) |
| S-06.3.e1, e2 | `os_tier.rs`: `engine_s_06_3_e1_workflow_side_a_version_1_workflow_file_is_accepted` (the shipped `fix_issue.json`, version 1, steps `triage`, `plan`, `fix`), `engine_s_06_3_e2_workflow_side_a_version_2_workflow_with_a_deterministic_step_is_accepted` |
| S-07.3.e1 | `engine_s_07_3_e1_engine_side_exit_1_with_no_record_claims_no_success` |
| S-07.5 (run side) | `engine_s_07_5_run_side_the_authorisation_reaches_the_monitor_only_as_its_variable`: only the `HYALOS_NOTARY_AUTHORISATION` line of the monitor's start holds it, the report and the log do not, and one of 63 characters or with a `-` exits 2 with nothing written |
| S-09.1.e1 | `engine_s_09_1_e1_start_side_the_monitor_starts_from_the_install_directory_not_path`: run again in a child whose `PATH` finds a decoy `task-kernel` first; the decoy never runs, `task` and `live` start from the install directory, and the monitor's `PATH` is `/usr/bin:/bin` |
| 6.1 | `engine_6_1_run_side_a_program_that_needs_a_credential_fails_closed_before_its_monitor` (kind 0, kind 1, two questions) |
| 6.2 | `engine_6_2_run_side_the_monitor_is_given_the_copies_the_facts_were_read_from`: copies mode 600 equal to the originals, `staging` gone, `task` read `staging/guest` and `staging/inputs`, `live` was given `runs/<job>/{guest,inputs,record}` and `none`, started in the run directory and in the engine's process group |
| 6.3 | `engine_6_3_run_side_fact_lines_out_of_their_forms_are_refused_os_facts_unreadable` (nine malformed texts and a failing `task`) |
| 6.4 | `engine_6_4_r10_side_tasks_learnings_and_status_answer_over_a_hyalos_task` (see Deviations for `status`) |
| 6.5 | `engine_6_5_run_side_a_held_runs_output_prints_the_program_digest` |
| 6.6 | `engine_6_6_request_side_the_v1_request_is_the_tagged_sha256_of_task_and_program`: the literal `07fa60d5…acd9`, from `sha256sum` over the tag and 32 bytes each of `0xaa` and `0xbb`, and the run's `task.created` holds it |
| 6.7 | `engine_6_7_usage_side_minutes_out_of_range_exit_2_and_write_nothing` (in process, and the binary's exit 2) |
| 6.8 | `engine_6_8_kinds_side_the_engines_kinds_are_the_monitors` |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| rustix's `fs` feature arrives in Slice 8 | Enabled here | `read_regular` opens the record with `O_NOFOLLOW \| O_NONBLOCK`, so a link or a FIFO at the record path cannot block or redirect the engine (ADR-013). The feature adds no crate and `Cargo.lock` is unchanged | None |
| 6.4: `hyalos status` succeeds over a hyalOS task | `tasks` and `learnings` exit 0 and list it; `status <task>` exits 1 with `there is no such task`, as it does for any task the MCP server did not start | `status` is `job_status`, which reads `runs::view`, and that needs the MCP request stored when the server started the run. Changing it would touch `core/hyalos/src/mcp_cmd.rs`'s run views. Slice 9 or 10 may give hyalOS tasks a view | None |
| A failed run's report | The report goes to standard error with exit 1, through `operator_cmd::finish`, as every `os` command's error does | One output path for `os` | None |
| Group A, `os.inputs_unreadable` | Also covers a staging directory that cannot be made or written | No separate code is in C18 | None |
| `Stamps` (pattern to follow) | Not used: `start_os_job` and `end_os_job` take `SystemClock.now()`, and the engine is opened with `stamp_forward` | `Stamps` belongs to `drive` | None |
| `--minutes` | Parsed and range-checked (6.7) but not yet enforced | The deadline is Slice 7's | None |
| Files: modify `os_settings.rs` and `lib.rs` | Unchanged | `run_cmd` is already public and Slice 4's settings had what the run needs | None |
| `task-kernel task` that cannot start | `os.helper_failed` (Slice 4's `helper`), and one that exits non-zero or prints other lines is `os.facts_unreadable` | `helper` maps a spawn failure itself | None |

## Decisions

- `Facts` is a tuple struct and `parse_args` returns a tuple, so rustfmt keeps them on one line each; the line budget left 4 lines of room.
- The run directory move happens right after `job.started`; if it fails, the job ends `failed os.run_dir_failed` before admission is acted on, and the monitor never starts.
- A held run writes through `rule_gate` with `Gate::Manifest`, the program digest as inputs and `Stakes::irreversible()`, so the operator, not reevaluation, releases it. No `task.completed` follows a hold.
- An unreadable record wins over the exit: `failed os.record_unreadable`, no link, whatever the monitor's exit.
- The fixture signs with an operator key made from a seed in the test's process. Only S-02.9 makes `operator.key`, through `hyalos operator init` under a throwaway passphrase.

## Discoveries

- For Slice 7: the run directory is `<data>/hyalos-os/runs/<job seq>` and staging is removed and remade on each run; the lock and the `job` marker should guard both. `parse_args` already returns the minutes.
- For Slice 8: `os_launch::live` takes the variables as a list, so the `HYALOS_*_FD` variables and descriptors add to it; the credential checks are the two `Admission::Admitted if …` arms in `run_cmd/os.rs`.
- For Slices 9 and 10: `hyalos status` and `result` do not see a hyalOS task (6.4 above). The 64 MiB cap on the guest, inputs and record is `MAX_FILE` in `run_cmd/os.rs`.
- Trusted core is 29,250 after this slice, 4 lines under this slice's limit, and `run_cmd/os.rs` is 191 counted lines.
