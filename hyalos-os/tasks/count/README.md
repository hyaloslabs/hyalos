# The record counter: a second task, tested offline

A small bounded task an author can change and test on their own machine, with no Rust, no network and no live effect (Slice 6 of [docs/plans/hyalos-preview](../../../docs/plans/hyalos-preview/plan.md)). It counts the data records the SDK decodes and finishes with the count.

| File | What |
| --- | --- |
| `contract` | The task's grants and limits, in canonical bytes: no question, no effect, two code records, at most 10 data records of at most 64 bytes each and 512 in all, and a result of at most 1 byte |
| `sdk.py` | The SDK `hyalos-os/generate/generate.py` makes from `contract`. Never edit it by hand |
| `script.py` | The task: `task.finish(str(len(task.read_inputs())))` |
| `fixtures/` | Data records, one per line, each line ending in a newline. Public package lines and made-up ones, nothing secret |
| `test_count.py` | The local harness and its cases |

The limits are small on purpose, so each one can be crossed on its own. A one-byte result holds a count up to 9, so ten readable records overflow the result while staying inside every input limit.

## 1. Generate and check the SDK

After any change to `contract`, regenerate the SDK, then check it, from the repository root:

```
python3 -I hyalos-os/generate/generate.py hyalos-os/tasks/count/contract hyalos-os/tasks/count/sdk.py
python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/count/contract hyalos-os/tasks/count/sdk.py
```

`--check` exits 0 only if the SDK is the one the contract generates. A stale SDK exits 1 with `refused: the SDK is not the one this contract generates`. A contract that is not canonical exits 1 with `refused: not a canonical contract`. The generator accepts exactly what the monitor's `Contract::parse` accepts.

## 2. Run the script on a fixture

```
python3 -I hyalos-os/tasks/count/test_count.py hyalos-os/tasks/count/fixtures/packages
```

The harness reads every limit from `generate.parse` on the contract's bytes, never from a copy of its own. It refuses an `sdk.py` that is not the one the contract generates (`refused: sdk: …`), so regenerate after any change to `contract`. It checks the raw records first, as the monitor does: their number, each one's bytes and their total. Then it runs `script.py` against the SDK, with a stub `_hyalos` that serves the records and keeps the one finish. The stub refuses any question or effect, a second finish, a result over `returns`, and a read before the first data record. A refusal exits 1 and names the limit as the contract names it:

| Fixture | Prints |
| --- | --- |
| `packages` (nine records, one not UTF-8) | `finish: 8` |
| `nine-records` | `finish: 9` |
| `at-the-limits` (eight records of exactly 64 bytes, 512 in all) | `finish: 8` |
| `ten-records` | `refused: returns.bytes: the result has 2 bytes, the contract returns 1` |
| `eleven-records` | `refused: accepts.records: 11 records, the contract accepts 10` |
| `long-record` | `refused: accepts.record_bytes: record 1 has 65 bytes, the contract accepts 64` |
| `many-bytes` | `refused: accepts.bytes: 600 bytes in all, the contract accepts 512` |

A record that is not UTF-8 counts toward the input limits but is not counted by the script: the SDK's `read_inputs` leaves it out, as the guest's strict UTF-8 decode does.

## 3. Run every case

```
python3 -I hyalos-os/tasks/count/test_count.py
```

It prints `test-count: every case passed` and exits 0, or names each failed assertion. CI's lint job runs it and the SDK check on every pull request. It covers the following:

- The SDK generated afresh is the committed one.
- `packages` finishes once with `8`, reading from the first data record in order, with no other call.
- The SDK's `task` holds only `read_inputs` and `finish`.
- `at-the-limits` finishes, so a record of exactly `record_bytes` and exactly `bytes` in all are accepted.
- Asking, an effect, a read before the first data record, two finishes, no finish, an effect the script catches, and a script that raises are each refused.
- A contract with one bound changed still generates, and the committed SDK is then refused as stale, by `--check` and by the harness.
- Each limit is crossed alone and named.
- Raising `records` and `returns` on a copy lets `eleven-records` finish with `11`, so the limits are the contract's.

## What a pass does not prove

A pass shows that the script keeps within its contract on these fixtures. **It proves nothing about what the monitor enforces in a live run.** The stub is not the monitor, and this harness runs CPython while the guest runs MicroPython. The live limits are the monitor's:

- `Contract::accepts` refuses inputs over `accepts` before the guest starts (`hyalos-os/audit/src/contract.rs:162`, `InputLimit`).
- The replay refuses a result over `returns` (`hyalos-os/audit/src/replay.rs:240`, `ResultLimit`).
- The SDK only exposes what the contract grants. It enforces nothing.

This task is only tested offline. It has no connector of its own, and its limits are far below what the OSV connector writes for the advisories task (142 bytes a record), so a live run over those inputs would be refused `InputLimit`. That is the monitor's check, which no harness here stands in for.
