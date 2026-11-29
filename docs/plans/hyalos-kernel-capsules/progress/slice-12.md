# Slice 12 — Remove the spike rig

| | |
|---|---|
| **Status** | done |
| **Issue** | #519 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-29 |

## Preflight

Base: `12fedb0` (Slice 11 merged).

| Citation | Holds? |
|---|---|
| Contracts: none new; design.md §1's `Spike rig` row is what this slice deletes; §2.4, `profile_for` knows no `hyalos.spike/` name | Holds: after this slice `KNOWN` is profiles 1 and 2 only, and `profile_for` needs no spike filter |
| `git grep -l "spike-contract\|spike-profile-2" -- hyalos-os .github/workflows` | Differs, not a contract: `runner.rs`, `abi_tests.rs` and `runner_tests.rs` no longer name either feature (earlier slices removed their uses); the rest of the plan's list holds, and no other file names them |
| `hyalos-os/monitor/src/main.rs:1029-1030`, `spike_evidence_tests.rs`'s module line | Moved to `:1107-1109`, the same lines |
| `spike_tests.rs` `mod with_the_feature` at `:81-553`, `python_s_01_4_e1` at `:58`, its gate at `:56` | Moved: the block is `:101-596`, the test `:78`, its gate `:76`; the 19 tests are the plan's 19 |
| `spike_evidence_tests.rs:421-480` (`leb`, `read_leb`, `with_leaked_import`) | Moved to `:481-543`, unchanged |
| `spike::inputs` (`spike.rs:69`) | Exists; unused after this slice, deleted with the file |
| `hyalos-os/audit/src/replay.rs:429`, `ReplayDiverged` for an unknown profile | At `:489` (`profile_for(…).map_err(|_| Reason::ReplayDiverged)`) in `execute_with`, which `replay_with` calls; same behaviour |
| `audit/src/lib.rs:12-13`, the gated `mod` lines | At `:18-19` and `:32-33` |
| `.github/workflows/ci.yml:186`, `:197`, `:220-223`, `:339-372` | At `:186`, `:197`, `:219-223` and `:349-389`, the same lines |
| ADR-0136 and ADR-0137 `:3` read `**Status:** Accepted`; README rows `:152`, `:153` | Hold |
| ADR 0138's file is `docs/adr/0138-hyalos-abi-2-and-record-version-5.md` | Holds; Slice 2 recorded no other number |
| `hyalos-os/review/scope.toml` names a removed feature | No: no row names `spike-contract` or `spike-profile-2`, so it is unchanged |
| `hyalos-os/audit/tests/no_spike_profile.rs` gate | Was `not(any(test-trust, spike-contract))`; now `not(feature = "test-trust")` |

## Acceptance

