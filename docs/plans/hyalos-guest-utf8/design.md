# Design

Drafted on 2026-11-29 at commit `1445311` from `prd.md`, `context.md` and `decisions/` ADR-001 to ADR-007. A citation to `context.md` names its section. A `path:line` citation that `context.md` does not hold was opened at that commit.

## 1. Architecture

The work has four parts: a patched guest build, a generated SDK that uses the guest's own decode, the committed evidence re-recorded against the new guest, and a four-fill measurement of `accepts` whose table goes into a successor repository ADR. The trusted Rust monitor does not change. Its strict `from_utf8` at the question (`context.md` §1, UTF-8 at the monitor; §2, Area C) stays the last check. If the guest's check is wrong, a run can skip a record, end `ModelRefused`, or end `ok` with a wrong count; that is a guest bug, caught before merge by S-01.1 and reproducible from the record, not a new trust boundary (ADR-007).

```mermaid
flowchart LR
  P["strict-utf8.patch"] --> B["build.sh build()"]
  H["mpconfigport.h: unicode str on"] --> B
  U["pinned upstream tree v1.29.0"] --> B
  B --> G["guests/micropython.wasm (new hash)"]
  C["triage contract (unchanged)"] --> GEN["generate.py template"]
  GEN --> SDK["tasks/triage/sdk.py"]
  G --> RUN["execute_as v5: contract, SDK, script, data"]
  SDK --> RUN
  RUN --> MON["monitor: from_utf8 at infer (unchanged)"]
  RUN --> REC["evidence records and golden set"]
  RUN --> MEAS["measure-accepts.sh: four fills"]
  MEAS --> ADR2["successor ADR: accepts table"]
  ADR2 --> CT["contract_tests.rs reads the table"]
  G --> ADR1["guest ADR: patch, size, hash"]
  REC --> VER["verifier and replay: guest hash compare"]
```

Each component does this:

- **The patch** (serves S-01.1, S-01.2, S-05.1). One committed file, `spikes/438/micropython/strict-utf8.patch`, sits beside `build.sh` (ADR-002). It changes only the UTF-8 mode of `unicode_encoding_check` in the pinned tree's `py/unicode.c` (`context.md` §1, The upstream check). After the patch, the function accepts exactly the byte strings `std::str::from_utf8` accepts, and its ASCII mode is unchanged (ADR-001). The rule it must equal is the SDK walk's ranges (`context.md` §3, Strict-UTF-8 oracle): C2–DF; E0 then A0–BF; E1–EC and EE–EF; ED then 80–9F; F0 then 90–BF; F1–F3; F4 then 80–8F. Each of these leads is followed by the right number of 80–BF continuation bytes, the second byte's range as given. Every other lead fails.
- **The configuration** (serves S-01.1, S-01.4). `spikes/438/micropython/port/mpconfigport.h` gains one line, which turns on `MICROPY_PY_BUILTINS_STR_UNICODE` after the ROM level and the existing additions (`context.md` §2, Area A, lines 7 and 22–24). The check `MICROPY_PY_BUILTINS_STR_UNICODE_CHECK` follows by default (prd A1), and so does the builtin `UnicodeError`, a `ValueError` subclass (`py/objexcept.c:363-366` and `py/modbuiltins.c:765-767` upstream, each under `#if MICROPY_PY_BUILTINS_STR_UNICODE`). No other feature is turned on.
- **The build** (serves S-01.2, S-01.3). `build.sh`'s `build()` applies the patch to the freshly extracted tree, before the port is copied in and before `make`. Both builds therefore get it (`context.md` §3, Reproducible guest build; ADR-001). Nothing else in the fetch, the pin check, the container or the two-build compare changes. The Containerfile is kept (`context.md` §2, Area A).
- **The guest and its record** (serves S-01.2, S-03.4). The rebuilt guest replaces `spikes/438/guests/micropython.wasm` in place (ADR-002). `spikes/438/README.md` records the new size and hash, and names a commit whose tree holds the old guest's bytes (ADR-003).
- **The SDK** (serves S-02.1, S-02.2, S-02.3). The generator's template drops `_utf8` and the comment above it (`context.md` §2, Area B, `generate.py` 225–262 and 226–228). `read_inputs` decodes each record once. A record whose decode raises `UnicodeError` is left out, and every other record is kept in order. The committed `sdk.py` is regenerated (`context.md` §3, Generator contract).
- **The evidence** (serves S-03.1 to S-03.5). The eight records under `hyalos-os/evidence/contract/` and the golden set under `hyalos-os/audit/tests/golden/v5/` are re-recorded with the existing ignored writers (`context.md` §3, Re-recording evidence records; Re-generating the golden set). The golden set keeps its keys (ADR-005). The eleven version 4 spike records are not touched (ADR-003).
- **The measurement** (serves S-04.1 to S-04.3). `measure-accepts.sh` and `capsules_make_accepts_search` learn to use a **fill**, so each fill's R_max is searched on its own (ADR-004). A ninth evidence record, `largest-wide.record`, pins the 4-byte fill at the declared limits.
- **The ADRs** (serves S-04.4, S-05.1, S-05.2). The guest ADR is `docs/adr/0145-…`. The successor to ADR-0139 is `docs/adr/0146-…`, which takes the whole table. Both numbers follow from `context.md` §1, Docs rules that bind this work, and from the order in which the work lands. ADR-0139 changes only its Status line and its README row.

