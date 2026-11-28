# Slice 3 — Record version 5 and the contract at load

| | |
|---|---|
| **Status** | done |
| **Issue** | #510 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on the branch's base, `ff67466` (Slice 2 merged).

| Citation | Holds |
|---|---|
| `hyalos-os/audit/src/contract.rs:1-63` the draft's canonical-bytes parser; `:27` its `MAX_CONTRACT` check | holds |
| `hyalos-os/audit/src/replay.rs:99-102` `Host`'s gated `contract`; `:103-105` `first_call`; `:429` `profile_for`; `:436-445` record 0 read under a spike profile | holds (`:436-446`) |
| `hyalos-os/audit/src/record.rs:107-127` `Transcript`, `:154-193` `read_transcript`, `:203-216` `task_v4`, `:244-245` `profile_for`'s version 4 arms and `shown_profile`, `:260-280` `framed_task`; `:12` `MAX_EFFECTS` | differs: each 3 to 5 lines later (Slice 2's `BadInputs`), the code as cited |
| `hyalos-os/audit/src/lib.rs:23-24` the gated `contract` re-export | holds |
| `hyalos-os/audit/src/failure.rs:27-31` `Failure::inconclusive`, `:36-39` `From<String>`; `hyalos-os/audit/src/audit.rs:66-160` `audit_record` and its `read_transcript` | holds |
| `hyalos-os/verify/src/main.rs:148-155` refused exit 1, inconclusive exit 2 | holds |
| `hyalos-os/profile/src/lib.rs:71-106` the spike profiles | holds |
| `hyalos-os/guest/src/lib.rs:26` `MAX_RECORDS`, `:54` `SEC`, `:121-123` the data loop, `:204-211` the `ok <total>` result; `:36-39` the labels | holds |
| `hyalos-os/monitor/src/main.rs:138` `execute_as`; `:926-933` `task`; `:862`, `:884`, `:921` the `read_transcript` callers; `:1002-1030` the `mod` lines | differs: `task` at `:921-930`, the `mod` lines at `:1010-1040`, moved by Slice 2; the code as cited |
| `hyalos-os/monitor/src/abi_tests.rs:164` `on_both` | holds |
| `hyalos-os/monitor/src/spike.rs:170` `spike-task`'s `Contract::parse` | differs: `task` starts at `:170`, its `Contract::parse` is at `:177` |
| `hyalos-os/monitor/Cargo.toml:12` `sha2`, `:26` `test-trust` | holds |
| `hyalos-os/monitor/tests/audit_cli.rs:232` `local_2_1_…`, its compare at `:265`; `hyalos-os/monitor/src/live_tests.rs:634` `record_s_02_3_e1_…`, its compare at `:676` | differs: the compares are at `audit_cli.rs:277` and `live_tests.rs:663`, moved by Slice 2's framing; the tests are as cited |
| `hyalos-os/attest/probes/two_machines.sh:47-49` the `task` call | differs: the call is `:49`, after Slice 2's `frame` line at `:48` |
| `hyalos-os/monitor/tests/release_switches.rs:1-12`, `:23` `SWITCHES` | holds |
| `.github/workflows/ci.yml:284` the guest lint; `hyalos-os/review/README.md:33`, `:247` | holds |
| `hyalos-os/evidence/out/*/record.json`: versions 1, 1, 2, 3, and no version 4 | holds |

No cited contract has drifted from `context.md`.

## Acceptance

The executor's host cannot open `/dev/kvm`, and the KVM tests must not run on it: every KVM leg
below skipped here, and a skip is not a pass. The KVM legs are proven by CI (KVM, by CI, below).
Every test is in `hyalos-os/monitor/src/contract_tests.rs` unless named otherwise.

