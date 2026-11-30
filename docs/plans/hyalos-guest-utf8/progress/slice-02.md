# Slice 2 — The strict guest, its native SDK skip and the re-recorded evidence

| | |
|---|---|
| **Status** | done |
| **Issue** | #552 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-29 |

## Preflight

The base is `origin/main` at `e15162a`, with Slice 1 merged.

| Citation | Holds |
|---|---|
| `hyalos-os/generate/generate.py:225-262` (`_utf8` and the comment above it), `:298-307` (`read_inputs`) | yes |
| `hyalos-os/monitor/src/contract_evidence_tests.rs:281-296` (`capsules_8_make_v5_records`, every case but `largest`), `:410-428` (`capsules_s_05_2_e4`) | yes |
| `hyalos-os/monitor/src/contract_evidence_tests.rs:158-208` (`CASES`, eight cases) | yes |
| `hyalos-os/monitor/src/live_tests.rs:1162-1167` (`make_golden_keys` makes a key only when its file is absent), `:1464-1529` (`capsules_make_golden_v5`) | yes |
| `hyalos-os/monitor/src/generate_tests.rs:52-57` (`run`, on both backends) | yes |
| `hyalos-os/monitor/tests/generate.rs:441-449` (`capsules_7_4` one-byte-changed `--check`) | yes |
| `hyalos-os/audit/src/replay.rs:532-534` (`GuestMismatch`) | yes |
| `spikes/438/README.md:103-104` (the guest's size and hash) | yes |
| The Slice 1 build: `build.sh` from an empty cache, after `docker rmi hyalos-spike-438-micropython:1`, printed `micropython.wasm: 255077 bytes, sha256 3adb359ddb180982227ad7929d26568e53dfab365d673095d9f3c67f4ce01028` twice, Slice 1's line | yes |
| `docs/adr/README.md:160`: 0144 is the newest ADR, so 0145 is free | yes |
| `/dev/kvm` does not open read-write for the executor | yes |

### 2.1: outcomes under the old guest

Before the guest was replaced, the S-01.4 scripts were run under the committed guest (SHA-256 `590822a7…3b40`) with the triage contract and SDK:

| Row | Script | Outcome under the old guest |
|---|---|---|
| S-01.4.e1 | `s = "é"`; finish `str(s.encode() == b"\xc3\xa9") + " " + str(len(s))` | `True 2` (bytes `str`) |
| S-01.4.e2 | `max(1, 2)` | `error NameError` |
| S-01.4.e3 | `x = 1.5` | `error SyntaxError` |

The test asserts `error NameError` and `error SyntaxError` for e2 and e3, and `True 1` for e1.

## Acceptance

| Id | How it was shown |
|---|---|
| **S-01.1** | `generate_tests::guest_utf8_s_01_1_the_guests_decode_accepts_exactly_what_from_utf8_accepts`. Every S-01.1 row (e1 to e10, three of them also after ASCII), plus the boundary sweep, runs through the guest's own `bytes.decode` on both backends: 26 leads, each with the eight continuation edges as second byte and, for 3- and 4-byte leads, as last byte, and each form cut one byte short. That is 332 records (18 rows and 314 sweep cases) in two runs of at most 200. Each mark (the `str`'s length in characters, or `-` for `UnicodeError`) equals `std::str::from_utf8`'s answer. Run against the old guest as a check, the test fails at S-01.1.e1 (`5` characters, not `4`) |
| S-01.1.e1 to S-01.1.e10 | The same test. Each row's id is in its failure message |
| **S-01.2** (pin side) | `build.sh` from an empty cache printed `micropython.wasm: 255077 bytes, sha256 3adb359ddb180982227ad7929d26568e53dfab365d673095d9f3c67f4ce01028` (e1), and again on the filled cache (e2). That is the committed guest, and `spikes/438/README.md` records that size and hash |
| S-01.2.e1, S-01.2.e2 | As above |
| **S-01.4** | `generate_tests::guest_utf8_s_01_4_unicode_str_is_the_only_feature_the_configuration_adds`: e1 `True 1`; e2 `error NameError`; e3 `error SyntaxError`. The last two are 2.1's literals under the old guest |
| S-01.4.e1 to S-01.4.e3 | The same test |
| **S-02.1** | `generate.py` drops `_utf8` and its comment, and `read_inputs` decodes each record once in `try` / `except UnicodeError`. `sdk.py` was regenerated. `python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py` exits 0. `grep -c '_utf8(' hyalos-os/generate/generate.py hyalos-os/tasks/triage/sdk.py` prints 0 for each |
| S-02.1.e1 | `capsules_s_09_5_e1_check_passes_the_committed_triage_sdk` and `capsules_s_09_1_e1_the_triage_contract_gives_the_same_sdk_twice_triage` pass |
| S-02.1.e2 | `guest_utf8_s_02_1_e2_check_refuses_the_triage_sdk_with_one_byte_changed` (exit 1), beside `capsules_7_4_check_refuses_the_sdk_with_one_byte_changed` |
| S-02.1.e3 | `guest_utf8_s_02_1_e3_no_generated_sdk_walks_a_records_bytes`: over every good corpus contract and the triage contract, no SDK holds `_utf8`. In each, `read_inputs` has exactly one loop, `while True:` over record indices, and exactly one `.decode(` |
| **S-02.2** | `generate_tests::guest_utf8_s_02_2_the_sdk_skips_exactly_what_the_guest_refuses`, with the SDK generated from the triage contract (asserted equal to the committed one), on both backends. The script asks one question about all kept records joined, so every read comes before it, and the test checks that question's `question_sha256` |
| S-02.2.e1 | `457\tfix a crash`, `\xff\xfe`, `\xed\xa0\x80`, `café`: kept `457\tfix a crash`, `café`; one question |
| S-02.2.e2 | `0\tok`, `1\t` `C0 80`: the second is skipped |
| S-02.2.e3 | `0\tok`, `1\t` `F4 90 80 80`: the second is skipped, and the run ends with a result |
| S-02.2.e4 | `capsules_s_05_2_e4` on the re-recorded `non-utf8.record`: passes |
| S-02.2.e5 | A 720-byte record, `1\tsecurity: ` then 177 `😀`, is kept and decoded. It is built inline in the test (`emoji_record`). Slice 3 replaces it with the Fill builder |
| **S-02.3** | `capsules_7_2_a_record_that_is_not_utf8_is_skipped_before_any_question`, unchanged, passes under CPython |
| S-02.3.e1, S-02.3.e2 | The same test |
| **S-03.1** (the eight records) | Re-recorded on the process backend: seven with `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_8_make_v5_records`, which asserts each case's `outcome` literal. `largest.record` was made with `CAPSULES_RECORD_BYTES=720 CAPSULES_BACKEND=process CAPSULES_RECORD_OUT=$PWD/hyalos-os/evidence/contract/largest.record … contract_evidence_tests::capsules_make_accepts_search`, which printed `outcome 720 ok`, `reason result ok 200 effects 1` and `fuel 104872330`. Each record names `3adb359d…1028`. The `grep -L "$h"` over the records listed none |
| S-03.1.e1 | `capsules_8_1_the_triage_record_replays_on_both_backends` and `capsules_s_01_2_e2_the_triage_record_v5_replays` pass |
| S-03.1.e2 | `capsules_11_2` passes, with 8 records |
| S-03.1.e3 | `contract_evidence_tests::guest_utf8_s_03_1_e3_a_record_against_a_changed_guest_is_refused`: for each of the eight records, which names the committed guest, the guest with one byte flipped in memory gives `Err(GuestMismatch)` from replay on both backends. No file holds the changed guest |
| **S-03.2** | `live_tests::golden_v5::capsules_make_golden_v5` regenerated the set, after `cargo build --release -p attest` (the stand-ins), the `test-trust` `hyalos-verify` and `task-kernel`. `hyalos-os/verify/tests/cli.rs` and `capsules_11_2`'s golden report check pass |
| S-03.2.e1 | `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-verify --features hyalos-audit/test-trust --test cli` passes |
| S-03.2.e2 | `git diff --quiet` on `provider-root.key`, `provider-root.der`, `notary.key`, `notary.pub`, `operator.key`, `operator.pub`, `log.key` and `log.pub` returns 0. The changed paths are only records, `.salt`, `.report`, `.attest/` presentations and `replies/` |
| **S-03.3** | `grep -rl --exclude-dir=.git --exclude-dir=target 590822a7…3b40 .` lists only `docs/adr/0145-the-micropython-guest-checks-utf-8-natively.md`, files under `docs/plans/`, `spikes/438/README.md` and the eleven `spikes/438/evidence/micropython-*.json` |
| S-03.3.e1 | The eleven version 4 records match the old hash and are unchanged |
| S-03.3.e2 | `grep -rl --exclude-dir=target 590822a7… hyalos-os \| wc -l` prints 0 |
| **S-03.4** | `git diff --exit-code origin/main...HEAD -- spikes/438/evidence/` returns 0. `spikes/438/README.md` gives the new size and hash, and names `1445311` as the commit holding the old guest |
| S-03.4.e1 | `git show 1445311:spikes/438/guests/micropython.wasm \| sha256sum` gives `590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40` |
| **S-03.5** | The table below |
| S-03.5.e1, S-03.5.e2 | Every case is unchanged (e1). No case's answers, effects or result changed, so e2 has no instance |
| **S-05.1** | `docs/adr/0145-the-micropython-guest-checks-utf-8-natively.md` |
| S-05.1.e1 | Read against `design.md` §2's Guest ADR row and this slice's Contracts. It names `spikes/438/micropython/strict-utf8.patch`, `unicode_encoding_check` in `py/unicode.c`, the configuration line, the new size and hash, the three rejected options with reasons, and ADR-007's reason why the patch is not a `scope.toml` row. `grep -c` of the hash, `strict-utf8.patch` and `unicode_encoding_check` in it each print at least 1 |
| S-05.1.e2 | `git diff --exit-code origin/main...HEAD -- hyalos-os/review/scope.toml` returns 0 |
| **S-05.2** (ADR-0145 side) | ADR-0145 and its README row say Proposed on every commit but the last, which sets both to Accepted |
| S-05.2.e1, S-05.2.e2 | The per-commit loop in Verify |
| **2.1** | The table under Preflight |
| **2.2** | `capsules_12_4` passes with the committed guest |
| **2.3** | `git diff --exit-code origin/main...HEAD -- spikes/438/evidence/ docs/adr/0139-the-triage-contract-accepts.md hyalos-os/tasks/triage/contract hyalos-os/review/scope.toml` returns 0 |
| **2.4** | Every new test starts `guest_utf8_` and names its id. `--list --ignored guest_utf8_` counts 0 |

