# PRD — hyalOS: a MicroPython guest that checks UTF-8 natively

## Problem

A triage task whose data is not ASCII cannot run within its fuel today. There are three causes:

1. **The guest does no UTF-8 check.** The committed guest, `spikes/438/guests/micropython.wasm`, is built at `MICROPY_CONFIG_ROM_LEVEL_MINIMUM` and its configuration does not turn on `MICROPY_PY_BUILTINS_STR_UNICODE`. Its `str` has no unicode support, so `bytes.decode` checks nothing (`context.md` §1, The guest's configuration; §2, Area A).
2. **So the SDK walks the bytes in Python.** The generated SDK must skip a data record that is not UTF-8 before any question. It does this with `_utf8`, which walks every byte of a record holding a byte of 0x80 or more, in Python (`context.md` §2, Area B). That costs about 60,000 fuel per byte (`docs/adr/0139-the-triage-contract-accepts.md`, Consequences). One 720-byte accented title costs about 43M of the run's 200M fuel. The declared largest input, 200 ASCII records of 720 bytes, already uses 171,504,697 fuel (ADR-0139), so a single accented record of that size in a full input ends the run `OutOfFuel`, and two or three do in a small one. The run is refused and fails closed, but it does not finish.
3. **The declared limits were measured on ASCII only.** The triage contract's `accepts` limits (`record_bytes` 720, `bytes` 144,000) come from a search whose records are all ASCII (`context.md` §2, Area D). They do not say what a non-ASCII input can do.

Turning on MicroPython's own check does not fix this by itself. Upstream `unicode_encoding_check` in v1.29.0 checks only lead and continuation bytes. It accepts overlong forms, surrogates and code points above U+10FFFF (`context.md` §1, The upstream check). The SDK's walk and the monitor's question check are both strict (`context.md` §1, UTF-8 at the monitor; §3, Strict-UTF-8 oracle). A record that the loose check accepts would get past the SDK's skip and then be refused `ModelRefused` at its question, which is the outcome the skip exists to prevent.

## Users and jobs

- **Task author:** writes a hyalOS task such as triage, against an SDK generated from its contract, and feeds it real data records that may hold any UTF-8 text.
- **Operator:** runs a task under `hyalos.profile/2` on the process or KVM backend, and relies on the contract's `accepts` limits to know which inputs will finish.
- **Verifier user:** checks a committed or new run record against the guest it names, by hash (`context.md` §1, Who reads the guest's hash).
- **Maintainer:** rebuilds the guest, keeps the committed evidence replaying, and owns the patch to third-party code.

**Jobs.**

- Task author: "When my records hold accented, CJK or emoji titles, I want the SDK to skip only the records that really are not UTF-8, at little fuel cost, so I can run my task on real data within its budget."
- Operator: "When I give a task an input within its contract's `accepts` limits, I want that input to finish whatever characters it holds, so I can trust the limits."
- Verifier user: "When I verify a committed record, I want it to name the guest that is committed, so I can verify it with the files in the tree."
- Maintainer: "When I rebuild the guest from its pinned source, I want the build to apply the strict check the same way every time and give the committed bytes, so I can show the guest is what its source says."

## Goals

- G1. The guest's `bytes.decode` accepts exactly the byte strings Rust's `std::str::from_utf8` accepts, and the guest is built reproducibly from the pinned upstream tree plus one committed patch.
- G2. The generated SDK decides whether a data record is UTF-8 with the guest's native check, with no per-byte walk in Python.
- G3. A triage input within the declared `accepts` limits finishes `result ok 200 effects 1` whether its records are ASCII or filled with 2-, 3- or 4-byte characters.
- G4. Every committed version 5 record, golden file and test that names the old guest names the new one, and still replays and verifies.
- G5. The decisions are recorded as repository ADRs: one for the guest change and its patch, and one that supersedes ADR-0139 with the re-measured table.

## Non-goals

- Any other MicroPython feature, such as floats, `max`, `min` or `set`. The configuration change turns on unicode `str` and its check only.
- Any change to the monitor's own UTF-8 check (`hyalos-os/monitor/src/live.rs:289`), the host input check (`hyalos-os/monitor/src/inputs.rs:125`) or `MAX_QUESTION` (`context.md` §2, Area C).
- New profiles, or any change to `hyalos.profile/2`'s fuel or memory.
- Monty, or any guest other than MicroPython.
- Moving the guest. It stays at `spikes/438/guests/micropython.wasm`.
- Keeping a copy of the old guest in the tree, or making the old guest's records replay. The eleven version 4 spike records under `spikes/438/evidence/` stay as history and are not re-recorded (`context.md` §2, Area E).
- Changing any value of the triage contract. `record_bytes` stays 720 and `bytes` 144,000 even where the non-ASCII R_max would allow more, so ADR-0140's live measurement of the largest accepted input still holds and is not run again. `records` and `questions` stay 200.
- Editing an Accepted ADR's Context, Decision or Consequences, including ADR-0139 and ADR-0140 (`context.md` §1, Docs rules that bind this work).
- Building the guest in CI. It stays a committed binary built by hand (`context.md` §1).
- Adding the patch to `hyalos-os/review/scope.toml`, whose rows are Cargo lockfile crates. The patch is recorded in the guest ADR.

## Success measures

- M1. A triage run over 200 records of 720 bytes, each filled with 4-byte characters, ends `result ok 200 effects 1` on the process backend and on KVM. The same holds for the 2- and 3-byte fills and for ASCII.
- M2. The committed `hyalos-os/tasks/triage/sdk.py` and every SDK the generator writes contain no per-byte loop over a record, and `generate.py --check` passes for the committed SDK.
- M3. A search of the tree for the old guest hash `590822a7…` finds it only in the files this PRD keeps as history (S-03.3).
- M4. Running `spikes/438/micropython/build.sh` from an empty cache prints the size and SHA-256 that `spikes/438/README.md` records for the committed guest.
- M5. CI's `hyalos-os` and `lint` jobs pass with the new guest, with the KVM legs run (`context.md` §4).

## Non-functional requirements

| Quality | Target |
|---|---|
| Performance | No Python bytecode runs per byte to check a record for UTF-8. The successor ADR records R_max for the ASCII, 2-, 3- and 4-byte fills separately, and each fill's R_max is at least 960, so that `min(4096, floor(0.75 × R_max))` is at least the declared 720 for every fill (S-04). A fill under 960 is a stop. |
| Reliability | `build.sh`'s two builds are byte-identical with the patch applied. Every re-recorded record replays byte for byte on both backends. A wrong check is a guest bug that can give a wrong `ok` count; the S-01.1 tests catch it before merge, and the record replays, so it can be reproduced (ADR-007). |
| Security | On every S-01.1 example, the guest's decision equals `std::str::from_utf8`'s. The monitor's strict check is unchanged. The patch to third-party code is one committed file, recorded in the guest ADR, and applied only to the pinned upstream commit. |
| Privacy | none: no new data is logged, sent or kept beyond the run records that already exist. |
| Accessibility | none: the work has no user interface. |
| Observability | none new: the re-recorded run records, `build.sh`'s size and hash line, and `measure-accepts.sh`'s `outcome`, `reason` and `fuel` lines are the evidence, and they already exist (`context.md` §4). |
| Compatibility / portability | A record naming the old guest verifies only with the old guest's bytes, which `spikes/438/README.md` locates by commit (`context.md` §3, Guest hash pin). The contract is unchanged. The guest still loads on both backends. |
| Maintainability | One patch file, applied in `build.sh`'s `build()`. It adds nothing to the Rust `lines` budget (`context.md` §1, Docs rules that bind this work). The SDK template stays a pure function of the contract (`context.md` §3, Generator contract). |

## Assumptions

| Assumption | How to validate | If false | Probe |
|---|---|---|---|
| A1. At `MICROPY_CONFIG_ROM_LEVEL_MINIMUM`, turning on `MICROPY_PY_BUILTINS_STR_UNICODE` (which turns on `MICROPY_PY_BUILTINS_STR_UNICODE_CHECK` by default, `py/mpconfig.h:1374-1375` upstream) builds with the port's `Makefile` and adds no WebAssembly import. | Run `build.sh` with the configuration change, then list the guest's imports and run `capsules_12_4` in `hyalos-os/monitor/src/contract_evidence_tests.rs`. | A new import is a stop. A further upstream source file or configuration line may be added and recorded as a deviation. | not probed yet |
| A2. The rebuilt guest stays within `GUEST_MAX` 1 MiB (`spikes/438/README.md`, MicroPython section). | Compare the size `build.sh` prints with 1,048,576. | The guest cannot load. The work stops for a size decision. | not probed yet |
| A3. In the pinned tree, the patched `unicode_encoding_check` is the only check that `bytes.decode` and `str(b, "utf-8")` use (`context.md` §1, The upstream check). | At preflight, read `py/objstr.c:301-316` and search `py/` for other callers in the tree `build.sh` fetches. | Another path stays loose, and S-01.1 needs a wider patch. | not probed yet |
| A4. A failed native decode raises an exception that the SDK can handle inside the guest, so the run does not end `error`. MicroPython's exceptions use the port's Asyncify setjmp and longjmp (`spikes/438/README.md`, MicroPython section). | Run the committed `non-utf8` case under the rebuilt guest and check that it ends with a result and one question, as `capsules_s_05_2_e4` expects. | The skip cannot rest on `decode`'s failure, and the SDK needs a native check that returns a value instead. | not probed yet |
| A5. The native check costs far less fuel per non-ASCII byte than the Python walk's 60,000, so that every non-ASCII fill's R_max is at least 960. | Run the S-04 search with the 4-byte fill and compare its R_max and `fuel` lines with the ASCII fill's. | A non-ASCII fill cannot finish at 720, which is a stop. | not probed yet |
| A6. Unicode `str` does not raise the fuel cost of ASCII records enough to move the ASCII R_max below 960 (`docs/adr/0139-the-triage-contract-accepts.md`). The margin is zero today: 0.75 × 960 is exactly 720, and one SDK rewrite once moved R_max from 960 to 879 (ADR-0139). | Run the S-04 search with the ASCII fill. | ASCII cannot finish at 720 either, which is a stop. | not probed yet |
| A7. Under unicode `str`, `script.py` gives the same answers, notification and result on every committed case. Its `len`, slicing, `find` and character comparisons become character-based (`context.md` §2, Area B). | Compare each re-recorded record's answers, effect body and result with the old record's (S-03.5). | Outputs change, and each change is recorded as S-03.5 says. | not probed yet |
| A8. In every fill, a size above R_max fails with `OutOfFuel`, not `MemoryError`: fuel binds before the 2 MiB heap that is never collected. | Read the `reason` line of each failed size in the S-04 search. | Memory binds for some fill; the search records the reason, and R_max is still the largest size where every fill finishes. | not probed yet |

## Story map

| Build the guest | Skip in the SDK | Re-record the evidence | Re-measure and declare |
|---|---|---|---|
| S-01 | S-02 | S-03 | S-04 |
| S-05 | | | |

## Stories and acceptance criteria

### S-01 A rebuilt guest whose decode is strict UTF-8

As a task author, I want the guest's `bytes.decode` to accept exactly strict UTF-8, so that a record the SDK keeps is one the monitor will accept as a question.

- **S-01.1** Given the rebuilt guest, when a script calls `bytes.decode()` on a byte string, then it returns a `str` exactly when Rust's `std::str::from_utf8` accepts those bytes, and fails otherwise (`context.md` §1, The upstream check; §1, UTF-8 at the monitor). This is shown by running the guest, not CPython (`context.md` §3, Strict-UTF-8 oracle).
- **S-01.2** Given `spikes/438/micropython/build.sh` and an empty cache, when it runs, then both builds apply the one committed patch to the pinned upstream tree, the two outputs are byte-identical, and it prints the size and SHA-256 that `spikes/438/README.md` records for the committed guest (`context.md` §1, The build; §3, Reproducible guest build).
- **S-01.3** Given a patch that does not apply cleanly to the pinned tree, or a fetched tag that is not the pinned commit, when `build.sh` runs, then it exits non-zero and `spikes/438/guests/micropython.wasm` is unchanged (`context.md` §3, Pinned-upstream check).
- **S-01.4** Given the rebuilt guest, when a script uses a feature that is out of scope (`max`, `min`, `set` or a float), then it fails as it does under the old guest. The configuration change adds unicode `str` and its check only.

### S-02 The SDK skips a non-UTF-8 record with one native call

As a task author, I want the generated SDK to skip a non-UTF-8 record with the guest's native check, so that a non-ASCII record no longer costs about 60,000 fuel per byte.

- **S-02.1** Given any contract, when `hyalos-os/generate/generate.py` generates its SDK, then `read_inputs` decides whether each record is UTF-8 with one native decode of the record, the SDK holds no per-byte loop over a record, and the committed `hyalos-os/tasks/triage/sdk.py` equals the generator's output (`context.md` §2, Area B; §3, Generator contract).
- **S-02.2** Given data records under the rebuilt guest, when `read_inputs` runs, then every record that S-01.1 rejects is left out before any question, every other record is decoded and kept in order, and the run does not end `error` (`context.md` §5, Glossary "skip"; `context.md` §2, Area E, `capsules_s_05_2_e4`).
- **S-02.3** Given the generated SDK under CPython, when test 7.2 runs, then it still keeps `457\tfix a crash` and `café`, skips `\xff\xfe` and `\xed\xa0\x80`, and asks its one question after every read (`context.md` §2, Area B, `hyalos-os/monitor/tests/generate.rs`).

### S-03 Every committed record names the new guest

As a verifier user, I want every committed version 5 record to name the committed guest, so that I can verify each one with the files in the tree.

- **S-03.1** Given the rebuilt guest, when the eight records under `hyalos-os/evidence/contract/` are re-recorded (S-04.3 adds a ninth, `largest-wide.record`), then each has the new hash as `guest_sha256` and replays byte for byte on the process backend and on KVM (`context.md` §2, Area E; §3, Re-recording evidence records).
- **S-03.2** Given the rebuilt guest, when the golden set under `hyalos-os/audit/tests/golden/v5/` is regenerated as a set, then `capsules_11_2` and `hyalos-os/verify/tests/cli.rs` pass with it, including the golden triage report checked byte for byte (`context.md` §2, Area E; §3, Re-generating the golden set).
- **S-03.3** Given the finished change, when the whole tree is searched for the old hash `590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40`, then it is found only in the eleven version 4 records under `spikes/438/evidence/`, in plan-pack prose under `docs/plans/`, in `spikes/438/README.md`'s note on the old guest, and in ADR-0145, the guest ADR (`context.md` §2, Area E).
- **S-03.4** Given the finished change, then the eleven version 4 spike records are byte-for-byte unchanged, and `spikes/438/README.md` records the new guest's size and hash and names the commit whose tree holds the old guest's bytes (`context.md` §2, Area A and Area E).
- **S-03.5** Given each re-recorded case, when its new record is compared with the old one, then every difference in answers, effect body or result is listed against its case in the slice's progress file. A case with no difference is listed as unchanged.

### S-04 The `accepts` limits hold for non-ASCII data

As an operator, I want the triage contract's `accepts` limits measured with non-ASCII records, so that any input within them finishes whatever characters it holds.

- **S-04.1** Given the outcome search (`context.md` §3, Outcome-search measurement), when it tries a size, then it runs 200 records of that size four times: ASCII, and filled with 2-, 3- and 4-byte characters. Each fill is the `<n>\tsecurity: ` prefix followed by `é` (2 bytes), `一` (3 bytes) or `😀` (4 bytes) repeated, with any remainder padded with ASCII `a`; the ASCII fill is ADR-0139's. The search records R_max for each fill separately: the largest size at which that fill ends `result ok 200 effects 1` on the process backend with the stand-in model at seed 0.
- **S-04.2** Given each fill's measured R_max, then `min(4096, floor(0.75 × R_max))` is at least 720 for every fill, and the declared limits stay `record_bytes` 720 and `bytes` 144,000, which ADR-0139 derived. `records` and `questions` stay 200. A fill whose derived value is below 720 is a stop.
- **S-04.3** Given the declared limits, when the triage task runs 200 records of 720 bytes in each of the four fills, then every run ends `result ok 200 effects 1` on the process backend and on KVM, The committed `largest.record` stays the ASCII fill, re-recorded from `hyalos-os/evidence/contract/data/largest.tsv` as `capsules_s_05_2_e1` reads it, and a new committed record, `largest-wide.record`, pins the 4-byte fill's declared run from a new data file `largest-wide.tsv`. The 2- and 3-byte fills' declared runs are shown by a test on both backends and are not committed as records (`context.md` §2, Area E, `contract_evidence_tests.rs`; §4, Re-measure `accepts`).
- **S-04.4** Given the re-measurement, then a new repository ADR holds the whole `accepts` table (each field, its limit, derivation, record hash (`largest.record`'s, from the process backend, with `largest-wide.record`'s beside the 4-byte fill's R_max; CI shows KVM writes the same bytes) and command) with R_max for each fill, and supersedes ADR-0139. ADR-0139 changes only its Status line and its row in `docs/adr/README.md`, and the tests that read ADR-0139's table read the new ADR's (`context.md` §2, Area D; §1, Docs rules that bind this work).
- **S-04.5** Given the new ADR's table, then `hyalos-os/tasks/triage/contract` declares exactly its limits and is byte-for-byte unchanged (`context.md` §2, Area B, `contract`; Area D, `contract_tests.rs`).

### S-05 The guest change has its own ADR

As a maintainer, I want the guest change and its patch recorded in a repository ADR, so that a reviewer knows why third-party code is changed and what the new guest is.

- **S-05.1** Given the change, then a new repository ADR, numbered from 0145 (`context.md` §1, Docs rules that bind this work), records: unicode `str` and its strict check turned on; the committed patch and what it changes upstream; the options rejected (the loose upstream check alone, keeping the Python walk; ADR-001's narrow scan); the new guest's size and hash; and why the patch is not a row of `hyalos-os/review/scope.toml`.
- **S-05.2** Given the pull request that adds S-05.1's ADR or S-04.4's ADR, then each goes in as Proposed and is set to Accepted, in its Status line and its README row, in that pull request's last commit before it merges. ADR-0139's Status line and row change in the same commit as S-04.4's ADR is accepted (`context.md` §1, Docs rules that bind this work).

## Rules and examples

### S-01 A rebuilt guest whose decode is strict UTF-8

Rule: the guest's `bytes.decode` accepts a byte string exactly when `std::str::from_utf8` accepts it.

| ID | Given the bytes | When the guest calls `decode()` | Then |
|---|---|---|---|
| S-01.1.e1 | `café` (`63 61 66 C3 A9`) | decode | returns `"café"` |
| S-01.1.e2 | `F0 9F 98 80` (U+1F600) | decode | returns a one-character `str` |
| S-01.1.e3 | `ED 9F BF` (U+D7FF) and `EE 80 80` (U+E000), on each side of the surrogates | decode | both return a `str` |
| S-01.1.e4 | `F4 8F BF BF` (U+10FFFF, the highest code point) | decode | returns a `str` |
| S-01.1.e5 | `C0 80`, an overlong NUL that the loose check accepts | decode | fails |
| S-01.1.e6 | `E0 80 80` and `F0 80 80 80`, overlong 3- and 4-byte forms | decode | both fail |
| S-01.1.e7 | `ED A0 80`, a surrogate that the loose check accepts | decode | fails |
| S-01.1.e8 | `F4 90 80 80` (above U+10FFFF), and `F5 80 80 80` | decode | both fail |
| S-01.1.e9 | `\xff\xfe`, a stray `80`, and a cut `E2 82` | decode | all fail, as under the loose check |
| S-01.1.e10 | `C1 BF`, an overlong 2-byte lead | decode | fails |

Rule: the build applies the patch the same way every time, or it does not write a guest.

| ID | Given | When `build.sh` runs | Then |
|---|---|---|---|
| S-01.2.e1 | an empty cache and the pinned tag | it builds twice | the outputs are identical, and the printed size and hash equal `spikes/438/README.md`'s |
| S-01.2.e2 | a cache already holding the pinned tree | it builds again | the same size and hash as S-01.2.e1 |
| S-01.3.e1 | a patch that does not apply to the pinned tree | it extracts the tree and applies the patch | it exits non-zero, and the committed guest is unchanged |
| S-01.3.e2 | a tag that resolves to a commit other than the pinned one | it fetches | it stops with `not the pinned` and writes no guest |

Rule: unicode `str` is the only feature the configuration change adds.

| ID | Given a script under the rebuilt guest | When it runs | Then |
|---|---|---|---|
| S-01.4.e1 | `"é".encode()` and `len("é")` | it runs | returns `b"\xc3\xa9"` and 1 |
| S-01.4.e2 | a call to `max(1, 2)` | it runs | fails as under the old guest |
| S-01.4.e3 | a float literal `1.5` | it runs | fails as under the old guest |

### S-02 The SDK skips a non-UTF-8 record with one native call

Rule: the SDK skips exactly the records the guest's strict check rejects, before any question, and the run continues.

| ID | Given data records, in order | When the script calls `read_inputs` then asks one question | Then |
|---|---|---|---|
| S-02.2.e1 | `457\tfix a crash`, `\xff\xfe`, `\xed\xa0\x80`, `café` | under the rebuilt guest | returns `["457\tfix a crash", "café"]`; every read comes before the one question |
| S-02.2.e2 | `1\t` followed by `C0 80` | under the rebuilt guest | the record is skipped, although the loose check would accept it |
| S-02.2.e3 | `1\t` followed by `F4 90 80 80` | under the rebuilt guest | the record is skipped, and the run ends with a result, not `error` |
| S-02.2.e4 | the committed `non-utf8` case (`hyalos-os/evidence/contract/data/non-utf8.tsv`) | under the rebuilt guest | one question, and the result and effect equal those of the run without the bad record (`capsules_s_05_2_e4`) |
| S-02.2.e5 | a record of 720 bytes: the prefix `1\tsecurity: ` then `😀` repeated and ASCII padding | under the rebuilt guest | the record is kept and decoded |

Rule: the generated SDK holds no per-byte check, and the committed SDK is the generated one.

| ID | Given | When | Then |
|---|---|---|---|
| S-02.1.e1 | the triage contract | `generate.py --check hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py` runs | exits 0 |
| S-02.1.e2 | the committed `sdk.py` with one byte changed | `--check` runs | exits non-zero |
| S-02.1.e3 | any generated SDK | its text is searched for a loop over a record's bytes | none is found |

Rule: under CPython the SDK keeps its old behaviour.

| ID | Given records | When test 7.2 runs the SDK under CPython | Then |
|---|---|---|---|
| S-02.3.e1 | `457\tfix a crash`, `café` | it runs | both are kept |
| S-02.3.e2 | `\xff\xfe`, `\xed\xa0\x80` | it runs | both are skipped, before the question |

### S-03 Every committed record names the new guest

Rule: a re-recorded record names the new guest and replays byte for byte. A record and a guest whose hashes differ are refused.

| ID | Given | When | Then |
|---|---|---|---|
| S-03.1.e1 | `hyalos-os/evidence/contract/seed-0.record`, re-recorded | it is replayed on the process backend and on KVM | each replay writes the record's own bytes |
| S-03.1.e2 | each of the other seven evidence records, re-recorded | `capsules_11_2` replays it on both backends | each passes |
| S-03.1.e3 | a re-recorded record, and the new guest with one byte changed, made in memory by the test | the record is verified against that guest | it is refused for the hash mismatch (`context.md` §1, Who reads the guest's hash); no committed file holds the changed guest |
| S-03.2.e1 | the regenerated golden set | `hyalos-os/verify/tests/cli.rs` runs | passes |
| S-03.2.e2 | the golden directory before regeneration | `capsules_make_golden_v5` regenerates it | every key file (`provider-root.key`, `provider-root.der`, `notary.key`, `notary.pub`, `operator.key`, `operator.pub`, `log.key` and `log.pub`) is byte-for-byte unchanged, and the records, salts, attestations, replies and reports are rewritten with the system clock at regeneration |

Rule: the old hash survives only as history.

| ID | Given the finished tree | When it is searched for `590822a7…` | Then |
|---|---|---|---|
| S-03.3.e1 | the eleven `spikes/438/evidence/micropython-*.json` | the search runs | they match, and are unchanged |
| S-03.3.e2 | `hyalos-os/` (records, golden files, tests) | the search runs | nothing matches |
| S-03.4.e1 | `spikes/438/README.md` | it is read | it gives the new size and hash, and names the commit that holds the old guest |

Rule: every change in a re-recorded case's output is written down.

| ID | Given | When the new record is compared with the old | Then |
|---|---|---|---|
| S-03.5.e1 | a case whose answers, effect and result are the same | they are compared | the progress file lists it as unchanged |
| S-03.5.e2 | a case whose result differs under unicode `str` | they are compared | the progress file lists the case, the old and new values, and the reason |

### S-04 The `accepts` limits hold for non-ASCII data

Rule: each fill's R_max is measured on its own, and every fill must reach the declared 720.

| ID | Given a size tried by the search | When it runs the four fills | Then |
|---|---|---|---|
| S-04.1.e1 | every fill ends `result ok 200 effects 1` | the search records it | it counts toward each fill's R_max |
| S-04.1.e2 | ASCII ends ok but the 4-byte fill ends `OutOfFuel` | the search records it | it counts toward ASCII's R_max only, and the 4-byte fill's search goes lower |
| S-04.1.e3 | a fill ends `MemoryError` | the search records it | it does not count for that fill, and the reason is printed |

Rule: the declared limits stay ADR-0139's, and every fill finishes at them.

| ID | Given | When | Then |
|---|---|---|---|
| S-04.2.e1 | every fill's R_max is at least 960 | the limits are derived | `record_bytes` stays 720, `bytes` 144,000 |
| S-04.2.e2 | a fill's R_max is 959 | the limits are derived | `floor(0.75 × 959)` is 719, below 720: the slice stops |
| S-04.3.e1 | 200 records of 720 bytes, 4-byte fill | it runs on the process backend and on KVM | both end `result ok 200 effects 1` |
| S-04.3.e2 | a record of 721 bytes in any fill | it is offered to the task | the contract refuses it as past `accepts` |

Rule: the table lives in a successor ADR, and the contract and tests follow it.

| ID | Given | When | Then |
|---|---|---|---|
| S-04.4.e1 | the successor ADR | `contract_tests.rs` reads its table | the contract's `record_bytes`, `bytes` and `questions` equal it |
| S-04.4.e2 | ADR-0139 after the change | it is diffed with its committed text | only its Status line differs |
| S-04.5.e1 | the triage contract | it is diffed with its committed text | it is unchanged |
| S-04.5.e2 | the committed `sdk.py` | `--check` runs against the unchanged contract | exits 0 |

### S-05 The guest change has its own ADR

Rule: the guest ADR states the change, the patch and its rejected options, and each ADR becomes Accepted only in its pull request's last commit.

| ID | Given | When | Then |
|---|---|---|---|
| S-05.1.e1 | the guest ADR | it is read | it names the patch file, the upstream function it changes, the new hash, and the three rejected options with reasons |
| S-05.1.e2 | `hyalos-os/review/scope.toml` | it is diffed | it is unchanged |
| S-05.2.e1 | any commit before a pull request's last | the ADRs are read | each new ADR that pull request adds is Proposed |
| S-05.2.e2 | the last commit | the ADRs and `docs/adr/README.md` are read | the new ADRs are Accepted, and once S-04.4's ADR is, ADR-0139 is marked superseded |

## Failure modes

| Failure | Trigger | Expected behaviour | What the user sees | Criterion |
|---|---|---|---|---|
| The patched check is looser than strict UTF-8 | A patch bug lets through an overlong form, a surrogate or a code point above U+10FFFF | The SDK keeps the record. If it reaches a question, the monitor refuses it; if `script.py` counts it as `other` without asking, the count is wrong | The run ends refused `ModelRefused`, or `ok` with a wrong count; the S-01.1 tests fail before merge | S-01.1 |
| The patched check is stricter than strict UTF-8 | A patch bug rejects a valid sequence, such as U+10FFFF | The SDK skips a valid record; its effect is lost | A count lower than the data warrants; the S-01.1 tests fail before merge | S-01.1 |
| The patch does not apply | The upstream tree differs from what the patch expects | `build.sh` stops and writes no guest | `build.sh` exits non-zero; the committed guest is unchanged | S-01.3 |
| The builds differ | Non-determinism inside one run | `build.sh` stops | `build.sh: the two builds differ` | S-01.2 |
| A rebuild does not give the committed bytes | An unpinned `python3` or `make`, or a stale cached image (`context.md` §2, Area A, Containerfile), changes the output while both builds agree | The rebuild is a stop, never a new commit of the guest | The printed hash differs from `spikes/438/README.md`'s | S-01.2 |
| The upstream fetch fails | No network, or GitHub unreachable | `build.sh` stops and writes no guest | `build.sh: cannot fetch v1.29.0 from https://github.com/micropython/micropython` | S-01.3 |
| The container tool, its image build or the host `patch` is missing or fails | docker or podman absent, the apt archive unreachable, a pinned package gone, or no `patch` on the host | `build.sh` exits non-zero under `set -e` before the guest is copied, so no guest is written | A non-zero exit; a missing `patch` prints a `build.sh:` line naming it | S-01.3 |
| The rebuilt guest gains an import | Unicode support pulls in a symbol the port does not define | A stop: the import list is the host surface the monitor allows | `capsules_12_4` lists an import beyond the four `hyalos.abi/2` calls | A1 (Slice 1, 1.1) |
| A failed decode escapes the SDK | The SDK lets decode's failure end the script | The run ends `error` instead of skipping | `finish` of `error UnicodeError` | S-02.2 |
| A record still names the old guest | One record or golden file is missed by re-recording | The verifier refuses the mismatch | A failing replay or verify test in CI | S-03.1, S-03.3 |
| A fill cannot finish at the declared limit | The native check or unicode `str` costs more fuel than expected | The slice stops before the ADR is written | A recorded stop naming the fill and its R_max | S-04.2, S-04.3 |
| A test still reads ADR-0139 | `contract_tests.rs` keeps `include_str!` of ADR-0139 after the table moves | The test reads a superseded ADR | A review finding, or a failing `contract_tests` assertion | S-04.4 |
| The script's output changes under unicode `str` | Character-based `len`, slicing or comparison in `script.py` | The re-recorded records show the change | A listed difference in the progress file | S-03.5 |