| ID | How it was shown |
|---|---|
| S-01.2 (e2 side) | `contract_evidence_tests::capsules_s_01_2_e2_the_triage_record_v5_replays`: `evidence/contract/seed-0.record` reads, is in its written form, and replays on each backend. `capsules_s_01_2_e2_the_triage_record_v5_tampered`: one hex digit of `answers[0].question_sha256` changed, the record still parses, and replay ends `ReplayDiverged` on each backend. Process legs passed here; KVM legs by CI (below) |
| S-04.5.e1 | `profile_tests::capsules_s_04_5_e1_a_record_naming_spike_2_is_an_unknown_profile`: `profile_for(4 or 5, "hyalos.spike/2")` is `unknown profile hyalos.spike/2`, `read_transcript` of the triage record renamed to it gives the same, and `replay_with` ends `ReplayDiverged` with its `run` closure never called. Passed in the default build and under T |
| S-04.5.e2 | `profile_tests::capsules_s_04_5_e2_a_record_naming_profile_2_is_read_as_before`: the triage record names `hyalos.profile/2`, `profile_for` gives `PROFILE_2`, and it replays in process. Passed in the default build and under T |
| 12.1 | `git grep -n "spike-contract\|spike-profile-2" -- hyalos-os .github/workflows`: no output, exit 1 |
| 12.2 | The workspace test run under T: 27 test binaries, each `test result: ok`, with no spike build. The contract-evidence harness (Slice 8) is among them, and every version 1 to 5 pin and golden report passed unchanged. KVM legs by CI |
| 12.3 | In the last commit: both Status lines and both README rows read `Superseded by [ADR-0138](0138-hyalos-abi-2-and-record-version-5.md)`, and nothing else in either ADR changed. Verify's four ADR lines: below |
| 12.4 | `contract_evidence_tests::capsules_12_4_the_micropython_guest_imports_only_the_abi_2_calls`: `wasmi`'s reader lists exactly `hyalos.read`, `infer`, `effect` and `return`, all functions; the guest exports `run` and `memory`; on KVM, seed 0's triage inputs end `result ok 40 effects 1` under `hyalos.profile/2`. KVM leg by CI |
| 12.5 | `contract_evidence_tests::capsules_12_5_a_micropython_guest_with_one_more_import_is_refused`: the guest with `env.leak` added has 5 imports, and loading it on seed 0's inputs is `BadImport` on the process backend and on KVM. Runs only where KVM is usable, so by CI |
| S-01.4.e1 (moved) | `spike_tests::capsules_s_01_4_e1_every_micropython_case_is_listed_both`, now in every build: 12 MicroPython rows, 8 hostile, each `both`, each result names a committed record, the refused one none, and no `process-only: micropython` line. Passed in the default build |