**An order the slices must keep.** The new SDK under the old guest would keep every non-UTF-8 record, because the old guest's decode checks nothing (`context.md` §1, The guest's configuration). `capsules_s_05_2_e4` would then fail. Every v5 record names the guest's hash and embeds the SDK's bytes, so a new guest without re-recorded records fails CI's replay (`context.md` §1, Who reads the guest's hash). So the committed guest, the regenerated `sdk.py` and every re-recorded v5 record land in the same pull request. The patch, the configuration line and the `build.sh` step can land before the guest, since nothing in CI builds the guest (`context.md` §1). The four-fill measurement and the successor ADR need the new guest and SDK, so they come after.

**Who runs what** (ADR-006). The executor runs `build.sh`, every process-backend run, the re-record writers and the search, all in a `test-trust` build with the stand-in model. No slice runs KVM locally. Every KVM leg is a CI test under `HYALOS_REQUIRE_KVM=1` (`context.md` §1, Test runner). In particular, `measure-accepts.sh declared` loses its local KVM leg (`hyalos-os/tasks/triage/measure-accepts.sh:101-109`): the successor ADR's record-hash column holds the hash of the record written on the process backend, and CI's `committed_case` for that record shows KVM writes the same bytes.

## 2. Contracts

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `spikes/438/micropython/strict-utf8.patch` (S-01.1, S-05.1) | The pinned upstream tree at `0fd6c573…`, extracted by `git archive` (`spikes/438/micropython/build.sh:55`) | `py/unicode.c` whose UTF-8 mode accepts exactly `std::str::from_utf8`'s set | It does not apply to the tree: the build fails (next row) | One file. It touches `py/unicode.c` only, unless preflight finds another loose path (prd A3), which then widens it as a recorded deviation. The ASCII mode is unchanged. It is applied only to the pinned commit |
| `mpconfigport.h` unicode line (S-01.1, S-01.4) | The existing port configuration | `MICROPY_PY_BUILTINS_STR_UNICODE` on, its check and `UnicodeError` on by upstream default | A build that needs a further configuration line or source file: a recorded deviation. A new WebAssembly import: a stop (ADR-006) | Adds unicode `str` and its check only. No float, `max`, `min` or `set` |
| `build.sh` `build()` patch step (S-01.2, S-01.3) | `$work`, freshly extracted (`spikes/438/micropython/build.sh:53-55`); the committed patch | A patched tree, then the port copy and `make` exactly as today (`:56-63`) | Patch fails to apply: exits non-zero through `fail`, with a message naming the patch and `$SHA`. A tag that is not the pinned commit still stops with `not the pinned` (`:44`) | Applied inside `build()`, so both builds get it. Applied on the host by a tool that needs no repository in `$work`. No `.git` is created in `$work`. Any failure happens before `cp` to `$out` (`:73`), so the committed guest is untouched. The last line keeps its form `micropython.wasm: <bytes> bytes, sha256 <hash>` (`:74`) |
| `spikes/438/guests/micropython.wasm` and `spikes/438/README.md` (S-01.2, S-03.4) | `build.sh` output | New bytes at the same path. README's MicroPython section gives the new size and SHA-256 and names a commit whose tree holds the old guest (`spikes/438/README.md:103-104`) | Size over `GUEST_MAX` 1 MiB: a stop (prd A2). A rebuild whose hash differs from the README's: a stop (ADR-006) | The README hash equals what `build.sh` prints from an empty cache. The named commit is checkable: the SHA-256 of that commit's copy of the guest is `590822a7…3b40`. `1445311` is such a commit |
| Generated `read_inputs` (S-02.1, S-02.2, S-02.3) | Data records from `_hyalos.read(index)` from `_FIRST_DATA` on (`hyalos-os/generate/generate.py:298-307`) | A list of `str`, one per record whose `decode()` succeeds, in input order | A record whose `decode()` raises `UnicodeError` is left out, and the loop goes on. No other exception is caught | One native decode per record. No per-byte loop, no `_utf8`, no ASCII pre-check. Every read comes before any question. CPython behaviour is unchanged, because CPython's `UnicodeDecodeError` is a `UnicodeError`. The template stays a pure function of the contract (`context.md` §3, Generator contract) |
| Fill (S-04.1, S-04.3; the Rust builder lives in the ungated `generate_tests.rs`) | A record number `n`, a size, and one of `ascii`, `2`, `3`, `4` | A record of exactly `size` bytes: `<n>\tsecurity: `, then `é`, `一` or `😀` repeated while a whole character fits, then ASCII `a` to the size. `ascii` is today's `padded` (`hyalos-os/monitor/src/contract_evidence_tests.rs:43-49`) | None: a size below the prefix truncates the prefix as `padded` does | Every record is valid UTF-8 and never cuts a character. The Rust builder in `contract_evidence_tests.rs` and the Python writer in `measure-accepts.sh input` give the same bytes for the same arguments |
| `capsules_make_accepts_search` (S-04.1, S-04.3) | `CAPSULES_RECORD_BYTES`, `CAPSULES_RECORD_OUT`, `CAPSULES_BACKEND` as today (`hyalos-os/monitor/src/contract_evidence_tests.rs:90-148`), plus `CAPSULES_FILL` (`ascii` when unset) | `outcome <size> ok\|failed`, `reason`, `fuel` lines as today. In declared mode, the record at `CAPSULES_RECORD_OUT` | An unknown fill: panic | `ok` only for exactly `result ok 200 effects 1` (`:135-136`). Any other reason, `MemoryError` included, is `failed` with its reason printed |
| `measure-accepts.sh search` (S-04.1, S-04.2) | None | For each fill in turn, the steps as today (halve from 16384, bisect, edge check; `hyalos-os/tasks/triage/measure-accepts.sh:45-73`), then `R_max <fill> = <n>` and `record_bytes <fill> = min(4096, floor(0.75 * n)) = <m>` | Any fill with `m` below 720: prints which fill and exits non-zero (a stop) | Each fill is searched independently. Process backend, seed 0, provisional contract, as ADR-0139's |
| `measure-accepts.sh derive <r_max>` (S-04.2) | A number | The search's `record_bytes` line without the fill name, `record_bytes = min(4096, floor(0.75 * n)) = <m>` | Below 720: exits non-zero | Exactly the arithmetic of `:74-77`. It lets the 959 case be shown without a search |
| `measure-accepts.sh declared <record_bytes>` (S-04.3) | The declared size | `hyalos-os/evidence/contract/largest.record` (ascii) and `largest-wide.record` (fill `4`), on the process backend, each with its SHA-256 | A run not ending `result ok 200 effects 1` fails the step (`contract_evidence_tests.rs:140-145`) | No local KVM leg (ADR-006). The KVM-writes-the-same-bytes proof is CI's `committed_case` for each record (`contract_evidence_tests.rs:261-278`) |
| `measure-accepts.sh input <records> <record_bytes> <out> [fill]` (S-04.3) | As today (`:112-127`), plus an optional fill (`ascii` when absent) | `<out>.tsv` in the fill's form and the framed input | As today | `largest-wide.tsv` is this command's `.tsv` at 200, 720, `4` |
| Evidence set (S-03.1, S-04.3) | `CASES` (`contract_evidence_tests.rs:158-207`) | Nine cases: the eight today plus `largest-wide` (data `largest-wide.tsv`, outcome `result ok 200 effects 1`) | — | `capsules_8_make_v5_records` writes every case but `largest` and `largest-wide`, which `declared` writes (`:281-296`). `capsules_11_2` expects 9 records (`hyalos-os/monitor/src/contract_tests.rs:986`) |
| Successor ADR `docs/adr/0146-…` (S-04.4, S-05.2) | The four searches and the declared runs | The ADR-0139 table form (`docs/adr/0139-the-triage-contract-accepts.md:17-22`): `records`, `record_bytes`, `bytes`, `questions` with limit, derivation, record hash and command, plus each fill's R_max (with `largest-wide.record`'s hash beside the 4-byte fill's) and the search output | — | Limits are 200, 720, 144,000 and 200, unchanged (ADR-004). One table row per field, so `adr_limit` parses it as today (`contract_tests.rs:803-815`); each fill's R_max is outside the field rows. Supersedes ADR-0139 |
| `contract_tests.rs` ADR reader (S-04.4) | `include_str!` of the successor ADR in place of `ADR_0139` (`contract_tests.rs:800`) | `capsules_8_3` asserts against the successor's table through `adr_limit`; `capsules_11_6` hard-codes the values (`contract_tests.rs:1039-1046`) and is unchanged but for the ADR number in its name and doc comment | — | The test ids are kept. The ADR number in names and doc comments follows the successor |
| Guest ADR `docs/adr/0145-…` (S-05.1, S-05.2) | The build result | Records the configuration line, the patch file and the upstream function it changes, the rejected options (loose upstream check alone; keeping the Python walk; the narrow-scan option of ADR-001), the new size and hash, and why the patch is not a `hyalos-os/review/scope.toml` row | — | Proposed until its pull request's last commit (`context.md` §1, Docs rules that bind this work) |
| Guest decode test (S-01.1, S-01.4, S-02.2) | A v5 input framed as `generate_tests.rs` `run` does (`hyalos-os/monitor/src/generate_tests.rs:52-57`): a code 2 contract, its generated SDK, a script, and data records each holding one case | The script decodes each record and finishes with one mark per record. The test compares mark `k` with `std::str::from_utf8(record_k).is_ok()` | A mismatch names the case's bytes | Runs the committed guest on both backends, never CPython (`context.md` §3, Strict-UTF-8 oracle). Cases: every S-01.1 row, plus a boundary sweep of each lead class with its continuation edges (7F, 80, 8F, 90, 9F, A0, BF, C0). Each run holds at most 200 records |

