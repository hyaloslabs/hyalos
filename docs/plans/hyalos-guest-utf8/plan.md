# Plan

## Traceability

| Criterion | Slices |
|---|---|
| S-01.1 | 2 |
| S-01.2 | 1, 2 |
| S-01.3 | 1 |
| S-01.4 | 2 |
| S-02.1, S-02.2, S-02.3 | 2 |
| S-03.1 | 2, 4 |
| S-03.2, S-03.3, S-03.4, S-03.5 | 2 |
| S-04.1, S-04.2 | 3 |
| S-04.3, S-04.4, S-04.5 | 4 |
| S-05.1 | 2 |
| S-05.2 | 2, 4 |

Example rows (S-NN.k.eN) follow their criterion's slices.

The slices form one chain, 1 → 2 → 3 → 4, so this size M plan has no dependency graph. The order follows `design.md` §1, "An order the slices must keep": the patch, the configuration line and the `build.sh` step can land before the guest because nothing in CI builds the guest. The committed guest, the regenerated `sdk.py` and every re-recorded v5 record must land in one pull request. The four-fill measurement and the successor ADR come after them.

## Shared contract

**Test names.** README rule 4 asks for a test that names the ID it proves. Tests from earlier packs already use names like `capsules_s_01_2_e2_…` and `capsules_s_05_2_e1_…`, whose IDs collide with this pack's. So every test this plan adds starts with `guest_utf8_`, followed by the PRD ID it proves (`guest_utf8_s_01_1_…`, `guest_utf8_s_04_3_e2_…`) or the local criterion's ID (`guest_utf8_3_1_…`). One test may prove several example rows when `design.md` §2's Guest decode test row puts them in one run. In that case its doc comment lists every row, and its failure message names the row and the bytes. No new test is `#[ignore]`. The only ignored tests remain the existing generators `capsules_make_accepts_search`, `capsules_8_make_v5_records` and `capsules_make_golden_v5`.

**Fill** (Slices 3 and 4). This is the `design.md` §2 Fill row, with the builder's home added:

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| Fill builder (Rust, a `pub(crate)` function in `hyalos-os/monitor/src/generate_tests.rs`, which is not feature-gated, so that both it and `contract_evidence_tests.rs`, gated by `#![cfg(feature = "test-trust")]` at `:10`, can call it) and fill writer (Python in `measure-accepts.sh input`) | A record number `n`, a size, and one of `ascii`, `2`, `3`, `4` | A record of exactly `size` bytes: `<n>\tsecurity: `, then `é`, `一` or `😀` repeated while a whole character fits, then ASCII `a` up to the size. `ascii` is today's `padded` (`hyalos-os/monitor/src/contract_evidence_tests.rs:43-49`) | None. A size below the prefix truncates the prefix, as `padded` does | Every record is valid UTF-8 and never cuts a character. The Rust builder and the Python writer give the same bytes for the same arguments |

**New ADR status** (Slices 2 and 4). Each new repository ADR goes in as `**Status:** Proposed`, with its `docs/adr/README.md` row saying `Proposed`. Both the Status line and the row change to `Accepted` only in the pull request's last commit (`context.md` §1, Docs rules that bind this work; `CLAUDE.md:11-12`; `design.md` §3). ADR-0139's Status line and row change in the same commit that accepts its successor. That Status line takes the form `**Status:** Superseded by [ADR-0146](0146-….md)`, as `docs/adr/0137-hyalos-spike-2-floats-and-a-kernel-image-that-names-its-profile.md:3` does.

**Who runs what** (ADR-006; `design.md` §1). The executor runs `build.sh`, every process-backend run, the re-record writers and the search, each in a `test-trust` build with the stand-in model. No slice runs KVM locally. Locally, every KVM leg skips, and a skip is not a pass (`CLAUDE.md:44`). The KVM proof is CI's `hyalos-os` job under `HYALOS_REQUIRE_KVM=1` (`.github/workflows/ci.yml:294-298`), so a slice is done only once that job and `lint` pass on its pull request. The executor then merges it as ADR-007 says, and the next slice starts from the updated `origin/main`.

**KVM legs.** Every new test that runs on KVM gets its backend from `kvm_backend(test)` with its own test name, through `on_both_with` (`hyalos-os/monitor/src/abi_tests.rs:179`; `hyalos-os/monitor/src/profile_tests.rs:93-124`; `hyalos-os/monitor/src/generate_tests.rs:52-57`), so that it fails rather than skips in CI under `HYALOS_REQUIRE_KVM=1`. No new test opens `/dev/kvm` itself. Each slice's review checks that `grep -n '/dev/kvm'` over the lines the slice adds prints nothing.

**No local KVM.** The tests open `/dev/kvm` to decide whether to run a KVM leg (`hyalos-os/monitor/src/profile_tests.rs:93-124`). On the executor's host the device is `crw------- root kvm`, so it does not open and every leg skips. KVM runs crash that host (ADR-006). Every slice therefore has this stop condition: stop before running any `cargo test` in `hyalos-os/` if `/dev/kvm` opens read-write for the executor (`test -r /dev/kvm && test -w /dev/kvm` succeeds), and never set `HYALOS_REQUIRE_KVM` locally.

---

## Slice 1 — The patched, reproducible guest build

Issue: #551 · Depends on: none · Stories: S-01 · Map: Build the guest

### Outcome

`spikes/438/micropython/build.sh` applies one committed patch, `strict-utf8.patch`, to the pinned upstream tree in both of its builds, with unicode `str` turned on. It produces two byte-identical guests, or it stops without writing one when the patch or the tag is wrong. This slice does not commit the guest it builds.

### Acceptance

- **S-01.2** (build side): from an empty cache, both builds apply the one committed patch, their outputs are byte-identical, and the script prints a size and a SHA-256. That the printed values equal what `spikes/438/README.md` records is shown in Slice 2, which commits the guest and the README.
- **S-01.3**
- **1.1** Given the guest this build writes, placed in the working tree, when `capsules_12_4` runs, then it passes: the guest imports only the four `hyalos.abi/2` calls (prd A1). The size `build.sh` prints is at most 1,048,576 (prd A2).
- **1.2** The slice's commits leave `spikes/438/guests/micropython.wasm` and `spikes/438/README.md` unchanged.
- **1.3** The progress file lists every caller of `unicode_encoding_check` under `py/` in the fetched tree, and every path by which `bytes.decode` and `str(b, "utf-8")` reach a UTF-8 check (prd A3; ADR-001 Consequences: `py/objstr.c:303`, `:2446`, `:2466`, and the ASCII path at `:378`).
- **1.4** The patch applies with no fuzz, so a patch whose context does not match the pinned tree exactly fails (S-01.3.e1).

