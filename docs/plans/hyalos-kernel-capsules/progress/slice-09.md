# Slice 9 — The version 5 audit and its report

| | |
|---|---|
| **Status** | done |
| **Issue** | #516 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on `2b758ca` (Slice 8 merged; Slice 9 depends on Slices 6 and 8). Every cited contract
holds. Where a line moved, the code at the new line is the code the plan describes.

| Citation | Holds |
|---|---|
| `hyalos-os/audit/src/audit.rs:66-160` the audit's steps; `report.rs:22-37` the report | holds |
| `hyalos-os/audit/src/answers.rs:123-126` the seen-record compare | holds |
| `answers.rs:14-19`, `:62-66` the provider trust settings | holds (`:16-18`) |
| `answers.rs:204-211` the stand-in-trust refusal text | differs: at `:210`, with Slice 6's `Refusal::Template` arm at `:212` |
| `hyalos-os/audit/src/chain.rs:127-138` `public_at`; `:141-155` the stand-in log; `:188-189` `Audited.version` | differs: `public_at` at `:130`, the stand-in log's settings at `:144-150`; `version` at `:189` |
| `hyalos-os/verify/tests/cli.rs:160-187` the golden reports; `:121` `golden/log.pub`; `:703-722` the release-build settings test | the first two hold; the third differs: at `:733` |
| `hyalos-os/audit/tests/no_stand_in.rs:3`, `:20` the build gate and its `SAFETY` comment | holds |
| `hyalos-os/monitor/src/audit_tests.rs:12` `Rig`; `:95-110` `key`; `:126` `entry_at`; `:134-136` the log key by name; `:165` `push` | holds |
| `hyalos-os/monitor/src/forgery_tests.rs:142` the log key; `:431-445` `sign_times`; `:474` the audit's log key | differs by two lines: `sign_times` at `:433`, the log key at `:475` |
| `hyalos-os/monitor/src/live_tests.rs:452-475` the task that asks nothing; `:835-838` the ledger-absent check | differs: the test at `:569`, the ledger checks at `:964`, `:983`, `:998` |
| `hyalos-os/monitor/src/main.rs:592` `declared_run`; `:604`, `:629` `CURRENT_VERSION`; `:128-153` `execute_as` | differs: `declared_run` at `:615`, its intent at `:627`, `execute_as` at `:170` |
| `hyalos-os/monitor/src/live.rs:40-44` `Attest`; `:49` `HYALOS_ATTEST`; `:255-285` `notify` | differs: `Attest` at `:41`, `HYALOS_ATTEST` at `:50`, `notify` at `:293` |
| `hyalos-os/attest/src/bin/standin.rs:35` the version 1 to 4 reply; `:97`, `:218` the root's DER | differs: the reply at `:40`, the DER written at `:124` |
| `hyalos-os/attest/src/bin/notary.rs:17` `notary tickets`; `:1019-1024`, `:1264` `signing.key` | holds (`:17`); `signing.key` read at `:429` and at start |
| `hyalos-os/attest/tests/common/mod.rs:14` `NAME`; `:236-241` the build-or-panic | the first holds; the second differs: at `:269-272` |
| `.github/workflows/ci.yml:289-293` `Test the workspace`; `:296-300` the switches step | differs: at `:293` and `:300` |
| `.gitleaks.toml:6` the rule for test keys | holds |

## Acceptance

The executor's host cannot open `/dev/kvm` (it is root-only), so every KVM leg skipped here. This
slice's tests start no machine of their own; CI's `hyalos-os` jobs run the workspace with
`HYALOS_REQUIRE_KVM=1` (KVM, by CI, below).