## 3. State machines

### Repository ADR status (S-05.2, S-04.4)

The two new ADRs and ADR-0139 move through the repository's ADR lifecycle (`context.md` §1, Docs rules that bind this work).

```mermaid
stateDiagram-v2
  [*] --> Proposed: added in a pull request's commit
  Proposed --> Accepted: that pull request's last commit, Status line and README row
  Accepted --> Superseded: ADR-0139 only, in the commit that accepts ADR-0146
  Superseded --> [*]
  Accepted --> [*]
```

Illegal transitions:

- Proposed → Accepted in any commit but the pull request's last: S-05.2.e1 requires every earlier commit to show it Proposed.
- Accepted → Proposed: no status moves back. A changed decision is a new ADR.
- Superseded → Accepted: ADR-0139 is not revived. A later change to the limits supersedes ADR-0146.
- Proposed → Superseded: only an Accepted ADR is superseded.
- ADR-0139 Accepted → Superseded in a commit where ADR-0146 is not Accepted: S-05.2 ties both changes to the same commit.
- Any change to an Accepted ADR's Context, Decision or Consequences: not a status transition, and forbidden (`context.md` §1, Docs rules that bind this work).

## 4. Flows

### The guest build (S-01.2, S-01.3)

```mermaid
sequenceDiagram
  participant M as Maintainer
  participant B as build.sh
  participant U as upstream cache
  participant C as toolchain container
  M->>B: run from an empty cache
  B->>U: fetch v1.29.0, check commit is 0fd6c573
  alt not the pinned commit
    B-->>M: fail "not the pinned", no guest written
  end
  loop two builds
    B->>B: rm and extract clean tree with git archive
    B->>B: apply strict-utf8.patch
    alt patch does not apply
      B-->>M: fail, exit non-zero, guest unchanged
    end
    B->>B: copy port to ports/hyalos
    B->>C: make, wasm-opt Asyncify and -Os
    C-->>B: micropython.wasm
  end
  B->>B: compare the two outputs
  alt they differ
    B-->>M: fail "the two builds differ"
  end
  B-->>M: write guest, print size and sha256
```

