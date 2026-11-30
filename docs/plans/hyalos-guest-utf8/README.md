# hyalOS: a MicroPython guest that checks UTF-8 natively

| | |
|---|---|
| **Status** | done |
| **Type** | Feature |
| **Size** | M — 4 slices |
| **Modifiers** | security, performance, public-api |
| **Issues** | #551–#554 (Slices 1–4) · epic #532 |
| **Owner** | retroboot |
| **Opened** | 2026-11-29 |

## Brief

Planned from issue #532, found in Slice 8 of [`../hyalos-kernel-capsules/`](../hyalos-kernel-capsules/README.md) (#515) and accepted there as a known limit of the triage contract (ADR-0139).

**The problem.** The committed MicroPython guest, `spikes/438/guests/micropython.wasm`, is built at `MICROPY_CONFIG_ROM_LEVEL_MINIMUM` (`spikes/438/micropython/port/mpconfigport.h:7`). At that level `str` has no unicode support, so `bytes.decode` checks nothing. The generated SDK must skip a data record that is not UTF-8 before any question (ADR-018 of the capsules pack), so it walks every record holding a byte of 0x80 or more in Python (`_utf8`, `hyalos-os/generate/generate.py:225`), at about 60,000 fuel per byte. One 720-byte accented title costs about 43M fuel (720 × 60,000), and the declared largest ASCII input already uses 171.5M of the 200M (ADR-0139), so one such record in a full input ends the run `OutOfFuel`. That is refused, so it fails closed, but a task whose data is not ASCII cannot run. The triage contract's `accepts` limits (`record_bytes` 720, `bytes` 144,000) are measured on ASCII records only.

**A catch the issue did not name.** Turning on `MICROPY_PY_BUILTINS_STR_UNICODE` with its check is not enough on its own. MicroPython v1.29.0's check, `unicode_encoding_check` (`py/unicode.c:183` at the pinned commit), only matches lead and continuation bytes. It accepts overlong forms (`C0 80`), surrogates (`ED A0 80`) and code points above U+10FFFF (`F4 90 80 80`, leads `F5` to `F7`). The SDK's walk and the monitor's question check are strict UTF-8, so a title the loose check accepts would pass the SDK's skip and then be refused at its question (`ModelRefused`, `hyalos-os/ABI.md:109`), which is what the skip exists to prevent. The developer chose, on 2026-11-29, to make the native check strict: `build.sh` applies a small committed patch to the pinned upstream tree, so the guest's check accepts exactly what Rust's `str::from_utf8` accepts.

**The outcome wanted.** A rebuilt MicroPython guest whose `bytes.decode` validates strict UTF-8 natively, a generated SDK that skips a non-UTF-8 record with that one call and no Python walk, and the triage contract's `accepts` limits re-measured with non-ASCII records in the measurement. The guest gets a new hash, so every committed MicroPython version 5 record is re-recorded and the change gets its own repository ADR.

**Answers given for the developer on 2026-11-29** (the developer delegated every checkpoint answer to the Facilitator except a real security issue; the ADRs in `decisions/` record each with its rejected options):