### Contracts

- `spikes/438/micropython/strict-utf8.patch`: `design.md` §2, row `strict-utf8.patch`. After the patch, the UTF-8 mode of `unicode_encoding_check` follows exactly the ranges of `design.md` §1, The patch: C2–DF; E0 then A0–BF; E1–EC and EE–EF; ED then 80–9F; F0 then 90–BF; F1–F3; F4 then 80–8F. Each lead is followed by its continuation bytes in 80–BF, and every other lead fails. The ASCII mode is unchanged.
- The unicode line in `mpconfigport.h`: `design.md` §2, row `mpconfigport.h unicode line`.
- The patch step in `build()`: `design.md` §2, row `build.sh build() patch step`, plus local criterion 1.4.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That covers `build.sh:22-24`, `:38-47`, `:52-74` and `py/unicode.c:183-209` in the fetched tree.
- Stop if `/dev/kvm` opens read-write for the executor (Shared contract, No local KVM).
- Stop if the built guest gains a WebAssembly import, so that `capsules_12_4` fails with the built guest in place (ADR-006; `design.md` §6, R5).
- Stop if the size `build.sh` prints is over 1,048,576 (prd A2).
- Stop if the built guest needs a new import to cover a path. Any other widening is not a stop. That includes a decode path that preflight finds in `py/` outside `unicode_encoding_check` (prd A3), a patch to a further upstream file, and a further configuration line. Each is a recorded deviation: list it in the progress file, and Slice 2 carries it into ADR-0145 (`design.md` §2, patch and `mpconfigport.h` rows; §6, R4; prd A1).
- Stop if the two builds differ, or if applying the patch creates a `.git` in `$work` or needs a repository there (`design.md` §6, R6).
- Stop if the build gains anything beyond the patch and the one configuration line without a progress-file entry. Every addition is recorded, never silent (`design.md` §2, `mpconfigport.h` row).

### Verify

```bash
cache=$(mktemp -d)
HYALOS_SPIKE_CACHE="$cache" spikes/438/micropython/build.sh
# expected: exit 0; the last line is "micropython.wasm: <bytes> bytes, sha256 <hash>" with <bytes> at most 1048576 (S-01.2 build side, S-01.2.e1, 1.1). Record the line in the progress file.
HYALOS_SPIKE_CACHE="$cache" spikes/438/micropython/build.sh
# expected: exit 0 and the same last line as the run above (S-01.2.e2)
grep -rn unicode_encoding_check "$cache/micropython-src/py"
# expected: py/unicode.c:183 (the definition), py/unicode.h:40 (the declaration) and py/objstr.c:303, :378, :2446 and :2466 (the callers), each listed in the progress file; any other line is a decode path the Stop conditions name (1.3)
test -r /dev/kvm && test -w /dev/kvm; echo $?
# expected: 1 (No local KVM)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches capsules_12_4
# expected: 1 passed, run with the built guest still in the working tree; its KVM leg skips locally, so say so (1.1)
git checkout -- spikes/438/guests/micropython.wasm
git diff --exit-code -- spikes/438/guests/micropython.wasm; echo $?
# expected: 0
```

S-01.3.e1, a dry run. In the working tree, change the first context line of the first hunk of `spikes/438/micropython/strict-utf8.patch`. With the default fuzz of 2 this line would still apply, so only a zero-fuzz step fails here. Then run:

```bash
HYALOS_SPIKE_CACHE="$cache" spikes/438/micropython/build.sh; echo "exit $?"
# expected: a line starting "build.sh:" that names the patch and 0fd6c573ea815774668bbb16b8e197c8822368b2, then a non-zero exit
git diff --exit-code -- spikes/438/guests/micropython.wasm; echo $?
# expected: 0
git checkout -- spikes/438/micropython/strict-utf8.patch
```

Missing `patch`, a dry run (prd Failure modes). Make a scratch directory holding links to every tool `build.sh` calls except `patch`, run `build.sh` with only that directory on `PATH`, and expect a `build.sh:` line naming `patch`, a non-zero exit and an unchanged committed guest.

S-01.3.e2, a dry run. In the working tree, change `SHA=` in `spikes/438/micropython/build.sh` to forty zeros, then run with a fresh cache:

```bash
HYALOS_SPIKE_CACHE=$(mktemp -d) spikes/438/micropython/build.sh; echo "exit $?"
# expected: "build.sh: v1.29.0 is 0fd6c573ea815774668bbb16b8e197c8822368b2 at https://github.com/micropython/micropython, not the pinned 0000000000000000000000000000000000000000", then a non-zero exit
git diff --exit-code -- spikes/438/guests/micropython.wasm; echo $?
# expected: 0
git checkout -- spikes/438/micropython/build.sh
```

Then, on the committed branch:

```bash
git diff --exit-code origin/main...HEAD -- spikes/438/guests/micropython.wasm spikes/438/README.md; echo $?
# expected: 0 (1.2)
git diff --name-only origin/main...HEAD
# expected: only spikes/438/micropython/strict-utf8.patch, spikes/438/micropython/build.sh, spikes/438/micropython/port/mpconfigport.h, docs/plans/hyalos-guest-utf8/progress/slice-01.md and docs/plans/hyalos-guest-utf8/README.md (its Status, README rule 7)
grep -c -- '--fuzz=0' spikes/438/micropython/build.sh
# expected: at least 1, on the patch step's own line (1.4)
grep '^+++ ' spikes/438/micropython/strict-utf8.patch
# expected: only py/unicode.c, unless the progress file records a widening (Stop conditions)
test ! -e "$cache/micropython-build/.git"; echo $?
# expected: 0 (design.md §6, R6)
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
cargo xtask layout
cargo xtask lines
cargo xtask docs
# expected: every command exits 0 (context.md §4); the committed guest is still the old one, so nothing else moves
gh pr checks --watch
# expected: hyalos-os and lint pass
```

### Pattern to follow

