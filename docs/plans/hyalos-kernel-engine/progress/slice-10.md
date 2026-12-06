# Slice 10 — The first joint use runs end to end on bot1

| | |
|---|---|
| **Status** | done |
| **Issue** | #597 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

Both halves are done: the agent's (the operations page, the security page, the parent's Retro row and the `engine_s_05_6` tests) and the run on `bot1` on 2026-12-05, recorded under The developer's run.

## Preflight

Checked against the branch's tree at `3690b92`.

| Citation | Holds? |
|---|---|
| Slices 1 to 9 merged; their progress files say `done` | Holds |
| `hyalos-os/monitor/src/ledger.rs:4` (Rekor), `:27` (the OpenTimestamps calendar) | Holds: Rekor is named at 4, and `CALENDAR` is at 29. The page cites `ledger.rs::CALENDAR` and `hyalos-os/audit/src/chain.rs::REKOR`, `::REKOR_KEY` by name |
| `hyalos-os/attest/src/bin/notary.rs:1302` (`transport <hex>` printed at start) | Holds |
| `core/hyalos/src/log_cmd.rs:90` (`hyalos log backup`) | Holds |
| `hyalos-os/Cargo.toml:6` excludes `kernel-image` | Holds |
| `hyalos-os/attest-check/src/lib.rs:156-172` (the presentation hides only a credential-length run) | Holds |
| `hyalos-os/evidence/advisories/README.md:9-13` (the developer held both roles) | Holds |
| C6 (`core/hyalos/src/os_settings.rs`: four keys, `install_safe`, `ledger_key_safe`), C7 and C8 (`core/hyalos/src/run_cmd/os.rs`: `credentials`, `binding`, `sealed`, `credential`; `core/hyalos/src/os_launch.rs::live`) | Holds as Slices 4, 6 and 8 built them |
| C15: `core/policy/policies/schema.cedarschema` (`Target { repo, name }`, `action run_program in [routine]`) | Holds |
| C1: `hyalos os fetch` passes `<out>` to `hyalos-source-osv`, which refuses an existing path (Slice 9) | Holds |
| Parent ADR-003's Status line reads "amended by `hyalos-kernel-engine` ADR-003" (set by the planning PR) | Holds; not edited here |
| `.github/workflows/ci.yml:286-298`, the hyalOS workspace test | Holds (the step is at 293-298). See Discoveries for `HYALOS_REQUIRE_PUBLIC_LOG` |

No difference touches a contract this slice depends on.

## Acceptance

No `cargo` build, test, check, clippy, xtask, deny or tree command ran on the developer's workstation, because compiling crashes its WSL VM, and no `hyalos`, `task-kernel`, `attest`, `hyalos-verify` or notary binary was run. Only `cargo fmt --all` and `cargo fmt --manifest-path hyalos-os/Cargo.toml --all` (rustfmt) ran. Verify 1 to 5, and the claim that the new tests compile, pass and are not skipped, have this PR's CI run as their evidence. The agent ran none of the developer's run steps.

The non-cargo Verify lines ran here:

- Verify 6's document greps, but for the last loop: each exits 0 (output under Verify 6 below).
- Verify rule 1's "new test per ID" check over `S-05.6 S-05.6.e2 S-05.6.e3`: no output, exit 0.
- Verify rule 4's no-skip grep over the added test lines: no output.

`$IDS` (tests): `S-05.6`, `S-05.6.e2`, `S-05.6.e3`. Every other ID of this slice is proven by CI's run, a document check or the developer's run, as the table says.

