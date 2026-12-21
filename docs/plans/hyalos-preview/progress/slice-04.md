# Slice 4 — Keep customer services healthy across logout

| | |
|---|---|
| **Status** | blocked |
| **Issue** | #650 |
| **PR** | #660 |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-21 |

## Preflight

Checked on `issue/650`, forked from `main` at `d7320f0`.

| Citation | Holds |
|---|---|
| `hyalos-os/notary/src/bin/notary.rs:1-23`: the start's options, `report`, `authorize`, `tickets`, `public` | yes |
| `hyalos-os/notary/src/bin/notary.rs:176-186`: `Sequences::load` refuses a signing key without its sequences, and authorisations without sequences | yes |
| `hyalos-os/notary/src/bin/notary.rs:1050-1063`: `signing_key` makes a key when there is none | yes |
| `hyalos-os/notary/src/bin/notary.rs:1294-1304`: the sequences are made before the key; a start makes what is missing | yes |
| `hyalos-os/attest/src/lib.rs:895-907`: `Identity::make_or_load` makes the transport key when absent; `Identity::load` exists and makes none | yes |
| `hyalos-os/notary/src/bin/canary.rs:1-14`: `check`, `reset`, `status` and their exits | yes |
| `hyalos-os/attest/src/lib.rs:704-720`: a pass aged 0 to 86,400 seconds inclusive is fresh; a future or missing state is not | yes (the constant at 704, `fresh` at 707, `fresh_pass` at 711) |
| design.md §4: `hyalos-os/notary/src/bin/canary.rs:351-422` | yes (`check` from 351; `reset` follows at 425) |
| `hyalos-os/attest/tests/notary.rs:823`: the canary refusal pattern | yes (`assert_held`, 824) |
| `CLAUDE.md:16-26`: decisions and secrets stay the owners'; fail closed; echo nothing | yes |
| `.github/workflows/ci.yml`: the lint job's Python steps, the hyalos-os job's workspace test | yes |

No difference touches this slice's Contracts. `--existing` needed no change to the record, the link between the operator and the notary, or the attest protocol: the diff touches none of `RECORD.md`, `attest/src/lib.rs`'s link code or the wire.

## Acceptance

| ID | How it was shown |
|---|---|
| S-04.1 | `notary --existing` (ADR-0162), the units in `hyalos-os/notary/systemd/`, `test_units.py` in CI's lint job, the `existing_` tests, and `docs/operations/hyalos-customer-services.md`. The system units, enabled on a customer system across logout and reboot, are not yet shown: see Blocked on |
| S-04.1.e1 | **Not shown.** It needs rendered system units enabled on an isolated customer system with root, then a logout and a reboot, recording the timer's `LastTriggerUSec` and the oneshot's `ExecMainStartTimestamp` and `ExecMainExitTimestamp`. See Blocked on |
| S-04.1.e2 | `existing_s_04_1_e2_a_supervised_restart_keeps_the_keys_and_the_budget`: a notary served a session, stopped, then started with `--existing` announces the same signing and transport keys; its run sequences, `notary tickets` and authorisations are byte-equal to before; the run continues at sequence 1 |
| S-04.1.e3 | `existing_s_04_1_e3_a_missing_file_refuses_the_supervised_start_and_writes_nothing`: on three copies, each missing one of `signing.key`, `transport.key`, `sequences`, the start exits nonzero, prints nothing on stdout, names the file and the customer's action for it (a key: that one file from any backup; the run sequences: only a backup taken with the notary stopped, if it has not been started since; without one, a new enrolment, which the test checks for each file), and leaves every entry's mode, time and bytes, and the directory's time, unchanged. `existing_a_supervised_start_makes_no_directory_and_no_lock`: no directory is made and the refusal has the customer reset the canary and pass a check after restoring a whole directory that holds a canary state, a directory it cannot reach is refused as a matter of access, nothing is made in an empty one, a key that is a link is refused with the key's action, and a file the account cannot look at (a directory of mode 0600) is refused as a matter of owner and mode, with no restore advised; under root, which looks through the mode, that case says it is left out. `existing_an_unusable_key_refuses_before_a_lock_or_the_sequences_are_touched`: a key open to others or a garbled transport key refuses before a lock is made or a version 1 sequences file is rewritten. The start limit: `test_units.py` requires `StartLimitBurst` and `StartLimitIntervalSec` of at least 1, in `[Unit]` only, and burst × `RestartSec` below the interval |
| S-04.2 | The tests below, and no unit runs `canary reset`, `notary authorize` or `tickets` (`test_units.py`) |
| S-04.2.e1 | `canary_4_1_status_is_fresh_only_on_a_fresh_pass` (`hyalos-os/notary/tests/canary.rs`): `canary status` says `fresh` only on a pass within the window. `existing_s_04_2_e1_a_fresh_pass_still_needs_the_customers_authorisation`: with a fresh pass, an identifier never issued is refused `authorisation` and spends nothing; the issued one is served. `canary_freshness_has_no_tolerance` compares `CANARY_WINDOW_SECONDS` with the literal 86,400 and checks ages 0 and 86,400 fresh and 86,401 not, at a fixed time |
| S-04.2.e2 | Missing: `existing_s_04_2_e2_a_supervised_notary_without_its_canary_state_refuses_until_a_pass` removes both canary files after a supervised start; sessions are refused `canary` with no number spent, the notary writes no state, and only a recorded pass serves again. Stale, held, latched, malformed and future: `canary_s_02_1_e3`, `_e4`, `_e5`, `_e6`. The customer action and the split between the last check's exit and stored freshness are in the guide's step 4 and "What stays yours"; no unit schedules a reset |

