# Slice 4 — The declared runs, `largest-wide.record` and ADR-0146

| | |
|---|---|
| **Status** | done |
| **Issue** | #554 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-29 |

## Preflight

The base is `origin/main` at `7cde80d`, with Slice 3 merged. No other ADR has taken 0146.

| Citation | Holds |
|---|---|
| `hyalos-os/tasks/triage/measure-accepts.sh:81-127` (`declared`, `input`) | The contracts hold. Slice 3's edits moved them lower (`declared` and `input` follow `search`) |
| `hyalos-os/monitor/src/contract_evidence_tests.rs:158-208` (`CASES`), `:261-278` (`committed_case`), `:362-377` (`capsules_s_05_2_e1`) | The contracts hold. Slice 3's added test moved them about 10 lines lower |
| `hyalos-os/monitor/src/contract_tests.rs:800-840` (`ADR_0139`, `adr_limit`, `capsules_8_3`) and `:986` (`capsules_11_2`'s count of 8) | yes |
| Slice 3's fill builder (`generate_tests.rs`, `filled`) and its search output (`progress/slice-03.md`) | yes: every fill's `record_bytes` is at least 720 |
| `/dev/kvm` does not open read-write for the executor | yes (`test -r /dev/kvm && test -w /dev/kvm` gives 1) |

## Acceptance

| Id | How it was shown |
|---|---|
| **S-03.1** (the ninth record) | `largest-wide.record` names the committed guest. `guest_utf8_s_04_3_e1_…` runs it through `committed_case`, which writes the same bytes and replays them on the process backend and, where KVM is usable, on KVM. `capsules_11_2` now expects 9 records under `evidence/contract/` and replays all nine. It passed locally, with the KVM legs skipped. CI's `hyalos-os` job runs them |
| **S-04.3** | All four fills end `result ok 200 effects 1` at 200 × 720. ascii is `capsules_s_05_2_e1` (`largest.record`), fill `4` is `guest_utf8_s_04_3_e1_…` (`largest-wide.record`), and fills `2` and `3` are `guest_utf8_s_04_3_the_2_and_3_byte_fills_…`, one run per fill and backend, not committed. `largest.record` stays the ASCII fill from `largest.tsv` |
| S-04.3.e1 | `guest_utf8_s_04_3_e1_…`, on the process backend locally and on KVM in CI |
| S-04.3.e2 | `guest_utf8_s_04_3_e2_a_721_byte_record_in_any_fill_is_input_limit`: one 721-byte record in each fill is `Err(InputLimit)` on each available backend |
| **S-04.4** | ADR-0146 holds the whole table: one row per field, with limit, derivation, `largest.record`'s hash and command. Each fill's R_max sits outside the rows, with `largest-wide.record`'s hash beside fill `4`'s. It also holds the four searches' output and the declared runs' output, and supersedes ADR-0139. ADR-0139 changes only its Status line and README row, in the last commit |
| S-04.4.e1 | `capsules_8_3_the_triage_contract_matches_adr_0146` reads ADR-0146 through `adr_limit` and passes |
| S-04.4.e2 | `git diff origin/main...HEAD -- docs/adr/0139-…` shows only `-**Status:** Accepted` and `+**Status:** Superseded by [ADR-0146](0146-the-triage-contract-accepts-non-ascii-records.md)`. The per-commit loop is under **ADR status by commit** below |
| **S-04.5** | The contract and `sdk.py` are unchanged (`git diff --exit-code origin/main...HEAD -- hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py` gives 0) |
| S-04.5.e1 | As above |
| S-04.5.e2 | `python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py` gives 0 |
| **S-05.2** (ADR-0146 and ADR-0139) | ADR-0146 is Proposed in its Status line and README row on every commit but the last. In the last commit, ADR-0146 is Accepted in both, and ADR-0139 is `Superseded by [ADR-0146](…)` in both |
| **4.1** | `measure-accepts.sh input 200 720 <out> 4` wrote a `.tsv` that is `largest-wide.tsv` byte for byte (the committed file is that output). `guest_utf8_s_04_3_e1_…` checks each record against the Rust builder, `filled(n, 720, Fill::Four)`. `😀` occurs 35209 times. Fills `2` and `3` give 70609 `é` and 47009 `一`. With no fill, `input` gives `largest.tsv` byte for byte. An unknown fill, `5`, exits 1 |
| **4.2** | `measure-accepts.sh declared 720` ran no KVM leg and wrote both records on the process backend, printing each SHA-256 (output below). `largest.record` is byte-for-byte Slice 2's (`git diff --exit-code origin/main -- …/largest.record` gives 0). A second run rewrote both records to the same bytes |
| **4.3** | `capsules_8_3_the_triage_contract_matches_adr_0146` and `capsules_11_6_the_contracts_match_adr_0146` keep their test-id prefixes and pass. `capsules_11_6` changes only the ADR number in its name and doc comment. `grep -c '0139-the-triage-contract-accepts' hyalos-os/monitor/src/contract_tests.rs` gives 0 |

The `guest_utf8_s_04_` listing has 3 tests, and the ignored listing has 0.

### The declared runs

```text
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=720 CAPSULES_BACKEND=process CAPSULES_RECORD_OUT=$PWD/hyalos-os/evidence/contract/largest.record cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 720 ok
reason result ok 200 effects 1
fuel 104872330
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 376 filtered out; finished in 0.05s
largest.record f4483abb5d42a054f5afa8710f067a4a84980d7d8864ae8dd407f0dfdf23ff54
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=720 CAPSULES_BACKEND=process CAPSULES_RECORD_OUT=$PWD/hyalos-os/evidence/contract/largest-wide.record cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 720 ok
reason result ok 200 effects 1
fuel 109519918
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 376 filtered out; finished in 0.05s
largest-wide.record 642be580c74b7408c23e222a366251676dfac0820eeecf3cb3012da97d5f527f
```

In the search's form at 720, under the provisional contract, fills `2` and `3` used this fuel. These are the source of ADR-0146's figures, and no limit depends on them:

```text
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=720 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 720 ok
reason result ok 200 effects 1
fuel 112781210
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=720 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 720 ok
reason result ok 200 effects 1
fuel 110984172
```

### ADR status by commit

The Verify's loop over `origin/main..HEAD`, run on the first push (`1f41c71`, `cd91f25`):

```text
1f41c71 [0146: **Status:** Proposed Proposed |] [0139: **Status:** Accepted | Accepted |]
cd91f25 [0146: **Status:** Accepted Accepted |] [0139: **Status:** Superseded by [ADR-0146](0146-the-triage-contract-accepts-non-ascii-records.md) | Superseded by [ADR-0146](0146-the-triage-contract-accepts-non-ascii-records.md) |]
```

Review asked for changes after `cd91f25`. As in Slice 2, the fix commit sets ADR-0146 back to Proposed and ADR-0139 back to Accepted, and a final commit accepts and supersedes again. The loop over the final head is in the PR's review comment.

### S-04.4 dry run

I read ADR-0146 against `design.md` §2's Successor ADR row. It has the four field rows (`records`, `record_bytes`, `bytes`, `questions`), each with limit, derivation, `largest.record`'s process-backend hash and command, in ADR-0139's column form. Each fill's R_max is outside the rows, and `largest-wide.record`'s hash sits beside fill `4`'s. It holds Slice 3's whole search output and the declared runs, and says that it supersedes ADR-0139. `adr_limit` finds one row per field.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Preflight line ranges (`measure-accepts.sh:81-127`, `contract_evidence_tests.rs:158-208`, `:261-278`, `:362-377`) | Each range is lower after Slice 3's additions | Slice 3 edited the same files. The cited code is unchanged | n |
| ADR-0139's table column `kvm same record` | ADR-0146 names it `record hash` | The hash is the process backend's. CI's `committed_case` shows KVM writes the same bytes, since no local KVM leg runs (ADR-006) | n |
| The declared output's commands | ADR-0146 and this file show the record path as `$PWD/hyalos-os/…` | The run printed the executor's absolute checkout path | n |
| S-05.2: Accepted only in the last commit | `cd91f25` accepted ADR-0146 before review asked for changes. The fix commit returns both ADRs' statuses, and the final commit sets them again | ADR-007: a change after acceptance goes in a new commit, and the Accepted change moves to a final commit. History was not rewritten | n |
| The Files list | `CLAUDE.md`'s `hyalos-os/` row also names ADR-0145 and ADR-0146 | It maps code to the ADRs that own it | n |

## Decisions

- `input` refuses an unknown fill (`input: fill 5 is not ascii, 2, 3 or 4`) before writing anything.
- `declared` removes each record before its run and fails if the run wrote none, so a stale record is never kept.
- ADR-0146's file name is `0146-the-triage-contract-accepts-non-ascii-records.md`, the plan's example.
- Slice 3's review noted that `declared` inherited `CAPSULES_FILL` from the shell. It now passes `CAPSULES_FILL=ascii` and `CAPSULES_FILL=4` explicitly.

## Discoveries

- At 720 the 4-byte fill costs 109,519,918 fuel against ASCII's 104,872,330, about 4% more. Fuel at the declared limits is near half the 200,000,000 budget for every fill.
- Locally, every KVM leg skipped (`/dev/kvm` is not usable). The KVM half of S-03.1, S-04.3 and S-04.3.e2 is CI's `hyalos-os` job.
