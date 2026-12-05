# Plan

This plan has 10 slices, inside the 7 to 12 that size L allows. Each slice is one issue and one PR, and each can merge on its own. The mandatory headings are Outcome, Acceptance, Contracts, Stop conditions and Verify. Pattern to follow, Suggested path and Files are guidance. Contracts point to the `design.md` §2 tables (C1 to C19) and do not copy them. Tests name the criterion they prove, as README rule 4 asks. The Shared contract below sets the form of those names.

## Dependency graph

```mermaid
flowchart TD
  S1[Slice 1: hyalOS prints the program digest and admission facts]
  S2[Slice 2: Schema 27, and the operator signs a program]
  S3[Slice 3: Cedar admits only a signed program]
  S4[Slice 4: hyalOS is set up in v1's config directory]
  S5[Slice 5: monitor and attest take engine paths and descriptors]
  S6[Slice 6: the engine runs a hyalOS step and links its record]
  S7[Slice 7: a hyalOS step always ends]
  S8[Slice 8: credentials come from v1's store by descriptor]
  S9[Slice 9: fetch the inputs and show the run]
  S10[Slice 10: the first joint use runs end to end]
  S2 --> S3
  S2 --> S4
  S4 --> S5
  S1 --> S6
  S2 --> S6
  S3 --> S6
  S4 --> S6
  S5 --> S6
  S6 --> S7
  S5 --> S8
  S6 --> S8
  S6 --> S9
  S1 --> S10
  S7 --> S10
  S8 --> S10
  S9 --> S10
```

Merge order where slices edit the same lines:

- Slices 3 and 4 merge in the order 3, 4, so the line ceilings in the allocation table hold; if 4 merges first, the cap (not the ceiling) is the check for Slice 3.
- Slices 1, 4 and 5 each edit the command `match` in `hyalos-os/monitor/src/main.rs`. Merge them in the order 1, 4, 5. Each one rebases on the one merged before it. Slices 4 and 5 also both edit `hyalos-os/monitor/src/ledger.rs`: Slice 4 adds the path-taking open, and Slice 5 calls it for `HYALOS_LEDGER_DIR` rather than adding its own.
- Slices 7, 8 and 9 each edit `core/hyalos/src/run_cmd/os.rs` or `core/hyalos/src/os_cmd.rs`. Merge them in the order 7, 8, 9, for these shared files only; the graph's dependencies are unchanged. Each one rebases on the one merged before it.

## Traceability

| Criterion | Slices |
|---|---|
| S-01.1 | 6, 8 |
| S-01.2, S-01.3, S-01.7, S-01.8 | 6 |
| S-01.4, S-01.5 | 7 |
| S-01.6 | 8 |
| S-01.9 | 6, 7 |
| S-02.1, S-02.6 | 3, 6, 8 |
| S-02.2, S-02.4 | 3, 6 |
| S-02.3 | 1, 6 |
| S-02.5, S-02.7 | 3 |
| S-02.8 | 2 |
| S-02.9 | 2, 6 |
| S-03.1 | 8, 10 |
| S-03.2, S-03.3, S-03.4, S-03.5 | 8 |
| S-03.6, S-04.1, S-04.2, S-04.3 | 5, 8 |
| S-04.4 | 6 |
| S-04.5 | 10 |
| S-04.6 | 5, 6, 8 |
| S-04.7 | 8 |
| S-05.1, S-05.7, S-05.8 | 6 |
| S-05.2 | 6, 8 |
| S-05.3, S-05.4, S-05.5 | 2 |
| S-05.6 | 10 |
| S-06.1, S-06.2, S-06.3 | 6 |
| S-07.1, S-07.2, S-07.6 | 10 |
| S-07.3 | 6, 10 |
| S-07.4 | 9, 10 |
| S-07.5 | 6, 9, 10 |
| S-08.1, S-08.2, S-08.3, S-08.4 | 10 |
| S-09.1 | 4, 6 |
| S-09.2 | 4 |
| S-09.3 | 10 |
| S-09.4 | 5 |

Example rows (S-NN.k.eN) follow their criterion's slices.

## Shared contract

### Trusted-core line allocation (S-08.4, S-08.4.e2, ADR-007)

The `design.md` §1 estimate (about 865 counted lines) is split by slice below. The cap is 1,000 net added lines over the 28,594 lines at `f11959f`, so `trusted core:` may print at most 29,594 (ADR-007). Slices 1, 5 and 10 add no trusted-core lines.

