# Slice 8 — The triage task runs under its contract

| | |
|---|---|
| **Status** | blocked |
| **Issue** | #515 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on `cf4e463` (Slice 7's branch; Slice 8 depends on Slices 1, 5 and 7), then moved onto
`930caf1` (Slice 7 merged), whose tree differs from `cf4e463` only in `progress/slice-07.md`.
Every cited contract holds. Where a line moved, the code at the new line is the code the plan
describes.

| Citation | Holds |
|---|---|
| `hyalos-os/attest/src/lib.rs:25` `MAX_QUESTION`, the host's bound on one question | differs: the audit's `MAX_QUESTION = 4 * 1024` is at `hyalos-os/audit/src/record.rs:15` (the attest crate's own copy at `attest/src/lib.rs:45`), and `pre_infer` returns it at `replay.rs:222` |
| `hyalos-os/audit/src/record.rs:9`, `replay.rs:152`, the version 5 grants `pre_infer` checks | holds |
| `hyalos-os/audit/src/replay.rs:429` `profile_for` in `execute_with` before any backend runs | differs: `execute_with` at `:524`, its `profile_for` call at `:532`; `profile_for` itself at `record.rs:325`, refusing a `hyalos.spike/` name at version 5 in every build |
| `hyalos-os/guest/src/lib.rs:30` `TITLE_MAX = 4096`, `:127-145` the version 5 record 0 check | differs: `TITLE_MAX` at `:40`, the check at `:131-145` |
| `hyalos-os/monitor/src/main.rs:39-60` `Mode`, `:104-124` the stub model, `:1002-1030` the test modules | differs: `Mode` at `:41-54`, `stub_model` at `:125`, the test modules at `:1041-1084` |
| `hyalos-os/profile/src/lib.rs:61-65` `PROFILE_2`, 200,000,000 fuel and 4 MiB | holds |
| `spikes/438/micropython/port/main.c:31` `RECORD_CAP 16384` | holds |
| `spikes/438/scripts/triage.py:8` `TITLE_MAX = 4096`, `:22` the code-point slice | holds |
| `spikes/438/evidence/expected.tsv:2` the `micropython-triage-0` row, seed 0, `result ok 40 effects 1` | holds |
| `.github/workflows/ci.yml:289-290` the `hyalos-os` job's `Test the workspace` step | differs: at `:293-294`, the same command |

## Acceptance

The executor's host cannot open `/dev/kvm` (it is root-only), so no machine was started here and
every KVM leg skipped. At the developer's instruction ("run the KVM steps on bot1") the KVM legs
were run on bot1, the developer's KVM host, in the pinned toolchain container, and the PR's CI
`hyalos-os` job runs them all with `HYALOS_REQUIRE_KVM=1` (KVM, by CI, below).

| ID | How it was shown |
|---|---|
| S-03.1 | e1: `contract_evidence_tests::capsules_s_03_1_e1_the_triage_task_runs_under_profile_2_with_whole_records` runs the committed contract, SDK, multi-line script and `seed-0.tsv` on each backend; the record names `hyalos.profile/2` and its `inputs_hex` is each framed input whole, 3 + 40 records. e2: `capsules_s_03_1_e2_a_default_build_knows_no_spike_profile` in `hyalos-os/audit/tests/no_spike_profile.rs`, built only without `test-trust` and `spike-contract`: `profile_for` refuses `hyalos.spike/1` at versions 4 and 5 as `unknown profile hyalos.spike/1`, and `execute_with(5, Some("hyalos.spike/1"), …)` ends `ReplayDiverged` with its `run` closure never called and no question asked, so no backend started |
| S-03.4 | e1: `capsules_s_03_4_e1_the_same_inputs_and_seed_give_one_record`, two runs at seed 0, byte-identical (on each backend). e2: `capsules_s_03_4_e2_another_seed_changes_only_the_answers_and_what_follows`: seeds 0 and 7 give other labels, and with the labels, the notification body, the result and the fuel blanked the two records are byte-identical |
| S-05.2 | e1: `capsules_s_05_2_e1_the_largest_accepted_input_ends_with_its_notification`: `largest.tsv` is exactly `records` records of exactly `record_bytes`, `bytes` in all, each the searched form; the run ends `result ok 200 effects 1` on each backend and writes the committed `largest.record`. e2: `capsules_s_05_2_e2_the_cut_heap_case_ends_with_its_notification`, `hostile-heap-cut.tsv`, `result ok 200 effects 1`, never `MemoryError`. e3: `capsules_s_05_2_e3_each_forced_choice_ends_with_its_notification`, `Mode::Forced(vec![c; 200])` for `bug`, `feature`, `security`, `other` over `seed-0.tsv`, each `result ok 40 effects 1` with every answer `c`. e4: `capsules_s_05_2_e4_a_record_that_is_not_utf8_is_skipped`: `non-utf8.tsv` gives one question and `result ok 1 effects 1`, and the notification and result equal those of the input without its second record |
| S-05.3 | 8.3's test holds the contract's limits equal to ADR 0139's table; the ADR gives for each limit its derivation, the KVM record's hash and its command, with every search step's command and output below the table; the dry run below |
| S-09.1 | Triage side: `capsules_s_09_1_e1_the_triage_contract_gives_the_same_sdk_twice_triage` generates the SDK twice from the committed contract, the same bytes, equal to the committed `sdk.py` |
| S-09.4 | Triage side: `capsules_s_09_4_e1_the_triage_contract_with_its_fields_reordered_is_refused_triage`: `may_touch` moved after `questions`, the same JSON value, is refused by `Contract::parse` and by the generator with exit 1 and no file written |
| S-09.5 | `capsules_s_09_5_e1_check_passes_the_committed_triage_sdk` (exit 0) and `capsules_s_09_5_e2_check_refuses_the_triage_sdk_with_one_choice_name_remapped` (`security` remapped to `bug` in a copy, exit 1) |
| 8.1 | `capsules_8_1_the_triage_record_replays_on_both_backends`: `seed-0.record`, run again on each backend, is the committed bytes and replays on each |
| 8.2 | contract-evidence harness: 470 s (run 46200573578), the `hyalos-os` job's `Test the workspace` step on `df62f3f`, 23:15:40 to 23:23:30, which runs the harness with the rest of the workspace |
| 8.3 | `contract_tests::capsules_8_3_the_triage_contract_matches_adr_0139`, `include_str!` of the contract and ADR 0139 |

The committed version 5 records, from `cargo test --release --locked --manifest-path
hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches --
--ignored --exact contract_evidence_tests::capsules_8_make_v5_records` (all but `largest.record`),
and `hyalos-os/tasks/triage/measure-accepts.sh declared 720` (`largest.record`):

| Record | SHA-256 |
|---|---|
| `seed-0.record` | `f4785a08c19b40bc18674f8d1b3d157458d4c8b416593a0b9a63340ba580d824` |
| `largest.record` | `bab5dca5219e984704a154ae97fb93250d7210f487e709da9ff913b10e94adcf` |
| `heap-cut.record` | `53ddb2eb393c7823c328ba91f2a54db88cd7a623ee9a46ece5a7fc917ff0b29a` |
| `choice-bug.record` | `186a9eee0def9de4cd6c9975b724a3b6cfa518b79140660e8d9dbbcbcf04d238` |
| `choice-feature.record` | `1284b85ee52c2245a302822b674b3b4b6307e4effcb188aa52a5441c68d99928` |
| `choice-security.record` | `ead4a147194cd3ce9bc1707ae401bce401d57ff7a1536f035ef58d1542df3f7b` |
| `choice-other.record` | `c864304b94d33b3782d1ebd53177541a32de45e8855fe78c94459067aa77ffea` |
| `non-utf8.record` | `6da60636027bce5ec2baa13047bc500d643497796ec8f7618d2c000834615291` |

The inputs: `seed-0.tsv` is `cp hyalos-os/evidence/fixtures/issues.tsv`; `hostile-heap-cut.tsv` is
`LC_ALL=C cut -b 1-720 spikes/438/evidence/data/hostile-heap.tsv`, 200 lines of 720 bytes;
`largest.tsv` is `<out>.tsv` of `hyalos-os/tasks/triage/measure-accepts.sh input 200 720 <scratch>/largest`;
`non-utf8.tsv` is written by hand, `1\tThe build fails on a clean checkout\n2\t\xff\xfe\n`.

### Dry run (S-05.3.e1)

`hyalos-os/tasks/triage/measure-accepts.sh search`, on the process backend here: R_max 960 (960 ok
at fuel 199,715,780; 961 `OutOfFuel`), so `record_bytes` 720 and `bytes` 144,000; every step's
command and output is in ADR 0139. `measure-accepts.sh declared 720`, run on bot1: the process leg
and the KVM leg (`HYALOS_REQUIRE_KVM=1`) each `outcome 720 ok`, `result ok 200 effects 1`, fuel
171,504,697, and the two records `cmp` equal, `kvm same record: bab5dca5…adcf`. The process leg
gives the same record here.

### Verify, as run by the executor

Run without `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK`, since KVM machines must not start on
this host; CI runs each line with them (below), and the harness's KVM legs also ran on bot1.

- The two `attest` builds (`--bins`, `forging-notary` with `forge-ticket`): exit 0.
- The filtered run, `capsules_s_03_1 capsules_s_03_4 capsules_s_05_2 capsules_s_09_ capsules_8_`:
  every binary `test result: ok`, 19 passed. Its `--list` count: `20` (at least 20). The "every ID
  listed" loop: `every ID listed`. `--list --ignored capsules_`: `3`.
  `--list --ignored capsules_8_make_v5_records`: `1`.
- Without `python3`: `--no-run` exit 0; the scratch `PATH` directory holds `cargo rustc `; the run
  exits `101`; `python3 is required` `6` times; tests that passed without it: `0`.
- `-p hyalos-audit --test no_spike_profile`, default build: `test result: ok. 1 passed`; its
  `--list capsules_s_03_1_e2`: `1`. 8.3's `--exact` run: `1`.
- clippy, default, test features, spike features and `forging-notary`'s: exit 0.
- The workspace runs, each exit 0 with every binary `test result: ok`: the spike-contract features,
  619 tests; the test features, 589; no features, 436.
- `generate.py --check` of the triage contract and SDK: exit 0.
- ADR 0139: header `1`; `R_max` lines `1`; rows `bytes questions record_bytes records `;
  `margin-ok`; hash `bab5dca5…adcf = bab5dca5…adcf`; `edge shown at 960`; no duplicate rows; `200`
  rows `2`; README row `1`. Its Status line is Proposed until the developer's last commit.
- `cmp` of `seed-0.tsv` and `issues.tsv`: `same`.
- Context §4: `cargo xtask layout` `layout ok: 21 workspace crates`; `lines` exit 0,
  `hyalOS: 10475 / 12000 lines (87.3%)`; `docs` `docs ok: 194 references in 3 pages`;
  `review-scope` `hyalOS review scope: 50 rows agree with 3 lockfiles`; `review-package`
  `review package ok: 7 sections, commit under review is an ancestor of HEAD, 31 code references`;
  `hyalos-unsafe` `hyalOS: unsafe only in the 11 listed files, each use with a SAFETY comment`;
  `cargo fmt --all --check` at the root and in `hyalos-os/`: exit 0.

### KVM, by CI

Run 46200573578 on `df62f3f`, conclusion `success`. Both `hyalos-os` jobs, 141151638949 (`Test the
workspace`) and 141151638858 (`Test the workspace with the spike contract`), ran with
`HYALOS_REQUIRE_KVM: 1`, and each log shows this slice's 13 tests `ok`, the 8 harness tests, 8.3 and
the 4 triage generator tests, and no `skipped:` line. With `HYALOS_REQUIRE_KVM` set, a harness test
that could not reach KVM panics, so every committed record under `hyalos-os/evidence/contract/` ran
again and replayed on both backends.

contract-evidence harness: 470 s (run 46200573578)

## Deviations

- `hyalos-os/generate/generate.py` (Slice 7's file) changed: the generated `_utf8` shows a record
  with no byte of 0x80 or more valid with two built-in integer operations before its strict walk.
  Without it the byte-by-byte walk in Python cost every record about 60,000 fuel per byte, and the
  triage task ended `OutOfFuel` at every searched size. The walk is unchanged, and the check agrees
  with CPython's decoder on 60,000 random byte strings. The guest's MicroPython has no `max`, and
  its `decode` checks nothing, so no cheaper built-in exists. Slice 7's generator tests still pass.
- `Mode::Forced` is gated `cfg(all(test, feature = "test-trust"))`, not `cfg(test)`, and
  `contract_evidence_tests.rs` opens with `#![cfg(feature = "test-trust")]` under its
  `#[cfg(test)]` module line: the harness runs version 5 records, which only a `test-trust` build
  reads, and a default test build would see the variant as dead code. The gate is inside the file
  because `cargo xtask lines` stops counting at the first `#[cfg(test)]` and refuses any other
  attribute on a module line below it.
- `measure-accepts.sh declared` builds the `task-kernel` binary before its legs: the KVM leg's
  machine runner is that binary beside the test, which `cargo test` alone does not build. Before
  this, every KVM test on bot1 ended `KernelFault` in a checkout where that binary had not been built. The developer allowed one
  rerun with Docker's seccomp profile off, which still faulted, so seccomp was not the cause.
- The KVM leg of the run at the declared limits ran on bot1 by the executor, at the developer's
  instruction, not by the developer.

## Decisions

- Non-ASCII titles: a record holding a byte of 0x80 or more is walked in Python at about 60,000
  fuel per byte, so a few long non-ASCII titles can end a run `OutOfFuel`, a refusal. The
  developer chose to accept this and track a guest with MicroPython's native UTF-8 check in #532;
  ADR 0139 states it. The limits are measured on ASCII records, as the plan defines the largest
  input.

## Discoveries

- Fuel binds, not the heap: every size above R_max ends `OutOfFuel`. In the committed guest each
  Python bytecode costs about 20,000 fuel, and the 200 questions cost about 100M of the 200M
  whatever their size.
- The fuel a run uses moves with small changes to the SDK's bytes: a rewrite of the non-ASCII walk's
  inner loop, never reached by an ASCII record, moved R_max from 960 to 879. It was reverted. A
  change to the generator, the SDK or the script needs the search run again (ADR 0139).

## Blocked on

The developer's acceptance of ADR 0139: they set its Status and README row to Accepted and this
file's Status to `done` in this pull request's last commit (ADR-032, ADR-035). No KVM leg is
pending.
