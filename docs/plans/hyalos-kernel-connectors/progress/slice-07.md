# Slice 7 — Bindings, the credential handoff and kind `0`'s move off `gh`

| | |
|---|---|
| **Status** | done |
| **Issue** | #566 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-03 |

## Preflight

Checked on the branch's base, `761aa9b`. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 10735 / 12000 lines`.

| Citation | Holds |
|---|---|
| `hyalos-os/monitor/src/main.rs`: count check `:781`, `LIVE_USAGE` `:721`, issue parse `:802`, `runner::check` `:808-809`, `no home` `:831` | holds, moved by 2 lines: count check `:783`, `LIVE_USAGE` `:723`, issue parse `:804`, `runner::check` `:811`, `no home` `:833`. Same code, same order |
| `hyalos-os/monitor/src/live.rs`: `run_tool` `:188-238`, `Live::new` `:248-269` | holds |
| `UNSAFE_FILES` (`crates/xtask/src/hyalos.rs:18`), `live.rs` listed | holds |
| `live_command` (`live_tests.rs:938`) | holds at `:939` |
| `runner_tests.rs:1186`/`:1213`, `confine_tests.rs:563`/`:574` | holds |
| `digest_contract_with` (`contract_tests.rs:58`), `kvm_backend` (`profile_tests.rs:93`) | holds |
| Probe builds and `live` calls (`one_process.sh:96-102`, `:247`; `two_machines.sh:118-124`, `:286`) | holds |
| `progress/slice-04.md` has a 4.1 result | holds (status `201`, an `/issues/…#issuecomment-…` URL) |

## Acceptance

### What ran locally, and what did not

This host crashes when a test boots a KVM machine, and `/dev/kvm` opens here, so a KVM test would run rather than skip. Before each run, the tests the filter selects were listed (`-- --list` with the same filter and skip) and every body and helper was read. None calls `kvm_backend`, `machine_gate` or `runner::`, or uses a KVM backend. Every `live` command started from a test is refused before `runner::check`, or has its `ledger` taken by a file. `HYALOS_KERNEL` is a readable stand-in, and `HYALOS_TEST_NO_CONFINEMENT=landlock` is set in `bound_live`, so a run that got past its refusal would still fail the runner's confinement before any link. Each success path runs in-process on `Backend::Process`.

Ran locally:

- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features $fm connectors_ -- --skip _kvm --nocapture`:
  - unit tests: 37 passed;
  - `audit_cli`: 1 passed;
  - `generate`: 5 passed;
  - `release_switches`: 1 passed.
  
  0 failed in each.
- `… -p task-kernel --test release_switches connectors_7_6 -- --nocapture`, the default build: 1 passed, 0 failed.
- `… -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile`: 1, 1 and 2 passed, 0 failed.
- No test printed a `skipped:` line.

Not run locally, left to this PR's CI `hyalos-os` job:

- `connectors_s_01_9_e1_monitor_no_child_opens_the_credential_descriptor_kvm`, skipped by `--skip _kvm`. It boots a KVM machine through `kvm_backend`.
- `connectors_s_05_4_e1_an_ungranted_chat_kind_is_unknown_effect_kvm` (Slice 1's), skipped by `--skip _kvm` for the same reason.
- 7.9's three tests, which start a machine runner:
  - `core_s_04_1_a_live_run_checks_the_runner_before_its_chain`;
  - `core_s_04_3_e1_a_host_without_landlock_refuses_the_run_naming_landlock`;
  - `core_s_04_3_e2_a_seccomp_filter_that_fails_to_install_refuses_before_the_guest_runs`.
  
  The `connectors_` filter does not select them. They compile, and clippy passes on them.
- `hyalos-os/attest/tests/canary.rs`'s probe tests: `attest` is not one of the packages this executor may run. Their stubs changed: no `gh` stub, a `bindings` file, a stub `hyalos-connect` and two script arguments. They compile, and clippy passes on them.
- No other `task-kernel` test, and no workspace test run.

`unit` is `src/bindings_tests.rs`. `live` is the Slice 7 section of `src/live_tests.rs`. `release` is `tests/release_switches.rs`.

| ID | How it was shown |
|---|---|
| S-01.1, S-01.1.e1 | live `connectors_s_01_1_e1_monitor_the_token_reaches_the_tool_on_descriptor_3_only`: the stand-in reads the token whole from descriptor 3. No part of it is in its arguments, its environment or its standard input, and the environment holds no `HOME` or `HYALOS_` variable |
| S-01.2 | live `connectors_s_01_2_monitor_the_descriptor_is_unread_when_the_tool_gets_it` (the stand-in reads `/proc/self/fdinfo/3` first and exits 1 unless `pos` is `0`; it saw `0`); unit `connectors_s_01_2_monitor_no_read_of_the_credential_file_in_the_source`; Verify's B4 grep: no output |
| S-01.3, S-01.3.e1 | live `connectors_s_01_3_e1_monitor_a_failing_tool_leaves_no_byte_of_the_token` (a tool that exits 1 after reading the token: `EffectFailed`, no record, and neither link holds any part of it. The built monitor's refusal of a token file open to others prints none of it and writes nothing) |
| S-01.4 | live `connectors_s_01_4_monitor_a_contract_granting_two_kinds_is_refused` (`a live run may grant at most one effect kind`, stub and real, before any link) |
| S-01.5, S-01.5.e1 | live `connectors_s_01_5_e1_monitor_a_missing_credential_file_is_refused_before_any_link` |
| S-01.7 | unit `connectors_s_01_7_monitor_the_tool_is_the_fixed_name_beside_the_monitor` |
| S-01.8, S-01.8.e1 | unit `connectors_s_01_8_e1_monitor_a_credential_file_with_any_0o077_bit_is_refused` (each of the six bits, for both kinds); live `connectors_s_01_8_e1_monitor_kind_1s_credential_open_to_others_is_refused` (the message comes before 7.8's) |
| S-01.9, S-01.9.e1 | live `connectors_s_01_9_e1_monitor_no_child_opens_the_credential_descriptor_kvm`, with the helper's positive control. CI only |
| S-02.1 | live `connectors_s_02_1_monitor_the_tool_gets_the_bound_destination_split_at_the_hash` (args `owner/repo` and `7`) |
| S-02.2, S-02.2.e1 | live `connectors_s_02_2_e1_monitor_an_unbound_kind_is_refused_naming_only_its_number` (`effect kind 1 has no binding`) |
| S-02.5, S-02.5.e1 | unit `connectors_s_02_5_e1_monitor_the_whole_file_is_parsed_and_only_the_granted_kind_is_used`, `connectors_s_02_5_e1_monitor_any_malformed_part_makes_the_file_unusable` |
| S-02.6 | live `connectors_s_02_6_monitor_a_stub_run_reads_no_bindings` (a stub run with no `HOME` and a hostile bindings file passes preflight, and stops at its own ledger check) |
| S-02.7 | unit `connectors_s_02_7_monitor_the_bindings_are_one_file_naming_credential_paths` |
| S-02.8, S-02.8.e1 | live `connectors_s_02_8_e1_monitor_a_contract_granting_another_kind_than_expected_is_refused` (`the contract does not grant exactly the expected effect kind`, before the runner check) |
| S-03.1 (monitor) | live `connectors_s_03_1_e1_monitor_kind_0_posts_the_body_through_its_tool`: in-process, through a stand-in tool. Its standard input is exactly the body, its arguments are `owner/repo` and `7`, and the record holds one kind `0` effect with the body and the receipt |
| S-03.2, S-03.2.e1 | live `connectors_s_03_2_e1_monitor_a_signed_in_gh_is_never_started` (a `gh` stub on `PATH` never starts) |
| S-03.3 (monitor) | live `connectors_s_03_3_monitor_the_tools_exit_1_ends_the_run_effect_failed` |
| S-03.4, S-03.4.e1 | live `connectors_s_03_4_e1_monitor_every_committed_triage_record_replays_and_audits_as_before`. The built monitor replays all 9 `evidence/contract/*.record` files on the process backend, giving `replay identical`. `audit` gives the value measured on base, `refused: no salt for this record` |
| S-03.5 | unit `connectors_s_03_5_monitor_no_non_test_code_starts_gh`; Verify's `"gh"` grep and the M2 probe grep: no output |
| S-03.6 (monitor) | live `connectors_s_03_6_monitor_a_failing_tool_is_started_once` |
| 7.1 | live `connectors_7_1_monitor_the_tool_has_no_core_file_and_a_failed_step_starts_nothing`: `ulimit -c` is `0` in the tool. A descriptor the test process holds open without close-on-exec (`live::switch::inheritable`, a `dup`) does not reach the tool, compared by its target, while descriptor 3 reaches it as the token's file. The `#[cfg(test)]` `switch::BREAK_HANDOVER` makes `pre_exec` fail, and the run ends `EffectFailed` with no tool started |
| 7.2 | unit `connectors_7_2_monitor_a_symlinked_or_writable_tool_is_not_installed` (a tool of mode `0o775`, `0o757` or `0o777`; a tool directory of `0o775` or `0o757`; a symlinked tool; a symlinked tool directory; the effective user from `/proc/self/status` equals the files' owner) |
| 7.3 | unit `connectors_7_3_monitor_a_linked_or_writable_bindings_file_is_not_usable` (`0o600`, `0o644`, `0o640`, `0o400` accepted; `0o620`, `0o602`, `0o622`, `0o666` files and `0o770`, `0o707`, `0o777` directories refused; a symlinked file; a symlinked directory; a directory in the file's place) |
| 7.4 | live `connectors_7_4_monitor_only_a9s_two_forms_for_the_bound_destination_are_receipts`. Accepted: `/issues/`, `/pull/` and different case. Refused: the other forms, and a receipt over 512 bytes. It checks kind `0`'s `EFFECTS.md` row. Verify's `/pull/` grep exits 0 |
| 7.5 | unit `connectors_7_5_monitor_nothing_holding_the_credential_or_a_destination_is_debug` (no code line of `bindings.rs` or `live.rs` names `Debug` or `derive(`) |
| 7.6 | release `connectors_7_6_monitor_a_monitor_alone_refuses_a_run_granting_kind_0`, in the default build and the `test-switches` build. The monitor is copied alone, with `PATH` and seven plausible variables naming a stand-in. Then a `0o777` tool is put beside it. Both give `refused: effect kind 0's tool is not installed beside the monitor`, nothing starts and no file is written |
| 7.7 | live `connectors_7_7_monitor_a_real_run_has_six_arguments_and_a_stub_run_seven` (0 to 6 words after `live` other than the two forms; kinds `00`, `+0`, `2`, `-1`, ` 0`, `None`; `stub` alone, `stub x` and a stub with an extra word; the old `owner/repo 1` form; each prints the usage with the kernel path missing, so before any file read; the kernel path is missing, so each accepted form prints `refused: cannot read kernel`) |
| 7.8 | live `connectors_7_8_monitor_a_run_granting_kind_1_is_refused_until_its_tool_is_wired`; live `connectors_1_1_a_live_chat_effect_is_effect_failed_and_starts_no_program` moved to `Live::effect` |
| 7.9 | `runner_tests.rs`, `confine_tests.rs` and `live_command` changed as the plan says. CI only (see above) |
| 7.10 | live `connectors_7_10_monitor_a_granting_run_with_no_home_is_refused_at_the_bindings_preflight` |

### Verify, as run by the executor

The plan's local block, run as a script:

```text
fmt: no output; clippy with $f and without: no warning
s_01_1_e1 1  s_01_2 2  s_01_3_e1 1  s_01_4 1  s_01_5_e1 1  s_01_7 1  s_01_8_e1 2  s_01_9_e1 1
s_02_1 1  s_02_2_e1 1  s_02_5_e1 2  s_02_6 1  s_02_7 1  s_02_8_e1 1
s_03_1_e1 1  s_03_2_e1 1  s_03_3 1  s_03_4_e1 1  s_03_5 1  s_03_6 1
7_1 1  7_2 1  7_3 1  7_4 1  7_5 1  7_7 1  7_8 1  7_10 1  7_6 1   (all `_monitor`)
kvmgate: no output
connectors_ -- --skip _kvm: 37, 1, 5, 1 passed; 0 failed
release_switches connectors_7_6 (no features): 1 passed; 0 failed
skipped: lines: none
no_stand_in, no_stand_in_v5, no_spike_profile: 1, 1, 2 passed; 0 failed
B4 grep, "gh" grep, M2 grep, probe loop, notify grep: no output
digest_contract_with / /proc/self/status tests, EFFECTS.md /pull/ test: exit 0
hyalos-unsafe: unsafe only in the 11 listed files, each use with a SAFETY comment
hyalOS: 10924 / 12000 lines (91.0%)
```

189 lines added (B 10735, n 10924), against a stop at B + 360 = 11095. At the root, these pass:

- `cargo fmt --all --check`;
- `cargo xtask layout` (`21 workspace crates`);
- `cargo xtask docs` (`194 references in 3 pages`);
- `cargo xtask review-scope` (`51 rows agree with 3 lockfiles`);
- `cargo xtask review-package` (`7 sections, … 31 code references`).

The CI part of Verify is proven by this PR's CI run: the `hyalos-os` job, S-01.9.e1 and both `_kvm` counts, and 7.9's three tests. The executor did not wait for it.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify: the success-path legs that drive the `live` command past preflight need KVM and run only in CI | The success paths (S-01.1.e1, S-01.2, S-01.3.e1, S-02.1, S-03.1.e1, S-03.3, S-03.6, 7.1, 7.4) run in-process: `Live::effect` through `run_live`/`execute_as` on `Backend::Process`, with a stand-in tool and a real `EffectTool`. Only S-01.9.e1 boots KVM | The handoff, receipt check and failure paths are the same code whichever backend runs the guest; in-process they run on every host | n |
| `hyalos-os/attest/tests/canary.rs`: replace the `gh` stub | The stub is removed. The probe's home gains a `bindings` file, and a stub `hyalos-connect` is added for the stub `cargo` to copy. The script gets two arguments | The probe scripts now check for the bindings file and build `hyalos-connect` | n |
| `Mode`'s `large_enum_variant` | A plain `#[allow(clippy::large_enum_variant)]` with a reason comment replaces the old `cfg_attr` | `Live` now always holds the `EffectTool`, so the variant is large in every build; a run has one `Mode` | n |

## Decisions

- `bindings::prepare` takes the tool directory as a parameter, and `main.rs` always passes `current_exe()`'s parent. No switch exists in any build, so tests that start the built monitor copy it beside a stand-in (design §2.3 allows a `#[cfg(test)]` switch; none was needed).
- The credential file is opened `O_NOFOLLOW | O_NONBLOCK`, so a FIFO bound as a credential cannot hang preflight; `fstat` then refuses it as not regular.
- A stub seed that does not parse as a number prints the usage line, before any file read, like a bad `<kind>`.
- Kind `1`'s receipt check is Slice 8's. Until then `Live::effect` accepts a receipt only for kind `0` with its two arguments, and anything else is `EffectFailed`.
- The golden `poster()` builds an `EffectTool` directly (args `test.invalid/none`, `0`). The golden records' receipts stay byte for byte, without going through A9's check.
- The S-03.1.e1 monitor side checks that the tool's standard input is exactly the body. The comment's text template is the tool's, from Slice 6.
- 7.1's leaked descriptor comes from a `#[cfg(test)]` helper in `live.rs`'s `switch` module, since `unsafe_code` is denied outside the listed files and `std` opens every file close-on-exec. It is after the file's `#[cfg(test)]` line, so it adds no counted line.
- `run_tool`'s parameter is `handed: Option<&File>`, not `credential`, so `t_3_3`'s ban on `credential:` in `live.rs` holds.
- `hyalos-os/CHANGES.md` is not changed. Its entries are for a customer running a notary, and the `live` command line is the operator's (design, Modifier: public-api, "Deprecation", is the operator's note).
- The `hyalos-audit` `no_stand_in` tests are not extended. 7.6 in `release_switches.rs` covers A19 for the monitor.

## Discoveries

- `refused_commands` and `live_command` now copy the built monitor. Any later test that starts it for a run granting a kind must copy it beside a tool, since the tool is taken from the monitor's own directory.
- A `#[cfg(test)]` item at the top level of a counted file stops `cargo xtask lines` counting there. A test-only switch in `live.rs` must sit in a `#[cfg(test)] mod` at the end of the file.
- `EFFECTS.md`'s third paragraph changes again in Slice 8, when kind `1`'s tool is wired.
