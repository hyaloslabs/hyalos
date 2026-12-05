# Slice 9 — Fetch the inputs and show the run

| | |
|---|---|
| **Status** | done |
| **Issue** | #596 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `de56287`.

| Citation | Holds? |
|---|---|
| `core/hyalos/src/os_cmd.rs`: `run_with` dispatches `os sign`, `revoke`, `ledger` and `run`; `ledger` reports a `Refused` as `code: about` | Holds |
| `core/hyalos/src/os_launch.rs`: `helper(bin, args, stdin, wait)` with the environment `PATH` alone, `os.helper_timeout` at `wait`, `os.helper_failed` for a spawn failure (Slice 8) | Holds |
| `core/hyalos/src/run_cmd/os.rs`: `Facts::parse` (C10), `prepare` running `task-kernel task` through `helper` with `HELPER_LIMIT` | Holds |
| `core/hyalos/src/os_settings.rs`: `OsSettings::load`, `binary` (C6's owner and mode rule, `os.binary_missing`, `os.install_unsafe`), `refused` | Holds |
| `core/engine/src/state.rs`: `tasks()`, `jobs()`, `holds()`, `links()`, `os_jobs()` (C17); `Task::status`; `Hold { task, inputs, .. }` | Holds |
| `core/engine/src/engine.rs` `rule_gate`: a hold writes `job.ended held` with the gate's reason and `hold.opened` with the program digest as its inputs (Slice 6) | Holds |
| `core/hyalos/tests/os_fixture/mod.rs` (the stub install directory, the per-test lock) and `core/hyalos/tests/os_run.rs` (`watch`, `fired`, `report`, `run_scenario`, `line`) | Holds |
| `hyalos-os/connect/src/bin/hyalos-source-osv.rs:2`: `<packages> <out> <whole-file>...`, exit 0, 1 or 2, an `<out>` that exists is refused | Holds |
| `docs/plans/hyalos-kernel-connectors/progress/slice-10.md:81`: the developer's earlier fetch | Holds |
| `hyalos-os/monitor/src/forgery_tests.rs`: a local notary in hyalOS tests | Holds |
| `context.md` §3 row `hyalos-os/RECORD.md:61-70`: "The customer's authorisation names one task identity … The notary, not the engine, enforces it" | The section is now at `RECORD.md:83-96` (Slice 1 added the program digest above it). What the notary enforces is the identifier, the newest round and the budget, not the inputs: see Deviations |

No difference touches C1, C4 or C18. The last row broke S-07.5.e2's expected result, which the developer restated on 2026-12-05 (Deviations; the pack's ADR-014).

## Acceptance

No `cargo` build, test, check, clippy or xtask command ran on the developer's host, because compiling crashes the WSL VM, and no `hyalos`, `task-kernel`, `attest` or connector binary was run. Only `cargo fmt --all` (rustfmt) ran, in the root workspace and in `hyalos-os/`. Every Verify command, and the claim that each test below compiles, passes and is not skipped, has this PR's CI run as its evidence.

The non-cargo Verify lines ran here:

- Verify 5, `git diff --exit-code "$(git merge-base HEAD origin/main)" -- core/hyalos/src/mcp`: no output, exit 0. `core/hyalos/tests/mcp.rs` and `core/types/tests/manifest.rs` are unchanged too. No event, wire, schema or state change, and no MCP tool.
- Verify rule 1's second check (a new `fn <id>_` in the diff for every ID in `$IDS`): no output once S-07.5.e2's test was added.
- Verify rule 4's no-skip grep over the added test lines: no output. No new test returns early: each needs `/bin/sh`, `/proc`, `/usr/bin/setsid` and `/usr/bin/perl` (the fixture fails without them), and 9.1 and 9.3 need inotify, which fails the test when missing.
- Verify 6, trusted core, counted by a script that applies `crates/xtask`'s rule (Rust lines under `core/*/src` before the first column-0 `#[cfg(test)]`, plus Cedar files, with no blank line and no line starting `//`), which reproduces the base's 29,449: **29,521** (72 added: `os_cmd.rs` +59, `os_launch.rs` +10, `run_cmd/os.rs` +3). That is above Verify 6's planning ceiling of 29,459 and within the 1,000-line cap of 29,594 (see Deviations). CI's `cargo xtask lines` is the binding count.

