# Design — An agent starts a hyalOS task

Every citation was read at commit `5523b6a`. "context.md §n" points to the checked context file. A `path:line` is something context.md does not name, opened in the repository for this design. No `cargo` command was run.

## 1. Architecture

Eight parts of `core/` change (the table's rows below, less `os_launch.rs`, which is reused unchanged). Two operations pages are updated, and an Archon page, two workflows, the wait node's script and their MCP config are added. The runner already works this way for fix-issue: the MCP server and the thin CLI never hold the engine key. Whatever writes the log is a detached `hyalos run` process (context.md §1, *The server holds no engine key*; §3, *Start a process that holds the key*). An agent-started hyalOS task gets a runner of its own. That runner writes the agent's input lines and starts the hyalOS start helper, which checks the setup file, fetches the inputs and reads the facts (ADR-008). The runner then records the task, waits, runs it and ends it.

```mermaid
flowchart LR
  Agent["Driving agent: MCP client or thin CLI"] -->|"start_os_task, pass_authorisation, job_status, job_result, tasks/cancel"| Server["EngineTools in hyalos mcp and the thin CLI: no engine key"]
  Server -->|"start document, authorisation file, cancel file"| Runs[("data/runs/")]
  Server -->|"spawns, agent credential removed"| Runner["Agent-task runner: hyalos run --mcp-start or --resume"]
  Runner -->|"starts, writes packages first"| Helper["install's hyalos-task-start"]
  Helper -->|"reads, checked first"| Setup[("config/hyalos-os/tasks/name")]
  Helper -->|"starts"| Connector["install's hyalos-source-osv"]
  Helper -->|"starts: facts"| Kernel["install's task-kernel"]
  Runner -->|"starts: the monitor"| Kernel
  Kernel -->|"sessions under the identifier"| Notary["Customer's notary"]
  Runner -->|"writes with the engine key"| Log[("event log")]
  Server -->|"reads with the public key"| Log
  Operator["Operator: os sign, os revoke, cancel"] -->|"signed decisions"| Log
  Kernel --> Record[("record and ledger")]
  Customer["Customer"] -->|"identifier, through the agent's user"| Agent
  Customer -->|"hyalos-verify"| Record
```

| Component | Where | Responsibility | Serves |
|---|---|---|---|
| Tools | `core/hyalos/src/mcp_cmd.rs` | Two new tools, `start_os_task` and `pass_authorisation`, dispatched in `Tools::call` (context.md §3, *Define a tool*, *Dispatch*). Each is a `Tool` value in Rust with its name, title and description only, as `&'static str`; its schemas (its `inputSchema` and its `outputSchema`, which both new tools have) are an entry, keyed by tool name, in `core/hyalos/tools.json`, the JSON file Slice 1 makes, which holds every tool's input and output schemas and `approval_schema` and `learnings_schema` (ADR-009; plan Slice 1). `core/hyalos/src/mcp/mod.rs` is not changed. `view`, `task_id` and `cancel` also read an agent-started hyalOS task (`core/hyalos/src/mcp_cmd.rs:460`, `:467`, `:1005`). A new `os_task_view` turns that task into an MCP task, apart from the fix-issue `task_view` (`core/hyalos/src/mcp_cmd.rs:1033`). Nothing is added under `core/hyalos/src/mcp/`, which has 69 lines left (context.md §1, *Line budgets*). | S-01, S-02, S-03, S-05.2, S-06 |
| Thin CLI | `core/hyalos/src/tools_cmd.rs`, `core/hyalos/src/main.rs` | Two new commands, one for each new tool (context.md §3, *The thin CLI*; ADR-004). | S-06 |
| Runs files and launcher | `core/hyalos/src/runs.rs` | `Launcher` gains a `start_os` method that writes a hyalOS start document instead of a fix-issue `Request` and waits longer for its runner, sharing the spawn code with `start`; the fix-issue `start` is unchanged. `Runs` recognises an agent-started hyalOS task by its document, and finishes a start entry's rename that a dying runner left half done (§2.3, *Start document* row). `resume`, `resume_if_stopped` (by a hyalOS branch before its `Runs::request` gate, which is unchanged) and `cancel` also act on such a task (context.md §3, *Start a process that holds the key*). | S-01, S-02.5, S-02.6, S-03.4 |
| Agent-task runner | new module `core/hyalos/src/os_agent.rs` | Start: write `packages` into the waiting directory, start the hyalOS start helper through `os_launch::helper` and read its two lines or its reason code, refuse a duplicate (ADR-006), then write `task.created`. Wait: catch up with the log until the program stands and an identifier is kept (ADR-003). Run: reuse `run_cmd::os`'s pieces under the ledger lock, in the order `restart`, `prepare` (which gives `may_touch`), `admit_program(program, may_touch)` (this first admission is new), `start_os_job_on`, the existing rename of the staged copy to `runs/<job seq>` and the `job` marker (`core/hyalos/src/run_cmd/os.rs:160-166`), `admit_program` again (the existing call, `:167`), `credentials`, `monitor`, `end_os_job` (§2.4, wait-and-run row). Also the log-only `view` of such a task. | S-01, S-02, S-03, S-04.3, S-05 |
| Dispatch and module | `core/hyalos/src/run_cmd/mod.rs`, `core/hyalos/src/lib.rs` | `run_cmd/mod.rs` dispatches `--mcp-start` and `--resume` by document kind to `os_agent` (§2.4). `lib.rs` declares the `os_agent` module. | S-01, S-03.4 |
| Launching the helper | `core/hyalos/src/os_launch.rs` | `helper` starts `hyalos-task-start`, reused unchanged: the wait is its parameter (`core/hyalos/src/os_launch.rs:56`). | S-01 |
| hyalOS run path | `core/hyalos/src/run_cmd/os.rs` | `run` is split so the runner reuses the ledger lock, `restart` (R8), `prepare`, `credentials`, `monitor` and the job's end. The operator's `os run` keeps its behaviour, arguments and output (prd Non-goals). | S-04.3, S-05.2, S-05.3 |
| Engine | `core/engine/src/engine.rs`, `core/engine/src/state.rs` | `start_os_job_on` starts a hyalOS job on a task that already exists. One rule in `check_rules` lets a human's `task.cancelled` end an open task that has had no job at all, as well as a held task, and `cancel_task` takes an argument, whether the task is agent-started, without which it accepts only a held task (DR1). | S-02.3, S-02.5 |
| Operator's cancel command | `core/hyalos/src/operator_cmd.rs` | `cancel_with` (`:147`) tells whether the task is an agent-started hyalOS task from its `task-<id>.json` start document of the hyalOS kind (the lookup `runs` gains in Slice 3) and passes that to `Engine::cancel_task` as an argument; `cancel_task` refuses a task that is not held unless the argument is true, with the existing not-held refusal. So a fix-issue task is cancelled only while held, as today (DR1). | S-02.5 |
| Task start helper | `hyalos-task-start`, a `[[bin]]` in the existing `hyalos-os/connect` crate, in the install, not `core/` (ADR-008) | Called as `hyalos-task-start <setup-dir> <name> <packages-file> <waiting-dir>`. Reads and checks `<setup-dir>/<name>` (ADR-005), writes `guest` and `inputs` into the waiting directory, runs the connector and `task-kernel task`, both found beside its own executable (§2.3, *Install directory*), and prints `task <64 hex>` and `program <64 hex>`, or one reason code. | S-01.1, S-01.2, S-01.5 |
| Docs and example | `docs/operations/hyalos-tasks.md`, `docs/operations/mcp.md`, a new Archon page and example (DR7) | The operator's setup file, the agent's path, the tools and commands, and the Archon proof. As the plan has them: Slice 2 edits only the install step of `hyalos-tasks.md` (plan 2.4); Slice 3's doc edits are its two repository ADRs, ADR-0029's Status line and their `docs/adr/README.md` rows (plan 3.3), with no operations page; Slice 6 writes the rest of both pages and the Archon page and example. | S-06.4, S-07 |

These do not change:
- the notary (`hyalos-os/notary`);
- the monitor;
- the connector;
- `hyalos-verify`;
- the operator's `os fetch`, `os run`, `os show`, `os sign`, `os revoke` and `cancel` commands, apart from what `cancel` is allowed to end (DR1);
- every fix-issue path (prd Non-goals; context.md §2.3, §2.4).

No event kind or payload changes, so `SCHEMA_VERSION` (27, `core/types/src/event.rs:17`) stays the same. The task records `task.created { request }` with `request = os_request(task identity, program)`, the same derivation an operator's run uses (`core/hyalos/src/run_cmd/os.rs:125`). The log therefore binds the identity and the program the reply gives.

**Who holds what.**
- The server holds no engine key and never sees the identifier's meaning: it checks only the identifier's form (ADR-001).
- The runner holds the engine key. Its environment never has `HYALOS_AGENT_CREDENTIAL`, because `Launcher` removes it (`core/hyalos/src/runs.rs:343`).
- The monitor gets credentials only by descriptor, through the unchanged `credentials` (`core/hyalos/src/run_cmd/os.rs:268`; ADR-0151).
- A revoked agent credential does not stop a task, because the runner never holds it (GT11).

**Repository ADRs.** The slices record this work as four Proposed ADRs from 0155 (context.md §1, *Two principals*), as the plan numbers them:
- 0155, Slice 1: the removals and the schema move, in place of ADR-0025's re-evaluation path (from ADR-008, ADR-009 and ADR-010);
- 0156, Slice 3: the agent's start and wait, and the setup file (from ADR-003, ADR-004, ADR-005 and ADR-006);
- 0157, Slice 3: the change to `task.cancelled`'s rule, which amends ADR-0029's "held task" rule (DR1, ADR-007 as amended by ADR-011: the engine rule; `cancel_task`'s `agent_started` argument, checked inside each write attempt against the caught-up state; and the command's check that sets it);
- 0158, Slice 4: the authorisation handoff (from ADR-001 and ADR-002).

A repository ADR cites this pack's decisions as "pack ADR-00N", so they are not read as the repository's own numbers.

### Line budget

These are estimates of non-test lines, counted by `count_rust`'s rule (context.md §1, *Line budgets*). They were not counted by a tool. ADR-0154 requires every added line in `core/` to be paid for by a removal elsewhere in `core/`. Its second bullet makes the plan pack the unit that "states the lines it adds and what it removes to pay for them" (`docs/adr/0154-v1s-trusted-core-stays-at-30000-lines.md`, Decision), so Slice 1's removals pay for Slices 3 to 5, and repository ADR 0155 records it. ADR-008, ADR-009 and ADR-010 say how they are paid for, and context.md §2.8 lists the removals.

| File | Estimated lines added | What they are |
|---|---|---|
| `core/hyalos/src/os_agent.rs` (new) | 150 | start 20, after the helper takes about 50 of it; wait and run 90; view 40 |
| `core/hyalos/src/mcp_cmd.rs` | 135 | two `Tool` values (name, title, description) 45, their handlers 45, `os_task_view` 45; their schemas are entries in `core/hyalos/tools.json` |
| `core/hyalos/src/runs.rs` | 40 | start document, launcher generalised, resume dispatch, the hyalOS-kind lookup `Tools::cancel` uses |
| `core/hyalos/src/os_settings.rs` | 30, leaving `core/` | the task setup file's reader; it leaves `core/` for the hyalOS helper (ADR-008; item 1 below), so these 30 are not in the about 380 that stay |
| `core/hyalos/src/run_cmd/os.rs` | 20 | `run` split for reuse |
| `core/hyalos/src/tools_cmd.rs`, `core/hyalos/src/main.rs` | 21 | two commands, usage, `VALUED` unchanged |
| `core/engine/src/engine.rs`, `core/engine/src/state.rs` | 15 | `start_os_job_on`, the cancel rule and `cancel_task`'s argument |
| `core/hyalos/src/operator_cmd.rs` | about 5, from the margin | `hyalos cancel`'s agent-started check (§2.4); not in the total below, taken from the about 50 of margin as the busy file's 10 are |
| `core/hyalos/src/runs.rs` | about 15, from the margin | the finishing of an interrupted rename (§2.3, *Start document* row); not in the total below, taken from the margin too |
| `core/hyalos/src/mcp/` | 0 | nothing added there |
| **Total** | **about 410 listed, of which about 380 stay in `core/` (the setup reader's 30 leave)** | 150 + 135 + 40 + 20 + 21 + 15 = 381 stay; must be matched by removals in `core/` (DR2) |

By slice (plan, *The line ledger*), from the parts above: Slice 3 about 140 (`os_agent.rs` start 20 and wait 20, `runs.rs` 40, `start_os_task`'s `Tool` value and handler 45, `start-os` 10, the cancel rule 5); Slice 4 about 101 (`os_agent.rs` view of the waiting rows 25, `pass_authorisation`'s `Tool` value and handler 45 and `os_task_view`'s waiting rows 20, with the `task_id` widening that gives `job_status` and `job_result` their waiting answers, `pass-authorisation` 11); Slice 5 about 140 (`os_agent.rs` run 70 and the view's running and ended rows 15, `os_task_view`'s running and ended rows and `job_result`'s ended answer 25, the `run_cmd/os.rs` split 20, `start_os_job_on` 10). Together 381, the table's total. The busy file (`task-<id>.busy`, design.md §2.3; about 10 lines in the run and the view) is not itemised in these rows: it comes out of the about 50 of margin, leaving about 40. Nor is `hyalos cancel`'s agent-started check (`core/hyalos/src/operator_cmd.rs`, about 5 lines, Slice 3; §2.4, *Operator's cancel of a waiting task*): it comes out of the margin too, leaving about 35. Nor is the finishing of an interrupted rename (`core/hyalos/src/runs.rs`, about 15 lines, Slice 3; §2.3, *Start document* row): it comes out of the margin too, leaving about 20.

**How the lines are paid for (DR2, answered at the design checkpoint, 2026-12-06; ADR-008).**

1. **Shrink.** The setup file's check, the connector run and the facts move into one hyalOS helper
   in the install, under hyalOS's own budget (`crates/xtask/src/hyalos.rs:17`). The runner starts
   it as it starts `task-kernel` today (context.md §1, *How the pieces fit together*), as
   `hyalos-task-start <setup-dir> <name> <packages-file> <waiting-dir>`, and reads back only
   `task <64 hex>` and `program <64 hex>` or a reason code. This takes the setup reader (30) and most of the start
   (about 50) out of `core/`, leaving about 380 lines. The table above already shows `os_agent.rs` after the start's
   50 have gone (about 460 before the shrink, R1).
2. **Sweep, then remove first.** Before any slice adds a line, a sweep of `core/` names code that
   can go with no loss of behaviour, and the first slice removes at least as many lines as the rest
   add, with a target of at least 430, taking the trusted core to 29,091 or below. If it cannot
   reach 430, it stops and asks the developer before any later slice starts (ADR-010). Each later slice states its lines added; after every later slice
   `cargo xtask lines` must show the trusted core at or below 29,521 (S-04.5).
3. **What the sweep found (ADR-009, ADR-010).** About 162 lines of real removals (the bare Cedar evaluator, about 40, stays: no errored-`forbid` test runs under `load_with`) and about 120 net
   from moving every MCP tool's `inputSchema` and `outputSchema` (`core/hyalos/src/mcp/mod.rs:73-79`),
   with `approval_schema` and `learnings_schema` as named entries, to `core/hyalos/tools.json`, keyed
   by name (one object, each entry `inputSchema` and, where the tool has one, `outputSchema`, plus
   top-level `approval_schema` and `learnings_schema`; read once through a fallible path, a missing
   `outputSchema` being `None` and served with no `outputSchema` key, as `core/hyalos/src/mcp/mod.rs:718-719` omits it;
   `approval_schema` stays inside `list_approvals`'s output schema and `learnings_schema` is the output schema of the
   tool that uses it, `core/hyalos/src/mcp_cmd.rs:351`, `:389`) and loaded with `include_str!`: about 282 in all. The move saves about 120, not ADR-009's
   170, because each tool keeps a `Tool { … }` value in Rust with its name, title, description,
   `requires` and `task` (about 54 lines), and the loader needs a fallible path, since `unwrap_used`
   and `expect_used` are denied (`Cargo.toml:18-19`; ADR-010). ADR-009's about 205 is stale for two
   reasons: it counts `core/engine/src/learnings.rs`'s `fn code`, which is test code (context.md §2.8),
   and the bare Cedar evaluator, about 40, which stays.
   `core/hyalos/src/mcp/mod.rs` is not changed. Slices 3 to 5 add about 380; the first slice closes
   the gap of about 98, and keeps about 50 of margin, about 148 in all, by sweeping `core/` beyond
   context.md §2.8 to reach its target of 430, else it stops for the developer (plan, *The line ledger*; ADR-010).
   The first slice makes all three. The candidates, with their evidence, are in ADR-009's Context
   and context.md §2.8; the sweep's further ones go in repository ADR 0155.

### Settled at the design checkpoint (2026-12-06)

- **DR1** The operator's `cancel` ends a waiting agent-started task (ADR-007). The engine accepts a human's `task.cancelled` for a held task or an open task that has had no job at all, ADR-007 as amended by ADR-011; `Engine::cancel_task` takes the command's condition, whether the task is agent-started, as an argument, and inside each write attempt, against the caught-up state, accepts a held task or, only when that argument is true, an open task that has had no job, so a fix-issue task is cancelled only while held, as today, even if it is released between the command's check and the append; the state rule on replay stays "held, or open with no job" (round 6's generic reading reversed by the author under the developer's delegation, 2026-12-06).
- **DR2** The lines are paid for as ADR-008 and ADR-009 say, amended by ADR-010 (cold read, 2026-12-06).
- **DR3** The identifier is kept in a runs file, not the log.
- **DR4** One identifier per task; a second is refused `os.authorisation_given`.
- **DR5** The agent's stop of a waiting task is `task.completed` with no job.
- **DR6** A run-time refusal after `start_os_job_on` ends the job `failed <code>`; one before it starts no job (§2.5). Amended at the third cold read: a refusal before
  `start_os_job_on` (from `prepare`, or `Admission::Forbidden` at the first admission) starts no job; the runner writes
  `task-<id>.refused` and `task.completed` with no job, and the task reads `completed`, `ended failed (<code>)` (§2.5).
- **DR7** The Archon example lives where Archon finds it, `.archon/workflows/` and `.archon/mcp/`
  at the repository root, with the page at `docs/operations/archon.md` (revised at the slice
  checkpoint from `docs/operations/archon/`, so a fresh worktree finds it, spike finding 1).
- **DR8** Three glossary rows were added to `context.md`.
- **DR9** Log compaction waits while a task waits; the operations page says so.
- **DR10** `start_os_task` stays synchronous.

## 2. Contracts

Every refusal is a reason code, sometimes followed by what it is about: a task id or a file name, never an input value or the identifier (context.md §1, *Two principals*). The criteria each row serves are in its Name cell.

### 2.1 Tools and commands

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `start_os_task` tool (S-01.1–S-01.5, S-05.1, S-02.1) | `{"task": string, "inputs": [string]}`. Both are required, and no other key is accepted. `task` is a setup name; the names are on the operations page (`docs/operations/hyalos-tasks.md`, plan Slice 6), and no tool lists them. `inputs` holds 1 or more lines, each a string with no newline. The connector applies its own limits (GT7; `hyalos-os/connect/src/osv.rs:23`). | `Called::structured` `{"task": "<v1 id>", "hyalos_task": "<64 hex>", "program": "<64 hex>", "waiting_on": [...]}`. `waiting_on` holds `"signature"` unless the program already stands, and always holds `"authorisation"`. A text block says the same in sentences: who must act, and the operator's command `hyalos os sign <program>`. After the `Launcher` returns `task <id>`, the server reads `hyalos_task` and `program` from `<data>/runs/task-<id>.json`, the start document the runner rewrote and renamed (§2.3). | The server refuses `os.arguments_refused` before any launch. The setup refusals come from the helper, which prints one of `os.task_unknown`, `os.task_unusable`, `os.fetch_failed`, `os.fetch_empty` or `os.facts_unreadable`, `os.helper_timeout` when `task-kernel task` outlives its 30 s, or `os.binary_missing` or `os.install_unsafe` for its own `hyalos-source-osv` and `task-kernel` (§2.3, *Install directory*), and the runner passes it on. Anything the runner cannot read from the helper, or a helper it cannot start or wait for, is the existing `os.helper_failed`; one that outlives its wait is the existing `os.helper_timeout` (`core/hyalos/src/os_launch.rs:71-81`). The runner itself reports a setup refusal of `prepare`'s kind when it looks up the helper (`os.not_set_up`, `os.binary_missing`, `os.install_unsafe`), `os.task_unknown` when the setup directory `<config>/hyalos-os/tasks` does not exist, checked first, `os.task_unusable` when core's own `install_safe(dir, true, user)` check of it then fails, each before the helper starts (§2.3, *Task setup file*), `os.busy: lock` when `os-start.lock` stays held through 30 s of retries (§2.3, *Start lock*), and `os.task_waiting: task <id>` (ADR-006). A missing or revoked credential is refused as every MCP tool call is today; that refusal applies to the MCP tool alone, since the thin CLI (`hyalos start-os`) runs with no agent credential (`docs/operations/mcp.md:40`) and has none to refuse. | `TaskSupport::Never`. No decision event. On any error, no `task.created` is written, nothing waits, and every start file is removed: the runner removes its own `start-<nonce>.json` and `start-<nonce>.os/` on every exit path before `task.created`. A `start-*` entry left by a runner that died is removed by the next `start_os_task` or `hyalos start-os` that passes the helper, under `os-start.lock`, when it is older than 390 s (`FETCH_LIMIT` 300 plus `START_WAIT` 90), names no `task.created`, and whose `start-<nonce>.lock` no live runner holds (§2.3, *Start lock*); its age is its start document's mtime against the system clock at the sweep (§2.3, *Start lock*); an entry that names an open task's `task.created` is renamed to `task-<id>.…`, never removed (§2.3, *Start document*); a start refused before the helper succeeds sweeps nothing. The reply holds ids and digests only (ADR-002). The identity comes from the facts `task-kernel` read from the fetched files, as the helper prints them (ADR-002). |
| `pass_authorisation` tool (S-05.2, S-05.4, S-02.3.e2) | `{"task": string, "authorisation": string}`, both required, no other key. | `Called::structured` `{"task": "<v1 id>", "waiting_on": [...]}` after the identifier is kept, `waiting_on` being `["signature"]` if the program does not stand (§2.2), else `[]`; its `outputSchema` is `{task, waiting_on}`, an entry in `core/hyalos/tools.json`. It does not echo the identifier. | `there is no such task` (the existing text) for anything other than an agent-started hyalOS task. `os.authorisation_malformed` unless the identifier is exactly 64 ASCII letters and digits (the same check as `core/hyalos/src/run_cmd/os.rs:92`, a closure there, so the new code repeats it). `os.task_not_waiting` once a job exists or the task has ended. `os.authorisation_given` if a well-formed one is already kept, even if the second is identical to it (DR4); a final file not in the form is replaced instead (§2.3). They are checked in that order, and the first that fails answers: task existence, then form, then `os.task_not_waiting`, then `os.authorisation_given`. As for any MCP tool call, a missing or revoked agent credential is refused; that refusal applies to the MCP tool alone, since the thin CLI (`hyalos pass-authorisation`) runs with no agent credential (`docs/operations/mcp.md:40`). | It writes only the authorisation file and its tmp (§2.3). It writes no event and never contacts the notary. It checks the identifier's form only (ADR-001). It never signs, and it never starts a run by itself: the runner starts one only when the program also stands (S-02.4). The agent passes the identifier unchanged; if it is an older round, after the customer's `--again`, the notary's newest-round check refuses it before any session (plan 5.6). |
| `job_status` tool and `hyalos status` (S-02.1, S-02.2, S-03.4, S-03.5, S-04.2) | Unchanged. | A fix-issue task's answer is unchanged. An agent-started hyalOS task is an MCP task whose state is `working` while it waits or runs, `completed` once it has ended, and `cancelled` when it was cancelled, or stopped while no job ran. The rule: `task.cancelled` reads `cancelled`, `cancelled (operator, <reason>)` (the operator's cancel, its reason the code the event carries); `task.completed` with no job and a `task-<id>.refused` file reads `completed`, `ended failed (<reason>)`, the reason being the file's code (a refusal before the job, §2.5); `task.completed` with no job and no such file reads `cancelled`, `cancelled (agent)` (the agent's stop, DR5); `task.completed` with a job reads as ended, `completed`. Its `statusMessage` takes the forms in §2.2. An operator-started hyalOS task stays `there is no such task` (DN8). | Unchanged. | The answer is read from the log's state, the start document, the authorisation file, the refusal file and the busy file alone (§2.3). Reading never starts a run itself; it may resume a stopped runner, which starts the run once both are in place (R8). Like a fix-issue run, it resumes a runner that has stopped (`core/hyalos/src/runs.rs:412`), through `resume_if_stopped`'s hyalOS branch (§2.4, `--resume` row). |
| `job_result` tool and `hyalos result` (S-03.1–S-03.5) | Unchanged. | **Succeeded:** `Called::structured` `{"task", "outcome": "succeeded", "reason", "hyalos_task", "program", "record_sha256", "record": "<data>/hyalos-os/runs/<job id>/record"}`, taken from the job and its `LinkImage` (context.md §2.3). It is not marked untrusted, because no model chose these values. **Any other end:** a tool error `{"task", "outcome", "reason"}`, with no record fields even if a link exists, and no monitor text. A refusal before the job is one: `outcome` `failed` and `reason` the code in `task-<id>.refused`. | **Waiting or running:** the existing `task <id> is still working…` error. **Cancelled, or stopped while no job ran:** the existing `task <id> was cancelled` error. Both come from plan Slice 4, whose widening of `task_id` (`core/hyalos/src/mcp_cmd.rs:467-474`), which `job_result`'s handler calls (`:975`), reaches the handler's existing branches unchanged; plan Slice 5 adds only the ended answers (outcome, reason and, on success, the record fields and path). | The record is never opened (context.md §1, *What an agent could be told afterwards*). Fix-issue answers do not change (ADR-004 Consequences). |
| `tasks/cancel` and `hyalos stop` (S-02.6) | Unchanged. | Unchanged. | Unchanged: anything else is answered as an unknown task. | They act on an agent-started hyalOS task by writing its `task-<id>.cancel` file (`core/hyalos/src/runs.rs:455`). `Tools::cancel` (`core/hyalos/src/mcp_cmd.rs:1005-1019`) finds it through a hyalOS-kind lookup in `runs` beside `view` (`core/hyalos/src/runs.rs:542`), which plan Slice 3 adds; widening `task_id` is plan Slice 4's. |
| `list_approvals` (S-04.4, DS4) | Unchanged. | No entry for a waiting agent-started task: it has no job and no hold (ADR-003). The wait shows only in `job_status`. | Unchanged. | A test in the slice that follows tasks pins this answer. |
| `list_tasks` and `hyalos tasks` (S-04.2.e2) | Unchanged. | A waiting task is listed as `open` with no jobs (`core/hyalos/src/mcp_cmd.rs:485-505`). A task the agent stopped while it waited (`task.completed` with no job) is listed as `completed`, although `job_status` reads it `cancelled`, `cancelled (agent)`; a task refused before its job is listed `completed` too, as `job_status` reads it; a task the operator cancelled is listed `cancelled` (`core/hyalos/src/mcp_cmd.rs:1150`); `list_tasks` stays unchanged, and `docs/operations/mcp.md` says so (plan Slice 6). | Unchanged. | No code change. |
| `hyalos start-os <name> <input-line>... [--json]` (S-06.1, S-06.2) | A name, then one argument per input line. | The tool's text, or its structured content with `--json`. | Exits 1 on a tool error and 2 on bad usage, including no input line. | It makes the same call as `start_os_task` (ADR-0075). |
| `hyalos pass-authorisation <task> <identifier> [--json]` (S-06.1, S-06.2) | A task id and an identifier. | As the tool answers. | Exits 1 and 2 as above. | It makes the same call as `pass_authorisation`. |
| `COMMANDS` and `DECISIONS` (S-04.1, S-06.1, S-06.3) | — | `COMMANDS` grows from 6 to 7 pairs in Slice 3 and to 8 in Slice 4, the two new ones appended in this order: `("start-os", "start_os_task")`, `("pass-authorisation", "pass_authorisation")`. `main.rs` dispatches the two names. | — | `DECISIONS` is unchanged. The unit test that keeps tool names clear of decision words gains `"sign"` (`core/hyalos/src/tools_cmd.rs:292-311`). The server's tool list equals `COMMANDS`, in order (`core/hyalos/tests/mcp.rs:941-963`). The existing six tools and seven commands (the six pairs of `COMMANDS`, `core/hyalos/src/tools_cmd.rs:19-26`, and `stop`, which is `TASK_METHODS`' `tasks/cancel` at `:31` and no tool) keep their names, arguments and answers. |
| `INSTRUCTIONS` and tool descriptions (S-06.4) | — | `INSTRUCTIONS` names the two new tools (`core/hyalos/src/mcp_cmd.rs:52`). `job_status`'s and `job_result`'s descriptions also name `start_os_task`. | — | Descriptions change. Answers do not. Descriptions are free text, not pinned: the plan fixes only that they name the tools above. |