### A data record through the SDK to the monitor (S-02.2, S-01.1)

```mermaid
sequenceDiagram
  participant S as script.py
  participant K as SDK read_inputs
  participant G as guest runtime (patched decode)
  participant H as monitor
  S->>K: task.read_inputs()
  loop each index from _FIRST_DATA
    K->>H: _hyalos.read(index)
    H-->>K: bytes or None
    alt None
      K-->>S: list of kept str
    else bytes
      K->>G: decode()
      alt strict UTF-8
        G-->>K: str, appended in order
      else not strict UTF-8
        G-->>K: UnicodeError, caught, record left out
      end
    end
  end
  S->>H: _hyalos.infer(schema, question bytes)
  H->>H: from_utf8 on the question (unchanged)
  H-->>S: answer, or refuse ModelRefused
```

### The four-fill measurement and declaration (S-04.1 to S-04.4)

```mermaid
sequenceDiagram
  participant E as Executor
  participant MS as measure-accepts.sh
  participant T as capsules_make_accepts_search
  participant CI as CI hyalos-os job
  loop fill in ascii, 2, 3, 4
    E->>MS: search
    MS->>T: CAPSULES_FILL, CAPSULES_RECORD_BYTES per step
    T-->>MS: outcome, reason, fuel
    MS-->>E: R_max and record_bytes for the fill
  end
  alt any fill below 720
    MS-->>E: exit non-zero, slice stops
  end
  E->>MS: declared 720
  MS->>T: process leg, ascii then fill 4, CAPSULES_RECORD_OUT
  T-->>MS: largest.record, largest-wide.record
  E->>E: write ADR-0146 table, point contract_tests at it
  E->>CI: push
  CI->>CI: committed_case on process and KVM for both records; 2- and 3-byte fill runs on both
```

