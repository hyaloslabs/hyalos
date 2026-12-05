# Slice 3 — Cedar admits a program only when the operator signed it

| | |
|---|---|
| **Status** | done |
| **Issue** | #590 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `5128dad`.

| Citation | Holds? |
|---|---|
| `core/policy/src/shipped.rs:27-62` `Action` (13 actions), `ALL`, `DECISIONS` (1, `ReleaseIssue`) | Holds (`Action` at 27, `DECISIONS` at 62) |
| `core/policy/src/shipped.rs:206-218` the vocabulary test, which asks every action but a decision as a capability | Holds (206) |
| `core/policy/src/shipped.rs:132` `PolicyRequest`; `core/policy/src/cedar.rs:129` `judge_request` | Holds |
| `core/policy/policies/schema.cedarschema:25-30` `Facts` (`approved`, `subscription_token`, `writers_only`), `:77` `release_issue` | Holds |
| `core/policy/policies/baseline.cedar:27-34`, the `release_issue` and irreversible rules; the baseline cannot be removed (`:1-4`) | Holds |
| `core/policy/tests/shipped.rs:114` the set test | Holds |
| `core/hyalos/src/github.rs:77-108` `permissions_for`, an exhaustive `match` with the `ReleaseIssue` arm at 102 | Holds |
| `core/engine/src/engine.rs:932` `release_issue_by_policy`, `approved: false` at `:938-953` | Moved: at 959, `approved: false` at 986, after Slice 2's additions. Same shape |
| `core/engine/src/engine.rs:1145` `Engine::policies` | Moved: at 1248. Same behaviour |
| `crates/policy-proof/src/lib.rs:24` properties, `tests/proofs.rs:21` their test, `:75` `rules.len()` of 6 | Holds (`Property` at 24, `PROPERTIES` at 32; the test at 21; `rules.len()` at 75) |
| Slice 2: `State::programs()` holds the latest decision per program, with `stands` | Holds (`core/engine/src/state.rs:516`) |
| Trusted core at `5128dad`: 28,837 counted lines | Holds (by the same rule as `cargo xtask lines`) |

The moved line numbers touch no Contract.

## Acceptance

No `cargo` build, test, clippy or xtask command was run on the developer's host, because compiling crashes the WSL VM. Only `cargo fmt --all` (rustfmt) ran. Every Verify command, and the claim that each test below passes and none skips, has this PR's CI run as its evidence. CI's `policy proofs` job runs the cvc5 proof with `HYALOS_REQUIRE_CVC5=1`. The line count below was made by a script that reimplements `cargo xtask lines`' rule: non-blank, non-`//` lines before the first unindented `#[cfg(test)]` in `core/*/src/*.rs`, and the same rule, without the test cut, for `.cedar` and `.cedarschema` files under `core/`.

`$IDS` for Verify rule 1: `engine_s_02_1 engine_s_02_1_e1 engine_s_02_2 engine_s_02_2_e1 engine_s_02_4 engine_s_02_4_e1 engine_s_02_4_e2 engine_s_02_5 engine_s_02_5_e1 engine_s_02_6 engine_s_02_6_e1 engine_3_1 engine_3_2 engine_3_3 engine_3_4`. S-02.7 and S-02.7.e1 are proved by Verify lines 6 and 7 (the existing manifest test and the `git diff`). A new test for S-02.7 is added anyway.