| ID | How it is shown |
|---|---|
| S-03.1 (tool side), S-03.1.e1 | The developer's run, step 4 |
| S-04.5, S-04.5.e1 | The developer's run, step 6: the audit's credential check (`hyalos-os/attest-check/src/lib.rs:156-172`) passes |
| S-05.6 | `hyalos-os/verify/tests/no_events_db.rs` (Verify 4), run by CI's hyalOS workspace step; the developer's run, step 7 |
| S-05.6.e1 | The developer's run, steps 6 and 7 |
| S-05.6.e2 | `engine_s_05_6_e2_verify_side_the_record_passes_with_events_db_and_with_none`: the committed advisories record, with `HYALOS_DATA_DIR` and `HOME` at a directory holding `events.db` of fixed bytes (at its top and at `.local/share/hyalos/`) and then at an empty one, exits 0 both times with the same report, under the public log's key and not test trust; the stand-in files are unchanged afterwards. And the developer's run, step 7 |
| S-05.6.e3 | `engine_s_05_6_e3_verify_side_one_altered_byte_gives_the_same_refusal_both_times`: the first byte of the effect's `body_hex`, `7`, changed to `5`, gives the same non-zero exit and the same standard error in both homes, with no report |
| S-07.1, S-07.1.e1 | The developer's run, step 4 |
| S-07.2, S-07.2.e1 | The developer's run, step 6 |
| S-07.3 (live side), S-07.3.e1 | The developer's run, step 8 |
| S-07.4 (live side), S-07.4.e1 | The developer's run, step 5 |
| S-07.5 (live side), S-07.5.e1 | The developer's run, step 2 |
| S-07.6, S-07.6.e1 | The developer's run, step 2, and its evidence |
| S-08.1, S-08.1.e1, S-08.1.e2, S-08.4, S-08.4.e1 | CI's `cargo xtask lines` (Verify 2). This slice adds no trusted-core line and no counted hyalOS line: its only code is a test under `hyalos-os/verify/tests/`, which is not counted. S-08.1.e2 is the part check at `crates/xtask/src/main.rs:421` |
| S-08.2, S-08.2.e1 | CI (Verify 3): no `core/` manifest changed |
| S-08.3, S-08.3.e1 | This PR's CI run (Verify 1) |
| S-09.2.e2 | The developer's run, step 1 |
| S-09.3 | Verify 6's first loop: `docs/operations/hyalos-tasks.md` |
| 10.1 | Verify 6: `docs/security/hyalos-engine-trust.md`, linked from `docs/security/threat-model.md`. Its code and test references were checked by reading `crates/xtask/src/refs.rs` and finding each name as a whole word in its file here; CI's `cargo xtask docs` is the binding check |
| 10.2 | Verify 6's second loop |
| 10.3 | Verify 6: parent ADR-003's Status line (unchanged, set by the planning PR) and the parent README's new Retro row |

### Verify 6

Each line run from the worktree's root:

```
$ for f in settings bindings model.key transport.key ledger-key.pem 'ledger/' notary.pub; do grep -qF "$f" docs/operations/hyalos-tasks.md || exit 1; done; echo $?
0
$ for w in run_program resource.name effect.1 x86_64-unknown-none 'third field' --target-dir hyalos-os/target/release 'hyalos log backup' '106 or 108 bytes' 'hyalos-os/runs/'; do grep -qF -- "$w" docs/operations/hyalos-tasks.md || exit 1; done; echo $?
0
$ for w in close-on-exec Rekor OpenTimestamps 'trusted for admission' 'same user'; do grep -qF "$w" docs/security/hyalos-engine-trust.md || exit 1; done; echo $?
0
$ grep -qF hyalos-engine-trust.md docs/security/threat-model.md; echo $?
0
$ grep -qF 'amended by `hyalos-kernel-engine` ADR-003' docs/plans/hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md; echo $?
0
$ grep -qF 'reader step' docs/plans/hyalos-kernel/README.md; echo $?
0
$ grep -qi 'acting as the customer' docs/plans/hyalos-kernel-engine/progress/slice-10.md; echo $?
0
```

The last loop, `| <ID> | pass |` for each developer's-run ID, exits 0 now that the results are recorded.

## The developer's run

The developer, never the agent, runs plan.md Slice 10's run on `bot1`, following `docs/operations/hyalos-tasks.md`, acting as the customer as well as the operator (S-07.6). Before the steps, the developer: builds the install with its own `--target-dir` and no `--features`, and the kernel image, and copies `task-kernel`, `attest`, `hyalos-kernel`, `hyalos-source-osv`, `hyalos-effect-discord`, `hyalos-effect-github` and `hyalos-verify` into `install`; takes `hyalos log backup`; writes `<config>/hyalos-os/settings` with the notary's keys from the customer's own record; moves each `~/.config/hyalos-spike/` file to its place and rewrites the bindings' third field; checks that the model credential is 106 or 108 bytes (a different length is a stop); and approves, in their own terminal, a policy that permits `run_program` with effect kind 1. Any engine-started process opening a path under `~/.config/hyalos-spike/` is a stop. `hyalos-verify` and the audit run from the install directory under `env -i PATH=/usr/bin:/bin`.

