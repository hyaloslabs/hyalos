# Slice 10 — The dependency-advisory triage task

| | |
|---|---|
| **Status** | done |
| **Issue** | #569 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-04 |

## Preflight

Checked on the branch's base, `ecf93ca`. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 11141 / 12000 lines`.

| Citation | Holds |
|---|---|
| `Contract::accepts` (`hyalos-os/audit/src/contract.rs:162-173`) | holds (doc comment from `:159`, the function at `:162`) |
| `QUESTION_CEILING` (`contract.rs:15`), 200 | holds |
| `MAX_ACCEPTED_RECORDS` (`contract.rs:28`) 4,092, `MAX_DATA_BYTES` (`:29`) 16,777,216, `MAX_PROMPT` (`:30`) 512 | hold |
| The prompt's characters (`contract.rs:266-268`, `Cursor::schema`) and the `DEFAULT_INSTRUCTION` refusal (`:269`) | hold (`:266-271`); `DEFAULT_INSTRUCTION` itself is at `:19` |
| The triage `measure-accepts.sh` header (`:1-30`) and invocation (`:43-48`) | hold |
| `capsules_make_accepts_search` (`contract_evidence_tests.rs:104`), its `execute_as` (`:130-140`), `outcome` (`:81-90`), `generated` (`:53`) | hold (`execute_as` at `:134-140`) |
| `MAX_RECORDS` (`hyalos-os/monitor/src/inputs.rs:19`), at least 204 | holds, 4,096 |
| The `run` command (`hyalos-os/monitor/src/main.rs:751-777`) | holds at `:764-790`, the same code (Slices 7 and 8 added lines above it) |
| `public_key` (`hyalos-os/monitor/src/ledger.rs:71`) | holds (`fn` at `:70`, the `openssl pkey … -pubout` at `:71`) |
| Slice 4's `hyalos-os/connect/tests/fixtures/osv/packages` (4.5) | holds, unchanged: `npm lodash 4.17.20`, `npm minimist 1.2.5`, `PyPI jinja2 2.11.2`, `crates.io time 0.1.43` |
| `one_process.sh` as Slice 7 left it (`hyalos-os/attest/probes/one_process.sh:1-270`) | holds |
| Slice 8's `run_live_with`, `Bound`, `chat_bound`, `locked` and `output_retrying`; Slice 9's `hyalos-source-osv` | hold |

No stop condition triggered: no contract drifted, the fetch exited 0 with 17 pairs, the guest finished within its limits, and the triage SDK is unchanged (`git diff origin/main -- hyalos-os/tasks/triage`: no output).

## Acceptance

### What ran locally, and what did not

