# Slice 11 — Pin `hyalos.abi/2` and move new runs to version 5

| | |
|---|---|
| **Status** | done |
| **Issue** | #518 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-29 |

## Preflight

Checked on `5c62e4e` (Slice 10 merged, ADR 0140 Accepted with `QUESTION_CEILING = 200` and
`CALL_SECONDS = 2.96`). Every cited contract holds. Where a line moved, the code at the new line is
the code the plan describes.

| Citation | Holds |
|---|---|
| `docs/adr/0140-the-question-limit-ceiling.md` Accepted, `QUESTION_CEILING = 200`, `CALL_SECONDS = 2.96` | holds (`:3`, `:87`, `:89`) |
| `hyalos-os/audit/src/contract.rs` `QUESTION_CEILING` | holds: 200, at `:15` |
| `hyalos-os/audit/src/record.rs` `CURRENT_VERSION` | holds: 4, at `:23` |
| `hyalos-os/monitor/src/main.rs:784` today's inline deadline | differs: at `:852` |
| `hyalos-os/kernel-image/src/main.rs:31` `ABI` | holds |
| `hyalos-os/ABI.md` the abi/2 draft line | holds: at `:75` |
| `hyalos-os/monitor/src/abi_tests.rs:22-35`, `:51-53` `section` and `digest` | differs: `:27`, `:52` |
| `abi_tests.rs:393-410` `core_s_01_2_e1_the_unchanged_interface_passes` | differs: at `:414` |
| `hyalos-os/attest/src/lib.rs:17` `DEADLINE`, 30 s | differs: at `:39` |
| `hyalos-os/monitor/src/live.rs:22` `TOOL_LIMIT`, 35 s | differs: at `:23` |
| `hyalos-os/audit/src/answers.rs:204-211` the stand-in-trust refusal | differs: at `:237` |
| `hyalos-os/audit/src/audit.rs:116-132` the operator key, the log audit, then `witnessed` | differs: `:117-136` |
| `hyalos-os/audit/src/chain.rs:127-138` `LogSource::public_at` | holds (`:138`) |
| `hyalos-os/verify/src/main.rs:136`, `verify/tests/cli.rs:608`, `verify/tests/release.rs:43` `records 1-4` | differs: `cli.rs:785`; the others hold |
| `.github/workflows/ci.yml:304` the fuzz step; `main.rs:910-917` `fuzz` | differs: `:316-319`; `:979` |
| `hyalos-os/guest/src/lib.rs:26` `MAX_RECORDS` | differs: at `:28` (C is 200, so it is not changed) |

No stop condition holds: ADR 0140 is Accepted; every `hyalos.abi/2` rule is implemented, so the
section needs no edit after its pin; 1.4 × `CALL_SECONDS` is 4.144 s, below the attest tool's 30 s
`DEADLINE` and the monitor's 35 s `TOOL_LIMIT`; the abi/1 digest is unchanged; C is 200, so nothing
in the triage or digest task is re-pinned and Slice 8's declared-limit re-run is not needed;
`cargo xtask lines` gives hyalOS 10,745 of 12,000.

## Acceptance

Run locally on a host with no `/dev/kvm` (WSL2): every test that needs KVM printed `skipped:
/dev/kvm is not usable on this host`, and no other skip was taken. CI's `hyalos-os` job runs them
with `HYALOS_REQUIRE_KVM=1` (see **KVM, by CI**).