- The native check is made strict by a committed patch applied in `build.sh`'s `build()`, so both reproducible builds get it (developer's choice).
- The guest stays at `spikes/438/guests/micropython.wasm`. Seven Rust test files, two probes and CI's path filter name that path (`context.md` §2, Area E), and moving it is not what #532 asks.
- Every committed version 5 record that names the old guest is re-recorded with the new one. No copy of the old guest is kept in the tree. The eleven version 4 spike records under `spikes/438/evidence/` stay as history naming the old guest, which no build can replay, and `spikes/438/README.md` says which commit holds the bytes they name.
- The re-measured limits go in a new repository ADR that supersedes ADR-0139 with the whole table, and the tests that read ADR-0139's table read the new one.
- The re-measurement runs each size with ASCII records and with records filled with 2-, 3- and 4-byte characters, each fill's R_max is searched on its own, and every fill must reach 960.
- A wrong patched check is a correctness bug in the attested guest program: it can skip a valid record or keep a bad one, and so give a wrong `ok` count, as a bug in `script.py` or today's Python walk could. S-01.1 catches it before merge, and the record replays, so it can be reproduced. The monitor's own strict check is unchanged, and the guest's correctness is never a trust assumption, so it is not a new trust boundary (ADR-007). The patch is recorded in the guest ADR, not in `hyalos-os/review/scope.toml`, whose rows are Cargo lockfile crates.
- The golden set is regenerated in place: every stand-in key file under `hyalos-os/audit/tests/golden/v5/` is kept, and only records, salts, attestations, replies and reports are rewritten, with the system clock at regeneration (`capsules_make_golden_v5` reads a key that is present, `hyalos-os/monitor/src/live_tests.rs:1162-1167`).
- A rebuilt guest that gains a WebAssembly import is a stop; one that needs a further upstream source or configuration line is a recorded deviation.
- The upstream source stays trusted by its pinned commit, as today; a rebuild whose hash differs from the one `spikes/438/README.md` records is a stop. The builder's own `build.sh` run is the reproducibility proof, as for the current guest.
- The executor runs every step except the KVM legs, which CI's `hyalos-os` job runs with `HYALOS_REQUIRE_KVM=1`: KVM runs crash the developer's machine, so no slice runs them locally. Records are written on the process backend and CI shows they replay on KVM. The executor sets each new ADR to Accepted in its pull request's last commit, as the repository's rules say.
- The `accepts` search and the re-record runs use a `test-trust` build with the stand-in model, as ADR-0139's did; `no_stand_in` and `no_stand_in_v5` keep it out of a default build.
- `script.py` is run under the rebuilt guest; any change in its output with unicode `str` is shown by the re-recorded records and recorded in the slice's progress file.

**In scope:** the patched, rebuilt guest and its reproducible build; the SDK generator's UTF-8 skip; every committed record, golden report and test that names the old guest's hash; the `accepts` re-measurement and ADR-0139's successor; the ADR for the guest change.

**Out of scope:** any other MicroPython feature (floats, `max`, `min`, `set`); a change to the monitor's own UTF-8 check; new profiles; Monty.

## Route

- **Feature:** a task whose data is not ASCII gains the ability to run within its fuel, behind stories with acceptance criteria.
- **M:** the patched guest build and its ADR, the SDK's native skip with every committed record re-recorded, and the `accepts` re-measurement.
- **security, performance, public-api:** the patched upstream check decides which data records the SDK skips, and its patch is third-party code the repository now changes; the fuel per non-ASCII byte sets the `accepts` limits; the new guest hash is pinned by every committed record and read by every verifier.

## Read order

1. This file, including **How to execute this pack** below
2. [`prd.md`](prd.md): problem, goals, non-goals, stories and acceptance criteria
3. [`context.md`](context.md): what exists today, with file citations, conventions and glossary
4. [`decisions/`](decisions/): the decisions and the options rejected
5. [`design.md`](design.md): architecture, contracts and modifier sections
6. [`plan.md`](plan.md): the slices, their order and acceptance criteria per slice
7. [`cold-read.md`](cold-read.md): results of the cold-read review of this pack
8. `progress/`: one file per slice once execution starts

## How to execute this pack

These rules are the same in every pack. They live here so an executor needs nothing but this
folder and the repository.

1. **Work one slice at a time.** A slice is one issue and one PR. Its issue body carries a line
   `Plan: docs/plans/hyalos-guest-utf8 · Slice: N`.
2. **Preflight before editing.** Confirm that every path and symbol `context.md` cites, and that
   your slice touches, still exists as described. Record anything that differs in your slice's
   progress file as a deviation. If the difference touches your slice's **Contracts**, stop.