Verify, run here without `/dev/kvm` (the `HYALOS_REQUIRE_KVM=1` runs are CI's, below):

```
$ cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
exit 0; 27 lines "test result: ok", none FAILED
$ ... -- --list capsules_ | grep -c ': test$'
170        (at least 164)
$ ... -- --list capsules_s_04_5 | grep -c ': test$'
2
$ ... -- --list capsules_s_01_4_e1 | grep -c ': test$'
1
$ ... -- --list capsules_s_01_2_e2 | grep -c ': test$'
2
$ ... -- --list capsules_12_4 capsules_12_5 | grep -c ': test$'
2
$ ... -- --list capsules_s_03_2_e2 | grep -c ': test$'
1
$ (the six-ID loop)
every ID listed
$ ... -- --list --ignored capsules_ | grep -c ': test$'
4
$ git grep -n "spike-contract\|spike-profile-2" -- hyalos-os .github/workflows
(no output, exit 1)
$ git ls-files hyalos-os/monitor/src/spike.rs hyalos-os/audit/src/spike_contract.rs
(no output)
```

The default-build steps CI runs, here:

```
$ cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
test result: ok. 1 passed; ok. 1 passed; ok. 2 passed
$ cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches
test result: ok. 7 passed
$ cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel -- capsules_s_04_5 python_s_01_4_e1 capsules_s_01_4_e1
test result: ok. 4 passed
```

Context §4: `cargo fmt` (workspace, kernel image, guest) clean; both clippy runs and the kernel
image's two clean; the attest builds, `forging-notary`, `free-text-ask` and the test-trust
`hyalos-verify` built; `cargo xtask lines` (hyalOS 10,438 / 12,000), `hyalos-unsafe` (11 files),
`docs` (194 references), `layout` (21 crates), `review-scope` (50 rows, 3 lockfiles) and
`review-package` (7 sections, 31 references) each exit 0.

## KVM, by CI

The pull request's CI run on `ed2d051` (the code and progress commits):

```
$ gh run view 46310976403 --json conclusion,headSha --jq '.conclusion + " " + .headSha'
success ed2d051900adb8772f52a938dd816ccd3c0817bc
$ git rev-parse HEAD   (on the pushed branch, before this commit)
ed2d051900adb8772f52a938dd816ccd3c0817bc
```

In its `hyalos-os` job (141497083690), every test step ran with `HYALOS_REQUIRE_KVM: 1` (3
steps): 31 lines `test result: ok`, no `FAILED`, no `skipped:`. Among them, each on both backends
where it runs one:

```
test contract_evidence_tests::capsules_12_4_the_micropython_guest_imports_only_the_abi_2_calls ... ok
test contract_evidence_tests::capsules_12_5_a_micropython_guest_with_one_more_import_is_refused ... ok
test contract_evidence_tests::capsules_s_01_2_e2_the_triage_record_v5_replays ... ok
test contract_evidence_tests::capsules_s_01_2_e2_the_triage_record_v5_tampered ... ok
test profile_tests::capsules_s_04_5_e1_a_record_naming_spike_2_is_an_unknown_profile ... ok
test profile_tests::capsules_s_04_5_e2_a_record_naming_profile_2_is_read_as_before ... ok
```

The `hyalos-os (spike contract)` job no longer exists, so this one job proves 12.2 with no spike
build. This commit changes only documentation.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| 12.4, 12.5 and S-01.2.e2's tests run "in a default build" in `contract_evidence_tests.rs` | They are in that file, which opens `#![cfg(feature = "test-trust")]` (Slice 8), so they build under T, without any spike feature, as the plan's Verify runs them | The plan's Verify lists them under T; lifting the file's gate would touch every Slice 8 test. S-04.5's tests, in `profile_tests.rs`, also pass in a build with no feature at all | n |
| 12.5's test runs on KVM | It runs on the process backend and on KVM, and returns early without KVM, as `python_s_04_4_e2` did | Kept from the test it replaces | n |
| Files lists `runner.rs`, `abi_tests.rs`, `runner_tests.rs` | Not changed: they name neither feature at this base | Earlier slices removed their uses (Preflight) | n |
| Files does not list `CLAUDE.md` | Its `hyalos-os/` row no longer names the spike check behind `spike-contract`, its `ci.yml` row no longer names the spike job, and ADRs 0136 and 0137 leave both rows' ADR columns | The rows describe code this slice deletes | n |
| Files does not list `monitor/tests/release_switches.rs`'s helpers | `python_1_5_spike_task_equals_record_task` and `python_4_2_a_spike_profile_runs_only_on_its_own_image` (both behind `spike-contract`) are deleted; `python_s_01_4_a_default_build_has_no_spike_command_and_ignores_its_variable` stays, now asserting the refusal in every build; `built_kernel_with` folds into `built_kernel`, its only caller | They test the commands and image this slice deletes; the default-build test still holds | n |
| — | `on_backend` (`main.rs`) no longer reads the kernel image's profile: a KVM run proceeds only for a profile with `CURRENT`'s settings, as a default build already did | `image_profile` only differed in a spike build | n |
| `spikes/438/README.md` names `run.sh` | The scripts are `hostile.sh`, `measure.sh`, `kernel.sh`, `micropython/run.sh` and `monty/run.sh`; the note names those | There is no top-level `run.sh` | n |

## Decisions

- The `floats` field stays in `Profile`: profiles 1 and 2 pin it `false`, and the pin test holds
  every field.
- `profile_for`'s version 5 arm drops its `hyalos.spike/` filter: no build knows such a name, so
  the lookup alone refuses it. Its comment says so.
- S-04.5's tests use the committed version 5 triage record and the MicroPython guest, so e1's
  replay reaches the profile lookup past the guest-hash check, and e2 replays a real record.
- `python_s_01_4_e2`'s doc no longer says "with or without the feature".

## Discoveries

- `wasmi/deterministic` was turned on only by the spike features; no default build used it, so
  removing it changes no default build's behaviour or lockfile.
- The required checks on `main` are `build, lint, test`, `dependency audit` and `policy proofs`;
  `hyalos-os (spike contract)` was never one, so deleting the job needs no ruleset change.
