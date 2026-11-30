# Plan

Eleven slices, in the deploy order that `design.md` sets (Modifier: data, "Deploy order"):

1. the parsers and `EFFECTS.md` (Slice 1);
2. the report line (Slice 2);
3. the tools (Slices 5, 6);
4. the bindings, the handoff and kind `0`'s move, together (Slice 7);
5. kind `1` through the handoff (Slice 8);
6. the source connector (Slice 9);
7. the task (Slice 10) and its live record (Slice 11).

The outsider ADR (Slice 3) and the developer's probes (Slice 4) do not depend on any other slice. Slices 4 and 11 belong to the developer, because they are the only slices that need the developer's webhook, token, provider key or notary (prd S-10.4).

**Known gaps.** No slice closes these two gaps; neither path is ever run against the real service:

- Slice 7 changes the probe scripts `hyalos-os/attest/probes/one_process.sh` and `two_machines.sh`, but no slice runs them again.
- Kind `0`'s real tool, `hyalos-effect-github`, never posts to the real GitHub. Slice 4 probes the wire shape with `curl`, and Slices 6 and 7 use responders and stand-ins.

Of the effect tools, only kind `1`'s runs against the real service, in Slice 11. Slice 4's developer probes (with `curl`) and Slice 10's fetch (with `hyalos-source-osv`) also reach real services.

**Plan additions.** `design.md` does not name the following. This plan adds them, and marks each one "plan addition" where it appears:

- the base-URL override's variable name `HYALOS_TEST_CONNECT_BASE_URL` (Slice 5; the developer kept it in answer to the Planner's open point DL8, 2026-11-30);
- the library's origin function's name and signature, `origin(tool, lookup)` (Slice 5);
- the `User-Agent` values `hyalos-effect-discord` and `hyalos-effect-github` (Slices 5, 6);
- new reason text for scope rows in `hyalos-os/review/scope.toml` (Slice 5): for the `webpki-roots` rows, and for the `serde_json` `use` row the crate needs;
- the credential file names `$HOME/.config/hyalos-spike/github.token` and `$HOME/.config/hyalos-spike/discord.webhook` (Slices 4, 11);
- the fixed preflight message `effect kind 1 is not yet wired to its tool`, which applies from Slice 7 until Slice 8 removes it (Slice 7);
- the test-only chat task `hyalos-os/monitor/tests/fixtures/chat/` (Slice 8);
- the environment variable `CONNECTORS_MEASURE_INPUT`, through which `measure-accepts.sh` gives its ignored test the input path (Slice 10);
- the default meanings of the `priority` choices and the summary's line format (Slice 10);
- the developer run script `hyalos-os/attest/probes/advisories.sh` (Slice 10; kept in answer to DL1);
- the evidence README's fifth sentence, about confirming `operator.pub` (Slice 11).

`hyalos-os/connect/tests/release.rs` and its own no-feature CI step come from design §6 (release row).

## Dependency graph

```mermaid
flowchart TD
  S1["1 Chat kind in contract, generator, EFFECTS.md"]
  S2["2 Source and delivery line in every v5 report"]
  S3["3 Outsider rule ADR"]
  S4["4 Developer probes of GitHub, Discord, OSV"]
  S5["5 connect crate and the Discord effect tool"]
  S6["6 The GitHub effect tool"]
  S7["7 Bindings, the handoff and kind 0's move"]
  S8["8 Kind 1 through the handoff"]
  S9["9 The OSV source connector"]
  S10["10 The advisories task"]
  S11["11 Live advisories run on KVM (developer)"]
  S1 --> S5
  S4 --> S5
  S4 --> S6
  S5 --> S6
  S1 --> S7
  S4 --> S7
  S6 --> S7
  S2 --> S8
  S5 --> S8
  S7 --> S8
  S4 --> S9
  S5 --> S9
  S6 --> S9
  S1 --> S10
  S8 --> S10
  S9 --> S10
  S2 --> S11
  S10 --> S11
```

Slice 9 depends on Slice 6 because both add a module to `hyalos-os/connect/src/lib.rs`, so they merge in that order. No two independent slices edit the same lines.

## Traceability

| Criterion | Slices |
|---|---|
| S-01.1, S-01.2, S-01.3, S-01.4, S-01.5, S-01.7, S-01.8, S-01.9 | 7 |
| S-01.6 | 5, 6 |
| S-02.1 | 7, 8 |
| S-02.2, S-02.5, S-02.6, S-02.7, S-02.8 | 7 |
| S-02.3 | 1 |
| S-02.4 | 8 |
| S-03.1, S-03.3, S-03.6 | 6, 7 |
| S-03.2, S-03.4, S-03.5 | 7 |
| S-04.1, S-04.4, S-04.5 | 5, 8 |
| S-04.2 | 4, 5 |
| S-04.3 | 5 |
| S-04.6 | 8 |
| S-05.1, S-05.3, S-05.4, S-05.6, S-05.7 | 1 |
| S-05.2 | 1, 10 |
| S-05.5 | 8 |
| S-06.1, S-06.2, S-06.3, S-06.4, S-06.5, S-06.6, S-06.7, S-06.8 | 9 |
| S-07.1 | 2, 8, 11 |
| S-07.2 | 2 |
| S-08.1, S-08.2, S-08.3 | 3 |
| S-09.1, S-09.2, S-09.3, S-09.4 | 10 |
| S-10.1 | 4 |
| S-10.2, S-10.3 | 11 |
| S-10.4 | 4, 11 |

Each example row (S-NN.k.eN) is covered by the slices of its criterion.

## Shared contract

Several slices use these interfaces. `design.md` defines each one; the slices point to that definition instead of restating it.

| Interface | Defined in | Used by slices |
|---|---|---|
| Effect kinds: `record::CHAT = 1`, `contract::KINDS = [NOTIFY, CHAT]`, generator `KINDS = {0: ("notify", "team"), 1: ("chat", "post")}` | design §2.11 | 1, 5, 6, 7, 8, 10 |
| Effect tool process interface: descriptor 3 holds the credential, standard input holds the body, the environment is empty, exit 0 prints one receipt line, exit 1 prints nothing | design §2.6, §2.16 A11, A12, A18 | 5, 6, 7, 8 |
| Base-URL override for the connector binaries, only in a build with `hyalos-connect`'s own `test-switches` feature. The library's `origin(tool, lookup)` (plan addition: the name) takes the environment lookup as a parameter. Each binary passes `std::env::var`, and tests pass a closure, so no test writes the process environment. Built without the feature, `origin` returns the tool's fixed origin whatever the lookup answers. The effect tools check the credential's form first, then replace only the origin. `hyalos-source-osv` takes no credential, so its override has no form check | design §2.16 B2 | 5, 6, 9 |
| Bindings file `$HOME/.config/hyalos-spike/bindings`: one `<kind> <destination> <credential path>` line per kind; kind `0`'s destination form is A6's. A run that grants a kind parses the whole file, and only the granted kind's binding is used | design §2.2, §2.16 A5, A6 | 7, 8, 10, 11 |
| `live <guest> <inputs> <record> <kind | none>` (six arguments) and `live <guest> <inputs> <record> stub <seed>` (seven) | design §2.1, ADR-011 | 7, 8, 10, 11 |
| Kind `0` receipt: exactly one of A9's two forms for the bound destination. Owner and repo are compared ASCII case-insensitively, and the issue number exactly | design §2.16 A9 | 6, 7 |
| Advisory data record `<id>\t<ecosystem>\t<name>\t<version>\t<severity>\t<summary>`, one per (declared entry, advisory) pair | design §2.10, ADR-012 | 9, 10, 11 |
| The declared package list: Slice 4 commits it once as `hyalos-os/connect/tests/fixtures/osv/packages`. Slice 9 uses that file, and Slice 10 copies it byte for byte to `hyalos-os/tasks/advisories/packages` | design §2.9, §2.14 | 4, 9, 10 |
| `report::SOURCE_LIMIT` line | design §2.13 | 2, 8, 11 |
| `hyalos-os/EFFECTS.md`, with design §2.12's full column set. Slice 1 writes one row per kind, filling every column from §2.7 and §2.8: number, SDK group and method, tool name, binding destination form, credential, body rules, template, request, receipt form and failures. Each later slice that puts a rule into effect adds that rule's line to the kind's row in the same PR. Slice 5 adds A10, A17 and B1 to kind `1`. Slice 6 adds A6, A9, A17 and B1 to kind `0`. Slice 7 adds the monitor's A9 check to kind `0`. Slice 8 adds kind `1`'s receipt check | design §2.12, §2.16 | 1, 5, 6, 7, 8 |

**Test names.**

- A test that proves a criterion or an example names its ID after the pack prefix `connectors_`, for example `connectors_s_04_2_e1_…`. Earlier packs use the same pattern, as in `capsules_s_10_3_e2_a_release_build_refuses_the_golden_record_after_the_pin` (`hyalos-os/audit/tests/no_stand_in_v5.rs:50`). A local criterion `N.k` is named `connectors_N_k_…`.
- From Slice 5 on, except Slice 10 (whose tests all sit in `task-kernel` and take the exact names its Verify lists, with or without `_monitor_`), a test also names the package it sits in after the ID:
  - `connectors_<id>_tool_…` in `hyalos-connect`;
  - `connectors_<id>_monitor_…` in `task-kernel`;
  - `connectors_<id>_verify_…` in `hyalos-verify`.
- When two tools prove the same criterion, the tool's name follows `_tool_`, as in `connectors_s_01_6_e1_tool_discord_…` and `connectors_s_01_6_e1_tool_github_…`.
- A test that needs KVM ends its name with `_kvm`.
  - A unit test inside `task-kernel` takes its backend from `kvm_backend` (`hyalos-os/monitor/src/profile_tests.rs:93`), the `pub(crate)` wrapper of the private gate `gated_kvm_backend` (`profile_tests.rs:103-131`), so it needs no visibility change.
  - An integration test cannot reach `kvm_backend`. It gates instead through a `machine_gate` like `hyalos-os/monitor/tests/release_switches.rs:90-131`.
  - Under `HYALOS_REQUIRE_KVM` both gates fail instead of skipping, so a KVM test cannot pass by returning early (design §2.16 B6).

**Verify helpers.** Every Verify block stands alone and defines, inside its own fence, the shell helpers it uses:

- `count <pattern> <file>` prints how many lines of the file match the basic regular expression, and prints 0 when none does. Wherever a Verify expects a count, it enforces it with `test "$(…)" -eq N` (or `-ge`, `-le`), so a wrong count fails the block.
- `need <id>` reads a package's test list (`-- --list`) and its ignored-test list (`-- --list --ignored`). It counts the tests whose names start `connectors_<id>_`, subtracts the ignored ones, and prints the ID with the count. It fails when the count is below 1. The lists come from one package, so a test from an earlier slice or from the other side cannot satisfy a count.
- The count loop runs `need` for every ID and records each failure. It fails at the end if any ID failed, so one run reports every missing ID.
- `kvmgate` prints every `connectors_…_kvm` test whose body calls neither `kvm_backend(` (including `selftest_kvm_backend(`) nor `machine_gate(`. Its expected output is nothing (design §2.16 B6).
  - A body ends at the next `fn` item of any form: `pub`, `pub(…)`, `const`, `async`, `unsafe` or `extern`.
  - Lines that start with `//` are skipped.
- The credential-file check lists the slices whose text names `discord.webhook`, `github.token` or `anthropic.key`. It skips the lines before the first `## Slice` heading, so the plan's opening and Shared contract do not count.

**Features.** There are two feature lists:

- `$f` is for workspace commands. In Slices 1 to 4 it is `task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches`. From Slice 5 on, it also holds `hyalos-connect/test-switches` (design §2.16 B2), which Slice 5 adds to CI's workspace feature lists.
- `$fm` is `task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches`. Every `-p task-kernel` command uses it from Slice 5 on, because a `-p task-kernel` build cannot take another package's feature.

**KVM legs.** Nobody runs a KVM test on the developer's workstation, because KVM tests crash it. The rules for every local run:

