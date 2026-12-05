# Slice 10 — The first joint use runs end to end on bot1

| | |
|---|---|
| **Status** | in-progress |
| **Issue** | #597 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

The agent's half is done: the operations page, the security page, the parent's Retro row and the `engine_s_05_6` tests. The developer's run on `bot1` is pending, and its results are recorded below from the developer's report. The pack README's Status and Retro wait for that run (README rule 8).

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

The last loop, `| <ID> | pass |` for each developer's-run ID, fails until the developer's results are recorded below; that is expected while the Status is `in-progress`.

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

Results, from the developer's report (each row is `| ID | pass | <the developer's output, quoted> |` once recorded):

| ID | Result | The developer's output |
|---|---|---|
| S-09.2.e2 | | |
| S-07.5.e1 | | |
| S-07.6.e1 | | |
| S-07.1.e1 | | |
| S-03.1.e1 | | |
| S-07.4.e1 | | |
| S-07.2.e1 | | |
| S-04.5.e1 | | |
| S-05.6.e1 | | |
| S-05.6.e2 | | |
| S-07.3.e1 | | |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify 4 names one `engine_s_05_6` test | Two tests, `engine_s_05_6_e2_…` and `engine_s_05_6_e3_…`; Verify command 19's filter `engine_s_05_6` runs both | Verify 4 names S-05.6.e2 and S-05.6.e3, so Verify rule 1 wants a test per ID; each name also carries the S-05.6 prefix | n |
| 10.2: the operations page is linked "where the other operations pages are indexed" (the agent's brief) | Not linked from an index | `docs/operations/` has no index page: `docs/README.md` links the folder, and no page lists `verify-a-hyalos-record.md` either. The new page links the security page, the verify guide and `keys-and-recovery.md`, and the security page links back | n |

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