### 2.2 Status messages of an agent-started hyalOS task

The program stands when its entry in `state.programs()` has `stands` true (`core/engine/src/state.rs:516`, `:1169-1177`); no entry, or `stands` false, is "does not stand".

| Where it stands | MCP state | `statusMessage` (fixed form) |
|---|---|---|
| Program does not stand, no identifier | `working` | `waits for the operator to sign program <program> (hyalos os sign <program>, in their own terminal), and for the customer's authorisation of hyalOS task <identity> (pass_authorisation)` |
| Program does not stand, identifier kept | `working` | `waits for the operator to sign program <program> (hyalos os sign <program>, in their own terminal)` |
| Program stands, no identifier | `working` | `waits for the customer's authorisation of hyalOS task <identity> (pass_authorisation)` |
| Both in place, no job yet | `working` | `waits for the hyalOS ledger, then runs` |
| Both in place, no job yet, and the runner's last `restart` answered `os.busy: job` (the busy file `task-<id>.busy` exists; §2.3, §2.4 wait-and-run row) | `working` | `waits on a leftover job` |
| Job running | `working` | `running job <job>` |
| Runner stopped, or stopped with an error (the `task-<id>.failed` file exists, `core/hyalos/src/runs.rs:114-115`) | `working` | The fix-issue notes are reused: `its runner stopped, so it is resuming`, or `its runner stopped with an error, so it waits for the operator (hyalos run --resume <id>)` |
| Ended | `completed` | `ended <outcome> (<reason>)`. A stop by the agent while the job runs interrupts the monitor and lands here as `ended failed (run.interrupted)` |
| Refused before its job started (`task.completed` with no job, and `task-<id>.refused` exists; §2.5) | `completed` | `ended failed (<reason>)`, the reason being the file's code |
| Cancelled by the operator (`task.cancelled`) | `cancelled` | `cancelled (operator, <reason>)`, the reason being the code `task.cancelled` carries, which the state keeps in `Cancelled` (`core/engine/src/state.rs:34-38`, `:1264-1275`); `hyalos cancel` writes `cancelled.operator` unless the operator gives `--reason` (`core/hyalos/src/operator_cmd.rs:149`) |
| Stopped by the agent while no job ran (`task.completed` with no job and no `task-<id>.refused`) | `cancelled` | `cancelled (agent)`. The stop writes no reason: `task.completed` carries none, and the fix-issue `run.cancelled` (`core/hyalos/src/run_cmd/why.rs:35`) ends a job, which this task does not have |