- Only `task-kernel` has KVM tests. `hyalos-connect` has none, so its local runs in Slices 5, 6 and 9 need no skip.
- Every local run that can select a `task-kernel` test passes `-- --skip _kvm --nocapture`.
- Local runs select only `connectors_` tests and named existing tests that take no KVM backend, never the whole workspace.
- Each local run is piped through `tee` into a log. Every line that starts `skipped:` goes into the progress file and never counts as a pass (context §4; `CLAUDE.md:44`, the rule that a test needing a tool skips without it unless CI's variable is set).

Only the PR's CI `hyalos-os` job proves the whole workspace, every KVM leg included:

- That job sets `HYALOS_REQUIRE_KVM`, `HYALOS_REQUIRE_LANDLOCK` and `HYALOS_REQUIRE_CORE_FILE`, so a KVM test there fails rather than skips (context §4; the job's environment at `.github/workflows/ci.yml:296-298`).
- Each Verify ends by finding that job's run for the branch's head commit with `gh run list --commit "$(git rev-parse HEAD)"`. It requires the run id to be non-empty before it reads the job's log.

**Line budget.** Design §1 estimates about 836 lines of Rust. Each slice that adds Rust gets a share of it: slice 1 3, slice 2 3, slice 5 200, slice 6 90, slice 7 240, slice 8 10, slice 9 290. These shares set each slice's stop condition (design §1). When it cuts its branch, the slice records the figure `cargo xtask lines` prints on `origin/main` under Preflight in its progress file; below, this figure is called `B`. Its Verify compares against `B` (design §1, "Line budget"; R1; P2).

**Working directory.** Every Verify block runs from the repository root unless it says otherwise.

---

## Slice 1 — The chat kind is known to the contract, the generator and `EFFECTS.md`

Issue: #560 · Depends on: none · Stories: S-02, S-05 · Map: Effect

### Outcome

Both contract parsers and the SDK generator accept kind `1` as the chat kind, and `task.chat.post` is generated for a contract that grants it. A new `hyalos-os/EFFECTS.md` gives kinds `0` and `1` one row each, with design §2.12's full column set. The `hyalos.abi/2` digest, the triage SDK and every old record are unchanged. A live run never sends a kind `1` body anywhere yet.

### Acceptance

- **S-05.1**
- **S-05.2** (generator side): proven on the new corpus contract `good/touch-one`, which grants `[1]`. The second job's contract (S-05.2.e1) is Slice 10's side.
- **S-05.3**
- **S-05.4**: three named tests, one per leg. The process and KVM legs share one test guest that sends kind `1` under the triage contract, built like `v5_guest` (`hyalos-os/monitor/src/live_tests.rs:1532`).
  - `connectors_s_05_4_e1_process_…` on the process backend, proven locally.
  - `connectors_s_05_4_e1_replay_…`, a unit test on the audit's `Host` in `hyalos-os/monitor/src/grants_tests.rs`, proven locally. A host whose grants come from the triage contract refuses kind `1` in `pre_effect` (`hyalos-os/audit/src/replay.rs:226`).
  - `connectors_s_05_4_e1_…_kvm` on KVM. It takes its backend from `kvm_backend` and is proven only in the PR's CI `hyalos-os` job.
- **S-05.6**
- **S-05.7**: `connectors_s_05_7_…`, a unit test in `grants_tests.rs`. A host with `Grants::legacy()` (`hyalos-os/audit/src/replay.rs:120`), the grants of versions 1 to 4, refuses kind `1` in `pre_effect`.
- **S-02.3**: a seventh key, `destination`, is proven by a unit test in `contract_tests.rs`, not by a corpus file, because the corpus twin rule cannot hold it. `bad/unknown-field` already covers an unknown key (design §2.11).
- **1.1** Given a live run whose contract grants `[1]`, when the guest sends kind `1`, then the run ends `EffectFailed` and no program is started. Today the live arm posts whatever the kind (`hyalos-os/monitor/src/main.rs:109`, `Mode::effect`). Once kind `1` parses, this rule stops a chat body from becoming a GitHub comment until Slice 8.
- **1.2** A structural test in `hyalos-audit` (which reaches the private `contract::KINDS`; Slice 7 makes it `pub`) fails when the kinds `hyalos-os/EFFECTS.md` lists differ from `contract::KINDS`, or when a row lacks one of design §2.12's columns (design §2.12).
- **1.3** `hyalos-os/monitor/tests/generate.rs` lists `chat` as a public SDK member beside `ask` and `notify` (design §2.11; the members loop at `generate.rs:89`).
- **1.4** The new corpus files follow the twin rule (design §2.11; `PATHS` and `capsules_3_1_every_bad_corpus_file_has_a_good_twin` at `hyalos-os/monitor/src/contract_tests.rs:627-749`).
  - A file's field is its name without its last `-` segment. "One path apart" means what the twin test means: the two contracts differ at exactly one JSON path.
  - `good/touch-one` grants `[1]`. Its bad twins are `bad/touch-unordered`, granting `[1,0]`, and `bad/touch-unknown`, granting `[2]`.
  - `good/kinds-both` grants `[0,1]` and has no bad twin.
  - `PATHS` gains two rows, `("touch", "may_touch")` and `("kinds", "may_touch")`, so its length goes from 17 to 19.
  - Each new good file is one path, `may_touch`, apart from `hyalos-os/tasks/corpus/base`. Each new bad file is one path apart from `good/touch-one`.
  - A test, `connectors_1_4_…`, holds the four names and the two rows, and the twin test passes.

### Contracts

- Kind constants, the contract's `KINDS`, the generator's kind table, the SDK method `task.chat.post(body)` and the new corpus files: design §2.11. There is no corpus file for a destination key.
- `hyalos-os/EFFECTS.md`: design §2.12. This slice writes one row per kind and fills every column of §2.12 from design §2.7 and §2.8: number, SDK group and method, tool name, binding destination form, credential, body rules, template, request, receipt form, failures. Later slices add their rule lines (see Shared contract).
- `Mode::effect`'s live arm: a kind other than `NOTIFY` ends `EffectFailed`. This holds until Slice 7 replaces the arm with `Live::effect` (design §2.4, "`kind` is not the prepared kind").

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). Check each of these:
  - `KINDS` at `hyalos-os/audit/src/contract.rs:32`;
  - `NOTIFY` at `hyalos-os/audit/src/record.rs:17`;
  - the generator's `KINDS` at `hyalos-os/generate/generate.py:29`;
  - `Mode::effect` at `hyalos-os/monitor/src/main.rs:98-113`;
  - `PATHS` at `hyalos-os/monitor/src/contract_tests.rs:628`, with length 17;
  - `kvm_backend` at `hyalos-os/monitor/src/profile_tests.rs:93`;
  - `Grants::legacy` and `pre_effect` at `hyalos-os/audit/src/replay.rs:120` and `:226`.
- Stop if the generator's output for the triage contract changes by any byte, that is, if `capsules_s_09_5_e1_check_passes_the_committed_triage_sdk` fails (design pre-mortem P9; S-05.3).
- Stop if the `hyalos.abi/2` digest test fails, or if the change seems to need any edit to `hyalos-os/ABI.md` (ADR-006; S-05.6).
- Stop if a new corpus case cannot be given a good twin under the rule. Make it a unit test instead, as design §2.11 says, and record why.
- Stop if `cargo xtask lines` shows this slice adding 5 or more lines, more than 1.5 × its share of 3 (design §1, R1).

### Verify

Local, on the workstation, from the repository root (no KVM test runs):

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
kvmgate() { local files; files=$(grep -rlE --include=*.rs 'fn connectors_[a-z0-9_]*_kvm\(' hyalos-os) || return 0; awk 'FNR==1{if(n!=""&&!k)print f": "n; n=""} /^[[:space:]]*\/\//{next} /fn connectors_[a-z0-9_]*_kvm\(/{if(n!=""&&!k)print f": "n; n=$0; k=0; f=FILENAME; next} n!=""&&/^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?((const|async|unsafe|extern)[[:space:]]+)*fn[[:space:]]/{if(!k)print f": "n; n=""} n!=""&&/(kvm_backend|machine_gate)\(/{k=1} END{if(n!=""&&!k)print f": "n}' $files; }
cargo fmt --manifest-path $m --all --check
# expected: no output
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: both finish with no warning and no error
all=$(mktemp); ign=$(mktemp); log=$(mktemp)
cargo test --release --locked --manifest-path $m --workspace --features $f -- --list > "$all"
cargo test --release --locked --manifest-path $m --workspace --features $f -- --list --ignored > "$ign"
fail=; for id in s_05_1 s_05_2 s_05_3 s_05_4_e1_process s_05_4_e1_replay s_05_6 s_05_7 s_02_3 1_1 1_2 1_3 1_4; do need "$id" || fail=1; done; test -z "$fail"
test "$(count 'connectors_s_05_4_e1_.*_kvm: test$' "$all")" -ge 1
# expected: one line per ID with a count of 1 or more, and exit 0
kvmgate
# expected: no output (the _kvm leg takes its backend from kvm_backend)
test "$(count 'const PATHS: \[(&str, &str); 19\]' hyalos-os/monitor/src/contract_tests.rs)" -eq 1
# expected: exit 0 (1.4)
ls hyalos-os/tasks/corpus/good/touch-one hyalos-os/tasks/corpus/good/kinds-both hyalos-os/tasks/corpus/bad/touch-unordered hyalos-os/tasks/corpus/bad/touch-unknown
# expected: the four paths, with no error
cargo test --release --locked --manifest-path $m --workspace --features $f connectors_ -- --skip _kvm --nocapture 2>&1 | tee "$log"
# expected: every "test result:" line reads "ok. … 0 failed"
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file, not counted as passes
cargo test --release --locked --manifest-path $m -p task-kernel --features $f capsules_3_1_every_good_corpus_file_parses_and_every_bad_one_is_refused
cargo test --release --locked --manifest-path $m -p task-kernel --features $f capsules_3_1_every_bad_corpus_file_has_a_good_twin
cargo test --release --locked --manifest-path $m -p task-kernel --features $f capsules_s_02_4_e1_both_interface_sections_hold_their_pinned_digests
cargo test --release --locked --manifest-path $m -p task-kernel --test generate
# expected: all pass
python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py
# expected: exit status 0
git diff --stat "$(git merge-base HEAD origin/main)" -- hyalos-os/ABI.md hyalos-os/tasks/triage/sdk.py
# expected: no output
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", with n at most B + 4
```

In Slices 1 to 4, `$f` holds no `hyalos-connect` feature, so `-p task-kernel` may take `$f`.

In the PR's CI `hyalos-os` job:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
test "$(gh run view "$id" --log | grep -cE 'connectors_s_05_4_e1_[a-z0-9_]*_kvm \.\.\. ok')" -ge 1
# expected: exit 0
```

Dry-run scenarios: none. Every criterion in this slice is proven at the structural or unit level. S-05.4 is also proven on KVM in CI (design §6).

### Pattern to follow

- Corpus agreement and the twin rule:
  - `capsules_3_1_every_good_corpus_file_parses_and_every_bad_one_is_refused` (`hyalos-os/monitor/src/contract_tests.rs:593-625`);
  - `PATHS` and `capsules_3_1_every_bad_corpus_file_has_a_good_twin` (`contract_tests.rs:627-749`);
  - `capsules_7_1_the_generator_and_contract_parse_agree_on_the_corpus` (`hyalos-os/monitor/tests/generate.rs:315`).
- Generator output for one group: the `ASK_CHOICE` and `NOTIFY` templates (`hyalos-os/generate/generate.py:240-252`) and `generate` (`generate.py:281-303`).
- A test guest that calls one import: `v5_guest` (`hyalos-os/monitor/src/live_tests.rs:1532`).
- A unit test on the audit's grants: the `Grants::legacy` test in `hyalos-os/monitor/src/grants_tests.rs:410-417`.
- The KVM backend for the `_kvm` leg: `kvm_backend` (`hyalos-os/monitor/src/profile_tests.rs:93`), as `capsules_make_accepts_search` uses it (`hyalos-os/monitor/src/contract_evidence_tests.rs:111`).
- Pinned interface text: `PINNED` and `GUIDE` (`hyalos-os/monitor/src/abi_tests.rs:12-26`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add `CHAT` beside `NOTIFY` and widen `KINDS` in the audit (design §2.11).
2. Make the generator use both values of each kind entry, one class per group, and keep the triage output byte-identical. Run `--check` on the triage SDK before going further. Add `chat` to `generate.rs`'s members (`connectors_1_3_…`).
3. Add the corpus cases and the parse tests:
   - the two `PATHS` rows and the four corpus files, each ending without a newline, with `connectors_1_4_…`;
   - the `destination` unit test `connectors_s_02_3_…`;
   - the parse tests `connectors_s_05_1_…`, `connectors_s_05_2_…`, `connectors_s_05_3_…` and `connectors_s_05_6_…`.
4. Change the live arm of `Mode::effect` to refuse any kind other than `NOTIFY` with `EffectFailed`. Test it with a stand-in that records whether it was started (`connectors_1_1_…`).
5. Add the S-05.4 tests `connectors_s_05_4_e1_process_…`, `connectors_s_05_4_e1_replay_…` and `connectors_s_05_4_e1_…_kvm`, and the S-05.7 test `connectors_s_05_7_…`.
6. Write `hyalos-os/EFFECTS.md` with design §2.12's columns for each kind, and its structural test `connectors_1_2_…`.

### Files

- Create: `hyalos-os/EFFECTS.md`, `hyalos-os/tasks/corpus/good/touch-one`, `hyalos-os/tasks/corpus/good/kinds-both`, `hyalos-os/tasks/corpus/bad/touch-unordered`, `hyalos-os/tasks/corpus/bad/touch-unknown`, `docs/plans/hyalos-kernel-connectors/progress/slice-01.md`
- Modify: `hyalos-os/audit/src/record.rs`, `hyalos-os/audit/src/contract.rs`, `hyalos-os/generate/generate.py`, `hyalos-os/monitor/tests/generate.rs`, `hyalos-os/monitor/src/main.rs`, `hyalos-os/monitor/src/contract_tests.rs` (two `PATHS` rows, `connectors_1_4_…` and the `destination` unit test), `hyalos-os/monitor/src/grants_tests.rs`, `hyalos-os/monitor/src/live_tests.rs`

---

## Slice 2 — Every version 5 report states the source and delivery limit

Issue: #561 · Depends on: none · Stories: S-07 · Map: Judge

### Outcome

Every passing audit of a version 5 record ends with one line. It says that the record does not show that its inputs came from their source, or that its effect was delivered. Reports for versions 1 to 4 do not change.

### Acceptance

- **S-07.1** (report side): the line is in `audit` and the verifier. The committed golden version 5 reports are regenerated, and the verifier's pinned text is updated (S-07.1.e2). The live record's report (S-07.1.e1) is Slice 11's side; a stand-in chat record's report is Slice 8's side.
- **S-07.2**
- **2.1** Each regenerated `hyalos-os/audit/tests/golden/v5/*.report` differs from its committed version only by one added line, the `SOURCE_LIMIT` text (design risk R10).

### Contracts

- `report::SOURCE_LIMIT`: design §2.13.
  - It is a constant in `hyalos-os/audit/src/report.rs` beside `RUNTIME_LIMIT` (`report.rs:11`).
  - Its text is `not proven: the record does not show that its inputs came from their source, or that its effect was delivered`.
  - `audit_report` pushes it after `RUNTIME_LIMIT` (`report.rs:108`) on every version 5 pass, exactly once, and last.
- The literal is mirrored as `SOURCE_LIMIT_LITERAL` in `hyalos-os/verify/tests/cli.rs`, beside `RUNTIME_LIMIT_LITERAL` (`cli.rs:209`).
- Regeneration: each golden version 5 report is what the test-trust `hyalos-verify` prints on its committed record, run exactly as `v5_golden` runs it (`hyalos-os/verify/tests/cli.rs:218`). The Verify block below gives the command.
- The monitor's own reader of the golden version 5 set, `capsules_11_2_every_committed_v5_record_and_report_still_passes` (`hyalos-os/monitor/src/contract_tests.rs:967`), takes a KVM backend from `kvm_backend`, so it is proven in CI only.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight):
  - `RUNTIME_LIMIT` and its push in `audit_report` (`hyalos-os/audit/src/report.rs:11`, `:108`);
  - the verifier's pinned text and `v5_golden` (`hyalos-os/verify/tests/cli.rs:203-260`).
- Stop if, on the base commit before any change, regenerating the two golden version 5 reports changes either of them (preflight, below). The regeneration command would then be wrong, and every later diff would mislead.
- Stop if any report for a version 1 to 4 record changes by any byte (design pre-mortem P8; S-07.2.e1).
- Stop if regenerating a golden version 5 report changes any line other than adding `SOURCE_LIMIT`, or needs a golden record, salt or presentation rewritten (design R10).
- Stop if `cargo xtask lines` shows this slice adding 5 or more lines, more than 1.5 × its share of 3 (design §1, R1).

### Verify

Preflight, on the branch just cut from `origin/main`, before any change. Record the result under Preflight in the progress file:

```bash
m=hyalos-os/Cargo.toml
cargo build --release --locked --manifest-path $m -p hyalos-verify --features hyalos-audit/test-trust
(cd hyalos-os && g=audit/tests/golden/v5 && for pair in "triage.record ../spikes/438/guests/micropython.wasm" "digest.record guest/digest-v5.wasm"; do set -- $pair; r=$(mktemp -d); cp "$g"/replies/* "$r"/; env -i PATH="$PATH" HOME=/nonexistent HYALOS_TRUST_LOG_DIR="$r" HYALOS_TRUST_LOG_KEY="$g/log.pub" HYALOS_TRUST_ROOT="$g/provider-root.der" HYALOS_TRUST_SERVER_NAME=provider.test target/release/hyalos-verify "$g/$1" "$g/replies" --operator-public "$g/operator.pub" --notary-public "$g/notary.pub" --guest "$2" > "$g/$1.report" < /dev/null || echo "failed: $1"; done)
git status --porcelain hyalos-os/audit/tests/golden/v5
# expected: no output (on the base commit, regeneration reproduces both committed reports); otherwise stop
```

Local, on the workstation, from the repository root, after the slice's changes are committed (no KVM test runs):

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
cargo fmt --manifest-path $m --all --check
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: no output from fmt; no warning from either clippy
all=$(mktemp); ign=$(mktemp); log=$(mktemp)
cargo test --release --locked --manifest-path $m --workspace --features $f -- --list > "$all"
cargo test --release --locked --manifest-path $m --workspace --features $f -- --list --ignored > "$ign"
fail=; for id in s_07_1_e2 s_07_2_e1 2_1; do need "$id" || fail=1; done; test -z "$fail"
# expected: one line per ID with a count of 1 or more
cargo build --release --locked --manifest-path $m -p hyalos-verify --features hyalos-audit/test-trust
(cd hyalos-os && g=audit/tests/golden/v5 && for pair in "triage.record ../spikes/438/guests/micropython.wasm" "digest.record guest/digest-v5.wasm"; do set -- $pair; r=$(mktemp -d); cp "$g"/replies/* "$r"/; env -i PATH="$PATH" HOME=/nonexistent HYALOS_TRUST_LOG_DIR="$r" HYALOS_TRUST_LOG_KEY="$g/log.pub" HYALOS_TRUST_ROOT="$g/provider-root.der" HYALOS_TRUST_SERVER_NAME=provider.test target/release/hyalos-verify "$g/$1" "$g/replies" --operator-public "$g/operator.pub" --notary-public "$g/notary.pub" --guest "$2" > "$g/$1.report" < /dev/null || echo "failed: $1"; done)
git status --porcelain hyalos-os/audit/tests/golden/v5
# expected: no output (run after the commit: the committed reports are exactly what regeneration writes)
cargo test --release --locked --manifest-path $m --workspace --features $f connectors_ -- --skip _kvm --nocapture 2>&1 | tee "$log"
cargo test --release --locked --manifest-path $m -p hyalos-verify --features hyalos-audit/test-trust --test cli -- --nocapture 2>&1 | tee -a "$log"
cargo test --release --locked --manifest-path $m -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
# expected: every "test result:" line reads "ok. … 0 failed"
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file, not counted as passes
base=$(git merge-base HEAD origin/main)
test "$(git diff -U0 "$base" -- 'hyalos-os/audit/tests/golden/v5/*.report' | grep -cE '^[-+][^-+]')" -eq 2
test "$(git diff -U0 "$base" -- 'hyalos-os/audit/tests/golden/v5/*.report' | grep -cxF '+not proven: the record does not show that its inputs came from their source, or that its effect was delivered')" -eq 2
# expected: exit 0 (one added line in each of the two reports, and nothing else)
git diff --stat "$base" -- ':(glob)hyalos-os/audit/tests/golden/*.report' 'hyalos-os/audit/tests/golden/v5/*.record' 'hyalos-os/audit/tests/golden/v5/*.salt'
# expected: no output
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", with n at most B + 4
```

In the PR's CI `hyalos-os` job:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
test "$(gh run view "$id" --log | grep -c 'capsules_11_2_every_committed_v5_record_and_report_still_passes \.\.\. ok')" -eq 1
# expected: exit 0 (the monitor's golden version 5 reader, a KVM leg)
```

Dry-run scenarios: none (golden level, design §6).

### Pattern to follow

- How `RUNTIME_LIMIT` was added and pinned:
  - `RUNTIME_LIMIT` and its push in `audit_report` (`hyalos-os/audit/src/report.rs:11`, `:108`);
  - the tests `capsules_s_10_1_e1_triage_v5_report_carries_the_limit` and `capsules_s_10_2_e1_older_reports_unchanged` (`hyalos-os/verify/tests/cli.rs:282`, `:292`).
- The golden version 5 run: `v5_golden` (`hyalos-os/verify/tests/cli.rs:218`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Before any change, run the preflight block. It checks that regeneration on the base commit reproduces both reports.
2. Add `SOURCE_LIMIT` beside `RUNTIME_LIMIT` in `report.rs`, and push it after `RUNTIME_LIMIT` for version 5.
3. Regenerate only the two `golden/v5/*.report` files, with the regeneration line of the Verify block. Do not run `capsules_make_golden_v5`, because it rewrites the records.
4. Add `SOURCE_LIMIT_LITERAL` to `cli.rs` beside `RUNTIME_LIMIT_LITERAL`. Then add three checks:
   - the once-per-report check, `connectors_s_07_1_e2_…`;
   - the older-reports check, `connectors_s_07_2_e1_…`;
   - the one-added-line check, `connectors_2_1_…`.

### Files

- Modify: `hyalos-os/audit/src/report.rs`, `hyalos-os/audit/tests/golden/v5/triage.record.report`, `hyalos-os/audit/tests/golden/v5/digest.record.report`, `hyalos-os/verify/tests/cli.rs`
- Create: `docs/plans/hyalos-kernel-connectors/progress/slice-02.md`

---

## Slice 3 — The hyalOS outsider rule is a repository ADR

Issue: #562 · Depends on: none · Stories: S-08 · Map: Decide who may run

### Outcome

A new repository ADR, `docs/adr/0147-the-hyalos-outsider-rule.md`, has its row in `docs/adr/README.md`. It makes three points:

- the hyalOS outsider rule governs who wrote the task, not who wrote its inputs;
- what this pack enforces of the rule;
- why ADR-0103's gate does not carry over.

ADR-0103 is untouched.

### Acceptance

- **S-08.1**
- **S-08.2**
- **S-08.3** (at this slice's merge; no later slice edits `docs/adr/0103-*`)

### Contracts

- The ADR and its index row: design §2.15 and this pack's ADR-008. It is written from `docs/adr/0000-template.md`, numbered 0147, the next free number at `a4a448e` (context §1, "Conventions").
- File name `docs/adr/0147-the-hyalos-outsider-rule.md`. Its H1 is `# ADR-0147: The hyalOS outsider rule governs the task's author, not who wrote its inputs`.
- The index row's title is the same text, `The hyalOS outsider rule governs the task's author, not who wrote its inputs`, so the row itself states the rule (S-08.1.e1).
- The status is `**Status:** Proposed` while the PR is open. The PR's last commit makes it `**Status:** Accepted` in the ADR and in its index row, as `docs/adr/0146-the-triage-contract-accepts-non-ascii-records.md:3` and `README.md:162` show.
- The ADR cites capsules ADR-001, and Python ADR-008 (`docs/plans/hyalos-kernel-python/decisions/ADR-008-findings-adopt-micropython-monty-is-not-ready.md`) for its findings on hostile inputs (`ADR-008-…md:12`, `:40-42`).

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight): the last index row is ADR-0146 at `docs/adr/README.md:162`, and `docs/adr/0000-template.md` exists.
- Stop if 0147 is already taken when the slice starts. Use the next free number, and record the change as a deviation in the progress file.
- Stop if the rule as written would need a new admission check in `live`. Parent ADR-003 and this pack's ADR-008 option 2 rule that out.
- Stop if the slice changes any Rust; its share of the line budget is 0.

### Verify

From the repository root, on the PR's last commit:

```bash
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
a=docs/adr/0147-the-hyalos-outsider-rule.md
ls "$a"
# expected: the path, with no error
test "$(head -n 1 "$a")" = "# ADR-0147: The hyalOS outsider rule governs the task's author, not who wrote its inputs"
test "$(grep -cx '\*\*Status:\*\* Accepted' "$a")" -eq 1
test "$(grep -cxF "| [0147](0147-the-hyalos-outsider-rule.md) | The hyalOS outsider rule governs the task's author, not who wrote its inputs | Accepted |" docs/adr/README.md)" -eq 1
test "$(count 'ADR-0103\|0103' "$a")" -ge 1
test "$(count 'ADR-008-findings-adopt-micropython-monty-is-not-ready' "$a")" -ge 1
# expected: exit 0 (S-08.1.e1 and the citations)
git diff --stat "$(git merge-base HEAD origin/main)" -- 'docs/adr/0103-*' '*.rs'
# expected: no output
cargo xtask docs
# expected: exit status 0
```

Dry-run scenario for S-08.1 and S-08.2: read the new ADR and check that it says four things:

- the rule governs the task's author, not the writers of its inputs;
- it names ADR-0103;
- it gives the reason that input text reaches only closed answers and one templated body;
- here, the rule is enforced by the customer's authorisation of the exact task identity and by the operator's bindings.

Record in the progress file the lines that say each of these.

### Pattern to follow

- `docs/adr/0146-the-triage-contract-accepts-non-ascii-records.md` for form, and its index row at `docs/adr/README.md:162`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Copy `0000-template.md` to the file name above, with status Proposed. Write the rule from ADR-008's Decision and Consequences, and cite capsules ADR-001 and Python ADR-008.
2. Add the index row with the title given in Contracts.
3. In the PR's last commit, set the status to Accepted in both places.

### Files

- Create: `docs/adr/0147-the-hyalos-outsider-rule.md`, `docs/plans/hyalos-kernel-connectors/progress/slice-03.md`
- Modify: `docs/adr/README.md`

---

## Slice 4 — The developer probes GitHub, Discord and OSV with the exact wire shapes

Issue: #563 · Depends on: none · Stories: S-04, S-10 · Map: Connect, Effect

### Outcome

Before any slice relies on a real service, each service has been probed once with the wire shape the tools will send. The request, without its credential, and the reply are recorded in `progress/slice-04.md`.

The developer names the declared package list, which is committed as `hyalos-os/connect/tests/fixtures/osv/packages`. This is the one list the pack uses: Slice 9 tests on it, and Slice 10 copies it byte for byte. OSV's replies to it are committed as test fixtures.

This is a developer slice, because the GitHub and Discord steps need the developer's credentials. The OSV steps need none. An executor may run them once the developer has confirmed the declared list.

### Acceptance

- **S-10.1**
- **S-04.2** (S-04.2.e2 only): a body that mentions everyone and holds a URL notifies nobody and renders no link. It is posted inside the template, with `allowed_mentions` and `"flags": 4` as design §2.8 gives them.
- **S-10.4** (probe side): every step below that needs the webhook or the token is marked as the developer's and gives its exact commands.
- **4.1** A fine-grained token limited to issue write on one repository posts one comment with status `201`. This checks the prd assumption "A fine-grained GitHub token … can post an issue comment" (design R4).
  - The comment is the full template text of design §2.7: `Digest sent by one bounded task on the hyalOS kernel spike.`, a blank line, the `~~~~text` fence, the body and the closing `~~~~` line.
  - The reply's `html_url` has one of the two forms design §2.16 A9 gives.
- **4.2** Discord accepts two messages of exactly 2,000 Unicode scalar values inside the template, each with status `200` and a reply that carries an `id` (design R2):
  - one made of two-byte text (`é`);
  - one in which one scalar is an astral-plane character (`😀`, U+1F600), which is two UTF-16 units.

  The tools count Unicode scalar values, unless this probe shows that Discord counts some other unit.
- **4.3** Every probe's request takes well under 35 seconds, and the time is recorded (prd Assumptions, "A webhook post finishes well within the 35-second `TOOL_LIMIT`").
- **4.4** OSV answers the batch query and each `GET /v1/vulns/<id>` without authentication. The progress file records three facts (design R3; design §2.10, answer to DR4):
  - whether the batch reply holds only ids;
  - whether any `next_page_token` appeared;
  - whether `database_specific.severity` is present on the listed advisories.
- **4.5** The developer names a declared package list in design §2.9's form and commits it as `hyalos-os/connect/tests/fixtures/osv/packages`. Its batch reply holds between 1 and 200 distinct advisory ids, and its (entry, advisory) pairs number at most 200 (design §2.14, answer to DR5; ADR-012).
  - The developer also names one entry for which OSV reports no advisory, for S-06.7.e1's fixture.
  - If an executor runs the OSV steps, the developer first confirms the list in the progress file.
- **4.6** No file to be committed holds any byte of the GitHub token, the provider key, the whole webhook URL, its id segment or its token segment (design §2.16 A15).
  - The search runs before the commit and again after the merge.
  - A follow-up commit records the after-merge result in `progress/slice-04.md`.

### Contracts

- Wire shapes probed: kind `0` as design §2.7; kind `1` as design §2.8 and §2.16 A10; OSV as design §2.9.
- Fixtures go under `hyalos-os/connect/tests/fixtures/osv/` (design §6, unit level for `connect`). They hold the declared list and the recorded OSV replies, and no credential. The file names are fixed here, because Slices 9 and 10 read them:
  - `packages`, the declared list;
  - `querybatch-request.json` and `querybatch-reply.json`, for that list;
  - `querybatch-none-request.json` and `querybatch-none-reply.json`, for the no-advisory entry;
  - `vuln-<id>.json`, one for each advisory.
- Credential files for the probes: `$HOME/.config/hyalos-spike/github.token` and `$HOME/.config/hyalos-spike/discord.webhook`, mode `0600` (plan addition: the names).
  - They are operator files, outside the repository, and no slice's Files list holds them.
  - Slice 11 binds the same webhook file. The bindings file accepts any absolute path (design §2.2).
- The probe's working files go to a private temporary directory, `$probe`, which is removed once the progress file is written.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` or `design.md` (preflight): the request shapes in design §2.7, §2.8 and §2.9.
- Stop if the one-repository fine-grained token cannot post the comment, and take it to the developer before Slice 6. The prd's Security row must record the wider scope before kind `0` moves (design R4, P6).
- Stop if Discord renders a mention or a link from S-04.2.e2's body (design R2, P4).
- Stop if Discord refuses either 2,000-scalar message, in particular the astral-plane one. That would make the tools' length unit wrong; Slice 5 must not start until the developer decides it (design R2).
- Stop if OSV needs a credential, its batch reply holds more than ids, or it pages the declared list. Slice 9's contract (design §2.9, R3) would then need revising.
- Stop if the search before the commit finds any match. Commit nothing, and rotate each credential that matched (GitHub token, provider key, webhook).
  - Discord's reply holds the webhook's id, as `webhook_id` and as the author's `id`. Record that reply with those fields replaced by `<webhook id>`.
- Stop if the search after the merge finds any match. Rotate both the token and the webhook at once, then revert the commit. The history is public, so the rotation is what protects the channel and the repository; the revert only removes the bytes from the current tree.

### Verify

These are developer steps. Run them from the repository root, in a shell whose umask is `077`, with the two credential files above in place.

- The commands are the exact wire shapes.
- `printf` is a shell builtin, so neither credential appears in any program's argument list.
- Every count is enforced with `test`.

```bash
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
umask 077
probe=$(mktemp -d)
fixtures=hyalos-os/connect/tests/fixtures/osv
mkdir -p "$fixtures"
# Kind 0 (developer): one comment, in the full section 2.7 template, on a test issue the developer owns.
repo='<owner>/<repo>'; issue='<issue>'
curl -sS --max-redirs 0 -o "$probe/github.json" -w '%{http_code} %{time_total}\n' -H @<(printf 'Authorization: Bearer %s\n' "$(cat "$HOME/.config/hyalos-spike/github.token")") -H 'Accept: application/vnd.github+json' -H 'X-GitHub-Api-Version: 2022-11-28' -H 'User-Agent: hyalos-effect-github' --data-binary '{"body":"Digest sent by one bounded task on the hyalOS kernel spike.\n\n~~~~text\nhyalOS connectors probe (S-10.1)\n~~~~\n"}' "https://api.github.com/repos/$repo/issues/$issue/comments"
# expected: "201 <seconds>", with seconds well under 35
test "$(count '"html_url": *"https://github\.com/[^"]*/\(issues\|pull\)/[0-9][0-9]*#issuecomment-[0-9][0-9]*"' "$probe/github.json")" -eq 1
# expected: exit 0 (one URL in one of A9's two forms)
# Kind 1 (developer): the S-04.2.e2 body, then two 2,000-scalar messages.
printf '%s' '{"content":"Summary sent by one bounded task on hyalOS.\n\n```text\n@everyone see https://example.com and <@&1>\n```","allowed_mentions":{"parse":[]},"flags":4}' > "$probe/mention.json"
printf 'url = "%s?wait=true"\n' "$(cat "$HOME/.config/hyalos-spike/discord.webhook")" | curl -sS --max-redirs 0 -K - -o "$probe/discord-mention.json" -w '%{http_code} %{time_total}\n' -H 'Content-Type: application/json' -H 'User-Agent: hyalos-effect-discord' --data-binary @"$probe/mention.json"
# expected: "200 <seconds>"; the channel shows the text with no notification and no rendered link
pad=$(printf 'é%.0s' $(seq 1943))
printf '{"content":"Summary sent by one bounded task on hyalOS.\\n\\n\\u0060\\u0060\\u0060text\\n%s\\n\\u0060\\u0060\\u0060","allowed_mentions":{"parse":[]},"flags":4}' "$pad" > "$probe/long.json"
printf 'url = "%s?wait=true"\n' "$(cat "$HOME/.config/hyalos-spike/discord.webhook")" | curl -sS --max-redirs 0 -K - -o "$probe/discord-long.json" -w '%{http_code} %{time_total}\n' -H 'Content-Type: application/json' -H 'User-Agent: hyalos-effect-discord' --data-binary @"$probe/long.json"
# expected: "200 <seconds>"; the reply holds an "id" of digits
astral="$(printf 'é%.0s' $(seq 1942))😀"
printf '{"content":"Summary sent by one bounded task on hyalOS.\\n\\n\\u0060\\u0060\\u0060text\\n%s\\n\\u0060\\u0060\\u0060","allowed_mentions":{"parse":[]},"flags":4}' "$astral" > "$probe/astral.json"
printf 'url = "%s?wait=true"\n' "$(cat "$HOME/.config/hyalos-spike/discord.webhook")" | curl -sS --max-redirs 0 -K - -o "$probe/discord-astral.json" -w '%{http_code} %{time_total}\n' -H 'Content-Type: application/json' -H 'User-Agent: hyalos-effect-discord' --data-binary @"$probe/astral.json"
# expected: "200 <seconds>"; the reply holds an "id" of digits (2,000 scalars, 2,001 UTF-16 units)
# OSV (developer, or an executor once the developer has confirmed the list): no credential.
# The developer writes the declared list to $fixtures/packages, one "<ecosystem> <name> <version>" line per entry.
test -s "$fixtures/packages" && echo list
# expected: "list"
{ printf '{"queries":['; awk 'NR > 1 { printf "," } { printf "{\"package\":{\"ecosystem\":\"%s\",\"name\":\"%s\"},\"version\":\"%s\"}", $1, $2, $3 }' "$fixtures/packages"; printf ']}'; } > "$fixtures/querybatch-request.json"
test "$(grep -o '"package"' "$fixtures/querybatch-request.json" | wc -l)" -eq "$(grep -c '' "$fixtures/packages")"
# expected: exit 0 (the request lists every entry of the declared list, in its order)
curl -sS --max-redirs 0 -o "$fixtures/querybatch-reply.json" -w '%{http_code} %{time_total}\n' -H 'Content-Type: application/json' --data-binary @"$fixtures/querybatch-request.json" https://api.osv.dev/v1/querybatch
# expected: "200 <seconds>"
printf '%s' '{"queries":[{"package":{"ecosystem":"<ecosystem>","name":"<no-advisory name>"},"version":"<version>"}]}' > "$fixtures/querybatch-none-request.json"
curl -sS --max-redirs 0 -o "$fixtures/querybatch-none-reply.json" -w '%{http_code} %{time_total}\n' -H 'Content-Type: application/json' --data-binary @"$fixtures/querybatch-none-request.json" https://api.osv.dev/v1/querybatch
# expected: "200 <seconds>"
test "$(count '"id"' "$fixtures/querybatch-none-reply.json")" -eq 0
# expected: exit 0
for id in $(grep -oE '"id":[[:space:]]*"[A-Za-z0-9._:-]{1,64}"' "$fixtures/querybatch-reply.json" | grep -oE '[A-Za-z0-9._:-]+"$' | tr -d '"' | sort -u || true); do curl -sS --max-redirs 0 -o "$fixtures/vuln-$id.json" -w "$id %{http_code}\n" "https://api.osv.dev/v1/vulns/$id"; done
# expected: one "<id> 200" line per distinct id
n=$(ls "$fixtures"/vuln-*.json | wc -l); test "$n" -ge 1 && test "$n" -le 200
test "$(grep -oE '"id":[[:space:]]*"[A-Za-z0-9._:-]{1,64}"' "$fixtures/querybatch-reply.json" | wc -l)" -le 200
# expected: exit 0 (1 to 200 distinct ids; at most 200 (entry, advisory) pairs, ADR-012)
for j in "$fixtures"/*.json; do test "$(count next_page_token "$j")" -eq 0 || echo "$j"; done
# expected: no output
# After the progress file is written: remove the working files.
rm -rf "$probe"
# Before committing (developer): search the progress file and the fixtures about to be committed.
for g in <(grep -v '^$' "$HOME/.config/hyalos-spike/github.token") <(grep -v '^$' "$HOME/.config/hyalos-spike/anthropic.key") <(grep -v '^$' "$HOME/.config/hyalos-spike/discord.webhook") <(cut -d/ -f6 "$HOME/.config/hyalos-spike/discord.webhook" | grep -v '^$') <(cut -d/ -f7 "$HOME/.config/hyalos-spike/discord.webhook" | grep -v '^$'); do grep -rlF -f "$g" docs/plans/hyalos-kernel-connectors/progress/slice-04.md "$fixtures" || true; done
# expected: no output; on any match, commit nothing and rotate each credential that matched (GitHub token, provider key, webhook)
# After the merge (developer): the same search over the committed tree; record the result in progress/slice-04.md by a follow-up commit.
for g in <(grep -v '^$' "$HOME/.config/hyalos-spike/github.token") <(grep -v '^$' "$HOME/.config/hyalos-spike/anthropic.key") <(grep -v '^$' "$HOME/.config/hyalos-spike/discord.webhook") <(cut -d/ -f6 "$HOME/.config/hyalos-spike/discord.webhook" | grep -v '^$') <(cut -d/ -f7 "$HOME/.config/hyalos-spike/discord.webhook" | grep -v '^$'); do grep -rlF -f "$g" docs/plans/hyalos-kernel-connectors hyalos-os/connect || true; done
# expected: no output; on any match, rotate each credential that matched (GitHub token, provider key, webhook), then revert the commit
test "$(awk '/^## Slice /{s=$3} s!="" && /discord\.webhook|github\.token|anthropic\.key/{print s}' docs/plans/hyalos-kernel-connectors/plan.md | sort -un | tr '\n' ' ')" = "4 11 "
# expected: exit 0 (only Slices 4 and 11 name a credential file, S-10.4)
```

Dry-run scenarios: S-10.1.e1, S-04.2.e2 and 4.1 to 4.5 are the commands above. For each, record against its ID in `progress/slice-04.md`:

- the request, without its credential;
- the reply, with Discord's webhook id replaced;
- the time;
- what the channel showed.

### Pattern to follow

- A developer-only probe that refuses rather than leak: Steps 1 and 2 of `hyalos-os/attest/probes/one_process.sh` (`one_process.sh:33-90`, its checks before any session).
- How an earlier pack recorded probes in a progress file: the `docs/plans/hyalos-kernel-capsules/` progress files (capsules Retro, "Probe the real channel and source").

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Create the two credential files with mode `0600`, outside the repository.
2. Run the GitHub probe on a test issue. You may delete the comment afterwards; the record keeps its URL.
3. Run the three Discord probes, and look at the channel.
4. The developer names the declared package list (4.5) and writes it to `packages`; an executor may propose one, and the developer confirms it in the progress file before any OSV probe runs on it. Run the OSV probes on it and on one entry with no advisory.
5. Write `progress/slice-04.md`, remove `$probe`, and run the search before committing.
6. Commit the progress file with the list and the OSV fixtures.
7. After the merge, run the search again and record its result in a follow-up commit.

### Files

- Create: `docs/plans/hyalos-kernel-connectors/progress/slice-04.md`, `hyalos-os/connect/tests/fixtures/osv/` (`packages`, `querybatch-request.json`, `querybatch-reply.json`, `querybatch-none-request.json`, `querybatch-none-reply.json`, `vuln-<id>.json`)

---

## Slice 5 — The `connect` crate and the Discord effect tool

Issue: #564 · Depends on: Slice 1, Slice 4 · Stories: S-01, S-04 · Map: Effect

### Outcome

A new workspace member, `hyalos-os/connect/` (package `hyalos-connect`), holds the shared connector library and the `hyalos-effect-discord` binary. Given a webhook URL on descriptor 3 and a body on standard input, the binary sends one templated Discord message and prints `discord:<id>`. On anything else it exits 1 with nothing printed, and where the rules allow, nothing is sent. The monitor does not start it yet.

### Acceptance

- **S-04.1** (tool side): the tool makes one request to the URL, with:
  - `wait=true`;
  - the body inside the template, which ends with the closing three-backtick line and no newline after it;
  - `User-Agent: hyalos-effect-discord` (plan addition: the value);
  - the receipt `discord:<id>`.

  S-04.1.e1 is proven against a responder that answers with `id` `1234`.
- **S-04.2** (tool side: S-04.2.e1 and S-04.2.e3; e2 is Slice 4's): a body that would close the template's block, and a body that makes the message 2,001 characters, each exit 1 before any request. Characters are counted as Unicode scalar values, as Slice 4's 4.2 recorded.
- **S-04.3** (S-04.3.e1, tool side): a body that is not UTF-8 makes the tool exit 1 before any request.
- **S-04.4** (tool side): the tool makes one request, with no retry. It exits 1 on an error status, a redirect, a reply whose `id` is missing or not 1 to 20 digits (design §2.8), or no answer within the timeout (S-04.4.e1, S-04.4.e2).
- **S-04.5** (tool side): the tool prints no part of the URL on any path. The record, the chain and the run's output are Slice 8's side.
- **S-01.6** (Discord tool)
- **5.1** `hyalos-os/Cargo.toml` lists `connect` as a member, and `cargo xtask review-scope` passes. The scope rows change as follows:
  - The reason of the `webpki-roots` rows (`hyalos-os/review/scope.toml:264`, `:272`) now also says that these roots decide where the tools send credentials and whether the OSV inputs are authentic (plan addition: the text; ADR-010).
  - The `serde_json` row today (`scope.toml:412-415`) is `part = "internals"`, `position = "excluded"`, so it does not cover the crate's own use. `hyalos-connect` builds the request bodies and reads the replies' `id` and `html_url` with `serde_json` (ureq 2.12.1's default features are `tls` and `gzip`, with no `json`), so this slice gives it a `part = "use"`, `position = "covered"` row with a reason (plan addition: the text), in the form of the `ureq` row (`scope.toml:327-334`). The new row sits beside the `internals` row, as `ureq` keeps a covered row (`scope.toml:327-334`) and an `internals` row (`:336`) side by side; stop if `cargo xtask review-scope` refuses that.
  - No other dependency gains a row.
- **5.2** No Rust file anywhere under `hyalos-os/connect/`, tests included, contains the token `unsafe` outside a `//` comment.
  - Binary tests put a file on descriptor 3 by starting the tool through `sh -c 'exec "$0" 3<"$1"' <tool> <file>`. They never use `pre_exec`, which has no safe form (the comment above `UNSAFE_FILES`, `crates/xtask/src/hyalos.rs:34-35`).
  - Tests set `HYALOS_TEST_CONNECT_BASE_URL` for a child only, with `Command::env`. Library tests pass a lookup closure to `origin`. No test writes its own process environment, which edition 2024 makes `unsafe` (design §2.16 B2).
  - So `connect` needs no `UNSAFE_FILES` entry (design §1, "Where trust sits").
- **5.3** A credential longer than 4,096 bytes after trimming one newline is a failure before any request, never truncated. A descriptor 3 that is a pipe, a socket or missing also fails before any request (design §2.6, §2.16 A11, A12).
- **5.4** A URL that does not match `https://discord.com/api/webhooks/<digits>/<[A-Za-z0-9_-]+>` exactly fails before any request. Every request sends `"flags": 4` (design §2.8, §2.16 A10).
- **5.5** A body that holds U+202A to U+202E, U+2066 to U+2069, or a C0 control other than `\n` and `\t` fails before any request (design §2.16 A17).
- **5.6** Every failure path of the binary is covered by a binary test that runs `CARGO_BIN_EXE_hyalos-effect-discord` and asserts exit 1 with empty standard output and empty standard error (design §2.6, A18; pre-mortem P1). These tests, not the source scan, are the backstop against echoing.
- **5.7** Kind `1`'s row in `hyalos-os/EFFECTS.md` gains rule lines for A10's URL form and `"flags": 4`, A17's refused characters, and B1's reply cap.
- **5.8** A reply longer than 1 MiB is a failure after the one request (design §2.16 B1).
- **5.9** `hyalos-os/connect/Cargo.toml` declares its own `test-switches` feature. The library's `origin(tool, lookup)` (plan addition: the name) returns the tool's base origin. `lookup` is the environment lookup; each binary passes `std::env::var` (design §2.16 B2).
  - `hyalos-os/connect/tests/release.rs` (design §6, release row) calls `origin` with a lookup that answers `HYALOS_TEST_CONNECT_BASE_URL` with `http://127.0.0.1:1`. Built without the feature, it asserts the fixed origin, `https://discord.com`. Built with the feature, the same test asserts the override's origin. No test reaches a real host.
  - The release binaries hold no trace of the variable's name. A separate Verify step checks the built files.
  - CI's workspace feature lists gain `hyalos-connect/test-switches`.
  - CI gains its own no-feature step beside the `release_switches` step (`.github/workflows/ci.yml:301-302`; design §6): `run: cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release`.
- **5.10** An empty credential, or one with any byte that is not ASCII graphic once one trailing newline is trimmed, fails before any request.
- **5.11** In a feature build, with the variable set on the child by `Command::env`, the tool checks the credential's form (A10) first. A credential not of that form fails, and no request reaches the responder. A well-formed one is sent to the override's origin with the path unchanged (design §2.16 B2).
- **5.12** A body longer than 65,536 bytes (`MAX_BODY`) is refused before any request. The tool reads at most 65,537 bytes of standard input (design §2.6).
- **5.13** A panic exits 1 with nothing on standard output or standard error (design §2.6, A18):
  - Each binary's `main` installs a silent panic hook first, which ends the process with `std::process::exit(1)`, so a panic ends in exit 1 rather than Rust's 101.
  - `main` never returns a `Result`, whose `Err` the runtime would print.
  - A binary test with a `#[cfg(feature = "test-switches")]` panic trigger asserts exit 1 and empty output.
- **5.14** A unit test asserts that the request body the library builds is exactly design §2.8's JSON: `content` holding the template, `allowed_mentions` with an empty `parse` list, and `"flags": 4`.
- **5.15** The Discord tool takes no argument. Any argument makes it exit 1 before any request.

### Contracts

- Effect tool process interface: design §2.6, with §2.16 A11, A12, A18 and B2.
- `hyalos-effect-discord`: design §2.8, with §2.16 A10, A17 and B1.
- Shared library: design §1, Components, "Connector crate `hyalos-connect`". It holds:
  - the credential read from `/proc/self/fd/3`;
  - a `ureq` agent with `redirects(0)` and a timeout parameter;
  - the body rules and the receipts;
  - the 1 MiB reply cap (design §2.16 B1);
  - `origin(tool, lookup)` (design §2.16 B2);
  - the silent panic hook.

  The HTTP functions take a base URL and a timeout as parameters, so unit tests can reach a `127.0.0.1` responder (design §6, unit level for `connect`).
- Release test and its CI step: design §6, release row.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). Check each of these:
  - `ureq = "2"` at `hyalos-os/monitor/Cargo.toml:20`;
  - the `ureq` review-scope row at `hyalos-os/review/scope.toml:327-334`;
  - the `webpki-roots` rows at `scope.toml:264` and `:272`;
  - the `serde_json` row at `scope.toml:412-415`.
- Stop if `progress/slice-04.md` has not recorded S-04.2.e2 and both 4.2 messages, or if any of them differs from design §2.8 (design pre-mortem P4, R2).
- Stop if any non-test code does one of these (design pre-mortem P1; §2.6):
  - formats a `ureq` error, a URL or the credential with `{:?}` or `Display`;
  - writes to standard error;
  - has a `main` that returns a `Result`.
- Stop if `cargo xtask review-scope` fails, for example because the tool needs a dependency with no covering row (ADR-010; context §3).
- Stop if any file in `hyalos-os/connect/` needs `unsafe` (design §1, "Where trust sits"; §2.16 B2).
- Stop if `cargo xtask lines` shows this slice adding more than 300 lines, 1.5 × its share of 200 (design §1, R1).

### Verify

Local, on the workstation, from the repository root (`hyalos-connect` has no KVM test):

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
cargo fmt --manifest-path $m --all --check
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: no output from fmt; no warning from either clippy
all=$(mktemp); ign=$(mktemp); log=$(mktemp)
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --list > "$all"
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --list --ignored > "$ign"
fail=; for p in s_04_1_e1_tool s_04_2_e1_tool s_04_2_e3_tool s_04_3_e1_tool s_04_4_e1_tool s_04_4_e2_tool s_04_5_tool s_01_6_e1_tool_discord 5_3_tool 5_4_tool 5_5_tool 5_6_tool 5_7_tool 5_8_tool 5_9_tool 5_10_tool 5_11_tool 5_12_tool 5_13_tool 5_14_tool 5_15_tool; do need "$p" || fail=1; done; test -z "$fail"
# expected: one line per ID with a count of 1 or more
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --nocapture 2>&1 | tee "$log"
cargo test --release --locked --manifest-path $m -p hyalos-connect --test release -- --nocapture 2>&1 | tee -a "$log"
# expected: every "test result:" line reads "ok. … 0 failed" (the second run is the release build, with no feature)
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file
cargo build --release --locked --manifest-path $m -p hyalos-connect --bins
for b in hyalos-os/target/release/hyalos-effect-discord; do test -f "$b" || echo "missing: $b"; test "$(count HYALOS_TEST_CONNECT_BASE_URL "$b")" -eq 0 || echo "trace: $b"; done
# expected: no output (no release binary holds the variable's name, B2)
grep -rnwE --include=*.rs 'unsafe' hyalos-os/connect | grep -vE '^[^:]*:[0-9]+:[[:space:]]*//' || true
# expected: no output (5.2: no unsafe token outside a // comment)
grep -rn --include=*.rs 'set_var\|remove_var' hyalos-os/connect || true
# expected: no output (no test writes its own environment)
grep -rnE --include=*.rs 'fn main\(\)[[:space:]]*->' hyalos-os/connect/src/bin || true
# expected: no output (5.13)
for f in $(find hyalos-os/connect/src -name '*.rs' ! -name '*_tests.rs' ! -name 'tests.rs' ! -path '*/tests/*'); do awk -v f="$f" '/#\[cfg\(test\)\]/{exit} /\{[a-z_]*:\?\}|\{(e|err|error)\}|"[^"]*\{\}[^"]*", *(e|err|error)\>|(e|err|error)\.to_string\(\)|eprint|stderr\(\)/{print f": "FNR": "$0}' "$f"; done
# expected: no output (no Debug or Display of an error, and no standard-error write, in non-test code)
test "$(count 'hyalos-connect/test-switches' .github/workflows/ci.yml)" -ge 2
test "$(grep -cxE '[[:space:]]*run: cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release' .github/workflows/ci.yml)" -eq 1
# expected: exit 0 (CI's workspace feature lists, and the no-feature release step)
cargo xtask hyalos-unsafe
cargo xtask review-scope
cargo xtask review-package
# expected: each exits 0
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", with n at most B + 300
```

This slice runs no `-p task-kernel` command, so it needs no `$fm`.

In the PR's CI `hyalos-os` job:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
test "$(gh run view "$id" --log | grep -cE 'connectors_5_9_tool_[a-z0-9_]* \.\.\. ok')" -ge 2
# expected: exit 0 (the feature build in the workspace step and the no-feature release step)
```

Dry-run scenarios: none. No test reaches a real host (design §6; §2.16 B2). Every case does one of these:

- runs against a responder on `127.0.0.1`;
- fails before any connection;
- calls `origin` without a request.

### Pattern to follow

- Ending a tool cleanly, and the 35-second limit that sits above the tool's own 30-second timeout: `run_tool` (`hyalos-os/monitor/src/live.rs:188-238`) and `TOOL_LIMIT` (`live.rs:23`).
- The fixed template and fence rule that the Discord template mirrors: `Live::notify` (`hyalos-os/monitor/src/live.rs:340-347`).
- Running a built binary in a test with its environment set on the child: `CARGO_BIN_EXE_hyalos-verify` and `Command::env` in `v5_golden` (`hyalos-os/verify/tests/cli.rs:230-243`).
- A release test that checks the other column in a feature build: the header of `hyalos-os/monitor/tests/release_switches.rs:1-9`, and its CI step "Test the release build's switches" (`.github/workflows/ci.yml:301-302`).
- A covered review-scope row with a reason: the `ureq` row (`hyalos-os/review/scope.toml:327-334`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add the crate with a library, one `src/bin/hyalos-effect-discord.rs` and its own `test-switches` feature. Add the crate to the workspace members and to CI's workspace feature lists.
2. Write the library pieces in this order:
   1. the silent panic hook (5.13);
   2. the argument check (5.15);
   3. the credential read (A11, A12, 5.10);
   4. the body read and rules (5.5, 5.12, S-04.2, S-04.3) and the template;
   5. `origin(tool, lookup)` (B2);
   6. the one request, with its JSON shape (5.14), its `User-Agent`, its 1 MiB reply cap (B1) and the receipt.
3. Add a `TcpListener` responder for unit tests. It counts requests and records the request line and headers. It can answer a fixed body, answer `302`, answer more than 1 MiB, or never answer.
4. Add binary tests, built with `test-switches`. They start the tool through `sh -c 'exec "$0" 3<"$1"'`, with the variable set by `Command::env`.
   - Cover runs with and without descriptor 3, with the credential in the environment instead, and with refusable bodies, credentials and arguments.
   - Each failure asserts empty standard output and standard error.
   - Name the tests after the IDs of the Verify list:
     - `connectors_s_04_1_e1_tool_…`, `connectors_s_04_2_e1_tool_…`, `connectors_s_04_2_e3_tool_…`, `connectors_s_04_3_e1_tool_…`;
     - `connectors_s_04_4_e1_tool_…`, `connectors_s_04_4_e2_tool_…`, `connectors_s_04_5_tool_…`;
     - `connectors_s_01_6_e1_tool_discord_…`;
     - `connectors_5_3_tool_…` to `connectors_5_6_tool_…`, `connectors_5_8_tool_…`, and `connectors_5_10_tool_…` to `connectors_5_15_tool_…`.
5. Add `tests/release.rs` with `connectors_5_9_tool_…`, and its no-feature CI step. Extend the `webpki-roots` reason in `scope.toml`, and add the `serde_json` `use` row.
6. Add A10, A17 and B1 to kind `1`'s row in `EFFECTS.md`, with its structural test `connectors_5_7_tool_…`.

### Files

- Create: `hyalos-os/connect/Cargo.toml`, `hyalos-os/connect/src/lib.rs` (and its modules), `hyalos-os/connect/src/bin/hyalos-effect-discord.rs`, `hyalos-os/connect/tests/discord.rs`, `hyalos-os/connect/tests/release.rs`, `docs/plans/hyalos-kernel-connectors/progress/slice-05.md`
- Modify: `hyalos-os/Cargo.toml`, `hyalos-os/Cargo.lock`, `hyalos-os/EFFECTS.md`, `hyalos-os/review/scope.toml` (the `webpki-roots` reason, and the `serde_json` `use` row), `.github/workflows/ci.yml` (the workspace feature lists, and a new no-feature `-p hyalos-connect --test release` step)

---

## Slice 6 — The GitHub effect tool

Issue: #565 · Depends on: Slice 4, Slice 5 · Stories: S-01, S-03 · Map: Effect

### Outcome

A new binary, `hyalos-effect-github <owner/repo> <issue>`, reads a token from descriptor 3 and a body from standard input. It posts today's comment text, byte for byte, as one REST request and prints the comment's URL. On anything else it exits 1 with nothing printed. The monitor still uses `gh` until Slice 7.

### Acceptance

- **S-03.1** (tool side): the request body is today's fixed text and fence, the request carries `User-Agent: hyalos-effect-github` (plan addition: the value), and the receipt is the reply's `html_url`. S-03.1.e1 is proven against a responder that builds `html_url` from the test's destination.
- **S-03.3** (tool side): a body that contains the fence, or is not UTF-8, makes the tool exit 1 before any request (S-03.3.e1).
- **S-03.6** (tool side): a status other than `201`, a redirect, or a reply without a valid `html_url` makes the tool exit 1 after exactly one request.
- **S-01.6** (GitHub tool)
- **6.1** The tool takes exactly two arguments, `<owner/repo>` and `<issue>`. Each is checked against its part of design §2.16 A6's form. Any other argument count or form fails before any request. The monitor splits the binding's `<owner>/<repo>#<issue>` at `#` into the two arguments (Slice 7).
- **6.2** A body that holds the characters design §2.16 A17 lists fails before any request.
- **6.3** Every failure path of the binary is covered by a binary test. The test runs `CARGO_BIN_EXE_hyalos-effect-github` and asserts exit 1 with empty standard output and empty standard error (design §2.6, A18; pre-mortem P1). The binary uses Slice 5's silent panic hook, and its `main` returns no `Result`.
- **6.4** Kind `0`'s row in `hyalos-os/EFFECTS.md` gains rule lines for A6's destination form, A9's two receipt forms and comparison rule, A17's refused characters and B1's reply cap.
- **6.5** A reply longer than 1 MiB is a failure after the one request (design §2.16 B1).
- **6.6** Slice 5's release test, and so its no-feature CI step, also covers `hyalos-effect-github`. Built without the feature, `origin` returns `https://api.github.com` whatever the lookup answers (design §2.16 B2; §6 release row).
- **6.7** The tool accepts a receipt only in one of A9's two forms for its own arguments (design §2.7, §2.16 A9):
  - `https://github.com/<owner>/<repo>/issues/<issue>#issuecomment-<digits>`;
  - `https://github.com/<owner>/<repo>/pull/<issue>#issuecomment-<digits>`.

  Owner and repo are compared ASCII case-insensitively, because GitHub answers with the repository's own casing; the issue number is compared exactly. Any other `html_url` is a failure after the one request. Tests cover a reply whose owner and repo differ in case only, which is accepted, and a reply with another issue number, which fails.
- **6.8** An empty token, or one with any byte that is not ASCII graphic once one trailing newline is trimmed, fails before any request. A token longer than 4,096 bytes is refused, never truncated (design §2.6, A11).
- **6.9** In a feature build, with the variable set on the child by `Command::env`, the tool first checks the token's form and both arguments. Only then does it send to the override's origin, with the path unchanged (design §2.16 B2).
- **6.10** A body longer than 65,536 bytes is refused before any request. The tool reads at most 65,537 bytes of standard input (design §2.6).

### Contracts

- `hyalos-effect-github`: design §2.7, with §2.16 A6, A9, A11, A17, A18, B1 and B2. The process interface is design §2.6.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight): today's comment text and fence in `Live::notify` (`hyalos-os/monitor/src/live.rs:340-347`) and `FENCE` (`live.rs:21`).
- Stop if `progress/slice-04.md` has no 4.1 result, or if the recorded reply's status or `html_url` form differs from design §2.7 and A9 (design R4).
- Stop if any non-test code formats a `ureq` error, the token or a URL with `{:?}` or `Display` (design pre-mortem P1; §2.6).
- Stop if `cargo xtask lines` shows this slice adding more than 135 lines, 1.5 × its share of 90 (design §1, R1).

### Verify

Local, on the workstation, from the repository root (`hyalos-connect` has no KVM test):

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
cargo fmt --manifest-path $m --all --check
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: no output from fmt; no warning from either clippy
all=$(mktemp); ign=$(mktemp); log=$(mktemp)
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --list > "$all"
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --list --ignored > "$ign"
fail=; for p in s_03_1_e1_tool s_03_3_e1_tool s_03_6_tool s_01_6_e1_tool_github 6_1_tool 6_2_tool 6_3_tool 6_4_tool 6_5_tool 6_6_tool 6_7_tool 6_8_tool 6_9_tool 6_10_tool; do need "$p" || fail=1; done; test -z "$fail"
# expected: one line per ID with a count of 1 or more
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --nocapture 2>&1 | tee "$log"
cargo test --release --locked --manifest-path $m -p hyalos-connect --test release -- --nocapture 2>&1 | tee -a "$log"
# expected: every "test result:" line reads "ok. … 0 failed"
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file
cargo build --release --locked --manifest-path $m -p hyalos-connect --bins
for b in hyalos-os/target/release/hyalos-effect-discord hyalos-os/target/release/hyalos-effect-github; do test -f "$b" || echo "missing: $b"; test "$(count HYALOS_TEST_CONNECT_BASE_URL "$b")" -eq 0 || echo "trace: $b"; done
# expected: no output
grep -rnwE --include=*.rs 'unsafe' hyalos-os/connect | grep -vE '^[^:]*:[0-9]+:[[:space:]]*//' || true
grep -rn --include=*.rs 'set_var\|remove_var' hyalos-os/connect || true
grep -rnE --include=*.rs 'fn main\(\)[[:space:]]*->' hyalos-os/connect/src/bin || true
# expected: no output from any of the three
for f in $(find hyalos-os/connect/src -name '*.rs' ! -name '*_tests.rs' ! -name 'tests.rs' ! -path '*/tests/*'); do awk -v f="$f" '/#\[cfg\(test\)\]/{exit} /\{[a-z_]*:\?\}|\{(e|err|error)\}|"[^"]*\{\}[^"]*", *(e|err|error)\>|(e|err|error)\.to_string\(\)|eprint|stderr\(\)/{print f": "FNR": "$0}' "$f"; done
# expected: no output
cargo xtask hyalos-unsafe
cargo xtask review-scope
# expected: each exits 0
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", with n at most B + 135
```

In the PR's CI `hyalos-os` job:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
test "$(gh run view "$id" --log | grep -cE 'connectors_6_6_tool_[a-z0-9_]* \.\.\. ok')" -ge 2
# expected: exit 0 (the workspace step and the no-feature release step)
```

Dry-run scenarios: none. Design §6 proves S-03.1.e1 at unit level for `connect`, and S-03.3.e1 at integration level for the binaries.

### Pattern to follow

- `hyalos-os/connect/src/bin/hyalos-effect-discord.rs`, its tests and `tests/release.rs`, from Slice 5.
- Today's comment template: `Live::notify` (`hyalos-os/monitor/src/live.rs:340-347`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Add the GitHub template, the two-argument destination check (A6) and the receipt check (A9, case-insensitive owner and repo) to the library.
2. Add `src/bin/hyalos-effect-github.rs`. It uses the same pieces as Slice 5: the panic hook, the credential read, the body read, `origin`, the agent and the reply cap. It sends its own `User-Agent`.
3. Add responder and binary tests that mirror Slice 5's.
   - Build them with `test-switches`, and start the tool through `sh -c 'exec "$0" 3<"$1"'`.
   - The responder builds `html_url` from each test's destination.
   - Each failure asserts empty standard output and standard error.
   - Name the tests after the IDs of the Verify list:
     - `connectors_s_03_1_e1_tool_…`, `connectors_s_03_3_e1_tool_…`, `connectors_s_03_6_tool_…`;
     - `connectors_s_01_6_e1_tool_github_…`;
     - `connectors_6_1_tool_…` to `connectors_6_3_tool_…`, `connectors_6_5_tool_…`, and `connectors_6_7_tool_…` to `connectors_6_10_tool_…`.
4. Extend `tests/release.rs` to the new binary's origin, as `connectors_6_6_tool_…`.
5. Add A6, A9, A17 and B1 to kind `0`'s row in `EFFECTS.md`, with its structural test `connectors_6_4_tool_…`.

### Files

- Create: `hyalos-os/connect/src/bin/hyalos-effect-github.rs`, `hyalos-os/connect/tests/github.rs`, `docs/plans/hyalos-kernel-connectors/progress/slice-06.md`
- Modify: `hyalos-os/connect/src/lib.rs` (and a new module), `hyalos-os/connect/tests/release.rs`, `hyalos-os/EFFECTS.md`

---

## Slice 7 — Bindings, the credential handoff and kind `0`'s move off `gh`

Issue: #566 · Depends on: Slice 1, Slice 4, Slice 6 · Stories: S-01, S-02, S-03 · Map: Bind, Effect

### Outcome

A real `live` run now takes the expected kind instead of `<owner/repo> <issue>`.

- Before the guest loads, a real run whose contract grants a kind reads the operator's whole bindings file (ADR-013; a stub run and a `none` run read none). It checks the granted kind's binding, the kind's tool beside the monitor and the kind's credential file.
- It posts kind `0` through `hyalos-effect-github`. The token is handed over on descriptor 3, and the monitor never reads it.
- Nothing in hyalOS starts `gh`.
- Until Slice 8, a contract that grants kind `1` is refused in preflight.
- The probe scripts use the bindings, build the tools beside their monitor, and pass `live … 0`.

### Acceptance

- **S-01.1** (S-01.1.e1, kind `0`)
- **S-01.2**: proven two ways (design §2.16 B4).
  - A stand-in tool reads `/proc/self/fdinfo/3` before it reads the descriptor, and fails unless its `pos` is `0`. A descriptor copied with `dup2` shares its file offset with the monitor's, so any read by the monitor would show.
  - A check that `bindings.rs` and `live.rs` call no `read`, `read_to_string` or `io::copy` on the credential `File`.
- **S-01.3** (S-01.3.e1)
- **S-01.4**
- **S-01.5** (S-01.5.e1)
- **S-01.7**
- **S-01.8** (S-01.8.e1): preflight refuses a credential file with any `0o077` mode bit. It checks kind `1`'s credential file the same way as kind `0`'s, before 7.8's refusal.
- **S-01.9** (S-01.9.e1): a KVM integration test (design §6), `connectors_s_01_9_e1_monitor_…_kvm`. It takes its backend from `kvm_backend` and is proven only in CI. It has a positive control:
  - Before the failing case, a same-user helper process that has not made itself non-dumpable holds a known file open on purpose. The same stand-in opens and reads that descriptor through `/proc/<pid>/fd/<n>`.
  - This shows that the probe can read a descriptor. So when it cannot read the monitor's credential descriptor, the cause is `PR_SET_DUMPABLE`, not a broken probe.
- **S-02.1** (kind `0` side): the stand-in tool receives the bound `<owner/repo>` and `<issue>` as its two arguments, split at `#`. Kind `1`'s side, S-02.1.e1, is Slice 8's.
- **S-02.2** (S-02.2.e1): run with the contract granting `[1]` and no kind `1` binding. The message names `1` and nothing else, and comes before 7.8's refusal.
- **S-02.5** (S-02.5.e1): the whole file is parsed, and only the granted kind's binding is used (design §2.2).
- **S-02.6**
- **S-02.7**
- **S-02.8** (S-02.8.e1): refused before the runner check, so no KVM is needed (design §6).
- **S-03.1** (monitor side): S-03.1.e1, end to end through a stand-in tool.
- **S-03.2** (S-03.2.e1)
- **S-03.3** (monitor side): the tool's exit 1 ends the run `EffectFailed`.
- **S-03.4** (S-03.4.e1)
- **S-03.5**
- **S-03.6** (monitor side): a failing tool ends the run `EffectFailed`, and the tool is started once.
- **7.1** The effect tool's `pre_exec` sets `RLIMIT_CORE` to zero and closes every descriptor from 4 up (design §2.16 A3, A13).
  - If `close_range` or `setrlimit` fails, the closure returns the error, so the spawn fails and nothing runs. The run fails closed with `EffectFailed`.
  - A test-only switch under `#[cfg(test)]` makes the step fail, and the test asserts that no tool started.
- **7.2** Preflight opens the tool with `O_PATH | O_NOFOLLOW`, and refuses a symlink with the not-installed message. It refuses a tool or a tool directory that has any `0o022` mode bit, or an owner other than the effective user or root (design §2.16 A4). Tests cover a symlinked tool, refused with that message.
  - The refusal uses the same fixed message as a missing tool, `effect kind <k>'s tool is not installed beside the monitor`.
  - `bindings.rs` takes the effective user's id from the second field of the `Uid:` line of `/proc/self/status`, with no `unsafe`.
  - The monitor then executes the tool by its path, never through `/proc/self/fd/<n>`, which A13's `close_range` would close.
- **7.3** The bindings file is refused as `the bindings file is not usable` when any of these holds (design §2.16 A5):
  - it is a symbolic link;
  - it is not owned by the effective user (root is not accepted here, unlike a tool in 7.2; design §2.16 A5);
  - it has a `0o022` bit;
  - its directory fails the same rule.
- **7.4** A kind `0` receipt that is not exactly one of A9's two forms for the bound destination ends the run `EffectFailed` (design §2.4, §2.16 A9). The two forms are `https://github.com/<owner>/<repo>/issues/<issue>#issuecomment-<digits>` and `https://github.com/<owner>/<repo>/pull/<issue>#issuecomment-<digits>`.
  - Owner and repo are compared ASCII case-insensitively, and the issue number exactly.
  - Kind `0`'s row in `hyalos-os/EFFECTS.md` gains a line saying that the monitor applies this check too.
- **7.5** Nothing that holds the credential `File` or a destination derives or implements `Debug` (design §2.16 A16).
- **7.6** A release monitor copied alone into a temporary directory refuses a run that grants kind `0`, whatever the environment holds (design §2.16 A4, A19; §6 release level).
  - The message is `effect kind 0's tool is not installed beside the monitor`.
  - A4 gives the same message for a tool that fails the mode or owner rule.
- **7.7** The argument counts follow design §2.1.
  - A real run has six arguments, `task-kernel live <guest> <inputs> <record> <kind | none>`. A stub run has seven, `… stub <seed>`. Today's check accepts only seven (`hyalos-os/monitor/src/main.rs:781`).
  - Any other count, or a `<kind>` that is neither `none` nor a canonical decimal in `KINDS`, prints `usage: live <guest> <inputs> <record> <kind | none | stub <seed>>` before any file is read: the count and `<kind>` checks sit where today's count check is (`main.rs:781`), before `load_backend` reads `HYALOS_KERNEL`. `KINDS` is private today (`hyalos-os/audit/src/contract.rs:32`); this slice makes it `pub` and re-exports it beside `QUESTION_CEILING` (`hyalos-os/audit/src/lib.rs:22`).
  - Tests cover a six-argument real form, a seven-argument stub form, other counts, and the non-canonical kinds `00`, `+0` and `2`.
  - The new refusals come in design §2.1's order: after the record-fresh check and before the runner-usable check. So each refusal test runs on a host without KVM, provided it sets `HYALOS_KERNEL` to a readable stand-in file: `load_backend` only reads that file (`hyalos-os/monitor/src/main.rs:730-741`), and without it a real run is refused on the process backend before any new check (`main.rs:786-793`).
- **7.8** Until Slice 8, a real run whose contract grants kind `1` is refused in preflight with the fixed message `effect kind 1 is not yet wired to its tool` (plan addition: the text). Its test, `connectors_7_8_monitor_…`, sits in `hyalos-os/monitor/src/live_tests.rs`.
  - The check comes after `bindings::prepare` succeeds and before the runner check, so S-02.2.e1, S-02.5.e1 and S-01.8.e1's kind `1` cases still meet their own messages first.
  - No tool is started.
  - Slice 1's `connectors_1_1_…` moves to `Live::effect` with no kind `1` tool prepared, and still ends `EffectFailed` with nothing started.
- **7.9** The three existing tests that start the built monitor with the old `live` form move to the new one, and each still ends where it ends today (design R11).
  - `core_s_04_1_a_live_run_checks_the_runner_before_its_chain` (`hyalos-os/monitor/src/runner_tests.rs:1186`, its `live` call at `:1213`) checks that a live run checks the runner before its chain.
    - It now passes `live <guest> <inputs> <record> none`.
    - Its framed inputs carry a contract that grants `[]`, built with `digest_contract_with` (`hyalos-os/monitor/src/contract_tests.rs:58`), which this slice makes `pub(crate)`.
    - It sets no `HOME`. A run granting no kind reads no `HOME` before the runner check. So the run passes the runner check and stops at `refused: no home` (`hyalos-os/monitor/src/main.rs:831`), with no ledger made.
  - `core_s_04_3_e1_a_host_without_landlock_refuses_the_run_naming_landlock` and `core_s_04_3_e2_a_seccomp_filter_that_fails_to_install_refuses_before_the_guest_runs` check that a confinement failure refuses the run. Both use the helper `refused_commands` (`hyalos-os/monitor/src/confine_tests.rs:563`, its `live` call at `:574`).
    - The helper now copies the built monitor into a temporary directory with a stand-in tool beside it, and passes `live … 0`.
    - It gives a temporary `HOME` holding a bindings file and a mode-`0600` credential.
    - So preflight passes, and the run stops at the runner check that each test's injected failure makes.
- **7.10** A real run whose contract grants a kind, with no `HOME`, is refused `no home` at the bindings preflight, before the runner check (design §2.1).

### Contracts

- `live` command: design §2.1 (ADR-011).
  - `live` checks `<kind>`'s form before any file read.
  - From the contract and `<kind>`, it makes the one-kind check and the expected-kind check before it calls `bindings::prepare` (design §2.3).
  - The bindings preflight reads `$HOME` only when the contract grants a kind.
  - This is the operators' one breaking change (design, Modifier: public-api, "Deprecation").
- Bindings file: design §2.2, with A5. Kind `0`'s destination form is §2.16 A6's.
  - A run that grants a kind parses the whole file, so any malformed line makes it unusable, and only the granted kind's binding is used.
  - Kind `1` lines (`1 discord <path>`) are parsed and checked here, because S-02.5.e1 and S-02.8.e1 bind both kinds.
  - For kind `0`, the monitor splits the destination at `#` into the tool's two arguments.
- `bindings::prepare`: design §2.3, with §2.16 A1, A4, A16 and B4.
  - A test may set the directory the tool is taken from only under `#[cfg(test)]` or the `test-switches` feature (design §2.3; ADR-009).
  - Tests that start the built monitor copy it into a temporary directory with the stand-in tool beside it, so the monitor's own directory is the tool directory.
- `PR_SET_DUMPABLE`: a function in `live.rs` calls `prctl(PR_SET_DUMPABLE, 0)`. `live` calls it before `bindings::prepare`, so the monitor is non-dumpable before it opens any credential (design §2.16 A1).
- `Live::new`, `Live::effect`, and `Mode::effect`'s live arm: design §2.4, with A18. Kind `0`'s receipt is A9's.
  - The credential `File` is held from preflight until the tool has been waited for, and is dropped then.
  - `repo`, `issue`, `notify_program` and `Live::notify` are deleted (design, Modifier: data, step 4).
- `run_tool`: design §2.5, with §2.16 A3 and A13.
  - `attest` calls keep `None` and `ModelUnavailable`.
  - The machine runner inherits no credential descriptor. `spawn` starts it with only its channel (`hyalos-os/monitor/src/runner.rs:500-508`).
- Probe scripts: design §2.15 (`one_process.sh`, `two_machines.sh`).
  - A check that the bindings file exists replaces `gh auth status`.
  - `hyalos-connect`'s binaries are built without `test-switches` into the same private target directory as the monitor (`--target-dir "$out/target"`), so the tools sit beside it.
  - `live` is called as `live <guest> <inputs> <record> 0`.
- Tests that start the built monitor: design R11 (`runner_tests.rs`, `confine_tests.rs`, `live_command` at `live_tests.rs:938`, the `gh` stub at `hyalos-os/attest/tests/canary.rs:623`).
- **Rollback:** revert this one PR. The monitor goes back to `gh` and `<owner/repo> <issue>`, and ignores the bindings file (design, Modifier: data, "Rollback").

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). Check that each of these is where and as given here:
  - In `hyalos-os/monitor/src/main.rs`: the argument-count check (`:781`), the `live` refusal block (`:781-826`), `LIVE_USAGE` (`:721`), the issue parse (`:802`), `runner::check` (`:808-809`) and the `no home` refusal (`:831`).
  - In `hyalos-os/monitor/src/live.rs`: `run_tool` (`:188-238`) and `Live::new` (`:248-269`).
  - `UNSAFE_FILES` (`crates/xtask/src/hyalos.rs:18`).
  - `live_command` (`hyalos-os/monitor/src/live_tests.rs:938`).
  - The `live` calls in `core_s_04_1_a_live_run_checks_the_runner_before_its_chain` (`runner_tests.rs:1213`) and `refused_commands` (`confine_tests.rs:574`).
  - `digest_contract_with` (`hyalos-os/monitor/src/contract_tests.rs:58`).
  - `kvm_backend` (`hyalos-os/monitor/src/profile_tests.rs:93`).
  - The probe scripts' builds and `live` calls (`one_process.sh:96-102`, `:247`; `two_machines.sh:118-124`, `:286`).
- Stop if `progress/slice-04.md` has no 4.1 result (design pre-mortem P6).
- Stop if any of the three tests of 7.9 ends anywhere other than where design R11 says:
  - `core_s_04_1_a_live_run_checks_the_runner_before_its_chain`, run with `none`, a `[]` contract and no `HOME`, must stop at `refused: no home` after the runner check, with no ledger made;
  - the two `refused_commands` tests, run with `0` and a temporary `HOME`, must stop at the runner check that their injected failure makes.
- Stop if any test shows one of these (design pre-mortem P3, R5; §2.16 A1):
  - the credential descriptor in the machine runner or in an `attest` call;
  - S-01.9.e1's stand-in able to open it;
  - its positive control failing to read the helper's descriptor.
- Stop if the S-01.2 stand-in sees a `pos` other than `0` (design §2.16 B4).
- Stop if a release build, one with neither `#[cfg(test)]` nor `test-switches`, can choose the directory the tool is taken from. That covers an environment variable, a setting or `PATH`. The `release_switches` test (`hyalos-os/monitor/tests/release_switches.rs:1-9`) must hold this, and 7.6 extends it (design pre-mortem P7; design §2.3; ADR-009).
- Stop if `unsafe` is needed in any file other than `hyalos-os/monitor/src/live.rs` (design §1, "Where trust sits"; context §1). `pre_exec` has no safe form (the comment above `UNSAFE_FILES`, `crates/xtask/src/hyalos.rs:34-35`).
- Stop if the monitor would read any byte of a credential file, for example through `read`, `read_to_string` or `io::copy` on it (S-01.2; design §2.3).
- Stop if any committed record under `hyalos-os/evidence/contract/`, or any golden record, replays or audits with a different outcome (S-03.4; design, Modifier: data, "Backfill").
- Stop if `cargo xtask lines` shows this slice adding more than 360 lines, 1.5 × its share of 240 (design §1, R1).

### Verify

Local, on the workstation, from the repository root. Each refusal test runs here without KVM, because the new refusals come before the runner check (design §2.1); each sets `HYALOS_KERNEL` to a readable stand-in file (7.7).

These legs need KVM and run only in CI:

- the success-path legs that drive the `live` command past preflight;
- S-01.9.e1;
- the three existing tests of 7.9, which start a machine runner. `core_s_04_3_e1` and `core_s_04_3_e2` also need Landlock and the `test-switches` feature. They gate on `/dev/kvm` and Landlock themselves, not on a `_kvm` name. The local `connectors_` filter never selects them, so they stay CI-only legs (the developer's answer to the Planner's open point DL7, 2026-11-30).

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
fm=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
kvmgate() { local files; files=$(grep -rlE --include=*.rs 'fn connectors_[a-z0-9_]*_kvm\(' hyalos-os) || return 0; awk 'FNR==1{if(n!=""&&!k)print f": "n; n=""} /^[[:space:]]*\/\//{next} /fn connectors_[a-z0-9_]*_kvm\(/{if(n!=""&&!k)print f": "n; n=$0; k=0; f=FILENAME; next} n!=""&&/^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?((const|async|unsafe|extern)[[:space:]]+)*fn[[:space:]]/{if(!k)print f": "n; n=""} n!=""&&/(kvm_backend|machine_gate)\(/{k=1} END{if(n!=""&&!k)print f": "n}' $files; }
cargo fmt --manifest-path $m --all --check
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: no output from fmt; no warning from either clippy
kall=$(mktemp); kign=$(mktemp); log=$(mktemp)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list > "$kall"
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list --ignored > "$kign"
all=$kall; ign=$kign
fail=; for p in s_01_1_e1 s_01_2 s_01_3_e1 s_01_4 s_01_5_e1 s_01_7 s_01_8_e1 s_01_9_e1 s_02_1 s_02_2_e1 s_02_5_e1 s_02_6 s_02_7 s_02_8_e1 s_03_1_e1 s_03_2_e1 s_03_3 s_03_4_e1 s_03_5 s_03_6 7_1 7_2 7_3 7_4 7_5 7_7 7_8 7_10; do need "${p}_monitor" || fail=1; done
all=$(mktemp); ign=$(mktemp)
cargo test --release --locked --manifest-path $m -p task-kernel --test release_switches -- --list > "$all"
cargo test --release --locked --manifest-path $m -p task-kernel --test release_switches -- --list --ignored > "$ign"
need 7_6_monitor || fail=1; test -z "$fail"
# expected: one line per ID with a count of 1 or more (task-kernel only, so Slice 6's tool-side tests cannot count here)
kvmgate
# expected: no output (every _kvm test takes its backend from kvm_backend)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm connectors_ -- --skip _kvm --nocapture 2>&1 | tee "$log"
# expected: every "test result:" line reads "ok. … 0 failed"
cargo test --release --locked --manifest-path $m -p task-kernel --test release_switches connectors_7_6 -- --nocapture 2>&1 | tee -a "$log"
# expected: at least 1 passed, 0 failed (default build: no features)
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file, not counted as passes
cargo test --release --locked --manifest-path $m -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
# expected: every "test result:" line reads "ok. … 0 failed"
grep -nE 'credential[^;]*\.(read|read_to_string|read_exact|bytes)\(|io::copy\([^)]*credential' hyalos-os/monitor/src/bindings.rs hyalos-os/monitor/src/live.rs || true
# expected: no output (S-01.2, B4)
test "$(count 'digest_contract_with' hyalos-os/monitor/src/runner_tests.rs)" -ge 1
test "$(count 'pub(crate) fn digest_contract_with' hyalos-os/monitor/src/contract_tests.rs)" -eq 1
test "$(count '/proc/self/status' hyalos-os/monitor/src/bindings.rs)" -ge 1
# expected: exit 0 (7.9's [] contract; 7.2's effective user)
grep -rln --include=*.rs '"gh"' hyalos-os | grep -v -e '_tests\.rs$' -e '/tests/' || true
# expected: no output (S-03.5)
grep -n 'gh auth status\|<owner/repo>\|"\$repo" "\$issue"' hyalos-os/attest/probes/one_process.sh hyalos-os/attest/probes/two_machines.sh || true
# expected: no output (M2)
for p in hyalos-os/attest/probes/one_process.sh hyalos-os/attest/probes/two_machines.sh; do test "$(count 'cargo build --release --locked -p hyalos-connect --bins --target-dir' "$p")" -ge 1 && test "$(count 'hyalos-connect.*test-switches' "$p")" -eq 0 && test "$(count 'live.record" 0' "$p")" -eq 1 || echo "probe: $p"; done
# expected: no output (tools built beside the probe's monitor, without test-switches; live … 0)
test "$(grep -cF 'https://github.com/<owner>/<repo>/pull/<issue>#issuecomment-<digits>' hyalos-os/EFFECTS.md)" -ge 1
# expected: exit 0 (7.4)
grep -n 'notify_program\|fn notify' hyalos-os/monitor/src/live.rs || true
# expected: no output
cargo xtask hyalos-unsafe
# expected: exit 0, with no file added to UNSAFE_FILES
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", with n at most B + 360
```

In the PR's CI `hyalos-os` job, in the same shell, so `count`, `$kall` and `$kign` still hold the `task-kernel` lists above:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
test "$(gh run view "$id" --log | grep -cE 'connectors_s_01_9_e1_monitor_[a-z0-9_]*_kvm \.\.\. ok')" -ge 1
test "$(gh run view "$id" --log | grep -cE 'core_s_04_1_a_live_run_checks_the_runner_before_its_chain \.\.\. ok|core_s_04_3_e1_a_host_without_landlock_refuses_the_run_naming_landlock \.\.\. ok|core_s_04_3_e2_a_seccomp_filter_that_fails_to_install_refuses_before_the_guest_runs \.\.\. ok')" -eq 3
# expected: exit 0 (S-01.9.e1 and 7.9)
want=$(( $(count 'connectors_[a-z0-9_]*_kvm: test$' "$kall") - $(count 'connectors_[a-z0-9_]*_kvm: test$' "$kign") ))
got=$(gh run view "$id" --log | grep -cE 'connectors_[a-z0-9_]*_kvm \.\.\. ok') || got=0
echo "want $want got $got"; test "$want" -ge 1 && test "$got" -eq "$want"
# expected: "want n got n", with equal counts of 1 or more, and exit 0
```

Dry-run scenarios: none. The live path is proven through stand-in tools in the test world (design §6, unit and integration levels for the monitor). The real GitHub token is used only in Slice 4's probe (see Known gaps).

### Pattern to follow

- A stand-in program in place of the real tool: `poster` (`hyalos-os/monitor/src/live_tests.rs:1369-1380`), and `run_live` (`live_tests.rs:1383-1420`).
- The `live` command driven in a test: `live_command` (`hyalos-os/monitor/src/live_tests.rs:938`).
- A contract with one field changed: `digest_contract_with` (`hyalos-os/monitor/src/contract_tests.rs:58`).
- The KVM backend for every `_kvm` test: `kvm_backend` (`hyalos-os/monitor/src/profile_tests.rs:93`).
- The system calls to make with `SAFETY` comments: `close_inherited` and `no_core_dump` (`hyalos-os/monitor/src/runner.rs:799-824`). The runner calls them in its own process after exec (`runner.rs:1064-1067`); the tool's are made in a `pre_exec` closure (design §2.5, A3, A13), whose error `spawn` returns, and tests assert the outcome (`EffectFailed`, no tool started). The tool's `close_range` starts at 4, not at 3 as `close_inherited` does (`runner.rs:808`), because descriptor 3 holds the credential (A13).
- Building settings or refusing the run: `Attest::from_env` (`hyalos-os/monitor/src/live.rs:90-108`).
- Release-build switch tests: the header of `hyalos-os/monitor/tests/release_switches.rs:1-9`, and `built_kernel` (`release_switches.rs:111`).
- A probe script's private builds: `build_monitor` and `build_attest` in Step 3 of `hyalos-os/attest/probes/one_process.sh` (`one_process.sh:96-102`, `--target-dir "$out/target"`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Write `bindings.rs` with `bindings_tests.rs`:
   1. the effective user from `/proc/self/status`;
   2. the parse of the whole file (design §2.2, A5, A6);
   3. `prepare` (design §2.3, A4).
2. Generalise `run_tool` with the credential descriptor and the reason for a failure.
   - Add the `pre_exec` steps (A3, A13), failing closed when they fail (7.1).
   - Add the `live.rs` function that calls `prctl(PR_SET_DUMPABLE, 0)` (A1), and call it before `prepare`.
3. Replace `Live::notify` with `Live::effect`.
   - It holds the credential until the tool has been waited for.
   - It splits kind `0`'s destination at `#`, and applies A9's check with case-insensitive owner and repo.
   - Change the live arm of `Mode::effect`, and move `connectors_1_1_…` to it.
4. Change the `live` command:
   - Argument counts: six for a real run, seven for a stub run.
   - The usage line, printed for a bad count or a bad `<kind>` before any file read.
   - The preflight, in design §2.1's order: the one-kind and expected-kind checks; then the `HOME` read and `prepare`, only when a kind is granted; then 7.8's kind `1` refusal. All of it sits after the record-fresh check and before `runner::check`.
5. In this same PR, move everything that starts the built monitor to the new form (design R11):
   - `live_command` and the `run_live` helper;
   - `canary.rs:623`'s `gh` stub;
   - `core_s_04_1_a_live_run_checks_the_runner_before_its_chain` (`runner_tests.rs:1213`). Make `digest_contract_with` `pub(crate)`. Pass `live … none`, with inputs whose contract grants `[]`, built with `digest_contract_with`, and no `HOME`. The test still expects `refused: no home` after the runner check, and no ledger;
   - `refused_commands` (`confine_tests.rs:574`). Copy the monitor into a temporary directory with a stand-in tool beside it, and pass `live … 0`. Give a temporary `HOME` holding a bindings file and a mode-`0600` credential. The run still stops at the runner check;
   - the two probe scripts. They also build `hyalos-connect`'s binaries, without `test-switches`, into their private target directory, and they pass `live … 0`.
6. Write the monitor tests, one per ID of the Verify list, each named `connectors_<id>_monitor_…`:
   - `s_01_1_e1`, `s_01_2` (the `fdinfo` stand-in), `s_01_3_e1`, `s_01_4`, `s_01_5_e1`, `s_01_7`, `s_01_8_e1`;
   - `s_02_1`, `s_02_2_e1`, `s_02_5_e1`, `s_02_6`, `s_02_7`, `s_02_8_e1`;
   - `s_03_1_e1`, `s_03_2_e1`, `s_03_3`, `s_03_4_e1`, `s_03_5`, `s_03_6`;
   - `7_1` to `7_5`, `7_7`, `7_8` and `7_10`.

   Add `connectors_s_01_9_e1_monitor_…_kvm`, with its backend from `kvm_backend` and its positive control. Extend `release_switches.rs` with `connectors_7_6_monitor_…`.
7. Add the monitor's A9 check line to kind `0`'s row in `EFFECTS.md`.

### Files

- Create: `hyalos-os/monitor/src/bindings.rs`, `hyalos-os/monitor/src/bindings_tests.rs`, `docs/plans/hyalos-kernel-connectors/progress/slice-07.md`
- Modify: `hyalos-os/audit/src/contract.rs` (`KINDS` made `pub`), `hyalos-os/audit/src/lib.rs` (its re-export), `hyalos-os/monitor/src/live.rs`, `hyalos-os/monitor/src/main.rs`, `hyalos-os/monitor/src/live_tests.rs`, `hyalos-os/monitor/src/runner_tests.rs`, `hyalos-os/monitor/src/confine_tests.rs`, `hyalos-os/monitor/src/contract_tests.rs` (`digest_contract_with` made `pub(crate)`), `hyalos-os/monitor/tests/release_switches.rs`, `hyalos-os/attest/probes/one_process.sh`, `hyalos-os/attest/probes/two_machines.sh`, `hyalos-os/attest/tests/canary.rs`, `hyalos-os/EFFECTS.md`, and the `hyalos-audit` `no_stand_in` tests if A19's case belongs there

---

## Slice 8 — Kind `1` posts through the handoff, and a chat record replays and verifies

Issue: #567 · Depends on: Slice 2, Slice 5, Slice 7 · Stories: S-02, S-04, S-05, S-07 · Map: Bind, Effect, Judge

### Outcome

A live run whose contract grants kind `1`, with a webhook bound to that kind, starts `hyalos-effect-discord` through the handoff. It records the kind, the body and a `discord:<id>` receipt. Such a record replays, refuses a changed body, and passes the verifier, whose code names no kind.

A test-only chat task makes the stand-in chat runs and a chat golden record, in a world of its own. The record is committed beside the golden version 5 set, which is not regenerated.

### Acceptance

- **S-02.1** (S-02.1.e1)
- **S-02.4** (S-02.4.e1)
- **S-04.1** (monitor side): the record holds kind `1`, the body and the receipt.
- **S-04.4** (monitor side): a failing or silent stand-in tool ends the run `EffectFailed`, and the tool is started once.
- **S-04.5** (monitor side): no part of the webhook URL is in the record, the receipt, a chain link or the run's output.
- **S-04.6** (S-04.6.e1)
- **S-05.5**
- **S-07.1** (stand-in chat side): the chat record's report holds the `SOURCE_LIMIT` line once (design §6, S-07.1.e1 at golden level).
- **8.1** A kind `1` receipt that is not `discord:` followed by 1 to 20 ASCII digits ends the run `EffectFailed` (design §2.4). Kind `1`'s row in `hyalos-os/EFFECTS.md` gains this monitor-side check with the literal text `discord: followed by 1 to 20 ASCII digits`.
- **8.2** Slice 7's preflight refusal `effect kind 1 is not yet wired to its tool` is gone. A run granting `[1]` with a usable binding passes preflight; the test is driven as Slice 7's refusal tests are, with `HYALOS_KERNEL` set to a readable stand-in file, so the run reaches the runner-usable check.
- **8.3** The test-only chat task `hyalos-os/monitor/tests/fixtures/chat/` (plan addition) has three files, and the guest is `spikes/438/guests/micropython.wasm`:
  - `contract`, granting `[1]`, in canonical form with no trailing newline;
  - `sdk.py`, generated by `generate.py`, whose `--check` passes;
  - `script.py`, which asks `task.ask.ready` exactly once, then calls `task.chat.post` exactly once and then `task.finish`.

  The chat golden record and the stand-in chat runs use this task.

### Contracts

- `Live::effect` for kind `1`: its receipt shape, design §2.4. Its tool and destination: design §2.2 (`discord`), §2.3 (`hyalos-effect-discord`) and §2.8.
- The chat task's contract follows the triage contract's form (`hyalos-os/tasks/triage/contract`), with `asks` one schema `{"id":0,"name":"ready","type":"bool"}`, `may_touch` `[1]`, `questions` 1, `code` 2, `accepts` records 0, `record_bytes` 0 and `bytes` 0, and `returns` 4,096, as the triage contract. It asks one question because the audit refuses a record with no attested answer (`witnessed`, `hyalos-os/audit/src/answers.rs:206-207`, called unconditionally at `hyalos-os/audit/src/audit.rs:137`; prd S-06.7), so the golden record's `.attest` holds one presentation from the golden stand-in provider. The golden run has no data record, and `Contract::accepts` compares with `<=` (`hyalos-os/audit/src/contract.rs:162-173`). Its SDK is design §2.11's generator output.
- Chat golden record: made in its own world, with its own chain, so its links go to their own `replies` directory, `hyalos-os/audit/tests/golden/v5/chat-replies/`.
  - It runs the chat task.
  - Its effect comes from a test-only stand-in tool: a program the test writes, named `hyalos-effect-discord`, that prints `discord:1234`. It follows `poster` (`hyalos-os/monitor/src/live_tests.rs:1369-1380`) and the test-only `notify_program` field it replaced (`hyalos-os/monitor/src/live.rs:125-128`).
  - The program runs through `Mode::Live`'s effect-tool path, from the tool directory a test may set under `#[cfg(test)]` (Slice 7). There is no new `Mode` arm.
  - It reuses the golden version 5 key set, which the generator makes only when `provider-root.der` is absent (`capsules_make_golden_v5`, `live_tests.rs:1466-1470`). No existing golden version 5 file is rewritten.
- `v5_golden` (`hyalos-os/verify/tests/cli.rs:218`) gains a replies-directory parameter. Its existing callers pass today's `replies`; the chat record's callers pass `chat-replies`, and `V5_GOLDEN` (`hyalos-os/verify/tests/cli.rs:203-206`) becomes three columns, each row naming its replies directory, with the row `("chat.record", "../spikes/438/guests/micropython.wasm", "chat-replies")` added and the array length changed; the loop at `cli.rs:188-192` (`s_03_1_every_committed_record_gives_its_golden_report`) passes each row's directory. Guest paths in `V5_GOLDEN` are relative to `hyalos-os/`.
- Any KVM test this slice adds is named `_kvm` and takes its backend from `kvm_backend` (design §2.16 B6).
- Replay's `sent`, `pre_effect`, `Grants::legacy` and the verifier do not change (design §1, "What stays untouched").

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight):
  - replay's `sent` (`hyalos-os/audit/src/replay.rs:72-82`);
  - `Host::effect` (`replay.rs:248-259`);
  - the golden generator `capsules_make_golden_v5` (`hyalos-os/monitor/src/live_tests.rs:1466`).
- Stop if adding the chat record would change any existing golden version 5 record, salt, presentation or report, or the existing `replies` directory (design R10; S-07.2).
- Stop if the chat record seems to need a new `Mode` arm, or a test-only path outside `#[cfg(test)]`.
- Stop if the verifier needs any code that names a kind for the chat record to pass (S-05.5; context §2, `hyalos-os/verify/src/main.rs`).
- Stop if `cargo xtask lines` shows this slice adding more than 15 lines, 1.5 × its share of 10 (design §1, R1).

### Verify

Local, on the workstation, from the repository root (no KVM test runs):

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
fm=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
kvmgate() { local files; files=$(grep -rlE --include=*.rs 'fn connectors_[a-z0-9_]*_kvm\(' hyalos-os) || return 0; awk 'FNR==1{if(n!=""&&!k)print f": "n; n=""} /^[[:space:]]*\/\//{next} /fn connectors_[a-z0-9_]*_kvm\(/{if(n!=""&&!k)print f": "n; n=$0; k=0; f=FILENAME; next} n!=""&&/^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?((const|async|unsafe|extern)[[:space:]]+)*fn[[:space:]]/{if(!k)print f": "n; n=""} n!=""&&/(kvm_backend|machine_gate)\(/{k=1} END{if(n!=""&&!k)print f": "n}' $files; }
cargo fmt --manifest-path $m --all --check
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: no output from fmt; no warning from either clippy
log=$(mktemp)
all=$(mktemp); ign=$(mktemp)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list > "$all"
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list --ignored > "$ign"
fail=; for p in s_02_1_e1 s_02_4_e1 s_04_1 s_04_4 s_04_5 s_04_6_e1 8_1 8_2 8_3; do need "${p}_monitor" || fail=1; done
all=$(mktemp); ign=$(mktemp)
cargo test --release --locked --manifest-path $m -p hyalos-verify --features hyalos-audit/test-trust -- --list > "$all"
cargo test --release --locked --manifest-path $m -p hyalos-verify --features hyalos-audit/test-trust -- --list --ignored > "$ign"
for p in s_05_5 s_07_1_e1; do need "${p}_verify" || fail=1; done; test -z "$fail"
# expected: one line per ID with a count of 1 or more (Slice 5's tool-side S-04 tests are in hyalos-connect and cannot count here)
kvmgate
# expected: no output
python3 -I hyalos-os/generate/generate.py --check hyalos-os/monitor/tests/fixtures/chat/contract hyalos-os/monitor/tests/fixtures/chat/sdk.py
# expected: exit status 0 (8.3)
test "$(count 'task\.chat\.post' hyalos-os/monitor/tests/fixtures/chat/script.py)" -eq 1
# expected: exit 0
test "$(count 'task\.ask\.ready' hyalos-os/monitor/tests/fixtures/chat/script.py)" -eq 1
# expected: exit 0 (8.3)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm connectors_ -- --skip _kvm --nocapture 2>&1 | tee "$log"
cargo test --release --locked --manifest-path $m -p hyalos-verify --features hyalos-audit/test-trust connectors_ -- --nocapture 2>&1 | tee -a "$log"
cargo test --release --locked --manifest-path $m -p hyalos-verify --features hyalos-audit/test-trust --test cli -- --nocapture 2>&1 | tee -a "$log"
# expected: every "test result:" line reads "ok. … 0 failed" (the existing v5_golden callers still pass with today's replies)
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file, not counted as passes
test "$(grep -cF 'discord: followed by 1 to 20 ASCII digits' hyalos-os/EFFECTS.md)" -ge 1
# expected: exit 0 (8.1)
grep -rln 'not yet wired to its tool' hyalos-os/monitor/src || true
# expected: no output (8.2; Slice 7's connectors_7_8_monitor_ test is removed, and 8.2's test asserts that the run passes preflight, without naming the old message)
grep -rnE 'NOTIFY|CHAT|may_touch|EffectRecord' hyalos-os/verify/src || true
# expected: no output (S-05.5)
git diff --stat "$(git merge-base HEAD origin/main)" -- 'hyalos-os/audit/tests/golden/v5/triage.*' 'hyalos-os/audit/tests/golden/v5/digest.*' hyalos-os/audit/tests/golden/v5/replies
# expected: no output
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", with n at most B + 15
```

In the PR's CI `hyalos-os` job:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
# expected: exit 0
```

Dry-run scenarios: none (design §6: unit level for the monitor, and golden level).

### Pattern to follow

- The golden version 5 set and its verifier check:
  - `golden_cases` and `capsules_make_golden_v5` in module `golden_v5` (`hyalos-os/monitor/src/live_tests.rs`, from `:1111`; the key-set condition at `:1466-1470`);
  - `v5_golden` (`hyalos-os/verify/tests/cli.rs:218`).
- A test-written stand-in program: `poster` (`hyalos-os/monitor/src/live_tests.rs:1369-1380`).
- A task's committed files and their generator check: `hyalos-os/tasks/triage/` and `capsules_s_09_5_e1_check_passes_the_committed_triage_sdk` (`hyalos-os/monitor/tests/generate.rs`).
- The KVM backend for any `_kvm` test: `kvm_backend` (`hyalos-os/monitor/src/profile_tests.rs:93`).
- Slice 7's stand-in tool directory and `run_live`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. In `Live::effect`, add kind `1`'s receipt shape. Remove Slice 7's preflight refusal for kind `1` (8.2), and add the receipt check to kind `1`'s row in `EFFECTS.md` (`connectors_8_1_monitor_…`).
2. Write the chat task under `hyalos-os/monitor/tests/fixtures/chat/`, generate its SDK, and add `connectors_8_3_monitor_…` to `hyalos-os/monitor/tests/generate.rs`, as its `--check` tests do. Remove Slice 7's `connectors_7_8_monitor_…` test from `hyalos-os/monitor/src/live_tests.rs`: 8.2's test replaces it, and no test keeps the literal `not yet wired to its tool`.
3. Add stand-in chat runs of the chat task. They run in process through `run_live` (`hyalos-os/monitor/src/live_tests.rs:1383`), with the tool directory passed as `prepare`'s `exe_dir` and a temporary `HOME`, so they need no KVM; command-level refusals stay with 8.2 and Slice 7:
   - `connectors_s_02_1_e1_monitor_…`;
   - `connectors_s_02_4_e1_monitor_…` (two bindings);
   - `connectors_s_04_1_monitor_…`;
   - `connectors_s_04_4_monitor_…` (a failing tool and a silent tool);
   - `connectors_s_04_5_monitor_…`;
   - `connectors_s_04_6_e1_monitor_….`

   `connectors_8_2_monitor_…` is not one of them: it is driven through `live_command` (`hyalos-os/monitor/src/live_tests.rs:938`), as Slice 7's refusal tests are, with a `HYALOS_KERNEL` stand-in, so it passes through the `live` command's preflight (8.2).
4. Add an ignored generator for the chat record. It runs in a world of its own, with its test-written stand-in tool, and writes only `chat.*` and `chat-replies/`.
5. Give `v5_golden` its replies-directory parameter, and pass today's `replies` from its existing callers.
6. Add `connectors_s_05_5_verify_…` and `connectors_s_07_1_e1_verify_…`, and the replay test with a changed body.

### Files

- Create: `hyalos-os/monitor/tests/fixtures/chat/contract`, `hyalos-os/monitor/tests/fixtures/chat/sdk.py`, `hyalos-os/monitor/tests/fixtures/chat/script.py`, `hyalos-os/audit/tests/golden/v5/chat.record` (with its `.salt`, `.attest` and `.report`), `hyalos-os/audit/tests/golden/v5/chat-replies/`, `docs/plans/hyalos-kernel-connectors/progress/slice-08.md`
- Modify: `hyalos-os/monitor/src/live.rs`, `hyalos-os/monitor/src/main.rs` (Slice 7's kind `1` refusal removed), `hyalos-os/monitor/src/live_tests.rs`, `hyalos-os/verify/tests/cli.rs`, `hyalos-os/EFFECTS.md`, `hyalos-os/monitor/tests/generate.rs`, 

---

## Slice 9 — The OSV source connector writes the framed inputs, or nothing

Issue: #568 · Depends on: Slice 4, Slice 5, Slice 6 · Stories: S-06 · Map: Connect

### Outcome

`hyalos-source-osv <packages> <out> <whole-file>...` fetches the OSV advisories for a declared package list with fixed-shape requests. It uses no model, guest or monitor.

- It writes a `hyalos.inputs/2` file that `task` and `live` read like any other. The file is determined only by the list, the whole files and the replies.
- The file holds one data record per (declared entry, advisory) pair (ADR-012).
- When the fetch yields zero data records, it exits 2 with no file. On any failure, it exits 1 with no file.

A hand-written oracle checks its data records. A committed framed file, regenerated by a test, guards against regressions.

### Acceptance

- **S-06.1** (S-06.1.e1, both sides; design §2.16 B5)
  - Tool side: an oracle written by hand, `connectors_s_06_1_e1_tool_…`. The test itself writes the expected data records for one recorded advisory, in design §2.10's form; the connector does not produce them. It compares them with the records of the connector's output.
  - Monitor side: `connectors_s_06_1_e1_monitor_…` in `hyalos-os/monitor/src/inputs_tests.rs` reads `expected.input` with `read_inputs`. `hyalos-connect` writes the framing itself, reimplementing `frame`, so this test cross-checks that the monitor reads what the connector writes.
- **S-06.2** (S-06.2.e1)
- **S-06.3** (S-06.3.e1, S-06.3.e2)
- **S-06.4**
- **S-06.5** (S-06.5.e1, monitor side): `connectors_s_06_5_e1_monitor_…` in `inputs_tests.rs` runs `task` on `expected.input` and on a copy with one byte changed, and gets two different identities.
- **S-06.6**
- **S-06.7** (S-06.7.e1, from `querybatch-none-reply.json`): zero data records give exit 2 and no file. An entry with no advisory adds no record (design §2.9).
- **S-06.8**: `connectors_s_06_8_tool_…` holds two things (ADR-012): each record names its package and version, and an advisory that matches two declared entries gives two records.
- **9.1** An OSV id outside `[A-Za-z0-9._:-]{1,64}`, or a `GET` reply whose `id` differs from the requested one, is a failure with no file (design §2.16 A7).
- **9.2** A batch reply without exactly one result per declared entry, or with more than 200 distinct ids, fails before any `GET` (design §2.9, §2.16 A8).
- **9.3** The connector publishes its output without replacing anything (design §2.16 A14):
  - `<out>.pending` is created with `create_new`;
  - it is published with `fs::hard_link` to `<out>`, which fails if `<out>` exists;
  - then `<out>.pending` is removed.

  The tool removes only a `.pending` it created, and needs no `unsafe`.
- **9.4** A regression check, not the oracle.
  - `hyalos-os/connect/tests/fixtures/osv/expected.input` is the connector's output on Slice 4's committed list, `hyalos-os/connect/tests/fixtures/osv/packages`, and its recorded replies, served by the responder.
  - Its whole files are the triage task's `hyalos-os/tasks/triage/contract`, `sdk.py` and `script.py`, because the advisories task does not exist until Slice 10.
  - A named test, `connectors_9_4_tool_…`, regenerates it in a temporary directory and compares it byte for byte. With `HYALOS_REGENERATE_FIXTURES=1`, the test rewrites the file instead.
  - The progress file notes that the fixture must be regenerated whenever a triage file changes.
- **9.5** Every failure path of the binary is covered by a binary test, built with `test-switches`, that asserts empty standard output and empty standard error (S-06.3, "It echoes no reply text").
- **9.6** Slice 5's release test, and so its no-feature CI step, also covers `hyalos-source-osv`. Built without the feature, `origin` returns `https://api.osv.dev` whatever the lookup answers. OSV takes no credential, so the override has no form check (design §2.16 B2; §6 release row).
- **9.7** Right after the batch reply, before any `GET`, the connector counts the (entry, advisory) pairs that reply gives. If they would pass 200 data records, it fails with no file, even when the distinct ids are 200 or fewer (design §2.16 A8; ADR-012). The test's responder counts requests and sees exactly one.
- **9.8** The list is malformed, and the connector exits 1 with no file and no request, when any of these holds (design §2.9):
  - a line is not exactly three fields separated by one space, each 1 to 128 bytes of `[A-Za-z0-9._+:/@-]`;
  - two lines are the same;
  - the list is empty;
  - no whole file is given.

### Contracts

- `hyalos-source-osv`: design §2.9, with §2.16 A7, A8, A14 and B2.
- Advisory data record: design §2.10 and ADR-012.
- Framed output form: `hyalos.inputs/2`, as `frame` writes it (`frame` and `parse`, `hyalos-os/monitor/src/inputs.rs:52-119`; context §3, "Frame inputs"). `hyalos-connect` reimplements the writer rather than depending on `task-kernel`.
- The declared list is Slice 4's `hyalos-os/connect/tests/fixtures/osv/packages`, used unchanged.
- Fixtures this slice adds:
  - `expected.input`, the regression file;
  - four hand-written replies, not from OSV, each named in its test:
    - `error-status-reply.json`, served with status 500 (S-06.3.e1);
    - `wrong-shape-reply.json` (S-06.3.e2);
    - `next-page-token-reply.json`;
    - `pairs-over-200-reply.json`, two entries matching the same 101 ids (9.7).
- A reply over 1 MiB is generated inside its test, not committed.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight): `MAX_RECORDS` (`hyalos-os/monitor/src/inputs.rs:19`), `frame`, and `RECORD_MAX` (`hyalos-os/monitor/src/kvm.rs:323`).
- Stop if `progress/slice-04.md` shows that OSV needs a credential, or that its reply shapes differ from design §2.9 and §2.10 (design R3; design §2.9, "a needed credential … is a stop condition").
- Stop if a request would carry anything other than the declared package data or an id taken from a reply (S-06.4).
- Stop if any failure path echoes reply text, or formats a `ureq` error with `{:?}` or `Display` (S-06.3; design pre-mortem P1).
- Stop if two runs on the same recorded replies give files that differ (design pre-mortem P5).
- Stop if `cargo xtask lines` shows this slice adding more than 435 lines, 1.5 × its share of 290 (design §1, R1).

### Verify

Local, on the workstation, from the repository root (no KVM test runs):

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
fm=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
cargo fmt --manifest-path $m --all --check
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: no output from fmt; no warning from either clippy
log=$(mktemp)
all=$(mktemp); ign=$(mktemp)
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --list > "$all"
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --list --ignored > "$ign"
fail=; for p in s_06_1_e1 s_06_2_e1 s_06_3_e1 s_06_3_e2 s_06_4 s_06_6 s_06_7_e1 s_06_8 9_1 9_2 9_3 9_4 9_5 9_6 9_7 9_8; do need "${p}_tool" || fail=1; done
all=$(mktemp); ign=$(mktemp)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list > "$all"
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list --ignored > "$ign"
for p in s_06_1_e1 s_06_5_e1; do need "${p}_monitor" || fail=1; done; test -z "$fail"
# expected: one line per ID with a count of 1 or more
cargo test --release --locked --manifest-path $m -p hyalos-connect --features test-switches -- --nocapture 2>&1 | tee "$log"
cargo test --release --locked --manifest-path $m -p hyalos-connect --test release -- --nocapture 2>&1 | tee -a "$log"
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm connectors_s_06_ -- --skip _kvm --nocapture 2>&1 | tee -a "$log"
# expected: every "test result:" line reads "ok. … 0 failed"
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file, not counted as passes
cargo build --release --locked --manifest-path $m -p hyalos-connect --bins
for b in hyalos-os/target/release/hyalos-effect-discord hyalos-os/target/release/hyalos-effect-github hyalos-os/target/release/hyalos-source-osv; do test -f "$b" || echo "missing: $b"; test "$(count HYALOS_TEST_CONNECT_BASE_URL "$b")" -eq 0 || echo "trace: $b"; done
# expected: no output
git ls-files --error-unmatch hyalos-os/connect/tests/fixtures/osv/expected.input hyalos-os/connect/tests/fixtures/osv/packages
# expected: both paths printed (the files are committed)
git diff --stat "$(git merge-base HEAD origin/main)" -- hyalos-os/connect/tests/fixtures/osv/packages
# expected: no output (Slice 4's list, unchanged)
git status --porcelain hyalos-os/connect/tests/fixtures/osv/expected.input
# expected: no output (the regression test left the committed file unchanged)
grep -rnwE --include=*.rs 'unsafe' hyalos-os/connect | grep -vE '^[^:]*:[0-9]+:[[:space:]]*//' || true
grep -rn --include=*.rs 'set_var\|remove_var' hyalos-os/connect || true
# expected: no output from either
test "$(cat hyalos-os/connect/src/*.rs hyalos-os/connect/src/*/*.rs 2>/dev/null | grep -c 'hard_link')" -ge 1
# expected: exit 0 (9.3's publish)
for f in $(find hyalos-os/connect/src -name '*.rs' ! -name '*_tests.rs' ! -name 'tests.rs' ! -path '*/tests/*'); do awk -v f="$f" '/#\[cfg\(test\)\]/{exit} /\{[a-z_]*:\?\}|\{(e|err|error)\}|"[^"]*\{\}[^"]*", *(e|err|error)\>|(e|err|error)\.to_string\(\)|eprint|stderr\(\)/{print f": "FNR": "$0}' "$f"; done
# expected: no output
cargo xtask hyalos-unsafe
cargo xtask review-scope
# expected: each exits 0
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", with n at most B + 435
```

In the PR's CI `hyalos-os` job:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
test "$(gh run view "$id" --log | grep -cE 'connectors_9_6_tool_[a-z0-9_]* \.\.\. ok')" -ge 2
# expected: exit 0 (the workspace step and the no-feature release step)
```

Dry-run scenarios: none in CI. The tests use Slice 4's recorded replies and this slice's hand-written ones, served by the `127.0.0.1` responder (design §6). The real fetch is Slice 10's.

### Pattern to follow

- The framed file's writer and reader: `frame` and `parse` (`hyalos-os/monitor/src/inputs.rs:52-119`), and `read_inputs` (`inputs.rs:46-49`).
- A committed fixture regenerated and compared by a test: the header of `hyalos-os/monitor/src/fixture_tests.rs:1-6`, and its `HYALOS_REGENERATE_FIXTURES` branch (`fixture_tests.rs:380-393`).
- Slice 5's agent, its timeout parameter, its responder, `origin`, the panic hook and `tests/release.rs`.
- The `task` command for S-06.5.e1: its arm in `hyalos-os/monitor/src/main.rs:970-980`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Parse the package list under §2.9's field rule, refusing duplicates, an empty list and a call with no whole file (9.8). Read the whole files.
2. Send the batch query and check the reply's shape (A8). Count the pairs and fail if they would pass 200 (9.7). Only then make one `GET` per distinct id (A7).
3. Build one record per (entry, advisory) pair, in design §2.10's order. Exit 2 on zero records, then check the records against the framing limits.
4. Write `<out>.pending`, sync it, and publish it with `fs::hard_link` and a removal (A14). Remove the pending file on every failure path.
5. Write the tool tests, one per ID of the Verify list, each named `connectors_<id>_tool_…`:
   - `s_06_1_e1` (the hand-written oracle), `s_06_2_e1`, `s_06_3_e1`, `s_06_3_e2`, `s_06_4`, `s_06_6`, `s_06_7_e1`, `s_06_8`;
   - `9_1` to `9_5`, `9_7` and `9_8`.

   They use Slice 4's list and fixtures, the four hand-written replies, a generated reply over 1 MiB and the no-advisory case. Extend `tests/release.rs` with `connectors_9_6_tool_…`.
6. Add `connectors_s_06_1_e1_monitor_…` and `connectors_s_06_5_e1_monitor_…` to `inputs_tests.rs`. Write the regeneration note into the progress file.

### Files

- Create: `hyalos-os/connect/src/bin/hyalos-source-osv.rs`, `hyalos-os/connect/tests/osv.rs`, `hyalos-os/connect/tests/fixtures/osv/expected.input`, `hyalos-os/connect/tests/fixtures/osv/error-status-reply.json`, `hyalos-os/connect/tests/fixtures/osv/wrong-shape-reply.json`, `hyalos-os/connect/tests/fixtures/osv/next-page-token-reply.json`, `hyalos-os/connect/tests/fixtures/osv/pairs-over-200-reply.json`, `docs/plans/hyalos-kernel-connectors/progress/slice-09.md`
- Modify: `hyalos-os/connect/src/lib.rs` (and a new module), `hyalos-os/connect/tests/release.rs`, `hyalos-os/monitor/src/inputs_tests.rs`

---

## Slice 10 — The dependency-advisory triage task

Issue: #569 · Depends on: Slice 1, Slice 8, Slice 9 · Stories: S-05, S-09 · Map: Run

### Outcome

`hyalos-os/tasks/advisories/` holds the second job:

- its contract, which grants kind `1` only;
- its generated SDK;
- its script;
- the declared package list, Slice 4's list copied byte for byte;
- one committed real fetch, `fetched.input`.

Its `accepts` is measured on that fetch by one full run of the guest under a measuring contract. A `task-kernel` test checks it independently.

On the stand-in model and a stand-in Discord tool, the script asks each data record one `priority` question and sends exactly one summary. A developer run script, `hyalos-os/attest/probes/advisories.sh`, is ready for Slice 11, which runs on this same committed `fetched.input`.

### Acceptance

- **S-09.1** (S-09.1.e1, and `accepts` per design §2.14)
- **S-09.2**
- **S-09.3** (S-09.3.e1): the summary has this format (plan addition; design §2.14; ADR-012):
  - three lines `patch-now: <n>`, `patch-this-week: <n>` and `track: <n>`, in that order, where each `<n>` counts data records, that is (entry, advisory) pairs;
  - then the line `patch-now ids:`;
  - then each `patch-now` advisory id on its own line, listed once even when it matched two entries;
  - and `...truncated` as the last line when the summary was cut (10.2).
- **S-09.4** (S-09.4.e1)
- **S-05.2** (second job side, S-05.2.e1)
- **10.1** The generated SDK's public members are `task.ask.priority` and `task.chat.post` only (design §2.14).
- **10.2** A summary that would pass 1,800 characters is cut at a line boundary and ends with the fixed `...truncated` line (design §2.14).
- **10.3** `advisories.sh` answers each argument form in one way.
  - `bash hyalos-os/attest/probes/advisories.sh --print-task <inputs>` prints one line, the task identity of the advisories guest on `<inputs>`. It reads no key and opens no session.
  - Any other argument form prints its usage line and exits 2. The usage line is `usage: advisories.sh <inputs> <notary state dir> <notary public key file> | advisories.sh --print-task <inputs>`.
  - An `<inputs>` it cannot read prints the one line `refused: cannot read the inputs file` and exits 2, with no build and no session started: unlike `one_process.sh`, it checks the input first, before any `mkdir` or `cargo`, and it has no triage framing step (`one_process.sh:92-105`, Step 3).
- **10.4** `bash hyalos-os/tasks/advisories/measure-accepts.sh <input>` measures `accepts` (design §2.14, §2.16 B7).
  - The script resolves `<input>` with `realpath` before any `cd` or `cargo`.
  - It runs a new ignored test, `connectors_10_4_monitor_make_accepts_run` in `hyalos-os/monitor/src/contract_evidence_tests.rs`, with the triage script's invocation (`hyalos-os/tasks/triage/measure-accepts.sh:43-48`): `CONNECTORS_MEASURE_INPUT=<path> cargo test --release --locked --manifest-path "$MANIFEST" -p task-kernel --bin task-kernel --features test-trust,test-switches -- --ignored --exact --nocapture contract_evidence_tests::connectors_10_4_monitor_make_accepts_run`. The variable `CONNECTORS_MEASURE_INPUT` is a plan addition.
  - The test reads `<input>` with `read_inputs` and takes its data records, the records after the contract, SDK and script.
  - It builds a measuring contract: the committed contract, prompt included, with `accepts` at the ceiling and `questions` 200, whatever the input. The ceiling is:
    - `records` 200 (`QUESTION_CEILING`, `hyalos-os/audit/src/contract.rs:15`);
    - `record_bytes` and `bytes` 16,777,216 (`MAX_DATA_BYTES`, `contract.rs:29`).

    These values are within `MAX_ACCEPTED_RECORDS` (`contract.rs:28`), as `Contract::accepts` allows (`contract.rs:162-173`). So the gate cannot refuse the run that sets it, and a 201-record input reaches the `accepts` gate rather than a question limit.
  - It runs the guest once on the measuring contract, its generated SDK, the committed script and those data records, with the stand-in model. It calls `execute_as` with `Mode::Record { seed: 0 }` on the process backend, as `capsules_make_accepts_search` does (`contract_evidence_tests.rs:130-140`). This is the record path that `task-kernel run` takes (`hyalos-os/monitor/src/main.rs:751-777`).
  - The test prints `outcome <outcome>`, in `outcome`'s form (`contract_evidence_tests.rs:81-90`). Then it prints three lines, measured as `Contract::accepts` measures them, with no headroom:
    - `records <r>`, the number of data records;
    - `record_bytes <b>`, the largest record's length in bytes;
    - `bytes <t>`, their total length.
  - The script prints those four lines. It exits non-zero unless the outcome is `result … effects 1`, within `hyalos.profile/2`, 200,000,000 fuel and 4 MiB (ADR-0139), and `r` is from 1 to 200.
  - On `fetched.input`, the committed contract's `accepts` holds exactly the three measured values.
  - On an input of 201 data records, the outcome line is `outcome refused InputLimit`, and the script exits non-zero.
- **10.5** The independent oracle, `connectors_s_09_1_monitor_oracle_…` in `task-kernel`, holds four things (design §2.14):
  - `fetched.input` is accepted under the committed contract;
  - the same input with one data record more than `accepts.records` is refused `InputLimit` before the guest loads;
  - the contract's `questions` equals its `accepts.records`;
  - `accepts.records` is at most `QUESTION_CEILING`.
- **10.6** The `priority` schema has a `prompt` of at most 512 bytes (`MAX_PROMPT`, `hyalos-os/audit/src/contract.rs:30`) that says what each choice means (design §2.14). The prompt uses only the characters the parser allows: ASCII letters and digits and ` ,.?'()_-` (`hyalos-os/audit/src/contract.rs:266-268`, `Cursor::schema`). `connectors_10_6_…` parses the committed contract and asserts that the `priority` prompt is at most 512 bytes and names each of the three choices. `MAX_PROMPT`, `MAX_ACCEPTED_RECORDS` and `MAX_DATA_BYTES` are private to `hyalos-audit`, so Slice 10's tests write their values (512, 4,092, 16,777,216) as literals, each with a comment citing `contract.rs:28-30`; `QUESTION_CEILING` is public and is named.
  - The default meanings are a plan addition. Severity is compared ASCII case-insensitively, as OSV may give `HIGH` or `MODERATE`:
    - `patch-now`: the severity is high or critical;
    - `patch-this-week`: the severity is moderate;
    - `track`: otherwise, including `-` (no severity).

    The prompt writes these meanings without `:` or `;`, for example `patch-now means the severity is high or critical`, and is never `DEFAULT_INSTRUCTION` (`contract.rs:269`).
  - The question text for each record is its advisory id and its `<severity>` field only, so the model never sees the summary (plan addition).
  - Each meaning reads only the record's `<severity>` field (design §2.10), never a fix the model infers from the summary (answer to DL10, Facilitator for the developer, 2026-11-30).
  - The prompt is written before the measuring run, and its text is recorded in `progress/slice-10.md`.
- **10.7** `hyalos-os/tasks/advisories/packages` equals Slice 4's `hyalos-os/connect/tests/fixtures/osv/packages` byte for byte.
- **10.8** Before Slice 11, the executor runs `advisories.sh`'s non-network forms (10.3) and a stub `live` run of the advisories guest on `fetched.input`, and records their output in `progress/slice-10.md`.
  - The stub run uses the process backend, with `HYALOS_KERNEL` unset, and a fresh temporary `HOME`.
  - A stub run reads no bindings and performs no real effect (design §2.1), so it needs no credential and no KVM.

### Contracts

- The contract, SDK, script, package list and `measure-accepts.sh <input>`: design §2.14 and §2.16 B7. The data records are design §2.10's, one per (entry, advisory) pair (ADR-012).
- `hyalos-os/tasks/advisories/fetched.input` is the connector's output on `packages`, with the final contract, SDK and script as its whole files.
  - This slice's executor fetches it from the real OSV, which needs no credential (design §2.9; prd Assumptions), and commits it.
  - Slice 11 runs on this same file and never fetches anew, so its run stays within `accepts` (design §2.16 B7).
- `hyalos-os/attest/probes/advisories.sh <inputs> <notary state dir> <notary public key file>` or `advisories.sh --print-task <inputs>`.
  - This is a plan addition: `design.md` §2.15 does not list it. The developer kept it in answer to the Planner's open point DL1 at the slice checkpoint (2026-11-30).
  - It follows `one_process.sh` as Slice 7 left it, including its private builds of the monitor and of `hyalos-connect`'s tools (`hyalos-os/attest/probes/one_process.sh:1-264`; design §2.15). It differs in seven ways:
    1. It takes a fetched inputs file instead of framing one, and resolves it with `realpath` before any `cd` or `cargo`.
    2. It requires the bindings file to bind kind `1`.
    3. It runs `live <guest> <inputs> <out>/live.record 1`.
    4. It keeps the run's chain links in `<out>/ledger`.
    5. After the run, it writes `<out>/operator.pub`, derived from the run's own `ledger-key.pem` with `openssl pkey -pubout`, as `public_key` derives it (`hyalos-os/monitor/src/ledger.rs:71`). It never reads the key from the chain links (design §2.16 B3).
    6. It prints `output: <out>`.
    7. It answers its forms as 10.3 gives.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight). Check each of these:
  - `Contract::accepts` (`hyalos-os/audit/src/contract.rs:162-173`), `QUESTION_CEILING` (`contract.rs:15`), `MAX_ACCEPTED_RECORDS` (`contract.rs:28`), `MAX_DATA_BYTES` (`contract.rs:29`) and `MAX_PROMPT` (`contract.rs:30`);
  - the triage `measure-accepts.sh` header and invocation (`hyalos-os/tasks/triage/measure-accepts.sh:1-30`, `:43-48`);
  - `capsules_make_accepts_search` and its `execute_as` call (`hyalos-os/monitor/src/contract_evidence_tests.rs:104`, `:130-140`);
  - `MAX_RECORDS` (`hyalos-os/monitor/src/inputs.rs:19`), which must be at least 204 for the negative run;
  - the `run` command (`hyalos-os/monitor/src/main.rs:751-777`).
