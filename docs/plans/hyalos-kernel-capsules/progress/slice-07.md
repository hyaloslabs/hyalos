# Slice 7 — A contract yields its SDK

| | |
|---|---|
| **Status** | done |
| **Issue** | #514 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on `c8e1c69` (Slice 5 merged; Slice 7 depends on Slices 1, 4 and 5), then rebased onto
`58faafb` (Slice 6 merged) and verified again there. Every cited contract holds. Where a line moved, the code at the new line is the code
the plan describes.

| Citation | Holds |
|---|---|
| `spikes/438/generate/generate.py:1-80` the pure generator, `:188-193` its one-argument `main` writing standard output | holds |
| `spikes/438/sdk/draft.py:8` `_FIRST_DATA`, `:40-46` the tab split, `:51-74` the four `_hyalos` calls | holds |
| `hyalos-os/audit/src/contract.rs` `Contract::parse`, `QUESTION_CEILING = 200`, the bounds design.md §2.2 gives | holds |
| `hyalos-os/tasks/corpus/` `base`, `good/`, `bad/` and Slice 3's pairing table (`keyword` → `asks`) in `monitor/src/contract_tests.rs` | holds |
| `hyalos-os/monitor/src/main.rs:138` `execute_as`, `:1002-1030` the test modules | differs: `execute_as` at `:156`, the test modules at `:1026-1064` |
| `hyalos-os/monitor/src/live_tests.rs:598` the version 2 `execute_as` call | differs: at `:587` |
| `.github/workflows/ci.yml:241-338` the `hyalos-os` job, `:290` its `cargo test` step, no Python setup step | differs: the job at `:241-342`, the step at `:291`; still no Python step, and the runner is `ubuntu-24.04`, which ships `python3` |
| `spikes/438/guests/micropython.wasm`, the committed guest | holds |

## Acceptance

The executor's host cannot open `/dev/kvm` (it is root-only), so no machine was started and every
KVM leg skipped. The KVM legs of 7.3's keyword run and S-09.3.e2 are proven by CI (KVM, by CI,
below). Every other row is a generator test, which needs no machine.

| ID | How it was shown |
|---|---|
| S-06.1 | SDK side, in `monitor/tests/generate.rs`: `capsules_s_06_1_e1_a_raw_bool_of_1_is_true_sdk`, `…_e2_a_raw_int_of_5_is_5_sdk`, `…_e3_a_raw_choice_of_1_is_b_sdk`. Each generates the SDK for a contract with `bool`, `int` 1 to 5 and `choice` `a`, `b`, `c`, runs it under `python3` with a stub `_hyalos` whose `infer` returns 1, 5 and 1, and asserts `True`, `5` and `"b"` and the raw call made (schema and question bytes). The `_host` (Slice 5) and `_attested` (Slice 6) tests are still listed |
| S-09.1 | Generator side: `capsules_s_09_1_every_good_contract_gives_the_same_sdk_twice_corpus` generates every `good/` contract twice and compares the bytes. The triage rows are Slice 8's |
| S-09.2 | `capsules_s_09_2_e1_one_choice_schema_and_effect_0_give_one_ask_and_one_notify`: the public names are exactly `ask.classify`, `notify.team`, `read_inputs`, `finish` and the module's `task`, and `notify.team(b'hello')` makes one raw `effect(0, …)`. `capsules_s_09_2_e2_one_bool_schema_and_no_effect_give_no_notify`: `ask.flag`, `read_inputs`, `finish`, `task`, and no `notify` |
| S-09.3 | e1: `capsules_s_09_3_e1_no_build_step_runs_or_embeds_the_generator_or_an_sdk` walks every `.rs` under `monitor/` and `audit/` for an `include_str!` or `include_bytes!` of a `.py` file (none), and every `build.rs` under `hyalos-os/` (three) for `generate.py` or `hyalos-os/generate/` (none). e2: `generate_tests::capsules_s_09_3_e2_a_hand_written_sdk_asking_an_ungranted_schema_is_refused` runs `monitor/tests/fixtures/hand_written_sdk.py`, which asks schema 7 through the raw import, under MicroPython with `execute_as(5, …)` and `code` 2, and ends `Err(UnknownSchema)`. Process leg: passed here. KVM leg: CI |
| S-09.4 | Generator side: `capsules_s_09_4_every_non_canonical_contract_is_refused_and_nothing_written_corpus`: every `bad/` contract exits 1 and no output file exists. S-09.4.e1 on the triage contract is Slice 8's |
| S-09.5 | Generator side: `--check` is added; 7.4 tests it. Both S-09.5 examples run on the committed triage SDK and are Slice 8's |
| 7.1 | `capsules_7_1_the_generator_and_contract_parse_agree_on_the_corpus`: every `good/` file is accepted by both `Contract::parse` and the generator, every `bad/` file refused by both with exit 1, each `bad/` file's good twin (Slice 3's pairing) accepted by both, the base accepted; the one `QUESTION_CEILING = <digits>` line in `generate.py` equals `hyalos_audit::QUESTION_CEILING`; a usage error exits 2 |
| 7.2 | `capsules_7_2_a_record_that_is_not_utf8_is_skipped_before_any_question`: records `457\tfix a crash`, `ff fe`, `ed a0 80` (a surrogate) and `café`; `read_inputs()` gives the first and last as `str`, and every raw read, past the last record too, comes before the one `infer` |
| 7.3 | `generate_tests::capsules_7_3_a_keyword_schema_runs_as_class_under_micropython`: `good/keyword-class` with `code` 2, the SDK `generate.py` writes (holding `def class_`), and a two-line script calling `task.ask.class_` and `task.finish`, under MicroPython with `execute_as(5, …)` and the stand-in model: `Ok`, result `bug`, one answer. Process leg: passed here. KVM leg: CI. `capsules_7_3_a_class_and_class_underscore_pair_gives_two_underscores_and_one` (`tests/generate.rs`): `good/keyword-collision` gives `class__` for schema 0 and `class_` for schema 1, each asking its own schema |
| 7.4 | `capsules_7_4_check_passes_the_sdk_its_contract_generates` (exit 0) and `capsules_7_4_check_refuses_the_sdk_with_one_byte_changed` (exit 1); each asserts `--check` wrote no file and left the SDK's bytes alone |