3. **Mandatory beats guide.** In `plan.md`, every slice's **Outcome**, **Acceptance**,
   **Contracts**, **Stop conditions** and **Verify** are mandatory. **Pattern to follow**,
   **Suggested path** and **Files** are guidance. You may leave the suggested path if every
   mandatory item still holds. Record why in your progress file.
4. **Trace acceptance.** Every acceptance criterion ID in your slice (for example `S-04.2`), and
   every example row under it in the PRD's **Rules and examples** (for example `S-04.3.e1`), must be
   shown to hold. Use a test that names the ID or, where the repo has no test runner, a verification
   step recorded against the ID in your progress file. Follow the levels in the design's **Test
   strategy**.
5. **Stop conditions are hard stops.** When one triggers, stop, leave the branch intact, write the
   blocking question into your progress file with status `blocked`, and report. Do not work around it.
6. **Do not silently edit the plan.** If the PRD, an ADR, `design.md` or another slice turns out to
   be wrong, record it as a deviation. If it changes a contract, that is a stop.
7. **Write your progress file** at `progress/slice-NN.md` (`NN` is the slice number, zero-padded)
   and commit it in the same PR as the slice. Give it these sections, in order:
   - **Header:** Status (`in-progress`, `blocked` or `done`), Issue, PR, Executor model if known,
     Date.
   - **Preflight:** each citation checked, and whether it holds.
   - **Acceptance:** each criterion ID and example ID, and how it was shown.
   - **Deviations:** a table of plan said / reality / why / contract affected (y/n).
   - **Decisions:** choices the plan left open.
   - **Discoveries:** what the next slice or the retro should know.
   - **Blocked on:** only when blocked; the question and the stop condition that triggered.

   If this README's Status is `published`, change it to `executing` in the same commit.
8. **Close the pack when you finish the last slice.** If every other slice's progress file says
   `done`, add a **Retro** section to this README in the same PR and set **Status** to `done`.

## Open questions

None. The two open at Discover (where the guest lives, and whether old-guest records stay readable) were answered at the acceptance checkpoint on 2026-11-29 and are recorded in `decisions/`.

## Retro

| Cold read predicted | What diverged | Slice | Lesson for the next pack |
|---|---|---|---|
| Nothing about which upstream functions skip the check (Slice 1 recorded them as a discovery) | Slice 1's discovery named `chr` and literals as callers of `mp_obj_new_str_from_utf8_vstr`. Review of Slice 2 found the caller is `repr`, and that `chr` and literals use two other unchecked functions. ADR-0145 was corrected before merge | 1, 2 | Cite an upstream claim by file and line in the progress file, so the next reader can check it in one step |
| aQ1 (trust): the `--admin` merge approval had to be recorded (ADR-007) | Held. Every slice merged with `--admin` after a green CI and a clean review. ADR-0145's Accepted change had to be redone once, since a review fix came after it. ADR-007's rule (a new commit, then accept again last) covered it without rewriting history | 2 | Accept an ADR only after the review loop is clean, not when the PR is opened |
| aQ14: no rule for a non-monotonic search | None occurred. Every fill's outcomes were monotone about its edge, and every failure was `OutOfFuel` | 3 | — |
| The search would show whether the fills reach 720, with a stop below it (P3) | Every fill cleared it by far. The least `record_bytes` is fill `2`'s 1608, and ASCII's R_max rose from 960 to 2715 once the old SDK's integer fast path was gone | 3 | A guest or SDK change can move fuel by a factor. Measure before planning margins around the old numbers |
| bQ10–bQ13 (Slice 4's `declared`, `input`, the hash column, test renames) | Built as the adopted defaults said. The cited line numbers had moved after Slice 3's edits, but the contracts had not | 4 | Cite a symbol beside every line number in a later slice, since earlier slices shift lines in the same files |
| Line-number citations hold (preflight) | Small drift in Slices 3 and 4 (`PROVISIONAL` at `:23`, not `:20-22`; `CASES` and `committed_case` lower after Slice 3). None touched a contract | 3, 4 | As above |
