# Slice 3 — Rehearse clean installation and safe upgrade

| | |
|---|---|
| **Status** | done |
| **Issue** | #649 |
| **PR** | #661 |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-21 |

The scripts, their tests and the guide are done. What is left needs the owners: see **Blocked on**.

## Preflight

Checked at `34b495f`.

| Citation | Holds |
|---|---|
| `core/hyalos/src/os_settings.rs:53-72`, the four settings and the ledger key's rule | yes |
| `hyalos-os/monitor/src/main.rs:906-914`, `hyalos-os/monitor/src/ledger.rs:45-48`: a hand run's links are in `ledger/` of its launch directory, its key under `~/.config/hyalos-spike/` | yes; the guide said both were under `~/.config/hyalos-spike/` and is corrected |
| `hyalos-os/monitor/tests/release_switches.rs:90-94`, `machine-runner --check` | yes |
| `core/types/src/event.rs:17`, schema 27 | yes |
| `docs/operations/keys-and-recovery.md:26-49`, head, backup and restore | yes |
| `docs/operations/hyalos-tasks.md:120-152, 226-238` | moved by Slices 2 and 4; the text is there |
| `docs/operations/getting-started.md:9`, `core/hyalos/tests/run_job.rs:1` | yes |
| `preview/build.py`, `check` and the set's layout (Slice 2) | yes |

## Acceptance

`preview/test_readiness.py` runs `readiness.py` on throwaway installs whose programs are stubs. bot1 is the project's test host, where the real set, built with `build.py stage` at `34b495f`, ran on isolated directories.

| ID | Shown by |
|---|---|
| S-03.1 | In part. The guide's steps 1 to 6 and "Check that it is ready"; `s_03_1_each_part_of_the_setup_is_checked`, where each fault in the setup is refused by its own check, naming its owner. On bot1, 13 of the 16 checks there were then passed on a setup made with the guide's commands and fixture credentials. **Not shown:** the policy approval, the webhook's destination, the canary and the later 17th check, which engine each client starts, which are the owners' |
| S-03.1.e1 | `s_03_1_e1_a_finished_setup_is_ready`, with stubs: all 17 checks, nothing changed, and only read-only commands started. **Not shown** on a host its owners set up |
| S-03.1.e2 | `s_03_1_e2_an_unsafe_host_or_credential_is_named_and_nothing_runs`. On bot1 with the real programs: in a container without `/dev/kvm`, `refused: host: /dev/kvm is missing or cannot be opened`; with `model.key` at 0644, `refused: model credential: model.key is open to group or others`. Neither prints a value or starts a run |
| S-03.2 | In part. `readiness.py upgrade` and the guide's "Upgrade an existing install"; the rows below. On bot1 a hand run's files, fixtures, were copied by the guide's commands and passed the gate, with the originals unchanged. **Not shown:** an older engine refusing the log after a switch, which was read in the code; v1 coding on a disposable issue before and after a switch (a paid job), and a real spike ledger's move |
| S-03.2.e1 | `s_03_2_e1_an_upgrade_keeps_the_ledger_and_the_way_back`. On bot1, the events of its v1 log from before the first hyalOS decision (119 events), put in a fixture log of their own, were backed up, restored and verified at the recorded head by the installed engine and the new one. The gate passed coding-only and with an unused ledger; after the switch, `log verify --expect-head` passed and `os ledger public` equalled the pin. With the committed evidence's 12-link chain as a used ledger, only the customer's word was missing. The `--confirmed` flags given there were for fixtures. **Not shown:** "coding works", above |
| S-03.2.e2 | `s_03_2_e2_a_bad_backup_or_pin_stops_before_the_switch`: each refusal leaves every file and the engine on `PATH` as they were. On bot1, separately: a truncated backup, a wrong head, a wrong pin, and links truncated, ambiguous, missing and substituted were each refused, and the prior install's files were byte for byte the same after the backup and head refusals. A copy of its whole log (184 events), which holds hyalOS decisions, was refused as coding-only and as unused, with no ledger or run directory there to show it. The events from before version 27 (118, the last of version 24) were refused as leaving no way back, until `--confirmed one-way` |

**Verify.** `python3 -I preview/test_readiness.py`: every case passed (529 runs). The three `cargo test -p hyalos` suites run in CI, since no cargo test runs on the development machine. On `1749e2d` (run 50843570856, `HYALOS_REQUIRE_GIT` set, as in every run of that job) `run_job` passed 16, `log_backup` 4 and `os_setup` 11, none failed or ignored; later commits change no Rust.

