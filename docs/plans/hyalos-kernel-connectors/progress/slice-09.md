# Slice 9 — The OSV source connector writes the framed inputs, or nothing

| | |
|---|---|
| **Status** | done |
| **Issue** | #568 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-04 |

## Preflight

Checked on the branch's base, `0bc176a`. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 10924 / 12000 lines`.

| Citation | Holds |
|---|---|
| `MAX_RECORDS` (`hyalos-os/monitor/src/inputs.rs:19`), 4,096 | holds |
| `frame` (`inputs.rs:75`) and `parse` (`inputs.rs:52-72`): magic `hyalos.inputs/2\n`, a `u32` BE count, then each record as a `u32` BE length and its bytes | holds |
| `read_inputs` (`inputs.rs:46-49`) | holds |
| `RECORD_MAX` (`hyalos-os/monitor/src/kvm.rs:323`), `HEAP.end - HEAP.start` with `HEAP` `0x80_0000..0x180_0000` (`kvm.rs:40`), 16,777,216 | holds |
| The `task` command (`hyalos-os/monitor/src/main.rs:970-980`) | holds at `main.rs:1010-1020`, the same code: it reads the guest and the inputs and prints `current_task`'s identity, then `guest <sha>` |
| `fixture_tests.rs:1-6` header and its `HYALOS_REGENERATE_FIXTURES` branch (`:380-393`) | holds (`:381-385`) |
| `progress/slice-04.md`: OSV needs no credential; the batch reply lists `{"id":…,"modified":…}` and no `next_page_token`; 6 of 17 advisories lack `database_specific.severity` and `PYSEC-2021-66` lacks `summary` | holds; no stop (Slice 4's Decision: `modified` is metadata about the id, not "more than ids") |
| `hyalos-os/connect/` from Slices 5 and 6: `origin`, `post`, `silence`, `Failed`, `MAX_REPLY`, `TIMEOUT`, `crate::responder` declared once in `lib.rs`, `tests/release.rs` | holds |
| `hyalos-os/connect/tests/fixtures/osv/packages`, Slice 4's declared list | holds, unchanged |

## Acceptance

### What ran locally, and what did not

This host crashes when a test boots a KVM machine, and `/dev/kvm` opens here. Before the `task-kernel` run, the tests its filter selects were listed (`-- --list` with the same filter and `--skip _kvm`): exactly the two new tests below, which read a file with `read_inputs` and run the built monitor's `task` command, which reads two files and hashes them. Neither names a backend, `kvm_backend`, `machine_gate` or the runner. No test reaches a real host: every request goes to the `127.0.0.1` responder.

Ran locally:

- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --features test-switches`: lib 23, `discord` 18, `github` 12, `osv` 15, `release` 3 passed; 0 failed.
- `… -p hyalos-connect --test release` (no feature): 3 passed; 0 failed.
- `… -p task-kernel --features $fm connectors_s_06_ -- --skip _kvm`: unit tests 2 passed (424 filtered out); `audit_cli`, `generate` and `release_switches` 0 selected; 0 failed.
- No test printed a `skipped:` line.

Not run locally, left to this PR's CI `hyalos-os` job: every other `task-kernel` test and the whole workspace, KVM legs included; and the CI count of two `connectors_9_6_tool_… ok` lines (the workspace step and the no-feature release step).

`bin` is `hyalos-os/connect/tests/osv.rs`: the built `hyalos-source-osv`, started with an empty environment but the base-URL override, against a responder that routes `POST /v1/querybatch` and each `GET /v1/vulns/<id>` to its recorded or hand-written reply. Every failure there goes through `Run::failed`: exit 1, empty stdout and stderr, and neither `<out>` nor `<out>.pending`. `monitor` is `hyalos-os/monitor/src/inputs_tests.rs`.

| ID | How it was shown |
|---|---|
| S-06.1, S-06.1.e1 (tool) | bin `connectors_s_06_1_e1_tool_the_records_are_the_hand_written_ones`: on Slice 4's list and replies, the file's records, read by hand from the framed layout, are the three triage files then 17 data records; four are compared with records written out by hand in the test (B5): the first lodash record, minimist's (`CRITICAL`), `PYSEC-2021-66` with `-` for both severity and summary, and `RUSTSEC-2020-0071` with `-` for its severity; lodash's four ids are in byte order |
| S-06.1.e1 (monitor) | monitor `connectors_s_06_1_e1_monitor_the_connectors_file_reads_as_framed_inputs`: `read_inputs` reads `expected.input` as 20 records, the triage files first, then six-field data records, minimist's equal to the hand-written bytes |
| S-06.2, S-06.2.e1 | bin `connectors_s_06_2_e1_tool_two_runs_on_the_same_replies_write_the_same_bytes` |
| S-06.3, S-06.3.e1 | bin `connectors_s_06_3_e1_tool_an_error_status_writes_nothing_and_echoes_nothing`: `error-status-reply.json` served with `500` to the batch (one request) and to one advisory's `GET` |
| S-06.3.e2 | bin `connectors_s_06_3_e2_tool_a_reply_of_another_shape_writes_nothing`: `wrong-shape-reply.json`, ten more batch shapes (not JSON, an array, an extra key at top level, in a result or in an advisory, a numeric id, no id, a numeric `modified`, `vulns` an object, one id listed twice), each with one request; three advisory replies (not JSON, an array, a numeric summary); a batch and an advisory over 1 MiB; a redirect of the batch and of an advisory; `next-page-token-reply.json` (one request) and a `next_page_token` in an advisory |
| S-06.4 | bin `connectors_s_06_4_tool_requests_carry_only_the_list_and_ids_from_the_reply`: the batch body equals Slice 4's `querybatch-request.json` byte for byte; the other requests are 17 bodiless `GET /v1/vulns/<id>`, one per recorded id; every request carries `User-Agent: hyalos-source-osv` and no `Authorization`. The tool reads no descriptor and takes no credential |
| S-06.5, S-06.5.e1 (monitor) | monitor `connectors_s_06_5_e1_monitor_one_changed_byte_is_another_identity`: `task` on `expected.input` twice gives one identity, and on a copy with its last byte changed another |
| S-06.6 | bin `connectors_s_06_6_tool_a_request_with_no_answer_fails_within_its_limit`: `osv::records` with a 500 ms limit against a batch that never answers (one request) and against an advisory `GET` that never answers each fail within 10 s; the binary's `TIMEOUT` (30 s) is at most 35 s |
| S-06.7, S-06.7.e1 | bin `connectors_s_06_7_e1_tool_no_advisory_is_exit_2_with_no_file`: `crates.io itoa 1.0.11` with `querybatch-none-reply.json` exits 2, silent, no file, one request equal to `querybatch-none-request.json`; the declared list plus the `itoa` entry gives the same records as the list alone |
| S-06.8 | bin `connectors_s_06_8_tool_each_record_names_its_entry_and_a_shared_advisory_gives_two`: every data record's fields 2 to 4 are a declared entry; one advisory matching `npm lodash 4.17.20` and `4.17.19` gives two records, in list order, from one `GET` |
| 9.1 | bin `connectors_9_1_tool_an_id_outside_the_form_or_another_id_in_its_reply_fails`: nine ids outside the form (empty, `.`, `..`, `/`, a space, `%`, `?`, non-ASCII, 65 bytes) fail with only the batch request; a 64-byte id of every allowed character is fetched and recorded; a `GET` reply naming another id, or none, fails |
| 9.2 | bin `connectors_9_2_tool_a_wrong_result_count_or_201_ids_fails_before_any_get`: three and five results for four entries, and 201 distinct ids, each with one request |
| 9.3 | bin `connectors_9_3_tool_the_output_is_published_without_replacing_anything`: a present `<out>` or `<out>.pending` is refused before any request and left as it was; `publish` called directly does not replace an `<out>` that appears after the check and removes its own pending file, leaves a pending file it did not create, and on success leaves only `<out>`; a `404` on a later `GET` leaves neither file. Verify's `hard_link` count: exit 0; `unsafe` grep: no output |
| 9.4 | bin `connectors_9_4_tool_expected_input_is_the_connectors_output`: regenerates the file in a temporary directory and compares it byte for byte; `HYALOS_REGENERATE_FIXTURES=1` rewrites it (how it was made). Verify's `git status` on it after the test run: no output |
| 9.5 | bin `connectors_9_5_tool_every_failure_path_is_silent_exit_1` (no argument, the list only, no whole file, a missing list, a missing or directory whole file, all with no request; the `test-switches` panic trigger, exit 1 not 101; nothing listening), and every failure in the other bin tests through `Run::failed` |
| 9.6 | `tests/release.rs` `connectors_9_6_tool_the_osv_connectors_override_is_read_only_in_a_test_switches_build`, run with and without the feature (both `ok` locally). The release-built `hyalos-source-osv` holds no `HYALOS_TEST_CONNECT_BASE_URL` (Verify's trace loop: no output). The CI count of two lines is this PR's CI |
| 9.7 | bin `connectors_9_7_tool_pairs_over_200_fail_after_the_one_batch_request`: `pairs-over-200-reply.json` (two entries, the same 101 ids, 202 pairs) fails after exactly one request; 200 pairs over 100 ids pass, with one `GET` per id (101 requests) |
| 9.8 | bin `connectors_9_8_tool_a_malformed_list_sends_nothing`: 16 malformed lists (empty, a lone newline, two or four fields, two spaces, a leading or trailing space, a tab, `\r`, an empty line inside or at the end, a duplicate line, `*`, non-ASCII, a quote, a 129-byte field) each fail through the binary with no request; 128-byte fields, a list without its last newline and every allowed character pass `osv::packages` |

### Verify, as run by the executor

The plan's local block, unedited, run as a script, compiler progress lines filtered:

```text
fmt: no output; clippy with $f and without: no warning
s_06_1_e1_tool 1  s_06_2_e1_tool 1  s_06_3_e1_tool 1  s_06_3_e2_tool 1  s_06_4_tool 1  s_06_6_tool 1
s_06_7_e1_tool 1  s_06_8_tool 1  9_1_tool 1  9_2_tool 1  9_3_tool 1  9_4_tool 1  9_5_tool 1
9_6_tool 1  9_7_tool 1  9_8_tool 1  s_06_1_e1_monitor 1  s_06_5_e1_monitor 1
hyalos-connect --features test-switches: lib 23, bins 0, discord 18, github 12, osv 15, release 3 passed; 0 failed
--test release (no feature): 3 passed; 0 failed
task-kernel connectors_s_06_ --skip _kvm: 2 passed (424 filtered out); 0 failed
skipped: lines: none
trace (three binaries): no output
ls-files: both paths; packages diff: no output; expected.input status: no output (after staging)
unsafe, set_var, echo scan: no output; hard_link: exit 0
hyalos-unsafe: unsafe only in the 11 listed files, each use with a SAFETY comment
review-scope: 51 rows agree with 3 lockfiles
hyalOS: 11141 / 12000 lines (92.8%)
```

217 lines added (B 10924, n 11141; `src/osv.rs`, the binary and `lib.rs`'s `get`, `frame`, `pending` and `publish`), against a share of 290 and a stop at B + 435 = 11359. At the root, `cargo fmt --all --check`, `cargo xtask layout` (`21 workspace crates`), `cargo xtask docs` (`194 references in 3 pages`) and `cargo xtask review-package` (`7 sections, … 31 code references`) pass.

The CI part of Verify (the `hyalos-os` job's conclusion and its two `connectors_9_6_tool_… ok` lines) is proven by this PR's CI run; the executor did not wait for it.

### Regenerating `expected.input`

`hyalos-os/connect/tests/fixtures/osv/expected.input` frames the triage task's `contract`, `sdk.py` and `script.py` as its whole files. It must be regenerated whenever one of those three files, Slice 4's list or a recorded reply changes:

```bash
HYALOS_REGENERATE_FIXTURES=1 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --features test-switches --test osv connectors_9_4
```

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Files: create `tests/osv.rs`, modify `src/lib.rs` (and a new module), `tests/release.rs`, `inputs_tests.rs` | Also `tests/responder/mod.rs`: a new `Answer::Routes`, which answers by request-line prefix and gives `404` otherwise | The connector makes several requests of two kinds, so one fixed answer cannot serve a run | n |
| Suggested path: unit tests for the connector | Every tool test is in `tests/osv.rs`, against the built binary, or against the public `osv` and `publish` functions where a binary run cannot show it (the 500 ms timeout of S-06.6, and `publish`'s refusal of an `<out>` that appears after the check) | The binary is the contract; `src/osv_tests.rs` would have duplicated it | n |
| A8 "when its distinct ids pass 200, the connector fails" (A8) and "the pairs would pass 200" (9.7) as two checks | One check, on the pairs | Distinct ids are never more than pairs, so the pair check also refuses more than 200 distinct ids before any `GET`; 9.2's 201-id case shows it | n |

## Decisions

- The batch reply's shape is exact: `{"results": [...]}`, one result per entry, each `{}` or `{"vulns": [...]}`, each advisory `{"id": …}` with an optional string `modified` (Slice 4's Decision). Any other key, a `next_page_token` among them, is a failure. An id listed twice for one entry is a failure, not merged.
- An advisory's reply may hold any keys (it is the full advisory), but not `next_page_token`. Its `id` must equal the requested one; its `summary`, when present, must be a string; its `database_specific.severity` is used only when it is a string, otherwise `-` (design §2.10).
- Besides A7's form, `.` and `..` are refused as ids, since a URL path would resolve them; refusing more than the form is fail-closed.
- `GET`s are made in the list's order, then by id, each distinct id once, so the requests too are a function of the reply.
- The tool prints nothing, on success as on failure; the exit code is its whole answer (0 written, 2 nothing to triage, 1 failure).
- `<out>` and `<out>.pending` are checked before any request, so a run that could never publish sends nothing; `publish` still relies on `create_new` and `hard_link`, so a file that appears after the check is never replaced.
- If removing `<out>.pending` fails after the link, `publish` removes the `<out>` it just linked and fails, so a failure never leaves a file.
- `lib.rs`'s `post` now shares one `exchange` with the new `get`; its behaviour for the effect tools is unchanged (their tests pass unchanged).
- `hyalos-connect` keeps its own `MAX_RECORDS` and `RECORD_MAX` (4,096 and `0x100_0000`), with comments naming the monitor's, since it does not depend on `task-kernel`.

## Discoveries

- `expected.input` depends on the triage files; any change to `tasks/triage/contract`, `sdk.py` or `script.py` fails `connectors_9_4_tool_…` until it is regenerated (command above). Slice 10 may want an advisories-task copy instead.
- On the recorded replies the connector writes 20 records, 6,186 bytes in all; the largest data record is under 200 bytes. Slice 10's `measure-accepts.sh` will measure the real fetch.
- The responder's `Answer::Routes` is available to later slices that serve more than one request.
