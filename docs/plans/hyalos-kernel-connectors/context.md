# Context — what exists today

Every citation below was checked on 2026-11-30 at commit `a4a448e`. Preflight (README rule 2) means
re-checking the ones your slice touches.

All paths are relative to the repository root. Where a row says "no code exists today", the repository holds nothing for that area, so there is nothing to cite beyond the nearest existing pattern. Slice numbers are assigned in `plan.md`; this file keeps the Fate only.

## 1. Repository shape

- **Two Cargo workspaces.** The root workspace holds Hyalos v1 (`core/`, `crates/`). hyalOS is a separate workspace in `hyalos-os/`, with its own lockfile and `deny.toml`, and nothing in `core/` depends on it (`CLAUDE.md:49`, ADR-0130). This pack touches only `hyalos-os/`, plus `docs/` (ADRs) and possibly `crates/xtask` (budget, unsafe list).
- **hyalOS members.** `monitor` (package `task-kernel`), `attest`, `attest-check`, `profile`, `audit` (package `hyalos-audit`), `verify` (`hyalos-os/Cargo.toml:3`). The kernel image and the guest are excluded: each is a workspace of its own with its own manifest and lockfile (`hyalos-os/Cargo.toml:4-6`). Other directories hold data and evidence: `hyalos-os/tasks/`, `hyalos-os/generate/`, `hyalos-os/evidence/`, `hyalos-os/review/`.
- **Languages.** Rust (edition 2024) for the monitor, audit, attest and verify (`hyalos-os/monitor/Cargo.toml:4`). The SDK generator is Python, standard library only, and is not counted in the line budget (`hyalos-os/generate/generate.py:1-14`). Task scripts are Python run by a MicroPython guest compiled to WebAssembly (`hyalos-os/monitor/src/contract_evidence_tests.rs:21`).
- **How a live run is wired today.** The `live` command takes `<guest> <inputs> <record> <owner/repo> <issue>` (`hyalos-os/monitor/src/main.rs:721`). It reads a framed inputs file (`main.rs:794`, `inputs::read_inputs`), parses record 0 as the contract (`main.rs:796-801`), refuses a record path already in use (`main.rs:804`), checks the machine runner (`main.rs:809`) and builds a `Live` from the repository, the issue and the notary settings (`main.rs:813-823`). `declared_run_as` then writes the intent link, binds the run to it and refuses with `NotaryUnreachable` if no notary is configured, before the guest starts (`main.rs:613`, `main.rs:635-644`). The guest's `effect` call reaches `Mode::effect`, and `Mode::Live` answers it with `live.notify(body)` whatever the kind (`main.rs:98-113`, `main.rs:109`).
- **Two tools the monitor starts today, and how each gets its secret.** The monitor starts `attest` for each model call, giving it the notary's settings as environment variables and the question on standard input (`hyalos-os/monitor/src/live.rs:73-79`, `live.rs:310-315`, `live.rs:188-238`). `attest` reads the model credential itself, from the file `$HOME/.config/hyalos-spike/anthropic.key` (`hyalos-os/attest/src/main.rs:174-198`, `main.rs:550`), so the monitor never holds it. The monitor starts `gh` for kind `0` (`live.rs:355-364`) and gives it no credential: `gh` uses whatever login the operator's machine holds. No code hands a credential to any tool through a file descriptor.
- **The holder.** The monitor process (ADR-0132 calls it the holder) keeps the chain and the tools that reach the model and GitHub. ADR-0132 confines only the machine runner, not the holder (`docs/adr/0132-the-hyalos-machine-runner-is-confined.md:7` for the runner, `:32` and `:37` for the holder).
- **Line budget.** hyalOS non-test code is capped at 12,000 lines, and raising it takes a new ADR (`crates/xtask/src/hyalos.rs:14`, `BUDGET`). Test files, `tests/` directories and everything after `#[cfg(test)]` are not counted (`crates/xtask/src/hyalos.rs:44-52`). Today `cargo xtask lines` prints `hyalOS: 10448 / 12000 lines (87.1%)`, so 1,552 lines remain. Per crate: attest 3661, monitor 3031, audit 2304, attest-check 574, verify 192, kernel-image 430, guest 188, profile 68.
- **`unsafe` is allowed only in listed files.** `monitor/src/live.rs` is on the list, for ending the tool's process group (`crates/xtask/src/hyalos.rs:16-39`, `hyalos-os/monitor/src/live.rs:5-6`, `live.rs:180-184`). A new file that needs `unsafe` joins the list in review.
- **Conventions that bind new code.** Fail closed, and echo nothing: a secret never reaches `Debug`, an error message or a log line (`CLAUDE.md:25-26`). Docs rules: an ADR is one file under `docs/adr/` from `0000-template.md`, with a row in `docs/adr/README.md`, and an Accepted ADR is never edited (`CLAUDE.md:7-14`). The highest ADR today is 0146 (`docs/adr/README.md:162`), so the next number is 0147. A pack's own decisions live in `<pack>/decisions/ADR-NNN-*.md`; the capsules pack also has repository ADRs under `docs/adr/` (`docs/plans/hyalos-kernel-capsules/decisions/ADR-032-accepts-records-cap-and-repository-adr-acceptance.md`).
- **Parent and sibling packs.** This pack's parent is `docs/plans/hyalos-kernel/` (`README.md`, `coverage.md`, `pack-briefs.md`). The brief for this pack is `docs/plans/hyalos-kernel/pack-briefs.md:117-125`, and the parent lists "A second, non-GitHub job" as owned by `connectors` (`docs/plans/hyalos-kernel/coverage.md:61`). No `docs/plans/hyalos-kernel-engine/` folder exists yet, so nothing there can be cited.

