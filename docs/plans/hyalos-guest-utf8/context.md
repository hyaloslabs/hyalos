# Context — what exists today

Every citation below was checked on 2026-11-29 at commit `1445311`. Preflight (README rule 2) means
re-checking the ones your slice touches.

## 1. Repository shape

- **Two Cargo workspaces and a spike directory.** The main workspace (`core/`, `crates/`) holds no hyalOS code. hyalOS is its own workspace with its own lockfile (`CLAUDE.md:3`, `hyalos-os/Cargo.toml:1-5`). `spikes/438/` is in neither workspace and is not trusted core (`spikes/438/README.md:5-6`). The toolchain is pinned to Rust 1.99.1 (`rust-toolchain.toml:2`).
- **The MicroPython guest is a committed binary, not a build product.** `spikes/438/guests/micropython.wasm` is 249,874 bytes with SHA-256 `590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40` (`spikes/438/README.md:103-104`; the same hash was recomputed from the file). No CI workflow builds it: the only mentions of `spikes/438/` in `.github/` are the path filter that makes a change there run the `hyalos-os` job (`.github/workflows/ci.yml:68-70`). It is built by hand with `spikes/438/micropython/build.sh`.
- **The build.** `build.sh` fetches MicroPython tag `v1.29.0` and stops unless it is commit `0fd6c573ea815774668bbb16b8e197c8822368b2` (`spikes/438/micropython/build.sh:22-24`, `:38-47`). Each build starts from a clean `git archive` of that commit, copies `spikes/438/micropython/port/` to `ports/hyalos`, runs `make`, then Binaryen's Asyncify pass and `-Os` (`spikes/438/micropython/build.sh:52-64`). It builds twice and fails unless the two outputs are byte-identical (`spikes/438/micropython/build.sh:66-70`), then prints the size and SHA-256 (`spikes/438/micropython/build.sh:74`). The toolchain container is `ubuntu@sha256:562111b8...`, clang-18 and lld-18 `1:18.1.3-1ubuntu1`, binaryen `108-1`; `python3` and `make` are not pinned (`spikes/438/micropython/Containerfile:9-12`). The upstream tree is never in this repository: it is fetched into a cache directory (`spikes/438/micropython/build.sh:30-31`).
- **The upstream check.** In the pinned upstream tree (fetched by `build.sh`, not in this repository), `unicode_encoding_check` at `py/unicode.c:183-209` is the only UTF-8 check `bytes.decode` and `str(b, "utf-8")` use (`py/objstr.c:301-316`, under `MICROPY_PY_BUILTINS_STR_UNICODE_CHECK`). It counts continuation bytes from the lead byte and refuses only a lead of `F8` or above, a stray continuation byte, or a cut sequence, so it accepts overlong forms, surrogates and code points above U+10FFFF. The Facilitator read it in the cache tree at commit `0fd6c573` on 2026-11-29; an executor confirms it at preflight from the tree `build.sh` fetches.
- **The guest's configuration.** `mpconfigport.h` sets `MICROPY_CONFIG_ROM_LEVEL` to `MICROPY_CONFIG_ROM_LEVEL_MINIMUM` (`spikes/438/micropython/port/mpconfigport.h:7`), then adds only `bytearray`, `MICROPY_CPYTHON_COMPAT` and slices (`spikes/438/micropython/port/mpconfigport.h:22-24`). The file does not mention `MICROPY_PY_BUILTINS_STR_UNICODE`. The port's own sources are `main.c`, `sjlj.c` and MicroPython's `shared/libc/string0.c`, with the core objects from `py/py.mk` (`spikes/438/micropython/port/Makefile:9`, `:33`, `:36`). `_hyalos.read` hands the script a `bytes` object (`spikes/438/micropython/port/main.c:59-69`), and a record is capped at `RECORD_CAP` 16384 (`spikes/438/micropython/port/main.c:31`).
- **The spike rig is gone.** The `spike-contract` and `spike-profile-2` features, the `spike-run` and `spike-task` commands and the `hyalos.spike/` profiles are removed from `hyalos-os/`. `hostile.sh`, `measure.sh`, `kernel.sh`, `micropython/run.sh` and `monty/run.sh` no longer build, and what is left under `spikes/438/` is history read as committed files (`spikes/438/README.md:10-19`). No `Cargo.toml` under `hyalos-os/` declares either feature (checked: `hyalos-os/monitor/Cargo.toml:31-38`, `hyalos-os/audit/Cargo.toml:11-13`, `hyalos-os/kernel-image/Cargo.toml:13-14`). A default build refuses a version 4 or 5 run naming `hyalos.spike/1` before any backend starts (`hyalos-os/audit/tests/no_spike_profile.rs:41-72`).
- **Where the guest runs today.** The task is a version 5 run: contract, generated SDK, script, then data records, under `hyalos.profile/2` with 200,000,000 fuel and 4 MiB (`hyalos-os/profile/src/lib.rs:62-69`, `docs/adr/0139-the-triage-contract-accepts.md:7`). The triage task lives in `hyalos-os/tasks/triage/` (`contract`, `sdk.py`, `script.py`, `measure-accepts.sh`). The SDK is generated from the contract by `hyalos-os/generate/generate.py` (`hyalos-os/generate/generate.py:1-12`) and the committed `sdk.py` must equal the generator's output (`hyalos-os/monitor/tests/generate.rs:470-480`).
- **Who reads the guest's hash.** The verifier compares the SHA-256 of the guest it is given with the run record's `guest_sha256` and refuses a mismatch (`hyalos-os/audit/src/audit.rs:99-101`). The task identity folds the guest hash in (`hyalos-os/audit/src/record.rs:266-267`, `:285-286`). No Rust source holds the guest hash as a literal: a search for it finds only data files (see §2, Area E).
- **UTF-8 at the monitor.** A live question that is not UTF-8 is refused `ModelRefused` by Rust's `std::str::from_utf8` (`hyalos-os/monitor/src/live.rs:289`, `hyalos-os/ABI.md:109`). Rust's check is strict: it rejects overlong forms, surrogates and code points above U+10FFFF. The monitor's own check is out of scope in the Brief and stays as it is.
- **Test runner.** `cargo test` in the hyalOS workspace, with `task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches` and `HYALOS_REQUIRE_KVM=1` in CI (`.github/workflows/ci.yml:294-298`). The generator tests need `python3` (`hyalos-os/monitor/src/generate_tests.rs:35-50`). Tests that need KVM skip without it unless the variable is set (`CLAUDE.md:44`).
- **Docs rules that bind this work.** An Accepted ADR's Context, Decision and Consequences are never edited; a successor ADR is written and only the old one's Status line and row change. A feature's ADR goes in as Proposed and is set to Accepted in the pull request's last commit (`CLAUDE.md:11-12`). The newest ADR is 0144 (`docs/adr/README.md:160`), so the next free number is 0145. The `lines` budget counts Rust only, so a patch file or C source adds nothing to it (`crates/xtask/src/hyalos.rs:43-50`).