| ID | How it was shown |
|---|---|
| S-02.1 | Guest side, S-02.1.e1 to e3 |
| S-02.1.e1 | `capsules_s_02_1_e1_a_script_of_several_lines_keeps_every_newline_guest`: an echoing WAT guest under the digest contract sends data record 1, a script of five lines, as its effect body, byte for byte, on both backends |
| S-02.1.e2 | `capsules_s_02_1_e2_an_empty_record_is_kept_guest`: the same, an empty record |
| S-02.1.e3 | `capsules_s_02_1_e3_bytes_that_are_not_utf8_come_back_the_same_guest`: the same, bytes that are not UTF-8 |
| S-02.3 | S-02.3.e1, e2 |
| S-02.3.e1 | `capsules_s_02_3_e1_a_run_under_abi_2_writes_version_5_naming_it`: `execute_as(5, …)` of `digest-v5.wasm` writes `version` 5 and `"abi":"hyalos.abi/2"`, its `task` the `task_v5` identity, on both backends |
| S-02.3.e2 | `capsules_s_02_3_e2_a_version_5_record_without_its_abi_is_refused`: `digest.record` with `abi` removed is refused `a version 5 record must name hyalos.abi/2`; with `hyalos.abi/1` it is refused too |
| S-02.5 | Record side, S-02.5.e1, e2, e4 |
| S-02.5.e1 | `capsules_s_02_5_e1_every_committed_record_reads_audits_and_replays_as_before`: the four committed records, versions 1, 1, 2, 3, read with no `abi`, replay on both backends, and `task-kernel audit` gives each its golden report byte for byte |
| S-02.5.e2 | `capsules_s_02_5_e2_a_version_4_record_relabelled_5_is_refused`: a version 4 record built in the test, relabelled 5 and given `abi`, is refused on its task |
| S-02.5.e4 | `capsules_s_02_5_e4_a_version_4_record_holding_an_abi_field_is_refused`: the same record reads, and with `abi` added is refused ``unknown field `abi` in a version 4 record`` |
| S-02.7 | Before the pin: S-02.7.e1 |
| S-02.7.e1 | `hyalos-os/monitor/tests/release_switches.rs::capsules_s_02_7_e1_a_default_build_finds_a_version_5_record_inconclusive`: without `test-trust`, `hyalos_audit::read_transcript` of the committed `digest.record` maps to `FailureKind::Inconclusive` with the fixed message; its `TRUST` column, built with the feature, reads the record |
| S-03.2 | S-03.2.e1, e2 |
| S-03.2.e1 | `capsules_s_03_2_e1_the_written_record_is_accepted`: `digest.record` reads, version 5, its guest the pinned `DIGEST_V5_SHA256`, record 0 the digest contract, 41 inputs, its task the pinned `DIGEST_TASK`, and the generator writes its bytes unchanged today; `script.record` reads |
| S-03.2.e2 | `capsules_s_03_2_e2_task_prints_the_guest_hash_beside_the_v5_identity`: `task --version 5 guest/digest-v5.wasm <framed digest inputs>` prints exactly `DIGEST_TASK` then `guest <DIGEST_V5_SHA256>`, and the identity computed by hand with `sha2::Sha256` over design.md §2.4's framing equals it |
| S-03.3 | S-03.3.e1 to e3 |
| S-03.3.e1 | `capsules_s_03_3_e1_one_changed_byte_of_the_script_is_refused`: one byte of `script.record`'s script record changed in memory: refused on its task |
| S-03.3.e2 | `capsules_s_03_3_e2_one_changed_byte_of_the_contract_is_refused`: the same, `digest.record`'s contract |
| S-03.3.e3 | `capsules_s_03_3_e3_one_changed_byte_of_a_data_record_is_refused`: the same, a data record |
| S-04.3 | S-04.3.e1 to e5. Each refusal runs a guest that is not a module, so a loaded guest would have ended `InvalidModule`: `BadContract` shows the refusal came first, on both backends |
| S-04.3.e1 | `capsules_s_04_3_e1_no_contract_record_is_bad_contract` |
| S-04.3.e2 | `capsules_s_04_3_e2_a_contract_with_its_fields_reordered_is_bad_contract`: `tasks/corpus/bad/not-canonical` |
| S-04.3.e3 | `capsules_s_04_3_e3_a_contract_with_an_unknown_field_is_bad_contract`: `tasks/corpus/bad/unknown-field` |
| S-04.3.e4 | `capsules_s_04_3_e4_the_digest_contract_as_committed_starts_the_run`: `digest-v5.wasm` over the digest contract and the 40 issues returns `ok 40`, 40 answers and one effect, on both backends |
| S-04.3.e5 | `capsules_s_04_3_e5_another_contract_gives_no_digest`: the digest contract with `questions` 0, which parses, runs to its end with an empty result, no answer and no effect, on both backends |
| S-06.2 | S-06.2.e1 to e5, each contract a literal in the test: `Contract::parse` gives `None` and the run is `BadContract` before the guest loads, on both backends |
| S-06.2.e1 | `capsules_s_06_2_e1_a_free_text_answer_type_is_refused` (`"type":"text"`) |
| S-06.2.e2 | `capsules_s_06_2_e2_an_integer_from_5_to_1_is_refused` |
| S-06.2.e3 | `capsules_s_06_2_e3_a_choice_list_repeating_a_choice_is_refused` (`a`, `a`) |
| S-06.2.e4 | `capsules_s_06_2_e4_an_empty_choice_list_is_refused` |
| S-06.2.e5 | `capsules_s_06_2_e5_an_integer_from_0_to_2_pow_31_is_bad_contract` |
| S-07.4 | S-07.4.e1 to e3, against the provisional ceiling 200 (`QUESTION_CEILING`) |
| S-07.4.e1 | `capsules_s_07_4_e1_a_limit_of_200_starts_the_run`: a contract declaring 200, byte for byte the digest contract, starts the run on both backends |
| S-07.4.e2 | `capsules_s_07_4_e2_a_contract_declaring_no_limit_is_bad_contract` (inline, no `questions` key) |
| S-07.4.e3 | `capsules_s_07_4_e3_a_limit_of_201_is_bad_contract` |
| 3.1 | `capsules_3_1_every_good_corpus_file_parses_and_every_bad_one_is_refused` (16 `good/`, 22 `bad/`, read from the directories when the test runs) |
| 3.1 (pairing) | `capsules_3_1_every_bad_corpus_file_has_a_good_twin`: the base parses; every `good/` file is one path from the base, at or inside its `<field>`'s path in the literal table; every `bad/` file has exactly one `good/` twin by `<field>`, one path from it inside that path, and the twin parses; `not-canonical` has no differing path from the base and `unknown-field` exactly one, a key the base lacks |
| 3.2 | `digest.wasm` rebuilds byte for byte (Verify's `cmp`, and `git diff --exit-code origin/main...HEAD -- hyalos-os/guest/digest.wasm`); `digest-v5.wasm` rebuilds byte for byte with `--features digest-v5`; both are pinned in `capsules_3_2_the_v5_digest_guest_is_committed_beside_digest_wasm`. `hyalos-os/review/README.md:33` names both guests. CI's guest lint also runs the `digest-v5` build |

### Committed files written by the executor

- `hyalos-os/guest/digest-v5.wasm`: `(cd hyalos-os/guest && cargo build --release --locked --target wasm32-unknown-unknown --features digest-v5)`, then copied from `target/wasm32-unknown-unknown/release/digest_guest.wasm`. SHA-256 `9da01e051aee69c35afd48712eab299be1847a9bbbe830a658d13faa7d331e0a`, 3,313 bytes. `digest.wasm` stays `62064717b126dbf2e82e83b1a72f74789d0b1ea66e34858c619d5162c7650daf`.
- `hyalos-os/audit/tests/v5/digest.record` and `script.record`: `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches --bin task-kernel -- --ignored --exact contract_tests::capsules_3_make_v5_records`, on the process backend. SHA-256 `d91b558d9533c7ecbfb5d6dd531fb975f318a9747765893e46868dda4bfe6efd` and `deec063ec9f291cb5d8d28f710aa1cef2b01a40cfe239b627520bfa3ef862ff3`. `digest.record`'s task is `dcc5774b97c92496b793f22e9297fea9066aa41ff9475692940c00f60a770877`.
- `hyalos-os/tasks/digest/contract` and the corpus `hyalos-os/tasks/corpus/{base,good/*,bad/*}`: canonical bytes, no trailing newline, written by a throwaway script that set one path of the base per file (not committed; the pairing test checks the result).

### Verify, as run by the executor

From the repository root, without `HYALOS_REQUIRE_KVM` (the KVM gates skipped):

- Both `attest` builds (`--bins`, and `forging-notary` with `forge-ticket`): exit 0.
- The filtered run, test features, `-- capsules_s_02_ capsules_s_03_ capsules_s_04_3 capsules_s_06_2 capsules_s_07_4 capsules_3_`: every binary `test result: ok` (the monitor's: 44 passed, 1 ignored).
- Its `--list` count: `39` (at least 38: this slice's 29, the extra 3.2 test, Slice 2's 8 and the ignored generator). The "every ID listed" loop: `every ID listed`. `--list --ignored capsules_`: `1`.
- `-p task-kernel --test release_switches`, default build: `test result: ok` (S-02.7.e1's inconclusive column); its `--list capsules_s_02_7` count: `1`. The test-trust column ran in the workspace run.
- The probe text checks: `2` and `1`.
- The guest lint, default and `--features digest-v5`: exit 0, no warnings. The CI line count: `1`.
- `digest-v5.wasm` and `digest.wasm` rebuilt and compared with `cmp`: `same`, `same`.
- The spike clippy run and the other two clippy runs (default, test features): exit 0.
- The workspace run with the test features: every binary `test result: ok`, 511 tests. With the spike-contract features: every binary `test result: ok`, 541 tests, so every committed spike record replays under the moved draft contract.
- `grep -c 'digest-v5\.wasm' hyalos-os/review/README.md`: `1`; `grep -c 'digest\.wasm'`: `2`.
- Context §4: `cargo xtask layout` `layout ok: 21 workspace crates`; `lines` exit 0, `hyalOS: 9794 / 12000 lines (81.6%)`; `docs` `docs ok: 194 references in 3 pages`; `review-scope` `hyalOS review scope: 50 rows agree with 3 lockfiles`; `review-package` `review package ok: 7 sections, commit under review is an ancestor of HEAD, 31 code references`; `hyalos-unsafe` `hyalOS: unsafe only in the 11 listed files, each use with a SAFETY comment`; `cargo fmt --all --check` at the root and in `hyalos-os/`: exit 0.
- After the commit: `git diff --exit-code origin/main...HEAD -- hyalos-os/guest/digest.wasm` exit 0, and `git ls-files` lists the four files (recorded in the PR's CI section below).

### KVM, by CI

CI run 46166054428 on `e0b021031de18bb4d4a0ce0f76cbdbf0463d5f7d`, the commit that holds this slice's
code: `gh run view 46166054428 --json conclusion,headSha --jq '.conclusion + " " + .headSha'` gives
`success e0b021031de18bb4d4a0ce0f76cbdbf0463d5f7d`. Both jobs ran with `HYALOS_REQUIRE_KVM: 1`, so a KVM
leg could not skip:

- `hyalos-os` (job 141043768260): all 29 `contract_tests::capsules_…` tests ok, the KVM legs of
  S-02.1.e1 to e3, S-02.3.e1, S-02.5.e1's replays, S-04.3.e1 to e5, S-06.2.e1 to e5 and S-07.4.e1 to
  e3 included; `capsules_3_make_v5_records` ignored. Its release-switches step ran S-02.7.e1's
  default column.
- `hyalos-os (spike contract)` (job 141043768277): the same 29 ok, and every committed spike record
  replays under `SpikeContract`.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Files: the callers of `read_transcript` keep their assertions | They do, and `TranscriptError` also implements `PartialEq<&str>`, as `Failure` does, so `assert_eq!(….unwrap_err(), "…")` compiles unchanged; `fixture_tests::parse_refused`, which returns a `String`, adds `.to_string()` | Kept every assertion's text | n |
| — | `forgery_tests::record_s_01_1_e1_an_unknown_version_is_refused_and_named` uses version 6 as its unknown version, not 5, and its verifier fixture case (`verify/tests/fixtures/cases/record_s_01_1_e1_…/00/record`, `expected.json`, `manifest.json`) moves to 6 by hand | Version 5 is now known; 6 keeps the test's meaning. The case was edited rather than every fixture regenerated, since regenerating re-signs them all; `local_4_2_generate` checks the case equals what the generator gives | n |
| Files: `on_both`, `:164`, becomes `pub(crate)` | It does, and its body moves to a new `pub(crate) fn on_both_with(kvm, version, wasm, inputs)`, which `on_both` calls at `CURRENT_VERSION` over its fixed inputs | The contract tests run guest bytes at version 5 over inputs of their own | n |
| — | `capsules_3_2_the_v5_digest_guest_is_committed_beside_digest_wasm` is added beside the 29 | It pins both guests' hashes in a test, beside Verify's `cmp`; the count lines are "at least" | n |
| Pattern: `spike.rs:170` calls `SpikeContract::parse` | `:177` does | See Preflight | n |

## Decisions

- `task --version 5` takes the option right after `task`: `task --version 5 <guest> <inputs>`. Any other use of `--version`, and every use in a build without `hyalos-audit/test-trust`, is the usage refusal `usage: task [--version 5] <guest> <inputs>; --version 5 needs a test-trust build`, before anything is read.
- `Contract` keeps `accepts` and `returns` as flat fields (`records`, `record_bytes`, `bytes`, `returns`), and gives `schema(id)` and `canonical()` beside `canonical_type(id)`. `DEFAULT_INSTRUCTION` is a public constant in `contract.rs`, beside `QUESTION_CEILING` and `SOURCE_CAP`.
- `read_transcript` checks the version 5 pre-pin case right after the JSON is parsed, since the version is read from it; nothing else is checked first. `ABI_2` and the pre-pin message, `PRE_PIN`, are constants in `record.rs`.
- The version 5 digest guest also gives no digest when record 0 is missing or larger than its buffer: anything but the digest contract's bytes ends the run with an empty result and no effect.
- The contract tests that read a version 5 record are built only with `test-trust`, like the generator; the rest run in every build.

## Discoveries

- `wasm32-unknown-unknown` is installed for the pinned toolchain here, and `digest.wasm` rebuilds byte for byte from the base.
- `abi_tests::on_both`'s mismatch message no longer prints the WAT, since `on_both_with` takes guest bytes.

## Blocked on

Nothing.