- Stop if Slice 4 committed no `hyalos-os/connect/tests/fixtures/osv/packages` (4.5).
- Stop at fetch time if the connector's real fetch on the declared list exits in either of these ways, and choose the list again with the developer:
  - exit 2, zero data records;
  - exit 1, because its (entry, advisory) pairs would pass 200 (A8, 9.7).

  This slice holds design pre-mortem P10's stop, and R9's.
- Stop if the guest's run on `fetched.input` does not finish within the profile, fuel and memory limits of 10.4 (design §2.16 B7).
- Stop if the generated SDK for the triage contract changes (design pre-mortem P9).

### Verify

Local, on the workstation, from the repository root (no KVM test runs):

```bash
m=hyalos-os/Cargo.toml
f=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
fm=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
need()  { local n=$(( $(count "connectors_$1_.*: test$" "$all") - $(count "connectors_$1_.*: test$" "$ign") )); echo "$1 $n"; test "$n" -ge 1; }
cargo fmt --manifest-path $m --all --check
cargo clippy --locked --manifest-path $m --workspace --all-targets --features $f -- -D warnings
cargo clippy --locked --manifest-path $m --workspace --all-targets -- -D warnings
# expected: no output from fmt; no warning from either clippy
all=$(mktemp); ign=$(mktemp); log=$(mktemp)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list > "$all"
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm -- --list --ignored > "$ign"
fail=; for id in s_09_1_e1 s_09_1_monitor_oracle s_09_2 s_09_3_e1 s_09_4_e1 s_05_2_e1 10_1 10_2 10_6; do need "$id" || fail=1; done; test -z "$fail"
# expected: one line per ID with a count of 1 or more
test "$(count 'connectors_10_4_monitor_make_accepts_run: test$' "$ign")" -eq 1
# expected: exit 0 (the measuring test exists and is ignored)
test "$(count 'p task-kernel --bin task-kernel --features test-trust,test-switches' hyalos-os/tasks/advisories/measure-accepts.sh)" -ge 1
test "$(count 'contract_evidence_tests::connectors_10_4_monitor_make_accepts_run' hyalos-os/tasks/advisories/measure-accepts.sh)" -ge 1
# expected: exit 0 (the triage script's invocation, with the full test path)
cmp hyalos-os/connect/tests/fixtures/osv/packages hyalos-os/tasks/advisories/packages
# expected: no output (10.7)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm connectors_ -- --skip _kvm --nocapture 2>&1 | tee "$log"
# expected: every "test result:" line reads "ok. … 0 failed", connectors_s_09_1_monitor_oracle_ included
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file, not counted as passes
python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py
python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/triage/contract hyalos-os/tasks/triage/sdk.py
# expected: exit status 0 for both
bash hyalos-os/tasks/advisories/measure-accepts.sh hyalos-os/tasks/advisories/fetched.input
# expected: exit 0, then "outcome result … effects 1", "records r", "record_bytes b", "bytes t", with r from 1 to 200
diff <(bash hyalos-os/tasks/advisories/measure-accepts.sh hyalos-os/tasks/advisories/fetched.input | tail -n 3) <(grep -o '"accepts":{[^}]*}' hyalos-os/tasks/advisories/contract | sed 's/^"accepts":{//; s/}$//' | tr ',' '\n' | tr -d '"' | tr ':' ' ')
# expected: no output (10.4)
cargo build --release --locked --manifest-path $m -p task-kernel
neg=$(mktemp -d)
for i in $(seq 201); do printf 'GHSA-neg-%03d\tPyPI\tneg\t1.0\tHIGH\tsummary %d\n' "$i" "$i"; done > "$neg/records"
hyalos-os/target/release/task-kernel frame "$neg/neg.input" hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py hyalos-os/tasks/advisories/script.py --lines "$neg/records"
# expected: "framed: 204 records"
bash hyalos-os/tasks/advisories/measure-accepts.sh "$neg/neg.input" > "$neg/out"; echo "exit $?"
test "$(count '^outcome refused InputLimit$' "$neg/out")" -eq 1
# expected: a non-zero exit printed, then exit 0 from test (10.4, negative run)
diff <(bash hyalos-os/attest/probes/advisories.sh --print-task hyalos-os/tasks/advisories/fetched.input 2> /dev/null) <(hyalos-os/target/release/task-kernel task spikes/438/guests/micropython.wasm hyalos-os/tasks/advisories/fetched.input | head -n 1)
# expected: no output (10.3)
bash hyalos-os/attest/probes/advisories.sh --print-task; echo "exit $?"
# expected: "usage: advisories.sh <inputs> <notary state dir> <notary public key file> | advisories.sh --print-task <inputs>", then "exit 2"
bash hyalos-os/attest/probes/advisories.sh --print-task "$(mktemp -d)/missing"; echo "exit $?"
# expected: "refused: cannot read the inputs file", then "exit 2", with no build and no session started
st=$(mktemp -d)
env -u HYALOS_KERNEL HOME="$st" hyalos-os/target/release/task-kernel live spikes/438/guests/micropython.wasm hyalos-os/tasks/advisories/fetched.input "$st/stub.record" stub 0; echo "exit $?"
# expected: "exit 0"; the output is copied into progress/slice-10.md (10.8)
test "$(count 'openssl pkey' hyalos-os/attest/probes/advisories.sh)" -ge 1
test "$(count 'realpath' hyalos-os/attest/probes/advisories.sh)" -ge 1
test "$(count 'realpath' hyalos-os/tasks/advisories/measure-accepts.sh)" -ge 1
# expected: exit 0 (operator.pub per B3; inputs resolved before any cd or cargo)
test "$(grep -o '"prompt":"[^"]*"' hyalos-os/tasks/advisories/contract | wc -c)" -le 524
# expected: exit 0 (the prompt fits MAX_PROMPT; 524 allows for the key and quotes)
cargo xtask lines
# expected: "hyalOS: n / 12000 lines", at most 12000
```