## 2. What this work changes

Slice numbers are set by `plan.md`. "Changed" below means the Brief names the file's behaviour as changing.

### Area A. The guest and its build

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `spikes/438/micropython/port/mpconfigport.h` | 7, 22-24 | Builds at `MICROPY_CONFIG_ROM_LEVEL_MINIMUM`; no `MICROPY_PY_BUILTINS_STR_UNICODE`, so `str` has no unicode support and `bytes.decode` checks nothing | changed |
| `spikes/438/micropython/build.sh` | 20-24, 52-64, 66-70 | Pins the upstream commit, extracts a clean tree, copies the port in, builds twice and compares; applies no patch | changed |
| `spikes/438/micropython/Containerfile` | 9-12 | Pins the toolchain image; `python3` and `make` unpinned, which the file says could change the guest's bytes without the two-build compare showing it | kept |
| `spikes/438/micropython/port/Makefile` | 5-9, 33-37 | Builds `py/py.mk` core plus the port's three C files | kept |
| `spikes/438/micropython/port/main.c`, `sjlj.c` | main.c 31, 59-69 | The `run` loop, native `_hyalos` module, Asyncify setjmp/longjmp | kept |
| `spikes/438/guests/micropython.wasm` | whole file | The committed guest, 249,874 bytes, hash above | changed (new bytes, new hash) |
| `spikes/438/README.md` | 80-106 | Records the guest's size, hash, upstream commit and toolchain | changed (new hash and size) |
| `spikes/438/micropython/run.sh` | 25-29 | Builds with `--features spike-contract` and `kernel.sh hyalos.spike/1`, neither of which exists | kept as history |

