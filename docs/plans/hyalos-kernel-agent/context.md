# Context — what exists today

Every citation below was checked on 2026-12-06 at commit `5523b6a`. Preflight (README rule 2) means
re-checking the ones your slice touches. Line numbers drift: search for the symbol beside each one.

Everything here comes from reading the code and the docs. No `cargo` command was run to write this
file. The line counts in §1 were recounted by hand with `count_rust`'s rule (`crates/xtask/src/main.rs:479`). The
trusted core's 29,521 is that recount at `5523b6a`; ADR-0154 gives the same figure at `9978ff9`
(`docs/adr/0154-v1s-trusted-core-stays-at-30000-lines.md:7`).

## 1. Repository shape

**Two Cargo workspaces, one repository.**

- The main workspace is `core/*` and `crates/*` (`Cargo.toml:3`). It builds the `hyalos` binary, which is the engine and, by launching itself, the broker (`CLAUDE.md:3`). The toolchain is pinned to Rust 1.99.1 (`rust-toolchain.toml:2`).
- hyalOS is a separate workspace, `hyalos-os/`, with its own lockfile and `deny.toml`. Its members include `monitor`, `attest`, `notary`, `audit`, `verify` and `connect`. `kernel-image` and `guest` are excluded (`hyalos-os/Cargo.toml:3`, `hyalos-os/Cargo.toml:6`; `CLAUDE.md:49`). Nothing in `core/` depends on it. The engine reaches hyalOS only by starting its programs as processes (`CLAUDE.md:49`; `core/hyalos/src/run_cmd/os.rs:407`, `monitor`).
- The `hyalos` crate is `core/hyalos` (`core/hyalos/Cargo.toml:2`). It holds the command line, the MCP server, the thin CLI and the hyalOS commands (`CLAUDE.md:76`; `core/hyalos/src/main.rs:28`, `command`).
- Trusted-core and `hyalos-os/` paths need code-owner review (`.github/CODEOWNERS:10`, `.github/CODEOWNERS:13`).

**Two principals (this decides what the work may add).**

- The driving agent and the operator are different principals. An agent working in this repository never reads or asks for a secret and never runs a decision (`CLAUDE.md:19`, `CLAUDE.md:20`).
- No MCP tool decides. A new MCP tool needs its thin-CLI command in the same change (`CLAUDE.md:21`; `core/hyalos/src/tools_cmd.rs:19`, `COMMANDS`).
- Fail closed, and echo nothing: a secret or tainted value never reaches `Debug`, an error, a log line or a reply; reasons are `ReasonCode`s, never free text (`CLAUDE.md:25`, `CLAUDE.md:26`, `CLAUDE.md:63`).
- A new or changed event payload bumps `SCHEMA_VERSION` and updates the owning ADR (`CLAUDE.md:59`). A feature's ADR goes in as Proposed and is set Accepted in the pull request's last commit (`CLAUDE.md:12`). The last ADR is 0154, so the next free number is 0155 (`docs/adr/README.md:170`).

**Line budgets (ADR-0154 applies to this work).**

- The trusted core has a 30,000-line budget (`crates/xtask/src/main.rs:28`, `BUDGET`). `core_lines` (`crates/xtask/src/main.rs:380`) counts Rust under `core/*/src/` up to each file's first `#[cfg(test)]` line, skipping blank and `//` lines (`count_rust`, `crates/xtask/src/main.rs:479`), and `.cedar` and `.cedarschema` files by the same rule.
- By that rule I recount 29,521 lines, which leaves 479. Per crate: broker 5,066; engine 3,444; hyalos 12,894 (12,887 Rust, 7 Cedar); log 1,247; plugin 1,287; policy 473 (403 Rust, 70 Cedar); substrate 1,381; types 3,729.
- ADR-0154's rule: a change that adds lines to `core/` removes at least as many elsewhere in `core/`, or it waits. New feature work goes to hyalOS by default. A plan pack that touches `core/` states the lines it adds and what it removes to pay for them (`docs/adr/0154-v1s-trusted-core-stays-at-30000-lines.md:27`, `:28`).
- Three parts have budgets of their own (`crates/xtask/src/main.rs:32`, `PART_BUDGETS`): `broker/src/model` 1,200, `hyalos/src/mcp` 1,000, `plugin/src` 3,000. `hyalos/src/mcp` is the directory `core/hyalos/src/mcp/`, so `mcp_cmd.rs`, `runs.rs` and `tools_cmd.rs` are outside it. I recount 931 lines in that directory, which leaves 69.
- hyalOS has its own budgets: 12,000 for its operator side and 2,500 for the `notary` crate (`crates/xtask/src/hyalos.rs:17`, `crates/xtask/src/hyalos.rs:25`). I did not recount them. The Brief's scope changes neither.

**How the pieces this work touches fit together.**