In the PR's CI `hyalos-os` job:

```bash
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
# expected: exit 0
```

Dry-run scenario: the real fetch.

- From the repository root, the executor makes `fetched.input` with `hyalos-os/target/release/hyalos-source-osv hyalos-os/tasks/advisories/packages hyalos-os/tasks/advisories/fetched.input hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py hyalos-os/tasks/advisories/script.py`.
- It needs the network but no credential, and exits `0`.
- Record the exit status and the date in the progress file.

### Pattern to follow

- The triage task: `hyalos-os/tasks/triage/contract`, `script.py:1-84` and `sdk.py`.
- The outcome search:
  - the header and invocation of `hyalos-os/tasks/triage/measure-accepts.sh` (`:1-30`, `:43-48`; ADR-0139, ADR-0146);
  - its ignored test `capsules_make_accepts_search` (`hyalos-os/monitor/src/contract_evidence_tests.rs:104`), with `execute_as` at `:130-140`, `outcome` at `:81-90`, and `generated` at `:53`.
- The developer run script: `hyalos-os/attest/probes/one_process.sh`, as Slice 7 left it.
- Deriving the operator's public key: `public_key` (`hyalos-os/monitor/src/ledger.rs:71`), and the operator-key row of `docs/operations/verify-a-hyalos-record.md:62`.
- The triage SDK's agreement tests: `capsules_s_09_5_e1_check_passes_the_committed_triage_sdk` in `hyalos-os/monitor/tests/generate.rs`.

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Copy Slice 4's `packages` byte for byte to `hyalos-os/tasks/advisories/packages`.
2. Write the first versions of the task's files:
   - the contract, with its `priority` prompt (10.6) and a provisional `accepts`. Record the prompt in the progress file;
   - the generated SDK;
   - the script, with the summary format of S-09.3;
   - `measure-accepts.sh`, from the triage script's invocation, and its ignored test `connectors_10_4_monitor_make_accepts_run`.
