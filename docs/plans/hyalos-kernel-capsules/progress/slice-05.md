# Slice 5 — Questions are typed and counted in `Host`

| | |
|---|---|
| **Status** | done |
| **Issue** | #512 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on the branch's base, `2d88860` (Slice 4 and the #526 fix merged). Slices 3 and 4 moved
`replay.rs`, so most of its citations are some lines later; in every row the code is as cited.

| Citation | Holds |
|---|---|
| `hyalos-os/audit/src/replay.rs:45-67` `ReplaySource::answer`, its label check `(0..LABELS)` | holds (the check at `:55`) |
| `hyalos-os/audit/src/replay.rs:97` `Host.answers`; `:139-174` `pre_infer`; `:280-285` its check before the question's bytes | differs: `Host.answers` at `:129`, `pre_infer` at `:178`, the `infer` import at `:324`, the check still before `guest_bytes` |
| `hyalos-os/audit/src/replay.rs:447` `execute_with`'s `run(…)?`; `:462-493` and `:478-484` `replay_with` | differs: `run(…)?` at `:521`, `replay_with` at `:537`, its comparison at `:561` |
| `hyalos-os/monitor/src/main.rs:50-78` `Mode`'s `Source`; `:102-125` `stub_model`, `:117-120` its digest, `:120` the seed-flip gate | differs: the impl at `:52`, `stub_model` at `:106`, the gate at `:122` |
| The six `Source` implementors: `main.rs:50` `Mode`, `replay.rs:83` `ReplaySource`, `runner_tests.rs:71` `Counting`, `confine_tests.rs:202` `Counting` and `:442` `Peek`, `spike_tests.rs:113` `Seen` | differs: at `:52`, `:84`, `:66`, `:203`, `:437` and `:149`. Slice 4 added a seventh, `grants_tests.rs:59` `Tally`; each is given the type |
| `hyalos-os/monitor/src/abi_tests.rs:103` `every_reason`; `spike_tests.rs:78` the reason count, 33 | differs: the count is at `:98` |

No cited contract has drifted from `context.md`.

## Acceptance

The executor's host cannot open `/dev/kvm`, and the KVM tests must not run on it: every KVM leg
below skipped here, and a skip is not a pass. The KVM legs are proven by CI (KVM, by CI, below).
Every test is in `hyalos-os/monitor/src/typed_tests.rs`. Its runs go through `execute_with(5, …)`
on both backends with `Answering`, a source that counts its questions and answers each with a given
value (or as the stand-in model), and demand the same outcome and count from each.

