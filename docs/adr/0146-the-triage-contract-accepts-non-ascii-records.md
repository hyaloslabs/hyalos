# ADR-0146: The triage contract accepts 200 records of at most 720 bytes, measured over ASCII and non-ASCII fills

**Status:** Proposed

## Context

ADR-0139 set the triage contract's `accepts` limits from an outcome search over ASCII records only.
Its Consequences recorded the gap: the SDK walked a non-ASCII record in Python at about 60,000 fuel
per byte, so a few long non-ASCII titles could end a run `OutOfFuel` at limits the contract
declared. ADR-0145 replaced that walk with the MicroPython guest's native, strict UTF-8 check. The
plan pack `docs/plans/hyalos-guest-utf8` (its ADR-004) keeps the declared limits and requires them
to be shown to hold whatever characters the records hold: the search is run again for ASCII and for
2-, 3- and 4-byte fills, and every fill must reach the declared 720.

Each searched record is `<n>\tsecurity: `, then its fill to exactly the size tried: `a` for
`ascii`, or `é`, `一` or `😀` (fills `2`, `3` and `4`) repeated while a whole character fits,
then `a` (`hyalos-os/monitor/src/generate_tests.rs`, `filled`). Every record is valid UTF-8 and
every title is asked.

## Decision

The triage contract, `hyalos-os/tasks/triage/contract`, is unchanged. It declares `accepts` of 200
records, `record_bytes` 720 and `bytes` 144,000, and `questions` 200. This ADR supersedes
ADR-0139 as the record of those limits.

| field | limit | derivation | record hash | command |
|---|---|---|---|---|
| records | 200 | fixed at 200 until the ceiling is measured (ADR-027 of `docs/plans/hyalos-kernel-capsules`) | `f4483abb5d42a054f5afa8710f067a4a84980d7d8864ae8dd407f0dfdf23ff54` | `hyalos-os/tasks/triage/measure-accepts.sh declared 720` |
| record_bytes | 720 | min(4,096, floor(0.75 × R_max)) for the least R_max over the four fills, 2145, gives 1,608; kept at ADR-0139's 720 (ADR-004 of `docs/plans/hyalos-guest-utf8`) | `f4483abb5d42a054f5afa8710f067a4a84980d7d8864ae8dd407f0dfdf23ff54` | `hyalos-os/tasks/triage/measure-accepts.sh search` |
| bytes | 144,000 | 200 × record_bytes | `f4483abb5d42a054f5afa8710f067a4a84980d7d8864ae8dd407f0dfdf23ff54` | `hyalos-os/tasks/triage/measure-accepts.sh search` |
| questions | 200 | the provisional ceiling (ADR-027 of `docs/plans/hyalos-kernel-capsules`) | `f4483abb5d42a054f5afa8710f067a4a84980d7d8864ae8dd407f0dfdf23ff54` | `hyalos-os/tasks/triage/measure-accepts.sh declared 720` |

The record hash is `hyalos-os/evidence/contract/largest.record`'s SHA-256, the ASCII fill's
declared run on the process backend.

Each fill's R_max, and the `record_bytes` it alone would give:

- ascii: R_max 2715, record_bytes min(4096, floor(0.75 × 2715)) = 2036
- fill `2` (`é`): R_max 2145, record_bytes 1608
- fill `3` (`一`): R_max 2303, record_bytes 1727
- fill `4` (`😀`): R_max 2399, record_bytes 1799. Its declared run is
  `hyalos-os/evidence/contract/largest-wide.record`, SHA-256 `642be580c74b7408c23e222a366251676dfac0820eeecf3cb3012da97d5f527f`, from
  `hyalos-os/evidence/contract/data/largest-wide.tsv`.