### 2.3 Files

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| Task setup file `<config>/hyalos-os/tasks/<name>` (S-01.1, S-01.2; ADR-005) | The operator writes it. `<name>` is 1 to 32 bytes of `[a-z0-9-]`. Its lines are exactly one `guest <absolute path>`, then one or more `file <absolute path>` (the whole files the connector embeds, in order), each line ending in a newline. No path holds `..`. A line whose first word is neither `guest` nor `file` is `os.task_unusable`; that is what "an unknown key" means for this file. | The guest's path and the whole files' paths, for the helper. | A name outside the grammar, or no file of that name: `os.task_unknown`. Any other failure: `os.task_unusable`. | The helper checks it with the standard library alone, adding no dependency (`hyalos-os/Cargo.lock` is unchanged and `#![forbid(unsafe_code)]` holds): first `symlink_metadata`, which must show a regular file and not a symbolic link, mode 600 or 400, owned by the helper's own effective uid, of 1 to 4,096 bytes; then it opens the file and compares the open file's `metadata()` device and inode with the first look, refusing `os.task_unusable` on any difference. The guest and each whole file the setup file names get the setup file's full check except its mode-600-or-400 rule: not a symbolic link, a regular file, owned by its own effective uid, `mode & 0o022 == 0`, and the look-open-compare; a guest or whole file that is missing or fails any of these is refused `os.task_unusable` before the connector starts. ADR-005 and GT10's "checked by `fstat` like `bindings`" is met by the same three facts `bindings` is checked for (not a link, the owner, mode) with the std-only look-open-compare. `bindings` itself opens with `libc::O_NOFOLLOW` and checks the mode with `& 0o022 == 0` and the owner against the effective user (`hyalos-os/monitor/src/bindings.rs:96`, `:101-102`); the helper cannot use `libc` or `rustix` without a new dependency, since `hyalos-connect` has neither. Owner: the helper reads its own effective uid from `/proc/self/status` (the `Uid:` line's second field; standard library only, hyalOS being Linux-only) and refuses `os.task_unusable` unless the file's owner equals it. The helper runs as the engine's user, and ADR-005's "operator" is that user on an install. Before starting the helper, `core/` checks that the setup directory exists, answering `os.task_unknown` if it does not (the operator has set up nothing), and then checks the directory itself with `install_safe(dir, true, user)` (`core/hyalos/src/os_settings.rs:96-104`), answering `os.task_unusable` if that fails. It is not signed (GT10). Only the hyalOS start helper reads it, before any fetch (ADR-008); `core/` passes it the setup directory `<config>/hyalos-os/tasks` as an argument, since a hyalOS binary runs with only `PATH` (`core/hyalos/src/os_launch.rs:50-58`). For this pack the only setup is `advisories`. |
| Start document `<data>/runs/start-<nonce>.json`, renamed to `task-<id>.json` (S-01, S-03.4) | The server writes `{"os_start": 1, "name", "inputs", "nonce"}` as a new owner-only file. Before `task.created`, the runner rewrites it atomically, adding `"hyalos_task"` and `"program"`. | It marks the task as agent-started. Its `hyalos_task` is the helper's `task <64 hex>` line, the hyalOS task identity; it is not the v1 task id the runner prints as `task <id>` to `Launcher` (§2.4). | A document that does not parse is no document. | A task is agent-started only if `os_request(hyalos_task, program)` equals its `task.created` request. Any process of the engine's user could write the file, as with a fix-issue document (`core/hyalos/src/runs.rs:74`). `Runs::request` (fix-issue) never accepts this document and stays unchanged, so fix-issue reading is untouched (S-03.5); `resume_if_stopped` reads the document's kind in its own hyalOS branch, before the `Runs::request` gate (§2.4, `--resume` row). Before `task.created`, the runner removes its own start document on every exit path; one left by a runner that died is removed by the next start that passes the helper, under `os-start.lock`, when it is older than 390 s, names no `task.created`, and whose `start-<nonce>.lock` no live runner holds (*Start lock* row). An interrupted rename is finished, never swept. The runner writes `task.created` and then renames its start files, so a runner that dies between the two leaves a `start-<nonce>.json` of the hyalOS kind, with `hyalos_task` and `program`, whose `os_request(hyalos_task, program)` equals the request of an open task's `task.created`, and no `task-<id>.json` for that task. `runs` gains a finishing step for it. It runs only under `os-start.lock`, which a runner holds from before `task.created` until its own rename is finished (*Start lock* row), so no sweep and no `resume_all` ever sees a rename in progress, and an entry found there with an open task's `task.created` and no `task-<id>.json` is one whose runner died; `start-<nonce>.lock` could not guard it, since the runner renames that file first. The step renames the entry's `.lock`, `.log`, `.os/` and `.json` to `task-<id>.…`, lock first and the document last, so `task-<id>.json` exists only once the rest have moved, and `resume_if_stopped` then resumes the task as any waiting task. The step runs in the start sweep, under `os-start.lock` and before the duplicate check, and in `resume_all` (`core/hyalos/src/runs.rs:448`) before its loop, where it takes `os-start.lock` with `runs::lock` and, if another start holds it, leaves the entry for the next sweep or server start. The sweep never removes such an entry, whatever its age. Until the step has run there is no `task-<id>.json`, so `hyalos cancel` refuses the task as not agent-started (the existing not-held refusal, which fails closed) and the status and stop tools answer `there is no such task`. |
| Waiting directory `<data>/runs/start-<nonce>.os/`, renamed to `task-<id>.os/` (S-02.3) | The runner creates it at the start and writes only `packages`: the start document's `inputs`, one line each, unchanged. The helper then writes `guest` (a copy of the setup's guest) and `inputs` (the connector's framed output). | The files the run's `prepare` copies from. | — | Directory mode 700, files mode 600. It is renamed with the other start files by `os_agent::start` itself, after `task.created` and before the runner prints `task <id>`: the hyalOS runner renames its own `start-<nonce>.lock`, `.log`, `start-<nonce>.os/` and `.json` to `task-<id>.…`, lock first as the fix-issue loop does (`core/hyalos/src/runs.rs:231-233`), which stays unchanged, and the document last, so that `task-<id>.json` exists only once the rest have moved (counted inside `os_agent.rs`'s start 20). A runner that dies between `task.created` and the last rename leaves the rest for the finishing step (*Start document* row). Nothing is fetched again (GT7). It is removed when the task ends. Before `task.created`, the runner removes `start-<nonce>.os/` on every exit path; one left by a runner that died is removed with its start document by the next start that passes the helper, under `os-start.lock` (older than 390 s, naming no `task.created`, and whose `start-<nonce>.lock` no live runner holds; *Start lock* row). |
| Start lock `<data>/runs/os-start.lock` (S-01.1.e2; ADR-006) | The runner takes it after the helper succeeds, through the existing `runs::lock` (`core/hyalos/src/runs.rs:194-207`), which locks with `File::try_lock` as the ledger lock does (`core/hyalos/src/run_cmd/os.rs:148-151`); while another start holds it, the runner retries every 500 ms for at most 30 s (the helper's 330 s plus 30 s stays inside the `Launcher`'s 390 s wait), then refuses the start `os.busy: lock` (the existing code, `core/hyalos/src/run_cmd/os.rs:151`) before `task.created`, removing its own start files as on any refusal. This limit is the start lock's alone: the ledger lock is waited for with no limit (DN7). | — | — | Held while the runner catches up, finishes any interrupted rename (*Start document* row), removes any stale `start-*` entry (older than 390 s, no `task.created`, its `start-<nonce>.lock` held by no live runner), refuses a duplicate identity, writes `task.created` and renames its own start files to `task-<id>.…`; it is released only once the last rename, the document's, is done, before the runner prints `task <id>`. The sweep and `resume_all`'s finishing of an interrupted rename run only under it, so none sees a rename in progress. The finishing comes before the duplicate check, so a task whose rename was interrupted already has its `task-<id>.json` when the check scans. The duplicate check scans the agent-started start documents under `<data>/runs/` (`task-<id>.json` of the hyalOS kind) for one with the same `hyalos_task` whose task is open in the log, and refuses `os.task_waiting: task <id>` if it finds one; a start refused before the helper succeeds never takes it and sweeps nothing, so two starts of one identity cannot both pass the duplicate check. A `start-*` entry's age is its start document's mtime compared with the system clock at the sweep; a clock step can only delay or hasten the removal of an entry that names no `task.created`, and a live runner holds `start-<nonce>.lock`, taken first as `runs::start` takes it today (`core/hyalos/src/runs.rs:219`), which the sweep skips. |
| Install directory `<install>`, for the helper (S-01.1) | `core/` resolved `hyalos-task-start` there with `OsSettings::binary` (`core/hyalos/src/os_settings.rs:85-93`). | The helper finds `hyalos-source-osv` and `task-kernel` in the directory of its own executable: no `PATH` lookup, no fifth argument, no environment variable (GT8). | Before starting either, the helper applies the same rule as `install_safe(path, dir, user)` (`core/hyalos/src/os_settings.rs:99-104`), re-implemented with the standard library alone since it cannot link `core/`, with `user` its own effective uid, read from `/proc/self/status` as for the setup file: the directory and the binary are not symbolic links, are owned by that uid or root, and are writable by neither group nor others. This "uid or root" is for the install alone: the task setup file must be owned by the helper's own effective uid, and a root-owned one is refused `os.task_unusable` (a root-owned mode-600 file is unreadable to the engine's user anyway). A missing binary prints `os.binary_missing`; any other failure prints `os.install_unsafe`, as does a run whose real and effective uids on `/proc/self/status`'s `Uid:` line differ (a setuid run), checked first. | The helper relies on core's `OsSettings::binary(…, user)` check of the same directory (`core/hyalos/src/os_settings.rs:85-93`), made just before it starts; its own check of the siblings adds only the not-a-link, owner or root, and not-group-or-other-writable rule against its own effective uid. The helper's tests copy the built helper (the test's `CARGO_BIN_EXE_hyalos-task-start`) into a temporary install beside the stand-in scripts. |
| Authorisation file `<data>/runs/task-<id>.authorisation` (S-05.2, S-05.4) | `pass_authorisation` writes `task-<id>.authorisation.tmp`, mode 600: the 64 characters and a newline, synced. It then hard-links the tmp to `task-<id>.authorisation`, which fails if that name exists, and unlinks the tmp, all before the reply, so the final name never holds a partial file. A leftover tmp is overwritten. | The identifier, which the runner passes to the monitor unchanged as `HYALOS_NOTARY_AUTHORISATION` (`core/hyalos/src/run_cmd/os.rs:387`). | A final file not in this form (mode 600, exactly 64 characters and a newline) is treated as absent by the runner and the readers, and `pass_authorisation` replaces it the same way (it unlinks the malformed file, then links the new tmp; should the link find a file again, it re-reads that file once: a well-formed one then answers `os.authorisation_given`, and a malformed one again fails the call `os.authorisation_unwritable`, which keeps no identifier and never echoes it; the same code answers any failure to write, sync or link the file, and the tmp is removed) rather than answering `os.authorisation_given`. | A well-formed file is written at most once; a second pass answers `os.authorisation_given` (DR4). It is not a secret (`docs/operations/hyalos-tasks.md:183`). Whatever it holds, the notary serves only the authorised task (ADR-0152), so a wrong or forged identifier makes the run fail with nothing spent (S-05.3, S-05.4). Its place in a file and not in the log is DR3. |
| Refusal file `<data>/runs/task-<id>.refused`, beside `task-<id>.failed` (S-03.2; §2.5) | The runner writes it, mode 600, synced, holding only the reason code and a newline, when `prepare` or the first admission refuses, before it writes `task.completed` with no job. | It tells a refusal before the job from the agent's stop: with it, `task.completed` with no job reads `completed`, `ended failed (<reason>)`, and `job_result` is an error carrying that code; without it, `cancelled`, `cancelled (agent)`. | A file not holding one reason code counts as absent. | A reason code only, never an input value or the identifier. The runner removes a leftover one when it resumes an open task, so it counts only once `task.completed` is in the log. It stays after the waiting directory is removed. |
| Busy file `<data>/runs/task-<id>.busy` (S-02.3; §2.2, §2.4 wait-and-run row) | The runner writes it, mode 600, holding only `os.busy` and a newline, when the reused `restart` answers `os.busy: job` (`core/hyalos/src/run_cmd/os.rs:226-231`). | With both in place and no job, it makes the status read "waits on a leftover job" instead of "waits for the hyalOS ledger, then runs". | A file not holding `os.busy` and a newline counts as absent. | A status hint only: the runner never reads it to decide. It removes it once `restart` passes and when the task ends, and a leftover one when it resumes an open task. |
| Cancel file `task-<id>.cancel` (S-02.6) | Unchanged (`core/hyalos/src/runs.rs:455-470`). | — | — | The runner checks it on every poll while the task waits, and through `Interrupt::watch` while the job runs (`core/hyalos/src/interrupt.rs:66`). |

