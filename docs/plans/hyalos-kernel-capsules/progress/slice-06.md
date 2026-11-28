# Slice 6 — Attested questions take closed types

| | |
|---|---|
| **Status** | done |
| **Issue** | #513 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on the branch's base, `c8e1c69` (Slice 5 merged). Every cited contract holds. Where a
line moved, the code at the new line is the code the plan describes.

| Citation | Holds |
|---|---|
| `attest/src/lib.rs:146-165` the template, `:197-211` `approved`, `:255-259` `Answer`, `:15` `RELEASE`, `:886` and `:1131` its uses, `:1079` `issue_396_…`, `:395-410` the canary pass (`fresh_pass` at `:404`) | holds |
| `attest/src/main.rs:64-73` `Word`, `:375` `verify`, `:425` `approved`'s caller, `:448-460` the seen record (`question_sha256` at `:457`), `:562` the stdout object, `:569-583` `attest verify`, `:606-607` the test module (`:607`) | holds |
| `attest/src/bin/notary.rs:745` `RELEASE.len()`, `:750` the release compare, `:956-957` `forged_session_time`, `:769-776` `spend` (`:775`) | holds |
| `attest/src/bin/canary.rs:44` `APPROVED`, `:493-501` `canary_1_1_…`; `attest/probes/hidden_header.py:19`, `:23`, `:24` | holds |
| `attest/src/bin/standin.rs:35` `REPLY`, `:1-16` its options; `attest/tests/common/mod.rs:62` `standin`; `attest/tests/authorise.rs:393`; `attest/tests/canary.rs:572-573` the skip | holds |
| `attest/Cargo.toml:17` `serde_json`, `:38-48` the features and `forging-notary` | holds |
| `attest-check/src/lib.rs:59-62` `Refusal`, `:218` `body`, `:178` the seen record | holds (the seen record's `question_sha256` at `:177`) |
| `audit/src/answers.rs:204` `check`'s caller, `:207-209` the match, `:123-126` the label compare | holds |
| `monitor/src/live.rs:102-113` `refusal`, `:184` `Live::new`, `:40-44` `Attest.settings`, `:226-227` and `:233-243` the tool's output | differs: the refusal path is at `:231`, the label read at `:234` |
| `monitor/src/main.rs:138-153` `execute_as`, `:779` `Live::new`'s call; `monitor/src/live_tests.rs:294-295` `s_02_1_e1`'s bind | differs: `execute_as` at `:156`, the call at `:788`, the bind at `:288` |
| `audit/src/record.rs:63` the record's `label`; `monitor/src/abi_tests.rs:12-20` `PINNED` | differs: `label` at `:81`; `PINNED` at `:15` |
| `.github/workflows/ci.yml:259-260`, `:282`, `:358-359` | differs: the spike job's builds at `:362-363` |
| `verify/tests/differential.rs:6`, `:106`, `:137`; `verify/tests/cli.rs:161` | holds |

## Acceptance

The executor's host cannot open `/dev/kvm` (it is root-only), so no machine was started and every
KVM leg skipped. The KVM legs are proven by CI (KVM, by CI, below). Every row here except S-06.1's
Host side runs on the process backend in CI as well.

| ID | How it was shown |
|---|---|
| S-06.1 | Attested side: S-06.1.e1 to e3 end to end in `monitor/src/live_tests.rs`, each a version 5 `execute_as` on the process backend with `Mode::Live`, the rig's `attest()` and notary, `standin --answer`, bound to `INTENT` as `s_02_1_e1` is, and a WAT guest that returns the `i32` it received. Each also runs `attest verify <presentation> <notary key> <type>` on the kept presentation. Slice 5's three `_host` tests are still listed |
| S-06.1.e1 | `capsules_s_06_1_e1_a_bool_answered_yes_gives_the_guest_1_attested`: `--answer true`; the guest gets 1, the record label 1 and the presentation's hash, and `attest verify` reads `"label": true` and `"answer_type": "{"type":"bool"}"` |
| S-06.1.e2 | `capsules_s_06_1_e2_an_int_from_1_to_5_answered_5_gives_the_guest_5_attested`: `--answer 5`; 5, 5, `"label": 5` |
| S-06.1.e3 | `capsules_s_06_1_e3_a_choice_of_a_b_c_answered_b_gives_the_guest_its_index_1_attested`: `--answer '"b"'`; 1, 1, `"label": "b"` |
| S-06.3 | S-06.3.e1, e2 |
| S-06.3.e1 | `capsules_s_06_3_e1_an_int_from_1_to_5_answered_6_is_model_refused`: `--answer 6`; the tool prints `out-of-type` and keeps no presentation, and the run ends `ModelRefused` with nothing given to the guest |
| S-06.3.e2 | `capsules_s_06_3_e2_a_choice_of_a_b_answered_d_is_model_refused`: `--answer '"d"'`; the same |
| S-06.5 | `attest-check` side at unit level: S-06.5.e1 and e3, in `attest/src/lib.rs` and `attest-check/src/lib.rs`. e2 and e4 are Slice 9's; `free-text-ask` is built here (6.4) |
| S-06.5.e1 | `capsules_s_06_5_e1_the_closed_type_request_for_its_choice_list_passes_attest`, in both crates: the version 5 request for the digest contract's choice list (and a two-word list with a prompt, a `bool` and an `int`) passes `approved(…, 5)` and gives back the type it was built from |
| S-06.5.e3 | `capsules_s_06_5_e3_todays_four_label_request_is_refused_attest`, in both crates: today's four-label request is refused at version 5, the version 5 request is refused at version 4, and a free-text answer schema is refused |
| S-06.6 | S-06.6.e1, e2, in `attest/tests/notary.rs` |
| S-06.6.e1 | `capsules_s_06_6_e1_a_notary_and_a_run_of_the_same_release_open_the_session`: `attest ask … <type>` against a notary of this release opens the session and is attested: label `"security"`, sequence 0, the notary's line `attested <run> 0` |
| S-06.6.e2 | `capsules_s_06_6_e2_a_run_of_the_old_release_is_refused_and_no_ticket_is_spent`: a first line naming the release before the template digest hears `release`, and the notary's `sequences` file then holds no number for the run; a session of this release afterwards takes sequence 0 |
| S-06.7 | S-06.7.e1, e2, in `attest/src/lib.rs` |
| S-06.7.e1 | `capsules_s_06_7_e1_the_templates_and_release_as_built_pass`: `release_digest` of the three sample bodies is the pinned literal `a2e823a2…f05e`, and `*RELEASE` is `release_with` of it |
| S-06.7.e2 | `capsules_s_06_7_e2_one_template_byte_changed_and_release_not_fails`: one byte changed in the `int` body gives another digest, and `release_with` of it differs from `*RELEASE`; a byte moved across a body's newline changes the digest too |
| S-02.5.e3 | `capsules_s_02_5_e3_the_records_holding_presentations_keep_their_golden_reports` (`verify/tests/cli.rs`): `two-machines-record` (version 2) and `two-machines-canary` (version 3), each holding presentations, audit to their committed golden reports byte for byte. `s_03_1_every_committed_record_gives_its_golden_report` still passes, without the stand-in skip |
| 6.1 | `capsules_6_1_standin_answer_and_delay` (`attest/tests/authorise.rs`): `standin --answer 6 --delay 200` replies with the typed text `{"answer":6}` no sooner than 200 ms after the request; without `--answer`, `{"label":"bug"}` |
| 6.2 | `capsules_6_2_the_canary_sends_its_committed_fixture` (`canary.rs`): `APPROVED`, and the tail of the forged request, equal the committed fixture `attest/tests/common/canary-request`, and its binding is `RELEASE_SAMPLE_BINDING`. `capsules_6_2_the_fixture_equals_a_fresh_body` (`attest/src/lib.rs`): the fixture equals `body("A title", RELEASE_SAMPLE_BINDING, <digest schema 0>)`. `capsules_6_2_attest_check_body_equals_attest_body` (`attest-check/src/lib.rs`): attest-check's `body` for the same schema equals the same fixture, and `approved(…, 5)` reads it back |
| 6.3 | `hyalos-os/CHANGES.md` gives the notary-upgrade step and advises re-running `canary check` after upgrading; a pass from before still counts |
| 6.4 | `free-text-ask` builds only with `--features free-text`; without it cargo names the missing feature; `attest` with `free-text` fails with `E0425` on `free_text_body`; one `cfg(feature = "free-text")` branch in the attest sources, none in `notary.rs`; CI's `hyalos-os` and spike jobs build it and the `hyalos-os` job lints it |
| 6.5 | `capsules_6_5_verify_takes_version_5_only_with_a_type` (`attest/src/main.rs`): `verify_version` gives 5 with a type and 4 without; a version 5 body is refused at 4 and passes at 5 with its type; `verify_body` refuses it `template` without a type and with another type |
| 6.6 | `capsules_6_6_the_release_sample_bodies_build`: `body` is `Ok` on each of the three sample types |

### Verify, as run by the executor

Run without `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK`, since KVM machines must not start on
this host; CI runs each line with them (below).

- The three `attest` builds (`--bins`, `forging-notary` with `forge-ticket`, `free-text-ask` with
  `free-text`): exit 0. `--bin free-text-ask` without the feature: `1` line naming the required
  feature `free-text`. `--features free-text --bin attest`: `1` `E0425` line for `free_text_body`.
- The filtered run, `capsules_s_06_ capsules_s_02_5 capsules_6_`: every binary `test result: ok`,
  34 passed. Its `--list` count: `34` (at least 31). The "every ID listed" loop: `every ID listed`.
  `--list --ignored capsules_`: `1`. `--list capsules_s_06_1`: `3` `_attested` and `3` `_host`.
- `s_03_1_every_committed_record_gives_its_golden_report`: `test result: ok`, listed `1`, `skipped:`
  `0`.
- `canary_1_1_the_forged_request_is_the_probes`: `test result: ok`, listed `1`. `--test canary`
  `skipped:` `0` (this host has `/usr/bin/time`). `issue_396_…`: `test result: ok`, listed `1`. The
  probe holds the default instruction: `1`.
- `CHANGES.md`: the upgrade step at line 18 and `canary check` at line 23. `ci.yml`: the build line
  `2`, the clippy line `1`. The `free-text-ask` clippy: exit 0. `cfg(feature = "free-text")` in the
  attest sources: `1`; in `notary.rs`: none, exit 1.
- The workspace runs, each exit 0 with every binary `test result: ok`: the spike-contract features,
  591 tests; the test features, 561; no features, 415.
- clippy, default, test features, spike features, and `forging-notary`'s: exit 0.
- Context §4: `cargo xtask layout` `layout ok: 21 workspace crates`; `lines` exit 0,
  `hyalOS: 10463 / 12000 lines (87.2%)`; `docs` `docs ok: 194 references in 3 pages`; `review-scope`
  `hyalOS review scope: 50 rows agree with 3 lockfiles`; `review-package`
  `review package ok: 7 sections, commit under review is an ancestor of HEAD, 31 code references`;
  `hyalos-unsafe` `hyalOS: unsafe only in the 11 listed files, each use with a SAFETY comment`;
  `cargo fmt --all --check` at the root and in `hyalos-os/`: exit 0.
- `git diff --exit-code --diff-filter=MD origin/main...HEAD -- hyalos-os/audit/tests/golden`: exit 0,
  no output (run after the commit).

### KVM, by CI

CI run 46183999899 on `9480600c195102b7fba4b8ccf1ba2f7e502e6857`, the commit that holds this slice's
code: `gh run view 46183999899 --json conclusion,headSha --jq '.conclusion + " " + .headSha'` gives
`success 9480600c195102b7fba4b8ccf1ba2f7e502e6857`. Both jobs ran with `HYALOS_REQUIRE_KVM: 1`, so a KVM
leg could not skip:

- `hyalos-os` (job 141099754547): all 34 `capsules_s_06_`, `capsules_6_` and `capsules_s_02_5` tests
  ok, the three `_host` and three `_attested` S-06.1 rows among them, with no `FAILED` line and no
  `skipped:` line.
- `hyalos-os (spike contract)` (job 141099754539): the same 34 ok, and every committed spike record
  still replays.

## Deviations

- The `live` command still runs version 4 (it reads version 4 inputs, and its version 5 path is
  Slice 11's), so it passes `None` as `Live::new`'s contract. The version 5 path through `Live` is
  exercised by the `execute_as(5, …, Mode::Live(…))` rows above.
- `Live::infer` takes the schema id beside the question, since `Contract::canonical_type` needs it.
- `attest::request` and `written_head`, and `attest-check`'s copies, take the request body instead
  of the title and binding, so one function serves both templates. `verify`'s template check is
  `verify_body`, which the 6.5 test calls.
- S-06.6.e2's "old notary" is a tool of the old release talking to the new notary: design.md
  §2.7's `RELEASE` row has the two refuse each other at the same first line. The test sends the
  release before the template digest and reads the notary's ledger.
- `attest_check::check` refuses `Template` for any version. The audit's arm keeps today's message,
  `the attestation does not verify`, for versions 1 to 4, as design.md §2.7's `attest-check` row
  asks, and gives the new text for version 5.
- A version 5 `attest::Answer` has `label` 0, unused; its answer is `value`.
- Added beyond the plan: `capsules_6_the_closed_types_read_only_their_canonical_bytes`, the closed
  type's parser against non-canonical bytes; a `standin_reply` helper in `attest/tests/common`.

## Decisions

- `Closed::parse` reads a canonical type with `serde_json`, checks design.md §2.2's bounds, and
  accepts only bytes equal to its own canonical rewrite. `attest-check` keeps its own copy, derived
  from the request only. Slice 9's 9.1 pins the parsers to agree with the contract's.
- The tool word `out-of-type` comes only from a finished, typed reply whose `answer` is not a value
  of the type (`attest::OutOfType`). Any other malformed reply stays `provider`.
- `attest verify` refuses a request other than its version's template with the fixed word
  `template`, printed `refused: template`, exit 1, by the tool's one error handler.
- The canary fixture and the template digest were computed by hand in Python from design.md §2.7,
  not by the builder, and the builder's output matched both.

## Discoveries

None.

## Blocked on

Nothing.