- **The agent's door today.** `hyalos mcp` serves six tools: `list_tasks`, `start_job`, `job_status`, `job_result`, `list_approvals` and `list_learnings` (`core/hyalos/src/mcp_cmd.rs:393`). Each call needs an agent credential the operator issued, checked against the log on every message (`core/hyalos/src/mcp_cmd.rs:219`, `:235`; `docs/operations/mcp.md:59`). On stdio the credential is the environment variable `HYALOS_AGENT_CREDENTIAL` (`core/hyalos/src/mcp_cmd.rs:50`).
- **The server holds no engine key.** It reads the log with the engine's public key (`core/hyalos/src/mcp_cmd.rs:181`, `EngineLog::read`). `start_job` writes the request to `runs/` and starts `hyalos run --mcp-start <nonce>` as a detached process that holds the key, writes the log and outlives the server (`core/hyalos/src/runs.rs:1`, `:322`, `:341`; `core/hyalos/src/run_cmd/mod.rs:299`). The child's environment loses the agent credential (`core/hyalos/src/runs.rs:343`).
- **That runner path is fix-issue only.** `runs::start` runs `run_cmd::run_job` on a fix-issue `Request` (`core/hyalos/src/runs.rs:241`; `core/hyalos/src/run_cmd/mod.rs:128`). `runs::view` reads a task only if the server wrote its request document and the document's digest is the one the log recorded, and it counts the fix-issue workflow's steps (`core/hyalos/src/runs.rs:74`, `:543`, `:545-551`).
- **The thin CLI** has one command for each tool, `tasks`, `start`, `status`, `result`, `approvals`, `learnings`, plus `stop` (`core/hyalos/src/tools_cmd.rs:19`, `:31`). Each builds the server's own `EngineTools` and makes the same call, with no agent credential (`core/hyalos/src/tools_cmd.rs:109`, `:116`; `docs/adr/0075-the-thin-cli-for-the-agents-tools.md`, Decision, "No credential").
- **hyalOS tasks today are the operator's.** `hyalos os fetch`, `os run` and `os show` are operator commands (`core/hyalos/src/os_cmd.rs:56-68`). `os run` is a foreground command: it takes a lock on the ledger directory (`os.busy` if held), opens the log with the engine key, and runs the monitor under the operator's Ctrl-C and `--minutes` deadline (`core/hyalos/src/run_cmd/os.rs:134`, `:145`, `:148-151`). No MCP tool names any of them (`core/hyalos/src/os_cmd.rs:12-18`; `core/hyalos/tests/mcp.rs:941-963`). `docs/operations/hyalos-tasks.md` says `hyalos status` and `hyalos result` do not show a hyalOS task (`docs/operations/hyalos-tasks.md:212`). The code agrees: `job_status` and `job_result` answer "there is no such task" for any task with no request document (`core/hyalos/src/mcp_cmd.rs:467-474`; `core/hyalos/src/runs.rs:543`).
- **`list_tasks` already lists hyalOS tasks.** It walks every task in the state with no filter on kind and prints each task's status and its jobs' outcomes (`core/hyalos/src/mcp_cmd.rs:485-505`). Read from the code, not run.
- **Who does what in a hyalOS run.** The operator builds the install and writes settings. The operator fetches the inputs, which prints the task identity and the program digest. The customer authorises that task at their notary and hands back an identifier. The operator signs the program (a decision). The operator runs it with `--authorisation <identifier>`. The customer verifies the record (`docs/operations/hyalos-tasks.md:7`, `:169`, `:177`, `:185`, `:193`, `:214`). The page says never to give the driving agent a step that needs a passphrase, a credential or a decision (`docs/operations/hyalos-tasks.md:9`).
- **An unsigned program is held, and nothing waits.** `os run` ends the job `Held` with reason `os.program_unsigned`, writes a manifest-gate hold, and exits 1. The operator cancels the held task, signs, and runs `os run` again (`core/hyalos/src/run_cmd/os.rs:169`, `:184-202`; `docs/operations/hyalos-tasks.md:201`).
- **Where a customer's authorisation is checked.** `os run` takes the authorisation as a required argument and passes it to the monitor only as `HYALOS_NOTARY_AUTHORISATION` (`core/hyalos/src/run_cmd/os.rs:79-94`, `:387`; `hyalos-os/monitor/src/live.rs:84`). The notary refuses a session whose intent link names a task other than the authorised one, before it spends anything (`hyalos-os/notary/src/bin/notary.rs:237-248`, `:775-788`; `docs/adr/0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md`, Decision). The monitor maps the refusal to `NoAuthorisation` (`hyalos-os/monitor/src/live.rs:261-263`). A run refused there ends the job `failed os.monitor_failed`, and no wait is involved (`core/hyalos/src/run_cmd/os.rs:428`; `docs/operations/hyalos-tasks.md:246`).
- **Credentials leave v1's store only by descriptor.** `os run` opens, never reads, each credential file the program's contract needs, and hands the open descriptors to the monitor (`core/hyalos/src/run_cmd/os.rs:268-292`, `:333-345`; `docs/adr/0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md`, Decision).
- **What an agent could be told afterwards.** `os run` prints the v1 task id (job id minus 1), the job id, the outcome, the reason, the hyalOS task identity, the program and the record's path, `<data>/hyalos-os/runs/<job id>/record` (`core/hyalos/src/run_cmd/os.rs:176-180`; `docs/operations/hyalos-tasks.md:199`). `os show <task>` prints, from the log's state alone, the task's status, each job's outcome and reason, and the link's task identity, program, record hash and outcome. It never opens the record (`core/hyalos/src/os_cmd.rs:141-171`).