This host crashes when a test boots a KVM machine, and `/dev/kvm` opens here, so a KVM test would run rather than skip. Before the `task-kernel` run, the tests `connectors_ -- --skip _kvm` selects were listed and every new body and helper was read. Every new test runs the guest in process (`Backend::Process`, `execute_as` or Slice 8's `run_live_with`), or runs `generate.py` under `python3`. No new test names `kvm_backend`, `machine_gate`, the runner or Firecracker.

Ran locally:

- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features $fm connectors_ -- --skip _kvm --skip connectors_8_2_monitor --nocapture`: unit tests 54 passed, 2 ignored (`connectors_10_4_monitor_make_accepts_run`, `connectors_make_golden_chat`); `audit_cli` 1; `generate` 9; `release_switches` 1. 0 failed in each. No line starts `skipped:`.
- `measure-accepts.sh` on `fetched.input` (three times, see below) and on the 201-record input. Each runs only the ignored `connectors_10_4_monitor_make_accepts_run`, `--exact`, on the process backend.
- `advisories.sh`'s usage, refusal and `--print-task` forms (10.3), with `XDG_STATE_HOME` set to a scratch directory so its private build stayed outside the home; that directory was removed afterwards.
- The real OSV fetch with `hyalos-source-osv`, twice (below). It needs no credential; no other real host was reached.

Not run locally:

- **The stub `live` run of 10.8.** Its code path was read before running it, as this host's rules require. With `HYALOS_KERNEL` unset the backend is the process backend and no bindings, runner check or `/dev/kvm` are reached; but a stub run still opens the operator's chain, `Ledger::open("ledger", $HOME)` in the current directory, and `declared_run_as` appends its intent and result links through `Ledger::append`, which posts each to the real public Rekor log (`hyalos-os/monitor/src/ledger.rs`, `REKOR`), then `Ledger::timestamp` asks the OpenTimestamps calendar (`ledger.rs`, `CALENDAR`). Those are real hosts other than OSV, and a Rekor entry is public and permanent, so the executor did not run it. It is left to the developer: the exact command and what it does are under Deviations. The in-process equivalent of its run, the same guest on the same `fetched.input` under the stand-in model, is 10.4's measuring run and 10.5's oracle, both of which end `result ok 17 effects 1`.
- `connectors_8_2_monitor_…` (skipped, as in Slice 8: its run reaches `runner::check`), every `_kvm` test, every other `task-kernel` test and the whole workspace: this PR's CI `hyalos-os` job.

`unit` below is `hyalos-os/monitor/src/contract_evidence_tests.rs`; `live` is the `golden_v5` module of `hyalos-os/monitor/src/live_tests.rs`, whose runs are in process with the stand-in provider, the real notary and a stand-in chain on `127.0.0.1`, and kind `1` prepared by `bindings::prepare` with Slice 8's stand-in `hyalos-effect-discord`; `generate` is `hyalos-os/monitor/tests/generate.rs`.

| ID | How it was shown |
|---|---|
| S-09.1, S-09.1.e1 | unit `connectors_s_09_1_e1_monitor_the_advisories_contract_grants_the_chat_kind_only`: the committed contract, with no trailing newline, parses; `may_touch` is `[1]`; one schema, `priority` (id 0), a `choice` of `patch-now`, `patch-this-week`, `track`; `code` 2, `returns` 4,096; the script asks `priority` once per record and posts once. `accepts` per design §2.14: 10.4 and 10.5 |
| S-09.2 | generate `connectors_s_09_2_monitor_check_passes_the_committed_advisories_sdk`: `--check` passes, and the committed SDK is the generator's output for the contract. Verify's two `--check` runs: exit 0 for both |
| S-09.3, S-09.3.e1 | live `connectors_s_09_3_e1_monitor_three_records_three_questions_one_summary_posted`: `fetched.input`'s whole files and its first three data records, the stand-in answering `patch-now`. Three answers, each question's digest the SHA-256 of `<id> <severity>`; the tool started once, its standard input exactly `patch-now: 3\npatch-this-week: 0\ntrack: 0\npatch-now ids:\n` and the three ids; one effect of kind `1` with that body and `discord:1234`; result `ok 3`; the written record equals the run. Unit `connectors_s_09_3_e1_monitor_the_summary_counts_pairs_and_lists_each_patch_now_id_once`: five hand records, answers forced `0, 0, 1, 2, 0`, one id matching two entries: `patch-now: 3`, `patch-this-week: 1`, `track: 1`, then `patch-now ids:` and the two distinct ids, the shared one once |
| S-09.4, S-09.4.e1 | unit `connectors_s_09_4_e1_monitor_one_record_past_accepts_is_input_limit`: `fetched.input` plus its smallest data record again (18 records, each within `record_bytes`) is `InputLimit`; the input as fetched is not. Live `connectors_s_09_4_e1_monitor_a_live_run_past_accepts_is_input_limit_and_posts_nothing`: the same through the live path (`declared_run_as`), with kind `1` prepared: `InputLimit`, no record written, the tool never started |
| S-05.2, S-05.2.e1 (second job) | generate `connectors_s_05_2_e1_monitor_the_advisories_sdk_posts_kind_1_and_checks`: the committed SDK's `task.chat.post(b'summary')` makes exactly one call, `effect(1, b"summary")`; `--check` passes |
| 10.1 | generate `connectors_10_1_monitor_the_advisories_sdk_holds_priority_and_post_only`: the public names are `ask.priority`, `chat.post`, `finish`, `read_inputs` and `task`; raw `0, 1, 2` give `patch-now`, `patch-this-week`, `track`; no `_Notify` group |
| 10.2 | unit `connectors_10_2_monitor_a_long_summary_is_cut_at_a_line_and_ends_truncated`: under the measuring contract, 200 distinct `patch-now` ids give a summary of at most 1,800 characters that ends `...truncated\n`, whose kept part ends at a line boundary and is the full summary's first lines, and to which one more id would not have fitted; three ids are sent whole with no truncation line |
| 10.3 | Verify, as run: `--print-task fetched.input` equals `task-kernel task`'s first line (diff: no output); `--print-task` alone: the usage line, `exit 2`; `--print-task <missing>`: `refused: cannot read the inputs file`, `exit 2`, with no build (the refusal comes before any `mkdir` or `cargo`). Also no arguments and two arguments: the usage line, `exit 2`; `advisories.sh /nonexistent/x s k`: the refusal, `exit 2` |
| 10.4 | `measure-accepts.sh fetched.input`: `outcome result ok 17 effects 1`, `records 17`, `record_bytes 142`, `bytes 1822`, exit 0; the diff with the contract's `accepts`: no output. The 201-record input: `framed: 204 records`, then `outcome refused InputLimit`, `records 201`, `record_bytes 42`, `bytes 8334`, exit 1. Verify's `count` checks on the script (the invocation and the full test path): exit 0. `connectors_10_4_monitor_make_accepts_run` is listed once among the ignored tests |
| 10.5 | unit `connectors_s_09_1_monitor_oracle_fetched_input_is_inside_accepts_and_one_more_is_not`: `fetched.input`'s first three records are the committed contract, SDK and script; `Contract::accepts` holds, and the run ends `result ok 17 effects 1`; with one data record more it is `InputLimit`, with the guest and with bytes that are no module at all, so the refusal comes before the guest loads; `questions` equals `accepts.records` (17); `accepts.records` is from 1 to `QUESTION_CEILING` |
| 10.6 | unit `connectors_10_6_monitor_the_priority_prompt_fits_and_names_each_choice`: the prompt is at most 512 bytes (266), not `DEFAULT_INSTRUCTION`, holds no `:` or `;`, names each choice's meaning once, and never names the summary. Verify's `wc -c` check: 278, at most 524. The prompt is below |
| 10.7 | `cmp`: no output; unit `connectors_10_7_monitor_the_packages_are_slice_4s_list` holds it in CI too |
| 10.8 | `advisories.sh`'s non-network forms: 10.3 above. The stub `live` run: **not run by the executor**, see above and Deviations |

### The `priority` prompt (10.6)

Written before the measuring run, unchanged since:

```text
Each question is an advisory id, then its severity. Use only the severity. patch-now means the severity is high or critical. patch-this-week means the severity is moderate. track means any other severity, a dash for none included. Compare the severity ignoring case.
```

Each question's text is `<id> <severity>`: the record's first and fifth fields, joined by one space.

### The fetch and `accepts`

1. The first versions of the files, with a provisional `accepts` of `{"records":200,"record_bytes":4096,"bytes":819200}` and `questions` 200.
2. Fetch 1, 2026-12-04 05:26:16 UTC: `hyalos-os/target/release/hyalos-source-osv hyalos-os/tasks/advisories/packages hyalos-os/tasks/advisories/fetched.input hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py hyalos-os/tasks/advisories/script.py`, a release build without `test-switches`, with no `HYALOS_` variable set: exit 0. 20 records: the three whole files and 17 data records, 17 distinct ids. `measure-accepts.sh`: `outcome result ok 17 effects 1`, `records 17`, `record_bytes 142`, `bytes 1822`.
3. In one edit, `accepts` became `{"records":17,"record_bytes":142,"bytes":1822}` and `questions` 17; the SDK was regenerated and `--check` passed.
4. Fetch 2, 2026-12-04 05:26:45 UTC, the same command on the final files: exit 0, 17 data records, 17 distinct ids. `measure-accepts.sh`: the same four lines, exit 0, and the diff with `accepts`: no output. This is the committed `fetched.input` (SHA-256 `7d16f84974575d523d7fc37eca438093b483fc19575cd74cfcb3d508c7462a99`).

The 17 pairs are four lodash, one minimist, ten jinja2 and two time advisories; by severity, 2 `HIGH`, 1 `CRITICAL`, 8 `MODERATE` and 6 `-`. The task identity of the advisories guest on it is `78d440b0072becf4bab1c968e478dc6e606aca6539450e5e31a78326ea27267e`.

### Verify, as run by the executor

The plan's local block, with the stub `live` run left out (see above) and `--skip connectors_8_2_monitor` added to the `task-kernel` run, as Slice 8 did:

```text
fmt: no output; clippy with $f and without: no warning
s_09_1_e1 1  s_09_1_monitor_oracle 1  s_09_2 1  s_09_3_e1 2  s_09_4_e1 2  s_05_2_e1 1  10_1 1  10_2 1  10_6 1
connectors_10_4_monitor_make_accepts_run listed once as ignored: exit 0
measure-accepts.sh invocation and test path counts: exit 0
cmp packages: no output
connectors_ (task-kernel): 54 passed (2 ignored), 1, 9, 1 passed; 0 failed
skipped: lines: none
generate.py --check: advisories exit 0, triage exit 0
measure-accepts.sh fetched.input: outcome result ok 17 effects 1 / records 17 / record_bytes 142 / bytes 1822, exit 0
diff with accepts: no output
negative: framed: 204 records; outcome refused InputLimit; exit 1; count 1
--print-task diff: no output; usage: exit 2; missing input: refused: cannot read the inputs file, exit 2
openssl pkey, realpath (both scripts): exit 0
prompt wc -c: 278 (at most 524)
hyalOS: 11141 / 12000 lines (92.8%)
```

0 lines added (B 11141, n 11141): the slice adds only test code and scripts, which `cargo xtask lines` does not count. At the root, these pass:

- `cargo fmt --all --check`;
- `cargo xtask layout` (`21 workspace crates`);
- `cargo xtask docs` (`194 references in 3 pages`);
- `cargo xtask hyalos-unsafe` (`unsafe only in the 11 listed files`);
- `cargo xtask review-scope` (`51 rows agree with 3 lockfiles`);
- `cargo xtask review-package` (`7 sections, … 31 code references`).

The CI part of Verify (the `hyalos-os` job's conclusion) is proven by this PR's CI run; the executor did not wait for it.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| 10.8 and Verify: the executor makes a stub `live` run of the advisories guest on `fetched.input` (`env -u HYALOS_KERNEL HOME="$st" hyalos-os/target/release/task-kernel live spikes/438/guests/micropython.wasm hyalos-os/tasks/advisories/fetched.input "$st/stub.record" stub 0`) and records its output | Not run; left to the developer | "A stub run reads no bindings and performs no real effect" holds, but it still writes the operator's chain: it makes a ledger key under the given `HOME`, a `ledger/` directory in the current directory, posts an intent and a result link to the real Rekor log and asks the OpenTimestamps calendar (`ledger.rs`, `Ledger::append`, `Ledger::timestamp`). The executor may reach no real host but OSV, and a Rekor entry is public and permanent. The developer can run it from a scratch directory, not the repository root, so its `ledger/` lands there: `cd "$(mktemp -d)" && env -u HYALOS_KERNEL HOME="$(mktemp -d)" <repo>/hyalos-os/target/release/task-kernel live <repo>/spikes/438/guests/micropython.wasm <repo>/hyalos-os/tasks/advisories/fetched.input stub.record stub 0; echo "exit $?"`, expecting `committed: link 1 in the public log, …`, `ok: 20 inputs, 17 inferences by stub, fuel …` and `sent: ` with an empty receipt, since a stub run records the effect without performing it | n |
| `advisories.sh` "follows `one_process.sh` … It differs in seven ways" | It also makes no timing call and no type probe (`one_process.sh` Steps 5 to 7), so its notary is started once | Each probe opens a notary session under the authorisation and spends one of its tickets (`notary.rs`, `spend`; capsules Slice 10's run spent five tickets for four probes and `live`). Slice 11's Verify authorises the advisories task with `--attempts 1`, so with the probes its `live` would be refused `spent`. The script's forms, refusals and outputs are those 10.3 and the Contracts give | n |
| `advisories.sh --print-task` builds as `one_process.sh` does | It builds only the monitor before printing the identity; the attest tool and the connector tools are built only for a real run | `--print-task` needs only `task-kernel task`, and three release builds into a fresh target directory are slow | n |
| Files: modify `contract_evidence_tests.rs`, `live_tests.rs`, `generate.rs` | As listed; the stand-in Discord runs sit in `live_tests.rs`'s `golden_v5` module, which holds Slice 8's `GoldenWorld` and `chat_bound` | They need its world | n |
| Verify: `connectors_ -- --skip _kvm --nocapture` | Run with `--skip connectors_8_2_monitor` as well | As in Slice 8: that test's run reaches `runner::check`, which starts the machine runner, and this host's rule forbids it. CI runs it | n |
| Line citations: the `run` command at `main.rs:751-777` | `:764-790` | Slices 7 and 8 added lines above it | n |

## Decisions

- **The summary's form.** Each line ends with `\n`, the `...truncated` line included, as the triage digest's lines do. The three counts are always present, `patch-now ids:` is always present, even with no `patch-now` id. Lengths are counted in characters (MicroPython `len` on `str`); every id is ASCII under A7, so characters and bytes agree.
- **Truncation.** As the triage script cuts its digest: an id line is kept while it and the truncation line fit within 1,800, or, for the last id, while it alone fits. So a kept summary never passes 1,800 characters.
- **A record that is not six tab-separated fields** is counted `track` without a question. The connector never writes one; the rule only keeps every record counted.
- **The question** is `<id> <severity>`, one space between; the prompt says so.
- **The measuring test** prints a fifth line, `within hyalos.profile/2 yes|no`: yes when the run ended, recorded `hyalos.profile/2`, `CURRENT` is `PROFILE_2`, its fuel is at most the profile's 200,000,000, and the profile's memory is 4 MiB. `measure-accepts.sh` requires it but prints only the four lines 10.4 names. The test asserts nothing; the script is the oracle, as for the triage search.
- **`measure-accepts.sh`** prints its `cargo` command to standard error, so standard output is exactly the four lines and Verify's `tail -n 3` diff reads the three values.
- **10.5's "before the guest loads"** is shown by running the over-limit input with bytes that are not a module: the refusal is still `InputLimit`, never a load error.
- **10.2** runs under the measuring contract, since the committed `accepts` (17 records) cannot reach 1,800 characters.
- **`advisories.sh`** checks the bindings file only for a line starting `1 `; the monitor parses and checks the whole file. It prints `output: <out>` once, as its first line after the stand-in check, so Slice 11's `sed -n 's/^output: //p'` reads one directory.
- **`packages`** is committed mode 0644 (the fixture is 0600 on disk; git keeps no mode but the executable bit).

## Discoveries

- **The real fetch equals Slice 4's recorded replies.** `fetched.input`'s 17 data records are byte for byte those of `hyalos-os/connect/tests/fixtures/osv/expected.input`, which Slice 9 made from the recorded replies. OSV has not changed these advisories since Slice 4's probe.
- **A stub `live` run is not offline.** It writes a public Rekor entry and asks for a Bitcoin timestamp even though it reads no bindings and performs no effect. The committed tests reach it only in forms refused before the ledger (`connectors_s_02_6_…`, `connectors_7_7_…`). A plan that asks an executor for a stub run should say so, or give it a stand-in log.
- **For Slice 11.** The task identity to authorise is `78d440b0072becf4bab1c968e478dc6e606aca6539450e5e31a78326ea27267e` (guest `3adb359d…`), as long as no advisories file and no guest change. Whatever the model answers, the summary on this input is at most four header lines and 17 ids, about 400 characters, far under the 1,800 limit, so the live message is never truncated. `advisories.sh --print-task` makes a directory and a release build under `$XDG_STATE_HOME/hyalos-measure/` (about 25 s on a warm host); it prints the identity alone on standard output.
- The guest's run on all 17 records takes well under a second in process; `measure-accepts.sh` is quick once `task-kernel`'s test binary is built.
