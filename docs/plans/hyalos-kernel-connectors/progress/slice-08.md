# Slice 8 — Kind `1` posts through the handoff, and a chat record replays and verifies

| | |
|---|---|
| **Status** | done |
| **Issue** | #567 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-03 |

## Preflight

Checked on the branch's base, `44c707d`. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 10924 / 12000 lines`.

| Citation | Holds |
|---|---|
| replay's `sent` (`hyalos-os/audit/src/replay.rs:72-82`) | holds at `:71-81`, the same code |
| `Host::effect` (`replay.rs:248-259`) | holds |
| `capsules_make_golden_v5` (`live_tests.rs:1466`), its key-set condition `:1466-1470` | holds, moved by Slice 7's tests to `:2359`; the condition `let first = !golden("provider-root.der").exists()` is at `:2362`. Same code |
| `golden_cases`, `poster` (`live_tests.rs:1369-1380`), `run_live` (`:1383`) | hold, moved to `:2343`, `:2255` and `:2276`. `poster` now builds an `EffectTool` (Slice 7) |
| `live_command` (`live_tests.rs:938`) | holds |
| `kvm_backend` (`profile_tests.rs:93`) | holds |
| `v5_golden` (`verify/tests/cli.rs:218`), `V5_GOLDEN` (`:203-206`), the loop in `s_03_1_every_committed_record_gives_its_golden_report` (`:188-192`) | hold, moved to `:224`, `:206-209` and `:193-197` |
| `witnessed` (`audit/src/answers.rs:206-207`), `Contract::accepts` (`contract.rs:162-173`) | hold (`witnessed` from `:198`; `accepts` at `:162`) |
| Slice 7's refusal `effect kind 1 is not yet wired to its tool` (`main.rs`), `Live::effect` checking kind `0` only | holds (`main.rs:846`, `live.rs:419-422`) |
| `hyalos-os/tasks/triage/contract`'s form | holds |

## Acceptance

### What ran locally, and what did not

This host crashes when a test boots a KVM machine, and `/dev/kvm` opens here, so a KVM test would run rather than skip. Before each run, the tests the filter selects were listed (`-- --list` with the same filter and skips) and every new body and helper was read. Each run of the chat task is in process on `Backend::Process` (`execute_as` → `hyalos_audit::in_process`), with the built `attest`, `notary` and `standin` on `127.0.0.1`, and a chain signed with the golden key set by `openssl`. No test reaches a real host.

Ran locally:

- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features $fm connectors_ -- --skip _kvm --skip connectors_8_2_monitor --nocapture`:
  - unit tests: 43 passed, 1 ignored (the chat generator);
  - `audit_cli`: 1 passed;
  - `generate`: 6 passed;
  - `release_switches`: 1 passed.

  0 failed in each.
- The ignored generator, once: `… -p task-kernel --features $fm --bin task-kernel -- --exact live_tests::golden_v5::connectors_make_golden_chat --ignored --nocapture`: 1 passed. It wrote only `chat.record`, `.salt`, `.attest/000.presentation`, `.report` and `chat-replies/` (four files).
- `… -p hyalos-verify --features hyalos-audit/test-trust connectors_`: `cli` 6 passed; and `--test cli`: 32 passed. 0 failed.
- The whole of `hyalos-verify` with `hyalos-audit/test-trust`: `alone` 8, `cli` 32, `corpus` 8, `differential` 2, `real` 11 and `release` 4 passed, 0 failed (after `forging-notary` was built, see Discoveries).
- `hyalos-audit` with `test-trust`: lib 2, `ci_default_build` 1 passed. Its default build: `no_stand_in` 1, `no_stand_in_v5` 2, `no_spike_profile` 1 passed.
- No test printed a `skipped:` line.

Not run locally, left to this PR's CI `hyalos-os` job:

- `connectors_8_2_monitor_a_run_granting_kind_1_with_a_usable_binding_passes_preflight`, skipped by `--skip connectors_8_2_monitor`. Its run passes preflight and so reaches `runner::check`, which starts the machine runner, and the runner opens `/dev/kvm` before it checks its confinement. It boots no machine, but the executor's rule for this host forbids starting the runner. It compiles, and clippy passes on it.
- `connectors_s_01_9_e1_monitor_no_child_opens_the_credential_descriptor_kvm` and `connectors_s_05_4_e1_an_ungranted_chat_kind_is_unknown_effect_kvm`, skipped by `--skip _kvm`.
- The other tests of `monitor/tests/generate.rs` that the `connectors_` filter does not select: running that target without a filter was not permitted on this host.
- No other `task-kernel` test, and no workspace test run.

`live` is the Slice 8 section of `src/live_tests.rs`. `golden` is its module `golden_v5`, whose chat runs each start a world of their own (a stand-in provider answering `true`, the real notary under the golden notary key, and a chain under the golden operator and log keys), with kind `1` prepared by `bindings::prepare` from a temporary home and a tool directory holding a stand-in `hyalos-effect-discord`. `verify` is `hyalos-os/verify/tests/cli.rs`.

| ID | How it was shown |
|---|---|
| S-02.1, S-02.1.e1 | golden `connectors_s_02_1_e1_monitor_the_chat_body_goes_to_the_bound_webhook`: the one tool start gets webhook A whole on descriptor 3 and no argument, and the record keeps `discord:1234` |
| S-02.4, S-02.4.e1 | golden `connectors_s_02_4_e1_monitor_two_bindings_two_webhooks_one_task`: run 1 bound to A, run 2 to B, in one world; each tool start gets its own run's webhook; both records name the same task and the same inputs |
| S-04.1 (monitor) | golden `connectors_s_04_1_monitor_the_record_holds_kind_1_the_body_and_the_receipt`: the tool's standard input is exactly the body; the written record holds one effect of kind `1`, the body and `discord:1234`, and its one answer, `true` |
| S-04.4 (monitor) | golden `connectors_s_04_4_monitor_a_failing_or_silent_tool_is_effect_failed_and_started_once`: `exit 1`, a receipt then `exit 1`, and a silent `exit 0` each end the run `EffectFailed`, write no record, and start the tool once |
| S-04.5 (monitor) | golden `connectors_s_04_5_monitor_no_part_of_the_webhook_is_in_anything_the_run_writes`: after a posting run and a run whose tool echoed the webhook back (and so failed), no file under the world's chain directory (records, salt, presentations, links), the receipt or the result holds the URL or any of three parts of it. The built monitor's output for a kind `1` run holds none of it either (8.2; Slice 7's `connectors_s_01_8_e1_monitor_kind_1s_credential_open_to_others_is_refused`) |
| S-04.6, S-04.6.e1 | live `connectors_s_04_6_e1_monitor_a_chat_record_replayed_with_a_changed_body_diverges`: the committed `chat.record` replays identically on the process backend, and with its effect's body changed in one hex digit, `replay` gives `ReplayDiverged` |
| S-05.5 | verify `connectors_s_05_5_verify_a_chat_record_passes_and_the_verifier_names_no_kind`: the test-trust verifier passes `chat.record` (`audit passed`, `all 1 answers were attested`), and no file of `verify/src` names `NOTIFY`, `CHAT`, `may_touch` or `EffectRecord`. Verify's grep: no output |
| S-07.1 (stand-in chat), S-07.1.e1 at golden level | verify `connectors_s_07_1_e1_verify_the_chat_report_holds_the_source_limit_once`: the report is the committed one, holds the line once, last, after the runtime limit. `s_03_1_every_committed_record_gives_its_golden_report` and `connectors_s_07_1_e2_every_golden_v5_report_ends_with_the_source_limit_once` now take the chat row too |
| 8.1 | live `connectors_8_1_monitor_only_discord_and_1_to_20_digits_is_a_chat_receipt` (`discord:1234`, `discord:1` and 20 digits accepted; 15 other answers, 21 digits among them, and a right-form receipt from a failing tool, each `EffectFailed` with no record); it checks the literal in kind `1`'s `EFFECTS.md` row. Verify's `grep -cF`: 1 |
| 8.2 | live `connectors_8_2_monitor_a_run_granting_kind_1_with_a_usable_binding_passes_preflight`: the built monitor beside a stand-in tool, `HYALOS_KERNEL` a readable stand-in, the ledger path taken by a file; its refusal is the runner check's (or the ledger's), none of the preflight's, no tool starts, nothing is written and no output holds the webhook. CI only (see above). Slice 7's `connectors_7_8_monitor_…` is removed. Verify's grep for the old message in `monitor/src`: no output |
| 8.3 | `generate.rs` `connectors_8_3_monitor_the_chat_task_is_its_contract_generated_sdk_and_script`: exactly three files; the contract is the canonical bytes, with no trailing newline, granting `[1]`; `--check` passes the SDK, which is the generator's output; the script holds `task.ask.ready(`, `task.chat.post(` and `task.finish(` once each, in that order; the guest file exists. Verify's `--check` and both counts: exit 0 |

### Verify, as run by the executor

The plan's local block, run as a script, with `--skip connectors_8_2_monitor` added to the `task-kernel` run:

```text
fmt: no output; clippy with $f and without: no warning
s_02_1_e1 1  s_02_4_e1 1  s_04_1 1  s_04_4 1  s_04_5 1  s_04_6_e1 1  8_1 1  8_2 1  8_3 1   (all `_monitor`)
s_05_5_verify 1  s_07_1_e1_verify 1
kvmgate: no output
generate.py --check: exit 0; task.chat.post and task.ask.ready counts: exit 0
connectors_ (task-kernel): 43, 1, 6, 1 passed; 0 failed
connectors_ (hyalos-verify): 6 passed; --test cli: 32 passed; 0 failed
skipped: lines: none
EFFECTS.md literal: exit 0
'not yet wired' grep: no output; verify/src kind grep: no output
git diff of triage.*, digest.* and replies against the merge base: no output
hyalOS: 10924 / 12000 lines (91.0%)
```

0 lines added (B 10924, n 10924: four in `live.rs`, three removed from `main.rs`, by `cargo xtask lines`' count), against a stop at B + 15. At the root, these pass:

- `cargo fmt --all --check`;
- `cargo xtask layout` (`21 workspace crates`);
- `cargo xtask docs` (`194 references in 3 pages`);
- `cargo xtask hyalos-unsafe` (`unsafe only in the 11 listed files`);
- `cargo xtask review-scope` (`51 rows agree with 3 lockfiles`);
- `cargo xtask review-package` (`7 sections, … 31 code references`).

The CI part of Verify is proven by this PR's CI run: the `hyalos-os` job, with 8.2's test and both `_kvm` tests. The executor did not wait for it.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify: `cargo test … -p task-kernel --features $fm connectors_ -- --skip _kvm --nocapture` runs on the workstation | Run with `--skip connectors_8_2_monitor` as well; 8.2's test is left to CI | Passing preflight takes the run to `runner::check`, which starts the machine runner, and the runner opens `/dev/kvm`. This host's rule forbids starting the runner | n |
| Line citations in the Contracts and Pattern sections (`live_tests.rs:1466`, `:1369-1380`, `:1383`; `cli.rs:218`, `:203-206`, `:188-192`) | The same code at `:2359`, `:2255`, `:2276`; `cli.rs:224`, `:206-209`, `:193-197` | Slice 7 added tests above them | n |

## Decisions

- `GoldenWorld::run_live` now calls a new `run_live_with(guest, inputs, record, effect)`, passing the golden `poster()` as before when the contract grants a kind. The chat runs pass the `EffectTool` that `bindings::prepare` gives from a `Bound` home and tool directory, so kind `1` goes through the real preflight and `Live::effect`. The triage and digest records' path is unchanged.
- `GoldenWorld::authorise` authorises a task once per world. A second `notary authorize` of the same task needs `--again`, and S-02.4.e1 runs one task twice in one world. No existing test authorised a task twice.
- The chat world's stand-in provider takes a second `--answer true` after the world's `--answer "bug"`; `standin` keeps the last. The task's one `bool` is answered `true`, and the body is `weekly summary: ready\n`.
- The chat generator is `connectors_make_golden_chat`, ignored. It asserts the eight golden key files exist and makes none, and checks `notary.pub` against the world's notary. Its stand-in tool notes what it got and prints `discord:1234`.
- 8.2's test takes the ledger path with a file, so a runner whose check passed (a build without `test-switches`, on a host with KVM and Landlock) still stops before any link or public-log call. Its refusal is asserted to be the runner check's or the ledger's, and none of the preflight's seven messages.
- S-04.6.e1 replays the committed chat record in process (`replay(&Backend::Process, …)`) and changes the recorded body's last hex digit. That gives the same comparison as a replay that sends a different body.
- S-04.5's "the run's output" in process is everything the run writes and returns. The built monitor's printed output for kind `1` is covered by 8.2 and Slice 7's S-01.8.e1 test.
- `EFFECTS.md`: the third paragraph now says the monitor starts the granted kind's tool once, with the credential on descriptor 3, the body on standard input and an empty environment, and records the receipt only when it has its kind's form. Kind `1`'s receipt cell gains the monitor's check.
- `monitor/tests/audit_cli.rs` `connectors_s_07_1_e2_the_monitors_audit_gives_every_golden_v5_report` keeps its two rows. The slice's Files do not name it, and the verifier's tests cover the chat report.

## Discoveries

- `hyalos-verify`'s `corpus` test needs `target/release/forging-notary` (`cargo build --release -p attest --features forge-ticket --bin forging-notary`), and the golden runs need `attest --bins` and a test-trust `hyalos-verify` built first. CI builds them; a local run fails without them.
- A chat run in a `GoldenWorld` takes about a second, so Slice 10's stand-in advisory runs can use `run_live_with` with a `Bound` the same way.
- The golden chat record's report names one answer: `proven: all 1 answers were attested …`.