| ID | How it was shown |
|---|---|
| S-06.5 | e1: `capsules_s_06_5_e1_the_golden_triage_record_passes_audit` in `verify/tests/cli.rs`, the `test-trust` `hyalos-verify` on `golden/v5/triage.record`, exit 0, `audit passed` and all 40 answers attested. e2 to e4, in `monitor/src/live_tests.rs`, each exit 1 with `answer 0: the request is not this version's closed-type template` and no report: `capsules_s_06_5_e2_a_free_text_request_signed_blind_is_refused_audit` (a free-text body), `capsules_s_06_5_e3_todays_four_label_template_in_a_version_5_record_is_refused_audit` (`attest::body_v4`), `capsules_s_06_5_e4_a_prompt_other_than_the_contracts_is_refused_audit` (`attest::body` with another prompt than the contract's). Each presentation is signed by the real `notary`, keyed with `golden/v5/notary.key`, and checked against `golden/v5/notary.pub` |
| S-07.3 | e1: `capsules_s_07_3_e1_a_record_of_2_answers_under_a_limit_of_2_passes_audit`, `audit_record` in process, passes with the `RUNTIME_LIMIT` line. e2: `capsules_s_07_3_e2_a_third_answer_from_the_same_session_is_refused_on_the_count_audit`, a third answer from the same stand-in session, the task recomputed and the links re-signed: `FailureKind::Refused` (exit 1), `the record holds 3 answers, more than its contract's 2 questions`. Both in `forgery_tests.rs` |
| S-07.5 | e1: `capsules_s_07_5_e1_a_task_that_asks_nothing_opens_no_session_and_its_record_is_refused`: `notary tickets` reads ` spent 0 of 100`, no `.attest/` directory, no `ledger`, and `hyalos-verify` exits 1 with `this record has no attested answers`. e2: `capsules_s_07_5_e2_a_task_that_asks_one_question_spends_one_ticket`: ` spent 1 of 100`, and the record passes |
| S-10.1 | `capsules_s_10_1_e1_triage_v5_report_carries_the_limit` and `capsules_s_10_1_e2_digest_v5_report_carries_the_limit`: each report is byte for byte the committed `.report`, which holds the statement, copied from Python ADR-008, once and on one line |
| S-10.2 | `capsules_s_10_2_e1_older_reports_unchanged`: the four committed records, versions 1 to 3, give their committed golden reports, unchanged, none holding the statement |
| S-10.3 | e1: `capsules_s_10_3_e1_a_test_trust_verifier_passes_the_golden_record`, exit 0. e2, e3: `audit/tests/no_stand_in_v5.rs`, a build without `test-trust`: `audit_record` on `golden/v5/triage.record` with a closed loopback log and an empty links directory is `FailureKind::Inconclusive` (exit 2) with `a version 5 record is read only by a test-trust build until hyalos.abi/2 is pinned` |
| 9.1 | `contract_tests::capsules_9_1_the_type_parsers_agree_on_the_corpus`: every `good/` file's every schema type builds an `attest::body` request; every type-shape `bad/` file (`choice-*`, `int-*`, `prompt-*`, nine) is refused by `Contract::parse`, and `attest::body` refuses at least one of its written types |

### The golden version 5 set

Made once by `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel
--bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture
live_tests::golden_v5::capsules_make_golden_v5`, after the four Verify builds, then committed. Every
key was made from `/dev/urandom` or `openssl genpkey` on that run; a rerun reads them and does not
rewrite `provider-root.der`. `provider-root.der` is `rcgen`'s default validity, 1 January 1975 to
1 January 4096 (`openssl x509 -dates`).

| File | SHA-256 |
|---|---|
| `triage.record` | `2bcfe8f2699b900349888b73409a434aa2e93980ab30f13584c11c64693d5877` |
| `triage.record.report` | `21f528bcc3e0edd50050098eb3ed76658f5e55442319b2f7a19b25693ef82b5c` |
| `triage.record.salt` | `aa8d57dddf093c11a0802f9160cde44874ca0a577a579006b78b8edd5aa3500e` |
| `digest.record` | `dc86b3801eb2ddb107bbc8d265fdc32a31f7e2bbc741911b5652d47d23a5f4fe` |
| `digest.record.report` | `b55e86fde6556edfb508f287b1af258eedeaaefb948cde2704aa7eef9e715ca3` |
| `digest.record.salt` | `0a8fbf7b3423cd1511e7542d96a0bc507933ee542c5ba50fd6118c6d14f7be8d` |
| `provider-root.der` | `1a8ce7b48b50c3bdaf7ab1adf1edcbc94a76dc41633593feee0e0354a44f23df` |
| `provider-root.key` | `57e5e2e51e961d6b674e17d3f966dbb88cff97b056d92259bcbfba6682b9c3e1` |
| `notary.key` | `11923631994dd43ff87819b6dd8377a7f171e8516e9a7bfb0c54cead093c50f7` |
| `notary.pub` | `e9c83ac88f94983b7dee3f7387865f27cf49bc5a93b1f4fa3de964810d558b1e` |
| `operator.key` | `377c7bfff253d424d9e1c41f6e2d1d514f778b37e2950368858691ae580ac0de` |
| `operator.pub` | `f715c029cd30291e2bcd34a7be07be49a818204970a3f928284a001689ca78b8` |
| `log.key` | `8c09252084d3b08c1abda48228ffc393535048cda6b550d3197e9d3e56868acd` |
| `log.pub` | `f9e868fbf8a009db491513511499aec4bee9a00fc111fcc863f36cf0ac3065ea` |

`replies/` holds the chain's four links and their stand-in log replies (two runs, triage first);
`triage.record.attest/` and `digest.record.attest/` each hold 40 presentations.

### Verify, as run by the executor

Run without `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK`, since KVM machines must not start on
this host; CI runs each line with them (below).

- The four builds (`attest --bins`, `forging-notary`, `free-text-ask`, the `test-trust`
  `hyalos-verify`): exit 0.
- The filtered run, `capsules_s_06_5 capsules_s_07_3 capsules_s_07_5 capsules_s_10_
  s_03_1_every_committed_record_gives_its_golden_report`: every binary `test result: ok` (26
  binaries), none failed. `--list s_03_1_every_committed_record_gives_its_golden_report`: `1`. The
  three `skipped:` counts (S-03.1's golden test, `capsules_s_10_`, `capsules_s_06_5_e1_`): `0`
  each. The `--list` count: `18` (at least 16). The loop: `every ID listed`.
- `--list --ignored capsules_`: `4`; `--list --ignored capsules_make_golden_v5`: `1`.
- Default build, `-p hyalos-audit --test no_stand_in --test no_stand_in_v5`: `test result: ok` for
  both; `no_stand_in_v5 --list capsules_s_10_3`: `2`; `no_stand_in --list`: `1`.
- 9.1's `--exact` run: `1`.
- The CI step line: `1`. `.gitleaks.toml`'s `golden/v5` paths: `4`. `golden/v5/log.pub` in
  `cli.rs`: `1`. The statement in `triage.record.report`: `1`.
- `git status --porcelain -- hyalos-os/audit/tests/golden` after the test runs: no change to a
  committed file. On the commit: the key set's `git ls-files` `8`, the records and reports `4`,
  `replies/` `8`, and `git diff --exit-code --diff-filter=MD origin/main...HEAD -- …/golden` exit 0.
- clippy, default, test features and spike features: exit 0. `cargo fmt --all --check` in
  `hyalos-os/` and at the root: exit 0.
- The workspace runs, each exit 0 with every binary `test result: ok` and no `skipped:` line: the
  spike-contract features, 632 tests; the test features, 602; no features, 444.
- Context §4: `cargo xtask layout` `layout ok: 21 workspace crates`; `lines` exit 0,
  `hyalOS: 10590 / 12000 lines (88.2%)`; `docs` `docs ok: 194 references in 3 pages`;
  `review-scope` `hyalOS review scope: 50 rows agree with 3 lockfiles`; `review-package`
  `review package ok: 7 sections, commit under review is an ancestor of HEAD, 31 code references`;
  `hyalos-unsafe` `hyalOS: unsafe only in the 11 listed files, each use with a SAFETY comment`.
- The root workspace's clippy and tests were not run: this slice changes no file in it.

### KVM, by CI

Run 46207824290 on `de47e90`, conclusion `success`. Both `hyalos-os` jobs, 141174502677 (`Test
the workspace`, then `Test the audit's default build`) and 141174502697 (`Test the workspace with
the spike contract`), ran with `HYALOS_REQUIRE_KVM: 1`. Each log shows this slice's tests `ok`: 22
in the first, which includes S-10.3.e2 and e3 from the new default-build step, and 20 in the
second. Neither log has a `FAILED` or `skipped:` line.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| The audit takes a version 5 record (Outcome) | `chain.rs` accepted link versions 1 to 4 only; its bound is now `LINK_VERSION_MAX`, 5 under `test-trust` and 4 otherwise | A version 5 record's links are version 5. A default build still refuses them, as it refuses the record before the pin | n |
| S-06.5.e2 to e4 run in process through `declared_run` with `Attest.tool` naming `free-text-ask` | Each test runs `free-text-ask` directly with `HYALOS_TEST_KEEP_PRESENTATION`, takes the presentation it keeps, signed by the real notary, and writes the record and its links under the golden key set as the forgery tests do | `free-text-ask` checks its own presentation after the call and refuses a non-template request, so the live path writes no record. The developer chose this route | n |
| The template refusal for a presentation whose request is not the template | A request naming a type other than the contract's gets the same message, `answer <n>: the request is not this version's closed-type template` | The type is part of the template | n |
| The golden set: four record and report files, the keys, `replies/` | Also `triage.record.salt`, `digest.record.salt` and the two `.attest/` directories | `hyalos-verify` reads a record's salt and presentations beside it | n |
| The `log/` replies are copied to `golden/v5/replies/` | `replies/` is the rig's `ledger/`, the links and their replies, which `hyalos-verify` takes as the links directory and, copied, as `HYALOS_TRUST_LOG_DIR` | The rig writes the same replies to both; the verifier needs the links too | n |
| A scratch `--dir` holding `golden/v5/notary.key` as `signing.key` | The directory also holds an empty `hyalos.sequences/2` file, mode 0600 | A notary that finds a key expects its run sequences, which it writes before any key it makes | n |
| The version 5 live rows sit in `live_tests.rs` | They sit there, in a `golden_v5` module gated `cfg(feature = "test-trust")`, so their names carry `live_tests::golden_v5::`; `audit_tests` and the parts of `Rig` they use are `pub(crate)` | The chain rig exists only in a `test-trust` build | n |
| `Live` gains a `#[cfg(test)]` `notify_program` field | It does, and `Mode` carries `#[cfg_attr(test, allow(clippy::large_enum_variant))]` | The field takes `Live` past clippy's limit in a test build only | n |
| S-07.3.e2 in `forgery_tests.rs` | It is also in `forgery_tests::CORPUS`, with its fixture case under `verify/tests/fixtures/cases/` and its manifest entry | `local_4_2_generate` requires every refusing forgery test to be in the corpus. A regeneration re-signs every case, so only the new case and its entry were kept; `local_4_2_generate` and `verify/tests/corpus.rs` pass pass. Its four stored log replies take `differential.rs`'s count of committed replies from 396 to 400 | n |

## Decisions

- S-06.5's route: the developer chose "Build from kept presentation" for e2 to e4 (above).

## Discoveries

- `s_03_1_e1_the_canary_record_matches_the_monitors_audit` runs `target/release/task-kernel`, so it
  fails when that binary was last built without `test-trust`. CI's workspace build always has it.