### Re-recording and proving the evidence (S-03.1, S-03.2)

```mermaid
sequenceDiagram
  participant E as Executor
  participant W as ignored writers
  participant R as replay and verifier
  participant CI as CI hyalos-os job
  E->>W: capsules_8_make_v5_records (test-trust, process)
  E->>W: capsules_make_golden_v5 (keys present, kept)
  W-->>E: records naming the new guest_sha256
  E->>E: compare each new record with the old, list differences
  E->>CI: push
  CI->>R: capsules_11_2, committed_case, cli.rs on process and KVM
  R->>R: sha(guest) equals guest_sha256, else GuestMismatch
  R-->>CI: replays byte for byte, reports equal
```

## 5. Test strategy

| Level | Proves | How | Fixtures and test data |
|---|---|---|---|
| integration (guest) | The patched decode equals `from_utf8`; the SDK's skip under the guest; the out-of-scope features still fail; the 2- and 3-byte fills finish at 720 | `cargo test` in the `test-trust` build (`context.md` §4). Runs the committed guest with `execute_as(5, …)` on the process backend, and on KVM in CI with `HYALOS_REQUIRE_KVM=1` | The S-01.1 rows and the boundary sweep as data records. Scripts inline in the test, as `generate_tests.rs:71-73` does. The triage contract and committed SDK |
| integration (evidence) | Every committed v5 record names the new guest and replays byte for byte; the golden set verifies; a changed guest is refused | Existing `committed_case`, `capsules_11_2`, `capsules_s_01_2_e2_*`, `hyalos-os/verify/tests/cli.rs`, plus a new tamper test | The nine records under `hyalos-os/evidence/contract/` and their `data/*.tsv`. The golden set. The guest with one byte flipped in memory |
| integration (CPython) | The generated SDK keeps its CPython behaviour; `--check` passes and refuses | `hyalos-os/monitor/tests/generate.rs` (`run_sdk`, `:98-111`; `check_triage`) | The records of test 7.2 (`:350-358`). The triage contract and `sdk.py` |
| structural | No per-byte loop in any SDK; the old hash survives only as history; files that must not change are unchanged; ADR status per commit | A test that reads the generated SDK's text. `grep -r` for `590822a7` over the tree. `git diff --exit-code` on named paths. `git log -p` per commit at review | The generated SDKs for the corpus and triage contracts |
| dry run | The build applies the patch reproducibly and refuses a bad patch or tag; the four-fill search and its derivation; the per-case comparison of old and new records | The executor runs `spikes/438/micropython/build.sh`, scratch copies of it (never committed), `measure-accepts.sh search`, `derive` and `declared`, and `git show <old>:<record>` against the new record. Output goes in the slice's progress file against each id | An empty cache directory through `HYALOS_SPIKE_CACHE`. A scratch copy of the patch with one context line changed. A scratch copy of `build.sh` with `SHA` changed |

Before the guest is replaced, the executor runs S-01.4.e2's and e3's scripts under the old guest and records each run's outcome text in the progress file. The test then asserts those literals, because no copy of the old guest stays in the tree (ADR-003).

The level each prd example row is proven at:

| Example rows | Level | Where |
|---|---|---|
| S-01.1.e1 to S-01.1.e10 | integration (guest) | The guest decode test, both backends |
| S-01.2.e1, S-01.2.e2 | dry run | `build.sh` from an empty cache, then again with the cache filled. Output compared with `spikes/438/README.md` |
| S-01.3.e1, S-01.3.e2 | dry run | Scratch copies of the patch and of `build.sh`. Exit status checked, and `git diff --exit-code spikes/438/guests/micropython.wasm` |
| S-01.4.e1 to S-01.4.e3 | integration (guest) | The guest decode test's feature cases, with e2's and e3's outcome literals recorded from the old guest |
| S-02.1.e1 | integration (CPython) | `capsules_s_09_5_e1` (`hyalos-os/monitor/tests/generate.rs:498-503`) and `capsules_s_09_1_e1` (`:470-480`) |
| S-02.1.e2 | integration (CPython) | `capsules_7_4_check_refuses_the_sdk_with_one_byte_changed` (`:441-449`), with a triage-SDK variant added |
| S-02.1.e3 | structural | A new `generate.rs` test: no generated SDK holds `_utf8`, and `read_inputs` holds no loop but the one over record indices |
| S-02.2.e1 to S-02.2.e3, S-02.2.e5 | integration (guest) | A new `generate_tests.rs` test with the generated triage SDK and these records, both backends |
| S-02.2.e4 | integration (evidence) | `capsules_s_05_2_e4` (`hyalos-os/monitor/src/contract_evidence_tests.rs:410-428`) on the re-recorded `non-utf8.record` |
| S-02.3.e1, S-02.3.e2 | integration (CPython) | Test 7.2, unchanged |
| S-03.1.e1 | integration (evidence) | `capsules_8_1` and `capsules_s_01_2_e2_the_triage_record_v5_replays` (`contract_evidence_tests.rs:430-446`) |
| S-03.1.e2 | integration (evidence) | `capsules_11_2` (`hyalos-os/monitor/src/contract_tests.rs:965-1031`) |
| S-03.1.e3 | integration (evidence) | A new test: the guest with one byte flipped in memory gives `GuestMismatch` from replay (`hyalos-os/audit/src/replay.rs:532-534`). The verifier refuses it with "the guest is not this record's" (`hyalos-os/audit/src/audit.rs:99-101`) |
| S-03.2.e1 | integration (evidence) | `hyalos-os/verify/tests/cli.rs` and `capsules_11_2`'s golden report check |
| S-03.2.e2 | structural | `git diff --exit-code` on each key file under `hyalos-os/audit/tests/golden/v5/`, and `git diff --stat` showing the rewritten records, salts, attestations, replies and reports |
| S-03.3.e1, S-03.3.e2 | structural | `grep -r` for the old hash over the tree. Every match is in the S-03.3 list |
| S-03.4.e1 | structural | `spikes/438/README.md` read. The named commit is checked with `git show <commit>:spikes/438/guests/micropython.wasm` piped to `sha256sum` |
| S-03.5.e1, S-03.5.e2 | dry run | Each old record (`git show`) compared with its re-recorded one: answers, effect body and result, listed per case in the progress file |
| S-04.1.e1 to S-04.1.e3 | dry run | `measure-accepts.sh search` output per fill. e3 is also structural: `ok` only on the exact literal (`contract_evidence_tests.rs:135-136`) |
| S-04.2.e1 | dry run | The search's `record_bytes` lines, one per fill |
| S-04.2.e2 | dry run | `measure-accepts.sh derive 959` prints 719 and exits non-zero |
| S-04.3.e1 | integration (evidence) | A new `committed_case` test for `largest-wide`, which also asserts that `largest-wide.tsv` equals the fill `4` builder, as `capsules_s_05_2_e1` does for ASCII (`:362-377`). Both backends |
| S-04.3.e2 | integration (guest) | A new test: 200 records with one of 721 bytes, in each fill, is refused `InputLimit` |
| S-04.4.e1 | integration (evidence) | `capsules_8_3`, reading ADR-0146 through `adr_limit` |
| S-04.4.e2 | structural | `git diff` of `docs/adr/0139-the-triage-contract-accepts.md` changes only its Status line |
| S-04.5.e1 | structural | `git diff --exit-code hyalos-os/tasks/triage/contract` |
| S-04.5.e2 | integration (CPython) | `capsules_s_09_5_e1` |
| S-05.1.e1 | structural | ADR-0145 read at review against its contract row above |
| S-05.1.e2 | structural | `git diff --exit-code hyalos-os/review/scope.toml` |
| S-05.2.e1, S-05.2.e2 | structural | `git log -p` of the pull request: every new ADR is Proposed before the last commit and Accepted in it, with ADR-0139's row and Status in the same commit as ADR-0146's acceptance |