**Not in the repository.**

- The Archon workflow and its MCP config live on bot1: the workflow is `~/projects/archon-spike/.archon/workflows/hyalos-fix-issue.yaml` and its MCP config `~/projects/archon-spike/.archon/mcp/hyalos.json`, read with `ssh hivrr-bot cat <path>` (read-only; `hivrr-bot` is bot1's SSH alias; they hold no credential, only `$HYALOS_AGENT_CREDENTIAL`) (README Brief). A search of the repository finds "Archon" only in the root `README.md`, `docs/prd/hyalos.md:14`, `docs/adr/0015-project-named-hyalos.md` and this pack. There is no Archon file and no Archon operations page under `docs/operations/` (`ls docs/operations`: `approvals.md`, `demo.md`, `getting-started.md`, `github-app.md`, `hyalos-tasks.md`, `keys-and-recovery.md`, `log-compaction.md`, `marketplace.md`, `mcp.md`, `provider-keys.md`, `releases.md`, `running-a-job.md`, `substrates.md`, `verify-a-hyalos-record.md`). See DS3.
- Issue #618 (the packaged notary) has no reference in the repository, and it is out of the Brief's scope. The notary's code is `hyalos-os/notary`.

## 2. What this work changes

"Fate" says whether the Brief's scope reaches the area. `plan.md` draws the slices and names the slice for each area. The Brief's scope is: the MCP tool or tools and their thin-CLI commands, how the customer's authorisation reaches a run an agent started, and an Archon workflow as the proof.

### 2.1 The MCP tools and what they read

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/src/mcp_cmd.rs` | 267–405 | Defines the six tools (name, schema, description) and lists them in order in `EngineTools::new`. `start_job` takes only `repo` and `issue_number` (303–319). | to change; slice set in plan.md (Brief scope: MCP tool or tools) |
| `core/hyalos/src/mcp_cmd.rs` | 412–456 | `request` refuses any key but `repo` and `issue_number`, forces `await_release`, and checks the request. `start_job` calls `Launcher::start`, and on failure tries `adopt`. | kept (fix-issue path) |
| `core/hyalos/src/mcp_cmd.rs` | 460–474 | `view` returns a task only if `runs::view` does. `task_id` answers "there is no such task" otherwise. | to change; slice set in plan.md (Brief: following and reading) |
| `core/hyalos/src/mcp_cmd.rs` | 476–506 | `list_tasks`: every task in the state, newest first, with job outcomes. | kept |
| `core/hyalos/src/mcp_cmd.rs` | 510–530, 770–780, 813–854 | `list_approvals` and `open_holds`: every open hold of any task, with `hyalos approve <hold>` and `hyalos cancel <task>`. | kept (see DS4) |
| `core/hyalos/src/mcp_cmd.rs` | 958–1019 | `impl Tools`: `call` dispatches by tool name, `start` runs only `start_job` as a task, `task` and `cancel` look up a run by id. | to change; slice set in plan.md |
| `core/hyalos/src/mcp_cmd.rs` | 1033–1119, 1124–1143 | `task_view` (1033–1119) turns a `RunView` into an MCP task. `succeeded` marks a model-derived result untrusted. | kept (fix-issue result) |
| `core/hyalos/src/mcp_cmd.rs` | 52 | `INSTRUCTIONS` text names `start_job` and fix-issue only. | to change if a tool is added; slice set in plan.md |
| `core/hyalos/src/mcp_cmd.rs` | 50, 219–249 | `CREDENTIAL_VAR` and the credential admission. | kept |
| `core/hyalos/src/runs.rs` | 74–78, 211–256, 322–390, 412–470, 542–645 | The request document and its digest check. `runs::start`, the detached runner, run the fix-issue `Request`. `Launcher::start`, `resume_if_stopped` and `cancel` launch, resume and stop it. `view` reads a fix-issue run from the log. | to change if a hyalOS run is started or read here; slice set in plan.md |
| `core/hyalos/src/run_cmd/mod.rs` | 128–152, 299–301 | `Request`, the fix-issue run's parameters. The `--mcp-start` and `--resume` flags go to `runs`. | kept unless a slice adds a runner for hyalOS |
| `core/hyalos/src/mcp/mod.rs` | 73–98, 128–197, 221–244 | The `Tool`, `TaskSupport`, `Called` and `Tools` types the tools use. | kept |

### 2.2 The thin CLI

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/src/tools_cmd.rs` | 19–26 | `COMMANDS`: six (command, tool) pairs. A test requires the server's tool list to equal these tools. | to change; slice set in plan.md (ADR-0075) |
| `core/hyalos/src/tools_cmd.rs` | 31, 34–50 | `TASK_METHODS` (`stop`) and `DECISIONS` (15 operator commands, including `os sign` and `os revoke`). | kept |
| `core/hyalos/src/tools_cmd.rs` | 52–66, 69–78 | Usage text and `VALUED`, the options whose next argument is a value. | to change with a new command |
| `core/hyalos/src/tools_cmd.rs` | 96–125, 127–199 | `run` builds `EngineTools` and calls the tool. `stop` calls `tasks/cancel`. `parse` turns arguments into a tool call. | to change with a new command |
| `core/hyalos/src/tools_cmd.rs` | 219–312 | Unit tests: each command's arguments, bad usage refused, `--json`, and no command named for a decision (292). | to change with a new command |
| `core/hyalos/src/main.rs` | 28–64 | Dispatch by first argument. The seven thin-CLI names go to `tools_cmd::run` (52–55). The unknown-command message lists every command (60). | to change with a new command name |

### 2.3 Starting, following and reading a hyalOS task: what the operator has today

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/src/os_cmd.rs` | 33–45, 56–68 | Usage and dispatch of `os sign\|revoke\|ledger\|run\|fetch\|show`. | kept unless a slice reuses a function |
| `core/hyalos/src/os_cmd.rs` | 115–139 | `os fetch`: runs the install's connector (which reaches OSV), then `task-kernel task`. It prints `task` and `program`, writes no event and opens no credential. | kept (Brief: no new task kinds) |
| `core/hyalos/src/os_cmd.rs` | 141–172 | `os show`: status, jobs, links, held program, from the state alone. | kept |
| `core/hyalos/src/run_cmd/os.rs` | 79–94 | `parse_args`: two files, `--authorisation` of exactly 64 ASCII letters and digits, `--minutes` 1 to 1440. | kept unless the authorisation handoff changes it |
| `core/hyalos/src/run_cmd/os.rs` | 125–129, 145–203 | `os_request` and `run`: preflight, start the job, admit the program, run the monitor or hold, end the job with the link. | to change if the handoff reaches here; slice set in plan.md |
| `core/hyalos/src/run_cmd/os.rs` | 351–390 | `prepare`: copies the guest and inputs, reads the facts, builds the monitor's environment including `HYALOS_NOTARY_AUTHORISATION`. | to change if the handoff reaches here; slice set in plan.md |
| `core/hyalos/src/run_cmd/os.rs` | 268–345, 407–455 | Credentials by descriptor, and the monitor's start, wait and link. | kept (ADR-0151) |
| `core/engine/src/engine.rs` | 288, 1024, 1228, 1252, 1272 | `RecordLink`, `admit_program`, `decide_program`, `start_os_job`, `end_os_job`. | kept |
| `core/engine/src/state.rs` | 23, 521, 526 | `TaskStatus`, `links()`, `os_jobs()`. | kept |
| `core/types/src/snapshot.rs` | 113 | `LinkImage`: job, hyalOS task identity, program, record hash, outcome. | kept |

### 2.4 How the customer's authorisation reaches a run

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/notary/src/bin/notary.rs` | 237–248, 411–470, 775–788 | `spend` refuses unless the authorisation's task is the intent link's task. `authorize` makes an authorisation for one task with `--attempts` 1 to 100 and `--again` for a new round. The first line is checked before anything is spent. | kept (Brief: no protocol change beyond the handoff) |
| `hyalos-os/monitor/src/live.rs` | 84, 261–263 | `HYALOS_NOTARY_AUTHORISATION` is one of the five notary settings, and a missing one refuses the run. The notary's `task` word maps to `NoAuthorisation`. | kept |
| `docs/operations/hyalos-tasks.md` | 169–183, 222–226 | Procedure steps 1 and 2, and what the notary does and does not check. | to change if the handoff changes the procedure |
| `docs/adr/0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md` | Decision | The ADR that binds a run to its authorised task. It is Accepted and is never edited. | kept |

### 2.5 Tests that pin these surfaces

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/tests/mcp.rs` | 941–962 | Requires the server's tool list to equal `tools_cmd::COMMANDS`, in that order, and lists the six names. | to change with a new tool |
| `core/hyalos/tests/os_mcp.rs` | 156–222 | The tool list holds no tool that signs or admits a program, and an MCP call that tries is refused. | to change if the tool list changes |
| `core/hyalos/tests/os_run.rs`, `core/hyalos/tests/os_fixture/mod.rs` | `os_run.rs` 750, 2215–2222; `os_fixture/mod.rs` 202–345, 424 | `os run` tests against stand-in programs and a KVM stand-in file. One test goes fetch, then sign, then run with `--authorisation`. | kept; the reuse pattern is in §3 |

### 2.6 Docs that cite the code this work touches

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `docs/operations/mcp.md` | 1–42, 102–146 | Lists the tools and the thin-CLI table. "Jobs the agent starts" describes the fix-issue run. | to change if a tool or command is added |
| `docs/operations/hyalos-tasks.md` | 9, 212 | The "never give the driving agent a step" rule, and the statement that `status` and `result` do not show a hyalOS task. | to change if either stops being true |
| `docs/security/threat-model.md` | 118 | The row "An MCP tool makes a decision" cites `core/hyalos/src/tools_cmd.rs::COMMANDS`. `cargo xtask docs` fails if a cited name leaves its file (`crates/xtask/src/refs.rs:1-8`). | kept; re-check if `COMMANDS` is renamed or moved |
| `docs/adr/README.md` | 170 | The ADR index, whose last row is 0154. A new ADR adds a row (`CLAUDE.md:10`). | to change if an ADR is written |
| `CLAUDE.md` | 65–76 | The map of code to ADRs. The `core/hyalos` row names MCP, thin CLI and hyalOS parts. | to change only if a new ADR must be listed there |

### 2.7 The Archon proof and the budget

| File | Lines | What it does now | Fate |
|---|---|---|---|
| (none in the repository) | — | No Archon workflow, config or operations page exists (§1, Not in the repository). | to create; slice set in plan.md (Brief scope: the Archon workflow, and its operations page per finding 6) |
| `crates/xtask/src/main.rs` | 28, 32–40, 380–450 | `BUDGET`, `PART_BUDGETS` and `cargo xtask lines`' core check. | kept; every `core/` line added must be paid for (ADR-0154) |

### 2.8 What pays for the lines (ADR-009, ADR-010)

Found by a read-only sweep at `5523b6a` (no cargo run). Estimates count by `count_rust`'s rule;
`///` comments do not count (`crates/xtask/src/main.rs:479-491`).

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/src/mcp_cmd.rs` | 261–392, 792–810, 897–937 | The tool list's names, descriptions and JSON schemas, with `approval_schema` and `learnings_schema` (about 187 counted lines) | every tool's `inputSchema` and `outputSchema`, with `approval_schema` and `learnings_schema` as named entries, moved to a JSON file keyed by name and loaded with `include_str!`, as `core/hyalos/src/workflow_run.rs:29` loads the workflow; `Tool`'s name, title and description stay `&'static str` in Rust and `core/hyalos/src/mcp/mod.rs` is not changed; about 120 net, since each tool keeps a `Tool { … }` value in Rust (name, title, description, `requires`, `task`; about 54 lines) and the loader needs a fallible path, `unwrap_used` and `expect_used` being denied (`Cargo.toml:18-19`; ADR-010) |
| `core/engine/src/engine.rs`, `core/engine/src/state.rs` | engine.rs 206–217, 773–809, 1312–1320; state.rs 150–152 | `Reevaluation`, `reevaluate_hold`, `open_hold`, `ReevaluatedAnotherRequest`: no production caller: outside `core/engine/tests/`, `grep -rn reevaluate_hold core crates` finds only its definition (`engine.rs:773`), doc comments (`engine.rs:243`, `state.rs:144`) and error texts (`state.rs:147`, `:174`), and `ReevaluatedAnotherRequest` is constructed only inside it (`engine.rs:782`) | removed, with a repository ADR in place of that part of ADR-0025; `hold.refused` and its replay stay; about 52. It is the only writer of `hold.refused` (`engine.rs:804`) and of `hold.resolved` by `reevaluated`, so the engine tests that call it are deleted when their subject is `reevaluate_hold` itself, and otherwise write `hold.refused` with the test's raw writer (`core/engine/tests/cancel.rs:524`), keeping their assertions; plan Slice 1's 1.4 decides each |
| `core/policy/src/cedar.rs`, `core/policy/src/lib.rs` | cedar.rs 51–74, 122–125, 157–164, 186–198; lib.rs 10 | The bare evaluator (`ParseError`, `Query`, `parse`, `ids`, `judge`, `build`), used only by tests | stays: no errored-`forbid` test runs under `load_with` (`core/policy/src/cedar.rs:241-331` holds no errored-`forbid` test), and the errored-`forbid` tests call the bare `parse` (`core/policy/tests/cedar.rs:32`, `:56-77`), so it stays by default; plan Slice 1's stop applies only if the executor moves those tests under `load_with` and one fails (ADR-009 Consequences); about 40 only if they are moved under `load_with` with their assertions unchanged |
| `core/hyalos/src/merge_cmd.rs` | 146–163, 382–400 | A copy of `run_cmd`'s `Failure`, `code()` and token-revoke text (`core/hyalos/src/run_cmd/mod.rs:401-418`, `run_cmd/drive.rs:472-488`) | shared; about 28 |
| Six files | `run_cmd/mod.rs:401`, `merge_cmd.rs:161`, `broker/src/serve.rs:368`, `engine/src/mint.rs:31`, `plugin/src/lib.rs:66`, `policy/src/cedar.rs:212` | Local `fn code(text)` copies of `ReasonCode::new(text).unwrap_or_else(ReasonCode::unavailable)`. (`engine/src/learnings.rs:200`'s `fn code` is under `#[cfg(test)]`, `:182`, is not counted, and is not a candidate. ADR-009's "`code()` in seven files" counts that test copy; six are counted.) | one `ReasonCode` helper in `core/types/src/reason.rs`; about 15 |
| `core/hyalos/src/log_cmd.rs` and others | log_cmd.rs 290–300, 446–456, 552–562; run_cmd/parse.rs 28; merge_cmd.rs 76; plugin_cmd.rs 164–169, 375–380; mcp_cmd.rs 153 | The same flag-value loop | one helper, error text unchanged (tests check it, `log_cmd.rs:1011`); about 15, if the plugin and mcp copies can share it; else about 8 from the three log_cmd.rs loops |
| `core/hyalos/src/run_cmd/drive.rs`, `run_cmd/release.rs` | drive.rs 117–124, 149–160; release.rs 22–40 | The `Stamps` clock and the open-task check, duplicated | shared; about 14 |
| `core/engine/src/engine.rs` | 16 `submit_checked(at, Origin::Engine, …)` calls | Wrapper boilerplate | a 3-line helper; about 13 |
| `core/broker/src/serve.rs` | 177–212, 220 | The same admitted-and-live check in three handlers | one helper, refusal order kept; about 9 |
| `core/substrate/src/container.rs`, `core/substrate/src/microvm.rs` | container.rs 446–455; microvm.rs 751–762 | The same `Ending` choice | shared in the substrate's `lib.rs`; about 8 |
| `core/policy/src/shipped.rs`, `core/policy/src/lib.rs` | shipped.rs 16–23; lib.rs 13 | `tier_group`, used only by `core/policy/tests/shipped.rs` | moved into the test; about 7 |

Total: about 282 (about 7 less if only the log_cmd.rs loops share it; the sweep absorbs it), about 162 of real removals (the rows after the first, less the bare evaluator, which stays) and about 120 net from the schema move. Slices 3 to 5 add about 380, so Slice 1 sweeps `core/` beyond this table for about 148 more, to its target of 430, and stops for the developer below it (ADR-010; plan, *The line ledger*).

## 3. Shared mechanics to reuse

- **Define a tool as a `Tool` value** with `name`, `title`, `description`, `input_schema`, an optional `output_schema`, `requires` and a `TaskSupport`, then push it onto the `tools` vec. Pattern: `start_job` and `list_tasks` (`core/hyalos/src/mcp/mod.rs:73-98`; `core/hyalos/src/mcp_cmd.rs:267-391`).
- **Dispatch** is one `match name` in `Tools::call`, with `start` for a tool that runs as a task (`core/hyalos/src/mcp_cmd.rs:963-999`).
- **Answers** are built with `Called::structured`, `Called::described`, `Called::untrusted` and `Called::error`. A result that carries values a model chose is marked untrusted with its provenance (`core/hyalos/src/mcp/mod.rs:128-197`; `core/hyalos/src/mcp_cmd.rs:1124-1143`).
- **Arguments are checked, never trusted**: unknown keys are refused, and a repository or number is checked as an identifier (`core/hyalos/src/mcp_cmd.rs:412-437`). A task id is a decimal number with no leading zero (`parse_task`, `core/hyalos/src/mcp_cmd.rs:1023-1028`). `limit` is 1 to 100 (`core/hyalos/src/mcp_cmd.rs:756`).
- **Read the log with the public key only**: `EngineLog::read` and `read_if_any` (`core/hyalos/src/mcp_cmd.rs:181-193`). The server never opens `engine.key` (`core/hyalos/src/runs.rs:3`).
- **Start a process that holds the key** with `Launcher::start`: it writes a private request document, spawns `hyalos run --mcp-start <nonce>` in its own process group with the agent credential removed from its environment, and waits for `task <id>` on its stdout (`core/hyalos/src/runs.rs:322-390`). The runner locks `task-<id>.lock` for the whole run, and a task whose runner is gone is resumed from the log (`core/hyalos/src/runs.rs:194-207`, `:412-445`). The agent's stop is a `task-<id>.cancel` file (`core/hyalos/src/runs.rs:455-470`).
- **Read a task's state** from the log's state: `state.tasks()`, `state.jobs()`, `state.os_jobs()`, `state.links()`, `state.holds()` (`core/hyalos/src/os_cmd.rs:145-171`; `core/engine/src/state.rs:521`, `:526`). `open_holds` lists the holds still undecided (`core/hyalos/src/mcp_cmd.rs:770-777`).
- **The thin CLI** takes a tool name from `COMMANDS`, builds the server's own `EngineTools`, calls `Tools::call` and prints the tool's text, or its structured content with `--json`. It exits 1 on a tool error and 2 on bad usage (`core/hyalos/src/tools_cmd.rs:19-26`, `:96-125`; `docs/adr/0075-the-thin-cli-for-the-agents-tools.md`, Decision).
- **Operator decisions are listed once**, in `DECISIONS`, and a unit test holds every command and tool name clear of them (`core/hyalos/src/tools_cmd.rs:34-50`, `:292-311`).
- **Agent credential**: the operator issues it with `hyalos agent issue <name>`, the log keeps only its SHA-256, and `credential_digest` hashes it (`core/hyalos/src/agent_cmd.rs:65`, `:156`; `docs/operations/mcp.md:59-78`).
- **Run a hyalOS task** through `run_cmd::os::run`. Its pieces are `parse_args`, `prepare`, `os_request` (the v1 task's request digest), `Engine::start_os_job`, `Engine::admit_program`, `monitor` and `Engine::end_os_job` (`core/hyalos/src/run_cmd/os.rs:79-203`; `core/engine/src/engine.rs:1024`, `:1252`, `:1272`). Its reasons are `os.*` `ReasonCode`s (`core/hyalos/src/run_cmd/os.rs:259-262`).
- **Hand a credential by descriptor**: `credentials` and `credential` open with `O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC`, check by `fstat` alone and never read (`core/hyalos/src/run_cmd/os.rs:268-292`, `:333-345`).
- **Print a hyalOS task's record facts** with `os show`'s output and `os run`'s printed lines (`core/hyalos/src/os_cmd.rs:145-171`; `core/hyalos/src/run_cmd/os.rs:178-180`).
- **Tests of the MCP surface** run the `hyalos` binary over stdio against a temporary config and data directory, with an engine key the test writes and an agent credential it issues (`core/hyalos/tests/mcp.rs:24-180`; `core/hyalos/tests/os_mcp.rs:20-143`). The tests of a hyalOS run use the `os_fixture::Machine` (stand-in install, stand-in KVM file, throwaway operator key) and call `os_run_with` or `decision` (`core/hyalos/tests/os_fixture/mod.rs:202`, `:329`, `:424`).
- **The full path an operator takes** is tested end to end by fetching, signing the printed program, then running with `--authorisation` (`core/hyalos/tests/os_run.rs:2215-2222`).

## 4. How verification works here

What `CLAUDE.md:30-39` says to run before pushing. CI's lint job (`.github/workflows/ci.yml:102-123`) also runs `cargo xtask hyalos-unsafe`, `review-scope` and `review-package`, and runs the tests in two parts (below):

```bash
cargo fmt --all --check
# expect: exit 0; CI's lint job
cargo clippy --workspace --all-targets --locked -- -D warnings
# expect: exit 0; CI's lint job
cargo test --workspace --locked
cargo xtask layout
cargo xtask lines
cargo xtask docs
cargo deny check
```

- Each exits 0 on a pass. The repository gives no other expected output for them. `cargo deny check` runs if `cargo-deny` is installed (`CLAUDE.md:39`).
- `cargo xtask lines` prints `  part core/<part>: <n> / <budget>` for each part budget, then `trusted core: <n> / 30000 lines (<p>%)` and one line per crate. It prints the hyalOS line `hyalOS: <n> / 12000 lines (<p>%), the notary apart` (`crates/xtask/src/main.rs:422-441`; `crates/xtask/src/hyalos.rs:347`). It exits non-zero if the core or a part is over (`crates/xtask/src/main.rs:442-447`). By my recount (not a run): `part core/hyalos/src/mcp: 931 / 1000` and `trusted core: 29521 / 30000`.
- CI runs the tests in two parts, `-p hyalos` and `--workspace --exclude hyalos` (`.github/workflows/ci.yml:138-140`), with the tool-dependent tests required not to skip (`.github/workflows/ci.yml:171-175`; `CLAUDE.md:44`). A skip is not a pass: say which tests ran. The MCP conformance suite runs in its own job when `core/` changes (`.github/workflows/ci.yml:66`, `:414`, `:433`).
- The tests for this work's surfaces are `core/hyalos/tests/mcp.rs`, `core/hyalos/tests/os_mcp.rs` and `core/hyalos/tests/os_run.rs`. Run one with `cargo test -p hyalos --locked --test <name>`. The package is `hyalos` (`core/hyalos/Cargo.toml:2`). `os_mcp.rs` says none of its tests skips, and `os_run.rs` says no test there passes without running (`core/hyalos/tests/os_mcp.rs:7`; `core/hyalos/tests/os_run.rs:11`). I did not run them.
- A pull request that changes only `docs/`, `spikes/`, Markdown under `skills/` or root Markdown skips the test jobs but still runs `lint`, which runs `cargo xtask docs` (`CLAUDE.md:42`).
- **No test drives a hyalOS task through MCP or the thin CLI**, because no such tool exists. The nearest are the decision-refusal tests in `core/hyalos/tests/os_mcp.rs:156-222`.
- **No harness exists in the repository for the Archon proof.** The Brief's workflow runs on bot1, outside CI (README Brief; DS3). How a criterion about it is proven is for the PRD and slices to say.
- Procedure for the operator's hyalOS run, which a behavioural check of this work may follow: `docs/operations/hyalos-tasks.md:165-220`.

## 5. Glossary

| Term | Meaning |
|---|---|
| Driving agent | The principal that starts jobs and reads results over MCP or the thin CLI. It decides nothing (`CLAUDE.md:16-21`; `docs/adr/0068-the-driving-agents-credential.md`). |
| Operator | The person who runs the engine, signs decisions with `operator.key` behind a passphrase, builds the hyalOS install and runs `os fetch` and `os run` (`docs/operations/hyalos-tasks.md:7-17`). |
| Customer | The party that runs the notary, authorises one hyalOS task there, and verifies the record with their own verifier (`docs/operations/hyalos-tasks.md:15`). |
| Agent credential | The bearer secret the operator issues with `hyalos agent issue`. The log keeps only its SHA-256 (`core/hyalos/src/agent_cmd.rs:156`). |
| Decision | An act only the operator makes, signed with their key, such as `approve`, `cancel`, `release`, `os sign` and `os revoke`. No MCP tool makes one (`core/hyalos/src/tools_cmd.rs:34-50`). |
| MCP tool | One of the server's tools. Each has exactly one thin-CLI command (`core/hyalos/src/tools_cmd.rs:19-26`). |
| Thin CLI | The commands `tasks`, `start`, `status`, `result`, `approvals`, `learnings` and `stop`, each making the same call as its tool (`core/hyalos/src/tools_cmd.rs:19-31`). |
| Task (v1 task) | One unit of work in the event log, with a number, a status of open, held, completed or cancelled, and one or more jobs (`core/engine/src/state.rs:23`). A hyalOS run is a v1 task of one job (`core/hyalos/src/run_cmd/os.rs:1-3`). |
| hyalOS task (task identity) | A 64-hex digest covering the guest and every input record. The customer authorises it. It is not a v1 task id (`core/engine/src/engine.rs:289-290`; `docs/adr/0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md`, Context). |
| Job | One step's run inside a task. A hyalOS job has the `descriptor_held` tier (`core/hyalos/src/os_cmd.rs:160`). |
| Program, program digest | A guest, its contract and the contract's code records. Its digest covers no data record, so a fresh fetch of the same program needs no new signature (`core/hyalos/src/os_cmd.rs:4-6`). |
| Guest, inputs | The WebAssembly module and the framed inputs file `os run` is given and copies (`core/hyalos/src/run_cmd/os.rs:351-376`). |
| Monitor | The install's `task-kernel` program that runs the guest and talks to the notary. The engine starts it and reads only its exit and the record file's hash (`core/hyalos/src/run_cmd/os.rs:8-14`). |
| Install directory | The directory the settings file names. The engine starts hyalOS programs only from it (`docs/operations/hyalos-tasks.md:40`). |
| Notary | The customer's server that authorises tasks and serves a run's sessions. Its code is `hyalos-os/notary` (`hyalos-os/Cargo.toml:3`). |
| Authorisation (identifier) | What `notary authorize --task <hash> --attempts <n>` prints: an identifier for one task identity, with an attempts budget of 1 to 100 and a round. It is not a secret (`hyalos-os/notary/src/bin/notary.rs:411-470`; `docs/operations/hyalos-tasks.md:183`). |
| Intent link | The bytes the monitor logged for a run, naming its task. The notary hashes them and checks the task against the authorisation's (`docs/adr/0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md`, Decision). |
| Record, link | The record is the file the monitor writes. The link is the log event `record.linked` that ties a job to the record's SHA-256 (`core/engine/src/engine.rs:286-297`). |
| Ledger | The hyalOS ledger key and links in `<config>/hyalos-ledger`. One run at a time holds its lock (`core/hyalos/src/run_cmd/os.rs:148-151`). |
| Hold, held | A job stopped for a decision. A hyalOS run whose program is unsigned ends `Held` and does not continue by itself (`core/hyalos/src/run_cmd/os.rs:169`, `:184-194`). |
| Runner | The detached `hyalos run` process that holds the engine key and writes the log for a task the MCP server started (`core/hyalos/src/runs.rs:1-10`). |
| Descriptor (handed by) | An open file descriptor the engine gives the monitor, so the credential is neither read by the engine nor named in the environment or arguments (`docs/adr/0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md`). |
| Untrusted | A value marked so a client treats it as data. A model-derived result carries provenance `model_from_tainted` (`core/hyalos/src/mcp_cmd.rs:1124-1143`). |
| Trusted core | `core/`: all code that runs in the engine or broker process, the CLI included, under a 30,000-line budget (`CLAUDE.md:48`). |
| Archon, bot1 | Archon is the YAML workflow engine for coding agents the Brief's spike used. bot1 is the host it ran on. Neither is described in the repository (README Brief; DS3). |
| Task setup file | `<config>/hyalos-os/tasks/<name>`: the operator's unsigned file naming a task an agent may start, its guest and its whole files (ADR-005; design.md §2.3). |
| Start document | The private file the MCP server writes in `<data>/runs/` for an agent-started hyalOS task, bound to its `task.created` request (design.md §2.3). |
| Waiting directory | `<data>/runs/task-<id>.os/`: the list, guest and fetched inputs a waiting agent-started task keeps until its run (design.md §2.3). |