| Slice | Where the counted lines go | Estimate | Running total | `trusted core:` ceiling after merge |
|---|---|---|---|---|
| 2 | `hyalos-types` 65 (two events, tier, images, upgrade rows, `os_jobs`); `hyalos-engine` 130 (state arms, `os_jobs` and the state accessors, `decide_program`, `start_os_job`, `end_os_job`, `through_the_api`, `approvals.rs`); `hyalos` 50 (`os sign`, `os revoke`, `DECISIONS` rows) | 245 | 245 | 28,839 |
| 3 | `hyalos-policy` 15; `hyalos-engine` 35 (`admit_program`); `hyalos` 5 (`permissions_for` arm) | 55 | 300 | 28,894 |
| 4 | `hyalos` 150 (`os_settings`, `os ledger init` and `public`, `os_launch`'s first function) | 150 | 450 | 29,044 |
| 6 | `hyalos` 210 (`run_cmd::os`, `os_launch` for `live`, `os run`) | 210 | 660 | 29,254 |
| 7 | `hyalos` 85 (deadline, interrupt, sweep, lock, restart marker) | 85 | 745 | 29,339 |
| 8 | `hyalos` 70 (bindings, credential opening, `attest pinned`, descriptors) | 70 | 815 | 29,409 |
| 9 | `hyalos` 50 (`os fetch`, `os show`) | 50 | 865 | 29,459 |

The ceilings above are planning figures. The binding rule is the cap: after a slice merges, its measured net added lines plus the estimates of the slices not yet merged must stay at or below 1,000. A slice that breaks this rule names code to remove from `core/`, or stops for the developer (S-08.4.e2). The `hyalos/src/mcp` part (931 of 1,000) gets no lines from any slice (ADR-001, Consequences).

### Repository ADRs (`CLAUDE.md:9-15`, `:57-63`)

Each slice that adds a thing `CLAUDE.md` pins adds its owning ADR under `docs/adr/` as Proposed, with a row in `docs/adr/README.md`, and sets it Accepted in the PR's last commit. It takes the next free number when its PR merges (0148 at `f11959f`), renumbering on rebase if a sibling slice took it first, and updates the `CLAUDE.md` "Where things are" row for the code it touches. Decided by the Facilitator for the developer at the slice checkpoint on 2026-12-04 (DL1).

| Slice | Repository ADR |
|---|---|
| 2 | Schema 27: `program.decided` as an operator decision, `record.linked`, and the `descriptor_held` tier (amends nothing; cites ADR-0019, ADR-0023, ADR-0025, ADR-0070) |
| 3 | The `run_program` action and the `baseline.program_needs_signature` rule (cites ADR-0008, ADR-0147) |
| 4 | hyalOS is set up in v1's config directory: the settings file, the store layout and the ledger directory |
| 8 | hyalOS credentials leave v1's store only by descriptor, opened by the engine (cites ADR-0038, ADR-0141) |

### Verify rules (every slice)

These rules are part of every slice's **Verify**, and are mandatory with it. Decided by the Facilitator for the developer at the slice gate on 2026-12-04.

1. **Every named ID has a test.** A filtered `cargo test` exits 0 when it matches nothing, so a line "at least one test runs for each of …" is proven by listing, not by the filter. `$IDS` is every criterion and example ID in the slice's **Acceptance** and Verify lines, none left out, except an ID its line names as another slice's, and except an ID whose line names another proof (a grep, a `git diff`, a document check, CI's run or the developer's run): the progress file lists each such ID with that proof. Every test the pack adds, in `core/` or `hyalos-os/`, takes the `engine_` form. Write the IDs as test-name prefixes (`S-01.9.e2` is `engine_s_01_9_e2`, `6.1` is `engine_6_1`), then:

   ```bash
   TMPDIR=$(mktemp -d)
   cargo test --workspace --locked -- --list > "$TMPDIR/core-tests"
   cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches -- --list > "$TMPDIR/os-tests"
   for id in $IDS; do grep -Eq "(^|::)${id}_[a-z0-9_]*: test$" "$TMPDIR/core-tests" "$TMPDIR/os-tests" || { echo "no test for $id"; exit 1; }; done
   ```

   Expected: exit 0 and no output. A missing ID fails the slice, whatever crate the filter named. The progress file lists `$IDS`.

   An ID that more than one slice proves (for example S-02.1 in Slices 3 and 6, or S-03.6 in Slices 5 and 8) must have a test added by this slice, so an earlier slice's test cannot stand in:

   ```bash
   for id in $IDS; do git diff "$(git merge-base HEAD origin/main)" -- core hyalos-os | grep -Eq "^\+.*fn ${id}_" || { echo "no new test for $id"; exit 1; }; done
   ```

   Expected: exit 0 and no output. An ignored test does not count: `cargo test --workspace --locked -- --list --ignored 2>/dev/null | grep -E "(^|::)($(echo $IDS | tr ' ' '|'))_[a-z0-9_]*: test$"`, and the same with the hyalOS command, print nothing. Each test also names its side in its words (`engine_s_03_6_e1_run_side_…`, `engine_s_03_6_e2_monitor_side_…`).
2. **Build what the hyalOS tests run.** Before any `cargo test … --manifest-path hyalos-os/Cargo.toml`, run CI's build of the attest programs (`.github/workflows/ci.yml:253-255`):

   ```bash
   cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p attest --bins
   cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p attest --features forge-ticket --bin forging-notary
   cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p attest --features free-text --bin free-text-ask
   ```

   Expected: exit 0. A slice that changes `attest` must rebuild before testing, so the tests run the new binaries.
3. **A skip is not a pass.** The hyalOS commands run as CI runs them (`.github/workflows/ci.yml:286-298`): `ulimit -c unlimited`, `kernel.core_pattern` set, and `HYALOS_REQUIRE_KVM=1`, `HYALOS_REQUIRE_LANDLOCK=1`, `HYALOS_REQUIRE_CORE_FILE=1`. The root workspace runs with CI's `HYALOS_REQUIRE_CONTAINER`, `_GVISOR`, `_MICROVM`, `_GIT` and `_LANDLOCK` set to 1 (`.github/workflows/ci.yml:171-175`). These legs are proven by the PR's CI run; a host without KVM or containers records the CI run's link against each, never a local skip.
4. **New tests never skip.** Tests this pack adds under `core/hyalos/tests/os_*.rs` fail, not skip, when `sh`, `/proc` or signals are missing. They do not copy the skip at `core/hyalos/tests/setup_ask.rs:511-518`. This holds for every test the pack adds, in `core/`, `crates/` and `hyalos-os/`: one that needs a tool asserts it is present and fails without it, and never returns early. Checked by `! git diff "$(git merge-base HEAD origin/main)" -- 'core/*/tests/*' 'crates/*/tests/*' 'hyalos-os/*/tests/*' '*_tests.rs' | grep -niE '^\+.*(skip|#\[ignore)'` (expected: no output), and by reading each new test for an early return. `CLAUDE.md:44` lets existing tests skip without their tool; this pack's new tests take the stricter rule.
5. **Lint as CI does.** Every slice also runs `CLAUDE.md`'s "Before pushing" list. A slice that changes `hyalos-os/` also runs `cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check`, the hyalOS clippy both with and without the test features, and `cargo xtask hyalos-unsafe`, `cargo xtask review-scope` and `cargo xtask review-package` (`.github/workflows/ci.yml:101-123`). Expected: each exits 0.
6. **Line ceilings fail on their own.** A line "`trusted core:` is at or below N" is checked by `set -o pipefail; cargo xtask lines | awk -v n=N '/^trusted core:/ {found=1; if ($3+0 > n) over=1} END {exit (over || !found)}'` (an `exit` in `END` replaces an earlier one, so the verdict is set only there), with N written without its comma (29,254 is `29254`). "Unchanged" means N is what `cargo xtask lines` prints on `git merge-base HEAD origin/main`, the slice's base (28,594 at `f11959f`, before any slice of this pack). `hyalOS:` prints as `hyalOS: {total} / 12000`, so its number is `$2`, and `cargo xtask lines` itself already fails above 12,000 (`crates/xtask/src/hyalos.rs:123-131`).

7. **Dry runs that need the fixture.** A Dry run that needs the stub install directory, a signed program or a `<config>` is the test of the same Id run with `-- --nocapture`: the fixture makes the directories and signs with a throwaway operator key it generates, never `operator.key`.

### Test names (README rule 4)

| Kind | Form | Example |
|---|---|---|
| PRD criterion or example row | `engine_s_NN_k` or `engine_s_NN_k_eN`, followed by words | `engine_s_05_2_e1_canary_is_not_in_events_db` |
| Local criterion `N.k` | `engine_N_k`, followed by words | `engine_6_2_monitor_gets_the_copies` |

This follows the connectors pack's form (`hyalos-os/monitor/tests/advisories_evidence.rs:160`, `connectors_s_10_3_e1_…`). Verify rule 1 relies on it.

### The stub install directory (design.md §6, integration (engine))

Slice 4 creates this fixture, in `core/hyalos/tests/os_fixture/mod.rs` so every `os_*` test file shares it, with the temporary `<config>` and a stub `task-kernel` that answers `ledger-init` and `ledger-public` and records its environment. Slices 6, 7, 8 and 9 extend it.

| Part | Behaviour |
|---|---|
| Temporary `<config>` | Holds C6 `hyalos-os/settings` and the C7 layout. Credential files hold distinctive values such as `TOKEN-KIND0-…` |
| Stub `task-kernel` | For `task`, prints fixed C10 lines that a scenario file chooses. For `live`, calls `setsid` first, as C9 says the monitor does, then writes its environment, `/proc/self/cmdline`, `ls -l /proc/self/fd` and the digests of descriptor contents to a file. It may write a record. It exits, or sleeps, or kills itself, as the scenario file says |
| Stub `attest` | For `pinned`, records its environment, `/proc/self/cmdline`, `ls -l /proc/self/fd` and the digest of its standard input to a file, then exits 0 or 1 as the scenario file says |
| Deadline | The run function takes the deadline as a `Duration` and the monotonic clock as a parameter (a function returning `std::time::Instant`); its caller in `core/hyalos/src/run_cmd/os.rs` passes `Instant::now`, and `--minutes` only converts to the `Duration`, so a test uses 2 seconds. The 30-second helper limit, the 300-second connector limit and R8's 5-second wait are `Duration` parameters the same way (C18), so tests pass short limits and the commands pass the constants |
| Stub `hyalos-source-osv` | Exits 0, 1 or 2, and writes the framed inputs on 0 |
| KVM device path | A parameter of preflight, in the same way `drive` takes `detect` (`core/hyalos/src/run_cmd/mod.rs:254`), so a test can point it at a temporary file or at nothing |

Pattern: shell-script stubs written by a test (`core/hyalos/tests/setup_ask.rs:90-100`).

---

## Slice 1 — hyalOS prints the program digest and the facts admission needs

Issue: #588 · Depends on: none · Stories: S-02 · Map: Set up and admit

### Outcome

`task-kernel task <guest> <inputs>` prints five lines: the task identity, the guest hash, the program digest, the contract's `may_touch` kind and its `questions` count. `hyalos-os/RECORD.md` states the program digest's bytes, so an operator and a verifier compute the same value.

### Acceptance

- **S-02.3** (hyalOS side): one changed byte in the guest, the contract or a `code` record changes the program digest. A changed data record does not. Test vectors prove both directions (S-02.3.e1, S-02.3.e2 at the digest level). Each vector's expected digest is computed outside the code under test, by the shell recipe the new `RECORD.md` section gives (`printf … | sha256sum`), and the test quotes that recipe line.
- **1.1** Given the committed advisory inputs and a guest, when `task-kernel task` runs, then it prints exactly the five C10 lines, in order. The first two lines are byte-for-byte what it prints today.
- **1.2** Given a contract that does not parse, or one that grants more than one kind, when `task-kernel task` runs, then it exits 1 and prints nothing (C10).
- **1.3** `hyalos-os/RECORD.md` has a "Program digest" section that gives C11's tag and frame. The digest function sits next to `framed_task` in `hyalos-os/audit/src/record.rs`.

### Contracts

- C10 `task-kernel task` facts (`design.md` §2, Process boundaries).
- C11 Program digest (`design.md` §2, Process boundaries).
- No trusted-core change.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if the first two lines of `task-kernel task` would have to change: existing consumers read the first line (`hyalos-os/attest/probes/advisories.sh:119`; C10 Invariants). Three existing tests pin the output as exactly two lines (`hyalos-os/monitor/src/contract_tests.rs:404-405`, `hyalos-os/monitor/tests/audit_cli.rs:281-290`, `hyalos-os/monitor/src/live_tests.rs:830`); they are changed to pin the first two lines unchanged and the three new lines, and that is not a stop.
- Stop if computing the digest or the facts needs a second contract parser beside `Contract::parse` (`hyalos-os/audit/src/contract.rs:78-93`; ADR-008).
- Stop if `cargo xtask lines` prints `hyalOS:` above 12,000 (S-08.1; `context.md` §1, Line budgets).

### Verify

```bash
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches engine_s_02_3
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches engine_1_
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust --test advisories_evidence
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
cargo xtask lines
```

1. Exit 0, and at least one test runs. The filter covers S-02.3.e1 and S-02.3.e2 as digest vectors.
2. Exit 0, and at least one test runs for each of 1.1 and 1.2.
3. Exit 0. With `HYALOS_REQUIRE_KVM`, `_LANDLOCK` and `_CORE_FILE` set to 1, no test is skipped.
4. Exit 0: the committed advisory record still replays `replay identical`.
5. Exit 0, with no output.
6. Exit 0.
7. Exit 0. `trusted core:` is unchanged from the base (Verify rule 6), and `hyalOS:` is at or below 12,000.
8. `grep -q '^## Program digest' hyalos-os/RECORD.md && grep -qF 'hyalos.program/1' hyalos-os/RECORD.md` exits 0 (1.3).

Dry run (1.1, S-02.3): run `task-kernel task` on the advisory guest and `hyalos-os/tasks/advisories/fetched.input`. Then run it on a copy whose last data record differs by one byte. The `program` line must be the same in both runs, and the task identity line must differ.

### Pattern to follow

- `hyalos-os/audit/src/record.rs:343` (`framed_task`): the same frame, under the tag `hyalos.program/1`, over records 0 to `code`.
- `hyalos-os/monitor/src/main.rs:1010-1020`: the `task` arm to extend.
- `hyalos-os/monitor/tests/advisories_evidence.rs:160`: the form of test names.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add the program digest function and its test vectors in `hyalos-os/audit`.
2. Extend the `task` arm to parse the contract with `Contract::parse` and print the three new lines.
3. Write the "Program digest" section in `hyalos-os/RECORD.md`.
4. Run the hyalOS suites and `cargo xtask lines`.

### Files

- Modify: `hyalos-os/audit/src/record.rs`, `hyalos-os/monitor/src/main.rs`, `hyalos-os/RECORD.md`, `hyalos-os/monitor/src/contract_tests.rs`, `hyalos-os/monitor/tests/audit_cli.rs`, `hyalos-os/monitor/src/live_tests.rs`
- Create or modify: a test under `hyalos-os/audit/` for the digest vectors, and one under `hyalos-os/monitor/tests/` for the five lines

---

## Slice 2 — Schema 27, and the operator signs and revokes a program

Issue: #589 · Depends on: none · Stories: S-02, S-05 · Map: Set up and admit, Link the record

### Outcome

The operator runs `hyalos os sign <program>` or `hyalos os revoke <program>`, and the log records an operator-signed `program.decided`. The log moves to schema version 27, which also holds `record.linked` and the `descriptor_held` credential tier. Only their `Engine` methods can write the two new events. Logs at version 26 and images at version 19 still load.

### Acceptance

- **S-02.8**: no MCP tool approves or admits a program. `os sign` and `os revoke` have no MCP twin, and the MCP server refuses a call to approve.
- **S-02.9** (decision side): signing and revoking go through the `hyalos` decision commands, listed in `tools_cmd::DECISIONS`. A decision stands until a later one revokes it. A decision signed by any key other than `operator.key` fails the approvals check (S-02.9.e3).
- **S-05.3**
- **S-05.4**
- **S-05.5**
- **2.1** Given a digest that already stands, when the operator signs it again, then the state refuses with `os.already_signed`. Revoking a digest that does not stand is refused with `os.not_signed`. A decider other than `Human` is refused (`design.md` §4, Program signature).
- **2.2** Given `record.linked` for an unknown job, a job not yet ended, a job that already has a link, or a job not in `os_jobs` (C17), when it is applied, then the state refuses it (C13).
- **2.3** Given `Engine::end_os_job` with a link, when it runs, then `job.ended`, then `record.linked`, then `task.completed` are written in one write, and without a link `job.ended` and `task.completed` are; and `Engine::start_os_job` writes `task.created` and `job.started` in one write (C16).
- **2.4** `STATE_VERSION` is 20, and a version 19 image loads with empty `programs`, `links` and `os_jobs` (C17).
- **2.5** A new repository ADR for the event set is added, as `CLAUDE.md:14` and `:59` require (an Accepted ADR is never edited).

### Contracts

- C2 `hyalos os sign` and `hyalos os revoke` (`design.md` §2, Commands).
- C12 `program.decided`, C13 `record.linked`, C14 `CredentialTier::DescriptorHeld`, C14b schema and job fields, and C17 state and image (`design.md` §2, Events, types and policy).
- C16 `decide_program`, `start_os_job` and `end_os_job`. `admit_program` belongs to Slice 3.
- C18: `os.already_signed` and `os.not_signed`, and the decision reasons `os.program_signed` and `os.program_revoked` (C12).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). Adding each new event's sample to the in-file test list in `core/types/src/event.rs` (`samples()`, checked against `Event::KINDS` at `:950`) is expected, not drift.
- Stop if any later need for an event, a field or a tier is found. Every schema change for this pack lands in this slice, so the version is 27 and not 28 (`design.md` §8 P1, R1).
- Stop if this slice's measured counted lines, plus the estimates of the slices not yet merged, would pass 1,000 net (Shared contract; `design.md` §8 P2; S-08.4.e2).
- Stop if adding `program.decided` to `approvals.rs` `DECISIONS` changes the verdict of any existing log test.
- Stop if any file under `core/hyalos/src/mcp/` would change (S-02.8; ADR-001, Consequences).

### Verify

```bash
cargo test -p hyalos-types --locked
cargo test -p hyalos-engine --locked
cargo test -p hyalos --locked engine_s_02_8
cargo test --workspace --locked engine_s_02_9
cargo test -p hyalos-engine --locked engine_s_05
cargo test --workspace --locked engine_2_
cargo test --workspace --locked
git diff --exit-code "$(git merge-base HEAD origin/main)" -- core/hyalos/src/mcp core/types/tests/manifest.rs
cargo xtask lines
cargo xtask docs
```