### 2.4 Runner and engine

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos run --mcp-start <nonce>` (S-01) | The start document. | A start document of the hyalOS kind goes to `os_agent::start`. Every other document goes to `runs::start`, unchanged. Once `task.created` is written, the runner renames `start-<nonce>.lock`, `.log`, `start-<nonce>.os/` and `.json` to `task-<id>.…`, lock first and the document last, and only then prints `task <id>`, since the server reads `task-<id>.json` after that line; it then waits and runs as below. If it dies between `task.created` and the last rename, the next start's sweep or the server's `resume_all` finishes the rename (§2.3, *Start document* row) and the task is resumed. | Every refusal goes to stderr, which is the run's log, as `hyalos: <reason code>[: <what>]`. `Launcher` returns it to the tool. | Order: the runner checks that the setup directory exists (else `os.task_unknown`), then checks it with `install_safe(dir, true, user)` (else `os.task_unusable`), writes `packages`, then starts `hyalos-task-start <setup-dir> <name> <packages-file> <waiting-dir>` through `os_launch::helper`. The helper checks its own binaries beside it (§2.3, *Install directory*), then the setup file, writes `guest`, runs the connector as `hyalos-source-osv <packages> <out> <whole-file>…` (`hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-5`) into `inputs`, under the helper's own 300-second `FETCH_LIMIT`, pinned by a test (core's is `core/hyalos/src/os_launch.rs:40`; core's wait for the helper stays 330 s), with the environment `PATH` plus `HOME=/nonexistent`, as `core/hyalos/src/os_launch.rs:60-66` gives it, runs `task-kernel task <guest> <inputs>` (`core/hyalos/src/run_cmd/os.rs:395-396`) under its own 30-second limit, the value of core's `HELPER_LIMIT` (`core/hyalos/src/os_launch.rs:36`), which `core/hyalos/src/run_cmd/os.rs:397` uses, as `hyalos os fetch` does, a parameter of its run-with-limit as `FETCH_LIMIT` is, killing and waiting for `task-kernel` at the limit and printing `os.helper_timeout`, and prints the identity and the program or a reason code. Then, under `<data>/runs/os-start.lock`, the runner catches up, finishes any interrupted rename (§2.3), removes any stale start entry, checks for a duplicate (it scans the agent-started start documents under `<data>/runs/` for the same `hyalos_task` whose task is open in the log), writes `task.created` and renames its start files, holding `os-start.lock` until the last rename is done. No event is written before the helper succeeds. Two lines both begin `task`: the helper's `task <64 hex>` is the hyalOS task identity, which the runner reads from the helper; the runner's `task <id>` is the v1 task id, which `Launcher` reads from the runner. They come from different processes. |
| `Launcher` wait for a hyalOS start (S-01) | — | `Launcher::start_os`, which shares `start`'s spawn code and leaves the fix-issue `start` unchanged, waits `FETCH_LIMIT + START_WAIT` (390 s) for `task <id>` instead of `START_WAIT` (`core/hyalos/src/runs.rs:40`). | As today. A runner that does not answer is killed. | If the start fails, there is no `adopt` for a hyalOS start. A retry after a lost reply is refused `os.task_waiting: task <id>`, which names the task (R3). |
| `hyalos run --resume <id> [--auto]` (S-03.4; prd Reliability) | The renamed document. | A hyalOS document goes to the wait-and-run loop. Resume reads the log, the start document and the waiting directory, which the runner keeps under `<data>/runs/`; ADR-003's "from the log alone" means no other service is needed. | As today, including `task-<id>.failed` (`core/hyalos/src/runs.rs:261-300`). | `resume_if_stopped` returns early today unless `Runs::request` reads a fix-issue request (`core/hyalos/src/runs.rs:412-420`). It gains one branch before that gate: when `task-<id>.json` is of the hyalOS kind (`"os_start": 1`), it restarts the runner with `--resume`, which goes to `os_agent`; its other conditions (open task, last job not held, not failed, not running) apply unchanged, and `Runs::request` itself stays unchanged (plan Slice 3, about 5 lines). So the server resumes an agent-started hyalOS task on starting (`resume_all`) and on every status call. `resume_all` first finishes any interrupted rename of a start entry, under `os-start.lock` (§2.3, *Start document* row; `core/hyalos/src/runs.rs:448`), which is the only place a task with no `task-<id>.json` is resumed, since a status call looks for that file. A job still running when its runner died is ended `failed engine.restarted` by `restart` under the ledger lock (`core/hyalos/src/run_cmd/os.rs:209`). |
| Wait-and-run loop `os_agent::drive` (S-02.1–S-02.8, S-04.3, S-05.2, S-05.3) | The task, the environment, the KVM path and a `Stop`, as `run_cmd::os::run` takes them (`core/hyalos/src/run_cmd/os.rs:145`), and the `after_start` hook (§6, *integration, in-process runner*): `drive` mirrors `run`'s inputs and adds only that hook, an `FnOnce` called once, between `start_os_job_on` and the second admission; `hyalos run` passes a no-op. `run` takes the authorisation from its arguments (`parse_args`, `core/hyalos/src/run_cmd/os.rs:146`) and passes it as `prepare`'s `id` (`:153`, `:351`); `drive` instead reads `task-<id>.authorisation` and passes its 64 characters as that same `id`, so `prepare`'s signature does not change. This is a library function, so a test can call it in-process with a stand-in KVM file. | The state machine in §4. Its return is the run's exit, as `run`'s is (`Result<String, (u8, String)>`). Every 500 ms it calls `Engine::catch_up` and reads the authorisation and cancel files. This follows the release wait (`core/hyalos/src/run_cmd/release.rs:121-157`; `core/engine/src/engine.rs:601`). | The run-time reasons are in §2.5. | It runs nothing until the program stands and an identifier is kept. It takes the ledger lock by polling, retrying every 500 ms, and waits for it, never answering `os.busy` (DN7). Under the lock its order is: `restart`; then `prepare` on the waiting directory's files, which re-reads the facts and gives `may_touch` (`core/hyalos/src/run_cmd/os.rs:153-155`), and the runner compares `os_request(facts.task, facts.program)` with `task.created`'s request, a mismatch being `os.inputs_changed`; then `admit_program(program, may_touch)`, a first admission that is new (today's only call is the one after the job starts, `core/hyalos/src/run_cmd/os.rs:167`), where `Unsigned` discards the staged copy, releases the lock and returns the task to waiting on the signature, no job having started (GT11), and never ends `Held` (M2). A refusal from `prepare` (a group A code), the runner's `os.inputs_changed` comparison above, or `Admission::Forbidden(reason)` at this first admission starts no job either: the runner discards the staged copy, writes `task-<id>.refused` with the code, writes `task.completed` with no job, releases the lock and exits 0 (§2.5). Then `start_os_job_on`; then the existing steps that follow it, the rename of the staged copy to `runs/<job seq>` and the write of the `job` marker (`core/hyalos/src/run_cmd/os.rs:160-166`); then `admit_program` again (the existing call, `:167`), where `Unsigned` now ends the job `failed os.program_unsigned`, never `Held`, and `Forbidden(reason)` ends it `failed` with its reason; then `credentials`, `monitor`, and `end_os_job`, which writes the end, any link and `task.completed` in one write. The reused `restart` answers `os.busy: job` only when it cannot kill a leftover process: the `job` marker names a job still running in the log, was written this boot, and `os_launch::kill_session` cannot empty the marker's monitor's session within its wait (`core/hyalos/src/run_cmd/os.rs:226-231`; `core/hyalos/src/os_launch.rs:146-160`, which returns false only while a matching process remains, or `/proc` cannot be read). Then the runner writes the busy file `task-<id>.busy` (§2.3), releases the lock and tries again at the next poll, as for the ledger lock (DN7), with no limit on the retries (ADR-003); the status reads the waiting row "waits on a leftover job" (§2.2), and the operator or the agent may cancel. The runner removes the busy file once `restart` passes. The deadline is a fixed 30 minutes from the run's start, which is when the monitor starts, passed to the monitor by the agent path, which builds its own `Stop` with 30 minutes as the operator's path builds one from `--minutes` (`core/hyalos/src/run_cmd/os.rs:137-138`; the monitor reads it at `:407-425`); the operator's `os run` keeps `--minutes` (GT6). The wait has no time limit (ADR-003). |
| `Engine::start_os_job_on(at, task)` (S-02.3) | An open task. | `job.started` on `task`: substrate `hyalos`, tier `descriptor_held`, attestation none. | The `job.started` rules apply (`core/engine/src/state.rs:748-756`). | `start_os_job` keeps its behaviour, its single write and its callers (`core/engine/src/engine.rs:1252`); its doc comment (`:1250-1251`), which says no hyalOS task exists without its job, is updated. A job started this way joins `os_jobs`, so `record.linked` is accepted for it (`core/engine/src/state.rs:1165`, `:736-743`). |
| `task.created` for an agent-started task (S-01.1, S-04.2) | `Engine::submit(TaskCreated { request: os_request(identity, program) })`. | A v1 task with no job. | — | `os show` answers `os.no_such_task` until a job exists (ADR-003). |
| Agent's stop of a waiting task (S-02.6; DR5) | The cancel file. | `task.completed` with no job, written by the runner. It reads as `cancelled`, `cancelled (agent)` (§2.2). While the job runs, a stop interrupts the monitor instead, and the job ends `failed run.interrupted`, read as `completed`, `ended failed (run.interrupted)` (§4). | — | Two ends have no job: the agent's stop of a waiting task, and a refusal before the job (§2.5). The `task-<id>.refused` file tells them apart (§2.3); every other end has a job. |
| Operator's cancel of a waiting task (S-02.5; DR1) | `hyalos cancel <task>`, signed (`core/hyalos/src/operator_cmd.rs:147`). | `task.cancelled`. It reads as `cancelled`, `cancelled (operator, <reason>)` (§2.2). The runner sees it, removes the waiting directory, and exits 0. | A task that is not held is refused unless its `task-<id>.json` is a start document of the hyalOS kind whose `os_request(hyalos_task, program)` equals the task's `task.created` request (the lookup `runs` gains beside `view`, plan Slice 3): the command passes that condition to `cancel_task`, which otherwise gives the existing not-held refusal (exit 1, `task <id>: ` and `TaskNotHeld`'s text) and writes nothing. The engine refuses a task with a running or ended job. A task whose rename was interrupted has no `task-<id>.json` yet, so the command refuses it the same way until the finishing step has run (§2.3, *Start document* row). | Two checks, ADR-007 as amended by ADR-011 (answered by the author under the developer's delegation, 2026-12-06, reversing round 6). **Engine:** `task.cancelled` by a human is legal for a held task, as today, or for an open task that has had no job at all; `check_rules` tells the second from the task's jobs, with the same `self.jobs.values().any(|j| j.task == *task)` scan as `core/engine/src/state.rs:751` (merge tasks only today). Today it accepts only a held task (`core/engine/src/state.rs:778-785`). `TaskNotHeld`'s text, "only a held task can be cancelled", becomes "only a held task, or an open task with no job, can be cancelled" (`core/engine/src/state.rs:159-161`); the variant keeps its name (renaming it is the executor's choice, recorded in the progress file). **Command:** `hyalos cancel` passes the command's condition, whether the task is agent-started (its hyalOS-kind start document), to `Engine::cancel_task` as an argument, about 5 lines in `operator_cmd.rs`. Inside each write attempt, against the caught-up state, `cancel_task` accepts a held task, or, only when that argument is true, an open task that has had no job; otherwise it refuses `TaskNotHeld` and writes nothing. The state rule on replay stays "held, or open with no job". So the fix-issue path is unchanged: a fix-issue task whose only hold was released has no job yet, and the state rule would accept it, but it is not agent-started, so the argument is false and `cancel_task` refuses it, even when the release lands between the command's lookup and the append. No payload changes. The engine's cancel tests change with it (`core/engine/tests/cancel.rs:311-341`; plan Slice 3): `only_a_held_task_can_be_cancelled`'s `open` and `released` cases (no job; the `released` task's only hold was released, so open) move to a new test of the widened engine rule, leaving it its `done` case; a second new test proves a task with a running job is still refused, a third a task whose job has ended, and a fourth, `local_3_4_a_release_between_check_and_write_is_refused`, that `cancel_task` with the argument false refuses a task released before the call. In the new test `local_3_4_an_open_task_with_no_job_is_cancelled`, the moved `open` case is an agent-started task with no job, called with the argument true and accepted (`task.cancelled` written, the task `Cancelled`), and the moved `released` case is the released fix-issue task, called with the argument false and refused `TaskNotHeld`, nothing written; every other existing `cancel_task` call in the engine tests passes `false`, which accepts exactly what today's rule accepts, so its answer does not change. `a_log_that_cancels_what_could_not_be_cancelled_does_not_open`'s "not held" case (`core/engine/tests/cancel.rs:537`, `:569-580`), an open task with no job and a human `task.cancelled`, becomes an open task whose job is running, still refused; its expected substring, "only a held task", is still in the new text, so only its events change. A command-level test proves `hyalos cancel` refuses a released fix-issue task, also when a planted hyalOS-kind `task-<id>.json` whose request does not match its `task.created` request is beside it. |

### 2.5 Reason codes

| Code | When | What is written |
|---|---|---|
| `os.arguments_refused` | Unknown, missing or ill-typed argument, an empty `inputs`, or a line holding a newline | no task, no event |
| `os.task_unknown`, `os.task_unusable` | `os.task_unknown`: the name is outside the grammar, or the setup directory or the setup file is missing (the directory is checked for existence first). `os.task_unusable`: the setup file is unusable, or the setup directory, which exists, fails `install_safe` | no task, no event |
| `os.binary_missing`, `os.install_unsafe` | Existing codes: `core/` cannot use `hyalos-task-start` in the install, or the helper cannot use `hyalos-source-osv` or `task-kernel` beside it (§2.3, *Install directory*) | no task, no event |
| `os.fetch_failed`, `os.fetch_empty`, `os.facts_unreadable` | Existing codes, at the start, printed by the helper | no task, no event |
| `os.helper_failed`, `os.helper_timeout` | Existing codes: the runner cannot start, wait for or read the start helper, or the helper outlives its wait of 330 s (`core/hyalos/src/os_launch.rs:71-81`); and `os.helper_timeout` printed by the helper when `task-kernel task` outlives the helper's 30 s, as core's `read_facts` gives it (`core/hyalos/src/run_cmd/os.rs:397`) | no task, no event |
| `os.task_waiting` | An agent-started task with this identity waits or runs (ADR-006) | no task, no event |
| `os.busy: lock` | Existing code (`core/hyalos/src/run_cmd/os.rs:151`): other starts held `os-start.lock` through 30 s of retries every 500 ms (§2.3, *Start lock*) | no task, no event |
| `os.authorisation_malformed`, `os.authorisation_given`, `os.task_not_waiting` | `pass_authorisation` | no event |
| `os.authorisation_unwritable` | `pass_authorisation`: the authorisation file could not be written, synced or linked, or a malformed file was found again after replacing it (§2.3); new | no event |
| `os.inputs_changed` | At the run, after `prepare` returns, the runner finds that `os_request(facts.task, facts.program)`, from the facts `prepare` re-read from the waiting directory's files, differs from `task.created`'s request | no job: `task-<id>.refused` holds the code, then `task.completed` with no job; status `completed`, `ended failed (os.inputs_changed)`; `job_result` an error with that code |
| `prepare`'s existing group A codes (`os.no_kvm`, `os.ledger_missing`, …), and `Admission::Forbidden`'s code (`os.policy_forbids` or `os.policy_unavailable`) at the first admission | Run time, before `start_os_job_on` | no job, as for `os.inputs_changed` |
| `Admission::Unsigned`'s code at the second admission, `os.program_unsigned` (`core/hyalos/src/run_cmd/os.rs:169`, where the operator's run ends the job `Held` with it; only a revoke racing the job's start: GT11's "back to waiting" covers a revoke before the job starts; one after `job.started` ends the job `failed os.program_unsigned`, never `Held`), `Admission::Forbidden`'s reason at the second admission (`:170`), the credential codes, `os.monitor_failed`, `os.deadline`, `os.monitor_signalled`, `run.interrupted`, `engine.restarted`, `os.record_unreadable` | Run time, after `start_os_job_on`, as for the operator's run (`docs/operations/hyalos-tasks.md:236-248`). `os.monitor_signalled` and `os.record_unreadable` come from the monitor's wait and link (`core/hyalos/src/run_cmd/os.rs:429-446`); the operations page's table lacks both, and plan Slice 6 adds them | job started and ended `failed` or `deadline_exceeded` (DR6) |
| `os.ok` | The monitor exited 0 | job `succeeded`, record linked |

### 2.6 Documents and example

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `docs/operations/hyalos-tasks.md` (S-06.4, M5) | — | Slice 2 adds `hyalos-task-start` to its install step and its list of programs the engine starts from `<install>` (plan 2.4); Slice 3 does not edit it; Slice 6 does the rest. Sets out the task setup file and the agent's path. Replaces the statement at `:212` with: `status` and `result` show an agent-started task, and `os show` stays the operator's command. Covers compaction while a task waits (R2). | `cargo xtask docs` | The rule at `:9`, never give the driving agent a step that needs a passphrase, a credential or a decision, stays. |
| `docs/operations/mcp.md` (S-06.4, M5) | — | Lists both tools, both commands and §2.2's statuses, says that any agent credential may pass the identifier for any waiting task, as for stop (GT5), that the first kept stands (DR4) and that a wrong one fails the run at the notary once the program is signed (ADR-001, S-05.3), and, while the program is still unsigned, the operator may end the task with `hyalos cancel`, and says that `list_tasks`, unchanged, lists a task the agent stopped while it waited as `completed` though `job_status` reads it `cancelled`, `cancelled (agent)` (§2.1, `list_tasks` row), and that a cancelled end names who ended it. | `cargo xtask docs` | — |
| Archon example and page (S-07; DR7) | — | Two workflows, the wait node's script, an MCP config, and a page. `.archon/workflows/hyalos-os-task.yaml` has the spike's three nodes, `start`, `wait` and `report`. `.archon/workflows/hyalos-os-pass.yaml` has one bash node, with no model, which runs `hyalos pass-authorisation <task> <identifier>` from its two workflow inputs, so no model provider sees the identifier; the thin CLI needs no credential (`docs/operations/mcp.md:40`). No node of the first workflow can pass the identifier, which exists only after the start, once the agent's user has relayed the task identity to the customer and the customer has authorised it and returned the identifier. The developer, as the agent's user, launches the second workflow with two inputs, the v1 task id and the identifier, while the first workflow's `wait` node keeps polling. The identifier is not a secret (`docs/operations/hyalos-tasks.md:183`), but neither workflow echoes it. Any agent credential, or any user of the thin CLI, may pass an identifier for any waiting task, as any may stop one (GT5); the first well-formed one kept stands (DR4), and a wrong one fails the run at the notary once the program is signed (ADR-001, S-05.3), and, while the program is still unsigned, the operator may end the task with `hyalos cancel`. Both run as the developer's user on bot1, as the spike did, and the `wait` and `pass` bash nodes inherit the developer's shell environment, which the progress file records by variable name. How Archon launches a workflow with inputs, and the inputs' keys, are read on bot1 from the spike's file and Archon's own CLI help (read-only), not invented; if neither shows an input mechanism, the slice stops (plan Slice 6). The `start` node's prompt carries the four package lines of `hyalos-os/tasks/advisories/packages`. | — | The config names the credential only as `$HYALOS_AGENT_CREDENTIAL` (finding 1). Bash nodes assign substituted values unquoted and fail when a status cannot be read (finding 2). The wait decides only on a terminal status, `completed` or `cancelled` (the MCP states an ended agent-started task can read, §2.2; `failed` is not one); it does not read the result. The `report` node reads `job_result`, and the workflow reports success only when it says `succeeded` (S-07.1.e2; finding 5). The wait node runs the committed script `.archon/scripts/hyalos-wait.sh <task>`, which polls every 30 seconds, at most 120 polls (60 minutes), the two read from `WAIT_INTERVAL` and `WAIT_POLLS` with those defaults so a check can shorten them, reading `.status` of `hyalos status <task> --json`, the structured field written at `core/hyalos/src/mcp/mod.rs:615`, needing no credential (`docs/operations/mcp.md:40`), and exits 0 on `completed`, 3 on `cancelled`, 4 on a status it cannot read and 5 at the limit, so the workflow does not report success; the Hyalos task keeps waiting, and the page says the operator or the agent cancels it. The driving nodes, `start` and `report` in the first workflow, have `allowed_tools: []` and only Hyalos's server (finding 4); the pass node is a bash node and has neither. The page says how the developer launches the second workflow with its two inputs once the customer returns the identifier, says that any agent credential may pass the identifier for any waiting task as for stop (GT5), that the first kept stands (DR4) and that a wrong one fails the run at the notary once the program is signed (ADR-001, S-05.3), and, while the program is still unsigned, the operator may end the task with `hyalos cancel`, sets `DO_NOT_TRACK=1` or `ARCHON_TELEMETRY_DISABLED=1` (finding 6), names the model provider as an outside party (GT11), and gives the agent no decision step. |

## 3. Domain model

The log gains no entity. The new persisted things are files: the task setup file, the start document and the waiting directory, which the glossary names (context.md §5; DR8).

```mermaid
erDiagram
  TASK_SETUP_FILE ||--o{ START_DOCUMENT : "named by"
  START_DOCUMENT ||--|| TASK : "binds by os_request"
  TASK ||--o| AUTHORISATION : "keeps at most one"
  TASK ||--|| WAITING_DIRECTORY : "has while open"
  TASK ||--o| JOB : "has at most one hyalOS job"
  TASK }o--|| HYALOS_TASK : "covers"
  TASK }o--|| PROGRAM : "runs"
  PROGRAM ||--o{ PROGRAM_DECISION : "signed or revoked by"
  JOB ||--o| RECORD_LINK : "links"
  RECORD_LINK }o--|| HYALOS_TASK : "names"
  AUTHORISATION }o--|| HYALOS_TASK : "is for, at the notary"
  TASK {
    TaskId id
    Digest request
  }
  HYALOS_TASK {
    Digest identity
  }
  PROGRAM {
    Digest digest
  }
  AUTHORISATION {
    string identifier
  }
  START_DOCUMENT {
    string name
    string nonce
  }
  TASK_SETUP_FILE {
    string name
  }
