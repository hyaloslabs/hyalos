# What the engine trusts when it runs a hyalOS task

The engine can run a hyalOS task as a step of its own (`hyalos os run`, [ADR-0148](../adr/0148-schema-27-signed-programs-and-linked-records.md) to [ADR-0151](../adr/0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md)). That changes what the engine process holds and whom it trusts. This page says what changed, against the [threat model](threat-model.md). The procedure is [hyalos-tasks.md](../operations/hyalos-tasks.md). Paths are relative to the repository root, and `file::name` names a function, constant or test in that file.

## The engine holds secret descriptors for a short window

A hyalOS step's credentials stay in the engine's config directory (`<config>/hyalos-os/`), not in `provider.keys`, and leave it only as open descriptors. For an admitted program the engine opens only what its contract needs: with an effect kind, that kind's credential file and a sealed memfd holding that kind's one bindings line; with questions, the model credential and the transport key (`core/hyalos/src/run_cmd/os.rs::credentials`, `::sealed`). It opens each without following a link or blocking, checks it by `fstat` alone, and never reads it (`::credential`).

Every descriptor is opened close-on-exec, so no helper the engine starts in the meantime, `attest pinned` included, inherits one. The engine clears close-on-exec on the handed descriptors only for the monitor's spawn (`core/hyalos/src/os_launch.rs::live`, `::fcntl_setfd`), with no `unsafe` and no `pre_exec`, and drops its own copies as soon as that spawn returns, before it waits on the monitor (`core/hyalos/src/run_cmd/os.rs::monitor`). So the engine holds open secret descriptors from credential opening until the monitor's spawn returns, a window bounded by `attest pinned`'s 30-second limit and the spawn itself, well within the life of a step that the plan pack's ADR-003 allows. A credential reaches no environment variable, argument, log line or reason code.

Tests: `core/hyalos/tests/os_run.rs::engine_8_2_descriptor_side_only_the_monitor_inherits_the_handed_descriptors`, `::engine_8_3_engine_side_once_the_run_returns_the_engine_holds_no_credential_descriptor`, `::engine_s_03_6_engine_side_each_credential_is_opened_and_never_read`, `::engine_s_01_7_e1_run_side_no_hyalos_trust_or_test_variable_reaches_the_monitor`.

## The hyalOS install is trusted for admission

Before it admits a program, the engine runs the install directory's `task-kernel task` on copies of the guest and inputs and accepts its five fixed-form fact lines: the task identity, the guest, the program digest, the effect kind the contract may touch and its question count (`core/hyalos/src/run_cmd/os.rs::read_facts`). The engine does not parse the contract itself, so the hyalOS install is trusted for admission, as it already was for enforcement (the plan pack's [ADR-008](../plans/hyalos-kernel-engine/decisions/ADR-008-the-engine-admits-on-facts-the-installed-task-kernel-prints.md)). The monitor is then given the same copies the facts were read from.

The engine starts hyalOS programs only from the `install` directory the settings name, never from `PATH`, and only when the directory and each program are owned by the operator or root and writable by neither group nor others (`core/hyalos/src/os_settings.rs::OsSettings::binary`, `::install_safe`). An install built with test features would trust a stand-in log, which is why the procedure builds it with no `--features`, and why the monitor's environment is cleared of every `HYALOS_TRUST_*` variable.

Tests: `core/hyalos/tests/os_run.rs::engine_s_09_1_e1_start_side_the_monitor_starts_from_the_install_directory_not_path`.

## The public log and the timestamp calendar are trusted outside parties