Verify:

```
$ python3 -I hyalos-os/notary/systemd/test_units.py        # locally, and in CI's lint job
test-units: systemd-analyze verify ran
test-units: every case passed
```

On this pull request's run at `b4161c2` (run 50799480867), CI's hyalos-os job, with `HYALOS_REQUIRE_KVM`, `HYALOS_REQUIRE_LANDLOCK` and `HYALOS_REQUIRE_CORE_FILE` set, built the release programs and test kits and ran the workspace's tests: `attest`'s `tests/notary.rs` gave 60 passed, 0 ignored, among them the six `existing_` tests and the canary refusals named above, and `attest`'s library tests 27 passed, among them `canary_freshness_has_no_tolerance`. The lint job's step "The customer's notary and canary units" printed `test-units: systemd-analyze verify ran` and `test-units: every case passed`.

On bot1 (x86-64, rustc 1.99.1), from a clone of `issue/650`, the slice's Verify commands in order: the three release builds; `canary_` 13 passed (the twelve existing tests and the new S-04.2.e2 one); `existing_` 6 passed; `--lib canary_freshness_has_no_tolerance` 1 passed; `test_units.py` every case passed. No test was ignored.

The tests tell a working `--existing` from a broken one. On bot1, each of four changes to `notary.rs` fails two `existing_` tests: no pre-check; no pre-check and a signing key made; no pre-check and a transport key made; the option ignored. The tests changed for the first review's findings fail against the first commit's `notary.rs` (`cedbb7d`), those changed for the second review's fail against `b4161c2`'s, and those changed for the third review's against `aa77a4d`'s; all pass after. On bot1 with the second round's changes, `existing_` gave 6 passed, and against `b4161c2`'s `notary.rs` 2 failed (`existing_s_04_1_e3_…` and `existing_a_supervised_start_makes_no_directory_and_no_lock`); both hyalos-os clippy runs were clean. With the third round's, `existing_` gave 6 passed as uid 1000, the cannot-be-read case running (it prints no `left out` line), and against `aa77a4d`'s `notary.rs` the same 2 failed; clippy was clean again. With the fourth round's, 6 passed, and against `a5e6a6b`'s `notary.rs` `existing_a_supervised_start_makes_no_directory_and_no_lock` failed (the conditional reset and the directory it cannot reach); clippy was clean. For `test_units.py`, 37 of 38 single changes to the templates and `render.py` fail it (dropping `--existing`, adding `--stop-on-stdin-close`, `Restart=always`, a burst of 100, of 0, or set in `[Service]`, an interval of 0, an `ExecStartPre` reset, `UMask=0022`, an extra writable path, an `Environment=` trust setting, a non-numeric `RestartSec`, a canary `reset`, a canary restart, a canary that is not a oneshot, a daily timer, `Persistent=false`, an added `OnUnitActiveSec=` or `OnBootSec=`, `OnFailure=`, `StartLimitAction=reboot`, another unit in `After=`, `Also=`, `ExecStopPost=`, a sandbox line removed, `ProtectSystem=false`, `ProtectHome=no`, `AccuracySec=12h`, the notary's `InaccessiblePaths=` removed, `Type=simple`, and in `render.py` leaving the units' mode to the umask, dropping the credential, root, existing-output, path and hex checks, and a failed rename). The survivor, `render.py`'s trailing-slash test, was dead code (an empty path part already refuses it) and was removed.