The 2- and 3-byte fills' declared runs (S-04.3) are proven at integration (guest) on both backends by a test that is not ignored. No committed record is kept for them (ADR-004). CI's full command list is `context.md` §4. It covers M5.

## 6. Risks

| # | Risk or assumption | Mitigation |
|---|---|---|
| R1 | Unicode `str` raises the fuel per ASCII record, and the ASCII R_max falls below 960. The margin is zero today (prd A6; ADR-004) | `capsules_s_05_2_e1` at 720 shows a first sign when the guest lands. The search's ASCII fill is a stop condition. The limits are not moved (ADR-004) |
| R2 | The native check, or character-based `str`, costs more than expected on a 4-byte fill, so its R_max is under 960 (prd A5) | The search stops the slice with the fill and its R_max named. No ADR is written before every fill passes |
| R3 | Decode's failure cannot be caught inside the guest (prd A4) | `UnicodeError` is a builtin under unicode `str` (§1, The configuration). The slice that lands the guest runs the `non-utf8` case under it before the records are re-recorded |
| R4 | Another decode path stays loose, or the patched function has callers whose behaviour changes (prd A3; ADR-001 Consequences) | Preflight searches `py/` in the fetched tree. Any wider patch is a recorded deviation and goes in ADR-0145. The S-01.4 cases and the re-recorded records show what changes |
| R5 | Unicode support pulls in an import or pushes the guest over 1 MiB (prd A1, A2) | `capsules_12_4` (`contract_evidence_tests.rs:478-494`) fails on a new import, which is a stop. The size `build.sh` prints is compared with 1,048,576 |
| R6 | The patch is applied with a tool that reads an enclosing git repository, or a `.git` appears in `$work` and MicroPython's version header picks it up, so the bytes change | The build step contract forbids a `.git` in `$work` and uses a tool that needs no repository. The default cache is outside the tree (`spikes/438/micropython/build.sh:30`). The two-build compare and the README hash check catch drift |
| R7 | An unpinned `python3` or `make` gives other bytes on another machine (`context.md` §2, Area A, Containerfile) | ADR-006: the builder's run is the proof. A hash that differs from the README is a stop, never a new commit |
| R8 | `script.py`'s output changes under character-based `len`, slicing or comparison (prd A7) | S-03.5's per-case comparison. `clip`'s early return compares characters with `TITLE_MAX // 4`, which still holds for characters (`hyalos-os/tasks/triage/script.py:29-40`) |
| R9 | The new fill runs on both backends push CI's `hyalos-os` job past its timeout (`.github/workflows/ci.yml:240`, 20 minutes) | Keep the 2- and 3-byte fill runs to one run per backend. If CI time grows past the budget, record a deviation and do not drop a KVM leg |
| R10 | Another ADR lands first and takes 0145 or 0146 | Take the next free numbers at merge, and update every reference in the same pull request (`context.md` §1, Docs rules that bind this work) |
| R11 | A KVM divergence shows only in CI, after the records are written on the process backend (ADR-006) | A slice is done only after CI's `hyalos-os` job passes with the KVM legs. A KVM failure is a stop |
| R12 | A missed file still names the old hash | S-03.3's whole-tree search before merge. The verifier refuses a mismatch in CI anyway |

## 7. Pre-mortem

| # | Failure story | Maps to |
|---|---|---|
| P1 | A record with a surrogate title was kept by the SDK and refused `ModelRefused`, because the patch missed the `ED A0` range and only the CPython test covered it | Guest decode test on the guest (S-01.1.e7) and the boundary sweep; R4 |
| P2 | Six months on, a maintainer's rebuild gave another hash and they committed it, so every record named a guest nobody could reproduce | Stop condition in the slice that commits the guest: a hash differing from `spikes/438/README.md` is a stop (ADR-006); R7 |
| P3 | The ASCII R_max dropped to 940 under unicode `str`, and the declared 720 quietly stopped finishing | Stop condition in the slice that runs the four-fill search; R1 |
| P4 | The guest landed in one pull request and the SDK in the next, and `capsules_s_05_2_e4` was red between them, so a revert removed the patch | The order in Architecture: guest, SDK and records together; R11 |
| P5 | The SDK's `except` named an exception the guest did not define, and every non-UTF-8 record ended the run `error NameError` | §1, The configuration: `UnicodeError` is defined under unicode `str`; R3 |
| P6 | Regenerating the golden set minted new stand-in keys, and a reviewer had to read a key-file diff they could not check | ADR-005; S-03.2.e2's structural check |
| P7 | The successor ADR's table had two `record_bytes` rows, one per fill, and `adr_limit` panicked | The successor ADR contract: one row per field, per-fill R_max outside the table's field rows |
| P8 | The CI job timed out after the fill tests were added, and someone marked the KVM fill test ignored | R9; a KVM leg is never dropped without the developer |
| P9 | The old guest's bytes were lost because `spikes/438/README.md` named a commit that was later squashed away | S-03.4.e1's `git show` check of the named commit's hash; `1445311` is on `main` |