| ID | How it was shown |
|---|---|
| S-02.4.e1 | `capsules_s_02_4_e1_both_interface_sections_hold_their_pinned_digests`: both rows of `PINNED` equal `digest(&section(&abi_md(), name))`; abi/2 is `804f8cb26d759120c8060383a2eb2af0c84a790d96f15af48fde1df3076f4f41`, taken once after the draft line was removed; abi/1 is unchanged, `c252b9e8…41fa49`; no draft line is left (`grep -c` gives 0) |
| S-02.7.e2 | `release_switches.rs`'s `capsules_s_02_7_e2_a_default_build_reads_a_version_5_record` passes in the default build and with the features: both columns read `audit/tests/v5/digest.record` as version 5 naming `hyalos.abi/2` |
| S-03.2.e2 | `capsules_s_03_2_e2_task_prints_the_guest_hash_beside_the_v5_identity` runs bare `task`, against the same pinned literal |
| S-08.2.e1 | `capsules_s_08_2_e1_the_constants_equal_adr_0140` reads ADR 0140 with `include_str!`; both Verify greps print `same` |
| S-08.2.e2 | ADR 0140's Status line is `Accepted` (the Verify grep and the S-08.2.e1 test both check it), and both constants equal its lines |
| S-08.3.e1 | `capsules_s_08_3_e1_the_deadline_covers_the_ceiling_at_the_call_time_unit`: `deadline_with(1, 200, 7.42)` = 2,226; `live_deadline(1, 200)` = 888 = `max(600, 95, ceil(200 × 2.96 × 1.5))`, at least 200 × 2.96 |
| S-08.3.e1, wiring | `capsules_s_08_3_e1_live_limit_reads_the_contract_unit`: the triage contract (questions 200, code 2) with 3 data records gives 2,226 s at 7.42 s, not `deadline_with(6, 1, 7.42)` = 600. `main.rs` has no `inputs.len() as u64 * 35 + 60` (grep gives 0) and calls `live_limit(` once |
| S-08.3.e2 | Unit, `capsules_s_08_3_e2_two_hundred_slow_calls_end_before_the_deadline_unit`: 888 s, hand-computed, and 200 × 1.4 × 2.96 = 828.8 s is below it. Integration, `capsules_s_08_3_e2_five_slow_calls_end_before_the_deadline_integration`: in process with the golden stand-in at `--delay 4144`, a contract of one `choice` schema, `questions` 5 and five data records asked 5 questions and ended with its result in 24.16 s, against `live_deadline(5, 5)` = 600 s, which equals `live_limit` of its inputs |
| S-08.3.e3 | `capsules_s_08_3_e3_one_question_over_40_records_keeps_todays_deadline`: `live_deadline(40, 1)` = 1,460 |
| S-10.3.e2, e3 | `no_stand_in_v5.rs`'s two tests, in a release build: `read_transcript` reads the golden `triage.record` and `witnessed`, with no chain, refuses it `FailureKind::Refused` (exit 1) with `answer 0: the attestation does not verify`, reading files only |
| 11.1 | `capsules_11_1_the_fixed_ceiling_is_accepted_and_one_more_is_bad_contract`: 200 parses and runs, 201 is `BadContract` |
| 11.2 | `capsules_11_2_every_committed_v5_record_and_report_still_passes`: the two `audit/tests/v5` records, the eight `evidence/contract` records and the two golden records read as version 5 and replay; the test-trust `hyalos-verify` gives each golden `.report` byte for byte. C is 200, so nothing was re-pinned |
| 11.3 | `core_s_01_2_e1_the_unchanged_interface_passes` now checks `const ABI: &str = "hyalos.abi/1";` and `const ABI_2: &str = "hyalos.abi/2";` in the kernel image's source, each pinned |
| 11.4 | Every version 4 caller names version 4: `execute_v4` in the abi, ring, cpuid, probe, profile, runner, spike and typed tests, `declared_run_as(4, …)` in the live tests, `4` in the forgery worlds, `task_v4` for the notary's version 4 authorisation. `python_s_01_4_e2` and every version 1 to 4 pin and record pass, and the spike-contract workspace run passes |
| 11.5 | `capsules_11_5_the_digest_guest_holds_the_committed_digest_contract`: the contract's bytes occur once in `digest-v5.wasm` |
| 11.6 | `capsules_11_6_the_contracts_match_adr_0139`: triage (200, 720, 144,000, 200), digest (200, 16,384, 3,276,800, 200) |
| 11.7 | The developer removed the measurement's copies on `bot1`; the step D line is under **Blocked on** |

The Verify lines that need no KVM, run here:

```
capsules_ tests listed:                163   (at least 157)
this slice's 11 (s_02_4_e1, s_08_, 11_): 11
every ID listed
ignored capsules_ generators:          4
core_s_01_2_e1 + python_s_01_4_e2:     2
capsules_s_03_2_e2:                    1
release_switches capsules_s_02_7:      1
no_stand_in_v5 capsules_s_10_3:        2
skips other than "needs KVM":          0
ADR 0140:                              3:**Status:** Accepted
(draft: not implemented) in ABI.md:    0
CURRENT_VERSION:                       19:pub const CURRENT_VERSION: u32 = 5;
QUESTION_CEILING, CALL_SECONDS:        same, same
inline deadline / live_limit(:         0 / 1
guest/digest.wasm:                     unchanged
records 1-5:                           1, 1, 1
'version 5' in CHANGES.md:             6
seed-0.tsv against issues.tsv:         same
C is 200: digest-v5.wasm unchanged
```