```

Glossary names (context.md §5):
- `TASK` is the task (v1 task).
- `HYALOS_TASK` is the hyalOS task (task identity).
- `PROGRAM` is the program.
- `JOB` is the job.
- `RECORD_LINK` is the record and its link.
- `AUTHORISATION` is the authorisation (identifier).

The start document's kind (`"os_start": 1`) is what `resume_if_stopped`'s hyalOS branch reads to restart a stopped runner; `Runs::request` never reads it (§2.4, `--resume` row).
- `PROGRAM_DECISION` is the operator's decision `program.decided`.

## 4. State machines

### Agent-started hyalOS task

Every state comes from the log, the start document, the authorisation file and the refusal file. A state change never needs anyone to run `os run` (S-02.3). The runner makes each change; after a reboot no runner exists until the next server start or status read resumes it (R8), and only then does a waiting task move on. The states serve S-02.1–S-02.6, S-03.1–S-03.3 and S-05.2–S-05.3.

```mermaid
stateDiagram-v2
  [*] --> WaitsBoth: fetched and task.created, program not standing
  [*] --> WaitsAuthorisation: fetched and task.created, program already standing
  WaitsBoth --> WaitsAuthorisation: operator signs the program
  WaitsBoth --> WaitsSignature: agent passes the identifier
  WaitsAuthorisation --> WaitsLedger: agent passes the identifier
  WaitsSignature --> WaitsLedger: operator signs the program
  WaitsAuthorisation --> WaitsBoth: operator revokes the program
  WaitsLedger --> WaitsSignature: revoke seen by the admission after prepare, no job started
  WaitsLedger --> WaitsLedger: restart answers os.busy job, task-id.busy written, lock released, retried next poll
  WaitsLedger --> Running: lock taken, restart, prepare, admitted, job.started, admitted again
  WaitsLedger --> Refused: prepare or the first admission refuses, no job, task.completed and task-id.refused
  WaitsLedger --> Failed: refused after job.started, job ended failed
  Running --> Succeeded: monitor exit 0, record linked
  Running --> Failed: monitor failed, deadline, signalled, interrupted, restarted
  WaitsBoth --> Cancelled: operator cancel or agent stop
  WaitsSignature --> Cancelled: operator cancel or agent stop
  WaitsAuthorisation --> Cancelled: operator cancel or agent stop
  WaitsLedger --> Cancelled: operator cancel or agent stop
  Succeeded --> [*]
  Failed --> [*]
  Refused --> [*]
  Cancelled --> [*]