3. Fetch `fetched.input` with the current contract, SDK and script, and run `measure-accepts.sh` on it.
4. Finalise `accepts`:
   1. In one edit, set `accepts` to the measured values and `questions` to `accepts.records`.
   2. Regenerate and check the SDK.
   3. Fetch `fetched.input` again with the final whole files, and run `measure-accepts.sh` again.
   4. If its output differs from `accepts`, because OSV changed between fetches, repeat this step.
5. Write the tests of the Verify list:
   - `connectors_s_09_1_e1_…`, and the oracle `connectors_s_09_1_monitor_oracle_…` (10.5);
   - `connectors_s_09_2_…`;
   - `connectors_s_09_3_e1_…` and `connectors_s_09_4_e1_…`, on the stand-in model and Slice 8's stand-in Discord tool;
   - `connectors_s_05_2_e1_…`, `connectors_10_1_…`, `connectors_10_2_…` and `connectors_10_6_…`.
6. Write `advisories.sh` from `one_process.sh`. Check `--print-task`, its usage line and its refusal, then make the stub run (10.8) and record its output.

### Files

- Create: `hyalos-os/tasks/advisories/contract`, `sdk.py`, `script.py`, `packages`, `fetched.input`, `measure-accepts.sh`; `hyalos-os/attest/probes/advisories.sh`; `docs/plans/hyalos-kernel-connectors/progress/slice-10.md`
- Modify: `hyalos-os/monitor/src/contract_evidence_tests.rs` (`connectors_10_4_monitor_make_accepts_run`, the oracle and the other `task-kernel` tests), `hyalos-os/monitor/src/live_tests.rs` (the stand-in Discord runs), `hyalos-os/monitor/tests/generate.rs`