- `spikes/438/micropython/build.sh:52-64`: `build()`. The patch step goes between the `git archive` extract (`:55`) and the port copy (`:56`).
- `spikes/438/micropython/build.sh:35`: `fail`, for the message when the patch does not apply.
- `spikes/438/micropython/port/mpconfigport.h:22-24`: how the port adds a feature after the ROM level.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Preflight: run `build.sh` once unchanged into a fresh cache. Read `py/unicode.c:183-209` and `py/objstr.c:301-316` in `$cache/micropython-src`, and list every caller (1.3).
2. Write `strict-utf8.patch` against `py/unicode.c` in that tree, using `design.md` §1's ranges. Keep the ASCII mode as it is.
3. Add the one unicode line to `mpconfigport.h` after line 24.
4. Add the patch step to `build()` with GNU `patch -p1 --fuzz=0 -d "$work"`, which needs no repository. Check that `patch` is on the host first, routing a missing one and a failed apply through `fail`. Change the comment at `build.sh:10` so that it says the host needs docker (or podman) and `patch`. Slice 2 updates the same statement in `spikes/438/README.md`.
5. Run the Verify builds, run `capsules_12_4` with the built guest in place, then restore the committed guest.
6. Do the two dry runs. Write the progress file with the printed size and hash, which Slice 2 must reproduce.

### Files

- Create: `spikes/438/micropython/strict-utf8.patch`
- Modify: `spikes/438/micropython/build.sh`, `spikes/438/micropython/port/mpconfigport.h`
- Create: `docs/plans/hyalos-guest-utf8/progress/slice-01.md`
- Modify: `docs/plans/hyalos-guest-utf8/README.md` (its Status only, README rule 7)

---

## Slice 2 — The strict guest, its native SDK skip and the re-recorded evidence

Issue: #552 · Depends on: Slice 1 · Stories: S-01, S-02, S-03, S-05 · Map: Build the guest, Skip in the SDK, Re-record the evidence

### Outcome

The committed guest is the patched build, and its `bytes.decode` accepts exactly what `std::str::from_utf8` accepts. The generated SDK skips a non-UTF-8 record with one native decode and no Python walk. Every committed version 5 record and the golden set name the new guest and replay. ADR-0145 records the change.

### Acceptance

- **S-01.1**
- **S-01.2** (pin side): from an empty cache, `build.sh` prints the size and SHA-256 that `spikes/438/README.md` now records, and the committed guest is those bytes.
- **S-01.4**
- **S-02.1**
- **S-02.2**
- **S-02.3**
- **S-03.1** (the eight records): the eight records under `hyalos-os/evidence/contract/` name the new hash and replay. The ninth, `largest-wide.record`, is Slice 4's.
- **S-03.2**
- **S-03.3**
- **S-03.4**
- **S-03.5**
- **S-05.1**
- **S-05.2** (ADR-0145 side)
- **2.1** Before the guest is replaced, the progress file records the outcome text of S-01.4.e2's and S-01.4.e3's scripts under the old guest, and the S-01.4 test asserts those literals (`design.md` §5).
- **2.2** Given the committed guest, when `capsules_12_4` runs, then it passes.
- **2.3** `docs/adr/0139-the-triage-contract-accepts.md`, `hyalos-os/tasks/triage/contract`, `hyalos-os/review/scope.toml` and every file under `spikes/438/evidence/` are unchanged by this slice.
- **2.4** Every test this slice adds follows the Shared contract's Test names, and none is ignored.

### Contracts

- The committed guest and `spikes/438/README.md`: `design.md` §2, row `spikes/438/guests/micropython.wasm and spikes/438/README.md`. The commit the README names is `1445311`.
- Generated `read_inputs`: `design.md` §2, row `Generated read_inputs`. The template drops `_utf8` and the comment above it (`hyalos-os/generate/generate.py:225-262`).
- Guest decode test: `design.md` §2, row `Guest decode test`. The test asserts one mark per record, so its mark count equals its record count.
- S-02.2.e5's 720-byte record (prefix, repeated `😀`, ASCII `a` padding) is built inline in its test, because the shared Fill builder comes only in Slice 3. Slice 3 replaces this inline record with a call to the builder, and the test must still pass.
- The eight evidence records and the golden set: `design.md` §2, row `Evidence set`, as far as the eight existing cases go. `CASES` keeps its eight cases, and `capsules_11_2`'s count of 8 does not change in this slice (`hyalos-os/monitor/src/contract_tests.rs:986`). A case's `outcome` literal in `CASES` (`hyalos-os/monitor/src/contract_evidence_tests.rs:158-208`), which `capsules_8_make_v5_records` asserts (`:286`), may change to the new output only alongside the S-03.5 entry in the progress file that explains it. The golden set is regenerated in place (ADR-005).
- `largest.record` is re-recorded on the process backend with the declared-mode step that `measure-accepts.sh` prints (`hyalos-os/tasks/triage/measure-accepts.sh:90-94`), not with `measure-accepts.sh declared`. That script keeps its local KVM leg until Slice 4 (ADR-006).
- Guest ADR `docs/adr/0145-…`: `design.md` §2, row `Guest ADR docs/adr/0145-…`, under the Shared contract's New ADR status. It lists every deviation recorded in Slice 1's and this slice's progress files. Its reason why the patch is not a `scope.toml` row is ADR-007's: a wrong check is a bug in the attested guest, not a new trust boundary.
- ADR number: if another ADR has taken 0145 by merge time, take the next free number and update every reference in this pull request, recording it as a deviation (`design.md` §6, R10).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That covers `hyalos-os/generate/generate.py:225-307`, `hyalos-os/monitor/src/contract_evidence_tests.rs:281-296` and `:410-428`, `hyalos-os/monitor/src/live_tests.rs:1162-1167` and `:1464-1529`, and the Slice 1 build.
- Stop if `/dev/kvm` opens read-write for the executor (Shared contract, No local KVM).
- Stop if `build.sh` from an empty cache prints a hash other than the one this slice commits to `spikes/438/README.md`. A rebuild that differs is never committed as a new guest (pre-mortem P2; ADR-006; `design.md` §6, R7).
- Stop if the committed guest gains a WebAssembly import (`capsules_12_4` fails) or is over 1,048,576 bytes (ADR-006; prd A2).
- Stop if a failed decode cannot be caught inside the guest, so that a non-UTF-8 record ends the run `error` (prd A4; pre-mortem P5; `design.md` §6, R3).
- Stop if the guest decode test finds any case where the guest and `from_utf8` disagree, and the only fix adds an import (prd A3; `design.md` §6, R4). Any other fix to the patch or the configuration is a recorded deviation that ADR-0145 names, and it changes the hash this slice records.
- Stop if `capsules_make_golden_v5` would rewrite any key file, or `provider-root.der` (ADR-005; pre-mortem P6).
- Stop if any of the guest, `sdk.py` or the re-recorded records would land without the other two. They go in this one pull request (`design.md` §1; pre-mortem P4).
- Stop if CI's `hyalos-os` job fails a KVM leg, or if the only way to fit its 20-minute timeout is to ignore or drop a KVM leg (`design.md` §6, R9 and R11; pre-mortem P8).

### Verify

