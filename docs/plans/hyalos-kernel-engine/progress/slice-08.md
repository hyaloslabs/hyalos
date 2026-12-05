# Slice 8 — The step's credentials come from v1's store by descriptor

| | |
|---|---|
| **Status** | done |
| **Issue** | #595 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `b17764d`.

| Citation | Holds? |
|---|---|
| `core/hyalos/src/run_cmd/os.rs`: the two `Admission::Admitted if …` arms that refused any credential (Slice 6), `monitor` starting the monitor and then polling (Slice 7) | Holds |
| `core/hyalos/src/os_launch.rs`: `live` takes C8's variables as a list; `helper` with no standard input | Holds |
| `core/hyalos/Cargo.toml`: `rustix` with `fs` (enabled by Slice 6, at line 27, not 25) | Holds; `Cargo.lock` unchanged |
| rustix 1.1.6: `fs::memfd_create`, `MemfdFlags::{CLOEXEC, ALLOW_SEALING}`, `fs::fchmod`, `fs::fcntl_add_seals`, `SealFlags`, `fs::inotify`, `io::fcntl_setfd`, `io::FdFlags` | Holds (`fs` and `io` need no new feature) |
| `hyalos-os/monitor/src/bindings.rs:68-90` (`parse`, now at 71), `:128-164` (`prepare`, now at 141): three space-separated fields, a kind in `KINDS`, an absolute path, no kind twice, a trailing newline; the handed bindings are rewound and checked for owner and mode | Holds |
| `hyalos-os/monitor/src/live.rs:200-224` (`hand_over`, now at 303) and the `HYALOS_BINDINGS_FD`, `HYALOS_EFFECT_FD`, `HYALOS_MODEL_FD`, `HYALOS_TRANSPORT_FD` names (Slice 5) | Holds |
| `hyalos-os/attest/src/main.rs`: `attest pinned` (Slice 5) reads the credential on standard input and exits 0 or 1 | Holds |
| `core/hyalos/tests/os_fixture/mod.rs`, `core/hyalos/tests/os_run.rs` (Slices 6 and 7) | Holds |

No difference touches this slice's Contracts. The bindings format is unchanged (stop condition 4 does not trigger).

## Acceptance

No `cargo` build, test, check, clippy or xtask command ran on the developer's host, because compiling crashes the WSL VM, and no `hyalos`, `task-kernel` or `attest` binary was run. Only `cargo fmt --all` (rustfmt) ran. Every Verify command, and the claim that each test below compiles, passes and is not skipped, has this PR's CI run as its evidence.

The non-cargo Verify lines ran here:

- Verify rule 1's second check (a new `fn <id>_` in the diff for every ID in `$IDS`): no output.
- Verify rule 4's no-skip grep over the added test lines: no output. No new test returns early: each needs `/bin/sh`, `/proc`, `/usr/bin/setsid`, `/usr/bin/perl` (the fixture fails without them), `/usr/bin/mkfifo`, `sha256sum` and inotify, and fails without them.
- `git diff --exit-code` of `core/hyalos/src/mcp/`, `core/hyalos/tests/mcp.rs` and `core/types/tests/manifest.rs`: no output, exit 0. No event, wire or schema change.
- Trusted core, counted by a script that applies `crates/xtask`'s rule (Rust lines before the first column-0 `#[cfg(test)]` under `core/*/src`, plus Cedar files, with no blank line and no line starting `//`), which reproduces the base's 29,368: **29,449** (81 added: `run_cmd/os.rs` +72, `os_launch.rs` +9, `os_cmd.rs` 0). That is above Verify 8's planning ceiling of 29,409 and within the cap (see Deviations). CI's `cargo xtask lines` is the binding count.

`$IDS`: S-01.6, S-01.6.e1, S-01.6.e2, S-03.1, S-03.1.e1 (descriptor level), S-03.2, S-03.2.e1, S-03.3, S-03.3.e1, S-03.3.e2, S-03.4, S-03.4.e1, S-03.5, S-03.5.e1, S-03.6, S-03.6.e1, S-04.1, S-04.1.e1, S-04.2, S-04.2.e1, S-04.3, S-04.3.e1, S-04.3.e2, S-04.6, S-04.6.e1, S-04.7, S-04.7.e1, S-04.7.e2, S-05.2, S-05.2.e2, S-01.1, S-01.1.e1, S-02.1, S-02.1.e1, S-02.6, S-02.6.e1, 8.1, 8.2, 8.3. Not in `$IDS`: 6.1, which 8.1 replaces (the 6.1 test is removed); S-03.1.e1's post with the credential, Slice 10's developer run; S-03.6.e2 and the `attest pinned` half of S-04.1.e1, S-04.3.e1, S-04.3.e2, S-04.6.e1, the hyalOS side's (Slice 5).

