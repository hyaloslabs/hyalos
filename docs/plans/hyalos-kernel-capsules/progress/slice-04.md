# Slice 4 — The contract's grants hold in `Host`

| | |
|---|---|
| **Status** | done |
| **Issue** | #511 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on the branch's base, `999fff2` (Slice 3 merged). Slice 3 moved most of `replay.rs` and
the monitor's test files, so most citations are some lines later; in every row the code is as cited.

| Citation | Holds |
|---|---|
| `hyalos-os/audit/src/replay.rs:99-102` `Host`'s `contract` and the spike's `spike_contract`; `:139` `pre_infer`, `:176` `pre_effect`, `:191` the `MAX_EFFECTS` check; `:94-210` `Host` | differs: `Host` at `:94`, `pre_infer` `:142`, `pre_effect` `:179`, the `MAX_EFFECTS` check `:194` |
| `hyalos-os/audit/src/replay.rs:280-285`, `:298-303` the grant check before `guest_bytes` in `infer` and `effect`; `:310-318` the `return` import calling `guest_bytes` directly | differs: `infer` at `:277`, `effect` `:299`, `return` `:318-323`, its `guest_bytes` at `:320` |
| `hyalos-os/audit/src/replay.rs:421-459` `execute_with`, `:429` `profile_for`, `:437-446` the spike's contract checks | differs: `execute_with` `:424`, `profile_for` `:432`, the spike block `:450-460` |
| `hyalos-os/audit/src/record.rs:12` `MAX_EFFECTS` | differs: `:18` |
| `hyalos-os/monitor/src/kvm.rs:328-335` `Calls`, with no result method; `:338` its impl for `Host`; `:400` op 4 reading the result with `bytes(a, b, MAX_RESULT, c)` without asking `Host` | holds |
| `hyalos-os/monitor/src/runner.rs:43` `VERSION` 1; `:53-61` the type bytes, `FAILED = 9` the last; `:64-101` `REASONS`; `:177` `Request::encode`, `:190` `Request::decode`, `:205` its `None` for an unknown kind; `:334-335` another version byte refused; `:400` an undecodable request is `KernelFault`; `:438` `Finished` checks only `MAX_RESULT`; `:429-436` `Effect`'s answer; `:470-478` `program()`, the monitor's own binary (`current_exe()`, the `task-kernel` binary in tests); `:743` `Channel`'s `Calls` impl, `:744-750` its `input` | holds |
| `hyalos-os/monitor/src/runner_tests.rs:96-123` `holder_against_with`; `:463` the round-trip test; `:514-522` its `requests` | differs: `holder_against_with` at `:91`, the test at `:458`, `requests` at `:502-510` |
| `hyalos-os/monitor/src/abi_tests.rs:103` `every_reason`, `:164` `on_both` | holds |
| `hyalos-os/monitor/src/spike_tests.rs:78` the reason count, 31 | differs: `:98` |
| `hyalos-os/monitor/src/main.rs:208-244` the WAT hostile guests | holds (`with_run` at `:210`) |

Neither stop condition on the runner trips: the machine runner is the monitor's own binary, and an
unknown request kind is refused (`runner.rs:205`, `:400`), so `Request::Result` keeps
`hyalos.runner/1`. No cited contract has drifted from `context.md`.

## Acceptance

The executor's host cannot open `/dev/kvm`, and the KVM tests must not run on it: every KVM leg
below skipped here, and a skip is not a pass. The KVM legs are proven by CI (KVM, by CI, below).
Every test is in `hyalos-os/monitor/src/grants_tests.rs` unless named otherwise. Its runs go through
`execute_with(5, …)` on both backends with a counting source, `Tally`, and demand the same outcome
and the same counts from each, so "no question (or effect) reaches the source" is a count of 0.