The units, rehearsed on bot1 with throwaway state: a notary enrolled in the foreground in a scratch directory, a made-up operator transport key from `attest link-key`, no authorisation, no credential file and no provider call. bot1 has no passwordless root, so the rendered units ran under the user manager, which cannot switch users (`216/GROUP`) or drop capabilities (`218/CAPABILITIES`, which the first attempt hit) and does not enforce the sandbox. The rehearsal copy therefore dropped `User=`, `Group=` and the sandbox lines. `ExecStart`, `Restart=`, the start limit, `UMask=`, `NoNewPrivileges=` and the timer were as rendered. `systemd-analyze --user verify` passed on each rendered set.

```
== render and install set A, enable notary and timer
notary active                      # hyalos-canary.timer: active, next 2026-12-22 00:00:00 UTC
pins: same as enrolment            # the journal's signing and transport lines
== one canary run with no credential file: a failed check, and not fresh
Result=exit-code  ExecMainStatus=2
not fresh                          # canary status exit 1
== interrupt: SIGKILL the notary, systemd restarts it after RestartSec
restarted: NRestarts=1, new process
pins after restart: same
keys, sequences, authorisations: unchanged     # SHA-256 of every file but the logs, locks and canary
tickets: unchanged
== replace: set B binaries and units, keeping set A to go back
set B active: runs .../bin-b/notary; pins under B: same; state under B: unchanged
== roll back to set A
set A active again: runs .../bin-a/notary; pins after rollback: same; state and tickets unchanged
== a copy missing its transport key, under the units
ActiveState=failed  Result=exit-code  NRestarts=5
refusals logged: 5                 # "refused: --existing: the transport key (transport.key) is missing ..."
hyalos-notary.service: Start request repeated too quickly.
copy unchanged: no transport.key, no new file  # every entry's mode, size and time
== clean up the units
hyalos units left: 0
```

Set B was the same build under another path, so the replacement exercised the units and the binary paths, not a different notary version. The scratch directory on bot1 was removed afterwards.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs the `cargo build` and `cargo test --release` commands | CI's hyalos-os job runs them (its workspace test includes `attest --test notary`), and bot1 ran them in order | Project rule: no cargo on the maintainer's machine | n |
| Run the four status commands on an isolated customer system with rendered system units, before and after logout and restart | Not run | bot1 has no passwordless root, and checks on a customer system are the owner's (Shared contract, Owners) | n; see Blocked on |
| Rehearse unit replacement and rollback with the same state | Rehearsed under bot1's user manager, with the rendered units' `User=`, `Group=` and sandbox lines removed | Without root only the user manager is available; it cannot switch users (`216/GROUP`) or drop capabilities (`218/CAPABILITIES`), and does not enforce the sandbox | n |
| Files: the three unit templates and `test_units.py` | Also `render.py`, which fills the templates | Each value is checked before it reaches a unit: an absolute plain path, no systemd specifier, variable, quote or space, no root, the credential outside the notary's directory | n |
| Files: `notary.rs`, `attest/tests/notary.rs` | Also `attest/tests/common/mod.rs` (`existing_notary`), `attest/src/lib.rs` (the literal 86,400 in `canary_freshness_has_no_tolerance`), `hyalos-os/CHANGES.md`, and a link from `docs/operations/hyalos-tasks.md` | The helper is shared by the tests; the Verify names the lib test; CHANGES.md is where a customer reads what to act on | n |
| S-04.1.e3 and the Verify: remove both canary files, sessions refused until a recorded pass | The test writes the pass state as `canary check` records it | A real check is a call to the provider with the customer's own credential | n |
| ADR-0162's first draft: a pre-check before anything is made, and one action, restore the directory from a backup | Also: under `--existing` the directory is never made, both keys are read before a lock or the sequences are opened, and the loaders make nothing; the action depends on what is missing, and a file that cannot be read names owner and mode | The reviews found that a race, or a version 1 sequences file with an unusable key, could still write before refusing, that a whole-directory or out-of-date restore could hand back spent attempts or undo a latch, and that `sessions.log` cannot date the last spend | n |

