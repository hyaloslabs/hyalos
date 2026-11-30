# Slice 3 — The four-fill `accepts` search

| | |
|---|---|
| **Status** | done |
| **Issue** | #553 |
| **PR** | #558 |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-29 |

## Preflight

The base is `origin/main` at `bdd39b7`, with Slice 2 merged.

| Citation | Holds |
|---|---|
| `hyalos-os/tasks/triage/measure-accepts.sh:29-79` (`step` and `search`: halve from 16384, bisect, edge check, `record_bytes` arithmetic at `:74-77`) | yes |
| `measure-accepts.sh:129-134` (the command dispatch) | yes |
| `hyalos-os/monitor/src/contract_evidence_tests.rs:43-49` (`padded`) | yes |
| `contract_evidence_tests.rs:96-148` (`capsules_make_accepts_search`; `CAPSULES_BACKEND` panics `CAPSULES_BACKEND {other}` at `:106-112`; the `ok` literal at `:135-136`) | yes |
| `contract_evidence_tests.rs:20-22` (`PROVISIONAL`: the const is at `:23`, as the round 2 cold reader noted) | partly; not a contract difference |
| `/dev/kvm` does not open read-write for the executor | yes |

## Acceptance

| Id | How it was shown |
|---|---|
| **S-04.1** | `hyalos-os/tasks/triage/measure-accepts.sh search` on the process backend, stand-in model, seed 0, with the provisional contract: one search per fill, each from 16384. Output below |
| S-04.1.e1 | Every fill's `ok` steps end `result ok 200 effects 1`, and only those count toward its R_max: ascii 2715, `2` 2145, `3` 2303, `4` 2399 |
| S-04.1.e2 | Each fill's bisection uses only its own outcomes. For example, 2560 is `ok` for ascii, but `failed` for fills `2`, `3` and `4`, whose searches then go lower. Seen in the real output, and in the stub dry run below, where fill `4` fails above 980 while ascii and fill `2` pass to 1000 |
| S-04.1.e3 | Every `failed` step prints its `reason`: all 36 are `refused OutOfFuel` (prd A8: fuel binds, never the heap). The stub dry run gave fill `3` a `MemoryError` reason above 990: those steps printed it, counted as failed, and its R_max was 990. `ok` only on the exact literal is unchanged (`contract_evidence_tests.rs:135-136` on the base, `:141-142` after this change) |
| **S-04.2** | `record_bytes` = `min(4096, floor(0.75 × R_max))`: ascii 2036, `2` 1608, `3` 1727, `4` 1799, every one at least 720. The declared limits stay `record_bytes` 720 and `bytes` 144,000, and `records` and `questions` stay 200. The search exited 0 |
| S-04.2.e1 | Every fill's R_max is at least 960 (the least is fill `2`, 2145) |
| S-04.2.e2 | `measure-accepts.sh derive 959` printed `record_bytes = min(4096, floor(0.75 * 959)) = 719`, then `measure-accepts: record_bytes 719 is below the declared 720`, exit 1 |
| **3.1** | `generate_tests::guest_utf8_3_1_the_fill_builder_gives_each_fill_exactly_its_size`: for each fill, `n` 1, 10 and 100 and sizes 1, 11, 12, 13, 14, 720, 721 and 16384, the record is exactly the size, valid UTF-8, and equals an oracle written apart from the builder (prefix, `floor((size − prefix) / k)` copies, then `a`). The test asserts that remainders 0, 1, 2 and 3 all occur (`n` = 10 at 720 leaves 3 in fill `4`). `contract_evidence_tests::guest_utf8_3_1_the_ascii_fill_is_padded`: `ascii` equals `padded`. Slice 2's S-02.2.e5 test now calls `filled(1, 720, Fill::Four)` and still passes |
| **3.2** | `fill_from`, one pure function, is called by `capsules_make_accepts_search`. `guest_utf8_3_2_no_fill_is_ascii`: no value is `ascii`, and each name maps to its fill. `guest_utf8_3_2_an_unknown_fill_panics`: `#[should_panic(expected = "CAPSULES_FILL 5")]`. `CAPSULES_FILL=5 CAPSULES_RECORD_BYTES=720 cargo test … capsules_make_accepts_search` exited 101, and its output holds `CAPSULES_FILL 5` |
| **3.3** | `measure-accepts.sh derive 960` printed `record_bytes = min(4096, floor(0.75 * 960)) = 720`, exit 0 |