R_max for a fill is the largest `record_bytes` at which the triage task's run over 200 records of
that fill, on the process backend with the stand-in model at seed 0 and the search's provisional
contract, ends `result ok 200 effects 1`. Each fill's search halves from 16,384, the guest's
`RECORD_CAP`, until a run succeeds, then bisects to the byte using only that fill's outcomes, and
runs R_max and R_max + 1 again to show the edge. Every failed step in every fill ended
`refused OutOfFuel`, never `MemoryError`: fuel binds first. Every fill's `record_bytes` is above
720, so the declared limits stand, with a wider margin than ADR-0139's 0.75. The 4,096 cap is
`MAX_QUESTION`, the host's bound on one question (`hyalos-os/audit/src/record.rs:11`).

At the declared limits, every fill ends `result ok 200 effects 1`:

- `measure-accepts.sh declared 720` runs the committed contract and SDK on the process backend
  only, writing `largest.record` (ascii, 104,872,330 fuel) and `largest-wide.record` (fill `4`,
  109,519,918 fuel). The developer's host does not run KVM (ADR-006 of
  `docs/plans/hyalos-guest-utf8`). CI's `hyalos-os` job shows KVM writes the same bytes and that
  each record replays on both backends: `committed_case` in
  `hyalos-os/monitor/src/contract_evidence_tests.rs`, for `largest` and `largest-wide`.
- The 2- and 3-byte fills' declared runs are shown on both backends by
  `guest_utf8_s_04_3_the_2_and_3_byte_fills_at_the_declared_limits_end_with_their_notification`
  and are not committed. In the search's form at 720 they used 112,781,210 and 110,984,172 fuel.
- A record of 721 bytes in any fill is refused `InputLimit` before the guest loads
  (`guest_utf8_s_04_3_e2_a_721_byte_record_in_any_fill_is_input_limit`).

The four searches' steps, each command and its output as printed by
`hyalos-os/tasks/triage/measure-accepts.sh search`:

```text
fill ascii:
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=16384 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 16384 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=8192 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 8192 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=4096 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 4096 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2048 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2048 ok
reason result ok 200 effects 1
fuel 171969578
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=3072 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 3072 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2560 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2560 ok
reason result ok 200 effects 1
fuel 194120618
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2816 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2816 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2688 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2688 ok
reason result ok 200 effects 1
fuel 199028321
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2752 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2752 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2720 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2720 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2704 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2704 ok
reason result ok 200 effects 1
fuel 199717147
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2712 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2712 ok
reason result ok 200 effects 1
fuel 199918187
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2716 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2716 failed
reason refused OutOfFuel
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2714 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2714 ok
reason result ok 200 effects 1
fuel 199962644
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2715 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2715 ok
reason result ok 200 effects 1
fuel 199946152
edge:
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2715 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2715 ok
reason result ok 200 effects 1
fuel 199946152
$ CAPSULES_FILL=ascii CAPSULES_RECORD_BYTES=2716 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2716 failed
reason refused OutOfFuel
R_max ascii = 2715
record_bytes ascii = min(4096, floor(0.75 * 2715)) = 2036
bytes ascii = 200 * 2036 = 407200
fill 2:
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=16384 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 16384 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=8192 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 8192 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=4096 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 4096 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2048 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2048 ok
reason result ok 200 effects 1
fuel 194751386
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=3072 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 3072 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2560 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2560 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2304 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2304 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2176 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2176 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2112 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2112 ok
reason result ok 200 effects 1
fuel 198237066
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2144 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2144 ok
reason result ok 200 effects 1
fuel 199955658
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2160 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2160 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2152 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2152 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2148 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2148 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2146 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2146 failed
reason refused OutOfFuel
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2145 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2145 ok
reason result ok 200 effects 1
fuel 199986002
edge:
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2145 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2145 ok
reason result ok 200 effects 1
fuel 199986002
$ CAPSULES_FILL=2 CAPSULES_RECORD_BYTES=2146 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2146 failed
reason refused OutOfFuel
R_max 2 = 2145
record_bytes 2 = min(4096, floor(0.75 * 2145)) = 1608
bytes 2 = 200 * 1608 = 321600
fill 3:
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=16384 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 16384 failed
reason refused OutOfFuel
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=8192 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 8192 failed
reason refused OutOfFuel
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=4096 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 4096 failed
reason refused OutOfFuel
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2048 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2048 ok
reason result ok 200 effects 1
fuel 186817095
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=3072 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 3072 failed
reason refused OutOfFuel
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2560 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2560 failed
reason refused OutOfFuel
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2304 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2304 failed
reason refused OutOfFuel
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2176 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2176 ok
reason result ok 200 effects 1
fuel 193511293
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2240 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2240 ok
reason result ok 200 effects 1
fuel 196865087
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2272 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2272 ok
reason result ok 200 effects 1
fuel 198535285
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2288 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2288 ok
reason result ok 200 effects 1
fuel 199357549
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2296 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2296 ok
reason result ok 200 effects 1
fuel 199669309
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2300 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2300 ok
reason result ok 200 effects 1
fuel 199795561
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2302 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2302 ok
reason result ok 200 effects 1
fuel 199853868
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2303 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2303 ok
reason result ok 200 effects 1
fuel 199857034
edge:
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2303 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2303 ok
reason result ok 200 effects 1
fuel 199857034
$ CAPSULES_FILL=3 CAPSULES_RECORD_BYTES=2304 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2304 failed
reason refused OutOfFuel
R_max 3 = 2303
record_bytes 3 = min(4096, floor(0.75 * 2303)) = 1727
bytes 3 = 200 * 1727 = 345400
fill 4:
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=16384 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 16384 failed
reason refused OutOfFuel
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=8192 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 8192 failed
reason refused OutOfFuel
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=4096 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 4096 failed
reason refused OutOfFuel
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2048 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2048 ok
reason result ok 200 effects 1
fuel 182601483
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=3072 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 3072 failed
reason refused OutOfFuel
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2560 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2560 failed
reason refused OutOfFuel
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2304 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2304 ok
reason result ok 200 effects 1
fuel 195469739
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2432 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2432 failed
reason refused OutOfFuel
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2368 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2368 ok
reason result ok 200 effects 1
fuel 198686803
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2400 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2400 failed
reason refused OutOfFuel
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2384 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2384 ok
reason result ok 200 effects 1
fuel 199494673
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2392 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2392 ok
reason result ok 200 effects 1
fuel 199776415
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2396 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2396 ok
reason result ok 200 effects 1
fuel 199890025
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2398 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2398 ok
reason result ok 200 effects 1
fuel 199959886
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2399 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2399 ok
reason result ok 200 effects 1
fuel 199949850
edge:
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2399 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2399 ok
reason result ok 200 effects 1
fuel 199949850
$ CAPSULES_FILL=4 CAPSULES_RECORD_BYTES=2400 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search
outcome 2400 failed
reason refused OutOfFuel
R_max 4 = 2399
record_bytes 4 = min(4096, floor(0.75 * 2399)) = 1799
bytes 4 = 200 * 1799 = 359800
```

The declared runs:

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

## Consequences

- The triage task's largest accepted input finishes with its result and notification whatever
  characters its records hold, and two committed records pin that: `largest.record` for ASCII and
  `largest-wide.record` for 4-byte characters. Both replay byte for byte on each backend in CI.
- ADR-0139's caveat, that long non-ASCII titles could end a run `OutOfFuel` within the limits, no
  longer holds.
- The search now runs four times as many steps. A change to the generator, the SDK, the script or
  the guest needs it run again, and `measure-accepts.sh search` exits non-zero naming any fill
  whose `record_bytes` falls below 720.
- The margin between the declared 720 and the least measured `record_bytes`, 1,608 for fill `2`,
  leaves room to raise the limits later. That is a separate decision, with its own declared runs
  and records.