`cargo test --release --workspace` with the test-trust features: 27 binaries, `test result: ok`.
The same with the spike-contract features: 27 binaries, ok. `release_switches` (default build), and
`no_stand_in`, `no_stand_in_v5` and `no_spike_profile`: ok. Clippy with `-D warnings` passes in the
default, test-trust and spike builds, and on the kernel image (with and without `selftest`) and the
`digest-v5` guest. `cargo fmt --check` passes for the workspace, the kernel image and the guest;
`cargo xtask lines`, `layout`, `docs`, `hyalos-unsafe`, `review-scope` and `review-package` pass.

## KVM, by CI

The KVM legs of S-02.4.e1's suite, 11.1, 11.2, 11.3, S-03.2.e2 and every earlier slice's
`capsules_` tests run in CI's `hyalos-os` job with `HYALOS_REQUIRE_KVM=1`. This host cannot run
them (it has no `/dev/kvm`).

## Deviations

- `ABI.md`: the pin removed the draft line and the draft paragraph under it, which said the section
  was not yet implemented. Leaving the paragraph would have pinned a false sentence into the
  section. The abi/2 digest is of the section with both gone.
- `monitor/tests/audit_cli.rs`'s `local_2_1_task_prints_the_version_4_identity` is renamed
  `local_2_1_task_prints_the_version_5_identity`. Bare `task` now gives the version 5 identity, so
  the test frames the contract and the issue lines itself under `hyalos.task/5` and runs
  `digest-v5.wasm`. The old name stays in the `hyalos-kernel-verifier` pack's Slice 2 progress file,
  which is not edited.
- S-02.6.e1 and e2 (`inputs_tests.rs`) list only the commands that still run version 4, `bench` and
  `fuzz`, with `attacks` under `test-switches`. `run`, `live` and `task` now run version 5, which
  takes any record bytes. S-02.6.e2 shows that the version 4 reader gives back the line records and
  a version 4 run of them writes the same transcript, and it runs `bench` on the framed file.
- The default commands that ran `digest.wasm` over `issues.tsv` in tests now run `digest-v5.wasm`
  over the digest contract and the issue lines: `live_command` and `record_s_02_3_e1` in
  `live_tests.rs`, the live runner test in `runner_tests.rs`, `confine_tests.rs`'s
  `refused_commands` (a KVM test, found by CI), and `release_switches.rs`'s `issues()` and `run`.
- 11.7: Slice 10 measured the one-process path only (its progress file, Deviations), so no
  two-machine step D line can exist, and 11.7's grep can give 1, not 2.

## Decisions

- `bench`, `fuzz`, `attacks`, the hostile kernels, the probes and the tamper base stay at version 4,
  through `execute_v4`. An attack guest given no contract would be `BadContract` before it loads at
  version 5, so those commands would test nothing. A spike run stays version 4 too.
- `live_limit_with` gives a run whose record 0 is not a contract today's limit, as the plan's
  wiring row says. `live` always parses the contract, so such a run is refused `BadContract`
  before its limit matters.

## Discoveries

- `hyalos-os/audit/src/chain.rs` held the newest link version a build reads at 4 without
  `test-trust`, so a release `hyalos-verify` would have refused every version 5 run's chain (`link
  0: its version is not known`) after the pin. It is now `CURRENT_VERSION`, since a run's links
  carry its record's version. No release-build test reaches that check on a committed chain: the log
  reply check runs first, and a release build trusts only the real log's key.

## Blocked on

Slice 10's setup step D (11.7; ADR-041, ADR-042). The developer removes the measurement's copies on
`bot1` and writes the one-process line into this file, by path only. The executor never writes the
line or deletes anything. The slice stays `blocked` until the line is here.

The developer removed the files on `bot1` on 2026-11-29 and asked the executor to record the line in
their place; the executor deleted nothing and read none of the files.

Step D, one process: removed /home/chad/.local/state/hyalos-measure/home-2-OTOT/.config/hyalos-spike/anthropic.key, /home/chad/.local/state/hyalos-measure/home-2-OTOT/.config/hyalos-spike/operator-transport.key, /home/chad/.local/state/hyalos-measure/notary-state, /home/chad/.local/state/hyalos-measure/home-1-8qit