| ID | How it was shown |
|---|---|
| S-06.1 | `Host` side: S-06.1.e1 to e3, each a guest that stores the raw `infer` call's `i32` and returns it as its result |
| S-06.1.e1 | `capsules_s_06_1_e1_a_bool_answered_yes_gives_the_guest_1_host`: a `bool` schema answered 1 gives the guest 1 and records label 1; answered 0, 0; answered 2 or -1, the run ends `ModelRefused` and nothing reaches the guest |
| S-06.1.e2 | `capsules_s_06_1_e2_an_int_from_1_to_5_answered_5_gives_the_guest_5_host`: answered 5, the guest gets 5; 1 gives 1; 0 and 6 are `ModelRefused` |
| S-06.1.e3 | `capsules_s_06_1_e3_a_choice_of_a_b_c_answered_b_gives_the_guest_its_index_1_host`: `b`, index 1, gives the guest 1; 3 and -1 are `ModelRefused` |
| S-06.4 | S-06.4.e1, e2 |
| S-06.4.e1 | `capsules_s_06_4_e1_a_recorded_bool_answer_of_2_fails_replay`: a version 5 record of one `bool` question, its label set to 2, fails replay `ReplayDiverged` on both backends (`ReplaySource::answer` checks the label against the schema's type) |
| S-06.4.e2 | `capsules_s_06_4_e2_a_recorded_bool_answer_true_recorded_as_1_replays`: the same record with label 1 (true), and with 0, replays on both backends |
| S-07.1 | S-07.1.e1, e2 |
| S-07.1.e1 | `capsules_s_07_1_e1_a_third_question_under_a_limit_of_2_is_question_limit`: `questions` 2 and a guest that asks three; `QuestionLimit`, the source saw two |
| S-07.1.e2 | `capsules_s_07_1_e2_the_first_question_under_a_limit_of_0_is_refused`: `questions` 0, the schema in `asks`; the first question is `QuestionLimit`, the source saw none |
| S-07.2 | S-07.2.e1 |
| S-07.2.e1 | `capsules_s_07_2_e1_two_questions_under_a_limit_of_2_are_answered_and_recorded`: two questions, both answered and recorded |
| S-07.3 | Replay side: S-07.3.e1, e2 (the audit side is Slice 9) |
| S-07.3.e1 | `capsules_s_07_3_e1_a_record_holding_2_answers_under_a_limit_of_2_replays_replay`: a record of a guest asking 2 under a limit of 2 replays on both backends |
| S-07.3.e2 | `capsules_s_07_3_e2_a_third_answer_appended_with_the_task_recomputed_fails_replay`: the same record with a third answer appended and its task recomputed (`task_v5`) fails `ReplayDiverged` on both backends |
| 5.1 | `capsules_5_1_the_version_4_pins_hold_with_the_typed_stand_in`: on each backend, profile 1's `BASE` (`ring_tests.rs`, seeds 0 and 7) gives its pinned hashes, and profile 2's `PROFILE_2_BASE` (`spike_tests.rs`) its hashes and fuel, with the stand-in typed as the four-way choice. `python_s_01_4_e2_profile_2_transcripts_hold` still passes |

The stand-in model's vectors are pinned in `capsules_5_the_stand_in_model_answers_each_type`: for
`fix a crash in read` and seed 7 (digest starting `e1`), `bool` 1, `int` 1 to 5 gives 2, the four-way
choice 0 with no flip; for `add a flag` and seed 7 the flip gives 0 of four and 1 of three. The
literals were computed by hand from design.md §2.3, outside the code under test. A three-way list
takes the keyword label 3 as 0, and over 64 seeds and three questions every value is inside its type.

### Verify, as run by the executor

Run without `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK`, since KVM machines must not start on
this host; CI runs each line with them (below).

- Both `attest` builds (`--bins`, and `forging-notary` with `forge-ticket`): exit 0.
- The filtered run's `--list` count, `capsules_s_06_1 capsules_s_06_4 capsules_s_07_1
  capsules_s_07_2 capsules_s_07_3 capsules_5_`: `12` (at least 11: the eleven IDs and the stand-in
  vectors test). The "every ID listed" loop: `every ID listed`. `--list --ignored capsules_`: `1`.
  `--list capsules_s_06_1 | grep -c '_host: test$'`: `3`. `--list python_s_01_4_e2`: `1`.
- The workspace runs, each exit 0 with every binary `test result: ok`: the spike-contract features,
  570 tests, so every committed spike record replays with the typed `Source`; the test features, 540,
  `python_s_01_4_e2` and this slice's tests among them; no features, 394.
- The spike clippy run, and the default and test-feature clippy runs: exit 0.
- Context §4: `cargo xtask layout` `layout ok: 21 workspace crates`; `lines` exit 0,
  `hyalOS: 9950 / 12000 lines (82.9%)`; `docs` `docs ok: 194 references in 3 pages`; `review-scope`
  `hyalOS review scope: 50 rows agree with 3 lockfiles`; `review-package`
  `review package ok: 7 sections, commit under review is an ancestor of HEAD, 31 code references`;
  `hyalos-unsafe` `hyalOS: unsafe only in the 11 listed files, each use with a SAFETY comment`;
  `cargo fmt --all --check` at the root and in `hyalos-os/`: exit 0.

### KVM, by CI

CI run 46179953989 on `7658f8ae017fa45d432216eb74df32520fb8a40e`, the commit that holds this slice's
code: `gh run view 46179953989 --json conclusion,headSha --jq '.conclusion + " " + .headSha'` gives
`success 7658f8ae017fa45d432216eb74df32520fb8a40e`. Both jobs ran with `HYALOS_REQUIRE_KVM: 1`, so a KVM
leg could not skip:

- `hyalos-os` (job 141087062053): all 12 `typed_tests::capsules_…` tests ok, every row and 5.1's pins
  on both backends.
- `hyalos-os (spike contract)` (job 141087062101): the same 12 ok, and every committed spike record
  replays with the typed `Source`.

## Deviations

- The tests are in a new file, `hyalos-os/monitor/src/typed_tests.rs`, with `mod typed_tests;` in
  `main.rs`. 5.1 reuses the pins where they live: `ring_tests.rs`' `BASE`, `under_profile_1` and
  `written`, and `spike_tests.rs`' `PROFILE_2_BASE`, are now `pub(crate)`.
- 2.3's test (`inputs_tests.rs`) pins the reason table's length; it is 34 now.
- Slice 4's `Tally` source (`grants_tests.rs`) is a seventh `Source` implementor; it is given the
  type as the six the slice names are.

## Decisions

- The grants carry each schema's type (`Grants.types`, in `asks`' order) and the question limit
  (`Grants.questions`: `None` for the legacy grants, whose versions have no limit; the contract's
  `questions` for version 5). The legacy grants' schema 0 is `AnswerType::four_way()`, the labels
  `bug`, `feature`, `security` and `other`.
- `AnswerType::holds(value)` is the one type check: `Host::infer` refuses a live value outside it
  `ModelRefused` before the guest receives it or anything is recorded, and `ReplaySource::answer`
  refuses a recorded one `ReplayDiverged`, in place of its `0..LABELS` check.
- `pre_infer` checks the schema first, then `answers.len()` against the limit, both before any
  question byte is read.

## Discoveries

None.

## Blocked on

Nothing.