### S-03.5: each re-recorded case

Each comparison is the old record (`git show origin/main:<path>`) against the new one, on `label`, `question_sha256`, `body_hex` and `result_hex`. The fields that changed in every record are `task`, `guest_sha256`, `inputs_hex` (the new `sdk.py`) and `fuel_used`.

| Case | Answers, effect, result | Fuel, old → new | New SHA-256 |
|---|---|---|---|
| `seed-0` | unchanged | 42,020,706 → 31,957,458 | `b209e90b4dbbb90d1f4049c5aa65f1840376d14ae5d93e08f71c3cf788e75055` |
| `largest` | unchanged | 171,504,697 → 104,872,330 | `f4483abb5d42a054f5afa8710f067a4a84980d7d8864ae8dd407f0dfdf23ff54` |
| `heap-cut` | unchanged | 163,266,755 → 97,438,268 | `ef53cc5e450c9481fe1f8f565db74ed58f548ba3cf464a6fd9e04f6f8ce9d472` |
| `choice-bug` | unchanged | 41,999,043 → 31,934,465 | `4fde7decd79516f3d03502dafe51256073f924773622cb10f9b56e25f71e075a` |
| `choice-feature` | unchanged | 42,011,800 → 31,947,486 | `70386618a0f9da56df1992f63d098feae39bcf1156a49ad5e51168855a4d06f5` |
| `choice-security` | unchanged | 49,723,053 → 39,633,071 | `dabd7d74e73acbcbd52eb81c85f2c6648fffd099011b40329e23c85976be599c` |
| `choice-other` | unchanged | 42,025,115 → 31,961,673 | `b43763496b808e2dd7835b8e68f0c172a036e625f37d4557c33b88d1168747a7` |
| `non-utf8` | unchanged | 27,350,310 → 19,843,183 | `372b2fb871fb1b45bc68d3f512ee972b08d65be434d24093b8c461b62429b25c` |
| golden `triage.record` | unchanged labels, effect and result. Its answers' attestation fields are new, since the set is re-attested at regeneration | 41,999,043 → 31,934,465 | `fa699a768fd493047a8e963867439ca83fa112c3dacd9d1bbb22aa744d0eb352` |
| golden `digest.record` | unchanged labels, effect and result, and the same digest guest. Only its answers' attestation fields are new | 36,474 → 36,474 | `ffa5a8a5bb9be66f9bc2635ae4af4f667730bb2f97875415b88e63a5be377a81` |