---

## Slice 11 — The second job runs live on KVM, and its record replays and audits

Issue: #570 · Depends on: Slice 2, Slice 10 · Stories: S-07, S-10 · Map: Run, Effect, Judge

### Outcome

The advisories task runs live on the committed `hyalos-os/tasks/advisories/fetched.input`. The run uses the developer's KVM host (`bot1`, README Open questions), a real model, a real notary and the real Discord binding.

- Its summary appears in the channel.
- Its evidence is committed in `hyalos-os/evidence/advisories/`: the record, data, presentations, keys, chain links and audit report.
- The record replays and audits, and a changed body fails both replay and audit.
- No credential byte or part of the webhook URL is in any committed file or saved output.

This is a developer slice. Only the committed tests that come after the run can be written by an executor.

### Acceptance

- **S-10.2** (S-10.2.e1, prd row): on the KVM host with a real model, notary and webhook, `live` runs. Three outcomes prove it:
  - `sent: <receipt>` is printed, as `live: sent: discord:<digits>` in the run's output;
  - the summary is in the channel;
  - the record is committed under `hyalos-os/evidence/advisories/`.

  The run's inputs are the committed `fetched.input`, which a separate Verify line checks byte for byte (prd S-10.2; design §2.16 B7).
- **S-10.3** (S-10.3.e1): three committed tests on the evidence record, in a new integration test `hyalos-os/monitor/tests/advisories_evidence.rs`. Cargo gives `CARGO_BIN_EXE_task-kernel` only to integration tests (design §6, S-10.3.e1 row; `hyalos-os/monitor/tests/audit_cli.rs:99`).
  - They run the built `task-kernel replay` and `task-kernel audit` as child processes.
  - The file starts `#![cfg(feature = "test-trust")]`, as `hyalos-os/monitor/tests/audit_cli.rs:4` does.
  - The audits run offline as `Check::run` sets its child (`hyalos-os/verify/tests/cli.rs:93-125`): the child's environment is cleared, then `PATH`, `HOME=/nonexistent` and these are set with `Command::env`:
    - the committed `evidence/advisories/ledger/` as both the links and the stand-in log (`HYALOS_TRUST_LOG_DIR`);
    - `HYALOS_TRUST_LOG_KEY` at `hyalos-os/audit/tests/golden/log.pub`.

    No test reaches the public log.
  - If the record replays only on KVM, the replay legs end `_kvm`. They write `built_kernel`'s bytes to a temporary file and set `HYALOS_KERNEL` to it (`release_switches.rs:111`, `built_kernel`; `:252-257`), and skip as `machine_gate` decides (`hyalos-os/monitor/tests/release_switches.rs:90-131`): it fails, rather than skips, when `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK` is set (`:100-105`). The choice is recorded in `progress/slice-11.md`.
  - `connectors_s_10_3_e1_monitor_untampered_audit_…` audits the untampered record and expects success.
  - `connectors_s_10_3_e1_monitor_tampered_replay_…` replays the record with one body byte changed and expects `ReplayDiverged`.
  - `connectors_s_10_3_e1_monitor_tampered_audit_…` audits that changed record and expects the audit to fail. It asserts the failure message literally, and that literal is recorded in `progress/slice-11.md` when the test is written.