**Mutation check.** 231 changes to `readiness.py`, each one check, refusal, dependency or owner removed or changed, or one rule weakened, all fail the test, and the unchanged script passes in the same harness. An earlier version of this file claimed 87 of 87. That was void: the harness's copies failed whatever the change, and there was no control to show it. The first sound run left 9 changes uncaught and later ones, over new rules, 2; a reviewer found 8 more and the last run 1. A later reviewer found that `upgrade` could lose its check of the new set unseen, so the tests now pin which checks run and what each refusal holds back, and 78 of the 231 take out each check and dependency and swap each owner. All now have cases, which is not a proof that every rule has one. After that run the refusal for open tasks was changed to give their numbers; the 3 changes that touch it, one of them new, were run again and fail.

**Timing.** On bot1, 4 seconds from the copied set to the readiness report, scripted. That is not the cold setup time M1 needs: the owners' steps are not in it.

**Skips.** None in `test_readiness.py`. Added after the last full rehearsal on bot1, so not run there as part of `upgrade` or `check`: the look at locks and open tasks, and the question about clients. The look at open tasks was run there alone, on a copy of bot1's log: all 19 tasks closed, `ok`; the copy cut before the last one closed, `refused`; with `--confirmed idle`, `ok`. The rest is shown with stubs. Not run anywhere: a real `hyalos policy show` with an approved policy, since the fixture had no engine key and none was made with a decision.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs the `cargo test` command | CI runs it | Project rule: no local cargo | n |
| Time empty-host setup through readiness | Only the scripted part was timed | The rest is the owners' steps | n |
| Move the spike's credentials and its ledger key | They are copied, and the originals renamed at the switch, then deleted once a record on the migrated ledger is verified | A move before the gate leaves no prior state if the gate refuses (S-03.2.e2) | n: the engine still uses one key and one chain |
| Block activation on a compatibility failure (design §2) | `upgrade` refuses when the prior engine could not open the log after the switch, and `--confirmed one-way` lets the operator go on without a way back | Design §6 expects engines from before schema 27, and v0.1.10 first, the way that keeps a way back, is not open to every host | n: it blocks until the operator states it, and the guide says what is lost |
| Rehearse the spike's migration | The committed evidence chain stood in for a used ledger; no spike file was looked at | Moving spike secrets is the operator's | n |

## Decisions

- `readiness.py` decides and changes nothing. It has three commands: `check` before a first task, `upgrade` before a switch, and `chain`, which records and compares the ledger's links. The switch itself is one symbolic link the operator changes.
- What no program can see is refused until its owner says so with `--confirmed`: the webhook's destination, the canary, which engine each client starts, a coding job on the prior install, the keys' backup, and the customer's verification of the latest record.
- Credentials are looked at by metadata only. The set's own `attest pinned` and `attest link-key` read the two keys, as the guide already had the operator do. `link-key` makes a missing key, so it starts only once the file is there and safe.
- Nothing in the set starts until the set matches its inventory. The event log is asked whether hyalOS was ever used, in a private copy, since absent files prove nothing: no program runs without the operator's decision, which the log or its compacted state keeps. Programs start with only `PATH`, `HOME` and the two Hyalos directories in their environment, and their output is never printed.
- The link inventory lists every file in order with its SHA-256, and `chain` also checks each link's number and the hash it names. An empty one is recorded only with `--unused`, and is refused if the engine ever decided or ran a program. A longer one is recorded with `--after`, only over an unchanged start.
- The records compared against (pins, enrolled key, ledger key, link inventory, backup) are refused if they are inside the config or data directory.
- The policy is read as text, since no command asks Cedar without a job. Only a permit in the forms the guide gives counts, and any `forbid` that covers `run_program`, or cannot be read, is refused. It can refuse a policy Cedar would allow. The engine asks Cedar itself at every run, so this check is an early word and not the gate.
- `upgrade` refuses when the log's last event is older than version 27, the version this engine writes, since the prior engine could not open the log after the switch. The operator can accept that with `--confirmed one-way`. Going back never restores an older log or ledger over a live one, and a hand run's originals stay retired, so there is one live chain.
- A hand run's files are copied, not moved, after the evidence is checked. The originals are retired only at the switch, so a refusal leaves the prior state in use.
- The guide points the task setup file and step 7 at the checked set's guest and task files, not the clone's (Slice 2's discovery).
- On 2026-12-21 the user waived the owners' real-host rehearsal (a clean install with real credentials and `policy approve`, the customer's notary and canary, an upgrade with paid coding jobs). There is no separate customer, and those steps would test the guide, not the code, which CI and bot1 cover. The slice is done without them. Its unrun parts are listed under Blocked on.

