# Slice 7 — Prove consecutive deliveries and rehearse rollback

| | |
|---|---|
| **Status** | done |
| **Issue** | #653 |
| **PR** | #667 |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-24 |

`preview/trials.py` compares one attempt's evidence, records an attempt that has none, keeps the series and scores it, checks an altered copy, and checks fresh inputs against the contract's bounds. The guide is `docs/operations/hyalos-preview-evidence.md`. Everything the test host can show without the owners was run there: the comparisons and the audits on three real earlier runs, the altered copy, and both returns on fixture logs. What needs the owners is listed under **Acceptance** as not shown.

## Preflight

Checked on `issue/653`, forked from `main` at `b2affcf`.

| Citation | Holds |
|---|---|
| `hyalos-os/connect/src/discord.rs:32-43`: the message is the header, a blank line and the body in a `text` fence; a body with the fence, or over 2,000 characters, is refused | yes |
| `docs/plans/hyalos-kernel-agent/progress/slice-06.md:97`: run 171's record, its SHA-256 and path, and a one-byte change refused | yes (the run is at lines 90-100) |
| `docs/operations/verify-a-hyalos-record.md:54`: the evidence and keys the customer gathers, exits 0, 1 and 2 | yes (step 4 at 54, the exits at 74-80) |
| `docs/operations/keys-and-recovery.md:26`: record the head, `--expect-head` on verify, backup and restore | yes (22-32) |
| `core/types/src/event.rs:17`: `SCHEMA_VERSION` 27 on main and at v0.1.10, 25 at v0.1.9 | yes |
| `core/hyalos/src/os_cmd.rs:145-172`: `os show` prints `task <seq> <status>`, the job, then `hyalos task`, `program`, `record` and `link` for each link | yes |
| `hyalos-os/audit/src/contract.rs:158-172`: `accepts`: at least `code` code records of at most `SOURCE_CAP` (16,384) bytes, then at most `records` data records, each at most `record_bytes`, together at most `bytes` | yes |
| design.md §2 Trial and guide, Upgrade and return; §5 Trials; §7 R5 | yes; see Deviations for the link check |

No difference touches this slice's Contracts. No file under `core/` changed.

## Acceptance

bot1 is the project's test host. Its install is v0.1.10, the customer's verifier is under `~/.local/state/hyalos-joint/customer/`, and earlier real runs of the advisories task are in its run directories. Nothing was started, signed, authorised, paid for or posted for this slice.

