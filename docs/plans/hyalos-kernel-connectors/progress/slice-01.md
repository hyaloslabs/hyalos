# Slice 1 — The chat kind is known to the contract, the generator and `EFFECTS.md`

| | |
|---|---|
| **Status** | done |
| **Issue** | #560 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-30 |

## Preflight

Checked on the branch's base, `b62ada4`. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 10448 / 12000 lines`.

| Citation | Holds |
|---|---|
| `hyalos-os/audit/src/contract.rs:32` `KINDS` is `[NOTIFY]`; `:118-132` strictly ascending | holds |
| `hyalos-os/audit/src/record.rs:17` `NOTIFY = 0` | holds |
| `hyalos-os/generate/generate.py:29` `KINDS`; `:240-252` `ASK_CHOICE`, `NOTIFY`; `:281-303` `generate` | holds |
| `hyalos-os/monitor/src/main.rs:98-113` `Mode::effect`, the live arm ignoring the kind | holds |
| `hyalos-os/monitor/src/contract_tests.rs:628` `PATHS`, length 17; `:593-749` the corpus and twin tests | holds |
| `hyalos-os/monitor/src/profile_tests.rs:93` `kvm_backend`, `:103` `gated_kvm_backend` | holds |
| `hyalos-os/audit/src/replay.rs:120` `Grants::legacy`, `:226` `pre_effect` | holds |
| `hyalos-os/monitor/tests/generate.rs:89` the members loop, `:315` the corpus agreement test | holds |
| `hyalos-os/monitor/src/live_tests.rs:1532` `v5_guest`, `:1369` `poster` | holds |
| `hyalos-os/monitor/src/abi_tests.rs:12-26` `PINNED`, `GUIDE` | holds |
| `hyalos-os/monitor/src/grants_tests.rs:410-417` the `Grants::legacy` test | holds |

## Acceptance

`/dev/kvm` opens on the executor's host, but booting a machine there crashes the VM, so no KVM test was run. S-05.4's KVM leg was only compiled here, and is proven by this PR's CI `hyalos-os` job.

| ID | How it was shown |
|---|---|
| S-05.1 | S-05.1.e1, S-05.1.e2, and the existing corpus tests `capsules_3_1_every_good_corpus_file_parses_and_every_bad_one_is_refused` and `capsules_7_1_the_generator_and_contract_parse_agree_on_the_corpus`, over the four new files |
| S-05.1.e1 | `connectors_s_05_1_e1_both_parsers_accept_the_chat_kind` (`monitor/tests/generate.rs`) |
| S-05.1.e2 | `connectors_s_05_1_e2_both_parsers_refuse_unordered_and_unknown_kinds` (same file) |
| S-05.2 (generator side) | `connectors_s_05_2_a_chat_contract_gives_a_post_that_sends_kind_1_and_checks`, on `good/touch-one`. S-05.2.e1, the second job's contract, is Slice 10's |
| S-05.3, S-05.3.e1 | `connectors_s_05_3_e1_the_triage_sdk_is_unchanged_and_checks`, `capsules_s_09_5_e1_check_passes_the_committed_triage_sdk`, and the Verify's `--check` (exit 0). `git diff --stat` of `sdk.py` is empty |
| S-05.4, S-05.4.e1, process | `connectors_s_05_4_e1_process_an_ungranted_chat_kind_is_unknown_effect`, with the same guest under a contract granting `[1]` as its control |
| S-05.4.e1, replay | `connectors_s_05_4_e1_replay_an_ungranted_chat_kind_is_unknown_effect` |
| S-05.4.e1, KVM | `connectors_s_05_4_e1_an_ungranted_chat_kind_is_unknown_effect_kvm`, the same helper on `kvm_backend`'s backend. **CI only** (`hyalos-os` job), not run here |
| S-05.6, S-05.6.e1 | `connectors_s_05_6_e1_the_chat_kind_leaves_the_pinned_abi_2_section_as_it_was` and `capsules_s_02_4_e1_both_interface_sections_hold_their_pinned_digests`. `git diff --stat` of `ABI.md` is empty |
| S-05.7, S-05.7.e1 | `connectors_s_05_7_e1_a_legacy_host_refuses_the_chat_kind` |
| S-02.3, S-02.3.e1 | `connectors_s_02_3_e1_a_seventh_key_naming_a_destination_is_no_contract`: the key first, in the middle and last; no contract, and `BadContract` as input record 0 on the process backend |
| 1.1 | `connectors_1_1_a_live_chat_effect_is_effect_failed_and_starts_no_program`: a declared live run with a stand-in program that records being started; the same run with kind `0` does start it |
| 1.2 | `connectors_1_2_effects_md_lists_exactly_the_contracts_kinds` and `connectors_1_2_a_missing_kind_or_column_is_found` (`audit/src/effects_tests.rs`) |
| 1.3 | `connectors_1_3_chat_is_a_public_member_beside_ask_and_notify` |
| 1.4 | `connectors_1_4_the_chat_kinds_corpus_files_follow_the_twin_rule` and `capsules_3_1_every_bad_corpus_file_has_a_good_twin` |