| ID | How it was shown |
|---|---|
| S-04.1 | S-04.1.e1, e2 |
| S-04.1.e1 | `capsules_s_04_1_e1_a_schema_the_contract_lacks_is_unknown_schema`: a contract granting only schema 5; a guest asking schema 0 (which the legacy grants allow), 4 or 6 ends `UnknownSchema` with 0 questions at the source, on both backends |
| S-04.1.e2 | `capsules_s_04_1_e2_a_schema_the_contract_grants_is_answered_and_recorded`: the guest asks schema 5; 1 question at the source and one answer recorded under schema 5 |
| S-04.2 | S-04.2.e1, e2 |
| S-04.2.e1 | `capsules_s_04_2_e1_an_effect_the_contract_lacks_is_unknown_effect`: `may_touch` `[]`; effect 0 (which the legacy grants allow) ends `UnknownEffect` with 0 effects at the source |
| S-04.2.e2 | `capsules_s_04_2_e2_an_effect_the_contract_grants_is_recorded_once`: `may_touch` `[0]`; effect 0 once is performed once and recorded as kind 0 |
| S-04.4 | S-04.4.e1 to e3 |
| S-04.4.e1 | `capsules_s_04_4_e1_a_result_the_contract_allows_is_recorded`: `returns.bytes` 16; a 16-byte result is recorded |
| S-04.4.e2 | `capsules_s_04_4_e2_one_byte_over_returns_is_result_limit_and_no_result`: a 17-byte result ends `ResultLimit` and no transcript; the order on both backends: 4,097 bytes is `TooLarge`, 17 bytes past the end of memory is `ResultLimit` (so no byte was read before the check), 16 bytes there is `BadPointer` |
| S-04.4.e3 | `capsules_s_04_4_e3_after_a_granted_effect_one_byte_over_at_return_is_result_limit`: the scenario; the effect reached the source once, the run ends `ResultLimit`, and no record is written |
| S-04.6 | S-04.6.e1, e2 |
| S-04.6.e1 | `capsules_s_04_6_e1_a_contract_record_as_written_replays_on_both_backends`: a version 5 record with one answer and one effect, written by `execute_as(5, …)`, replays on both backends |
| S-04.6.e2 | `capsules_s_04_6_e2_its_contract_edited_to_drop_effect_0_fails_unknown_effect`: its record 0 replaced by the same contract with `may_touch` `[]`, `inputs_hex` and `task` (`task_v5`) recomputed; the replay fails `UnknownEffect` on both backends |
| S-05.1 | S-05.1.e1 to e5; a contract of at most 3 data records of 8 bytes, 24 in all, and a guest that is not a module, so a run that passes the checks ends `InvalidModule` and any other refusal came before the guest loaded; 0 questions and 0 effects at the source in every row |
| S-05.1.e1 | `capsules_s_05_1_e1_n_records_within_accepts_start_the_run`: three 8-byte records reach the guest (`InvalidModule`), and with a real guest the run ends with its result |
| S-05.1.e2 | `capsules_s_05_1_e2_n_plus_one_records_is_input_limit_before_the_guest_loads`: four records, `InputLimit` |
| S-05.1.e3 | `capsules_s_05_1_e3_a_record_one_byte_over_record_bytes_is_input_limit`: one 9-byte record, `InputLimit` |
| S-05.1.e4 | `capsules_s_05_1_e4_a_code_record_over_source_cap_is_input_limit`: `code` 2, a 16,385-byte code record, `InputLimit`; at 16,384 bytes, twice `record_bytes`, it reaches the guest, so code records are bounded by `SOURCE_CAP` and not by `accepts` |
| S-05.1.e5 | `capsules_s_05_1_e5_fewer_records_than_the_contract_and_its_code_is_input_limit`: `code` 2, the contract and one code record, `InputLimit`; with both code records and no data the run reaches the guest |
| 4.1 | `capsules_4_1_every_committed_version_1_to_4_record_replays_under_the_legacy_grants`: `Grants::legacy()` is schema 0, `NOTIFY` and `MAX_RESULT`, and a new `Host` holds it; each of the 23 committed version 1 to 4 records outside the refusal fixtures (`evidence/out/*.json`, the four `two-machines*` records, the two `verify` pass fixtures; versions 1, 2, 3 and 4 all among them) ends as pinned, on both backends: 17 replay, and the six spike-era files whose answers name no model are the `cannot parse` they always were (`read_transcript` is not changed here). The 54 refusal fixtures are covered by `local_4_2_generate`, unchanged |
| 4.2 | `hyalos-os/monitor/src/runner_tests.rs::capsules_4_2_a_finished_result_over_returns_without_a_result_request_is_refused`: `runner::serve` with raw frames against a `Host` holding a contract with `returns.bytes` 16 (`holder_serving`, `holder_against_with` with the `Host` changed); `Finished` with 17 bytes and no `Result` request is `ResultLimit` with no result, 16 bytes is kept; `Result(17)` is `ResultLimit`, `Result(16)` then `Finished` is kept; `Result` after `PreInfer` is `KernelFault`, as is `Result` past `MAX_RESULT`; under the legacy grants a `MAX_RESULT`-byte result is kept |
| 4.3 | `hyalos-os/monitor/src/contract_tests.rs::capsules_4_3_data_over_accepts_bytes_is_refused_input_limit`: the digest contract with `accepts` 4, 8 and 24; four 7-byte records, `InputLimit` before the guest loads, on both backends; four 6-byte records reach the guest |

`Request::Result(17)` is the last entry of the round-trip test's `requests`
(`core_s_04_4_the_reason_table_is_closed_and_every_message_round_trips`), so its kind byte, 10, and
its decode are checked with the others'.

### Verify, as run by the executor

Run without `HYALOS_REQUIRE_KVM`, which would start KVM machines on a host that must not run them;
CI runs each line with it (below).