## 2. What this work changes

### Connector tools and the credential handoff

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/monitor/src/live.rs` | 111-129 | `Live` holds `repo`, `issue`, the optional `Attest` (tool, record dir, notary settings), the question count, the intent hash, the contract, and in tests `notify_program` | changed (a destination and credential per kind replace `repo` and `issue` as the only effect state) |
| `hyalos-os/monitor/src/live.rs` | 186-238 | `run_tool` starts a tool in its own process group with stdin piped and stdout piped, stderr null, a 35-second limit and a 64 KiB output cap, and ends the group on failure | kept as the pattern to follow for starting a tool; it writes only the question to stdin, so a credential handoff by descriptor is not there |
| `hyalos-os/attest/src/main.rs` | 174-198 | `attest` reads the model credential from `$HOME/.config/hyalos-spike/anthropic.key` | kept (see DS2) |
| `hyalos-os/Cargo.toml` | 3 | The workspace's member list: `monitor`, `attest`, `attest-check`, `profile`, `audit`, `verify` | changed (each new connector tool is a program of its own; they live in the new member `hyalos-os/connect/`, design §1) |
| `hyalos-os/monitor/Cargo.toml` | 20 | `ureq = "2"` is already a dependency of the monitor, and of `audit` (`hyalos-os/audit/Cargo.toml:25`) | see DS1 |
| `hyalos-os/review/scope.toml` | 327-333 | `ureq 2.12.1` already has a row, covered, "the HTTPS client the audit and the monitor reach the public log with" | changed only if a new direct dependency is added (a direct dependency with no row fails `cargo xtask review-scope`, `docs/adr/0135-*.md`) |

### Operator bindings

| File | Lines | What it does now | Fate |
|---|---|---|---|
| (no code exists today) | | Nothing binds an effect kind to a destination or a credential. Kind `0`'s destination is the `<owner/repo> <issue>` the operator types on the `live` command line (`hyalos-os/monitor/src/main.rs:721`, `main.rs:818-820`). The contract grants kinds only, and its `may_touch` list is integers (`hyalos-os/audit/src/contract.rs:118-132`) | new |
| `hyalos-os/monitor/src/live.rs` | 73-79, 90-108 | The nearest existing operator-side configuration: five `HYALOS_*` environment settings the monitor passes to `attest`, read by `Attest::from_env`, which returns `None` unless every one is set and `HYALOS_ATTEST`, the tool's path, is set too (`live.rs:91-93`) | kept; a pattern, not a decision (the tools live in `hyalos-os/connect/`, design §1) |
| `hyalos-os/monitor/src/main.rs` | 796-826 | The `live` command's refusals before the guest loads and before any chain link: wrong argument count, no contract in record 0, record path in use, machine runner unusable. All but two are fixed strings; a missing contract is `Reason::BadContract` printed with `Debug` (`main.rs:800`), and an unreadable inputs file prints `Reason::BadInputs` the same way (`hyalos-os/monitor/src/inputs.rs:34`) | changed (a run granting a kind with no binding is refused at this stage, per the Brief) |
| `hyalos-os/audit/src/record.rs` | 24-70 | `Reason` is a closed enum with no reason for an unbound kind | see DS5 |

### Kind `0` and the new effect kind

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/monitor/src/live.rs` | 338-381 | `Live::notify` rejects a body that contains the fence `~~~~` (`EffectFailed`), wraps the body in a fixed text and a `~~~~text` fence, runs `gh issue comment <issue> --repo <repo> --body-file -` with the body on stdin and no environment change, and accepts a reply whose first line starts `https://github.com/` as the receipt | changed (the `gh` login gives way to a token handed through the new handoff). `Live::notify` does not use `run_tool`: it has no process group, no time limit and no output cap, and waits with `wait_with_output` (`live.rs:355-379`). Two probe scripts check `gh auth status` and call `live` with `<owner/repo> <issue>` (`hyalos-os/attest/probes/one_process.sh:74`, `:246-247`; `two_machines.sh:83`), and `hyalos-os/attest/tests/canary.rs:623` stubs `gh` |
| `hyalos-os/monitor/src/main.rs` | 98-113 | `Mode::effect`: `Record` and `Forced` give an empty receipt; `Live` calls `notify(body)` and ignores `kind`; `Replay` calls `ReplaySource::sent` | changed (the live arm must choose by kind) |
| `hyalos-os/audit/src/contract.rs` | 31-32, 118-132 | `KINDS` is `[NOTIFY]`. A contract naming another kind, or kinds not strictly ascending, is no contract | changed (learns the new kind) |
| `hyalos-os/audit/src/record.rs` | 12-17, 113-119 | `MAX_BODY` 65,536, `MAX_EFFECTS` 1, `NOTIFY = 0`, and `EffectRecord { kind, body_hex, receipt }`, so a record holds the body | changed (a constant for the new kind) |
| `hyalos-os/audit/src/replay.rs` | 72-82, 117-128, 131-143, 226-259 | Replay's `sent` compares only `kind` and `body_hex` to the record (kind-agnostic). `Grants::legacy` grants `NOTIFY` to versions 1 to 4. `pre_effect` refuses a kind not in `may_touch` (`UnknownEffect`) and a second effect (`EffectLimit`). `Host::effect` records the body and receipt | kept for the reading of effects (no kind is named in `sent`); `legacy` is kept |
| `hyalos-os/monitor/src/runner.rs` | 166-168, 422-446, 780-790 | The machine runner's channel carries `PreEffect(kind)` then `Effect(kind, body)`; the host checks the kind with `pre_effect` first | kept |
| `hyalos-os/ABI.md` | 83-85, 95-102, 120-125 | The pinned `hyalos.abi/2` section: `effect` is `(kind, ptr, len) -> 0`, "Kind `0` sends one notification", refusals `UnknownEffect`, `EffectLimit`, `TooLarge`, `BadPointer`, `EffectFailed`, `ReplayDiverged` | kept (a section "is never edited once a backend implements it": `hyalos-os/monitor/src/abi_tests.rs:12-26`, pinned digest of `hyalos.abi/2` at line 22); whether a kind's meaning lives here is the Brief's open question |
| `hyalos-os/verify/src/main.rs` | whole file | No effect kind is named anywhere in `hyalos-os/verify/src/` (a search for `NOTIFY`, `may_touch` and `EffectRecord` finds nothing there); the verifier reaches effects only through replay | kept |
| `hyalos-os/generate/generate.py` | 29, 152-196, 245-252, 281-303 | `KINDS = {0: ("notify", "team")}` names a group and a method, but only the method is read (`generate.py:298`); the class `_Notify` and `task.notify` are hard-coded (`generate.py:247`, `:303`), and `hyalos-os/monitor/tests/generate.rs:89` pins the public members to `ask` and `notify`. `parse` refuses a kind not in `KINDS`. `generate` writes a `_Notify` class and `task.notify` when `may_touch` is not empty | changed (learns the new kind and names its SDK method) |
| `hyalos-os/tasks/triage/sdk.py` | 1-2, 17-19, 44 | The committed SDK for the triage contract: `task.notify.team(body)` calls `_hyalos.effect(0, bytes(body))`. Its first lines name the contract it was generated from | kept (a new contract gets a new SDK) |
| `hyalos-os/tasks/corpus/` | `bad/`, `good/`, `base` | The corpus of contracts both parsers must agree on: `Contract::parse` accepts every `good/` file and refuses every `bad/` file (`hyalos-os/monitor/src/contract_tests.rs:593-625`), and the generator is held to the same corpus (`hyalos-os/monitor/tests/generate.rs`) | changed (cases for the new kind, good and bad) |