### Verify, as run by the executor

The plan's local block, unedited, under `bash -xo pipefail` with an `ERR` trap that fired for no command:

```text
s_05_1 2   s_05_2 1   s_05_3 1   s_05_4_e1_process 1   s_05_4_e1_replay 1   s_05_6 1
s_05_7 1   s_02_3 1   1_1 1      1_2 2                 1_3 1                1_4 1
kvmgate: no output
connectors_ -- --skip _kvm: audit 2 passed, task-kernel 7 passed, generate 5 passed; 0 failed
skipped: lines: none
the three named capsules_ tests: 1 passed each; --test generate: 24 passed
--check: exit 0; git diff --stat of ABI.md and sdk.py: no output
hyalOS: 10450 / 12000 lines (87.1%)
```

2 lines added, against a share of 3 and a stop at 5. At the root, `cargo fmt --all --check`, `cargo xtask layout`, `hyalos-unsafe`, `review-scope`, `review-package` and `docs` pass.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Files lists neither `monitor/src/abi_tests.rs` nor a test file in `audit` | `connectors_s_05_6_…` is in `abi_tests.rs`; 1.2's test is the new `audit/src/effects_tests.rs`, declared at the end of `contract.rs` | Design §6 puts S-05.6 in `abi_tests.rs`. `KINDS` is private, so 1.2's test is a child module of `contract` | n |
| The S-05.4 guest is built like `v5_guest`, with `live_tests.rs` among the files | `chat_guest` is in `grants_tests.rs`, built from `with_run` | `v5_guest` is private to a `test-trust` module of `live_tests.rs`; `grants_tests.rs` already has the counting source | n |

## Decisions

- `EFFECTS.md` follows the Shared contract's split of rules by slice: kind `1`'s webhook URL form and `"flags": 4` (A10), the refused characters (A17), the reply cap (B1), A6's narrower destination and A9's exact receipts are left for Slices 5 to 8, although §2.7 and §2.8 mention some of them.
- `EFFECTS.md` says in one paragraph what a live run does until the tools exist.
- The generator groups methods by the kind table's group, in kind order, so two kinds of one group would share a class.

## Discoveries

- `EFFECTS.md`'s third paragraph ("The tools named below are not in this tree yet") must change as Slices 5, 6, 7 and 8 land. No test holds it, and no slice's text names it.
- Most tests in `grants_tests.rs` and `contract_tests.rs` boot KVM inside the same test that runs the process leg, with no `_kvm` in the name. On this host only `connectors_` filters, or tests known not to call `kvm_backend`, are safe.
- Slice 7 makes `KINDS` `pub`; `effects_tests.rs` reads it as `super::KINDS` and needs no change.