```bash
test -r /dev/kvm && test -w /dev/kvm; echo $?
# expected: 1 (No local KVM)
tmp=$(mktemp -d)
cache=$(mktemp -d)
HYALOS_SPIKE_CACHE="$cache" spikes/438/micropython/build.sh
# expected: last line "micropython.wasm: <bytes> bytes, sha256 <hash>", equal to the size and hash in spikes/438/README.md (S-01.2.e1)
HYALOS_SPIKE_CACHE="$cache" spikes/438/micropython/build.sh
# expected: the same line (S-01.2.e2)
git diff --exit-code HEAD -- spikes/438/guests/micropython.wasm; echo $?
# expected: 0: the rebuild is the committed bytes
h=$(sha256sum spikes/438/guests/micropython.wasm | cut -d' ' -f1); grep -c "$h" spikes/438/README.md; grep -L "$h" hyalos-os/evidence/contract/*.record hyalos-os/audit/tests/golden/v5/triage.record
# expected: a count of at least 1, then no file listed: the README and every record name the committed guest (S-01.2, S-03.1)
git show 1445311:spikes/438/guests/micropython.wasm | sha256sum
# expected: 590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40, and spikes/438/README.md names 1445311 (S-03.4.e1)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches guest_utf8_
# expected: every test passes; KVM legs skip locally, so say which: rerun with -- --nocapture 2>&1 | grep 'skipped:' to list them (S-01.1.e1 to e10, S-01.4.e1 to e3, S-02.1.e2, S-02.1.e3, S-02.2.e1 to e3 and e5, S-03.1.e3)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches -- --list guest_utf8_ > "$tmp/list.txt" && for t in guest_utf8_s_01_1 guest_utf8_s_01_4 guest_utf8_s_02_1_e2 guest_utf8_s_02_1_e3 guest_utf8_s_02_2 guest_utf8_s_03_1_e3; do grep -q "$t.*: test$" "$tmp/list.txt" && echo "$t ok" || echo "$t MISSING"; done
# expected: the listing exits 0, then six "ok" lines and no MISSING (2.4)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches -- --list --ignored guest_utf8_ > "$tmp/ignored.txt" && grep -c ': test$' "$tmp/ignored.txt"
# expected: the listing exits 0, then 0 (2.4)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches capsules_
# expected: every test passes, among them capsules_7_2 (S-02.3.e1, e2), capsules_s_09_1_e1 and capsules_s_09_5_e1 (S-02.1.e1), capsules_7_4 (S-02.1.e2), capsules_s_05_2_e4 (S-02.2.e4), capsules_8_1 and capsules_s_01_2_e2 (S-03.1.e1), capsules_11_2 (S-03.1.e2, S-03.2.e1), capsules_12_4 (2.2)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-verify --features hyalos-audit/test-trust --test cli
# expected: passes (S-03.2.e1)
python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py; echo $?
# expected: 0 (S-02.1.e1)
grep -c '_utf8(' hyalos-os/generate/generate.py hyalos-os/tasks/triage/sdk.py
# expected: 0 for each file (S-02.1.e3)
grep -rl --exclude-dir=.git --exclude-dir=target 590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40 . | sort
# expected: only docs/adr/0145-….md, files under docs/plans/, spikes/438/README.md and the eleven spikes/438/evidence/micropython-*.json (S-03.3, S-03.3.e1)
grep -rl --exclude-dir=target 590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40 hyalos-os | wc -l
# expected: 0 (S-03.3.e2)
git diff --exit-code origin/main...HEAD -- spikes/438/evidence/ docs/adr/0139-the-triage-contract-accepts.md hyalos-os/tasks/triage/contract hyalos-os/review/scope.toml; echo $?
# expected: 0 (S-03.4, S-05.1.e2, 2.3)
g=hyalos-os/audit/tests/golden/v5
git diff --quiet --exit-code origin/main...HEAD -- $g/provider-root.key $g/provider-root.der $g/notary.key $g/notary.pub $g/operator.key $g/operator.pub $g/log.key $g/log.pub; echo $?
# expected: 0 (S-03.2.e2)
git diff --name-only origin/main...HEAD -- $g | grep -vE '\.(record|salt|report)$|\.attest/|/replies/'
# expected: no output: only records, .salt files, .attest/ entries, replies/ and .report files changed (S-03.2.e2)
for f in hyalos-os/evidence/contract/*.record $g/triage.record; do echo "== $f"; diff <(git show origin/main:"$f" | grep -E '"(label|question_sha256|body_hex|result_hex)"') <(grep -E '"(label|question_sha256|body_hex|result_hex)"' "$f") && echo unchanged; done
# expected: one block per case; each is "unchanged" or a diff that the progress file lists with old and new values and a reason (S-03.5.e1, e2)
for c in $(git rev-list --reverse origin/main..HEAD); do echo "${c:0:7} $(git grep -h '^\*\*Status:\*\*' "$c" -- 'docs/adr/0145-*.md') $(git grep -h '^| \[0145\]' "$c" -- docs/adr/README.md | grep -oE '(Proposed|Accepted) \|$')"; done
# expected: before the ADR exists, nothing after the hash; then "Proposed" in both places on every commit but the last; "Accepted" in both on the last (S-05.2.e1, e2)
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches -- -D warnings
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
cargo xtask layout
cargo xtask lines
cargo xtask docs
# expected: every command exits 0 (context.md §4)
gh pr checks --watch
# expected: hyalos-os (KVM legs run under HYALOS_REQUIRE_KVM=1) and lint pass (S-01.1, S-02.2 and S-03.1 on KVM)
```

Dry run S-05.1.e1, with `a=$(ls docs/adr/0145-*.md)`: `grep -c "$h" "$a"`, `grep -c strict-utf8.patch "$a"` and `grep -c unicode_encoding_check "$a"` each print at least 1. Then read ADR-0145 against `design.md` §2's Guest ADR row and this slice's Contracts, which add the deviations and ADR-007's reason. It names `spikes/438/micropython/strict-utf8.patch`, `unicode_encoding_check` in `py/unicode.c`, the configuration line, the new size and hash, and the three rejected options with reasons (the loose upstream check alone, keeping the Python walk, ADR-001's narrow scan). It also says why the patch is not a `hyalos-os/review/scope.toml` row. Record the read against S-05.1.e1 in the progress file.

### Pattern to follow