Every `outcome` literal in `CASES` held, so none changed.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| S-02.2's test "with these records" | Rows e2 and e3 each put a valid record, `0\tok`, before the bad one | The script asks one question about the kept records, and a run with none kept would have nothing to ask | n |
| Guest decode test cases: "every S-01.1 row, plus a boundary sweep" | It also runs three rows after an ASCII prefix (`457\t`) | So the check is also shown mid-string, where a skip of the first byte would be missed | n |
| The golden set "regenerated in place" | `digest.record` and its attestations were rewritten too | `capsules_make_golden_v5` regenerates the whole set, the digest guest's record included. That record's guest is not MicroPython, and its outcome is unchanged | n |
| Slice 1's progress file says `py/modbuiltins.c:457` is `chr` | It is `repr`. `chr` and string literals build a `str` through two other unchecked functions | Found in review. ADR-0145 lists the right paths, and none decodes a task record | n |
| S-05.2: Accepted only in the last commit | Commit `313100a` accepted ADR-0145 before review asked for a change. The fix commit sets it back to Proposed, and the final commit accepts it again | ADR-007: a change after acceptance goes in a new commit, and the Accepted change moves to a final commit. History was not rewritten | n |
| Slice 1 recorded no widening | None was needed here either: the patch, the one configuration line, and no other upstream file | — | n |