- **S-07.1** (live side, S-07.1.e1): the committed report holds the `SOURCE_LIMIT` line once.
- **S-10.4** (live side): every step below that needs the webhook, the provider key or the notary is the developer's and gives its exact commands.
- **11.1** M3's searches find no byte of the webhook URL, its id segment or its token segment in the evidence, the chain links or the saved output of the run (design §2.16 A15). The same searches run for each value in the measurement home's `anthropic.key` and in `github.token` if one exists there, though neither is bound to a tool in this run (design §2.16 A15).
- **11.2** `hyalos-os/evidence/advisories/README.md` holds each of these fixed sentences once (prd S-10.2, answer to PT11; the fifth is a plan addition, from `docs/operations/verify-a-hyalos-record.md:62`):
  - `The developer held both the operator's and the customer's roles for this run.`
  - `The developer wrote the bindings for this run.`
  - `The developer authorised the task identity that task printed.`
  - `This record shows the mechanism, not independence.`
  - `A verifier must confirm operator.pub through a separate channel, never from this folder.`
- **11.3** The run uses a fresh measurement `HOME`: a new, empty directory outside the repository, made for this run. Before the setup, it holds no `ledger-key.pem`, no chain and no notary state, so the ledger key and the links are this run's only (`hyalos-os/attest/probes/one_process.sh:9-13`).