`$IDS`: S-07.4, S-07.4.e1, S-07.5, S-07.5.e1, S-07.5.e2, 9.1, 9.2, 9.3, 9.4. Not in `$IDS`: S-07.5 (run side), Slice 6's; the live halves of S-07.4.e1 and S-07.5.e1, Slice 10's developer run.

Every test is in `core/hyalos/tests/os_run.rs`. The fixture (`os_fixture/mod.rs`) gains a stub `hyalos-source-osv`, written to the install directory by `Machine::fetch_ready`: it lists its shell's descriptors before opening anything, records its `$0`, arguments, environment and pid, then hangs, exits 1, 2 or 7, kills itself, or writes `FETCHED` (which holds the canary) to its second argument and exits 0.

| ID | How it is shown |
|---|---|
| S-07.4 | `engine_s_07_4_show_side_a_task_with_no_hyalos_job_is_os_no_such_task`: with no log, `hyalos os show 1` exits 1 `os.no_such_task` and makes no log; a v1 task with no hyalOS job, and a task the log does not hold, exit 1 `os.no_such_task`; a task that is not a number exits 2 |
| S-07.4.e1 (engine level) | `engine_s_07_4_e1_show_side_os_show_names_the_task_identity_the_outcome_and_the_record`, the Dry run (`-- --nocapture` prints the output): after a run that succeeded, `hyalos os show <task>` through the binary prints exactly `task <n> Completed`, `job <n+1> Succeeded os.ok descriptor_held`, `hyalos task <TASK>`, `program <PROGRAM>`, `record 54e3a2a1…7852` (a literal, from `printf 'STUB-RECORD\n' \| sha256sum`) and `link os.ok`; after one that failed, `Failed os.monitor_failed` and no link |
| S-07.5 (fetch side) | `engine_s_07_5_fetch_side_the_fetch_writes_the_inputs_and_prints_the_identity`: the fetch prints exactly `task <TASK>` and `program <PROGRAM>`, `<out>` holds what the connector wrote, the connector started from the install directory on the package list, the output, the contract and the code file in order, and `task-kernel task` then read the guest and `<out>` |
| S-07.5.e1 (engine level) | `engine_s_07_5_e1_fetch_side_the_customers_identifier_for_the_fetched_task_lets_the_run_proceed`: fetch, then the operator signs the printed program, then `hyalos os run <guest> <out> --authorisation <id>` succeeds, reports the fetched task identity, hands the monitor `HYALOS_NOTARY_AUTHORISATION=<id>`, and its run directory's `inputs` is exactly what the fetch wrote |
| S-07.5.e2 (hyalOS level, as restated by ADR-014) | `engine_s_07_5_e2_audit_side_a_record_served_on_inputs_one_byte_different_is_refused` in `hyalos-os/monitor/src/forgery_engine_tests.rs`, a child module of `forgery_tests.rs` using its local-notary world (version 5, a real test notary, the stand-in provider and log). The notary authorises the task over the contract and `one input`; the run's input is `one inpuT`, whose task differs; the notary serves both sessions (`ask` fails the test on a refusal); the audit refuses the record with `the ticket's task is not this record's`. It runs in CI's `hyalos-os` job (Verify 3's command, `test-trust` on); it needs no KVM (the world replays with `Backend::Process`) and never skips |
| 9.1 | `engine_9_1_fetch_side_no_event_no_credential_and_exactly_c1s_environment`: with v1's store holding made-up credentials, an inotify watch for `IN_OPEN` and `IN_ACCESS` on `bindings`, both kinds' credentials, `model.key`, `transport.key`, `engine.key` and `ledger-key.pem` sees nothing; no `events.db` exists after; the connector's environment is exactly `HOME=/nonexistent` and `PATH=/usr/bin:/bin`; its standard input is `/dev/null`; and no descriptor it holds is on a file under the test machine but its shell's own open of the script |
| 9.2 | `engine_9_2_fetch_side_connector_exits_and_unreadable_facts_give_their_codes`: connector exit 1, 7 and a signal give `os.fetch_failed`, exit 2 gives `os.fetch_empty`, each before `task-kernel` starts; fact lines out of their forms and a `task-kernel task` that exits 3 give `os.facts_unreadable`; nothing is written |
| 9.3 | `engine_9_3_show_side_never_opens_the_record_and_a_held_job_prints_its_program`: an `IN_OPEN` and `IN_ACCESS` watch on the run directory and its record sees nothing while `hyalos os show` prints the record's hash, which it prints the same once the record is deleted; for a held run it prints `task <n> Held`, `job <m> Held os.program_unsigned descriptor_held` and `held program <PROGRAM>`, from the hold's inputs |
| 9.4 | `engine_9_4_fetch_side_a_connector_past_its_limit_is_killed_and_is_os_fetch_failed`: a connector that sleeps, under a 2-second limit, is refused `os.fetch_failed`, never `os.helper_timeout`, in 2 to 10 seconds; its pid is gone afterwards, and `task-kernel` never started |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify 6: `trusted core:` at or below 29,459 | Measured 29,521 (72 added, against the estimate of 50; the base was 29,449, 40 over Slice 8's ceiling) | `fetch`'s usage, settings, connector and exit mapping, and `show`'s per-job lines, link lines and hold line, did not fit in fewer lines | n: the binding rule is the 1,000-line cap (plan.md:98): 29,521 + 0 (Slice 10 adds no core line) ≤ 29,594, 73 to spare |
| S-07.5.e2: inputs one byte different from those authorised are refused by a local notary, no effect is sent, and the step ends failed (prd.md:351, :393; ADR-005, Decision; design.md §6) | The notary never sees the inputs or the task identity during a run. It refuses only an identifier that is unknown, unreadable, not this run's or not the task's newest round, or a spent budget (`RECORD.md:145-155`, `attest/src/bin/notary.rs` `spend`). It serves the session and signs a ticket naming the *authorised* task; the run goes on, its effect is sent, and only the audit refuses the record afterwards ("the ticket's task is not this record's", `audit/src/audit.rs:150`, shown by `record_s_05_7_e2_a_varied_input_under_the_original_authorisation_is_refused` in `monitor/src/forgery_tests.rs`) | The prd, ADR-005 ("refused by the notary, as today") and design.md's failure table misread what the notary checks | **y**: making the expected result true needs the notary to check a run's task at the link, a change to the link's first message (`RECORD.md:145`), the notary and `attest`. That is a hyalOS contract outside this slice, so it was a stop (README rule 6), resolved by the restatement in the next row |
| S-07.5.e2's restatement | The developer chose, on 2026-12-05, to restate S-07.5.e2 as the audit's refusal, and to plan the notary's refusal before serving as a hyalOS follow-up issue. The pack's ADR-014 records it and amends ADR-005's Status line; prd.md's S-07.5.e2 row and failure modes (a new "Audit refuses altered inputs" row, and "Notary refuses" no longer says "for other inputs"), design.md's level table, integration row and ADR list, and plan.md Slice 9's Acceptance and Verify 3 say so | The row above | n: no contract of this slice changes, and the notary and link are unchanged |
| Files: a test under `hyalos-os/attest/tests/` or `hyalos-os/monitor/src/` for S-07.5.e2 | In `hyalos-os/monitor/src/forgery_engine_tests.rs`, a module of `forgery_tests.rs` | Every refusing test in `forgery_tests.rs` itself must be in its `CORPUS` and the verifier's committed fixtures (`fixture_tests::local_4_2_generate`), which only a run with `HYALOS_REGENERATE_FIXTURES=1` can regenerate; a child module keeps that file's world (private items are visible to it) without a new fixture. The file ends `_tests.rs`, so hyalOS's line count is unchanged | n |
| C1: the connector is started "as" the helpers are | `os_launch::connector`, a sibling of `helper` sharing its wait (`waited`), adds `HOME=/nonexistent` and no standard input; `helper`'s environment stays `PATH` alone | C19's helpers and Slice 4's tests pin `PATH` alone; C1 alone adds `HOME` | n |
| C1: `os.not_set_up` | A config directory that cannot be found is reported as `os ledger` reports it (the path error, exit 1); a missing settings file is `os.not_set_up` from `OsSettings::load` | The same as `os ledger`; no new code | n |

## Decisions

- `hyalos os fetch` takes `--guest <guest>` as its last two arguments, as C1's usage writes it, and needs at least the package list, the output and the contract before it. It passes every argument before `--guest` to the connector unchanged, so `<out>` is the connector's to refuse when it exists.
- The connector is killed at its limit through the helpers' own wait. `fetch` turns that `os.helper_timeout` into `os.fetch_failed` (9.4), keeps a spawn failure as `os.helper_failed` (C1 lists it), and maps exit 2 to `os.fetch_empty` and every other non-zero exit or signal to `os.fetch_failed`.
- `task-kernel task` is read by one function, `run_cmd::os::read_facts`, under `os run` and `os fetch` alike, so both apply C10 and C18's mapping identically.
- `hyalos os show <task>` prints, in order: `task <n> <status>` (`Completed`, `Held`, `Open` or `Cancelled`), then for each job of the task `job <seq> <outcome> <reason>` with ` descriptor_held` for a job in `os_jobs`, each followed by its link as `hyalos task`, `program`, `record` and `link` lines, then `held program <digest>` for each hold of the task. A running job's outcome is `Running` and its reason `-`. A task that is not a number is a usage error (exit 2). It opens the engine only when `events.db` exists, so it never makes a log.
- Neither command is a decision or an MCP tool, so `tools_cmd::DECISIONS` and `COMMANDS` are unchanged; `main.rs`'s usage line names both.

## Discoveries

- For Slice 10, the evidence, the security page and the operations page must say that the notary does not refuse altered inputs before serving (ADR-014; refusing before serving is the hyalOS follow-up issue). What holds today: such a run is served, its effect is sent, and `hyalos-verify` (the audit) refuses its record because the ticket names another task. The operator's fetch-then-run order and the customer's check of the printed `task` are what keep the inputs the authorised ones.
- For Slice 10, the live run on `bot1`. The developer, not an agent, does each step that spends money or is a decision:
  1. Install the hyalOS binaries the engine starts into the install directory C6 names, owned by the operator or root and not group- or other-writable: `task-kernel`, `attest`, `hyalos-kernel` and now `hyalos-source-osv` too (`os fetch` refuses `os.binary_missing` without it), the connector built without `test-switches`.
  2. Write `<config>/hyalos-os/settings` (install, notary address and both public keys); move the credentials into `<config>/hyalos-os/` with mode 600 and rewrite `bindings` with their new paths (Slice 8's discovery).
  3. `hyalos os ledger init` once, and `hyalos os ledger public` for the customer's `hyalos-verify --operator-public` (setup, not decisions).
  4. Operator-only decision: `hyalos policy approve` of a policy that permits `run_program` (with `resource.name` tests if wanted).
  5. `hyalos os fetch hyalos-os/tasks/advisories/packages <a new path> hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py hyalos-os/tasks/advisories/script.py --guest <guest>`. It reaches OSV and prints `task` and `program`. The output path must not exist.
  6. The customer's decision (the developer acting as the customer, which the evidence must say): start the notary and run `notary authorize --dir <dir> --task <printed task> --attempts <n>`, giving the identifier to the operator.
  7. Operator-only decision: `hyalos os sign <printed program>` (passphrase).
  8. `hyalos os run <guest> <fetched path> --authorisation <identifier>`: spends real money, the developer's step. If it is held (program unsigned), `hyalos cancel <task>` is an operator-only decision, then sign and run again (ADR-010).
  9. `hyalos os show <task>` (the task number `os run` printed) for S-07.4.e1; `hyalos status` and `result` still do not see a hyalOS task (Slice 6). Then `hyalos-verify` with and without `events.db`, and the audit.
- `os show` opens the engine with `engine.key`, as every log reader in `core/hyalos` does.
- Trusted core is 29,521 after this slice: Slice 10 has 73 lines to the cap and is planned to add none.

