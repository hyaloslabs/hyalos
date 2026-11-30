# ADR-0139: The triage contract accepts 200 records of at most 720 bytes

**Status:** Superseded by [ADR-0146](0146-the-triage-contract-accepts-non-ascii-records.md)

## Context

The capsules plan pack (`docs/plans/hyalos-kernel-capsules`) runs the MicroPython triage task, `hyalos-os/tasks/triage/`, under a contract that states the data it accepts (its ADR-011, ADR-027, ADR-033 and ADR-037). The contract's `accepts` limits must be ones the task is shown to finish within: the largest input they allow must end with a result and its notification under `hyalos.profile/2`, 200,000,000 fuel and 4 MiB, on both backends, never `MemoryError` (S-05.2, S-05.3). `records` and `questions` are 200, the provisional question ceiling, until the ceiling is measured (ADR-027 of the pack). `record_bytes` and `bytes` come from an outcome search, not from a heap peak, since the guest's heap is never collected and fuel, not memory, may end the run first.

The search measures with every record asked: each record is `<n>\t` followed by the title `security: ` padded with `a` to exactly the size tried, so every record has a number and a title and none is counted `other` without a question (ADR-037 of the pack). The triage script's `TITLE_MAX = 4096` (`hyalos-os/tasks/triage/script.py`, equal to the digest guest's, `hyalos-os/guest/src/lib.rs:40`) clips the title it asks by UTF-8 byte length to at most 4,096 bytes at a code-point boundary.

## Decision

The triage contract, `hyalos-os/tasks/triage/contract`, declares `accepts` of 200 records, `record_bytes` 720 and `bytes` 144,000, and `questions` 200.

R_max = 960

| field | limit | derivation | kvm same record | command |
|---|---|---|---|---|
| records | 200 | fixed at 200 until the ceiling is measured (ADR-027 of the pack) | `bab5dca5219e984704a154ae97fb93250d7210f487e709da9ff913b10e94adcf` | `hyalos-os/tasks/triage/measure-accepts.sh declared 720` |
| record_bytes | 720 | min(4,096, floor(0.75 × R_max)), R_max 960 | `bab5dca5219e984704a154ae97fb93250d7210f487e709da9ff913b10e94adcf` | `hyalos-os/tasks/triage/measure-accepts.sh search` |
| bytes | 144,000 | 200 × record_bytes | `bab5dca5219e984704a154ae97fb93250d7210f487e709da9ff913b10e94adcf` | `hyalos-os/tasks/triage/measure-accepts.sh search` |
| questions | 200 | the provisional ceiling (ADR-027 of the pack) | `bab5dca5219e984704a154ae97fb93250d7210f487e709da9ff913b10e94adcf` | `hyalos-os/tasks/triage/measure-accepts.sh declared 720` |

R_max is the largest `record_bytes` at which the triage task's run over 200 such records, on the process backend with the stand-in model at seed 0, ends `result ok 200 effects 1`. The search halves from 16,384, the guest's `RECORD_CAP`, until a run succeeds, then bisects to the byte, and runs R_max and R_max + 1 again to show the edge. Every size above R_max ends `OutOfFuel`, not `MemoryError`: fuel binds first. The margin of 0.75 leaves room for inputs that cost more than the searched form. The 4,096 cap is `MAX_QUESTION`, the host's bound on one question (`hyalos-os/audit/src/record.rs:15`), which the declared limit does not reach.

The run at the declared limits, `measure-accepts.sh declared 720`, ran the committed contract on the process backend and on KVM (on the developer's KVM host, bot1, on 2026-11-28), and both wrote the same record, `hyalos-os/evidence/contract/largest.record`, whose SHA-256 is the hash in every row above.

S-05.2.e2's case, `hyalos-os/evidence/contract/data/hostile-heap-cut.tsv`, is the Python guest spike's `heap` hostile case (`spikes/438/evidence/data/hostile-heap.tsv`) with each record cut to `record_bytes`, 720 bytes, all 200 records kept. It is not the spike's bytes: the spike's records, of 4,098 to 4,100 bytes, are past this contract's `accepts`.

The search's steps, each command and its output as printed:

```
$ CAPSULES_RECORD_BYTES=16384 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 16384 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=8192 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 8192 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=4096 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 4096 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=2048 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2048 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=1024 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 1024 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=512 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 512 ok
reason result ok 200 effects 1
fuel 151595608
$ CAPSULES_RECORD_BYTES=768 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 768 ok
reason result ok 200 effects 1
fuel 178508827
$ CAPSULES_RECORD_BYTES=896 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 896 ok
reason result ok 200 effects 1
fuel 194063704
$ CAPSULES_RECORD_BYTES=960 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 960 ok
reason result ok 200 effects 1
fuel 199715780
$ CAPSULES_RECORD_BYTES=992 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 992 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=976 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 976 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=968 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 968 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=964 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 964 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=962 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 962 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=961 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 961 failed
reason refused OutOfFuel
$ CAPSULES_RECORD_BYTES=960 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 960 ok
reason result ok 200 effects 1
fuel 199715780
$ CAPSULES_RECORD_BYTES=961 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 961 failed
reason refused OutOfFuel
```

Its last three lines, `R_max = 960`, `record_bytes = min(4096, floor(0.75 * 960)) = 720` and `bytes = 200 * 720 = 144000`, give the table's limits.

The run at the declared limits:

```
$ CAPSULES_RECORD_BYTES=720 CAPSULES_BACKEND=process CAPSULES_RECORD_OUT=/work/hyalos-os/evidence/contract/largest.record cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 720 ok
reason result ok 200 effects 1
fuel 171504697
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 335 filtered out; finished in 0.09s
$ CAPSULES_RECORD_BYTES=720 CAPSULES_BACKEND=kvm HYALOS_REQUIRE_KVM=1 CAPSULES_RECORD_OUT=/tmp/tmp.hcS9giSCcs cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 720 ok
reason result ok 200 effects 1
fuel 171504697
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 335 filtered out; finished in 0.25s
kvm same record: bab5dca5219e984704a154ae97fb93250d7210f487e709da9ff913b10e94adcf
```

## Consequences

- The triage task's largest accepted input, 200 records of 720 bytes, ends with its result and notification on both backends, and `largest.record` replays byte for byte on each in CI.
- The limits are far below `MAX_QUESTION` because fuel binds: in the committed MicroPython guest, built at `MICROPY_CONFIG_ROM_LEVEL_MINIMUM`, each Python bytecode costs about 20,000 fuel, and about 100M of the 200M goes to the 200 questions whatever their size.
- The SDK skips a record that is not UTF-8 before any question (ADR-018 of the pack). The guest's `decode` checks nothing, so the SDK shows an ASCII record valid with two built-in integer operations and walks in Python only a record holding a byte of 0x80 or more, at about 60,000 fuel per byte. The limits above are measured on ASCII records, as the pack defines the largest input: a few long non-ASCII titles can end a run `OutOfFuel`, a refusal, never a wrong result. The developer accepted this limit; issue #532 tracks a guest with MicroPython's native UTF-8 check.
- The fuel a run uses moves with small changes to the SDK's bytes (one rewrite of the non-ASCII walk moved R_max from 960 to 879 before it was reverted), which the 0.75 margin is there to absorb. A change to the generator, the SDK or the script needs the search run again.
- Slice 11 lowers `records` and `questions` to the measured ceiling if it is below 200, and `bytes` to that many times `record_bytes`, re-pinning `largest.record`.