## Discoveries

- The set must be owned by the operator, not root, for a task the agent starts: `hyalos-task-start` refuses a guest or task file of another account, though `build.py check` and the engine accept root.
- Many systems' default umask, 002, makes group-writable files, which the checks refuse. The guide starts with `umask 022`, and uses 077 only for the commands that write a credential.
- `hyalos setup agent` registers the engine by its resolved file, not by the link on `PATH`, so a Claude Code registration does not follow a switch between sets. The guide has the operator look, and `check` asks. Slice 5's client setup needs this.
- The sandbox image takes file modes from the clone, so a clone made under `umask 077` gives an image in which git, run as a job's account, stops with `Permission denied` on `/etc/gitconfig`. Tried on bot1 with a throwaway image: mode 600 fails, 644 works. `hyalos doctor` passes either way, so the guide checks the image itself.
- The engine takes the umask of the shell that starts a job in two places, read in the code and not run: a microVM's disk, unpacked with `tar` and then kept for later jobs (`core/substrate/src/microvm.rs`, `export`), and a skill's directories (`core/plugin/src/skill.rs`, `write_to`). Under `umask 077` the job's account could read neither. That is why the guide sets no strict umask for the shell. The engine should set these modes itself; that is outside this slice.
- `hyalos status`, `hyalos result` and a starting `hyalos mcp` resume a task whose runner stopped, which can start a paid run. The guide ends such a task with `hyalos stop` and then `hyalos run --resume`. Read in the code, not run.
- A `hyalos run` in a terminal takes no lock, so only the log shows it. An approval replaces the whole policy, so a file with only the `run_program` permit ends coding jobs; the guide now starts from the policy in force.
- An empty engine ledger beside a hand run's key has no path: nothing on the host shows it was never used. The guide's table says so, and the gate refuses it.
- `hyalos log verify` decodes only decisions, so it passes on a log its engine cannot open. Only a command that opens the engine, such as `policy show`, tells whether an older one still can. v0.1.10 is the first release that reads version 27. Slice 7's rollback rehearsal needs this.
- An engine built from source runs jobs in `hyalos-sandbox:latest`, a release in the image it names by digest, so an upgrade from a release needs the image built first. The guide says so.
- bot1's v1 install has hyalOS decisions in its log. The first rehearsal passed a copy of it as coding-only, because the gate then looked only for files; the review's finding led to the log check that refuses it.
- `hyalos init` writes no event, so a new install has no head until the operator's first decision.
- `task-kernel machine-runner --check` opens `/dev/kvm` and confines itself but makes no KVM call: with `/dev/null` mounted at `/dev/kvm` it passed. A host that has a device there which is not KVM fails only at the run.
- Slice 5: a used ledger with no inventory kept from its last run cannot pass `upgrade`, by design. Record one after each verified run. The first run on a migrated ledger must keep the inventory's files as its prefix; `chain compare` refuses the longer chain; use `chain record --after`, which holds the kept inventory to be its start.
- Slices 5 and 7: run `check` with the head of your last recorded change; any new event since is refused.

## Blocked on

Nothing. The user waived the owners' real-host run on 2026-12-21 (see Decisions). S-03.1, S-03.1.e1, S-03.2 and S-03.2.e1 are shown only as far as Acceptance says. For the record, these are the steps that were not run, in case anyone wants them later:

The steps are in `docs/operations/hyalos-tasks.md`, each in its owner's own terminal:

1. **Operator, clean host:** steps 1 to 6 with real credentials, including `hyalos policy approve`; look in Discord at where the webhook posts; note the time from start to `ready at`.
2. **Customer:** give the two notary lines and the enrolled key, and say that `canary status` is `fresh`.
3. **Operator:** run `readiness.py check` with its three confirmations; record its lines and exit.
4. **Operator, existing install:** "Upgrade an existing install", with the keys backed up apart from the log, and one coding job on a disposable test issue before and after the switch; record both outcomes and both heads.
5. **Operator, spike files:** step 4's copies, only if the inventory, the pinned key and the customer's verification from before exist. If not, leave the ledger where it is and record that.