| ID | How it is shown |
|---|---|
| S-02.1, S-02.1.e1 (policy side) | `core/engine/tests/os_admission.rs`: `engine_s_02_1_e1_policy_side_a_signed_program_whose_kind_the_policy_allows_is_admitted`. A signed program with `may_touch` `[1]` is `Admitted` under a permit of `run_program`, a permit by `resource.name`, and a permit of `Action::"routine"` |
| S-02.2, S-02.2.e1 (policy side) | `engine_s_02_2_e1_policy_side_a_program_no_one_signed_is_unsigned`. `Unsigned` for `[]`, `[0]` and `[1]`. Another program's signature does not sign it |
| S-02.4, S-02.4.e1 | `engine_s_02_4_e1_a_signed_program_whose_kind_the_policy_forbids_is_forbidden_os_policy_forbids`. A forbidden kind, or a kind no permit covers, gives `Forbidden(os.policy_forbids)` |
| S-02.4.e2 | `engine_s_02_4_e2_an_empty_may_touch_asks_about_no_kind`. Every `effect.*` is forbidden, and `[]` is still `Admitted` while `[0]` is not. With no kind, the result still depends on the signature (`Unsigned`) and on the rest of the policy (the baseline alone gives `Forbidden(os.policy_forbids)`) |
| S-02.5, S-02.5.e1 (unit level) | `engine_s_02_5_e1_engine_side_a_permit_all_policy_still_holds_an_unsigned_or_revoked_program`: under `permit (principal, action, resource);` an unsigned program, and a revoked one, is `Unsigned` for every `may_touch`. `core/policy/tests/shipped.rs`: `engine_s_02_5_e1_policy_side_a_permit_all_policy_still_forbids_an_unsigned_program`. Cedar denies `run_program` without `approved` for every target, also when an operator rule carries the baseline rule's `@id`. The case "a program no one signed" is also in `each_baseline_rule_forbids_what_it_says_whatever_the_operator_permits` |
| S-02.5.e1 (proof level) | `crates/policy-proof/src/lib.rs`: the property "no hyalOS program runs unless the operator's decision on it stands". `every_property_holds_for_every_action` runs it for every action, and `the_properties_fail_for_a_baseline_that_lacks_the_rule` now removes each of 7 rules. Shown by CI's `policy proofs` job (cvc5, `HYALOS_REQUIRE_CVC5=1`). No new test was added to `tests/proofs.rs`: a test there that never skips would fail CI's main test job, which has no cvc5 |
| S-02.6, S-02.6.e1 (policy side) | `engine_s_02_6_e1_policy_side_who_wrote_the_data_records_is_not_asked`. `admit_program` takes only the program digest and the kinds. Every request is for a tainted job with `writers_only` false, and a signed program is `Admitted` under a policy that forbids `run_program` unless exactly that holds. The same digest is admitted again over fresh data |
| S-02.7 | `git diff --exit-code "$(git merge-base HEAD origin/main)" -- core/types/tests/manifest.rs core/types/src/manifest.rs` prints nothing: neither file is changed. Also `engine_s_02_7_policy_side_no_manifest_can_name_run_program` in `core/policy/tests/shipped.rs`: the capability vocabulary does not hold `run_program`, and no field is asked as it |
| S-02.7.e1 | `cargo test -p hyalos-types --locked --test manifest`, unchanged, in CI |
| 3.1 | `core/policy/tests/shipped.rs`: `engine_3_1_run_program_is_the_fourteenth_action_and_the_second_decision`. The existing set test (`:114`) and tier test take `RunProgram` too |
| 3.2 | `core/policy/src/cedar.rs` (unit): `engine_3_2_the_program_rule_changes_no_request_but_run_program`. Under every operator permit, the baseline with the new rule cut off and the shipped baseline give the same verdict for every other action over all 256 combinations of the facts, and differ only on an unsigned `run_program`. Every existing policy and engine test is unchanged except the baseline id list and its count, and passes in CI |
| 3.3 | `core/hyalos/src/github.rs` (unit): `engine_3_3_permissions_for_refuses_run_program_as_it_refuses_release_issue` |
| 3.4 | `core/engine/tests/os_admission.rs`: `engine_3_4_policies_that_do_not_load_forbid_os_policy_unavailable_and_write_nothing`. A stored policy that no longer validates gives `Forbidden(os.policy_unavailable)`, signed or not. The run's half (the job ends `failed os.policy_unavailable`) is Slice 6's |

Every `admit_program` call in `os_admission.rs` goes through a helper that checks the log's rows and the state are the same after the call (C16: it writes nothing).

Trusted core: 53 counted lines added, so 28,890 in all, within this slice's ceiling of 28,894. Of these, `hyalos-policy` has 9: 4 in `shipped.rs`, 2 in the schema and 3 in the baseline. `hyalos-engine` has 43 (`Admission` and `admit_program`), and `hyalos` has 1 (the `permissions_for` arm). CI's `cargo xtask lines` is the binding count.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI's run is the evidence for every `cargo` line | Compiling crashes the developer's WSL VM | n |
| C16 `admit_program(&self, program, may_touch)` with no type given for `may_touch` | `may_touch: &[u32]` | C10 gives at most one kind, 0 or 1. A slice makes "empty" and "one kind" the same call | n |
| S-02.5.e1 at the proof level as a new test | A new `Property` in `PROPERTIES`, run by the existing `every_property_holds_for_every_action`. No new function in `tests/proofs.rs` | A test there that does not skip without cvc5 fails CI's workspace test job, which has none (Verify rule 4 forbids the skip) | n |
| Repository ADR set Accepted in the PR's last commit | Left **Proposed** | Setting it Accepted is the operator's step at merge | n |

## Decisions

- **Order of checks.** `admit_program` loads the policy first, so a policy that does not load is `Forbidden(os.policy_unavailable)` for a signed or unsigned program alike (fail closed). It then reads whether the decision stands and asks Cedar about `program`, then each kind, with `approved` set to that. A program that does not stand is `Unsigned` at the first answer, whatever Cedar said, so even a baseline with a typo cannot admit it (design P7).
- **An unknown verdict** (a policy that errors as it evaluates) is `Forbidden(os.policy_unavailable)`, not `os.policy_forbids`. Both end the job `failed`.
- **The rule's place.** `baseline.program_needs_signature` is the last baseline rule, so the ids of the other six keep their positions.
- **The ADR's number** is 0149, the next free one on this base. A sibling that takes it first makes this one renumber on rebase (plan, Repository ADRs).

## Discoveries

- For Slice 6: `Admission` is exported from `hyalos_engine`. `Unsigned` comes before any kind is asked, so a held program tells the operator nothing about its kinds until it is signed.
- For Slices 4 and 9 (the operations page, R5): an operator policy needs `permit (principal, action == Action::"run_program", resource);`, or a `resource.name` test naming `program` and each `effect.<kind>`, or a permit of `Action::"routine"`. Otherwise a signed program is `Forbidden(os.policy_forbids)`.
- The ceiling leaves 4 counted lines. Later slices must count against 28,890, not the estimate.