### Area B. The SDK generator and the triage task

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/generate/generate.py` | 225-262 | `_utf8(data)` in the SDK template: returns True for an all-ASCII record using two `int.from_bytes` operations (229-230), otherwise walks every byte in Python with strict ranges (E0, ED, F0, F4 handled, lines 231-261) | changed |
| `hyalos-os/generate/generate.py` | 298-307 | `read_inputs`: for each record, `if _utf8(record): records.append(record.decode())`; a non-UTF-8 record is skipped | changed |
| `hyalos-os/generate/generate.py` | 226-228 | The comment says the guest's MicroPython has no `max` and its `decode` checks nothing | changed with the template |
| `hyalos-os/tasks/triage/sdk.py` | 12-49, 63-72 | The committed generated SDK: the same `_utf8` and `read_inputs`, plus the contract echoed in its header line 2 | changed (regenerated; must equal the generator's output) |
| `hyalos-os/tasks/triage/script.py` | 15-26, 29-40 | `clip` cuts a title to `TITLE_MAX` 4096 UTF-8 bytes at a code-point boundary, using `len(title)`, `.encode()` and `.decode()`; `number` compares characters | kept unless the rebuilt guest changes its output |
| `hyalos-os/tasks/triage/contract` | 1 | `accepts`: records 200, record_bytes 720, bytes 144000; `questions` 200; `code` 2 | changed only if the re-measurement moves a limit |
| `hyalos-os/monitor/tests/generate.rs` | 347-375, 470-480, 497-503 | Test 7.2 runs the generated SDK on records `\xff\xfe`, `\xed\xa0\x80` and `café` and expects the first two skipped; the committed SDK must equal the generated one; `--check` passes it | kept; may gain cases |

### Area C. Checks that stay as they are

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/monitor/src/live.rs` | 289 | Refuses a non-UTF-8 question `ModelRefused` with `from_utf8` | kept (out of scope) |
| `hyalos-os/ABI.md` | 109 | Documents the `ModelRefused` row for `infer` | kept |
| `hyalos-os/monitor/src/inputs.rs` | 125 | A one-line input record must be non-empty, hold no newline and pass `from_utf8` (a host-side input check) | kept |
| `hyalos-os/audit/src/record.rs` | 11 | `MAX_QUESTION` 4096 bytes, the host's bound on one question | kept |