### The source connector

| File | Lines | What it does now | Fate |
|---|---|---|---|
| (no code exists today) | | No program fetches a source. The only way inputs arrive is a file the operator frames by hand: `frame <out> <file>... [--lines <file>]` writes the file and `read_inputs` reads it | new |
| `hyalos-os/monitor/src/inputs.rs` | 1-83, 97-119 | The framed inputs file `hyalos.inputs/2`: magic, a `u32` count of at most 4,096 (`MAX_RECORDS`), then length-prefixed records each up to `RECORD_MAX`; `frame` writes it, `parse` reads it and refuses anything else | kept (the source connector's output form; it can use the `frame` command's form) |
| `hyalos-os/monitor/src/kvm.rs` | 40, 323 | `RECORD_MAX` is the heap's size, 0x100_0000 bytes (16,777,216) | kept |
| `hyalos-os/ABI.md` | 83 | `read` copies input record `index` to the guest; record 0 is the contract | kept |
| `hyalos-os/audit/src/contract.rs` | 12-30, 137-146, 162-173 (`Contract::accepts`) | `accepts` limits: records at most 4,092, a record at most 16,777,216 bytes, total data at most 16,777,216 bytes; a code record at most 16,384 bytes (`SOURCE_CAP`); a run outside them is `InputLimit` before the guest loads | kept |

