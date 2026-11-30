# Slice 2 — Every version 5 report states the source and delivery limit

| | |
|---|---|
| **Status** | done |
| **Issue** | #561 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-30 |

## Preflight

Checked on the branch's base, `7daf31b`, before any change. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 10450 / 12000 lines (87.1%)`.

The regeneration preflight, as the plan writes it, printed no `failed:` line, and `git status --porcelain hyalos-os/audit/tests/golden/v5` printed nothing: regeneration on the base reproduces both reports.

| Citation | Holds |
|---|---|
| `hyalos-os/audit/src/report.rs:11` `RUNTIME_LIMIT`; `:108` its push in `audit_report` | holds |
| `hyalos-os/verify/tests/cli.rs:209` `RUNTIME_LIMIT_LITERAL`; `:218` `v5_golden`; `:203-260` the pinned text | holds |
| `hyalos-os/verify/tests/cli.rs:282`, `:292` the `capsules_s_10_1_e1`, `capsules_s_10_2_e1` tests | holds |
| `hyalos-os/monitor/src/contract_tests.rs:967` `capsules_11_2_every_committed_v5_record_and_report_still_passes` | the test is there, at `:1047` (Slice 1's tests moved it); it takes `kvm_backend` as said |

## Acceptance

| ID | How it was shown |
|---|---|
| S-07.1 (report side) | S-07.1.e2, on both programs. S-07.1.e1, the live record, is Slice 11's, and the stand-in chat record is Slice 8's |
| S-07.1.e2, verifier | `connectors_s_07_1_e2_every_golden_v5_report_ends_with_the_source_limit_once` (`verify/tests/cli.rs`): the output is the committed report, the line is in it once, and it is last, after `RUNTIME_LIMIT` |
| S-07.1.e2, `audit` | `connectors_s_07_1_e2_the_monitors_audit_gives_every_golden_v5_report` (`monitor/tests/audit_cli.rs`) |
| S-07.2 | `connectors_s_07_2_only_a_version_5_report_gains_the_source_limit`: the version 5 text is the version 4 text with the two limits after it, and versions 1 to 4 hold neither |
| S-07.2.e1 | `connectors_s_07_2_e1_older_reports_are_the_committed_ones_without_the_source_limit`, over the four committed records (versions 1, 1, 2, 3); the Verify's `git diff --stat` of their reports is empty. No version 4 record has a golden report, so version 4 rests on the S-07.2 test |
| 2.1 | `connectors_2_1_each_golden_v5_report_gained_only_the_source_limit`, and the Verify's diff counts |

`capsules_11_2_…`, the monitor's golden version 5 reader, boots KVM, so it was not run here. **CI only** (`hyalos-os` job).

### Verify, as run by the executor

The plan's local block, unedited, run after a commit of the changes, under an `ERR` trap that fired for no command:

```text
fmt, both clippys: no output, no warning
s_07_1_e2 2   s_07_2_e1 1   2_1 1
regeneration after the commit: no failed: line; git status of golden/v5: no output
connectors_ -- --skip _kvm: audit 2, hyalos-verify cli 4, task-kernel 7, audit_cli 1, generate 5 passed; 0 failed
hyalos-verify --test cli: 30 passed; 0 failed
no_stand_in 1, no_stand_in_v5 2, no_spike_profile 1 passed; 0 failed
skipped: lines: none
diff counts of the v5 reports: 2 and 2; git diff --stat of the older reports, records and salts: no output
hyalOS: 10452 / 12000 lines (87.1%)
```

2 lines added, against a share of 3 and a stop at 5. At the root, `cargo fmt --all --check`, `cargo xtask layout`, `docs`, `hyalos-unsafe`, `review-scope` and `review-package` pass.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Files lists only `verify/tests/cli.rs` for tests | `monitor/tests/audit_cli.rs` gains one test | S-07.1 names `audit` beside the verifier, and no test ran the monitor's `audit` on a golden version 5 record. This one boots no machine, since `audit` replays in its own process | n |
| Files lists neither `docs/operations/verify-a-hyalos-record.md`, `hyalos-os/RECORD.md` nor `verify/tests/real.rs` | The guide and `RECORD.md` state the new limit, and `s_06_3_e2_local_7_3_the_guide_lists_every_limit_the_report_can_print` counts 10 limits instead of 9 | That test requires the customer's guide to list every `not proven:` line the report can print. CI's `hyalos-os` job failed on it on the PR's first commit; no Verify command of the slice runs it | n |

## Decisions

- `SOURCE_LIMIT` is reached as `hyalos_audit::report::SOURCE_LIMIT`. It is not re-exported from `lib.rs` beside `RUNTIME_LIMIT`, because the longer `use` line wraps and costs two more lines, and nothing in this slice needs it there.
- 2.1 is held in a test by the SHA-256 of each report as it was on the base. A later change that regenerates the golden version 5 records must replace the two digests; the test's comment says so.

## Discoveries

- A slice that runs `capsules_make_golden_v5` breaks `connectors_2_1_…` if it rewrites the triage or digest record: Slice 8 adds a chat record beside them and must leave those two alone.
- `hyalos-verify`'s `cli` tests run `target/release/task-kernel` in `s_03_1_e1_…`, which a `-p hyalos-verify` run does not rebuild. The new monitor test uses `CARGO_BIN_EXE_task-kernel` instead.
- The slice's Verify runs none of `hyalos-verify --test real`. A slice that adds a `"not proven: ` line to `audit/src` must add it to the guide and run that test.