1. `hyalos os ledger init` (skipped after the move on `bot1`), then `hyalos os ledger public > operator.pub` before `os fetch`; on `bot1`, `cmp operator.pub hyalos-os/evidence/advisories/operator.pub` exits 0 (S-09.2.e2).
2. `hyalos os fetch …` prints `task` and `program`; the developer, acting as the customer, authorises that task at their notary (S-07.5.e1, S-07.6.e1).
3. `hyalos os sign <program>` prints a sequence number.
4. `hyalos os run …` exits 0; `os show` shows the job `succeeded`, `descriptor_held`, its link and the task completed; `hyalos log verify` exits 0; `hyalos tasks` lists the task completed (S-07.1.e1); the effect is posted (S-03.1.e1).
5. `os show`'s record hash equals `sha256sum <run dir>/record` (S-07.4.e1).
6. `hyalos-verify` exits 0 and the audit exits 0 with verdict passed (S-07.2.e1); the presentations hide the credential (S-04.5.e1).
7. `hyalos-verify` again with `events.db` moved out of reach exits 0 (S-05.6.e1, S-05.6.e2).
8. With the notary stopped, `os run` on a freshly fetched and authorised task exits 1, the job ends `failed`, no effect is sent, and no `task.completed` claims success (S-07.3.e1).

How it ran. The developer gave the agent permission to run the steps on their behalf, and kept every step that needs a credential, a decision or the customer: they moved the credential files and checked them, ran `attest link-key`, `hyalos policy approve` (event 119) and `hyalos os sign` (event 120), and, as the customer, `canary check` and both `notary authorize`s. The agent, over `ssh` to `bot1`, built the release install from `origin/main` at `3690b92` into target directories of its own with no `--features`, took `hyalos log backup`, wrote `bindings` (`1 discord <config>/hyalos-os/discord.webhook`) and `settings` (public keys only), started the customer's notary in a fresh directory, and ran `os ledger init|public`, `os fetch`, `os run`, `os show`, the verifier and the audit. The new engine binary was installed beside the operator's 0.1.7, not over it.

P5 (no engine-started process opens `~/.config/hyalos-spike/`): the first run ran under `strace -f -e trace=open,openat,openat2,execve`. Of 982 opens, 717 had a readable path and none was under `hyalos-spike`; 265, from two processes, had a path strace could not read (five of them `ENOENT`). The directory was empty after the move, so nothing could be read from it. This does not rule out an attempted open by those 265 calls; it rules out a credential read from there.

Results (each row is `| ID | pass | <the developer's output, quoted> |` once recorded):