| ID | How it was shown |
|---|---|
| S-07.1 | In part. `compare` on three real earlier runs, against the set's committed contract, SDK and script and the checked-in guest (`spikes/438/guests/micropython.wasm`, the record's guest). Tasks 170 and 180 (jobs 171 and 181, identity `78d440b0…267e`, program `b0fd2d81…42141`): the v1 task, identity, program, record hash and path, link, guest, framed inputs and the first three files all held. The one reason was `delivery.none`, since no post was checked at the destination. The customer's verifier, with `PATH=/usr/bin:/bin` alone, passed records 171 (`67353091…adb63`), 181 (`eae3a72a…7bc4`) and 166 (`2d6490b2…5ece`) with exit 0, and the originals were unchanged. **Not shown:** a counted series of ten, which needs ten paid runs, ten signatures, ten authorisations and the destination's posts |
| S-07.1.e1 | Live: `trials.py bounds` on run 171's inputs: `17 data records of at most 17; the largest 142 bytes of at most 142; 1822 bytes of at most 1822`, inside. `test_trials.py`, in CI's lint job: `bounds` at every limit and one over each, a code record over its cap, too few code records, another contract first, a trailing byte; and each comparison fails its case (another v1 task in the result or `os show`, none, or one that is not a number; another identity in the result, record or `os show`, or one not authorised; another program; another hash; another run's record; a failed or missing link; a guest that differs; a trailing byte, a short framing or another header; an input more or out of order; another contract, SDK or script; no post, two, another id, altered content, or a post from a run with no effect), the attempt order, a stop until reconciled, uniqueness of task, job, receipt and record across the series and after a reset, a recurring identity allowed, a change of candidate, environment or client starting again, ten in a row, and a public row with no receipt, post or path. The formatter is read from `discord.rs` and compared |
| S-07.1.e2 | A failed job with audit 0 between successes resets the streak and stays in the series (`s_07_1_e2_…`), as do an inconclusive audit, a missing proof and an attempt with no evidence, which `--unavailable` records under its own number (a post with no record stops the series until reconciled). Live: job 166 (task 165, `os.monitor_failed`) passes the customer's audit with exit 0, and `compare` counts it out with `job.not_succeeded` and `link.not_ok` |
| S-07.1.e3 | Live on record 171: `trials.py altered` made two copies with their sidecars and changed one hex digit of the second's first input, and the customer's verifier gave `unaltered copy: verifier exit 0; altered copy: verifier exit 1; original unchanged`. In CI, a stub verifier: accepting, inconclusive, refusing the unaltered copy too, or touching the original each fails the check; a missing or unrunnable verifier and a record with no hex input to change stop; a relative verifier path is refused, and the verifier is given no environment but `PATH` |
| S-07.2 | In part, on fixtures. Built on bot1 from their tags: v0.1.9 (schema 25), v0.1.10 and `b2affcf` (both 27). Fixture installs under a fixture key; nothing of the real install was touched. **Not shown:** a return on the real install, with its own key, ledger and a coding job |
| S-07.2.e1 | Prior v0.1.10. Baseline: it listed tasks 3, 2, 1 at head `3:473d4995…7b05` and made a backup. The current engine wrote tasks 4 and 5 (head `5:02e1c4e4…5ca7`), archived the later history, and restored the archive at that head with `init` checking the key. On a copy, v0.1.10 passed `log verify --expect-head 5:02e1c4e4…` and listed tasks 5 to 1. The live fixture log was unchanged |
| S-07.2.e2 | Prior v0.1.9. Baseline: tasks 3, 2, 1 at `3:34659e51…ff36`, with its own backup. After the current engine wrote tasks 4 and 5 (`5:67d320dc…8d77`), v0.1.9 passed `log verify --expect-head` on a copy, and `hyalos tasks` refused: `event 4: event schema version 27 was written by a newer Hyalos; this build reads up to version 25`. In isolation it restored its own pre-change backup at `3:34659e51…`, `init` passed, it verified that head and listed tasks 3, 2, 1. The gap, events 4 and 5, is in the archive, which the retained current binary read (tasks 5 to 1). The live fixture log and the three binaries were unchanged (SHA-256 before and after) |

**Verify.** `python3 -I preview/test_trials.py`: every case passed locally. CI's lint job runs it. `HYALOS_REQUIRE_GIT=1 cargo test --locked -p hyalos --test run_job --test log_backup` runs in CI's test job, since no cargo test runs on the development machine. The customer's four commands were run on bot1 for records 171, 181 and 166 as above (`hyalos os show`, `sha256sum`, `cmp` of the guest, the verifier with `env -i PATH=/usr/bin:/bin`).

**Mutation check.** 74 single changes to `trials.py` all fail `test_trials.py`, and the unchanged script passes in the same harness. They cover each comparison removed or loosened (the v1 task among them), the delivery verdicts and the stop, `--unavailable` and its stop, reconciliation, the order, the streak's reset on a gap, a reuse, a reason, an audit or a change of frame or set, M1's bound and its unmeasured launches, a time before the launch, the series' row checks, the public row, the series' mode, the altered copy's control, environment, sidecars, change and verdict, and each of `bounds`' limits. The first run left 5 uncaught; a case was added for each, and one change that was dead code was removed from `trials.py` instead. After review, the 37 new cases fail against the PR's first script, and of 21 new changes, 5 survived at first: three tests were made stricter, and two were clauses another branch already covered, which were removed.

**Skips.** None in `test_trials.py`.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| S-07.2: verify and list the current copy with the prior engine, and rehearse both returns | Rehearsed on fixture installs under a fixture key, with logs written through `hyalos-log` by a scratch program, and the engines built from their tags | An engine opens a log only with its `engine.key`, which is the operator's secret, and a return on the real install would act on it | n: the same commands, and the same refusal, on a log of the same versions |
| S-07.1.e1: match the receipt by message id at the destination | `compare` takes the posts seen after the checkpoint as a private file, `posts.json`, which the operator writes | The destination is the operator's; no tool here reads Discord | n |
| Verify: `cargo test … --test run_job --test log_backup` | CI runs it | Project rule: no cargo on the development machine | n |
| Files: the three new files and `ci.yml` | Also the `preview/` row in CLAUDE.md | That row lists the preview's scripts | n |

## Decisions

- **Owners' steps waived.** On December 24, 2026 the owners waived the steps below, which need a real operator, customer and Discord destination, so the slice is done without them. Each in its owner's terminal, on the installed candidate:

  1. **Before each attempt, all three:** `readiness.py check` with `--confirmed`, the destination checkpoint, and a fresh `hyalos os fetch` checked with `trials.py bounds`.
  2. **The counted series:** ten consecutive live advisories attempts from one client (paid model calls); the operator signs the program (`hyalos os sign`, a decision); the customer authorises each exact identity with a fresh canary; the agent's user passes the identifier; the operator reads the destination before and after into `posts.json`; each attempt goes through `trials.py compare`, the customer's audit and `hyalos-verify`, then `trials.py score` and `publish` for M1 and M2.
  3. **The return on the real install:** the guide's return with the real `engine.key`, `operator.pub` and ledger, `readiness.py upgrade` and `readiness.py chain compare`, and one coding job (paid).

- `compare` exits 2 and the series stops on any delivery that is not the one expected post: none, two, another id, altered content, or a post when the run made no effect. Nothing is resent. `reconcile` records that the operator looked, and the attempt still does not count.
- A run with no effect and no post is `no_effect`: it does not count, and it does not stop the series.
- An attempt whose evidence does not exist is recorded with `compare --unavailable <what>`, from a fixed list, under its own number. Without it, `compare` writes nothing for missing evidence and says to use it, so a failure cannot vanish as a skipped number. A post with no record is `unexpected` and stops the series.
- `compare` binds the v1 task: the result's must be a number and equal `os show`'s first line (`task.mismatch`).
- Each row keeps a digest of the set's contract, SDK, script and trusted guest; a change starts the count again, so the frozen candidate is the set's bytes, not only its label.
- `altered` first runs the verifier on an unaltered copy and needs exit 0, so a refusal caused by wrong keys, links or guest does not pass the check.
- `bounds` checks fresh inputs before an attempt as the monitor does; the operator fetches them with `hyalos os fetch`, which writes no event.
- A time earlier than the launch, and a series row missing a field or with one of the wrong type, stop rather than count.
- `compare` also requires `os show`'s `link os.ok` for the job, the engine's own outcome for the record (design §5: the identity matched across start, result, link evidence and the verified task).
- A failed result names no identity, program or record. `compare` checks those fields only where the result has them, so a failed job is counted out for its failure, not for fields it never had.
- The score's streak restarts at a change of candidate, environment or client; any reuse of a v1 task, job, receipt or record anywhere in the series breaks it, as does a gap; the hyalOS identity may recur.
- M1 is per client, strictly under 600 seconds, and an unmeasured launch rules out a pass.
- The series file is private (0600). `publish` prints the public rows: no receipt id, post, path or identifier.

## Discoveries

- `hyalos log verify` passes on a log the earlier engine cannot open; only a command that opens the engine, such as `hyalos tasks`, shows it (as Slice 3 found).
- The advisories contract's `accepts` limits are exactly run 171's inputs (17 records, 142 bytes the largest, 1,822 in all). A new advisory for any of the four packages takes a fresh fetch outside them, and every run then fails its input limit until the contract is measured again. The `bounds` step before each attempt shows it.
- The fixture logs held no signed decision, so `log verify` passed there without an operator key. A real log holds them, and `log verify` fails on one with no key, so the guide passes `--operator-key-file` to each verify in a private copy (found in review).
- On a host whose umask is 002, a hand-written `engine.pub` is group-writable and the engine refuses to trust it. The rehearsal sets `umask 022`.
- Slice 8: link `docs/operations/hyalos-preview-evidence.md`; the M1 and M2 rows come from `trials.py publish` and `score`.