The monitor enters each link of the operator's chain in the public transparency log, Sigstore Rekor, and asks an OpenTimestamps calendar to anchor it. Both addresses, and Rekor's key, are compiled into the release build: `hyalos-os/audit/src/chain.rs::REKOR`, `::REKOR_KEY`, `hyalos-os/monitor/src/ledger.rs::CALENDAR`. A release build has no setting to replace them. The verifier trusts Rekor to have shown every entry under the operator's key, and its report says so (`not proven: the log is trusted to have shown every entry under the operator's key`). A verifier never needs the engine's `events.db`.

Tests: `hyalos-os/verify/tests/no_events_db.rs::engine_s_05_6_e2_verify_side_the_record_passes_with_events_db_and_with_none`, `::engine_s_05_6_e3_verify_side_one_altered_byte_gives_the_same_refusal_both_times`.

## The monitor, `attest` and the effect tools run as the same user as the engine

They have no filesystem confinement. The engine hands over only the credentials the admitted contract grants, and never opens the others, so a credential the contract does not grant is not handed over and never opened. It is not out of their reach by path: a flaw in the monitor, `attest` or an effect tool could open any file the operator's user can. Only the machine runner, which runs the guest, confines itself, with Landlock and a system-call filter, before the guest's first instruction (`hyalos-os/monitor/src/runner.rs::landlock`, `::seal`). Confining the monitor, `attest` and the tools is a follow-up.

The monitor leads a session of its own (`hyalos-os/monitor/src/live.rs::setsid`), and when a step ends the engine kills every process of that session, so no tool outlives its step to send an effect late (`core/hyalos/src/os_launch.rs::kill_session`).

Tests: `core/hyalos/tests/os_run.rs::engine_s_03_2_e1_run_side_with_may_touch_0_only_kind_0s_credential_is_opened`, `::engine_s_03_4_e1_run_side_a_token_only_under_hyalos_spike_is_never_used`, `::engine_7_1_sweep_side_a_grandchild_in_its_own_group_is_gone_at_a_normal_end_and_at_the_deadline`; `hyalos-os/monitor/src/confine_tests.rs::core_s_04_3_both_confinements_hold_before_any_guest_instruction`.

## The notary refuses a run whose task is not the authorised one; the audit still checks

At each of a run's sessions `attest` sends the customer's notary the run's intent link, the exact bytes the ledger logged. The notary refuses the session with the word `task`, before anything is spent, unless the link's hash is the run and it is an intent link (`hyalos-os/attest/src/lib.rs::intended_task`), and, once it has read the authorisation, unless the task the link names is the authorisation's (`hyalos-os/attest/src/bin/notary.rs::spend`). The monitor reports the word as `NoAuthorisation` (`hyalos-os/monitor/src/live.rs::refusal`). So a run over inputs one byte different from those the customer authorised is refused before any session is served: no ticket is spent, no effect is sent and no record is written ([ADR-0152](../adr/0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md)). That lifts, for an honest runtime, the limit the plan pack's [ADR-014](../plans/hyalos-kernel-engine/decisions/ADR-014-the-audit-not-the-notary-refuses-altered-inputs.md) recorded. The notary still sees no input, only the hashes the intent link holds.

What it does not prevent: an operator who lies about the intent, sending a link that names the authorised task while running other inputs, is served. Its record is refused by the audit, because either the run the notary signed is not the record's intent or the ticket's task is not the record's (`hyalos-os/audit/src/audit.rs::audit_record`). And an operator who holds the effect credential can always act outside hyalOS, with no run at all. The operator's fetch-then-run order and the customer's check of the printed task stay part of the procedure.

Tests: `hyalos-os/monitor/src/forgery_engine_tests.rs::engine_s_07_5_e2_a_run_on_inputs_one_byte_different_is_refused_before_it_is_served`; `hyalos-os/attest/tests/notary.rs::adr_0152_an_intent_naming_another_task_is_refused_task_and_spends_nothing`, `::adr_0152_intent_bytes_that_are_not_the_runs_link_are_refused_task`; `hyalos-os/monitor/src/forgery_tests.rs::s_03_5_e5_an_operator_who_tells_the_notary_another_run_is_refused`, `::record_s_05_7_e2_a_varied_input_under_the_original_authorisation_is_refused`.
