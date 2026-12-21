# Slice 6 — Test a second bounded task offline

| | |
|---|---|
| **Status** | done |
| **Issue** | #652 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-21 |

## Preflight

Checked on `issue/652`, forked from `main` at `e417aee`.

| Citation | Holds |
|---|---|
| `hyalos-os/tasks/advisories/contract:1`: 17 records, 142 bytes each, 1,822 in all, 17 questions | yes |
| `hyalos-os/generate/generate.py:1-10`: exit 0 only on SDK equality, 1 on a refusal or a mismatch, standard library only | yes |
| `hyalos-os/generate/generate.py:152`: `parse` reads a contract exactly as `Contract::parse` does | yes for what it reads; it returned only `(asks, may_touch, code)`, not the limits: see Deviations |
| `hyalos-os/generate/generate.py:181-196`, `:213-218` (design.md §2): the SDK carries only the grants | yes |
| `hyalos-os/monitor/tests/generate.rs:61-85`: a Python harness with a stub `_hyalos` that serves reads and records calls | yes |
| `hyalos-os/audit/src/contract.rs:159-172`: the monitor bounds the raw data records by count, each one's bytes and their total | yes (`accepts`, 162) |

No contract has drifted. The example needs no new SDK semantics, no Rust and no external call: every committed SDK and all 47 corpus contracts generate byte for byte as before.

## Acceptance

| ID | How it was shown |
|---|---|
| S-06.1 | `hyalos-os/tasks/count/` (contract, SDK, script, six fixtures, `test_count.py`, README walkthrough), run by CI's lint job; `git diff --exit-code origin/main -- '*.rs'` is empty |
| S-06.1.e1 | `s06_1_e1_sdk_generated_and_checked`: the SDK generated from the contract's bytes in a temporary directory equals the committed one, and `--check` exits 0. `s06_1_e1_counts_decoded_records`: `fixtures/packages`, nine raw records within every limit, one not UTF-8 and one UTF-8 with an accent, finishes exactly once with `8`, after reads of records 3 to 12 in order and no other call. `s06_1_e1_records_at_the_byte_limits`: eight records of exactly 64 bytes, 512 in all, finish `8`. `s06_1_e1_nine_records_fit_the_result`: `9`. `s06_1_e1_no_other_grant`: the SDK's `task` holds only `read_inputs` and `finish`; asking, an effect, a read of record 1 (a code record), an effect the script catches, a second finish, no finish and a script that raises are each refused |
| S-06.1.e2 | `s06_1_e2_changed_contract_stale_sdk`: `"records":10` becomes `11` on a copy; the replacement SDK generates (exit 0), then `--check` of the copy against the committed SDK exits 1 with exactly `refused: the SDK is not the one this contract generates`, and the harness itself refuses the old SDK with the changed contract (`sdk: not the one this contract generates`). Each limit crossed alone and named: `s06_1_e2_too_many_records` (`accepts.records`, 11 records), `s06_1_e2_record_too_long` (`accepts.record_bytes`, 65 bytes), `s06_1_e2_too_many_bytes` (`accepts.bytes`, 600 in all, every record within 64), `s06_1_e2_result_too_long` (`returns.bytes`, ten readable records make `10`, 2 bytes against 1). `s06_1_e2_limits_follow_the_contract`: raising `records` and `returns` on a copy lets eleven records finish `11`, and a non-canonical contract is refused |

Verify, run locally from the worktree:

```
$ python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/count/contract hyalos-os/tasks/count/sdk.py
$ echo $?
0
$ python3 -I hyalos-os/tasks/count/test_count.py
test-count: every case passed
$ git diff --exit-code origin/main -- '*.rs'
$ echo $?
0
```

The cases tell a working harness from a broken one: each of thirteen single changes to it fails at least one assertion. The changes: dropping the record count, per-record, total or result check; turning any of those four from `>` into `>=`; letting a caught violation pass; using a copy of the limits in place of `generate.parse`; serving data from record 1; letting a read before the first data record through; dropping the stale-SDK check. The off-by-one cases and the early read were added after the pull request's review found them uncaught. The generator's change leaves its output alone: the advisories, triage and chat-fixture SDKs still `--check`, and the old and new generator give the same result on all 47 corpus files. CI's hyalos-os job runs the generator's Rust tests (`monitor/tests/generate.rs`) against it.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| The harness takes every limit from `generate.parse` (context.md §2 "read by Slice 6") | `parse` read the limits but returned only `(asks, may_touch, code)`. It now returns the limits as a fourth value, `{questions, records, record_bytes, bytes, returns}`, and `generate` ignores them | The only way to honour the contract without a copy of the parser. The change is additive: what `parse` accepts and every SDK it generates are unchanged | n |
| Files: create `hyalos-os/tasks/count/`, modify `ci.yml` | Also `hyalos-os/generate/generate.py` (above) and one sentence in `hyalos-os/review/README.md`'s tasks row, so a reviewer knows `tasks/count/` is offline-only | The review package describes every directory under `hyalos-os/tasks/` | n |

## Decisions

- The task asks nothing and touches nothing, so its contract grants no question and no effect, and the stub refuses both. Its limits are 10 records, 64 bytes each, 512 in all and a 1-byte result. They are small enough that each one is crossed on its own, and a one-byte decimal result overflows at ten readable records (design.md, Additional verification details).
- A fixture is one record per line, each line ending in a newline, so an author can write one by hand. The harness rejects a last line without a newline rather than guess.
- The harness keeps every violation as well as raising it, so a script that catches the exception still fails. Any other exception from the script is a refusal that names only its type.
- The harness refuses to run an `sdk.py` that is not the one the contract generates, so a changed contract cannot be run against an old SDK's `_FIRST_DATA` and grants.
- The harness does not bound the code records to the monitor's `SOURCE_CAP` (16,384 bytes): `generate.parse` does not give it, and a number of the harness's own is the copy the contract forbids. The README's limits on what a pass proves cover it.
- Records before the first data record are not served: the stub refuses such a read rather than invent the code records.
- The harness sets `sys.dont_write_bytecode` before loading the generator, so a run leaves no `__pycache__` in `hyalos-os/generate/`.
- The README says the task is only tested offline. Its limits are far below the OSV connector's records, so the advisories inputs would be refused `InputLimit` live.

## Discoveries

- Slice 8's guide can point an author at `hyalos-os/tasks/count/README.md` for M3's "second task test".
- `generate.parse` now gives a contract's limits, so a later tool that needs them (for example, a check of fixtures against `triage` or `advisories`) can take them from there.