| ID | Result | The developer's output |
|---|---|---|
| S-09.2.e2 | deviation | `made the hyalOS ledger key` / `init exit 0` / `public exit 0`; `cmp` with `hyalos-os/evidence/advisories/operator.pub`: `differ: byte 64, line 2`. The key that signed the committed evidence is gone (Deviations), so a fresh key was made by the developer's choice and the customer pinned the new `operator.pub` before the run |
| S-07.5.e1 | pass | `os fetch`: `task 78d440b0072becf4bab1c968e478dc6e606aca6539450e5e31a78326ea27267e`, `program b0fd2d817b3c950dffe3399fecc01a16c1bc8543de4ea841992e7259c3e42141`, `fetch exit 0`; the developer as customer: `notary authorize … --attempts 1` printed `f96e78c5ed9953eb4dd813a9e72fb730d0fce5d40109dcb9a96781d001bc2a2a`; the run proceeded (S-07.1.e1) |
| S-07.6.e1 | pass | The developer held both the operator's and the customer's roles, acting as the customer: they ran `canary check` (`verdict: the provider refused the forged body`, `canary status`: `fresh`) and `notary authorize`. The record shows the mechanism, not independence |
| S-07.1.e1 | pass | `os run`: `outcome Succeeded`, `reason os.ok`, `run exit 0`; `os show 121`: `task 121 Completed` / `job 122 Succeeded os.ok descriptor_held` / `link os.ok`; `hyalos log verify`: exit 0; `hyalos tasks`: `{"task":121,"status":"completed",…"jobs":[{"job":122,"status":"succeeded"}]}`. No command was typed in `hyalos-os/` |
| S-03.1.e1 | pass | The monitor printed `sent: discord:1578935063041675289`; the developer saw the summary in the channel: `patch-now: 3` / `patch-this-week: 8` / `track: 6` / `patch-now ids:` `GHSA-35jh-r3h4-6jhm` `GHSA-r5fr-rjxr-66jc` `GHSA-xvch-5gv4-984h`, the same body as the connectors pack's run over the same inputs |
| S-07.4.e1 | pass | `os show`: `record 24bc2d8839806498a1a374a30c525e64468f72cef7e32fc9316042e71f08ceb8`; `sha256sum runs/122/record`: `24bc2d8839806498a1a374a30c525e64468f72cef7e32fc9316042e71f08ceb8` |
| S-07.2.e1 | pass | `env -i PATH=/usr/bin:/bin` `hyalos-verify` (the customer's own build): `audit passed`, exit 0; `task-kernel audit` from the install: `audit passed`, exit 0 |
| S-04.5.e1 | pass | Both reports: `not proven: the request's hidden bytes are not shown, …`; the developer's own check, which prints only a verdict, over `runs/122/record` and `record.attest/`: `credential not in record or presentations` |
| S-05.6.e1 | pass | `hyalos-verify` from an empty `HOME` and `HYALOS_DATA_DIR`, on copies of the record, salt, presentations and ledger, with no `events.db` anywhere under it: exit 0 |
| S-05.6.e2 | pass | That run's 21 lines are the same as the run with `events.db` in place (`diff`: no output) |
| S-07.3.e1 | pass | Notary stopped (nothing listening on 7047), a fresh `os fetch` and a new round (`notary authorize … --again`: `9c9f9b594a7110a9e06c55c1fcf19c8d8feced6c9a610d544bbbede32ebf0050`): `refused: NotaryUnreachable` from the monitor, `outcome Failed`, `reason os.monitor_failed`, `run exit 1`; no `sent:` line, so no effect; no record written and no link (`runs/127` holds `guest`, `inputs`, `record.attest`); `os show 126`: `job 127 Failed os.monitor_failed descriptor_held`. `task.completed` carries only the task id (`core/types/src/event.rs`, `TaskCompleted`), so it claims no success; the job's `failed` is the outcome |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify 4 names one `engine_s_05_6` test | Two tests, `engine_s_05_6_e2_…` and `engine_s_05_6_e3_…`; Verify command 19's filter `engine_s_05_6` runs both | Verify 4 names S-05.6.e2 and S-05.6.e3, so Verify rule 1 wants a test per ID; each name also carries the S-05.6 prefix | n |
| 10.2: the operations page is linked "where the other operations pages are indexed" (the agent's brief) | Not linked from an index | `docs/operations/` has no index page: `docs/README.md` links the folder, and no page lists `verify-a-hyalos-record.md` either. The new page links the security page, the verify guide and `keys-and-recovery.md`, and the security page links back | n |
| Run step 1: `cmp operator.pub hyalos-os/evidence/advisories/operator.pub` exits 0 after the move | It differs: a fresh `hyalos os ledger init` made a new key | The ledger key that signed the committed evidence was in the connectors pack's temporary measurement home and is gone; the only spike ledger key left on `bot1` (2026-11-29) has a different public half. The developer chose a fresh ledger on 2026-12-05. The committed evidence still verifies against its own `operator.pub` | none |
| "The agent runs none of these steps" | The agent ran the steps that touch no credential, decision or customer act, with the developer's permission (The developer's run) | The developer asked the agent to run them on their behalf and record the findings | none |
| The ops page's step 2 shows `notary authorize` without `--again` | A task already authorised needs `--again` for a new round; the page now says so | Found in run step 8 | none |

## Decisions

- The operations page lists the effect tools `hyalos-effect-discord` and `hyalos-effect-github` and `hyalos-verify` among the install's programs, as well as Slice 9's `hyalos-source-osv`: the monitor takes a kind's tool only from its own directory (`hyalos-os/monitor/src/bindings.rs`, `installed`).
- The model credential's length check measures the value `attest` reads (`credential_in`: the first non-blank line after any `=`, quotes and spaces trimmed) with an `awk` line that prints only the length, and names `attest pinned`, whose exit status is the binding check.
- The bindings rewrite is one `awk` over the three fields under `umask 077`, and the check after it prints each credential's path, owner, mode and size with `stat`, never its contents.
- The page tells the customer to hold a canary pass from the last 24 hours, since the notary refuses every session without one (`hyalos-os/attest/src/bin/notary.rs`, `fresh_pass`).
- The security page cites code by name, not by line, so `cargo xtask docs` checks each reference.

## Discoveries

- CI's hyalOS workspace step (`.github/workflows/ci.yml:293-298`) does not set `HYALOS_REQUIRE_PUBLIC_LOG`, so Verify command 19's exact form is not what CI runs. The new tests do not read the variable and never skip, so CI's step runs them and fails them if the public log cannot be reached; `verify/tests/real.rs`'s tests still skip quietly there. Setting the variable in that step would make `real.rs` strict too; this slice does not edit CI.
- The new tests run the verifier four times per CI run, each of which may ask Rekor. A Rekor outage fails CI's hyalOS job, which plan.md Verify 4 accepts as a stop to report, not a slice defect.
- For the retro: `hyalos status` and `result` still do not see a hyalOS task (Slice 6); the operations page says so.