### Verify, as run by the executor

Run without `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK`, since KVM machines must not start on
this host; CI runs each line with them (below).

- The three `attest` builds (`--bins`, `forging-notary` with `forge-ticket`, `free-text-ask` with
  `free-text`): exit 0.
- The filtered run, `capsules_s_09_ capsules_7_ capsules_s_06_1_`: every binary `test result: ok`,
  21 passed (this slice's 12, the three `_sdk` rows, and Slice 5's `_host` and Slice 6's
  `_attested` rows, three each). S-09.3.e2 ended `UnknownSchema` and 7.3's
  keyword run `Ok` with result `bug`, on the process backend. Its `--list capsules_s_09_
  capsules_7_` count: `12` (at least 12). The "every ID listed" loop: `every ID listed`.
  `--list --ignored capsules_`: `1`. `--list capsules_s_06_1` `_sdk`: `3`, and each of e1 to e3
  listed. `--list capsules_7_3`: `2`; `--list capsules_7_4`: `2`.
- Without `python3`: `--no-run` exit 0; the scratch `PATH` directory holds `cargo rustc ` and `0`
  `python3`; the run exits `101`; `python3 is required` `13` times; generator tests that passed: `0`.
- `git ls-files hyalos-os/generate | grep -c Cargo.toml`: `0`. `grep -rn generate` in the monitor's
  and the audit's `Cargo.toml`: no output.
- The workspace runs, each exit 0 with every binary `test result: ok`: the spike-contract features,
  606 tests; the test features, 576; no features, 430.
- clippy, default, test features, spike features, `forging-notary`'s and `free-text-ask`'s: exit 0.
- Context §4: `cargo xtask layout` `layout ok: 21 workspace crates`; `lines` exit 0,
  `hyalOS: 10463 / 12000 lines (87.2%)`, as at the base; `docs` `docs ok: 194 references in 3 pages`; `review-scope`
  `hyalOS review scope: 50 rows agree with 3 lockfiles`; `review-package`
  `review package ok: 7 sections, commit under review is an ancestor of HEAD, 31 code references`;
  `hyalos-unsafe` `hyalOS: unsafe only in the 11 listed files, each use with a SAFETY comment`;
  `cargo fmt --all --check` at the root and in `hyalos-os/`: exit 0.

### KVM, by CI

CI run 46188061734 on `cf4e463978a4a46a541e3622d95e54a9120dfecb`, the commit that holds this slice's
code: `gh run view 46188061734 --json conclusion,headSha --jq '.conclusion + " " + .headSha'` gives
`success cf4e463978a4a46a541e3622d95e54a9120dfecb`. Both jobs ran with `HYALOS_REQUIRE_KVM: 1`, so a KVM
leg could not skip, and with the runner's `python3`, so no generator test panicked:

- `hyalos-os` (job 141112388402): all 12 `capsules_s_09_` and `capsules_7_` tests ok and the three
  `_sdk` rows, among them `generate_tests::capsules_7_3_a_keyword_schema_runs_as_class_under_micropython`
  and `generate_tests::capsules_s_09_3_e2_…` on both backends; no `FAILED` line and no
  `python3 is required` line.
- `hyalos-os (spike contract)` (job 141112388385): the same 15 ok, and every committed spike record
  still replays.

## Deviations

- The two version 5 MicroPython runs parse the written transcript with `serde_json` rather than
  `read_transcript`, since reading a version 5 record needs a `test-trust` build and the default
  build runs them too.
- S-09.3.e2's hand-written SDK and 7.3's keyword run share the corpus contract `good/keyword-class`
  with `code` changed to 2; the plan names no contract for S-09.3.e2.
- `generate.py` writes the SDK's choice names as a tuple literal and maps an `int` or `bool` raw
  value directly; the monitor has already checked each value against its schema before the guest
  sees it (Slice 5), so the SDK holds no fallback, unlike the spike's `"other"`.

## Decisions

- `generate.py` parses the contract with its own cursor, mirroring `Contract::parse` field by field
  and bound by bound (strict decimal, no `-0`, the string alphabets, the default-instruction
  refusal), not with `json`, so no second byte form of a grant is accepted. The corpus holds the two
  in agreement (7.1).
- The SDK's UTF-8 check is written out in the SDK, so the skip does not depend on how strictly the
  guest's MicroPython build decodes. It was compared with CPython's decoder on 20,000 random byte
  strings.
- A name gets `_` appended only if it is a keyword; then `_` again while the name is a keyword or
  another schema's own name.

## Discoveries

None.

## Blocked on

Nothing.