### Area D. The `accepts` limits and their ADR

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `docs/adr/0139-the-triage-contract-accepts.md` | 19-22, 24, 109-115 | Accepted. Table of `records` 200, `record_bytes` 720, `bytes` 144,000, `questions` 200, each with the KVM record hash `bab5dca5...`; R_max 960; the limits are measured on ASCII records and a few long non-ASCII titles can end a run `OutOfFuel` (113), at about 60,000 fuel per byte of a walked record; issue #532 tracks this (113) | kept unedited; a successor ADR is written (`CLAUDE.md:11-12`) |
| `docs/adr/README.md` | 155, 160 | The row for 0139 (Accepted) and the last row, 0144 | changed (new rows; the old row's Status moves if 0139 is superseded) |
| `hyalos-os/tasks/triage/measure-accepts.sh` | 1-13, 45-79, 81-110, 112-127 | `search` halves from 16384 and bisects for R_max; `declared` runs the committed contract on process and KVM and writes `largest.record`; `input` frames a largest input. Its records are `<n>\t` plus `security: ` padded with `a`, all ASCII (13-14, python at about 117-121) | changed |
| `hyalos-os/monitor/src/contract_evidence_tests.rs` | 20-29, 43-49, 96-148, 158-208 | `capsules_make_accepts_search` (ignored) does the measurement; `padded` builds ASCII records; `TITLE` is `security: `; `CASES` lists the 8 committed records | changed |
| `hyalos-os/monitor/src/contract_tests.rs` | 800-816, 821-840, 1039-1046 | `ADR_0139` is `include_str!`'d; `adr_limit` reads its table rows; `capsules_8_3` (821-840) asserts the contract's limits equal the ADR's table through `adr_limit`; `capsules_11_6` (1039-1046) hard-codes 720, 144000 and 200 and names ADR 0139 only in its name and doc comment | changed when the table moves to a successor ADR |
| `docs/adr/0140-the-question-limit-ceiling.md` | 17-20, 35 | Accepted. Cites "200 records of 720 bytes, ADR 0139" as the largest accepted input of its live measurement | kept unedited |

### Area E. Records, golden files and tests that name the old guest's hash

The hash `590822a7...` appears in exactly 24 files outside this pack, `spikes/438/README.md` among them (a search of the whole tree, text and binary alike). Every other `guest_sha256` in the repository names a different guest.

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/evidence/contract/{seed-0,largest,heap-cut,choice-bug,choice-feature,choice-security,choice-other,non-utf8}.record` | line 6 of each | Eight version 5 run records, `guest_sha256` the old hash; `capsules_8_make_v5_records` (ignored) writes seven of them, `measure-accepts.sh declared` writes `largest.record` (`hyalos-os/monitor/src/contract_evidence_tests.rs:281-296`, `hyalos-os/tasks/triage/measure-accepts.sh:81-110`) | changed (re-recorded) |
| `hyalos-os/audit/tests/golden/v5/triage.record`, `.record.salt`, `.record.attest/`, `.record.report`, `replies/00000.json` | record line 6 | The golden triage run. `capsules_make_golden_v5` (ignored, needs a `test-trust` `hyalos-verify`) rewrites the whole golden set: the triage and the digest records, salts, attest directories, `replies/` and both `.report` files (`hyalos-os/monitor/src/live_tests.rs:1450-1457`, `:1464-1529`). The report holds a timestamp, so it is not stable across runs (`hyalos-os/audit/tests/golden/v5/triage.record.report:12`) | changed (regenerated as a set) |
| `spikes/438/evidence/micropython-{triage-0,triage-7,no-notify,hostile-utf8,hostile-record-16384,hostile-record-16385,hostile-numbers,hostile-repr,hostile-heap,hostile-distinct,hostile-collide}.json` | `guest_sha256` field | Eleven spike run records, version 4, profile `hyalos.spike/1` (`spikes/438/evidence/micropython-triage-0.json:2-5`), listed by `spikes/438/evidence/expected.tsv`. A test only checks that the 12 MicroPython cases are listed `both` and that each result case's file exists and is non-empty (`hyalos-os/monitor/src/spike_tests.rs:156-189`). Nothing replays them, and no build knows their profile | kept as history |
| `docs/plans/hyalos-kernel-python/progress/slice-03.md`, `docs/plans/hyalos-kernel-capsules/context.md` | slice-03.md:43 (full hash); capsules context.md:93 (abbreviated `590822a7…3b40`) | Earlier packs' prose that quotes the hash | kept (history) |

Tests and scripts that load the guest by path `spikes/438/guests/micropython.wasm` (the path is fixed in each):

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/monitor/src/contract_tests.rs` | 966-1031 | `capsules_11_2`: replays 4 version 5 records (only the golden triage record uses the MicroPython guest; the other three use the digest and script guests, `:971-979`) plus the 8 evidence records on both backends, and checks the golden triage report byte for byte | kept (follows the new guest) |
| `hyalos-os/monitor/src/contract_evidence_tests.rs` | 20, 362-427, 431-466, 478-600 | Largest, heap-cut, forced-choice and non-UTF-8 cases; `capsules_s_05_2_e1` replays `largest.record` from `hyalos-os/evidence/contract/data/largest.tsv` and asserts every record equals the ASCII `padded(..)` (`:364-376`); `capsules_s_05_2_e4` expects the non-UTF-8 record skipped with one question; replay of `seed-0.record`; guest import checks | kept (follows the new guest) |
| `hyalos-os/monitor/src/generate_tests.rs` | 13, 52-60 | Runs the generated SDK under the guest | kept |
| `hyalos-os/monitor/src/profile_tests.rs` | 371-376 | Loads the guest and `seed-0.record` for the spike-2 refusal test | kept |
| `hyalos-os/monitor/src/live_tests.rs` | 1450-1457 | `golden_cases` names the guest | kept |
| `hyalos-os/verify/tests/cli.rs` | 202-206 | `V5_GOLDEN` pairs `triage.record` with the guest | kept |
| `hyalos-os/audit/tests/no_spike_profile.rs` | 57-65 | Runs the guest in a default build to show the spike profile is refused | kept |
| `hyalos-os/attest/probes/one_process.sh`, `two_machines.sh` | 46, 51 | Live-measurement probes use the guest and the triage contract | kept |

## 3. Shared mechanics to reuse

- **Strict-UTF-8 oracle:** the SDK's `_utf8` ranges (C2-DF; E0 A0-BF; E1-EC and EE-EF; ED 80-9F; F0 90-BF; F1-F3; F4 80-8F) are the strict rule the new native check must equal (`hyalos-os/generate/generate.py:233-262`). Test 7.2 already feeds it `\xff\xfe`, `\xed\xa0\x80` and `café` (`hyalos-os/monitor/tests/generate.rs:350-358`), but under CPython (`run_sdk`, `hyalos-os/monitor/tests/generate.rs:98-111`), so it exercises the Python `_utf8` only. A test of the native check must run the guest, as `hyalos-os/monitor/src/generate_tests.rs:53-56` does.
- **Reproducible guest build:** `build()` extracts a clean tree, copies the port, builds in the pinned container with `SOURCE_DATE_EPOCH=0`, and the script compares two builds (`spikes/438/micropython/build.sh:52-70`). A patch applied to the extracted tree belongs inside `build()` so both builds get it.
- **Pinned-upstream check:** the fetch stops unless the tag is the pinned commit (`spikes/438/micropython/build.sh:41-47`).
- **Generator contract:** the SDK is a pure function of the contract's bytes; `generate.py --check <contract> <sdk>` exits 0 only if the SDK is the generated one (`hyalos-os/generate/generate.py:1-12`, `:352-368`).
- **Outcome-search measurement:** `capsules_make_accepts_search` plus `measure-accepts.sh search` and `declared` (`hyalos-os/tasks/triage/measure-accepts.sh:46-70`, `hyalos-os/monitor/src/contract_evidence_tests.rs:96-148`); R_max is the largest `record_bytes` ending `result ok 200 effects 1`, then `record_bytes` is `min(4096, floor(0.75 × R_max))` (`docs/adr/0139-the-triage-contract-accepts.md:24`, `hyalos-os/tasks/triage/measure-accepts.sh:73-77`).
- **Re-recording evidence records:** `capsules_8_make_v5_records` (`hyalos-os/monitor/src/contract_evidence_tests.rs:281-296`) and `measure-accepts.sh declared` (`hyalos-os/tasks/triage/measure-accepts.sh:81-110`, the record path at `:84`).
- **Re-generating the golden set:** `capsules_make_golden_v5` (`hyalos-os/monitor/src/live_tests.rs:1464-1529`).
- **ADR template:** `docs/adr/0000-template.md`; status rules in `CLAUDE.md:11-12`.
- **Guest hash pin:** the verifier's compare (`hyalos-os/audit/src/audit.rs:99-101`); any record naming the old hash verifies only with the old guest's bytes.
- **Profile limits:** `hyalos.profile/2` is `CURRENT`, fuel 200,000,000 (`hyalos-os/profile/src/lib.rs:62-69`; the fuel figure at `:50` is profile 1's, and `docs/adr/0139-the-triage-contract-accepts.md:7` states profile 2's as the same 200,000,000).

## 4. How verification works here

hyalOS is verified by its own workspace in CI's `hyalos-os` job (`.github/workflows/ci.yml:273-310`); the `cargo xtask` lines run in the `lint` job (`.github/workflows/ci.yml:106-123`), which also runs `cargo xtask hyalos-unsafe`, `review-scope` and `review-package`:

- `cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check`
- `cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches -- -D warnings`
- `cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings`
- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches`
- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile`
- `cargo xtask layout`
- `cargo xtask lines`
- `cargo xtask docs`

- Expected: every command exits 0. CI sets `HYALOS_REQUIRE_KVM=1`, so the KVM legs run and a host without KVM fails. Without it a KVM leg is skipped, and a skip is not a pass: say which ran (`CLAUDE.md:44`). The main workspace's commands are in `CLAUDE.md:33-39`.
- **Rebuild the guest:** `spikes/438/micropython/build.sh` needs docker (or `CONTAINER=podman`) and network on a first run. It ends with `micropython.wasm: <bytes> bytes, sha256 <hash>` after the two builds compare equal, or `build.sh: the two builds differ` (`spikes/438/micropython/build.sh:70`, `:74`). CI does not run it, so a rebuild's reproducibility is shown only by that script.
- **Re-measure `accepts`:** `hyalos-os/tasks/triage/measure-accepts.sh search`, then `declared <record_bytes>`; the `declared` leg needs KVM and writes `hyalos-os/evidence/contract/largest.record` (`hyalos-os/tasks/triage/measure-accepts.sh:1-13`). Its output is the form ADR-0139 prints, with `outcome <size> ok|failed`, `reason`, `fuel` lines.
- **Re-record:** the ignored tests named in Area E, run with `--ignored` in a `test-trust` build, as their doc comments say (`hyalos-os/monitor/src/contract_evidence_tests.rs:278-285`, `hyalos-os/monitor/src/live_tests.rs:1461-1465`).
- **Behaviour with no test:** that the patched native check equals Rust's `str::from_utf8` has no test today. The nearest existing evidence is test 7.2 (CPython only) and `capsules_s_05_2_e4` (non-UTF-8 record skipped under the guest, one question). Proving equality needs a new test that runs the guest.
- The path filter runs the `hyalos-os` job for any change under `hyalos-os/` or `spikes/438/` (`.github/workflows/ci.yml:70`).

## 5. Glossary

| Term | Meaning |
|---|---|
| guest | The WebAssembly module a run executes; here `spikes/438/guests/micropython.wasm`, MicroPython compiled for `wasm32-unknown-unknown` |
| guest hash | The SHA-256 of the guest's bytes, stored as `guest_sha256` in a run record and compared by the verifier (`hyalos-os/audit/src/audit.rs:99`) |
| data record | One input record after the task's contract, SDK and script; the thing `_utf8` checks and a question may be asked about |
| run record | A transcript file a run writes (`*.record`, `*.json` under `spikes/438/evidence/`); never confused with a data record |
| SDK | The Python module `hyalos-os/generate/generate.py` writes from a contract; `hyalos-os/tasks/triage/sdk.py` is the committed copy |
| `_utf8` | The SDK's Python function that reports whether a data record is UTF-8; today a walk in Python |
| skip | The SDK's treatment of a non-UTF-8 data record: left out of `read_inputs`, before any question (`hyalos-os/generate/generate.py:305-306`) |
| strict UTF-8 | What Rust's `str::from_utf8` accepts: no overlong form, no surrogate, nothing above U+10FFFF |
| loose check | MicroPython v1.29.0's `unicode_encoding_check` (`py/unicode.c:183-209` upstream), which checks only lead and continuation bytes (§1, The upstream check) |
| ROM level | MicroPython's feature preset, `MICROPY_CONFIG_ROM_LEVEL`; the guest uses `_MINIMUM` (`spikes/438/micropython/port/mpconfigport.h:7`) |
| fuel | `wasmi`'s instruction budget, 200,000,000 per run under profile 2; running out ends the run `OutOfFuel`, a refusal (`docs/adr/0139-the-triage-contract-accepts.md:7`, `:35`) |
| `accepts` | The contract's input limits: `records`, `record_bytes`, `bytes` (`hyalos-os/tasks/triage/contract:1`) |
| R_max | The largest `record_bytes` at which 200 records still end `result ok 200 effects 1` on the process backend (`docs/adr/0139-the-triage-contract-accepts.md:24`) |
| `ModelRefused` | The monitor's refusal for a live question that is not UTF-8, or an answer out of type (`hyalos-os/ABI.md:109`) |
| golden set | The committed stand-in-signed v5 records, keys, replies and reports under `hyalos-os/audit/tests/golden/v5/`, trusted only by a `test-trust` build (`.gitleaks.toml:7-8`) |
| spike rig | The removed Python-guest spike machinery behind `spike-contract` and the `hyalos.spike/` profiles (`spikes/438/README.md:10-19`) |
| ADR | A repository ADR under `docs/adr/` (never edited once Accepted); distinct from this pack's `decisions/` |
| fill | One of the four record forms the `accepts` search measures: `ascii`, or the `<n>\tsecurity: ` prefix followed by `é` (2 bytes), `一` (3 bytes) or `😀` (4 bytes) repeated, padded with `a` (`prd.md` S-04.1) |
| pinned upstream | MicroPython `v1.29.0` at commit `0fd6c573ea815774668bbb16b8e197c8822368b2` (`spikes/438/micropython/build.sh:23-24`) |