- `hyalos-os/monitor/src/generate_tests.rs:52-57` (`run`) and `:61-80`: a v5 run of the committed guest on both backends with an inline script. Use this shape for the guest decode, S-01.4 and S-02.2 tests.
- `hyalos-os/monitor/src/contract_evidence_tests.rs:410-428` (`capsules_s_05_2_e4`) and `:449` (`capsules_s_01_2_e2_the_triage_record_v5_tampered`): the skip and tamper tests to imitate for S-02.2 and S-03.1.e3. Replay gives `GuestMismatch` (`hyalos-os/audit/src/replay.rs:532-534`).
- `hyalos-os/monitor/tests/generate.rs:441-449`: the one-byte-changed `--check` test, for the S-02.1.e2 triage variant.
- `hyalos-os/generate/generate.py:298-307`: `read_inputs`, the loop the native decode replaces `_utf8` in.
- `docs/plans/hyalos-kernel-capsules/progress/slice-08.md:50-56` and `progress/slice-09.md:52-56`: the exact re-record commands and how to list each record's SHA-256.
- `docs/adr/0139-the-triage-contract-accepts.md:1-3` and `docs/adr/0000-template.md`: the ADR form.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Preflight the citations in Stop conditions. Write the S-01.4 test first, run it under the old guest, and record e2's and e3's outcome text (2.1).
2. Remove the toolchain image first (`docker rmi hyalos-spike-438-micropython:1`, or the podman equivalent), so that the image is rebuilt from its pinned digest rather than from a layer cache (`spikes/438/micropython/build.sh:29`, `:49`). Then run `build.sh` from an empty cache. Commit the guest, and update `spikes/438/README.md` (`:103-104`) with the new size and hash and a note naming `1445311` as the commit that holds the old guest.
3. Change the generator's template: drop `_utf8` and its comment, and decode once per record in `read_inputs`, catching `UnicodeError` only. Regenerate `hyalos-os/tasks/triage/sdk.py` with `generate.py`.
4. Add the guest decode test (every S-01.1 row plus the boundary sweep of `design.md` §2), the S-02.2 test, the S-02.1.e2 and e3 tests in `hyalos-os/monitor/tests/generate.rs`, and the S-03.1.e3 tamper test.
5. Re-record. Run `capsules_8_make_v5_records` for seven records. Run the declared-mode step for `largest.record`: `CAPSULES_RECORD_BYTES=720 CAPSULES_BACKEND=process CAPSULES_RECORD_OUT=$PWD/hyalos-os/evidence/contract/largest.record cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search`. Then build the stand-ins the golden regeneration starts on loopback: the `standin` provider, `notary` and the stand-in log, from `cargo build --release --manifest-path hyalos-os/Cargo.toml -p attest` (`hyalos-os/monitor/src/live_tests.rs:64`, `:1252-1268`). Build the `test-trust` `hyalos-verify`, and run `live_tests::golden_v5::capsules_make_golden_v5` with the keys in place. If the regeneration fails partway, restore the directory with `git checkout -- hyalos-os/audit/tests/golden/v5/`, fix the cause and rerun. Never commit a half-rewritten set. The golden `*.key` files are stand-in keys made for the tests alone (`.gitleaks.toml:6-8`), not the operator's secrets that `CLAUDE.md` names. Still, never print them: the check on them is `git diff --quiet`.
6. Compare each new record with the old one and list every case in the progress file (S-03.5).
7. Write ADR-0145 as Proposed, add its README row, and run the full Verify. In the last commit, set it to Accepted in both places. Wait for CI.

### Files