### Contracts

- Evidence folder: design §2.15 and prd S-10.2.
  - The notary's public key is committed as `notary public` prints it.
  - `operator.pub` is derived from the run's own `ledger-key.pem` with `openssl pkey -pubout`, as `public_key` derives it (`hyalos-os/monitor/src/ledger.rs:71`; design §2.16 B3).
  - Neither key is taken from the record or its links.
- Inputs: the committed `hyalos-os/tasks/advisories/fetched.input`, with no fresh fetch (design §2.16 B7).
  - The evidence holds a copy, `advisories.input`, which must equal it byte for byte.
  - The identity the notary authorises is `task`'s identity on that file, so the authorisation binds these inputs.
- Chain links: the run's links are committed under `hyalos-os/evidence/advisories/ledger/`. That folder holds each link `NNNNN.json`, any `NNNNN.ots` timestamp the run received (`hyalos-os/monitor/src/ledger.rs:149`, `Ledger::timestamp`), and, beside each link, the public log's own reply `NNNNN.rekor.json`, which the monitor writes for every link it logs (`hyalos-os/monitor/src/ledger.rs:113`, `Ledger::append`); those replies are what the stand-in reader reads, and they verify under `audit/tests/golden/log.pub` (design §6, S-10.3.e1) (design §2.15; the developer's answer to the Planner's open point DL3 at the slice checkpoint, 2026-11-30). The committed tests audit them offline as the stand-in log too, so no separate stand-in log is committed.
- Committed tests: design §6, S-10.3.e1 row.
- Bindings for the run: design §2.2, with one line, `1 discord $HOME/.config/hyalos-spike/discord.webhook` (plan addition: the file name). The webhook file and the bindings file are operator files outside the repository, and no Files list holds them.
- Setup: as `one_process.sh`'s header requires (`hyalos-os/attest/probes/one_process.sh:9-13`), with ADR-026 of `docs/plans/hyalos-kernel-capsules` for the notary's state. The setup provides:
  - the fresh measurement `HOME` of 11.3, with `XDG_STATE_HOME` set;
  - the provider key `anthropic.key` (the file format at `docs/operations/provider-keys.md:14-18`, "The file");
  - the operator transport key, made by `attest link-key` (`hyalos-os/attest/src/main.rs:645-649`);
  - a notary state directory whose notary has made its key, with a fresh canary pass;
  - a built kernel image at `kernel-image/target/x86_64-unknown-none/release/hyalos-kernel`, the path without which the probe refuses (`one_process.sh:47`, `:76`).
- `advisories.sh`: Slice 10's contract.
- Known gaps, recorded here as in the plan's opening: the probe scripts are not run again after Slice 7, and kind `0`'s real tool never posts to the real GitHub. Of the effect tools, only kind `1`'s runs against the real service, in this slice.

### Stop conditions

- Stop if a contract this slice depends on has drifted from `context.md` (preflight):
  - the `replay` and `audit` arms (`hyalos-os/monitor/src/main.rs:962`, `:871`);
  - `audit_inputs` (`main.rs:688-711`);
  - `Check` (`hyalos-os/verify/tests/cli.rs:93-125`);
  - `CARGO_BIN_EXE_task-kernel` in `hyalos-os/monitor/tests/audit_cli.rs:99`;
  - `machine_gate` and `built_kernel` (`hyalos-os/monitor/tests/release_switches.rs:90-131`).
- Stop if the measurement `HOME` is not empty when the setup starts (11.3).
- Stop if `advisories.sh` or `live` refuses before `committed:`. Record the refusal line, and do not re-run under a new authorisation until the cause is known.
- Stop if the evidence's `advisories.input` differs from `tasks/advisories/fetched.input` by any byte.
- Stop if any search in 11.1 finds a match. Commit nothing, and rotate the webhook.
- Stop if replay or audit of the committed record fails.
- Stop if the committed links do not audit offline as design §6's S-10.3.e1 row gives, that is, as both links and stand-in log under `hyalos-os/audit/tests/golden/log.pub`. Take it to the developer, and do not commit a separate log.

### Verify

These are developer steps on the KVM host `bot1`, never on the developer's workstation. All the developer blocks run in one shell, so variables carry over.

Setup (developer), from the repository root. The cargo and rustup homes, and the developer's usual home, are kept before `HOME` changes:

```bash
count() { local n; n=$(grep -c -- "$1" "$2") || n=0; echo "$n"; }
export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
usual=$HOME
umask 077
export HOME=$(mktemp -d /var/tmp/hyalos-measure-home.XXXXXX)
test -z "$(ls -A "$HOME")" && echo fresh
# expected: "fresh" (11.3)
export XDG_STATE_HOME=$HOME/state
mkdir -p "$HOME/.config/hyalos-spike" "$XDG_STATE_HOME"
install -m 600 "$usual/.config/hyalos-spike/anthropic.key" "$HOME/.config/hyalos-spike/anthropic.key"
install -m 600 "$usual/.config/hyalos-spike/discord.webhook" "$HOME/.config/hyalos-spike/discord.webhook"
printf '1 discord %s\n' "$HOME/.config/hyalos-spike/discord.webhook" > "$HOME/.config/hyalos-spike/bindings"
chmod 600 "$HOME/.config/hyalos-spike/bindings"
cd hyalos-os
cargo build --release --locked -p attest --bins
(cd kernel-image && cargo build --release --locked)
test -s kernel-image/target/x86_64-unknown-none/release/hyalos-kernel && echo kernel
# expected: "kernel"
operator_public=$(target/release/attest link-key "$HOME/.config/hyalos-spike/operator-transport.key")
state=$XDG_STATE_HOME/notary; mkdir -m 700 "$state"
target/release/notary --listen 127.0.0.1:7047 --dir "$state" --operator-transport-public "$operator_public" --stop-on-stdin-close < /dev/null
# expected: the notary makes its key and prints `signing …`, then stops when its standard input closes (ADR-026; `attest/src/bin/notary.rs:1276`, `signing_key` in `run`; it prints at `:1300-1303`); the probe later starts its own notary on the same state directory, as one_process.sh does
target/release/notary public --dir "$state" > "$XDG_STATE_HOME/notary.pub"
target/release/canary check --dir "$state" --credential "$HOME/.config/hyalos-spike/anthropic.key"
target/release/canary status --dir "$state"; echo "exit $?"
# expected: "exit 0" (a fresh canary pass)
```

The run (developer), from `hyalos-os/`:

```bash
in=tasks/advisories/fetched.input
identity=$(bash attest/probes/advisories.sh --print-task "$in")
echo "$identity"
# expected: one line, the task identity
target/release/notary authorize --dir "$state" --task "$identity" --attempts 1 > "$state/authorisation"
test -s "$state/authorisation" && echo authorised
# expected: "authorised" (the probe refuses without a non-empty $state/authorisation and reads its identifier from it: one_process.sh:73 and :89, Step 2's checks; notary authorize prints the identifier: attest/src/bin/notary.rs:492, authorize)
bash attest/probes/advisories.sh "$in" "$state" "$XDG_STATE_HOME/notary.pub" | tee "$XDG_STATE_HOME/advisories.out"
# expected: "output: <out>", "live: committed: link …", then "live: sent: discord:<digits>"; the summary is in the channel (S-10.2.e1)
out=$(sed -n 's/^output: //p' "$XDG_STATE_HOME/advisories.out")
test -d "$out" && echo "out $out"
# expected: "out <the output directory>"
```

The evidence (developer), from `hyalos-os/`:

```bash
mkdir -p evidence/advisories
cp -r "$out/live.record" "$out/live.record.salt" "$out/live.record.attest" "$out/ledger" tasks/advisories/packages "$XDG_STATE_HOME/notary.pub" evidence/advisories/
cp "$in" evidence/advisories/advisories.input
cmp evidence/advisories/advisories.input tasks/advisories/fetched.input
# expected: no output (the run's inputs are the committed fetched.input, byte for byte)
openssl pkey -in "$HOME/.config/hyalos-spike/ledger-key.pem" -pubout -out evidence/advisories/operator.pub
cmp evidence/advisories/operator.pub "$out/operator.pub"
# expected: no output (both derived from the run's ledger-key.pem, B3)
cargo build --release --locked -p task-kernel
HYALOS_KERNEL=kernel-image/target/x86_64-unknown-none/release/hyalos-kernel target/release/task-kernel replay ../spikes/438/guests/micropython.wasm evidence/advisories/live.record
# expected: "replay identical"
# This audit is the release build's, on the developer's networked host: it reads the public log. The committed tests audit offline instead.
target/release/task-kernel audit evidence/advisories/live.record evidence/advisories/ledger --operator-public evidence/advisories/operator.pub --notary-public evidence/advisories/notary.pub --guest ../spikes/438/guests/micropython.wasm > evidence/advisories/live.record.report; echo "exit $?"
# expected: "exit 0"
test "$(grep -cxF 'not proven: the record does not show that its inputs came from their source, or that its effect was delivered' evidence/advisories/live.record.report)" -eq 1
# expected: exit 0 (S-07.1.e1)
w="$HOME/.config/hyalos-spike/discord.webhook"
grep -rlF -f <(grep -v '^$' "$w") evidence/advisories "$out" "$XDG_STATE_HOME/advisories.out" || true
grep -rlF -f <(cut -d/ -f6 "$w" | grep -v '^$') evidence/advisories "$out" "$XDG_STATE_HOME/advisories.out" || true
grep -rlF -f <(cut -d/ -f7 "$w" | grep -v '^$') evidence/advisories "$out" "$XDG_STATE_HOME/advisories.out" || true
# expected: no output from any of the three (11.1)
for k in "$HOME/.config/hyalos-spike/anthropic.key" "$HOME/.config/hyalos-spike/github.token"; do test -f "$k" || continue; grep -rlF -f <(grep -v '^$' "$k") evidence/advisories "$out" "$XDG_STATE_HOME/advisories.out" || true; done
# expected: no output (11.1: no byte of the provider key or of a GitHub token)
for s in "The developer held both the operator's and the customer's roles for this run." "The developer wrote the bindings for this run." "The developer authorised the task identity that task printed." "This record shows the mechanism, not independence." "A verifier must confirm operator.pub through a separate channel, never from this folder."; do test "$(grep -cF "$s" evidence/advisories/README.md)" -eq 1 || echo "missing: $s"; done
# expected: no output (11.2)
test "$(awk '/^## Slice /{s=$3} s!="" && /discord\.webhook|github\.token|anthropic\.key/{print s}' ../docs/plans/hyalos-kernel-connectors/plan.md | sort -un | tr '\n' ' ')" = "4 11 "
# expected: exit 0 (S-10.4)
```

The committed tests (executor or developer), from the repository root, after the evidence is committed:

```bash
m=hyalos-os/Cargo.toml
fm=task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
kvmgate() { local files; files=$(grep -rlE --include=*.rs 'fn connectors_[a-z0-9_]*_kvm\(' hyalos-os) || return 0; awk 'FNR==1{if(n!=""&&!k)print f": "n; n=""} /^[[:space:]]*\/\//{next} /fn connectors_[a-z0-9_]*_kvm\(/{if(n!=""&&!k)print f": "n; n=$0; k=0; f=FILENAME; next} n!=""&&/^[[:space:]]*(pub(\([^)]*\))?[[:space:]]+)?((const|async|unsafe|extern)[[:space:]]+)*fn[[:space:]]/{if(!k)print f": "n; n=""} n!=""&&/(kvm_backend|machine_gate)\(/{k=1} END{if(n!=""&&!k)print f": "n}' $files; }
kvmgate
# expected: no output (any _kvm replay leg gates through machine_gate)
log=$(mktemp)
cargo test --release --locked --manifest-path $m -p task-kernel --features $fm --test advisories_evidence -- --skip _kvm --nocapture 2>&1 | tee "$log"
# expected: every "test result:" line reads "ok. … 0 failed"; 3 passed if every leg runs on the process backend, fewer if the replay legs are _kvm
grep '^skipped:' "$log" || true
# expected: any lines printed are copied into the progress file, not counted as passes
id=$(gh run list --commit "$(git rev-parse HEAD)" --workflow ci.yml --limit 1 --json databaseId -q '.[0].databaseId')
test -n "$id" && echo "run $id"
# expected: "run <id>"
test "$(gh run view "$id" --json conclusion -q .conclusion)" = success
test "$(gh run view "$id" --log | grep -cE 'connectors_s_10_3_e1_monitor_(untampered_audit|tampered_replay|tampered_audit)[a-z0-9_]* \.\.\. ok')" -eq 3
# expected: exit 0
```

Dry-run scenarios: each ID is proven by the steps above.

- S-10.2.e1 and S-07.1.e1 are the run and the report check.
- S-10.3.e1 is the three committed tests.
- M3 is 11.1's searches.

Record each line of output against its ID in `progress/slice-11.md`. Also record the channel's message as the developer saw it, the S-10.3.e1 backend choice, and the tampered audit's literal.

### Pattern to follow

- A committed live evidence folder with its keys: `hyalos-os/evidence/out/two-machines-slice5/` (`notary.pub`, `operator.pub`, `record.json`, `.attest`, `.salt`).
- An integration test that runs the built monitor's `audit` offline: `hyalos-os/monitor/tests/audit_cli.rs` (`CARGO_BIN_EXE_task-kernel` and its environment at `:99-110`), and `Check::of` and `run` (`hyalos-os/verify/tests/cli.rs:93-125`).
- A KVM leg in an integration test: `machine_gate` and `built_kernel` (`hyalos-os/monitor/tests/release_switches.rs:90-131`).
- Deriving the operator's public key: `public_key` (`hyalos-os/monitor/src/ledger.rs:71`), and the operator-key row of `docs/operations/verify-a-hyalos-record.md:62`.
- The developer's setup, run and refusals: the header and Steps 2 to 4 of `hyalos-os/attest/probes/one_process.sh` (`:9-13`, `:63-90`, `:168-182`).

### Suggested path

Default route. You may deviate if every mandatory item still holds; record why.

1. Do the setup above: the fresh measurement `HOME`, the keys, the builds, the notary's key and the canary pass.
2. Print the identity of the committed `fetched.input`, authorise it, and run.
3. Before committing anything:
   1. Copy the evidence, with its chain links under `ledger/`.
   2. Check the inputs copy with `cmp`, and derive `operator.pub`.
   3. Replay, audit, and run the three searches.
4. Write `evidence/advisories/README.md` with the five sentences of 11.2.
5. An executor may then write `hyalos-os/monitor/tests/advisories_evidence.rs` with the three S-10.3.e1 tests. Each runs `task-kernel` as a child, and the audits run offline:
   - `connectors_s_10_3_e1_monitor_untampered_audit_…`;
   - `connectors_s_10_3_e1_monitor_tampered_replay_…`;
   - `connectors_s_10_3_e1_monitor_tampered_audit_…`.

   Record the backend choice and the tampered audit's literal in the progress file.

### Files

- Create: `hyalos-os/evidence/advisories/` (`live.record`, `.salt`, `.attest/`, `ledger/`, `advisories.input`, `packages`, `notary.pub`, `operator.pub`, `live.record.report`, `README.md`), `hyalos-os/monitor/tests/advisories_evidence.rs`, `docs/plans/hyalos-kernel-connectors/progress/slice-11.md`