Every test is in `core/hyalos/tests/os_run.rs`, on the stub install directory, which this slice extends (`os_fixture/mod.rs`): v1's store with made-up credentials (`TOKEN-KIND0-…`, a webhook URL holding `TOKEN-KIND1-…`, a 108-byte `TOKEN-MODEL-…`, `TOKEN-TRANSPORT-…`); a stub `live` that also records `/proc/<pid>/cmdline`, `ls -l` of its descriptors and, for each descriptor a `HYALOS_*_FD` variable names, the file, its `pos:` from `fdinfo` and the SHA-256 of its contents read through a second open; a stub `attest pinned` that records its start, descriptors, standard input's `pos:` and digest, and exits as the test says; and a `quiet` switch under which neither stub reads any descriptor's contents. Each S-ID test's name says its side.

| ID | How it is shown |
|---|---|
| S-01.6.e1 | `engine_s_01_6_e1_run_side_the_kind_0_token_is_in_neither_the_monitors_environment_nor_cmdline`: `may_touch` 0; the monitor's recorded `$0`, argv, `/proc/<pid>/cmdline` and environment, and everything the stub recorded, hold no `TOKEN-KIND0-…` |
| S-01.6.e2 | `engine_s_01_6_e2_run_side_an_anthropic_key_the_operators_shell_exports_is_not_in_the_monitors_environment`: the test runs again in a child whose environment exports `ANTHROPIC_API_KEY`; with a question, neither the monitor's nor `attest pinned`'s start holds an `ANTHROPIC` name or the value |
| S-03.1.e1 (descriptor level) | `engine_s_03_1_e1_run_side_the_kind_1_credential_reaches_the_monitor_on_its_descriptor`: `HYALOS_EFFECT_FD` names a descriptor the monitor holds on `<config>/hyalos-os/kind1.token`, at offset 0, whose contents' digest is the credential's; the job succeeds |
| S-03.2.e1 | `engine_s_03_2_e1_run_side_with_may_touch_0_only_kind_0s_credential_is_opened`, the Dry run (`-- --nocapture` prints the monitor's descriptors): the effect descriptor is on kind 0's file, the bindings descriptor on a `memfd` whose digest is kind 0's line, no descriptor on kind 1's file or on `bindings`, no store path in argv or environment, and an inotify watch for `IN_OPEN` and `IN_ACCESS` on kind 1's file sees nothing |
| S-03.3.e1 | `engine_s_03_3_e1_run_side_no_kind_1_credential_fails_closed_before_the_monitor`: `failed os.effect_credential_missing`, no monitor, no link, the task completed, no credential in the report or the log |
| S-03.3.e2 | `engine_s_03_3_e2_run_side_an_unusable_kind_0_credential_fails_closed_and_is_never_echoed`: empty, over 4,096 bytes, mode 640, a symbolic link, a FIFO and a directory, each `failed os.effect_credential_unusable` before the monitor, the token in neither report nor log |
| S-03.4.e1 | `engine_s_03_4_e1_run_side_a_token_only_under_hyalos_spike_is_never_used`: the token only under `<root>/home/.config/hyalos-spike/`, with no `bindings` in the store, a `bindings` line naming the `hyalos-spike` path, one reaching it through `..`, and no line for the kind: each `failed os.bindings_unusable` before the monitor, and an `IN_OPEN` watch on the `hyalos-spike` file sees nothing |
| S-03.5.e1 | `engine_s_03_5_e1_run_side_an_empty_may_touch_and_no_question_open_no_credential`: no descriptor handed, the monitor's environment exactly C8's, `attest pinned` never runs, and an `IN_OPEN` watch on every credential and `bindings` sees nothing |
| S-03.6 (engine side) | `engine_s_03_6_engine_side_each_credential_is_opened_and_never_read`: `may_touch` 1 and a question. An `IN_ACCESS` watch on kind 1's file, `model.key` and `transport.key` sees nothing while quiet stubs run, so no read by the engine, `pread` or second open included, happened; the positive control, the recording stubs' run, makes the watch fire; and each handed credential descriptor's `pos:` is 0, as is `attest pinned`'s own input's |
| S-03.6.e1 | `engine_s_03_6_e1_run_side_the_monitor_holds_kind_1s_credential_and_line_and_no_store_path`: one descriptor on kind 1's file, one `memfd`, no other descriptor into the store, the `memfd` holds kind 1's line alone, and argv and environment name no path into `<config>/hyalos-os/` |
| S-04.1.e1 (engine side) | `engine_s_04_1_e1_engine_side_model_key_is_the_only_model_credential_handed_over`: `HYALOS_MODEL_FD` is on `model.key` with its digest, `attest pinned` checked the same bytes, the monitor's only store descriptors are `model.key` and `transport.key`, and an `IN_OPEN` watch on a `provider.keys` sees nothing |
| S-04.2.e1 | `engine_s_04_2_e1_start_side_no_credential_bytes_start_the_monitor_or_attest_pinned`: `attest pinned` is started with argv `pinned` and the environment `PATH=/usr/bin:/bin` alone; neither its start nor the monitor's holds any credential's bytes |
| S-04.3.e1 | `engine_s_04_3_e1_run_side_a_key_attest_pinned_refuses_fails_closed_before_the_monitor`: an `sk-ant-api` key that `attest pinned` refuses (exit 1) gives `failed os.model_credential_refused`, no monitor, so no notary contact, and the key in neither report nor log; another exit is `failed os.helper_failed` (C18) |
| S-04.3.e2 | `engine_s_04_3_e2_run_side_a_107_byte_credential_fails_closed_and_is_never_echoed` |
| S-04.6.e1 (engine side) | `engine_s_04_6_e1_engine_side_the_transport_key_comes_from_v1s_store_on_its_descriptor` |
| S-04.7.e1 | `engine_s_04_7_e1_run_side_questions_with_no_usable_model_credential_or_transport_key_fail_closed`: `questions` 17 with `model.key` missing (`os.model_credential_missing`, `attest pinned` never runs) or mode 644 (`os.model_credential_unusable`), and `transport.key` missing (`os.transport_key_missing`) or mode 644 (`os.transport_key_unusable`); the monitor never starts |
| S-04.7.e2 | `engine_s_04_7_e2_run_side_no_question_needs_no_model_credential` |
| S-05.2.e2 | `engine_s_05_2_e2_destination_side_neither_the_webhook_url_nor_the_effect_body_is_in_the_log`: the stub writes the effect body to the run directory; after the run returned, `events.db`, `-wal` and `-shm` hold the job (the positive control) and not the destination, the body or any token, while the same search finds the destination in `bindings`, the body in the run directory and the webhook URL in its file |
| S-01.1.e1, S-02.1.e1, S-02.6.e1 (credential side) | `engine_s_01_1_e1_credential_side_the_advisory_triage_program_starts_its_monitor` (C3's five events, substrate `hyalos`), `engine_s_02_1_e1_credential_side_a_signed_program_whose_kind_1_the_policy_allows_is_admitted` (a policy that forbids kind 0), `engine_s_02_6_e1_credential_side_the_signed_program_over_strangers_records_is_admitted`: `may_touch` 1 and 17 questions with v1's store; admitted, the monitor holds all four descriptors and the job succeeds |
| 8.1 | `engine_8_1_run_side_a_program_with_its_credentials_in_v1s_store_reaches_the_monitor`, rewritten from 6.1's cases (kind 0, kind 1, two questions): each reaches the monitor with the variables it needs and succeeds |
| 8.2 | `engine_8_2_descriptor_side_only_the_monitor_inherits_the_handed_descriptors`: `attest pinned`, started while the bindings `memfd` and kind 1's credential were open, holds only its standard input on `model.key`; the monitor holds exactly the four descriptors its variables name; `os_launch.rs` and `run_cmd/os.rs` hold no `pre_exec` or `unsafe` outside comments. The tests of a file take one `static` lock from the first machine each makes |
| 8.3 | `engine_8_3_engine_side_once_the_run_returns_the_engine_holds_no_credential_descriptor`: after a run that started its monitor and after one `attest pinned` refused, `/proc/self/fd` has no descriptor on a store file or the bindings `memfd` |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify 8: `trusted core:` at or below 29,409 | Measured 29,449 (81 added, against the estimate of 70; the base was already 29,368, 29 over Slice 7's ceiling) | The open and `fstat` rule, the bindings structure and place checks, the sealed `memfd`, `attest pinned` with its exit mapping, and the handoff did not fit in fewer lines | n: the binding rule is the 1,000-line cap (plan.md:98): 29,449 + 50 (Slice 9's estimate) = 29,499 ≤ 29,594 |
| Files: modify `os_settings.rs` | Unchanged | `OS_DIR` and `refused` were all the slice needed from it | n |
| Files: not `os_cmd.rs` | `os_cmd.rs` passes `Stdio::null()` to `helper` | `helper` gained a standard-input parameter for `attest pinned` (C19), and `os ledger` is its other caller | n |
| Shared contract: the os tests that spawn take one shared `static` lock | The fixture takes it from the first `Machine::new` of each test's thread and holds it until the thread ends, so each `os_*` test file's tests run one at a time | A lock only around a run would deadlock 7.2, whose second run starts while the first is live; holding it per test covers every spawn, the binary's and `respawned`'s included | n |
| The stub records "the digests of descriptor contents" | Recorded for the `HYALOS_*_FD` descriptors only, through a second open of `/proc/<pid>/fd/<n>`, and skipped under `quiet` | A second open leaves the handed descriptor's offset at 0, so the `pos:` check holds; the inotify half needs stubs that read nothing | n |

## Decisions

- `credentials` opens in this order: the bindings line and the effect credential, then `attest pinned` on its own open of `model.key`, then the monitor's `model.key` and `transport.key`. So `attest pinned` starts while two credential descriptors are open, which 8.2 uses to prove close-on-exec. Any failure drops what was opened.
- `bindings` is read with the same open and `fstat` rule as a credential (owner, mode 600 or tighter, 1 to 4,096 bytes), as the monitor's `MAX_BINDINGS` is 4,096. A missing `bindings` is `os.bindings_unusable`, as C7 lists no `os.bindings_missing`.
- A credential path may be anywhere under `<config>/hyalos-os/`, not only directly in it, and may not contain a `..` component (C7: "any component outside"). The place field is copied unchecked; the monitor checks it.
- `attest pinned` is started through `os_launch::helper`, which gained a standard-input parameter, with the 30-second `HELPER_LIMIT`. Its exit 0 goes on, 1 is `os.model_credential_refused`, any other exit or a signal `os.helper_failed`, and the limit `os.helper_timeout`.
- The attest path is the `task-kernel` path's sibling `attest`, which preflight already checked as `settings.binary("attest")`.
- `os_launch::live` clears `FD_CLOEXEC` and sets each variable itself; `monitor` drops the engine's copies right after the spawn returns, before the marker and the poll loop (Slice 7's discovery).
- ADR-0151 (Proposed) amends ADR-0150's "with no standard input" for `attest pinned`. ADR-0150 is Accepted, so its text is not edited; when ADR-0151 is accepted, ADR-0150's Status line should gain a sentence naming that change, in the same commit.

## Discoveries

- For Slice 9: `run_cmd/os.rs` is 339 counted lines and the trusted core 29,449, so Slice 9 has 145 lines to the cap (29,594). `os_launch::helper` now takes a `Stdio` for standard input; `os fetch`'s connector call can pass `Stdio::null()`.
- For Slice 10: the store layout the engine reads is `<config>/hyalos-os/{bindings, model.key, transport.key}` plus each effect credential `bindings` names, which must lie under `<config>/hyalos-os/` and pass the `fstat` rule (owner, no group or other bits, 1 to 4,096 bytes). The operations page should say a `hyalos-spike` file must be moved there and `bindings` rewritten with the new paths. The security page should say the engine holds credential descriptors only until the monitor is started.
- The tests of each `os_*` file now run one at a time; `os_run.rs` is long-running (its Slice 7 tests wait seconds each).