- Both `attest` builds (`--bins`, and `forging-notary` with `forge-ticket`): exit 0.
- The filtered run, test features, `-- capsules_s_04_ capsules_s_05_1 capsules_4_`: every binary
  `test result: ok` (the monitor's: 22 passed).
- Its `--list` count: `22` (this slice's 17 and Slice 3's 5). The "every ID listed" loop:
  `every ID listed`. `--list --ignored capsules_`: `1`.
- The spike clippy run, and the default and test-feature clippy runs: exit 0.
- The workspace run with the test features: exit 0, every binary `test result: ok`, 528 tests. With
  no features: exit 0, 382 tests.
- The workspace run with the spike-contract features: 538 passed, 1 failed, `local_4_2_generate`, on
  one case only: `s_03_2_e1_…/02` generated `answer 6: the session is later than the run's result`
  against the committed `answer 7`. That is #526, the timing-dependent fixture filed during Slice 3,
  which also failed twice in CI on Slice 3's last commit and its merge; no other case drifted, every
  committed spike record replays beside the new grants, and the spike asks and may_touch checks hold.
  The first run also failed `core_s_05_5_frame_fuzzer`, which this slice then fixed (Deviations).
- Context §4: `cargo xtask layout` `layout ok: 21 workspace crates`; `lines` exit 0,
  `hyalOS: 9881 / 12000 lines (82.3%)`; `docs` `docs ok: 194 references in 3 pages`; `review-scope`
  `hyalOS review scope: 50 rows agree with 3 lockfiles`; `review-package`
  `review package ok: 7 sections, commit under review is an ancestor of HEAD, 31 code references`;
  `hyalos-unsafe` `hyalOS: unsafe only in the 11 listed files, each use with a SAFETY comment`;
  `cargo fmt --all --check` at the root and in `hyalos-os/`: exit 0.

### KVM, by CI

CI run 46173376852 on `96ddcb2fd45185381b315df7ade86cae2ddcbe15`, the commit that holds this slice's
code: `gh run view 46173376852 --json conclusion,headSha --jq '.conclusion + " " + .headSha'` gives
`success 96ddcb2fd45185381b315df7ade86cae2ddcbe15`. Both jobs ran with `HYALOS_REQUIRE_KVM: 1`, so a KVM
leg could not skip:

- `hyalos-os` (job 141066630299): all 17 of this slice's tests ok (`grants_tests::capsules_…`, 15;
  `capsules_4_2_…`; `capsules_4_3_…`), every S-04 and S-05.1 row and 4.1 and 4.3 on both backends.
- `hyalos-os (spike contract)` (job 141066630248): the same 17 ok, and the whole spike suite, with
  `local_4_2_generate`, passed on this run.

## Deviations

- The S-04, S-05.1 and 4.1 tests are in a new file, `hyalos-os/monitor/src/grants_tests.rs`, not
  `contract_tests.rs`, which already has 776 lines; 4.3 is in `contract_tests.rs` as the slice says.
  The new file needs `mod grants_tests;` in `main.rs`.
- `on_backend` (`hyalos-os/monitor/src/main.rs`) is generic over the source, so the tests' counting
  source runs on the KVM backend through the same function `run` uses; `runner::run` already was.
- 2.3's test (`hyalos-os/monitor/src/inputs_tests.rs`, Slice 2) pinned the table's length at 31; it
  is 33 now, as the plan's Shared contract says after this slice. Its bytes 29 and 30 are unchanged.
- The frame fuzzer (`core_s_05_5_frame_fuzzer`, `runner_tests.rs`) counts decodes per request
  type in a fixed array, and requires every type to be reached; the array grows from 7 to 8 for
  `Result`, which its type bytes 0 to 11 already reach. Not in the slice's file list; found by the
  full suite.
- `hyalos-os/review/README.md`'s list of the runner channel's type bytes gains `Result`.
- The holder answers a `Result` request over `MAX_RESULT` with `KernelFault`, as it does a
  `Finished` over it: the machine refuses `TooLarge` before it asks, so only a broken runner sends
  one.

## Decisions

- The grants are a `Grants` value (`asks`, `may_touch`, `returns`) on `Host`: `Grants::legacy()` in
  `Host::new`, and `Grants::of(&contract)` set by `execute_with` for version 5 after the contract
  parses and its records pass `Contract::accepts`. `MAX_EFFECTS` stays the one effect per run for
  every version.
- `Contract::accepts(&inputs[1..])` holds the `InputLimit` rule in the contract module, beside
  `SOURCE_CAP`: at least `code` code records, each at most `SOURCE_CAP`; then the data records
  against `accepts.records`, `record_bytes` and `bytes`.

## Discoveries

- Most of `evidence/out/*.json`'s version 1 files replay with today's reader; six (`a`, `b`,
  `kvm-a`, `kvm-b`, `proc-a`, `proc-b`: the files whose answers name no model) do not parse.

- #526, `local_4_2_generate`'s timing-dependent case, fails the spike suite intermittently here
  too; it is left to its issue, since its fix regenerates the refusal fixtures, which this slice
  does not touch.

## Blocked on

Nothing.