```

Notes:
- "Cancelled" covers two log forms that both have the MCP state `cancelled`, and their messages name who ended them: the operator's `task.cancelled` reads `cancelled (operator, <reason>)`, and the agent's stop, as `task.completed` with no job and no `task-<id>.refused`, reads `cancelled (agent)` (§2.2).
- "Refused" is `task.completed` with no job and a `task-<id>.refused` file holding the code of `prepare` (a group A code), of the runner's `os.inputs_changed` comparison after `prepare`, or of `Admission::Forbidden` at the first admission. It reads `completed`, `ended failed (<reason>)` (§2.2, §2.5).
- An agent stop during `Running` interrupts the monitor, and the task ends `Failed` with `run.interrupted`; its status reads `completed`, `ended failed (run.interrupted)`.
- The revoke race: under the ledger lock the runner runs `restart`, then `prepare` (which re-reads the facts and gives `may_touch`), then `admit_program(program, may_touch)` (a new first admission), then `start_os_job_on`, then the rename of the staged copy to `runs/<job seq>` and the `job` marker (`core/hyalos/src/run_cmd/os.rs:160-166`), then `admit_program` again (`core/hyalos/src/run_cmd/os.rs:153-155`, `:167`). A revoke seen by the admission check before `job.started` discards the staged copy, releases the lock and returns the task to WaitsSignature, with no job started. A revoke recorded after that check but before the admission check that follows `job.started` ends the job `failed os.program_unsigned`, never `Held`; one recorded after that second check does not stop the run (R7). A revoke never returns a task with a job to a wait.

Illegal transitions:

- WaitsBoth, WaitsSignature or WaitsAuthorisation → Running: a run needs both the signature and the identifier (ADR-003; S-02.4).
- Any Waits state → Failed or Succeeded without Running or WaitsLedger: the wait has no time limit and ends only by cancel or stop (ADR-003; GT6).
- WaitsSignature or WaitsLedger → WaitsBoth or WaitsAuthorisation: a kept identifier is never removed or replaced (DR4).
- Running → any Waits state: once its job has started, a revoke never returns the task to a wait. Recorded before the admission check that follows `job.started`, it ends the job `failed os.program_unsigned`; recorded after that check, it does not stop the run. The job is never held (M2).
- Running → Cancelled: the operator's `cancel` is refused for a task that has had a job, running or ended (the engine accepts only a held task or an open task that has had no job, and `cancel_task` accepts a task that is not held only when the command passes that it is agent-started, DR1), and the agent's stop ends the run `Failed`.
- Any state → Held: an agent-started task never ends `Held` waiting on `cancel` (DS1; M2).
- Succeeded, Failed, Refused or Cancelled → anything: a task that has ended is final. Another start makes a new task (S-01.1.e3).
- Any state → a second job: one hyalOS job per agent-started task (ADR-003).
- \[*] → any state, when another agent-started task with the same identity is in a Waits state or Running: the start is refused (ADR-006).

## 5. Flows

### Start (S-01, S-05.1)

```mermaid
sequenceDiagram
  participant A as Agent
  participant S as Server
  participant R as Runner
  participant H as hyalos-task-start
  participant C as Connector
  participant K as task-kernel
  participant L as Log
  A->>S: start_os_task with task and inputs
  S->>S: keys and types checked, else os.arguments_refused
  S->>R: start document written, runner spawned without the credential
  R->>R: waiting directory made, packages written
  R->>H: setup-dir, name, packages file, waiting directory
  H->>H: own binaries and setup file checked, else os.install_unsafe, os.binary_missing, os.task_unknown or os.task_unusable
  H->>C: packages, out, whole files, within the helper's 300 s
  C-->>H: exit 0, 2 as os.fetch_empty, any other code or a signal as os.fetch_failed
  H->>K: task guest inputs, within the helper's 30 s
  K-->>H: facts with identity and program, or killed at 30 s as os.helper_timeout
  H-->>R: task and program lines, or one reason code
  R->>L: under os-start.lock, catch up and refuse a duplicate identity
  R->>L: task.created with os_request of identity and program
  R->>R: start files renamed to task-id, os-start.lock held until the last rename
  R-->>S: task id on stdout, after the files are renamed
  S->>S: hyalos_task and program read from runs/task-id.json, after the Launcher returns task id
  S->>L: read state
  S-->>A: task, hyalos_task, program, waiting_on