1. Exit 0. `core/types/tests/schema.rs` pins both new payloads and a version 27 row (S-05.3.e1).
2. Exit 0. `origin_and_time.rs` reaches both new kinds, and `image_records.rs` pins them (S-05.3.e2).
3. Exit 0, and at least one test runs: the tool list against `COMMANDS` and `DECISIONS`, and an approving call that is refused (S-02.8.e1, S-02.8.e2).
4. Exit 0, and at least one test runs: the approvals check refuses a `program.decided` under a key that is not `operator.key` (S-02.9.e3).
5. Exit 0: a raw `submit` and a broker send of each new event are refused (S-05.4.e1, S-05.4.e2), and a version 26 `events.db` fixture loads and replays to the same state (S-05.5.e1). The fixture's events are written raw at version 26, and the expected state is asserted field by field by hand, as `core/engine/tests/versions.rs:1-9` does, never computed by the new code.
6. Exit 0, and at least one test runs for each of 2.1 to 2.4.
7. Exit 0.
8. No output.
9. Exit 0. `trusted core:` is at or below 28,839.
10. Exit 0. Then `git diff --name-only --diff-filter=A "$(git merge-base HEAD origin/main)" -- docs/adr | grep -E '^docs/adr/0[0-9]{3}-'` names exactly one new ADR, committed, its Status line reads Accepted in the PR's last commit, and `grep -F` of its file name in `docs/adr/README.md` finds its row (2.5). Slices 3, 4 and 8 check their repository ADR the same way.

### Pattern to follow

- Adding an event, using `plugin.index_accepted`, the last event added (`context.md` §3): `core/types/src/event.rs:370-380`, `:451`, `:462`, `:500`; `core/engine/src/state.rs:887`, `:1304`; `core/types/tests/schema.rs:768-807`.
- A decision method signed by the operator: `Engine::issue_agent` (`core/engine/src/engine.rs:856`).
- The raw-submit guard: `through_the_api` (`core/engine/src/engine.rs:262`).
- Decision kinds the log check verifies: `core/engine/src/approvals.rs:20-30`.
- Image upgrade rows: `core/types/src/snapshot.rs:424-450`.
- A decision command behind the passphrase: `core/hyalos/src/agent_cmd.rs:35-53`, dispatched at `core/hyalos/src/main.rs:34`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. In `hyalos-types`, add both events, the tier, `SCHEMA_VERSION` 27, `STATE_VERSION` 20, the kinds rows, `may_come_from`, `decided_by`, and the image fields with their upgrade rows.
2. In `hyalos-engine`, add the state's refuse and apply arms, the C17 accessors, `decide_program`, `start_os_job`, `end_os_job`, the `through_the_api` entries and the `approvals.rs` row.
3. Update the pinned tests: the schema, `origin_and_time.rs`, `image_records.rs`, and a version 26 fixture.
4. Add `core/hyalos/src/os_cmd.rs` with `sign` and `revoke`, the `os` dispatch, and two `DECISIONS` rows.
5. Add the new repository ADR under `docs/adr/` (2.5), and update the `CLAUDE.md` decision lists (`:20`, `:60`).

### Files