### The second job: contract, script, SDK, record, report

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/tasks/triage/contract` | 1 | The contract of the committed version 5 records: one `choice` schema `classify` (bug, feature, security, other), `may_touch` `[0]`, `questions` 200, `code` 2, `accepts` 200 records of at most 720 bytes (144,000 bytes), `returns` 4,096 bytes. The file has no newline | kept (a second contract is added beside it) |
| `hyalos-os/tasks/triage/script.py` | 1-84 | The triage script: reads at most 200 records of the form `<number>\t<title>`, asks `task.ask.classify(title)`, builds a digest of counts plus `security` lines, and calls `task.notify.team(digest)` once, then `task.finish` | kept (a second script is added beside it) |
| `hyalos-os/tasks/digest/contract` | 1 | The contract of the older digest task | kept |
| `hyalos-os/tasks/triage/measure-accepts.sh` | 1-30 (header of 175 lines) | The outcome search for the largest accepted record on the process backend, run for each of four fills (ascii, 2, 3, 4), with `derive`, `declared` and `input` modes (`:5-12`; ADR-0139, ADR-0146) | kept as the pattern for fixing a second contract's `accepts` |
| `hyalos-os/evidence/contract/` | `*.record`, `data/` | The committed records of the triage contract's runs and their data files. They are process-backend records whose effect receipt is empty; the golden version 5 records in `hyalos-os/audit/tests/golden/v5/` carry a stand-in receipt, and the only records with a real GitHub receipt are version 1 runs under `hyalos-os/evidence/out/` | kept (a second job's live record is committed beside them, or elsewhere; see DS6) |
| `hyalos-os/audit/src/report.rs` | 11, 27-112 | `RUNTIME_LIMIT` is the sentence every contract task's report must carry: the record proves what the runtime computed, not that the script ran as its source reads, since hostile data may have chosen the labels asked, the notification's body or the result. `audit_report` pushes it at line 108. `hyalos-os/verify/tests/cli.rs:209-260` pins its text | kept; changed if the report must also say that inputs were fetched by a source nobody attests (the Brief's "limit belongs in the audit report") |
| `hyalos-os/audit/src/replay.rs` | 481-523 | `execute_with` for version 5: parse the contract from record 0 (`BadContract`), check the data against `accepts` (`InputLimit`), set the grants from the contract, then run | kept |
| `hyalos-os/monitor/src/live.rs` | 20, 284-336 | `infer` sends the schema's canonical type to `attest`, reads the label from the tool's closed reply and requires a presentation whose hash matches. The four-way labels are the triage contract's | kept |

### The outsider rule, as an ADR

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `docs/adr/0103-policy-releases-an-issue-written-only-by-the-repository-s-writers.md` | 1-12 | v1's rule: an issue written only by the repository's writers is released by policy; text from an outsider waits for the operator (status Accepted). hyalOS has no such rule today | kept (v1's; the hyalOS ADR is new) |
| `docs/plans/hyalos-kernel/README.md` | 54 | The parent's statement: "a task from an outsider waits, and an outsider is anyone who could not already do this themselves (ADR-0103)" | kept |
| `docs/plans/hyalos-kernel-capsules/decisions/ADR-001-one-authorisation-per-run.md` | 1-3 | The customer authorises the exact task, inputs included, before each run | kept |
| `docs/adr/README.md` | 162 | The ADR index's last row, ADR-0146 | changed (a row for the new ADR) |

## 3. Shared mechanics to reuse

- **Start a tool, write one stdin payload, cap its output, end its group.** `run_tool(command, question)` in `hyalos-os/monitor/src/live.rs:188-238`. It sets `process_group(0)`, pipes stdin and stdout, nulls stderr (`live.rs:191-195`), caps output at `MAX_SAID` (`live.rs:25`) and holds the tool to `TOOL_LIMIT` (`live.rs:23`).
- **Name a tool's failure by one word.** `refusal(said)` maps the tool's one printed word to a `Reason` (`hyalos-os/monitor/src/live.rs:151-165`).
- **Build the tool's settings from the environment, or refuse the run.** `Attest::from_env` (`hyalos-os/monitor/src/live.rs:90-108`) returns `None` unless every named setting is set and non-empty, and `declared_run_as` then refuses the run (`hyalos-os/monitor/src/main.rs:639-644`).
- **Fixed template that a body cannot break out of.** The fence rule in `Live::notify` (`hyalos-os/monitor/src/live.rs:21`, `live.rs:342-347`), which refuses a body containing the fence.
- **Refuse before the guest loads and before any chain link.** The `live` command's refusal block (`hyalos-os/monitor/src/main.rs:781-826`).
- **Refuse with a `Reason` once the run is declared.** `execute_with`'s `BadContract` and `InputLimit` (`hyalos-os/audit/src/replay.rs:498-506`).
- **Test a live run without the real service.** In a test build, `Live` has `notify_program`, a program run in place of `gh`, so a test needs no change to `PATH` (`hyalos-os/monitor/src/live.rs:125-128`, `live.rs:348-354`). The test world's `poster()` writes a script that reads stdin and prints a GitHub comment URL (`hyalos-os/monitor/src/live_tests.rs:1369-1380`), and `run_live` drives `declared_run_as` with `Mode::Live` (`live_tests.rs:1383-1420`).
- **Record the body, replay checks it.** `Host::effect` stores `EffectRecord { kind, body_hex, receipt }` (`hyalos-os/audit/src/replay.rs:248-259`), and a replay refuses a different body with `ReplayDiverged` (`replay.rs:72-82`).
- **A contract's kinds and the generator's kinds must agree.** `KINDS` in both parsers (`hyalos-os/audit/src/contract.rs:32`, `hyalos-os/generate/generate.py:29`), held together by the shared corpus (`hyalos-os/monitor/src/contract_tests.rs:593-625`).
- **Generate and check an SDK.** `python3 -I hyalos-os/generate/generate.py <contract> <out>` and `--check <contract> <sdk>` (`hyalos-os/generate/generate.py:3-4`, `generate.py:314-334`).
- **Frame inputs.** `inputs::frame`, `parse`, `lines` and the `frame` command (`hyalos-os/monitor/src/inputs.rs:52-119`); `read_inputs` is the one reader every command uses (`inputs.rs:46-49`).
- **Compute a task's identity.** `task <guest> <inputs>` prints the identity a customer authorises (`hyalos-os/monitor/src/main.rs:970-980`).
- **Fix the limit by an outcome search over the largest input.** `hyalos-os/tasks/triage/measure-accepts.sh:1-30`.
- **A new direct dependency needs a row in the review scope.** `hyalos-os/review/scope.toml` (example row: `scope.toml:327-333`), checked by `cargo xtask review-scope` (`.github/workflows/ci.yml:116`).
- **Pin the interface's section by digest.** `PINNED` in `hyalos-os/monitor/src/abi_tests.rs:12-24`; its guide text is at `abi_tests.rs:26`.

## 4. How verification works here

Root checks (`CLAUDE.md:30-40`), run before pushing:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask layout
cargo xtask lines
cargo xtask docs
cargo deny check
```