```

### Wait and run (S-02.1–S-02.4, S-04.3, S-05.2, S-05.3)

```mermaid
sequenceDiagram
  participant O as Operator
  participant A as Agent
  participant S as Server
  participant R as Runner
  participant L as Log
  participant M as Monitor
  participant N as Notary
  O->>L: hyalos os sign program, signed decision
  A->>S: pass_authorisation with task and identifier
  S->>S: form checked, authorisation file written once
  loop every 500 ms
    R->>L: catch_up, program stands?
    R->>R: authorisation file? cancel file?
  end
  R->>R: ledger lock, waiting while it is held
  R->>L: restart ends any job a killed engine left
  R->>R: prepare copies and rereads facts, gives may_touch
  R->>L: admit_program with may_touch, Unsigned discards the copy and returns to the wait
  opt prepare refuses with a group A code, the runner finds os.inputs_changed, or the admission answers Forbidden
    R->>R: staged copy discarded, task-id.refused written with the code
    R->>L: task.completed with no job, then the lock released and the runner exits
  end
  R->>L: job.started through start_os_job_on
  R->>R: staged copy renamed to runs/job seq, job marker written
  R->>L: admit_program again, Unsigned ends the job failed os.program_unsigned, Forbidden ends it failed with its reason
  R->>R: credentials by descriptor
  R->>M: monitor with HYALOS_NOTARY_AUTHORISATION and descriptors
  M->>N: sessions with the intent link
  N-->>M: served, or refused when the task is not the authorised one
  M-->>R: exit and record
  R->>L: job.ended, record.linked, task.completed in one write
```

### Read (S-03, S-04.2, S-05.5)

```mermaid
sequenceDiagram
  participant A as Agent
  participant S as Server
  participant L as Log
  participant F as Runs files
  participant O as Operator
  participant C as Customer
  A->>S: job_status or job_result
  S->>L: read state with the public key
  S->>F: start document checked against task.created, authorisation file
  S-->>A: status message, or the result from the job and its link
  O->>L: hyalos os show task, once the job exists
  C->>C: hyalos-verify on the record and ledger
```

### End a waiting task (S-02.5, S-02.6)

```mermaid
sequenceDiagram
  participant O as Operator
  participant A as Agent
  participant S as Server
  participant R as Runner
  participant L as Log
  alt operator cancels
    O->>L: hyalos cancel task, signed, an agent-started task that has had no job
    R->>L: catch_up sees task.cancelled
  else agent stops
    A->>S: tasks/cancel or hyalos stop
    S->>R: cancel file written
    R->>L: task.completed with no job
  end
  R->>R: waiting directory removed, runner exits 0
```

## 6. Test strategy

| Level | Proves | How | Fixtures and test data |
|---|---|---|---|
| unit, hyalOS | Setup-file parsing and its checks, as plan Slice 2's 2.1 tests them: a symbolic link, mode 644, another owner (a unit test of the owner comparison, a function taking the file's owner and the effective uid as two uids, in the helper's source), empty, over 4,096 bytes, an unknown key (a first word other than `guest` or `file`) and a missing guest; a bad name (`../x`, uppercase, 33 characters, empty), a bad line (`..`, a path that is not absolute, `guest` not first), a linked, foreign or missing guest or whole file, a directory as the setup file, a group-writable guest or whole file, and mode 400 accepted (plan 2.1). A file changed between the look and the open is not tested. Also the helper's own binaries (2.6), the fetch limit and the `task-kernel` limit (2.5), the helper's order and its reason codes. | `hyalos-os/connect/tests/task_start.rs`, in the connect crate (plan Slice 2), with stand-in `hyalos-source-osv` and `task-kernel` scripts. CI's `hyalos-os` job. | Exactly the tested cases: setup files that are a symbolic link, of mode 644, empty, over 4,096 bytes, with an unknown key, and with no guest line; a directory where the setup file should be; a guest of mode 664 and a whole file of mode 664 (group-writable); another owner, as a unit test of the owner comparison; an install missing `hyalos-source-osv`, one missing `task-kernel`, and one each with `hyalos-source-osv` or `task-kernel` group-writable; real and effective uids that differ, as a unit test of a function taking the two; a stand-in connector that sleeps past a 1-second limit, and a stand-in `task-kernel` that sleeps past a 1-second limit (`os.helper_timeout`); a stand-in connector that exits 3 and one that ends by a signal (`os.fetch_failed`), each having written part of `inputs` first, so the test checks that the partial `inputs` is removed. |
| unit | Argument checks. Start-document recognition. `os_task_view`'s mapping to §2.2. The thin CLI's parsing and exit 2. The word check that now includes `sign`. | `#[cfg(test)]` modules in `os_agent.rs`, `mcp_cmd.rs` and `tools_cmd.rs`. `cargo test -p hyalos --locked` (context.md §4). | States built from events, as `core/hyalos/src/run_cmd/drive.rs:700-740` builds them. |
| integration, over stdio | Start, refusals, the wait's statuses, the identifier handoff, stop, cancel, and fix-issue answers unchanged. | The `hyalos` binary over stdio with an issued agent credential (context.md §3, *Tests of the MCP surface*). This could be a new `core/hyalos/tests/os_agent.rs`, with the slice choosing the file. The spawned runner is driven up to the wait, which needs no KVM. | `os_fixture::Machine`: `fetch_ready` and its `source` scenarios (`fail`, `empty`), `facts`, `decide(program, stands)` (`core/hyalos/tests/os_fixture/mod.rs:33-38`, `:392`, `:497`). A stand-in `hyalos-task-start` in the fixture install answers as the real helper would, so core's stdio tests do not parse setup files. |
| integration, in-process runner | The run once both are in place. The identifier reaches the monitor unchanged (GT4). Descriptors only. Result fields and link. Revoke in the wait. Ledger wait. | `os_agent::drive` is called on a thread with a stand-in KVM file and a short `Stop`, while the test signs, writes the identifier or holds the ledger lock, as `os_run_with` does (`core/hyalos/tests/os_fixture/mod.rs:424-471`). The stub monitor records its environment and descriptors. The one test seam is `drive`'s `after_start` hook, an `FnOnce` closure parameter the runner calls once, between `start_os_job_on` (with the rename and the `job` marker) and the second admission; the `hyalos run` path passes a no-op, and only a test under `core/hyalos/tests/` passes one that acts, as `local_5_2_the_runner_ends_the_job_on_a_revoke_after_it_started` does by revoking the program with the fixture's throwaway operator key. The stub monitor cannot serve here, since it starts after the second admission. | `Machine::live(scenario)`, `kvm()`, `STUB_RECORD_SHA256`, `AUTHORISATION` (`core/hyalos/tests/os_fixture/mod.rs:80-84`, `:379`, `:407`). No new environment variable (GT8). |
| structural | Budgets, the tool list against `COMMANDS`, docs references, the example's text. | `cargo xtask lines`, `cargo xtask docs`, the `mcp.rs` and `os_mcp.rs` tool-list tests, and `grep` over the committed example. | — |
| dry run and end to end on bot1 | The notary's real refusal, the customer's real verifier, and Archon. | The proof slice runs the procedure and records ids in its progress file (README rule 4). The notary's task binding is its own tested behaviour (ADR-0152; GT4). | bot1 with `/dev/kvm`, an install, a notary with a fresh canary, and Archon (A1, A2). The developer plays operator and customer (GT9). |

Level of each example in the prd:

| Example | Level |
|---|---|
| S-01.1.e1, S-01.1.e2, S-01.2.e1, S-01.3.e1, S-01.3.e2, S-01.4.e1, S-01.5.e1 | integration, over stdio |
| S-01.1.e3 | integration, over stdio: stop the first task, then start again |
| S-02.1.e1, S-02.2.e1, S-02.5.e1, S-02.6.e1, S-02.6.e2 | integration, over stdio |
| S-02.4.e1, S-03.4.e1 | integration: `os_agent::drive` in-process against the stub monitor, then read over stdio |
| S-02.3.e1, S-02.3.e2, S-02.3.e3, S-02.7.e1, S-02.8.e1 | integration, in-process runner |
| S-03.1.e1, S-03.2.e1 | integration, in-process runner, then `job_result` over stdio |
| S-03.3.e1, S-03.5.e1 | integration, over stdio (S-03.5.e1 by the existing `mcp.rs` fix-issue tests, unchanged) |
| S-04.1.e1 | unit (`tools_cmd`) and integration (`os_mcp.rs` tool list) |
| S-04.1.e2 | integration (`os_mcp.rs`, existing) |
| S-04.2.e1 | integration, in-process runner, then `hyalos os show` |
| S-04.2.e2 | integration, over stdio |
| S-04.3.e1, S-04.3.e2 | integration, in-process runner |
| S-04.5.e1, S-04.5.e2 | structural (`cargo xtask lines`) and review |
| S-05.1.e1 | integration, over stdio (the reply holds the identity), and end to end on bot1 (the record the verifier accepts holds them in `inputs_hex`) |
| S-05.2.e1 | integration, in-process runner (the identifier reaches the monitor unchanged), and end to end on bot1 |
| S-05.3.e1 | integration, in-process runner: a refusing monitor ends the job `failed os.monitor_failed` with no link and nothing linked. The notary's refusal itself is proven by the notary's own existing test for another task, in `hyalos-os/attest/tests/notary.rs` (ADR-0152). |
| S-05.3.e2, S-05.4.e1 | the notary's own tests in `hyalos-os/attest/tests/notary.rs` (ADR-0152), new: an older round after `--again` (S-05.3.e2, plan 5.6) and an identifier never issued (S-05.4.e1, plan 5.7). |
| S-05.5.e1, S-05.5.e2 | end to end on bot1 |
| S-06.1.e1, S-06.2.e1, S-06.3.e1 | integration, over stdio |
| S-06.1.e2, S-06.4.e1 | structural |
| S-06.2.e2 | unit |
| S-07.1.e1, S-07.1.e2, S-07.4.e1 | end to end on bot1; S-07.4.e1's rule (only a terminal status ends the wait) also by the wait script's check against a stub `hyalos` (plan Slice 6) |
| S-07.3.e1, S-07.3.e2 | dry run on bot1 of the wait node with a substituted value; S-07.3.e2 also by the wait script's check against a stub `hyalos` printing an unreadable status (plan Slice 6) |
| S-07.2.e1, S-07.6.e1 | structural (`grep` of the committed files) |
| S-07.5.e1 | review of the page |

## 7. Risks