- Create: `core/hyalos/src/os_cmd.rs`, a version 26 `events.db` fixture under `core/engine/tests/`, and `core/hyalos/tests/os_mcp.rs` for S-02.8 (not `core/hyalos/tests/mcp.rs`, which Slice 6's `git diff --exit-code` command keeps unchanged)
- Modify also: `core/types/tests/snapshot.rs` (the version 20 row)
- Modify also: `core/hyalos/src/lib.rs` (the `os_cmd` module)
- Modify: `core/types/src/event.rs`, `core/types/src/snapshot.rs`, `core/engine/src/state.rs`, `core/engine/src/engine.rs`, `core/engine/src/approvals.rs`, `core/hyalos/src/main.rs`, `core/hyalos/src/tools_cmd.rs`, `core/types/tests/schema.rs`, `core/engine/tests/origin_and_time.rs`, `core/engine/tests/image_records.rs`, `CLAUDE.md`, `docs/adr/README.md`
- Create: the new repository ADR under `docs/adr/` (Shared contract)

---

## Slice 3 — Cedar admits a program only when the operator signed it

Issue: #590 · Depends on: Slice 2 · Stories: S-02 · Map: Set up and admit

### Outcome

`Engine::admit_program(program, may_touch)` returns `Admitted`, `Unsigned` or `Forbidden(reason)`. It asks Cedar about the new `run_program` action and about each effect kind. A new baseline rule forbids an unsigned program even under an operator policy that permits everything, and the policy proof shows it.

### Acceptance

- **S-02.1** (policy side): a standing program whose effect kinds the policy allows is `Admitted` (S-02.1.e1 at the unit level).
- **S-02.2** (policy side): a program with no standing decision is `Unsigned` (S-02.2.e1 at the unit level).
- **S-02.4** (policy side): a forbidden `may_touch` kind gives `Forbidden(os.policy_forbids)`. An empty `may_touch` asks about no kind (S-02.4.e1, S-02.4.e2 at the unit level).
- **S-02.5**
- **S-02.6** (policy side): no fact about who wrote the data records exists or is asked (S-02.6.e1 at the unit level).
- **S-02.7**
- **3.1** `Action::ALL` has 14 actions and `Action::DECISIONS` has 2, `RunProgram` added to it (C15). The schema-equality test (`core/policy/tests/shipped.rs:114`) passes.
- **3.2** Every existing policy and engine test gives the same decision as before. No request other than `run_program` changes (prd Assumptions, Cedar schema row).
- **3.3** `permissions_for` refuses `RunProgram` in the same way it refuses `ReleaseIssue` (`core/hyalos/src/github.rs:102`).
- **3.4** Given policies that do not load, when `admit_program` runs, then it returns `Forbidden(os.policy_unavailable)` and writes nothing, and the run (Slice 6) ends the job `failed os.policy_unavailable` (C16 Errors, C18).

### Contracts

- C15 Cedar `run_program` (`design.md` §2, Events, types and policy).
- C16 `admit_program`. It writes nothing.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if admission needs a new field in `Facts`, or changes the decision of any existing request (C15 Invariants; prd Assumptions).
- Stop if the baseline rule cannot be proved under the permit-all policy (`design.md` §8 P7).
- Stop if this slice's measured counted lines, plus the estimates of the slices not yet merged, would pass 1,000 net (Shared contract; `design.md` §8 P2).

### Verify

```bash
cargo test -p hyalos-policy --locked
HYALOS_REQUIRE_CVC5=1 cargo test -p hyalos-policy-proof --locked
cargo test -p hyalos-engine --locked engine_s_02
cargo test -p hyalos-policy -p hyalos-engine --locked engine_3_
cargo test -p hyalos --locked engine_3_3
cargo test -p hyalos-types --locked --test manifest
git diff --exit-code "$(git merge-base HEAD origin/main)" -- core/types/tests/manifest.rs core/types/src/manifest.rs
cargo test --workspace --locked
cargo xtask lines
```

1. Exit 0. This includes the set test at `core/policy/tests/shipped.rs:114`.
2. Exit 0, with `CVC5` pointing at a cvc5 binary, as CI's `policy-proofs` job sets it; without one the test fails, as it should (`crates/policy-proof/tests/proofs.rs:12`) (`.github/workflows/ci.yml:457-469`). The new property holds for `baseline.program_needs_signature` (S-02.5.e1, proof level).
3. Exit 0, and at least one test runs for each of S-02.1, S-02.2, S-02.4, S-02.5 and S-02.6.
4. Exit 0, and at least one test runs for each of 3.1, 3.2 and 3.4.
5. Exit 0, and at least one test runs.
6. Exit 0 (S-02.7.e1).
7. No output (S-02.7).
8. Exit 0.
9. Exit 0. `trusted core:` is at or below 28,894.

### Pattern to follow

- `Engine::release_issue_by_policy` (`core/engine/src/engine.rs:932`): a standing fact, then `judge_request`.
- `Action` and `DECISIONS` (`core/policy/src/shipped.rs:27-62`), and the schema action (`core/policy/policies/schema.cedarschema:77`).
- Baseline rules (`core/policy/policies/baseline.cedar:27-34`).
- Proof properties (`crates/policy-proof/src/lib.rs:24`) and their test (`crates/policy-proof/tests/proofs.rs:21`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add the `RunProgram` action to `Action::ALL` and `Action::DECISIONS`, its schema entry and the baseline rule, and add the `permissions_for` arm.
2. Add the proof property.
3. Add `admit_program`, and unit tests over a standing, unsigned, revoked and forbidden program, under a permit-all policy.

### Files

- Modify: `core/policy/src/shipped.rs`, `core/policy/policies/schema.cedarschema`, `core/policy/policies/baseline.cedar`, `core/policy/tests/shipped.rs`, `crates/policy-proof/src/lib.rs`, `crates/policy-proof/tests/proofs.rs` (its `rules.len()` of 6 becomes 7, `:75`), `core/engine/src/engine.rs`, `core/hyalos/src/github.rs`, `docs/adr/README.md`, `CLAUDE.md`
- Create: the repository ADR (Shared contract)

---

## Slice 4 — hyalOS is set up in v1's config directory

Issue: #591 · Depends on: Slice 2 · Stories: S-09 · Map: Set up and admit

### Outcome

The operator writes `<config>/hyalos-os/settings`, and the engine loads it or refuses it with a reason code that never echoes a value. `hyalos os ledger init` creates the hyalOS ledger key once, in `<config>/hyalos-ledger`. `hyalos os ledger public` prints the key's public half.

### Acceptance

- **S-09.1** (settings side): the settings file has exactly C6's four keys and holds no secret. A credential-like line is refused (S-09.1.e2). An `install` directory or binary that is group-writable or other-writable, or that has the wrong owner, is refused (4.4).
- **S-09.2**
- **4.1** Given a non-empty `<config>/hyalos-ledger`, when `hyalos os ledger init` runs, then it is refused (ADR-009, Consequences).
- **4.2** `hyalos os ledger init` and `hyalos os ledger public` write no event (C5 Invariants).
- **4.3** Given `ledger-init` run by the engine, when it starts, then it has a cleared environment with `PATH=/usr/bin:/bin` and starts from the install directory, never from `PATH` (C19; ADR-006).
- **4.4** Given an `install` directory, or a binary in it, that is group-writable, other-writable, or owned by neither the engine's user nor root (C6), when any `hyalos os` command would start it, then it is refused `os.install_unsafe` and nothing starts; a root-owned install that is not writable by others is accepted. The test makes the two writable cases in a temporary directory; the owner case runs the check's function on a stated owner id, since a test that is not root cannot make a file another user owns.

### Contracts

- C5 `hyalos os ledger init` and `hyalos os ledger public` (`design.md` §2, Commands).
- C6 settings file, and C7 store layout path resolution (`design.md` §2, Setup and store). Slice 8 parses `bindings`.
- C19 `task-kernel ledger-init` and `ledger-public` (`design.md` §2, Process boundaries).
- C18: `os.not_set_up`, `os.settings_invalid`, `os.notary_unset`, `os.install_unsafe`, `os.ledger_unsafe`, `os.helper_timeout`, `os.helper_failed`, `os.ledger_exists`, `os.ledger_missing`. Slice 4's loader emits these; Slice 6's preflight calls it.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if `task-kernel`'s hand-run ledger key creation (`hyalos-os/monitor/src/ledger.rs:42-45`) would have to behave differently (S-09.4). Adding a path-taking open beside it, as the Files list's change to `ledger.rs` does, is expected.
- Stop if the settings loader would need a key beyond C6's four (C6; `design.md` Modifier: public-api, Versioning).
- Stop if this slice's measured counted lines, plus the estimates of the slices not yet merged, would pass 1,000 net (Shared contract; `design.md` §8 P2).

### Verify

```bash
cargo test -p hyalos --locked engine_s_09
cargo test -p hyalos --locked engine_4_
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches engine_s_09_2
cargo test --workspace --locked
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
cargo xtask lines
```

1. Exit 0, and at least one test runs for each of S-09.1.e2, S-09.2.e1 and S-09.2.e2.
2. Exit 0, and at least one test runs for each of 4.1 to 4.4.
3. Exit 0: `ledger-init` makes `ledger-key.pem` (mode 600) and `ledger/`, and refuses a second run. `ledger-public` prints a PEM public key.
4. Exit 0.
5. Exit 0, with no test skipped under CI's variables.
6. Exit 0. `trusted core:` is at or below 29,044, and `hyalOS:` is at or below 12,000.

Dry run (S-09.2): in a temporary `<config>`, run `hyalos os ledger init` twice and `hyalos os ledger public` once. The second `init` exits 1 with `os.ledger_exists`, and `public` prints one PEM block.

### Pattern to follow

- The monitor's `installed` ownership and mode check (`hyalos-os/monitor/src/bindings.rs:119-123`), applied to `install` and its binaries.
- v1's config directory paths (`core/hyalos/src/paths.rs:5-22`).
- A `hyalos` subcommand dispatch (`core/hyalos/src/main.rs:34`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add `ledger-init` and `ledger-public` to `task-kernel`, with hyalOS tests.
2. Add `core/hyalos/src/os_settings.rs`: C6 parsing and checks, and C7 path resolution.
3. Create the stub install directory fixture (Shared contract) and `core/hyalos/src/os_launch.rs` with one function that starts an install binary with a cleared environment and `PATH=/usr/bin:/bin`. Slice 6 extends it for `live`.
4. Add `os ledger init` and `os ledger public` to `os_cmd.rs`, starting `task-kernel` through `os_launch`.

### Files

- Create: `core/hyalos/src/os_settings.rs`, `core/hyalos/src/os_launch.rs`, `core/hyalos/tests/os_setup.rs`, `core/hyalos/tests/os_fixture/mod.rs`, the repository ADR (Shared contract)
- Modify: `core/hyalos/src/os_cmd.rs`, `core/hyalos/src/lib.rs`, `hyalos-os/monitor/src/main.rs`, `hyalos-os/monitor/src/ledger.rs`, a hyalOS test for `ledger-init` and `ledger-public` under `hyalos-os/monitor/tests/`, `docs/adr/README.md`, `CLAUDE.md`

---

## Slice 5 — The monitor and attest take engine paths and descriptors, and hand runs are unchanged

Issue: #592 · Depends on: Slice 4 · Stories: S-03, S-04, S-09 · Map: Hand over credentials

### Outcome

The monitor and `attest` accept `HYALOS_LEDGER_DIR` and the `HYALOS_*_FD` variables, which this slice's tests set by hand; the engine sets them in Slices 6 and 8. The monitor then uses that ledger directory and forwards the bindings, effect, model and transport descriptors unread. `attest` reads the model credential and the transport key from descriptors, and gains a `pinned` check mode. With none of these variables set, the monitor, `attest` and the tools behave exactly as today.

### Acceptance

- **S-03.6** (hyalOS side): the effect tool reads its credential on descriptor 3, and the monitor never reads it (S-03.6.e2): the stub tool records `pos:` from `/proc/self/fdinfo/3` before its first read, and it is 0; the stub `attest` records `pos:` for each descriptor it inherits for the model credential and the transport key before its first read, and each is 0; and the lines this slice adds to `live.rs`, `main.rs` and `bindings.rs` show no read of a `HYALOS_*_FD` descriptor other than the bindings one (Verify command 9).
- **S-04.1** (hyalOS side): in engine mode, `attest` uses the model credential from its descriptor and never opens `~/.config/hyalos-spike/anthropic.key` (S-04.1.e1): the test runs `attest` with a fresh `HOME`, and a test thread blocks in `open(O_WRONLY)` on a FIFO placed at `$HOME/.config/hyalos-spike/anthropic.key`; the kernel wakes a writer blocked in `open` whenever any reader opens the FIFO, however briefly, so the thread returning before the run ends fails the test, and the test then unblocks it by opening the FIFO for reading itself.
- **S-04.2** (hyalOS side): `attest ask` gets no credential bytes in its environment or argument list, and `HYALOS_OPERATOR_TRANSPORT_KEY` is not used in engine mode (S-04.2.e1).
- **S-04.3** (hyalOS side): `attest pinned` applies `credential()`'s parse to standard input (C19), so a 107-byte key followed by a newline exits 1, and it exits 1 for an `sk-ant-api` key or a length outside 106 and 108, prints nothing, and contacts no network (S-04.3.e1, S-04.3.e2 at `attest`): the test points `HYALOS_NOTARY_ADDRESS` at a `TcpListener` it owns and asserts no connection was accepted, and `pinned` returns before any network code is reached.
- **S-04.6** (hyalOS side): the transport key reaches `attest` on a descriptor, and `~/.config/hyalos-spike/` is not opened (S-04.6.e1): the same FIFO probe sits at the transport key's old path under a fresh `HOME`.
- **S-09.4**
- **5.1** Given a `HYALOS_*_FD` that names a descriptor that is not open, or that is not a regular file, when the monitor starts, then it refuses with exit 1 (C9 Errors).
- **5.2** Given the descriptors the `HYALOS_*_FD` variables name, when the monitor starts the machine runner or `openssl`, then neither of them inherits one: `FD_CLOEXEC` is set first (C9 Invariants). Every new `unsafe` call is in `monitor/src/live.rs`; `live.rs` adopts each named descriptor as a `File` and other files take that `File`, and `UNSAFE_FILES` is unchanged.
- **5.3** Given `HYALOS_LEDGER_DIR`, when the monitor runs, then it uses `<dir>/ledger-key.pem` and `<dir>/ledger`, never makes a key, and never reads `HOME` (C9 Invariants; ADR-009). Its tests reach the ledger's open and stop before the public log, as `hyalos-os/monitor/src/live_tests.rs:1454` does, so they need no network.
- **5.4** Given `HYALOS_LEDGER_DIR`, when the monitor starts, then it calls `setsid` first and exits 1 if that fails, and it closes every descriptor above 2 that no `HYALOS_*_FD` names (C9 Invariants). The `setsid` call is in `monitor/src/live.rs`, and `cargo xtask hyalos-unsafe` passes with `UNSAFE_FILES` unchanged. Its tests live in `live.rs`'s own test section (lines there are allowed in Verify command 9's output, each listed in the progress file), which may use `libc` to make an inheritable descriptor, and a test makes `setsid` fail by starting the monitor with `Command::process_group(0)`, so it is a group leader.
- **5.5** Given `HYALOS_EFFECT_FD` and a bindings line naming a credential path, when the monitor runs its effect, then it never opens that path: a test thread blocks in `open(O_WRONLY)` on a FIFO placed at that path; the kernel wakes a writer blocked in `open` whenever any reader opens the FIFO, however briefly, so the thread returning before the run ends fails the test, and the test then unblocks it by opening the FIFO for reading itself (C9 Invariants; ADR-011).
- **5.6** Given `HYALOS_LEDGER_DIR`, when the monitor makes its attested-call settings, then it takes the notary address, the two notary public values and the authorisation from its environment and forwards the transport key on `HYALOS_TRANSPORT_FD` to `attest ask` unread (C9), and does not require `HYALOS_OPERATOR_TRANSPORT_KEY` (today `Attest::from_env` requires all five names, `hyalos-os/monitor/src/live.rs:76-110`); a hand run keeps the five-name check.

### Contracts

- C9 Monitor forwards descriptors (`design.md` §2, Process boundaries).
- C19 `attest pinned` (`design.md` §2, Process boundaries).
- No trusted-core change.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if any secret-bearing environment variable would still be read in engine mode, including `HYALOS_OPERATOR_TRANSPORT_KEY` as a path (`design.md` §8 P3).
- Stop if the committed advisory record no longer replays `replay identical`, or if a hand run with no engine variables stops using today's `~/.config/hyalos-spike/` defaults (S-09.4; R12).
- Stop if the record format, the task identity or the authorisation rule would change (prd Non-goals).
- Stop if `cargo xtask lines` prints `hyalOS:` above 12,000 (S-08.1).

### Verify

```bash
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches engine_s_0
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches engine_5_
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features test-trust --test advisories_evidence
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches -- -D warnings
cargo xtask lines
git diff "$(git merge-base HEAD origin/main)" -- hyalos-os/monitor/src/live.rs hyalos-os/monitor/src/main.rs hyalos-os/monitor/src/bindings.rs | grep -nE '^\+.*(pread|read_at|read_exact_at|read_to|read_exact\(|\.read\(|read_line|BufReader|fs::read|io::copy|/proc/self/fd|/dev/fd|from_raw_fd)'
```

1. Exit 0, and at least one test runs for each of S-03.6.e2, S-04.1.e1, S-04.2.e1, S-04.3.e1, S-04.3.e2, S-04.6.e1, S-09.4.e1 and S-09.4.e2.
2. Exit 0, and at least one test runs for each of 5.1 to 5.6.
3. Exit 0: the `advisories_evidence` tests replay and audit the connectors pack's committed record with no engine variable set (`hyalos-os/monitor/tests/advisories_evidence.rs:117`), and one changed byte fails both (S-09.4.e1).
4. Exit 0. With `HYALOS_REQUIRE_KVM`, `_LANDLOCK` and `_CORE_FILE` set to 1, no test is skipped.
5. Exit 0.
6. Exit 0.
7. Exit 0.
8. Exit 0. `trusted core:` is unchanged, and `hyalOS:` is at or below 12,000.
9. It exits 0 or 1 (1 is no match). Every line it prints is an added line in `live.rs` that adopts a named descriptor (5.2), an added line in `live.rs`'s test section (5.4), or an added line that reads the bindings descriptor (`HYALOS_BINDINGS_FD`), and each is listed in the progress file; any other printed line fails the slice. The `pos:` checks in S-03.6 are the runtime proof for the model and transport descriptors (S-03.6). Lines already on `origin/main` are not compared.

### Pattern to follow

- `hand_over` and `run_tool` (`hyalos-os/monitor/src/live.rs:200`, `:226`), and the tool's `credential` reader (`hyalos-os/connect/src/lib.rs:55-76`).
- `attest`'s credential loading (`hyalos-os/attest/src/main.rs:174-199`) and `pinned_credential` (`hyalos-os/attest/src/lib.rs:483-494`).
- The notary settings and `Attest::from_env` (`hyalos-os/monitor/src/live.rs:76-110`).
- A local notary in tests (`hyalos-os/monitor/src/forgery_tests.rs`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add `HYALOS_LEDGER_DIR` handling to the ledger open path.
2. Add the descriptor variables: check each descriptor, set `FD_CLOEXEC`, read bindings from the bindings descriptor, and pass descriptors to the effect tool and to `attest ask` as C9 says. With `HYALOS_EFFECT_FD` set, `bindings::prepare` adopts that descriptor as the credential's `File` without reading it and skips its `open(&binding.path, 0)` (`hyalos-os/monitor/src/bindings.rs:154`), so 5.5 holds; a hand run keeps that open.
3. Add descriptor reading and the `pinned` mode to `attest`.
4. Add hand-run default tests and run the full hyalOS suite.

### Files

- Modify: `hyalos-os/monitor/src/main.rs`, `hyalos-os/monitor/src/live.rs`, `hyalos-os/monitor/src/ledger.rs`, `hyalos-os/monitor/src/bindings.rs`, `hyalos-os/attest/src/main.rs`
- Create or modify: tests in `hyalos-os/monitor/src/live.rs` (its test section, for 5.2 and 5.4), `hyalos-os/monitor/src/live_tests.rs`, `hyalos-os/monitor/src/bindings_tests.rs` and `hyalos-os/attest/tests/`

---

## Slice 6 — The engine runs a hyalOS task as a step and links its record

Issue: #593 · Depends on: Slice 1, Slice 2, Slice 3, Slice 4, Slice 5 · Stories: S-01, S-02, S-04, S-05, S-06, S-07, S-09 · Map: Run and track the step, Link the record, Keep v1 and the budget whole

### Outcome

`hyalos os run <guest> <inputs> --authorisation <id> [--minutes <n>]` first refuses a host that is not set up, before writing anything. Otherwise it writes `task.created` and a `job.started` with substrate `hyalos` and tier `descriptor_held`. It then admits the program, holds it, or refuses it. An admitted program's monitor starts from the install directory with C8's environment. The job ends according to the monitor's exit, `record.linked` is written when a readable record exists (ADR-013), and `task.completed` follows in the same write (C16). In this slice, a program that needs a credential fails closed. Slice 8 adds the credential handoff.

### Acceptance

- **S-01.1** (run side): a signed program that needs no credential runs as a hyalOS step. S-01.1.e1, the advisory-triage program, needs its kind `1` credential and is Slice 8's.
- **S-01.2**
- **S-01.3**
- **S-01.7**
- **S-01.8**
- **S-01.9** (exit side): `held` only for an unsigned program. Any non-zero exit gives `os.monitor_failed`, and a signal the engine did not send gives `os.monitor_signalled`. The monitor's text is never parsed (S-01.9.e1, S-01.9.e2).
- **S-02.1** (run side): an admitted program whose `may_touch` is empty and `questions` 0 has its monitor started. S-02.1.e1, whose program needs its kind `1` credential, is Slice 8's.
- **S-02.2** (run side): an unsigned program's monitor does not start. The job ends `held os.program_unsigned` through `Gate::Manifest`, with the program digest as the hold's inputs (S-02.2.e1; ADR-010).
- **S-02.3** (run side): a program digest that differs from the signed one is held, and fresh data records under a signed program are admitted (S-02.3.e1, S-02.3.e2).
- **S-02.4** (run side): a forbidden kind ends the job `failed os.policy_forbids`, and the monitor never starts (S-02.4.e1, S-02.4.e2). A job whose policies do not load ends `failed os.policy_unavailable` the same way (3.4), shown by the test `engine_s_02_4_policy_unavailable`.
- **S-02.6** (run side): a signed, credential-free program over stranger-written records is admitted. S-02.6.e1 is Slice 8's, for the same reason.
- **S-02.9** (run side): after `os sign`, the run is admitted. After `os revoke`, it is held (S-02.9.e1, S-02.9.e2).
- **S-04.4**
- **S-04.6** (settings side): the notary's address and public keys reach the monitor from C6. Missing notary settings are refused before `task.created` (S-04.6.e2).
- **S-05.1**
- **S-05.2** (input side): a canary in the inputs is nowhere in `events.db` (S-05.2.e1).
- **S-05.7**
- **S-05.8**
- **S-06.1**
- **S-06.2**
- **S-06.3**
- **S-07.3** (engine side): a stub that exits 1 with no record ends the job `failed`, writes no link, and `task.completed` does not claim success.
- **S-07.5** (run side): the authorisation identifier is an argument and reaches the monitor only as `HYALOS_NOTARY_AUTHORISATION` (C3, C8).
- **S-09.1** (start side): the monitor starts from the install directory, never from `PATH`, with `PATH=/usr/bin:/bin` (S-09.1.e1).
- **6.1** Given an admitted program whose `may_touch` names a kind, or whose `questions` is above 0, when the step reaches credential opening, then it ends `failed` with `os.effect_credential_missing` or `os.model_credential_missing` before the monitor starts. Slice 8 replaces this with the handoff.
- **6.2** Given a run, when the facts are read, then the guest and the inputs have already been copied, mode 600, into `<data>/hyalos-os/staging/`, which is renamed to the run directory `<data>/hyalos-os/runs/<job id>/` right after `job.started` and before the monitor starts (C3). The monitor is given those copies and nothing else (C3 Invariants; R3).
- **6.3** Given fact lines that differ from C10's five fixed forms, when the run starts, then it is refused `os.facts_unreadable` before `task.created` (C10; ADR-008).
- **6.4** Given a log that holds a hyalOS task, when `hyalos tasks`, `hyalos learnings` and `hyalos status` run, then each succeeds (R10).
- **6.5** A held run's output prints the program digest (`design.md` §8 P6).
- **6.6** The v1 task's `request` digest is the SHA-256 over the 19 bytes of the tag `hyalos.os-request/1`, then the hyalOS task identity's 32 raw bytes, then the program digest's 32 raw bytes (`design.md` §3). The test's expected value is a literal computed outside the function under test (`printf … | sha256sum`).
- **6.7** Given `--minutes 0`, `--minutes 1441` or a non-number, when `hyalos os run` parses it, then it exits 2 as a usage error and writes nothing (C3).
- **6.8** Given the engine's copy of `KINDS` (`[0, 1]`), when the test reads `hyalos-os/audit/src/contract.rs` and `hyalos-os/audit/src/record.rs` as text and resolves each name in the `pub const KINDS` line to its `pub const` value in `record.rs`, then the values are exactly the engine's; a kind added, removed or renumbered on either side fails it (C10).

### Contracts

- C3 `hyalos os run` (`design.md` §2, Commands), with `staging/` and the run directory but without the lock and the `job` marker. Both are Slice 7's.
- C8 Engine starts `task-kernel live` (`design.md` §2, Process boundaries), without the handed descriptors and the `HYALOS_*_FD` variables. Those are Slice 8's.
- C10 engine-side parsing, C13 and C16 used as Slice 2 and Slice 3 define them, C14b job fields.
- C18: group A codes except `os.busy` and `os.marker_unreadable` (Slice 7's); group B codes `os.run_dir_failed`, `os.record_unreadable`, `os.program_unsigned`, `os.policy_forbids`, `os.policy_unavailable`, `os.effect_credential_missing`, `os.model_credential_missing`, `os.monitor_start_failed`, `os.monitor_failed`, `os.monitor_signalled` and `os.ok`.
- `design.md` §4, hyalOS job state machine, and §5, Flow 3.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if the monitor would be given anything other than the copies the facts were read from (`design.md` §8 P9).
- Stop if `drive`, `fix_issue`, `Role`, `Manifest`, `WORKFLOW_VERSION` or `Substrate` would need to change (`design.md` §1, Shape).
- Stop if the engine would need to read the monitor's stdout or stderr, or copy any of its text into an event (C8, C13; ADR-004).
- Stop if holding an unsigned program would need a new `Gate` variant or a wire change (ADR-010).
- Stop if this slice's measured counted lines, plus the estimates of the slices not yet merged, would pass 1,000 net (Shared contract; `design.md` §8 P2).

### Verify

```bash
cargo test -p hyalos --locked engine_s_01
cargo test -p hyalos --locked engine_s_02
cargo test -p hyalos --locked engine_s_04
cargo test -p hyalos --locked engine_s_05
cargo test -p hyalos --locked engine_s_06
cargo test -p hyalos --locked engine_s_07
cargo test -p hyalos --locked engine_s_09_1
cargo test -p hyalos --locked engine_6_
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo xtask layout
cargo xtask lines
git diff --exit-code "$(git merge-base HEAD origin/main)" -- core/hyalos/src/run_cmd/drive.rs core/hyalos/src/run_cmd/actor.rs core/hyalos/src/run_cmd/step.rs core/hyalos/src/workflow_run.rs core/hyalos/src/draft.rs core/hyalos/tests ':!core/hyalos/tests/os_*'
```

1. Exit 0, and at least one test runs for each of S-01.2.e1, S-01.3.e1, S-01.3.e2, S-01.7.e1, S-01.7.e2, S-01.8.e1, S-01.8.e2, S-01.9.e1 and S-01.9.e2.
2. Exit 0, and at least one test runs for each of S-02.2.e1, S-02.3.e1, S-02.3.e2, S-02.4.e1, S-02.4.e2, S-02.9.e1 and S-02.9.e2.
3. Exit 0. S-04.4.e1 holds, S-04.4.e2 holds (`drive` still writes `BrokerHeld`), and S-04.6.e2 holds.
4. Exit 0. S-05.1.e1's record hash is compared with a literal from `sha256sum` of the stub's fixed record bytes, not with the engine's own hash. After the run returns and the log is closed, a byte search of `events.db`, `events.db-wal` and `events.db-shm` finds no `CANARY-7f3a` (S-05.2.e1). The same search finds the run's job id in those files (the search covers the WAL) and the canary in the run directory's inputs copy, so it is not vacuous. S-05.1.e1, S-05.7.e1, S-05.8.e1 and S-05.8.e2 hold.
5. Exit 0. The existing `fix_issue`, actor and workflow tests pass unchanged, plus one run with no C6 file and no KVM device (S-06.1.e1, S-06.3.e1, S-06.3.e2). S-06.2.e1 is proven by CI's microVM job running the existing substrate tests with `HYALOS_REQUIRE_MICROVM=1` (Verify rule 3), recorded with the CI run's link; Verify rule 1 exempts it, because those tests keep their names.
6. Exit 0: S-07.3.e1 at the engine level.
7. Exit 0: S-09.1.e1. The first, second and sixth lines of the command block also each run at least one test for S-01.1, for S-02.1 and S-02.6, and for S-07.5 (run side), each with a signed program that needs no credential (Verify rule 1).
8. Exit 0, and at least one test runs for each of 6.1 to 6.8.
9. Exit 0. The run includes the CI split of `-p hyalos` and `--workspace --exclude hyalos` (`.github/workflows/ci.yml:136-139`).
10. Exit 0.
11. Exit 0: no new `core/` crate and no new edge.
12. Exit 0. `trusted core:` is at or below 29,254, and every `part` line is within its budget.
13. No output: `drive`, `fix_issue`'s workflow and every existing test are unchanged (S-06.1 to S-06.3).

Dry run (S-01.1, S-01.2, S-05.1, S-07.3): with the stub install directory and a signed program, run `hyalos os run` once with the scenario "exit 0 with record" and once with "exit 1 with no record" (Verify rule 7: the test of the same Ids with `-- --nocapture`). The test then prints each event of the log in order, read through `hyalos-log` as the `core/hyalos/tests/` files do (`hyalos log` has no list mode). The first run shows `task.created`, `job.started`, `job.ended succeeded`, `record.linked` and `task.completed`, in that order. The second run shows `job.ended failed os.monitor_failed` and no `record.linked`.

### Pattern to follow

- The shape of `end` and `complete` (`core/hyalos/src/run_cmd/drive.rs:248-283`, `:348-360`), not their use: `job_started` (`:229-244`) writes `BrokerHeld` and `typed_step` (`core/hyalos/src/run_cmd/step.rs:9`) is a broker-answered job, so this slice writes through C16's `start_os_job` and `end_os_job` instead.
- `Stamps` (`core/hyalos/src/run_cmd/mod.rs:383`), `Failure::new` (`core/hyalos/src/run_cmd/mod.rs:405-411`) and `Ended` (`core/hyalos/src/run_cmd/report.rs:6`).
- A hold through a gate: `Engine::rule_gate` (`core/engine/src/engine.rs:668`), as `hold_lost` uses it (`core/hyalos/src/run_cmd/actor.rs:354`).
- Starting an owned child with a cleared environment: `BrokerProcess::launch_confined` (`core/hyalos/src/launch.rs:154-205`), except its `.process_group(0)` at `:203`, which C8 forbids so that the monitor's `setsid` succeeds.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Extend the stub install directory fixture (Shared contract) with `task`, `live` and the other stubs.
2. Add the preflight checks (group A) and the run-directory copies, then C10 parsing.
3. Extend `core/hyalos/src/os_launch.rs` with C8's environment and working directory. The monitor makes its own session (C9, Slice 5).
4. Add `core/hyalos/src/run_cmd/os.rs`: the events, admission branching, credential refusal (6.1), wait, record hash, and `end_os_job`, which writes `task.completed` in the same write (C16).
5. Add `os run` to `os_cmd.rs`.
6. Add the R10 test, then run the whole workspace.

### Files

- Create: `core/hyalos/src/run_cmd/os.rs`, `core/hyalos/tests/os_run.rs`, `core/hyalos/tests/os_tier.rs` (S-04.4.e2: a `drive` job still writes `BrokerHeld`)
- Modify: `core/hyalos/tests/os_fixture/mod.rs`, `core/hyalos/src/os_launch.rs`, `core/hyalos/src/os_cmd.rs`, `core/hyalos/src/os_settings.rs`, `core/hyalos/src/run_cmd/mod.rs`, `core/hyalos/src/lib.rs`

---

## Slice 7 — A hyalOS step always ends: deadline, interrupt, sweep and restart

Issue: #594 · Depends on: Slice 6 · Stories: S-01 · Map: Run and track the step

### Outcome

A running hyalOS step is stopped at the run's deadline, measured on the monotonic clock, and ends `deadline_exceeded`. On an operator interrupt it is stopped and ends `failed run.interrupted`. After every end, no process from the monitor's session survives. Only one `hyalos os run` holds the ledger at a time. A job left without an ending by a killed engine is ended `failed engine.restarted` on the next run.

### Acceptance

- **S-01.4**
- **S-01.5**
- **S-01.9** (deadline side): the deadline is measured on the engine's monotonic clock and gives `deadline_exceeded os.deadline`.
- **7.1** Given a stub tool that starts a grandchild in a process group of its own, when the step ends normally or at its deadline, then the grandchild is gone (R4).
- **7.2** Given one `hyalos os run` that holds the lock, when a second one starts, then it is refused `os.busy` before `task.created` (R9; C3 Invariants).
- **7.3** Given a marker `<data>/hyalos-os/job` (C3) that names a job that has not ended, when the next `hyalos os run` takes the lock, then, when the marker's boot id is today's, every process whose session id is the marker's pid and whose start time is not before the marker's, and the process whose pid and start time are the marker's own, is killed (R8), and that job ends `failed engine.restarted`, all before preflight. After a reboot nothing is killed. The run waits at most 5 seconds (a `Duration` parameter, R8) for those processes to go; if one remains, the run is refused `os.busy` and the marker is kept, so the job is not ended yet (R8). Every job in `os_jobs` with no `job.ended`, marker or not, is also ended `failed engine.restarted`, after every process whose working directory is its run directory, and that leads its own session with no controlling terminal, as the monitor does after `setsid`, is killed with its session (R8); an operator's shell in that directory has a terminal and is left alone. A marker that does not parse refuses `os.marker_unreadable`; one naming an ended job is removed. The ended job gets no link, and its task is completed as any failed job's is (R8).
- **7.4** Given a run whose injected monotonic clock stands still and a stub that sleeps 5 seconds under a 2-second deadline, when the stub exits 0, then the job ends `succeeded`: the deadline is read from that clock alone, never from `Stamps` or the wall clock (S-01.9).

### Contracts

- `design.md` §5, Flow 4: `SIGTERM` to the monitor's pid and to the group whose id is that pid (never the engine's own group), wait 5 s, `SIGKILL` to both, then `SIGKILL` to every process in the session whose start time is not before the monitor's.
- C3 lock invariant and the marker's contents (`design.md` §2, Commands), and R8 (`design.md` §7).
- C18: `os.deadline`, `run.interrupted`, `engine.restarted`, `os.busy`, `os.marker_unreadable`.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if a hyalOS tool or `attest` calls `setsid`, which would let it escape the session sweep (R4; `hyalos-os/monitor/src/live.rs:249`).
- Stop if interrupt handling would change how a v1 job's interrupt ends (ADR-010; `core/hyalos/src/interrupt.rs:19-26`).
- Stop if this slice's measured counted lines, plus the estimates of the slices not yet merged, would pass 1,000 net (Shared contract; `design.md` §8 P2).

### Verify

```bash
cargo test -p hyalos --locked engine_s_01_4
cargo test -p hyalos --locked engine_s_01_5
cargo test -p hyalos --locked engine_s_01_9
cargo test -p hyalos --locked engine_7_
cargo test --workspace --locked
cargo xtask lines
test -f core/hyalos/src/run_cmd/os.rs && grep -q 'Instant::now' core/hyalos/src/run_cmd/os.rs && ! grep -nE 'SystemTime|elapsed_wall' core/hyalos/src/run_cmd/os.rs core/hyalos/src/os_launch.rs
```

1. Exit 0: S-01.4.e1. The stub's session is stopped, and the job ends `failed run.interrupted`.
2. Exit 0: S-01.5.e1. The monitor, the runner stand-in and the tools are stopped, and the job ends `deadline_exceeded`.
3. Exit 0: the deadline side of S-01.9.
4. Exit 0, and at least one test runs for each of 7.1, 7.2, 7.3 and 7.4, including a 7.3 case whose leftover is a zombie: the test starts a process in a session of its own and does not reap it, so `SIGKILL` cannot remove it from `/proc`, and the run gives `os.busy` after the wait (5 seconds, a `Duration` parameter the test shortens, R8) with the marker kept.
5. Exit 0.
6. Exit 0. `trusted core:` is at or below 29,339.
7. Exit 0 and no output: the file exists, the deadline loop uses `std::time::Instant` (S-01.9, monotonic), and the S-01.5.e1 test also runs the loop through a step whose deadline passes while the stub sleeps, so a loop that counted sleeps would still have to end within one poll of 2 seconds, and no `SystemTime` appears in the step's code. Event stamps still come from `Stamps` (`core/hyalos/src/run_cmd/mod.rs:383`), which is not the deadline.

Dry run (S-01.5, 7.1): use a stub scenario that sleeps past the fixture's 2-second deadline (Verify rule 7) and has a grandchild in a new group. After the run, `job.ended` reads `deadline_exceeded os.deadline`, and no process whose session id is the stub's pid remains in `/proc`.

### Pattern to follow

- The interrupt test harness (`core/hyalos/tests/run_interrupt.rs:75-93`) and `Interrupt` (`core/hyalos/src/interrupt.rs:17-28`).
- Process groups in the monitor (`hyalos-os/monitor/src/live.rs:245-249`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Replace the blocking wait with a 100 ms poll on the monotonic clock that also checks the interrupt.
2. Add the stop sequence and the session sweep, and run the sweep after every exit too, with the same start-time guard.
3. Add the exclusive lock on `<config>/hyalos-ledger` with `std::fs::File::try_lock` on the directory opened read-only (stable in the pinned toolchain, so no `rustix` feature; a held lock refuses `os.busy` at once, 7.2) and the `job` marker with restart handling.

### Files

- Modify: `core/hyalos/tests/os_fixture/mod.rs`, `core/hyalos/src/run_cmd/os.rs`, `core/hyalos/src/os_launch.rs`, `core/hyalos/tests/os_run.rs`

---

## Slice 8 — The step's credentials come from v1's store by descriptor

Issue: #595 · Depends on: Slice 5, Slice 6 · Stories: S-01, S-03, S-04, S-05 · Map: Hand over credentials

### Outcome

For an admitted program whose `may_touch` names a kind, the engine reads `<config>/hyalos-os/bindings` (with `may_touch` none it is not read, C8). It opens only the effect credential for the contract's one `may_touch` kind, and, when `questions` is above 0, the model credential and the transport key. It checks the model credential with `attest pinned`, then lets the monitor inherit the open descriptors, named by the `HYALOS_*_FD` variables (C8). A missing, unusable or refused credential ends the job `failed` with a reason code before the monitor starts.

### Acceptance

- **S-01.6**
- **S-03.1** (engine side): the kind's credential from v1's store reaches the monitor on its descriptor. Slice 10 proves the tool's post (S-03.1.e1 at the descriptor level).
- **S-03.2**
- **S-03.3**
- **S-03.4**
- **S-03.5**
- **S-03.6** (engine side): the engine opens each file and never reads it (the stub `task-kernel` records `pos:` from `/proc/self/fdinfo/<n>` for each handed credential descriptor, and each is 0; and the test watches each credential file with inotify for `IN_ACCESS`, through `rustix::fs::inotify`, while stubs of the test's own that read nothing run, in place of the fixture's recording stubs, and no event arrives, so a `pread`, a read through another open (C19's second open of `model.key` reads nothing) or any other read by the engine fails it; a positive control in the same test has a stub read one file and sees its event), and the monitor holds one descriptor per credential, the bindings descriptor holds only the admitted kind's bindings line, and the monitor's argument list and environment name no path into `<config>/hyalos-os/` (S-03.6.e1).
- **S-04.1** (engine side): `model.key` from `<config>/hyalos-os/` is the only model credential handed over.
- **S-04.2** (engine side): neither the monitor's nor `attest pinned`'s environment or argument list holds credential bytes.
- **S-04.3** (engine side): when `questions` is above 0, a credential that `attest pinned` refuses ends the job `failed os.model_credential_refused` before the monitor starts, so the notary is never contacted (S-04.3.e1, S-04.3.e2).
- **S-04.6** (engine side): `transport.key` is opened from v1's store and handed on the descriptor `HYALOS_TRANSPORT_FD` names.
- **S-04.7**
- **S-05.2** (destination and credential side): neither the webhook URL, the effect body nor any token is in `events.db` (S-05.2.e2).
- **S-01.1**, **S-02.1** and **S-02.6** (credential side): the advisory-triage program, `may_touch` `[1]`, signed, with its kind `1` credential in v1's store, is admitted and its monitor starts (S-01.1.e1, S-02.1.e1, S-02.6.e1).
- **8.1** Local criterion 6.1 is replaced: this slice rewrites Slice 6's 6.1 test as its 8.1 test, so Verify rule 1 no longer lists 6.1. A program with credentials in v1's store reaches the monitor.
- **8.2** Every descriptor the engine opens is `O_CLOEXEC`; `FD_CLOEXEC` is cleared only on the handed ones, only for the monitor's spawn, and `core/` gains no `unsafe` and no `pre_exec` (C8 Invariants; `Cargo.toml:13-14`). `attest pinned`, started while the credential descriptors are open, holds none of them but its standard input (the stub `attest` records `ls -l /proc/self/fd`). The `os_*.rs` tests that spawn take one shared `static` lock, so one test's cleared descriptors cannot reach another test's stub.
- **8.3** Given a step that ends, when the run returns, then the engine holds no credential descriptor (R6).

### Contracts

- C7 `bindings`, `model.key`, `transport.key` and effect credential files, with `os.bindings_unusable` for a `bindings` file that fails C18's `fstat` rule or is malformed as C7 defines it (structure only; a bad place is the monitor's `os.monitor_failed`), a path outside `<config>/hyalos-os/`, a path with `..`, or a kind with no line, and `*_unusable` for a file `O_NOFOLLOW` refuses (`design.md` §2, Setup and store; C8).
- C8 handed descriptors and the `HYALOS_*_FD` variables (`design.md` §2, Process boundaries).
- C19 `attest pinned`, started with a cleared environment and the model credential as standard input.
- C18: `os.bindings_unusable`, `os.effect_credential_missing`, `os.effect_credential_unusable`, `os.model_credential_missing`, `os.model_credential_unusable`, `os.model_credential_refused`, `os.transport_key_missing`, `os.transport_key_unusable`, and group B's `os.helper_timeout`, `os.helper_failed` for `attest pinned`.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if the engine would need to read a credential's bytes, rather than open it and `fstat` it (ADR-003; S-03.6).
- Stop if any credential would travel in an environment variable or an argument (S-01.6, S-04.2; `design.md` §8 P3).
- Stop if the bindings format would need to change from today's (`context.md` §3, "The operator's effect bindings").
- Stop if this slice's measured counted lines, plus the estimates of the slices not yet merged, would pass 1,000 net (Shared contract; `design.md` §8 P2).

### Verify

```bash
cargo test -p hyalos --locked engine_s_01_6
cargo test -p hyalos --locked engine_s_03
cargo test -p hyalos --locked engine_s_04
cargo test -p hyalos --locked engine_s_05_2
cargo test -p hyalos --locked engine_8_
cargo test --workspace --locked
cargo xtask docs
cargo xtask lines
```

1. Exit 0. The stub's recorded environment and `/proc/self/cmdline` hold no `TOKEN-KIND0-…` value and no exported Anthropic key (S-01.6.e1, S-01.6.e2).
2. Exit 0, and at least one test runs for each of S-03.1.e1 (descriptor level), S-03.2.e1, S-03.3.e1, S-03.3.e2, S-03.4.e1, S-03.5.e1 and S-03.6.e1.
3. Exit 0, and at least one test runs for each of S-04.1.e1 (engine side), S-04.6.e1 (engine side), S-04.2.e1, S-04.3.e1, S-04.3.e2, S-04.7.e1 and S-04.7.e2.
4. Exit 0: S-05.2.e2, by a byte search of `events.db`, `events.db-wal` and `events.db-shm`, after the log is closed, for the destination, the body and the token; the job id is found there as the positive control. The stub writes the body to the run directory, and the same search finds the destination in `bindings`, the body in the run directory and the token in its credential file, so it is not vacuous.
5. Exit 0, and at least one test runs for each of 8.1, 8.2 and 8.3. The S-01.1.e1, S-02.1.e1 and S-02.6.e1 tests run in command 6, and rule 1's listing names them.
6. Exit 0.
7. Exit 0.
8. Exit 0. `trusted core:` is at or below 29,409.

Dry run (S-03.2, S-03.6): with `may_touch` `[0]` and credentials for kinds 0 and 1 in `<config>/hyalos-os/`, the stub's `ls -l /proc/self/fd` shows the descriptor `HYALOS_EFFECT_FD` names on kind 0's file, the one `HYALOS_BINDINGS_FD` names on a `memfd` whose digest equals kind 0's bindings line, and no descriptor on kind 1's file or on `bindings` itself; its recorded argv and environment name no path into `<config>/hyalos-os/`.

### Pattern to follow

- The bindings format, its structure checks and its `fstat` checks (`hyalos-os/monitor/src/bindings.rs:68-90`, `:128-164`).
- Clearing `FD_CLOEXEC` with `rustix` in safe code; the monitor's `hand_over` (`hyalos-os/monitor/src/live.rs:200-224`) is the hyalOS side's model and stays there.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Parse `bindings` from `<config>/hyalos-os/`, refuse paths outside it, and copy the admitted kind's line, unchanged, into a sealed `memfd` for the bindings descriptor (ADR-011). Add `fs` to `rustix`'s features in `core/hyalos/Cargo.toml` for `memfd_create`.
2. Open the needed files `O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK` and check them with `fstat` (C8).
3. Run `attest pinned` on the model credential when `questions` is above 0, on its own open of `model.key`, separate from the one handed to the monitor (C19). A credential file that does not exist is that kind's `*_missing` code; any other open or `fstat` failure is `*_unusable`.
4. In `os_launch`, clear `FD_CLOEXEC` on the handed descriptors with `rustix::io::fcntl_setfd` just before the spawn, set the variables, and drop the engine's copies when the spawn returns, and on any error path before it.
5. Extend the stub fixture and add the tests.

### Files

- Modify: `core/hyalos/src/run_cmd/os.rs`, `core/hyalos/src/os_launch.rs`, `core/hyalos/src/os_settings.rs`, `core/hyalos/tests/os_run.rs`, `core/hyalos/tests/os_fixture/mod.rs`, `core/hyalos/Cargo.toml` (`rustix` `fs` feature), `docs/adr/README.md`, `CLAUDE.md`
- Create: the repository ADR (Shared contract)

---

## Slice 9 — Fetch the inputs and show the run

Issue: #596 · Depends on: Slice 6 · Stories: S-07 · Map: Use it end to end

### Outcome

`hyalos os fetch` runs the source connector from the install directory, writes the framed inputs, and prints the `task` identity that the customer authorises, plus the `program` digest. `hyalos os show <task>` prints each job's outcome, reason and tier, and its link, from the state the log rebuilds.

### Acceptance

- **S-07.4**
- **S-07.5** (fetch side): the fetch writes the inputs and prints the identity, the customer's identifier lets the run proceed (S-07.5.e1 at the engine level), and a record served on inputs one byte different from those authorised is refused by the audit against a local notary, whose ticket names the authorised task (S-07.5.e2 at the hyalOS level; restated by ADR-014, developer, 2026-12-05: the notary does not see the run's inputs, so it does not refuse before serving).
- **9.1** `hyalos os fetch` writes no event, opens no credential, and starts the connector with exactly C1's two-variable environment and no descriptors (C1 Invariants).
- **9.2** Connector exit 1 gives `os.fetch_failed`, exit 2 gives `os.fetch_empty`, and fact lines that do not parse give `os.facts_unreadable` (C1 Errors).
- **9.3** `hyalos os show` never opens the record, and for a held job it prints the program digest (C4; `design.md` §8 P6).
- **9.4** Given a stub connector that never exits, when `hyalos os fetch` passes its 300 seconds (the connector limit is a `Duration` parameter, C18, and the test passes 2 seconds), then the connector is killed and the command reports `os.fetch_failed`, never `os.helper_timeout` (C1).

### Contracts

- C1 `hyalos os fetch` and C4 `hyalos os show` (`design.md` §2, Commands).
- C18: `os.fetch_failed`, `os.fetch_empty`, `os.no_such_task`, and from C1 `os.settings_invalid`, `os.install_unsafe` and `os.helper_timeout`, `os.helper_failed`.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if the fetch would need a credential or a descriptor (C1 Invariants).
- Stop if `os show` would need to read the record or any task data (C4 Invariants; G4).
- Stop if an MCP tool would be added for either command (prd Non-goals, DN11).
- Stop if this slice's measured counted lines, plus the estimates of the slices not yet merged, would pass 1,000 net (Shared contract; `design.md` §8 P2).

### Verify

```bash
cargo test -p hyalos --locked engine_s_07
cargo test -p hyalos --locked engine_9_
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches engine_s_07_5
cargo test --workspace --locked
git diff --exit-code "$(git merge-base HEAD origin/main)" -- core/hyalos/src/mcp
cargo xtask lines
```

1. Exit 0, and at least one test runs for each of S-07.4.e1 (engine level) and S-07.5.e1 (engine level). The S-07.4.e1 test's expected record hash is a literal from `sha256sum` of the stub's fixed record bytes, never the engine's own hash helper.
2. Exit 0, and at least one test runs for each of 9.1 to 9.4.
3. Exit 0: S-07.5.e2 against a local notary (the audit's refusal, ADR-014).
4. Exit 0.
5. No output.
6. Exit 0. `trusted core:` is at or below 29,459.

### Pattern to follow

- The connector's usage (`hyalos-os/connect/src/bin/hyalos-source-osv.rs:2`) and the developer's earlier fetch (`docs/plans/hyalos-kernel-connectors/progress/slice-10.md:81`).
- A local notary in hyalOS tests (`hyalos-os/monitor/src/forgery_tests.rs`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add `os fetch`, reusing `os_launch` (Slice 4, extended in Slice 6) for the connector and `task-kernel task`, and the C10 parser.
2. Add `os show`, reading only the state.
3. Add the hyalOS integration test for S-07.5.e2.

### Files

- Modify: `core/hyalos/tests/os_fixture/mod.rs`, `core/hyalos/src/os_cmd.rs`, `core/hyalos/src/os_launch.rs` (the connector's environment and its 300-second limit, C1), `core/hyalos/tests/os_run.rs`
- Create or modify: a test under `hyalos-os/attest/tests/` or `hyalos-os/monitor/src/` for S-07.5.e2

---

## Slice 10 — The first joint use runs end to end on bot1

Issue: #597 · Depends on: Slice 1, Slice 7, Slice 8, Slice 9 · Stories: S-03, S-04, S-05, S-07, S-08, S-09 · Map: Use it end to end, Keep v1 and the budget whole

### Outcome

An operations page tells the operator how to move each `~/.config/hyalos-spike/` file into v1's config directory, and a security page states the new trust. On `bot1`, the developer then runs the OSV advisory-triage job from `hyalos` commands only, acting as the customer. Its record verifies and audits as passed, with or without `events.db`. Every CI command passes within both line budgets.

### Acceptance

- **S-03.1** (tool side): the effect tool posts with the credential it got from v1's store (S-03.1.e1, developer's run).
- **S-04.5** (developer's run, step 6)
- **S-05.6** (Verify 4, the `engine_s_05_6` test; developer's run, step 7)
- **S-07.1** (developer's run, step 4)
- **S-07.2** (developer's run, step 6)
- **S-07.3** (live side): with the notary stopped, no effect is sent and the job ends `failed`.
- **S-07.4** (live side): `os show`'s record hash equals the record file's (S-07.4.e1, developer's run).
- **S-07.5** (live side): the customer authorises the fetched task and the run proceeds (S-07.5.e1, developer's run).
- **S-07.6** (developer's run, step 2)
- **S-08.1** (Verify 2, `cargo xtask lines`)
- **S-08.2** (Verify 3, `cargo tree`)
- **S-08.3** (Verify 1, CI's commands)
- **S-08.4** (Verify 2, `cargo xtask lines`)
- **S-09.3** (Verify 6, a document check)
- **10.1** `docs/security/hyalos-engine-trust.md`, linked from `docs/security/threat-model.md`, states that the engine holds open secret descriptors from credential opening until the monitor's spawn returns, well within the life of a step that ADR-003 allows, and clears close-on-exec on them only for that spawn (R6, C8), that the public log (Sigstore Rekor) and the OpenTimestamps calendar compiled into the release build are trusted outside parties (`hyalos-os/monitor/src/ledger.rs:4`, `:27`), that the hyalOS install is trusted for admission (ADR-008), and that the monitor, `attest` and the effect tools run as the same user as the engine with no filesystem confinement, so a credential the contract does not grant is not handed over and never opened, but is not out of their reach by path; only the machine runner, which runs the guest, confines itself (S-03.2; confining the rest is a follow-up issue). `cargo xtask docs` passes.
- **10.2** The operations page shows a policy `permit` for `run_program` and the effect kind (R5), in the request shape C15 gives: principal any, action `run_program`, and a `when` on `resource.name` that allows `program` and `effect.1`. It gives the release build command for the install, with its own `--target-dir` and no `--features`, and says never to point `install` at `hyalos-os/target/release`, which the test commands build with test features (R7), to take `hyalos log backup` before the first run (`design.md` Modifier: data, Rollback), to check that the model credential is 106 or 108 bytes (R11), and that run directories under `<data>/hyalos-os/runs/` are kept until the operator removes them, and that after moving `bindings` the operator rewrites only the third field of each line to `<config>/hyalos-os/<the same file name>` (C7).
- **10.3** The Status line of parent ADR-003 reads "amended by `hyalos-kernel-engine` ADR-003" (in `docs/plans/hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md`, set by this pack's planning PR, which merges before any slice; pack ADR-003, Consequences), and the parent README's Retro gains a row saying v1's reader step was replaced as the first joint use by the advisory-triage job and deferred (pack ADR-001, Consequences).

### Contracts

None new. This slice runs C1 to C5 and C8 to C19 as Slices 1 to 9 built them (`design.md` §2), and documents C6 and C7 for the operator.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight).
- Stop if any engine-started process opens a path under `~/.config/hyalos-spike/` during the developer's run. Treat it as a stop and do not work around it (`design.md` §8 P5).
- Stop if any step would need an agent to read, print or move a credential. Moving files is the developer's step (S-09.3; `CLAUDE.md:19`).
- Stop if the operator's model credential is not 106 or 108 bytes. Report it to the developer, because ADR-0141 would need an amendment (R11; prd Assumptions).
- Stop if `cargo xtask lines` prints `trusted core:` above 29,594, or `hyalOS:` above 12,000 (S-08.1, S-08.4).

### Verify

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask layout
cargo xtask lines
cargo xtask docs
cargo xtask hyalos-unsafe
cargo xtask review-scope
cargo xtask review-package
cargo deny check
TMPDIR=$(mktemp -d); cargo tree --workspace -e normal,build,dev --prefix none > "$TMPDIR/tree" && ! grep -F 'hyalos-os/' "$TMPDIR/tree"
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches -- -D warnings
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
HYALOS_REQUIRE_PUBLIC_LOG=1 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches engine_s_05_6
```

1. Commands 1 to 10 and 12 to 18 each exit 0 (S-08.3). The hyalOS tests run with `HYALOS_REQUIRE_KVM`, `_LANDLOCK` and `_CORE_FILE` set to 1, and none is skipped (S-08.3.e1).
2. Command 5 prints `trusted core:` at or below 29,594 (S-08.1.e1, S-08.4.e1) and `hyalOS:` at or below 12,000. Every `part` line is within its budget. S-08.1.e2 is the existing part check at `crates/xtask/src/main.rs:421`. Record it in the progress file.
3. Command 11 exits 0 and prints nothing: `cargo tree` itself succeeded, and no `core/` crate reaches `hyalos-os/` by any edge, dev included (S-08.2.e1).
4. Command 19 exits 0, and its test is new in this slice (Verify rule 1). It needs the public log, so it runs where the log is reachable, as CI's hyalOS job does; offline it fails, which is a stop to report, not a slice defect. `hyalos-verify` takes no `events.db` argument, so the test runs it twice, once with `HYALOS_DATA_DIR` and `HOME` pointing at a directory holding an `events.db` (a file of fixed bytes: the verifier must not open it) and once at an empty one, and the committed advisory record verifies with exit 0 both times, and one altered byte gives the same non-zero exit both times (S-05.6.e2, S-05.6.e3 at the hyalOS level).
5. `cargo deny --manifest-path hyalos-os/Cargo.toml --all-features check --config hyalos-os/deny.toml`, and `cargo deny --manifest-path hyalos-os/kernel-image/Cargo.toml --all-features check advisories --config hyalos-os/deny.toml` and the same for `hyalos-os/guest/Cargo.toml`, as CI does (`.github/workflows/ci.yml:332-350`), each exit 0. `cargo deny` reads the RustSec database over the network, so a new advisory can fail it on a later day with the same input: that is a stop to report, not a slice defect.
6. Documents: `for f in settings bindings model.key transport.key ledger-key.pem 'ledger/' notary.pub; do grep -qF "$f" docs/operations/hyalos-tasks.md || exit 1; done` (S-09.3); `for w in run_program resource.name effect.1 x86_64-unknown-none 'third field' --target-dir hyalos-os/target/release 'hyalos log backup' '106 or 108 bytes' 'hyalos-os/runs/'; do grep -qF -- "$w" docs/operations/hyalos-tasks.md || exit 1; done` (10.2); `for w in close-on-exec Rekor OpenTimestamps 'trusted for admission' 'same user'; do grep -qF "$w" docs/security/hyalos-engine-trust.md || exit 1; done` and `grep -qF hyalos-engine-trust.md docs/security/threat-model.md` (10.1); `grep -qF 'amended by `hyalos-kernel-engine` ADR-003' docs/plans/hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md` and `grep -qF 'reader step'` on `docs/plans/hyalos-kernel/README.md` (10.3); `grep -qi 'acting as the customer' docs/plans/hyalos-kernel-engine/progress/slice-10.md` (S-07.6.e1); and `for id in S-03.1.e1 S-04.5.e1 S-05.6.e1 S-07.1.e1 S-07.2.e1 S-07.3.e1 S-07.4.e1 S-07.5.e1 S-07.6.e1; do grep -qE "^\| $id \| pass \|" docs/plans/hyalos-kernel-engine/progress/slice-10.md || exit 1; done`, so a listed but failed ID fails. The progress file gives each of those IDs a row of its own in the form `| S-xx.y.eN | pass | <the developer's output, quoted> |`. S-04.5.e1 is the audit's credential check (`hyalos-os/attest-check/src/lib.rs:156-172`) passing in step 6. Each exits 0.

The developer's run on `bot1` comes from `design.md` §6. The developer runs it and records it in `progress/slice-10.md`. The agent runs none of these steps. `<install>` is C6's `install`, `<config>` is v1's config directory, and `<run dir>` is the directory of the record path `os run` printed (`<data>/hyalos-os/runs/<job id>/`, C3).

```bash
hyalos os ledger init
hyalos os ledger public > operator.pub
hyalos policy approve <policy>
hyalos os fetch hyalos-os/tasks/advisories/packages <out> hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py hyalos-os/tasks/advisories/script.py --guest spikes/438/guests/micropython.wasm
hyalos os sign <program digest printed by os fetch>
hyalos os run spikes/438/guests/micropython.wasm <out> --authorisation <id>
hyalos os show <task>
hyalos log verify
hyalos tasks
hyalos-verify <run dir>/record <config>/hyalos-ledger/ledger --operator-public operator.pub --notary-public notary.pub --guest spikes/438/guests/micropython.wasm
<install>/task-kernel audit <run dir>/record <config>/hyalos-ledger/ledger --operator-public operator.pub --notary-public notary.pub --guest spikes/438/guests/micropython.wasm
```

Before these commands, the developer, never the agent: writes C6 `settings`; moves each `~/.config/hyalos-spike/` file to its C7 place as the operations page maps it; takes the notary's keys from the customer's own record, made once before any run and kept outside `<config>`: the signing key `notary public` prints, which goes in `notary.pub`, and the `transport <hex>` line the notary prints when it starts (`hyalos-os/attest/src/bin/notary.rs:1302`); C6's `notary_signer_public` and `notary_transport_public` come from that record, and no run step reads either back from the notary (on `bot1` the developer makes the record acting as the customer, S-07.6, and the notary's `--dir` keeps the keys it already has). The notary enrols the operator by `--operator-transport-public`; moving `transport.key` keeps the key, so `bot1`'s enrolment stands, and on a new host the developer runs `<install>/attest link-key <config>/hyalos-os/transport.key` in their own terminal and gives its output to the customer; builds the install with `cargo build --release --locked --manifest-path hyalos-os/Cargo.toml --target-dir <build dir>`, no `--features`, into a directory no Verify command uses, and copies the binaries into `install`, never pointing `install` at `hyalos-os/target/release` (R7). The kernel image is its own workspace (`hyalos-os/Cargo.toml:6` excludes `kernel-image`): after `rustup target add x86_64-unknown-none`, `(cd hyalos-os/kernel-image && cargo build --release --locked --target-dir <build dir>/kernel)` builds it, and `<build dir>/kernel/x86_64-unknown-none/release/hyalos-kernel` is copied to `<install>/hyalos-kernel`; and takes `hyalos log backup` before the first `os run` (the operations page's step). On `bot1`, which already has a ledger from the connectors pack, the developer moves `ledger-key.pem` and the `ledger` chain directory into `<config>/hyalos-ledger/` and skips `os ledger init`, so the chain the customer already pinned continues; on a host with no ledger, `os ledger init` makes one. The notary runs on `bot1` (S-07.6). `hyalos policy approve` is the operator's decision in their own terminal (`CLAUDE.md:20`), approving a policy that permits `run_program` with effect kind 1 (R5). `hyalos-verify` and the audit are the release builds from the install directory, run under `env -i PATH=/usr/bin:/bin`, so no `HYALOS_TRUST_*` variable reaches them (R7).

1. `ledger init` exits 0 once (or is skipped after the move), and `ledger public` writes `operator.pub` before `os fetch`, so the key is fixed before the run it verifies (S-09.2.e2). On `bot1`, after the move, `cmp operator.pub hyalos-os/evidence/advisories/operator.pub` exits 0, since the moved key is the one the customer pinned from the connectors pack; a difference is a stop.
2. `os fetch` prints `task <64 hex>` and `program <64 hex>`. The developer, acting as the customer, authorises that task at their notary, and the evidence says so (S-07.5.e1, S-07.6.e1).
3. `os sign` prints a sequence number.
4. `os run` exits 0. `os show` shows the job `succeeded`, `descriptor_held`, its link and the task completed; `hyalos log verify` exits 0, and `hyalos tasks` lists the task as completed (S-07.1.e1). The order is the state's: it refuses `record.linked` before `job.ended` and `task.completed` before both (C13), and Slice 6's engine test checks it event by event. The effect is posted (S-03.1.e1).
5. `os show` prints the task identity, the outcome and the record hash, and the hash equals `sha256sum <run dir>/record` (S-07.4.e1; M3).
6. `hyalos-verify` exits 0, and the audit exits 0 with verdict passed (S-07.2.e1). The presentations hide the credential (S-04.5.e1).
7. Run `hyalos-verify` again with `events.db` moved out of reach. It exits 0 again (S-05.6.e1, S-05.6.e2).
8. With the notary stopped, run `os run` on a freshly fetched and authorised task. It exits 1, the job ends `failed`, no effect is sent, and no `task.completed` claims success (S-07.3.e1).

### Pattern to follow

- Operator pages: `docs/operations/provider-keys.md` and `docs/operations/verify-a-hyalos-record.md`.
- Security page: `docs/security/threat-model.md`.
- A developer's run record, and evidence that says the developer held both roles: `docs/plans/hyalos-kernel-connectors/progress/slice-11.md` ("The developer's run") and `hyalos-os/evidence/advisories/README.md:9-13`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Write the operations page. It maps each `hyalos-spike` file to its C7 place and names the command that checks it: `anthropic.key` to `hyalos-os/model.key`, `operator-transport.key` to `hyalos-os/transport.key`, `bindings` to `hyalos-os/bindings` with each credential path it names moved beside it; the developer then rewrites only the third field of each line to `<config>/hyalos-os/<the same file name>`, leaving kind and place unchanged (C7 refuses any other path, `os.bindings_unusable`), and the operations page gives that edit and says `hyalos os run` is the check. `ledger-key.pem` and `ledger/` move to `hyalos-ledger/`; `notary.pub` stays the customer's, outside the store.
2. Write the security page, and add the parent README's Retro row (10.3).
3. Run every CI command and the S-05.6 hyalOS test.
4. Hand the developer the run steps, keep the progress file's Status `in-progress` while they are pending, and record the results the developer reports, quoting their output, against each ID.
5. Write the README Retro and set Status to `done` if every other progress file says `done` (README rule 8).

### Files

- Create: `docs/operations/hyalos-tasks.md`, `docs/security/hyalos-engine-trust.md`, `progress/slice-10.md`, the `engine_s_05_6` test in `hyalos-os/verify/tests/no_events_db.rs` (it never skips, Verify rule 4: an unreachable public log fails it)
- Modify: `docs/plans/hyalos-kernel/README.md` (Retro row only), `docs/security/threat-model.md` (a link to the new page), `docs/plans/hyalos-kernel-engine/README.md` (Retro and Status)
- Create, optionally: a joint-use evidence folder under `hyalos-os/evidence/` with a README in the form of `hyalos-os/evidence/advisories/README.md`