hyalOS has its own jobs in CI's `hyalos-os` job (`.github/workflows/ci.yml:235-349`). The commands to run locally:

```bash
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches -- -D warnings
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
cargo xtask lines
cargo xtask hyalos-unsafe
cargo xtask review-scope
cargo xtask review-package
cargo xtask docs
```

(`.github/workflows/ci.yml:273-282`, `ci.yml:294`, `ci.yml:302`, `ci.yml:310`, `ci.yml:106-123`.)

- **Expected output.** `cargo xtask lines` ends with `hyalOS: 10448 / 12000 lines (87.1%)` on this commit; after the pack it must stay at or under 12,000 unless an ADR raises the budget (`crates/xtask/src/hyalos.rs:14`, `BUDGET`).
- **Tests that need KVM or Landlock fail rather than skip in CI** because `HYALOS_REQUIRE_KVM`, `HYALOS_REQUIRE_LANDLOCK` and `HYALOS_REQUIRE_CORE_FILE` are set (`.github/workflows/ci.yml:296-298`). Locally a skip is not a pass; say which tests ran (`CLAUDE.md:44`). The generator tests need `python3` and panic without it (`hyalos-os/monitor/tests/generate.rs:1-5`).
- **The contract and generator agree** when `contract_tests::capsules_3_1_every_good_corpus_file_parses_and_every_bad_one_is_refused` and the generator tests pass (`hyalos-os/monitor/src/contract_tests.rs:593-625`).
- **An effect is shown by test only through a stand-in.** `Live::notify_program` stands in for `gh` (`hyalos-os/monitor/src/live.rs:125-128`). No existing test performs a real effect.
- **A behavioural criterion with no automated test** (the live second-job run on KVM with a real model, notary and channel, and its replay and audit) is proven by running the `live`, `replay` and `audit` commands on the developer's KVM host and keeping the record, which is a developer-only step (README Open questions, "Developer-only live steps"). The existing commands: `live <guest> <inputs> <record> <owner/repo> <issue>` (`hyalos-os/monitor/src/main.rs:721`), `replay` (`main.rs:962`), `audit` (`main.rs:871`). A live run's printed `sent: <receipt>` is the effect's receipt (`main.rs:866-868`).
- **A new ADR** needs its row in `docs/adr/README.md` (`CLAUDE.md:8-14`). No CI check reads that index: `cargo xtask docs` only resolves the security pages' references to code and tests (`crates/xtask/src/refs.rs:1`), so the row is checked in review.