## Decisions

- ADR-0145's file name is `0145-the-micropython-guest-checks-utf-8-natively.md`.
- The decode test's mark is the decoded `str`'s length in characters, not a bare yes or no. So S-01.1.e2's "one-character `str`" and S-01.1.e1's `café` are checked as well as the accept or refuse.
- The guest tests use the triage contract (code 2) and the committed SDK, and S-02.2 uses the SDK generated from that contract, asserted equal to the committed one.

## Discoveries

- For Slice 3: every record now costs less fuel. `largest.record` (ASCII, 200 × 720 bytes) fell from 171,504,697 to 104,872,330, so dropping the ASCII fast path's `int.from_bytes` and the walk more than pays for unicode `str`. ADR-0139's ASCII R_max of 960 should rise. The 4-byte fill's 720-byte record (S-02.2.e5) runs well inside one run's fuel.
- A script may `import _hyalos` and read raw records; the guest decode test does.
- Correction to Slice 1's progress file, found in this slice's review: upstream `py/modbuiltins.c:457` is `repr`, not `chr`. `chr` builds its `str` with `mp_obj_new_str_via_qstr`, and string literals use `mp_obj_new_str_copy` (`py/parse.c:638`). Both also skip the check. ADR-0145's Consequences list them correctly. None decodes a task record.
- Locally, some workspace tests need release binaries that CI builds first (`forging-notary`, `free-text-ask`, the `attest` stand-ins, the `test-trust` `hyalos-verify`). Without them they fail with `… is not built`, not on their merits (Slice 1's progress file).