- Modify: `spikes/438/guests/micropython.wasm`, `spikes/438/README.md` (the new size and hash, the commit holding the old guest, and the host's need for `patch`)
- Modify: `hyalos-os/generate/generate.py`, `hyalos-os/tasks/triage/sdk.py`
- Modify: `hyalos-os/evidence/contract/{seed-0,largest,heap-cut,choice-bug,choice-feature,choice-security,choice-other,non-utf8}.record`
- Modify: the records, `.salt` files, `.attest/` entries, `replies/` and `.report` files under `hyalos-os/audit/tests/golden/v5/`, but no key file
- Modify: `hyalos-os/monitor/src/generate_tests.rs`, `hyalos-os/monitor/src/contract_evidence_tests.rs`, `hyalos-os/monitor/tests/generate.rs`
- Modify (only if the patch must be fixed): `spikes/438/micropython/strict-utf8.patch`
- Create: `docs/adr/0145-….md`; Modify: `docs/adr/README.md`
- Create: `docs/plans/hyalos-guest-utf8/progress/slice-02.md`

---

## Slice 3 — The four-fill `accepts` search

Issue: #553 · Depends on: Slice 2 · Stories: S-04 · Map: Re-measure and declare

### Outcome

`hyalos-os/tasks/triage/measure-accepts.sh search` measures R_max under the new guest and SDK separately for ASCII and for 2-, 3- and 4-byte fills. It prints each fill's derived `record_bytes` and runs all four fills, then exits non-zero naming each fill that falls below the declared 720. The measured values are kept in the progress file for Slice 4's ADR.

### Acceptance

- **S-04.1**
- **S-04.2**
- **3.1** Given each fill, record numbers `n` of one, two and three digits, and the sizes 1, 11, 12, 720, 721 and 16384, when the fill builder makes record `n`, then the record is exactly the size in bytes and valid UTF-8, and for `ascii` equals `padded(n, size)`. For the `2`, `3` and `4` fills the test computes the expected record itself, not from the builder: the prefix `<n>\tsecurity: `, then `floor((size - prefix_len) / k)` copies of `é`, `一` or `😀` (`k` = 2, 3 or 4), then `a` for the remainder. Sizes that leave a remainder of 1, 2 and 3 bytes are included (for example `n` = 10 at 720). Slice 2's S-02.2.e5 test drops its inline record and calls the builder, and it still passes.
- **3.2** The fill is read by one pure function of the variable's value, called by `capsules_make_accepts_search`. Given no value, it gives `ascii`, as today. Given an unknown value such as `5`, it panics with `CAPSULES_FILL 5`, in the form `CAPSULES_BACKEND` uses at `hyalos-os/monitor/src/contract_evidence_tests.rs:106-112` (a `#[should_panic(expected = "CAPSULES_FILL 5")]` test).
- **3.3** Given `measure-accepts.sh derive 960`, then it prints `record_bytes = min(4096, floor(0.75 * 960)) = 720`, the search's line without the fill name, and exits 0.

### Contracts

- Fill: the Shared contract (`design.md` §2, Fill row). This slice adds the Rust builder only.
- `capsules_make_accepts_search`: `design.md` §2, row `capsules_make_accepts_search`. `CAPSULES_FILL` is new, and `ascii` is the default.
- `measure-accepts.sh search`: `design.md` §2, row `measure-accepts.sh search`.
- `measure-accepts.sh derive <r_max>`: `design.md` §2, row `measure-accepts.sh derive <r_max>`.
- `declared` and `input` do not change in this slice.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That covers `hyalos-os/tasks/triage/measure-accepts.sh:29-79` and `hyalos-os/monitor/src/contract_evidence_tests.rs:43-49`, `:96-148`.
- Stop if `/dev/kvm` opens read-write for the executor (Shared contract, No local KVM).
- Stop if any fill's `record_bytes` is below 720: its R_max is under 960, and the search exits non-zero. Record the fill, its R_max and its `fuel` lines in the progress file, and write no ADR (pre-mortem P3; ADR-004; prd A5, A6; `design.md` §6, R1 and R2).
- Record the ASCII fill's R_max against ADR-0139's 960 in the progress file, with the cause of any difference. A value below 960 is the stop above (prd A6: the margin is zero).
- Stop if the search's ASCII step would need the provisional contract or its `ok` literal changed (`hyalos-os/monitor/src/contract_evidence_tests.rs:20-22`, `:135-136`).

### Verify

```bash
test -r /dev/kvm && test -w /dev/kvm; echo $?
# expected: 1 (No local KVM)
tmp=$(mktemp -d)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches guest_utf8_3_
# expected: passes (3.1, 3.2's unset case)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --list guest_utf8_3_ > "$tmp/list.txt" && grep -c ': test$' "$tmp/list.txt"
# expected: the listing exits 0, then at least 2: the 3.1 builder test and the 3.2 should_panic test
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --list --ignored guest_utf8_3_ > "$tmp/ignored.txt" && grep -c ': test$' "$tmp/ignored.txt"
# expected: the listing exits 0, then 0: no new test is ignored (Shared contract, Test names)
CAPSULES_FILL=5 CAPSULES_RECORD_BYTES=720 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::capsules_make_accepts_search; echo "exit $?"
# expected: the output, read with 2>&1 | grep -F 'CAPSULES_FILL 5', holds the panic message, and the exit is non-zero; a compile error does not count (3.2)
hyalos-os/tasks/triage/measure-accepts.sh derive 960; echo "exit $?"
# expected: "record_bytes = min(4096, floor(0.75 * 960)) = 720", exit 0 (3.3)
hyalos-os/tasks/triage/measure-accepts.sh derive 959; echo "exit $?"
# expected: "record_bytes = min(4096, floor(0.75 * 959)) = 719", then a non-zero exit (S-04.2.e2)
hyalos-os/tasks/triage/measure-accepts.sh search
# expected: for each of ascii, 2, 3 and 4, the steps with their outcome, reason and fuel lines, then "R_max <fill> = <n>" with n at least 960 and "record_bytes <fill> = min(4096, floor(0.75 * n)) = <m>" with m at least 720; exit 0 (S-04.1, S-04.1.e1, S-04.2, S-04.2.e1). Keep the whole output in the progress file.
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches -- -D warnings
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
cargo xtask layout
cargo xtask lines
cargo xtask docs
# expected: every command exits 0 (context.md §4)
git diff --exit-code origin/main...HEAD -- hyalos-os/tasks/triage/contract docs/adr/ hyalos-os/evidence/; echo $?
# expected: 0: no limit, ADR or record changes in this slice
gh pr checks --watch
# expected: hyalos-os and lint pass
```

A scripted dry run, not committed (S-04.1.e2, S-04.1.e3, and the search's non-zero exit). Make a scratch directory with `stub=$(mktemp -d)` and put a stub `cargo` in it. It reads `CAPSULES_FILL` and `CAPSULES_RECORD_BYTES` and prints the `outcome`, `reason` and `fuel` lines that `measure-accepts.sh` parses: `ascii` ends `ok` up to 1000 bytes, fill `4` ends `failed` with `OutOfFuel` above 980 bytes, fill `3` ends `failed` with a `MemoryError` reason above 990 bytes, and fill `2` ends `ok` up to 1000 bytes. Then run:

```bash
PATH="$stub:$PATH" hyalos-os/tasks/triage/measure-accepts.sh search; echo "exit $?"
# expected: "R_max ascii = 1000", "R_max 2 = 1000", "R_max 3 = 990" with fill 3's MemoryError reason lines printed and counted as failed, "R_max 4 = 980", and record_bytes 750, 750, 742 and 735, all at least 720, so exit 0
```

Rerun with fill `4` failing above 950 bytes: then `record_bytes 4` is 712, the output names fill `4` as below 720, and the exit is non-zero.

Dry runs from the real search output, recorded in the progress file against each ID:

- S-04.1.e2: each fill's bisection uses only its own outcomes. A size where ASCII ends `ok` and another fill ends `failed` counts toward ASCII's R_max only, and the other fill's search goes lower.
- S-04.1.e3: every `failed` step prints its `reason` line. A `MemoryError` there counts as a failure for that fill and is listed (prd A8). That `ok` is given only on the exact literal is structural: `hyalos-os/monitor/src/contract_evidence_tests.rs:135-136` is unchanged.

### Pattern to follow

- `hyalos-os/monitor/src/contract_evidence_tests.rs:43-49` (`padded`): the ASCII builder the fill builder extends.
- `hyalos-os/monitor/src/contract_evidence_tests.rs:106-112`: how the test reads `CAPSULES_BACKEND` and panics on an unknown value, which is the shape for `CAPSULES_FILL`.
- `hyalos-os/tasks/triage/measure-accepts.sh:45-79` (`search`) and `:129-134` (the command dispatch), for running the search once per fill and adding `derive`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Preflight the cited lines.
2. Add the fill builder to `generate_tests.rs` (Shared contract, Fill), plus its `guest_utf8_3_` test. `padded` stays where it is and is the `ascii` case. The pure fill reader accepts `ascii`, `2`, `3` and `4`, treats no value as `ascii`, and panics `CAPSULES_FILL <value>` on anything else.
3. Read `CAPSULES_FILL` in `capsules_make_accepts_search` and build the data with the fill. Bisect each fill as ADR-0139 does, and check that R_max + 1 fails. If a larger size passes where a smaller one failed, stop: record both sizes in the progress file, since bisection then cannot find the largest passing size that prd S-04.1 defines.
4. In `measure-accepts.sh`, pass the fill to `step`, run `search` once per fill, print the per-fill R_max and `record_bytes` lines, and exit non-zero when any is below 720. Add `derive`, using the arithmetic of `:74-77`.
5. Run the search, which is long. Keep its whole output in the progress file.

### Files

- Modify: `hyalos-os/monitor/src/generate_tests.rs` (the fill builder, and Slice 2's S-02.2.e5 test calling it), `hyalos-os/monitor/src/contract_evidence_tests.rs`, `hyalos-os/tasks/triage/measure-accepts.sh`
- Create: `docs/plans/hyalos-guest-utf8/progress/slice-03.md`

---

## Slice 4 — The declared runs, `largest-wide.record` and ADR-0146

Issue: #554 · Depends on: Slice 3 · Stories: S-03, S-04, S-05 · Map: Re-measure and declare, Re-record the evidence

### Outcome

Each of the four fills, at the unchanged declared limits, finishes `result ok 200 effects 1` on both backends. A ninth committed record, `largest-wide.record`, pins the 4-byte fill. ADR-0146 supersedes ADR-0139 with the whole table and each fill's R_max, and the contract tests read ADR-0146.

### Acceptance

- **S-03.1** (the ninth record): `largest-wide.record` names the new guest and replays byte for byte on both backends, and `capsules_11_2` replays all nine.
- **S-04.3**
- **S-04.4**
- **S-04.5**
- **S-05.2** (ADR-0146 and ADR-0139 side)
- **4.1** Given `measure-accepts.sh input 200 720 <out> 4`, then `<out>.tsv` is byte-for-byte `hyalos-os/evidence/contract/data/largest-wide.tsv`, and each of its records equals the Rust fill builder's record `4` (Shared contract, Fill).
- **4.2** Given `measure-accepts.sh declared 720`, then it runs no KVM leg, writes `largest.record` and `largest-wide.record` on the process backend, and prints each one's SHA-256. The `largest.record` it writes is byte-for-byte Slice 2's.
- **4.3** `capsules_8_3` reads ADR-0146's table through `adr_limit` and passes. `capsules_11_6`, which hard-codes the values (`hyalos-os/monitor/src/contract_tests.rs:1039-1046`), changes only the ADR number in its name and doc comment and passes. Both keep their test ids, and `hyalos-os/monitor/src/contract_tests.rs` no longer includes ADR-0139.

### Contracts

- `measure-accepts.sh declared <record_bytes>`: `design.md` §2, row `measure-accepts.sh declared <record_bytes>`. The local KVM leg (`hyalos-os/tasks/triage/measure-accepts.sh:101-109`) is removed (ADR-006).
- `measure-accepts.sh input <records> <record_bytes> <out> [fill]`: `design.md` §2, row `measure-accepts.sh input`, plus the Shared contract's Fill.
- Evidence set: `design.md` §2, row `Evidence set`. Nine cases, and `capsules_11_2` expects 9 (`hyalos-os/monitor/src/contract_tests.rs:986`).
- Successor ADR `docs/adr/0146-…`: `design.md` §2, row `Successor ADR docs/adr/0146-…`. It has one table row per field, in ADR-0139's column form (`docs/adr/0139-the-triage-contract-accepts.md:17-22`). Each fill's R_max sits outside the field rows. The record-hash column holds `largest.record`'s process-backend hash, as ADR-0139's does. `largest-wide.record`'s hash sits beside the 4-byte fill's R_max, outside the field rows. CI's `committed_case` shows that KVM writes the same bytes (`design.md` §1, Who runs what).
- The `contract_tests.rs` ADR reader: `design.md` §2, row `contract_tests.rs ADR reader`.
- ADR status: the Shared contract's New ADR status. ADR-0139 changes only its Status line and its README row.
- ADR number: if another ADR has taken 0146 by merge time, take the next free number and update every reference in this pull request, recording it as a deviation (`design.md` §6, R10).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). That covers `hyalos-os/tasks/triage/measure-accepts.sh:81-127`, `hyalos-os/monitor/src/contract_evidence_tests.rs:158-208`, `:261-278`, `:362-377`, `hyalos-os/monitor/src/contract_tests.rs:800-840` and `:986`, and Slice 3's fill builder and search output.
- Stop if `/dev/kvm` opens read-write for the executor (Shared contract, No local KVM).
- Stop if any fill's declared run at 720 does not end `result ok 200 effects 1` on either backend (S-04.3; ADR-004). Write no ADR.
- Stop if the ADR's table would need more than one row for any field, so that `adr_limit` would panic (pre-mortem P7; `hyalos-os/monitor/src/contract_tests.rs:803-815`).
- Stop if the contract would have to change for any fill (S-04.5; ADR-004).
- Stop if `declared` writes a `largest.record` that differs from Slice 2's, unless the progress file traces the change to a cause.
- Stop if CI's `hyalos-os` job fails a KVM leg, or if the only way to fit its 20-minute timeout is to ignore or drop a KVM leg. Keep the 2- and 3-byte fill runs to one run per backend (`design.md` §6, R9 and R11; pre-mortem P8).

### Verify

```bash
test -r /dev/kvm && test -w /dev/kvm; echo $?
# expected: 1 (No local KVM)
tmp=$(mktemp -d)
out=$(mktemp -d)/wide
hyalos-os/tasks/triage/measure-accepts.sh input 200 720 "$out" 4
cmp "$out.tsv" hyalos-os/evidence/contract/data/largest-wide.tsv; echo $?
# expected: 0 (4.1)
hyalos-os/tasks/triage/measure-accepts.sh declared 720
# expected: for ascii and fill 4, an "outcome 720 ok" line with its reason and fuel, then each record's SHA-256; no kvm line (4.2)
git add hyalos-os/evidence/contract/largest-wide.record hyalos-os/evidence/contract/data/largest-wide.tsv
hyalos-os/tasks/triage/measure-accepts.sh declared 720
git diff --exit-code origin/main...HEAD -- hyalos-os/evidence/contract/largest.record && git diff --exit-code -- hyalos-os/evidence/contract; echo $?
# expected: 0: largest.record is Slice 2's, and a second declared run rewrote both records to the same bytes (4.2)
grep -o '😀' hyalos-os/evidence/contract/data/largest-wide.tsv | wc -l
# expected: 35209: 177 in each of records 1 to 9 and 176 in each of records 10 to 200, by 3.1's formula at 720 (4.1)
hyalos-os/tasks/triage/measure-accepts.sh input 200 720 "$out-2" 2 && grep -o 'é' "$out-2.tsv" | wc -l
# expected: 70609, by 3.1's formula for the 2-byte fill (Shared contract, Fill)
hyalos-os/tasks/triage/measure-accepts.sh input 200 720 "$out-3" 3 && grep -o '一' "$out-3.tsv" | wc -l
# expected: 47009, by 3.1's formula for the 3-byte fill (Shared contract, Fill)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches guest_utf8_s_04_
# expected: passes; KVM legs skip locally, so say which (S-04.3.e1 via committed_case largest-wide, the 2- and 3-byte fills at 720, S-04.3.e2)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches -- --list guest_utf8_s_04_ > "$tmp/list.txt" && grep -c ': test$' "$tmp/list.txt"
# expected: the listing exits 0, then at least 3: largest-wide's committed case (S-04.3.e1, comparing the data file with the Rust builder: 4.1's independent oracle), the 2- and 3-byte fills at 720, and the 721-byte refusals
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches -- --list --ignored guest_utf8_s_04_ > "$tmp/ignored.txt" && grep -c ': test$' "$tmp/ignored.txt"
# expected: the listing exits 0, then 0: no new test is ignored (pre-mortem P8)
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust,test-switches -- capsules_8_3 capsules_11_6 capsules_11_2 capsules_s_05_2_e1
# expected: every test passes (S-04.4.e1, S-03.1 with nine records, S-04.3's ASCII declared run, 4.3)
grep -c '0139-the-triage-contract-accepts' hyalos-os/monitor/src/contract_tests.rs
# expected: 0 (4.3)
git diff origin/main...HEAD -- docs/adr/0139-the-triage-contract-accepts.md | grep -E '^[-+][^-+]'
# expected: exactly two lines, "-**Status:** Accepted" and "+**Status:** Superseded by [ADR-0146](0146-….md)" (S-04.4.e2)
git diff --exit-code origin/main...HEAD -- hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py; echo $?
# expected: 0 (S-04.5.e1)
python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py; echo $?
# expected: 0 (S-04.5.e2)
for c in $(git rev-list --reverse origin/main..HEAD); do echo "${c:0:7} [0146: $(git grep -h '^\*\*Status:\*\*' "$c" -- 'docs/adr/0146-*.md') $(git grep -h '^| \[0146\]' "$c" -- docs/adr/README.md | grep -oE '(Proposed|Accepted) \|$')] [0139: $(git grep -h '^\*\*Status:\*\*' "$c" -- docs/adr/0139-the-triage-contract-accepts.md) $(git grep -h '^| \[0139\]' "$c" -- docs/adr/README.md | grep -oE '\| [^|]+ \|$')]"; done
# expected: 0146 Proposed in both places and 0139 Accepted on every commit but the last; on the last, 0146 Accepted in both places and 0139 superseded by ADR-0146 in both (S-05.2.e1, e2)
grep -rl --exclude-dir=target 590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40 hyalos-os docs/adr | sort
# expected: only docs/adr/0145-….md (S-03.3 still holds)
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches -- -D warnings
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
cargo xtask layout
cargo xtask lines
cargo xtask docs
# expected: every command exits 0 (context.md §4)
gh pr checks --watch
# expected: hyalos-os (KVM legs run under HYALOS_REQUIRE_KVM=1, within its 20-minute timeout) and lint pass (S-03.1 and S-04.3 on KVM)
```

Dry run S-04.4: read ADR-0146 against `design.md` §2's Successor ADR row. It holds the four field rows (limit, derivation, `largest.record`'s hash, command), each fill's R_max with `largest-wide.record`'s hash beside the 4-byte fill's, and the search output from Slice 3's progress file, and a line saying it supersedes ADR-0139. Record the read against S-04.4 in the progress file.

### Pattern to follow

- `hyalos-os/monitor/src/contract_evidence_tests.rs:362-377` (`capsules_s_05_2_e1`): the data-file check and `committed_case` call, for `largest-wide`.
- `hyalos-os/monitor/src/contract_evidence_tests.rs:158-208` (`CASES`) and `:281-296` (`capsules_8_make_v5_records`, which skips the records `declared` writes).
- `hyalos-os/monitor/src/contract_evidence_tests.rs:261-278` (`committed_case`): the both-backends proof for each committed record.
- `hyalos-os/monitor/src/contract_tests.rs:799-816`: the `include_str!` and `adr_limit` to point at ADR-0146.
- `docs/adr/0139-the-triage-contract-accepts.md:15-30`: the table and search-output form for ADR-0146.
- `docs/adr/0137-hyalos-spike-2-floats-and-a-kernel-image-that-names-its-profile.md:3` and `docs/adr/README.md:153`: a superseded ADR's Status line and row.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Preflight the cited lines and read Slice 3's search output.
2. Add the optional fill argument to `input`, so that the dispatch (`hyalos-os/tasks/triage/measure-accepts.sh:132`) accepts 4 or 5 arguments, and write `hyalos-os/evidence/contract/data/largest-wide.tsv` with `input 200 720 <out> 4`.
3. Add `largest-wide` to `CASES`, set `capsules_11_2` to expect 9, and make `capsules_8_make_v5_records` skip it as it skips `largest`.
4. Change `declared` to write both records on the process backend with no KVM leg: `largest.record` from the default `ascii` fill and `largest-wide.record` with `CAPSULES_FILL=4`, each to its fixed path under `hyalos-os/evidence/contract/`, printing each record's SHA-256. Then run `declared 720`.
5. Add the `guest_utf8_s_04_` tests: `committed_case` for `largest-wide`, including the data-file check; one run of each of the 2- and 3-byte fills at 720 on each backend; and a 721-byte record in each fill refused `InputLimit`.
6. Write ADR-0146 as Proposed, for example as `docs/adr/0146-the-triage-contract-accepts-non-ascii-records.md`; `include_str!` and ADR-0139's Superseded link use its exact file name, add its README row, and point `contract_tests.rs` at it, renaming the `adr_0139` suffixes to `adr_0146` while keeping the `capsules_8_3_` and `capsules_11_6_` prefixes. Earlier packs' progress files that cite the old full names are history and stay. In ADR-0146, cite `MAX_QUESTION` at `hyalos-os/audit/src/record.rs:11`, the line it now holds, where ADR-0139 cites `:15`.
7. Run the full Verify. In the last commit, set ADR-0146 to Accepted and ADR-0139 to superseded, each in its Status line and README row. Wait for CI.

### Files

- Create: `hyalos-os/evidence/contract/largest-wide.record`, `hyalos-os/evidence/contract/data/largest-wide.tsv`
- Modify: `hyalos-os/tasks/triage/measure-accepts.sh`, `hyalos-os/monitor/src/contract_evidence_tests.rs`, `hyalos-os/monitor/src/contract_tests.rs`
- Create: `docs/adr/0146-….md`
- Modify: `docs/adr/README.md`, and the Status line only of `docs/adr/0139-the-triage-contract-accepts.md`
- Create: `docs/plans/hyalos-guest-utf8/progress/slice-04.md`