## Modifier: security

**Assets.** The run's effect, which a wrongly skipped record loses; the trust a verifier places in a committed record, which names the guest by hash; and the repository's claim that the committed guest is what its pinned source and one patch build.

**Entry points.** A task's data records, which are any bytes (`hyalos-os/ABI.md:136`), reach the guest's `bytes.decode`. The upstream tree enters through `build.sh`'s fetch, trusted by its pinned commit (`context.md` §1, The build). The patch enters as a committed file.

**Threats and mitigations.**

| Threat | Mitigation |
|---|---|
| A data record crafted to pass the guest's check but not the monitor's (overlong, surrogate, above U+10FFFF) suppresses the effect | The patch makes the guest's check equal `from_utf8` (ADR-001), shown by the guest decode test's rows and boundary sweep on both backends. If it were wrong, the monitor's unchanged check still refuses any question the record reaches; a record counted without a question gives a wrong count, a guest bug that S-01.1 catches before merge (ADR-007) |
| A data record full of non-ASCII bytes exhausts the fuel | The check is native, and S-04 shows 200 records of 720 bytes in every fill finish; a size past `accepts` is refused before the run (S-04.3.e2) |
| A tampered or mis-rebuilt guest is committed | The two-build compare, and a hash that differs from `spikes/438/README.md`'s is a stop (ADR-006); the verifier refuses a guest whose hash is not the record's (S-03.1.e3) |
| The patch widens what the guest can reach | The import list is checked by `capsules_12_4`; a new import is a stop (ADR-006) |
| An upstream fetch returns other source | `build.sh` stops unless the tag is the pinned commit (S-01.3.e2) |

No `auditor` findings apply. The monitor, the record format and the verifier are unchanged.

## Modifier: performance

**Baseline.** ADR-0139's search: ASCII R_max 960, and the declared input of 200 ASCII records of 720 bytes uses 171,504,697 of 200,000,000 fuel (`docs/adr/0139-the-triage-contract-accepts.md:15`, `:99`). A non-ASCII byte walked in Python costs about 60,000 fuel (`docs/adr/0139-the-triage-contract-accepts.md:113`). Measured with `hyalos-os/tasks/triage/measure-accepts.sh search`.

**Target.** Every fill's R_max is at least 960, so `min(4096, floor(0.75 × R_max))` is at least the declared 720 for each fill (prd, Non-functional requirements; ADR-004). The 4-byte fill's declared run of 200 records of 720 bytes ends `result ok 200 effects 1`.

**Benchmark.** After the change, the same command searches each fill and prints `R_max <fill> = <n>`; the declared runs are `hyalos-os/tasks/triage/measure-accepts.sh declared 720`.

Their `fuel` lines and each fill's R_max go in the successor ADR.

## Modifier: public-api

**Consumers.** Every verifier of a committed run record (`hyalos-verify`, the audit crate's replay), which compares the guest's SHA-256 with the record's `guest_sha256` (`context.md` §1, Who reads the guest's hash); every task author who runs a script on the guest; and the triage contract's readers, who rely on its `accepts` limits.

**Versioning.** No version changes: the guest interface stays `hyalos.abi/2`, records stay version 5, the profile stays `hyalos.profile/2`, and the contract is byte-for-byte unchanged (S-04.5). The guest's identity is its hash, which changes, and every committed record follows it (ADR-003).

**Deprecation.** The old guest is not kept in the tree. A record written by the old guest outside the repository verifies only with the old bytes, which `spikes/438/README.md` locates at a named commit (S-03.4). Scripts that relied on byte-based `str` (`len`, slicing, indexing of non-ASCII text) now see characters; any such change in the triage script's output is listed per case (S-03.5).

**Compatibility tests.** `capsules_11_2`, every `committed_case`, `hyalos-os/verify/tests/cli.rs` and the golden report check replay and verify every committed record against the new guest on both backends; the tamper test refuses a changed guest (S-03.1.e3); `capsules_12_4` pins the guest's four imports.