### ASCII R_max against ADR-0139

ADR-0139 measured an ASCII R_max of 960 under the old guest and SDK. Under the new guest and SDK it is 2715. The cause is Slice 2's change. The old SDK's ASCII fast path, `int.from_bytes(data) & int.from_bytes(b"\x80" * len(data))`, built and ANDed two record-sized arbitrary-precision integers per record. It is gone, replaced by one native decode. A measurement corroborates it: Slice 2's re-recorded `largest.record` (200 × 720 ASCII) already fell from 171,504,697 to 104,872,330 fuel. No value is below 960, so no stop applies.

### The stub dry run

A stub `cargo` in a scratch directory read `CAPSULES_FILL` and `CAPSULES_RECORD_BYTES` and printed the three lines `step` parses. `ascii` and fill `2` ended `ok` up to 1000 bytes. Fill `3` ended `failed` with `result error MemoryError effects 0` above 990. Fill `4` ended `failed` with `refused OutOfFuel` above 980. `PATH="$stub:$PATH" hyalos-os/tasks/triage/measure-accepts.sh search` printed `R_max ascii = 1000`, `R_max 2 = 1000`, `R_max 3 = 990` and `R_max 4 = 980`, with `record_bytes` 750, 750, 742 and 735, and exited 0. Fill `3`'s eight `MemoryError` reason lines were printed and counted as failed. Rerun with fill `4` failing above 950, it printed `record_bytes 4 = min(4096, floor(0.75 * 950)) = 712`, then `measure-accepts: record_bytes below the declared 720 for fill(s): 4`, and exited 1.

### The search's whole output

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

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| 3.1's sizes 1, 11, 12, 720, 721 and 16384 | The builder test also tries 13 and 14 | Those are the prefix lengths for `n` 10 and 100, so each prefix is also cut at its last byte | n |
| 3.1's `ascii` equality with `padded` in the builder's test | It is a second test, in `contract_evidence_tests.rs` | `padded` lives in the `test-trust` gated module, and the builder in the ungated `generate_tests.rs` (Shared contract, Fill) | n |
| `derive`'s argument | It refuses a leading zero as well as a non-digit | Bash arithmetic would read `01700` as octal (found in review) | n |
| `step`'s one-outcome failure message | It now names the fill as well as the size | Four searches run in one command | n |

## Decisions

- `CAPSULES_FILL` that is set but not UTF-8 panics (`CAPSULES_FILL is not UTF-8`), rather than being read as unset, so a bad value never runs as `ascii`.
- Each fill's search prints a `fill <name>:` line before its steps, and a `bytes <fill> = 200 * <m> = …` line after its `record_bytes` line, which keeps ADR-0139's `bytes` line per fill.
- `derive` refuses an argument that is not a decimal number.

## Discoveries

- For Slice 4: every fill clears the declared 720 by far. The least `record_bytes` is fill `2`'s 1608, so a declared run of 200 × 720 in each fill sits well inside the fuel. ADR-0146's table keeps 720 and 144,000, and its R_max column is ascii 2715, `2` 2145, `3` 2303, `4` 2399.
- Fill `2` has the lowest R_max of the four. A likely cause, not measured here: of the three non-ASCII fills, `é` gives the most characters per byte, and the guest's unicode `str` operations cost per character.
- The search ran 68 steps in all, each a release `cargo test` run of the ignored test.