## 5. Glossary

| Term | Meaning |
|---|---|
| hyalOS | The workspace in `hyalos-os/`: the monitor, the machine runner, `attest`, the kernel image, the guest, the audit and the verifier |
| monitor | The `task-kernel` program (`hyalos-os/monitor/`): the trusted part that holds the chain, the host's answers and the tools |
| holder | The monitor's own process, which starts the machine runner and the tools; unconfined (ADR-0132) |
| machine runner | The confined process that runs the KVM machine for the monitor (ADR-0132) |
| guest | The WebAssembly module that runs a task; its only calls are `read`, `infer`, `effect` and `return` (`hyalos-os/ABI.md:79-86`) |
| task | One guest, its contract and its inputs, whose identity the customer authorises before a run (`hyalos-os/monitor/src/main.rs:970-980`) |
| contract | Input record 0 of a version 5 run, in canonical bytes: `asks`, `may_touch`, `questions`, `code`, `accepts`, `returns` (`hyalos-os/audit/src/contract.rs:1-8`) |
| input record | One length-framed record of an inputs file. Distinct from "record" below |
| record | The transcript a run writes: inputs, answers, effects, result and fuel (`hyalos-os/audit/src/record.rs:121-148`) |
| framed inputs | The inputs file `hyalos.inputs/2` (`hyalos-os/monitor/src/inputs.rs:1-9`) |
| `read` | The guest call that copies one input record into the guest (`hyalos-os/ABI.md:83`) |
| `infer` | The guest call that asks the approved model one question and gets a value of a closed type (`hyalos-os/ABI.md:84`) |
| effect | A guest call that sends one body out of the run; at most one per run (`hyalos-os/audit/src/record.rs:14`) |
| effect kind | The integer a contract's `may_touch` grants and `effect` names; kind `0` is the GitHub comment today (`hyalos-os/audit/src/record.rs:17`) |
| receipt | The text a live effect returns and the record keeps in `EffectRecord.receipt` (`hyalos-os/audit/src/record.rs:113-119`) |
| attest tool | The `attest` program: it asks the model through the customer's notary, holds the model credential, and writes a presentation (`hyalos-os/attest/src/main.rs:1-17`) |
| notary | The customer's own program that takes part in the model call's TLS session and signs a commitment to it (`hyalos-os/attest/src/main.rs:3-5`) |
| presentation | The notary's signed proof of one model call, with the credential's bytes hidden |
| intent link, result link | The two chain links a live run writes before and after it (`hyalos-os/monitor/src/main.rs:632-637`, `main.rs:646-662`) |
| operator | The person who runs the monitor and holds its keys, and (for this pack) binds effect kinds to destinations and credentials |
| customer | The party who authorises a task and verifies its record |
| connector tool | Brief's term, not yet in the code: a small program of its own in `hyalos-os/` that holds one credential for one source or one effect kind |
| source connector | Brief's term, not yet in the code: a connector tool that runs before the run, with no model, and writes the framed inputs |
| effect tool | Brief's term, not yet in the code: a connector tool the monitor starts to perform one effect |
| binding | Brief's term, not yet in the code: the operator's pairing of an effect kind with a destination and a credential. A contract never names one |
| handoff | Brief's term, not yet in the code: giving a connector tool its one credential through a file descriptor the caller passes, not through its environment or arguments |
| outsider | The parent's term: anyone who could not already do the task themselves (`docs/plans/hyalos-kernel/README.md:54`) |
| process backend, KVM backend | The two ways a guest runs: in the monitor's own process, or in a KVM machine; a live run on a real repository needs KVM (`hyalos-os/monitor/src/main.rs:786-793`) |
| stub | The value `stub` for `<owner/repo>` on `live`: a run with the stand-in model and no real effect (`hyalos-os/monitor/src/main.rs:813-815`) |
| OSV | The public vulnerability database the Brief's source connector reads. Nothing in the repository mentions it |