## Decisions

- `--existing` refuses like every other refusal of the notary, `refused: <reason>` and exit 1, so systemd's start limit, not a special exit code, ends the retries.
- The pre-check requires each file to be a regular file, so a key that is a link is refused before anything is opened; the key reader refused a link already.
- Under `--existing` a version 1 sequences file is still rewritten as version 2, once both keys have been read; that is the same state in the current form.
- System units with `User=`, not user units, so the services run without a login and need no linger.
- The start limit is five starts in 600 seconds, ten seconds apart, so a notary that cannot start stops in under a minute.
- The timer is `OnCalendar=*-*-* 00/12:00:00` with `Persistent=true`, so a check missed while the host was off runs at boot. The canary service has no `[Install]` and no `Restart=`.
- The units' writable path is the notary's directory only, with `ProtectSystem=strict` and `ProtectHome=read-only`; `render.py` refuses a credential, a notary or a canary inside it.
- `test_units.py` requires `systemd-analyze` when `CI` is set, so CI cannot skip `verify`.
- A fifth review had no blocking or required finding. Its suggestions went into the guide: a customer already running a notary keeps that directory and does not enrol again, damaged key and sequences files have a row, and the start limit also ends retries after a passing fault such as a listen address that is late at boot.
- `test_units.py` pins the exact settings of each unit's sections, so a new trigger, dependency, failure action or environment setting fails it until the list is changed in review.

## Discoveries

- Three reviews of the pull request narrowed what the customer may restore. The keys never change after enrolment, so a lost key comes back alone from any backup. The run sequences count what each authorisation spent, and a session spends before it writes its line in `sessions.log`, so no file dates the last spend: a copy of them, or of the whole directory, is safe only if it was taken with the notary stopped and the notary has not been started since. Any other copy may hand back spent attempts and reuse run numbers, which no start can detect; once the notary has served, a lost run sequences file in practice means a new enrolment. A restored directory also restores a canary state that may predate a latch, so the customer runs `canary reset` and a passing check first. Slices 3 and 8 should say the same wherever they mention the customer's backup.
- Under systemd, a missing notary directory fails at namespace setup (`226/NAMESPACE`) before the notary runs, so the journal shows no `--existing` line; it still stops at the start limit and makes nothing.
- Under the user manager, `User=` fails (`216/GROUP`), `ProtectKernelModules=` fails to drop capabilities (`218/CAPABILITIES`), and `ProtectSystem=`/`ProtectHome=` are not enforced (a probe wrote outside `ReadWritePaths`). The units are for the system manager; a customer without root cannot use them as they are. The sandbox lines are therefore checked only by `systemd-analyze verify`, until the customer's system run.
- Slices 5 and 7: the notary's `--listen` address is the operator's `notary_address`, and the journal (`journalctl -u hyalos-notary.service`) holds the `signing` and `transport` lines to compare with the pins.

## Blocked on

**Question:** who runs the steps below on an isolated customer system with root, and when? Until they are run and recorded here, S-04.1 and S-04.1.e1 are not shown.

**Stop condition:** the Shared contract's "Every merge" row: "treat every skipped, ignored or unavailable required check as blocked". The check is unavailable to the executor: its Owners row reserves service changes on disposable Linux systems to consenting owners, and the user's instruction for this slice was to stop before enrolling the notary as the customer and before the logout and reboot checks on a customer system.

The steps, all in the customer's own terminal on an isolated x86-64 Linux host with systemd, from a checkout at #660's merge commit, are `docs/operations/hyalos-customer-services.md` steps 1 to 4:

1. Make the account and directories; put the credential file in place (the customer's secret).
2. Enrol once in the foreground and record the `signing` and `transport` lines; back up the directory with the notary stopped.
3. `canary check` by hand (a provider call with the customer's credential).
4. Render, `systemd-analyze verify`, install as root and `systemctl enable --now hyalos-notary.service hyalos-canary.timer`.
5. Run the status commands of step 4, then log out and back in, then reboot, and run them again; record `LastTriggerUSec`, `ExecMainStartTimestamp`, `ExecMainExitTimestamp`, `Result` and `ExecMainStatus`, and compare the journal's `signing` and `transport` lines with the record.