| # | Risk or assumption | Mitigation |
|---|---|---|
| R1 | About 460 `core/` lines would be added before the helper shrink, about 380 after (ADR-0154; A5). | ADR-008 moves the start's work into hyalOS, and ADR-009 and ADR-010 name the removals the first slice makes: about 282 from context.md §2.8 (about 162 real removals, the bare Cedar evaluator staying, and about 120 net from the schema move), and about 148 more from the first slice's own sweep of `core/`, for a target of 430 against about 380 added in Slices 3 to 5 (§1, *Line budget*). Below 430 the first slice stops for the developer (ADR-010). Each slice states its lines added and removed. After every later slice `cargo xtask lines` shows the trusted core at or below 29,521 (S-04.5). |
| R2 | A waiting runner holds its task lock for days, and `log compact` and `prune` refuse while any run is held (`core/hyalos/src/runs.rs:120-150`; `core/hyalos/src/log_cmd.rs:332`, `:478`). | The operations page says so. The operator cancels a waiting task first. DR9. |
| R3 | A start takes at most about 5.5 minutes (the helper's fetch 300 s plus facts 30 s, 330 s); the `Launcher`'s 390 s wait (`FETCH_LIMIT` 300 plus `START_WAIT` 90) holds it with the start lock's 30 s (§2.4, `Launcher` row). That is longer than some MCP clients wait for a tool call. Unchecked for Archon and Claude Code. | The runner carries on. A retry is refused `os.task_waiting: task <id>`, which names the task, and `list_tasks` shows it. DR10. |
| R4 | The operator's `hyalos cancel` is refused for an open task with no hold today (`core/engine/src/state.rs:778-785`), so S-02.5 fails without an engine change. | DR1 is blocking. A stop condition in the slice that builds the wait. |
| R5 | A spawned runner cannot be given a stand-in KVM path without a new environment variable (GT8). | The run is tested in-process through `os_agent::drive`. The spawned path is tested up to the wait, and end to end on bot1. |
| R6 | The runner's 500 ms `catch_up` over days could cost CPU on a large log. | `catch_up` reads only new events (`core/engine/src/engine.rs:601`). |
| R7 | A revoke can land between the admission check and `job.started`. | The runner's order under the ledger lock is `restart`, `prepare` (which gives `may_touch`), `admit_program(program, may_touch)` (a new first admission), `start_os_job_on`, the rename of the staged copy to `runs/<job seq>` and the `job` marker (`core/hyalos/src/run_cmd/os.rs:160-166`), `admit_program` again (`core/hyalos/src/run_cmd/os.rs:153-155`, `:167`). An `Unsigned` at the first check discards the staged copy, releases the lock and returns the task to waiting on the signature, with no job started. Admission is checked again after the job starts. A revoke recorded before the admission check that follows `job.started` ends the job `failed os.program_unsigned`, never `Held`; one recorded after that check does not stop the run (§4). |
| R8 | After a reboot, nothing resumes a waiting task until a server starts or someone asks for its status. A signature that arrives meanwhile does not start the run. | `resume_all` runs on every server start, and a status read (`job_status` or `hyalos status`) resumes the task (`core/hyalos/src/runs.rs:412-450`), through `resume_if_stopped`'s hyalOS branch before its `Runs::request` gate, which stays unchanged (§2.4, `--resume` row). The run then starts with no further command from the operator or the customer (prd S-02.3.e1). The operations page says so. |
| R9 | Any process of the engine's user can write the start document or the authorisation file. | The document must match `task.created`'s request. A forged identifier is refused by the notary before anything is spent (ADR-0152; S-05.4). This is the same trust as today's fix-issue documents. |
| R10 | Fix-issue answers drift while `view`, `cancel` and `resume` are widened (S-03.5, S-06.3). | Agent-started hyalOS tasks have their own view function, `Runs::request` is unchanged, and their resume is a separate branch of `resume_if_stopped` (§2.4). The existing `mcp.rs` tests stay unchanged and must pass. |
| R11 | bot1 lacks Archon, KVM or a notary (A1, A2). | The developer prepares bot1 (an install holding `hyalos-task-start`, a notary with a fresh canary) before the proof slice; a stop condition in that slice. |

## 8. Pre-mortem

| # | Failure story | Maps to |
|---|---|---|
| P1 | The slices were built, but no `core/` removals were found, so nothing merged. | R1. DR2 is settled before slicing. The first slice stops below 430 removed (ADR-010). A stop condition in every slice that adds `core/` lines: `cargo xtask lines` shows the trusted core above 29,521. |
| P2 | Operators found agent tasks they could not cancel, and cleared them by hand in the runs directory. | R4, DR1. A stop condition in the slice that builds the wait: `hyalos cancel` on a waiting task is refused. |
| P3 | Log compaction was blocked for a week by a task the customer never authorised. | R2. The operations page in the slice that writes the docs. |
| P4 | Agents retried starts after client timeouts, and customers saw several identities for one request. | R3, ADR-006. Integration test S-01.1.e2. |
| P5 | A fix-issue answer changed shape while the readers were widened, and an Archon v1 workflow broke. | R10. A stop condition in each slice that widens `job_status` and `job_result` (Slices 4 and 5): any existing `mcp.rs` assertion edited. |
| P6 | The tests passed but never ran a hyalOS job through the runner, and the first real run failed at `prepare`. | R5. The in-process runner tests in the slice that builds the run. The bot1 proof. |
| P7 | A run read different inputs from the ones the customer authorised, because the waiting files changed. | `os.inputs_changed`, checked by the runner after `prepare` returns (§2.5). The notary's task binding (ADR-0152). |
| P8 | The proof could not be repeated because the example lived where Archon does not look. | DR7. A stop condition in the proof slice: the workflow is not found from a fresh worktree. |

## Modifier: security

**Assets.**
- The engine key and `operator.key`: never in the agent's path. The runner holds the engine key;
  the server and the thin CLI read the log with the public key only (context.md §1).
- The agent credential: removed from the runner's environment (`core/hyalos/src/runs.rs:343`), and
  never needed after the start (GT11).
- The credentials a run needs (model key, transport key, effect credentials): handed to the monitor
  by descriptor only, never read (ADR-0151; §2.4).
- The customer's authorisation attempts: spendable only on the task identity the customer
  authorised (ADR-0152), and only by one agent-started task at a time (ADR-006).
- The operator's decisions: signing and revoking a program, cancelling a task. No tool or command
  makes one (S-04.1; `tools_cmd::DECISIONS`).

**Entry points.**

| Entry point | Who reaches it | What it can do | Mitigation |
|---|---|---|---|
| `start_os_task` / `hyalos start-os` | An agent credential, or a local user of the thin CLI | Trigger one fetch from OSV for a task the operator set up, and one waiting task | Only names with a setup file (ADR-005); arguments checked, never echoed (§2.1); one waiting task per identity (ADR-006); nothing runs before `os sign` and an identifier |
| `pass_authorisation` / `hyalos pass-authorisation` | The same | Keep one identifier for any waiting task, whoever started it (GT5) | Form check only; written once (DR4); the notary refuses any run whose task is not the authorised one, before anything is spent (ADR-001, ADR-0152) |
| `job_status`, `job_result`, `tasks/cancel`, `hyalos stop` | The same | Read a task, stop it | Any agent credential may read or stop a task, as for fix-issue today (GT5); read from the log's state; a stop ends the task and spends nothing |
| The runs directory | Any process of the engine's user | Write a start document, an authorisation or a cancel file | The document must match `task.created`'s request (R9); a forged identifier is refused by the notary; the same trust as fix-issue's files |
| The task setup file | The operator | Name what an agent may start | Checked before it is read: not a symbolic link, mode 600 or 400, owned by the helper's effective uid, the same file when opened; the guest and whole files it names get the same check with `mode & 0o022 == 0` in place of the mode rule (§2.3) |

**Threats and their answers.**
- *The agent signs or authorises.* No tool or command does; the tool-list tests and `DECISIONS`
  check it (S-04.1).
- *The agent runs a task the customer did not authorise.* The notary binds the identifier to its
  task identity and refuses the run before its first session (ADR-0152; S-05.3, S-05.4).
- *A second start takes another run's authorisation.* Refused `os.task_waiting` (ADR-006).
- *The waiting inputs are swapped before the run.* `prepare` re-reads the facts and ends the task, with no job,
  `failed os.inputs_changed` (§2.5; P7), and the notary refuses a run whose task differs.
- *A tainted value or input is echoed.* Replies carry ids, digests, paths and reason codes only
  (prd Privacy; CLAUDE.md:26).
- *An unsigned program's run is left held.* It never ends `Held`; it waits (ADR-003; M2).

No `auditor` findings exist for this area.

## Modifier: integration

| Outside party | Contract | Failure modes | Timeouts and retries | How tests fake it |
|---|---|---|---|---|
| OSV, through the install's `hyalos-source-osv` | The connector reads the package list from a file and writes framed input records; exit 0, 2 (no advisory), or 1 (failure); any other code, or a signal, is a failure too (context.md §2.3; `core/hyalos/src/os_cmd.rs:127-135`) | Unreachable, malformed reply, malformed list: `os.fetch_failed`; no advisory: `os.fetch_empty`. Nothing waits | `FETCH_LIMIT` (`core/hyalos/src/os_launch.rs:40`); no retry, the agent starts again | `os_fixture::Machine::fetch_ready` with its `source` scenarios (§6) |
| The customer's notary | The monitor sends `HYALOS_NOTARY_AUTHORISATION` and the intent link; the notary serves or refuses (ADR-0152) | Unreachable, stale canary, attempts used up, wrong task: the run ends `failed os.monitor_failed` with no link (GT6) | The run's 30-minute deadline from its start (`os.deadline`); no retry | The stub monitor in `os_fixture` (§6); the notary's own tests for its refusals (GT4) |
| MCP clients (Archon, Claude Code) | MCP revision 2026-07-28 over stdio or HTTP (`docs/operations/mcp.md:3`) | A client gives up on a long `start_os_task` call (R3) | The runner carries on; a retry is refused `os.task_waiting` naming the task (DR10) | The `hyalos` binary over stdio in `core/hyalos/tests` (§6) |
| Archon on bot1 | Two committed workflows, the task workflow and the pass workflow, and an MCP config (§2.6; spike findings 1 to 6) | Quoting, missed states, telemetry, model provider off-host | Its wait node polls every 30 seconds, decides only on a terminal status, and fails after 60 minutes without reporting success | Not faked: the proof slice runs it on bot1 (GT9) |

## Modifier: public-api

- **Consumers.** Driving agents over MCP (Claude Code, Archon nodes), scripts over the thin CLI,
  and the operations pages.
- **What is added.** Two tools and two commands (§2.1), their structured outputs, the fixed status
  messages (§2.2) and the reason codes (§2.5). The task setup file's form (§2.3) is an operator
  contract.
- **Versioning.** The MCP revision is unchanged. No wire message, event payload or manifest field
  changes, so no version bumps (CLAUDE.md, *Changing what is stored or sent*). The two tools are
  appended to `COMMANDS` in order.
- **Compatibility.** The six existing tools and seven commands (the six pairs of `COMMANDS`, `core/hyalos/src/tools_cmd.rs:19-26`, and `stop`, which is `TASK_METHODS`' `tasks/cancel` at `:31` and no tool) keep their names, arguments and
  answers (S-06.3); the fix-issue `job_status` and `job_result` answers are pinned by the existing
  `core/hyalos/tests/mcp.rs` assertions (P5). The only edit to an existing `mcp.rs` assertion is
  appending the new tool names to the tool-name list at `core/hyalos/tests/mcp.rs:956-963` (its `assert_eq!` is at `:954`); any
  other edit stops the slice.
- **Deprecation policy.** Nothing is deprecated. A later change to a new tool's arguments or outputs
  is a new ADR, as for the existing tools (ADR-0075).
- **Compatibility tests.** `core/hyalos/tests/mcp.rs:941-963` (tool list equals `COMMANDS`),
  `core/hyalos/tests/os_mcp.rs:156-222` (no decision tool), the new over-stdio tests (§6), and the
  MCP conformance job when `core/` changes (context.md §4).
