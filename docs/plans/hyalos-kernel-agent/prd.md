# PRD — An agent starts a hyalOS task

## Problem

A driving agent can hand Hyalos a v1 fix-issue job today, but it cannot hand Hyalos a hyalOS task. Hyalos's vision is "one tool an agent can use without getting you into trouble" (`docs/prd/hyalos.md`). For hyalOS tasks the agent has no door at all.

1. **No tool starts a hyalOS task.** `hyalos os fetch`, `os run` and `os show` are operator commands only, and no MCP tool names them (context.md §1, *hyalOS tasks today are the operator's*).
2. **Nothing reads one back.** `job_status` and `job_result` answer "there is no such task" for any task that has no request document, and every hyalOS task lacks one. The operations page says `hyalos status` and `hyalos result` do not show a hyalOS task (context.md §1, same paragraph; `docs/operations/hyalos-tasks.md:212`).
3. **Nothing waits.** An unsigned program ends the job `Held`. The operator has to cancel it, sign, and run it again. A run with no accepted authorisation ends `failed os.monitor_failed` (context.md §1, *An unsigned program is held, and nothing waits*; *Where a customer's authorisation is checked*). An agent that started a run would be left with a held job that only the operator's `cancel` can clear.
4. **The authorisation has one path.** The customer's identifier reaches a run only through the operator's `os run --authorisation` argument (context.md §1, *Where a customer's authorisation is checked*). Nothing carries it to a run that someone else started.

The evidence that the agent's side of this works is the Archon spike on bot1 (README, *What the Archon spike showed*). A workflow drove a v1 job end to end through `hyalos mcp`, and the agent saw the operator's hold without being able to clear it. The repository holds no record of that spike (context.md §1, *Not in the repository*).

## Users and jobs

- **Driving agent:** a coding agent such as Claude Code, Hermes or an Archon workflow node. It holds only an agent credential the operator issued, and it decides nothing (context.md §5, *Driving agent*).
- **Operator:** the person who runs the engine, sets up the hyalOS install and signs programs with `operator.key` (context.md §5, *Operator*).
- **Customer:** the party that runs the notary, authorises one hyalOS task, and verifies the record with their own verifier (context.md §5, *Customer*).
- **Workflow author:** whoever writes and commits an Archon workflow that drives Hyalos, often the operator.

**Jobs.**

- Driving agent: "When I need an attested record, such as advisories over a package list, I want to ask Hyalos to run a task the operator set up and follow it to the end, so I can hand the customer an outcome and a record to verify."
- Operator: "When an agent asks for a hyalOS task, I want to be the only one who signs its program, and to see and end the task myself, so I can let an agent start work without giving it a decision."
- Customer: "When an agent's task asks for my authorisation, I want to see the task identity before authorising, and the input records afterwards, from my own verifier, and to know that no other run can use it, so I can verify the record afterwards."
- Workflow author: "When I commit a workflow that drives Hyalos, I want a working example and a page that says how to run it safely, so I can repeat the proof without rediscovering the spike's pitfalls."

## Goals

- G1. A driving agent that holds only its agent credential starts a hyalOS task the operator set up, by name and with that task's inputs.
- G2. The agent follows the task while it waits on the operator's signature and the customer's authorisation. The task stays open and visible until both are in place, then runs without anyone running `os run` again (DS1).
- G3. The agent reads back the outcome, the reason, and where the record is, ready for the customer to verify.
- G4. Every decision stays with a person. The operator signs, the customer authorises, and no tool or thin-CLI command does either.
- G5. The customer's authorisation reaches a run the agent started, and a run whose task is not the authorised one is still refused before it is served (ADR-0152).
- G6. An Archon workflow committed to the repository drives one task end to end on bot1, with a second, hand-launched workflow that passes the customer's identifier, and an operations page beside them.

## Non-goals

- New hyalOS task kinds (Brief, *Not in scope*).
- Changes to the notary's protocol beyond what the authorisation handoff needs (Brief, *Not in scope*).
- The packaged notary, #618 (Brief, *Not in scope*).
- Any tool or command that signs, revokes, authorises, approves, releases or cancels for the operator or the customer. Those stay operator or customer acts (CLAUDE.md; ADR-0074). The agent may stop its own agent-started task (S-02.6, DN6).
- Changing the operator's own `hyalos os fetch`, `os run` and `os show`. They keep working as they do today (context.md §2.3, *Fate*).
- Changing the fix-issue path. `start_job` and the existing reading of fix-issue runs stay as they are (context.md §2.1, *kept* rows).
- A CI harness for the Archon proof. The proof runs on bot1, outside CI (context.md §4; DS3).
- A graphical approval view, or MCP Apps.
- Testing Archon itself. Spike finding 4 (MCP-only nodes keep to their task) is used as a pattern in the example (S-07.6). It is not tested.

## Success measures

- M1. The committed Archon workflow, with the hand-launched pass workflow handing over the customer's identifier, drives the advisories task on bot1 from start to a terminal status, and the customer's own `hyalos-verify` accepts the record.
- M2. Across every proof run, no agent-started task ends `Held` with reason `os.program_unsigned` waiting on the operator's `cancel`.
- M3. `cargo xtask lines` after the last slice shows the trusted core no larger than before the first slice (29,521 by context.md §1's recount) and `core/hyalos/src/mcp` within 1,000.
- M4. The tool list still holds no tool that signs, authorises or admits a program, as `core/hyalos/tests/os_mcp.rs` checks (context.md §2.5).
- M5. `docs/operations/hyalos-tasks.md` says `status` and `result` show an agent-started hyalOS task (an operator's `os run` task stays `os show`'s, settled DN8), and `docs/operations/mcp.md` lists every new tool and its command.

## Non-functional requirements

| Quality | Target |
|---|---|
| Performance | The start call returns once the task exists, without waiting on a person (signature or authorisation). There is no numeric target beyond this: how long a run takes depends on the monitor and the notary, which do not change. |
| Reliability | A waiting or running agent-started task keeps going after the MCP server exits, and is resumed from the log if its runner stops, as fix-issue runs are (context.md §3, *Start a process that holds the key*). Its terminal status and result can always be read, however many intermediate states a poller missed (spike finding 5). |
| Security | No tool decides. The agent credential never reaches the runner's environment (context.md §1, *The server holds no engine key*). Credentials go to the monitor only by descriptor (ADR-0151). A run whose task is not the authorised one is refused before any session is served (ADR-0152). Reasons are `ReasonCode`s, never free text (context.md §1, *Two principals*). |
| Privacy | Replies, errors and log lines never echo the inputs the agent gave (for example the package list). They carry only ids, reason codes, digests and paths (CLAUDE.md:26). The example workflow's operations page turns off Archon telemetry (spike finding 6). |
| Accessibility | none: there is no user interface. Thin-CLI output follows the existing commands' text and `--json` forms. |
| Observability | Every state of an agent-started task, including each wait, is visible from the event log and the runs files the design names, through the status tool and `list_tasks`, and through `hyalos os show` once the task has a hyalOS job (today `os show` answers `os.no_such_task` for a task with none, `core/hyalos/src/os_cmd.rs:144`, `:170`). Every failed end carries a reason code, and a cancelled end names who ended it. `list_tasks` lists a waiting task `open` with no jobs, and a task ended by the agent's stop or a refusal with no job `completed`; one the operator cancelled is `cancelled`; the status tool `job_status` names how it ended and who ended a cancelled task (`cancelled (operator, …)` or `cancelled (agent)`), and `job_result` answers the existing "was cancelled" text. A changed event payload bumps `SCHEMA_VERSION` (context.md §1, *Two principals*). |
| Compatibility / portability | The six existing tools and seven existing thin-CLI commands keep their names, arguments and answers (context.md §1, *The agent's door today*). The operator's `os` commands are unchanged. MCP revision 2026-07-28 stays. A proof host needs `/dev/kvm`, as every hyalOS run does. |
| Maintainability | Net lines added to `core/` are zero or fewer: each line added is paid for by removing one elsewhere in `core/` (ADR-0154). `core/hyalos/src/mcp` stays within 1,000 lines, and context.md §1 recounts 69 left. Each new tool has its thin-CLI command in the same change (context.md §1, *Two principals*). A new ADR starts at 0155. |

## Assumptions

| Assumption | How to validate | If false | Probe |
|---|---|---|---|
| A1. bot1 still has Archon and `~/projects/archon-spike`, and Archon can still run a workflow whose nodes use only `hyalos mcp`'s tools. | On bot1, `ls ~/projects/archon-spike` and run the spike's workflow once against a fix-issue job. | S-07 needs another host or engine, and DS3 is re-opened. | not run: needs bot1 |
| A2. bot1 can run a hyalOS task: `/dev/kvm` opens, a hyalOS install is built, and a notary with a fresh canary pass is reachable. | On bot1, `test -r /dev/kvm && test -w /dev/kvm`, then the operator procedure `docs/operations/hyalos-tasks.md:165-220` by hand. | S-07 cannot reach a record. The slice stops and the developer sets it up. | not run: needs bot1 |
| A3. The advisories task's inputs, a list of `ecosystem name version` lines like `hyalos-os/tasks/advisories/packages`, can be written to a file the existing connector reads unchanged (the connector takes a path, `hyalos-os/connect/src/bin/hyalos-source-osv.rs`). | Read `hyalos-os/tasks/advisories/packages` and the connector `os fetch` runs (`core/hyalos/src/os_cmd.rs:115-139`). | S-01 needs a different input form, or a new task kind (out of scope). | held: the connector reads a path (`hyalos-source-osv.rs:27-29`); the start tool writes the list to a file |
| A4. The customer's identifier can reach an agent-started run with no change to the notary's protocol beyond the handoff, because the identifier is not a secret and ADR-0152 already binds the run to its task. | Read `hyalos-os/notary/src/bin/notary.rs:237-248`, `:411-470`, `:775-788` and ADR-0152's Decision. | The notary scope in the Brief grows, and G5 needs a new protocol ADR. | held: `notary.rs:237-248` refuses `held.task != intended`; the identifier is not a secret (`hyalos-tasks.md:183`) |
| A5. `core/` has enough lines that can be removed without loss to pay for the new tools, the wait and the handoff (ADR-0154). | Run `cargo xtask lines` and list candidate removals in `core/`. | The work waits, or more of it moves to hyalOS (ADR-0154's default). | not run: needs a list of removal candidates (design) |
| A6. `list_tasks` already lists hyalOS tasks with their status and job outcomes. context.md read this from the code but did not run it. | Run `hyalos tasks` after an operator `os run` in the `os_fixture` setup. | S-04.2 needs a change to `list_tasks` too. | held by reading `mcp_cmd.rs:485-505` (no kind filter); not run: needs a built hyalos |
| A7. The runner's resume from the log can carry a task that waits for hours or days on two people (context.md §3, *Start a process that holds the key*). | Read `core/hyalos/src/runs.rs:194-207`, `:412-445`, and check whether anything there has a time limit. Note that `resume_if_stopped` skips a task whose last job is `Held` (`core/hyalos/src/runs.rs:416-420`, `:475-484`), and every existing runner wait is bounded by the run's deadline (`core/hyalos/src/run_cmd/step.rs:123`, `core/hyalos/src/run_cmd/drive.rs:130`). | The wait needs its own durable record and resume path, which adds `core/` lines. | held for the cited lines; resume skips a held last job and runner waits are deadline-bound, so the wait needs its own resume (design) |
| A8. A 30-second poll of the status tool, as in the spike, is enough to reach the terminal status and the result of a hyalOS task (spike finding 5). | Observed for fix-issue in run 2 (`781ed43a`). Repeat in the S-07 proof run. | The example workflow's wait step changes. | not run: needs bot1 and Archon |

## Story map

| Operator sets up | Agent starts | People sign and authorise | Run | Agent reads | Customer verifies |
|---|---|---|---|---|---|
| S-04 | S-01 | S-02 | S-05 | S-03 | S-05 |
| S-07 | S-06 | S-04 | S-07 | S-06 | S-07 |
| | S-07 | S-05 | | S-07 | |

## Stories and acceptance criteria

### S-01 Start a hyalOS task the operator set up

As a driving agent, I want to start a hyalOS task the operator set up by naming it and giving its inputs, so that I can get an attested record without being given any decision.

- **S-01.1** Given a task the operator has set up and a valid agent credential, when the agent calls the start tool with the task's name and its inputs, then Hyalos fetches the input records for those inputs and replies with the v1 task id, the hyalOS task identity, the program digest and `waiting_on`. The identity covers the guest and the fetched input records (for advisories: the contract and code files and one record per package-and-advisory pair from OSV), not the agent's list itself (`hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-4`; ADR-0152). No decision is made.
- **S-01.2** Given a name the operator has not set up, when the agent calls the start tool, then the call is refused with a reason code, no task is created and nothing is fetched.
- **S-01.3** Given arguments with an unknown key, or inputs that fail the task's input check, when the agent calls the start tool, then the call is refused with a reason code and nothing waits. An unknown key is refused before anything is fetched; a malformed list is refused by the connector's own check (`hyalos-os/connect/src/osv.rs:23-25`), which may share `os.fetch_failed` with a fetch failure. The reply echoes none of the input values (context.md §3, *Arguments are checked, never trusted*).
- **S-01.4** Given a missing or revoked agent credential, when the agent calls the start tool, then the call is refused as every tool call is today (context.md §1, *The agent's door today*). The refusal applies to the MCP tool; the thin CLI runs with no agent credential (`docs/operations/mcp.md:40`).
- **S-01.5** Given the fetch fails, for example because OSV cannot be reached, when the agent calls the start tool, then the agent gets an error with a reason code, nothing is waiting, and no authorisation is asked for.

### S-02 Follow the task while it waits on people

As a driving agent, I want to see what my task is waiting for, so that I can tell my user who must act and keep polling until it ends.

- **S-02.1** Given an agent-started task whose program the operator has not signed, when the agent reads its status, then the task is open and not ended, and the status says it waits on the operator's signature of the named program digest. The job is never `Held` waiting on the operator's `cancel` (DS1).
- **S-02.2** Given an agent-started task whose program is signed but which has no customer authorisation yet, when the agent reads its status, then the status says it waits on the customer's authorisation of the named task identity.
- **S-02.3** Given an agent-started task whose program is signed and whose authorisation has reached it, when either of those arrives last, then the run starts. Nobody runs `os run`, and nothing is fetched again, so the task identity stays the same.
- **S-02.4** Given any waiting agent-started task, when the agent calls any tool or thin-CLI command, then the program is not signed and nothing is authorised by that call, and the run starts once the program stands signed and the identifier is in place.
- **S-02.5** Given a waiting agent-started task the operator ends with `hyalos cancel <task>`, when the agent reads its status, then it reads `cancelled`, and nothing of the authorisation was spent.
- **S-02.6** Given a waiting agent-started task, when the agent stops it with `tasks/cancel` or `hyalos stop <task>`, as it may stop a fix-issue run today, then it reads `cancelled` and nothing of the authorisation was spent (settled DN6).
- **S-02.7** Given a waiting agent-started task, when the operator revokes its program before its job starts, then the task goes back to waiting on the operator's signature. It is never `Held` and does not end (GT11).
- **S-02.8** Given an agent-started task, when the operator revokes the agent credential that started it, then the task is neither stopped nor changed, since the runner never holds that credential (GT11).

### S-03 Read the outcome and where the record is

As a driving agent, I want the outcome and the record's location, so that I can give the customer what they need to verify.

- **S-03.1** Given an agent-started task whose run succeeded, when the agent calls the result tool, then the answer carries the outcome, the reason code, the hyalOS task identity, the program digest, the record's SHA-256 and the record's path `<data>/hyalos-os/runs/<job id>/record`. All of it is read from the log's state, and the record is never opened (context.md §1, *What an agent could be told afterwards*).
- **S-03.2** Given an agent-started task whose run ended failed or refused, when the agent calls the result tool, then the answer is an error carrying the outcome and the reason code. It claims no record and carries no monitor text (context.md §1, *Where a customer's authorisation is checked*).
- **S-03.3** Given an agent-started task that is still waiting or running, when the agent calls the result tool, then the answer says the task has not ended. It does not claim a result.
- **S-03.4** Given a poller that missed every state between the start and the end, when it reads status and result after the end, then it gets the terminal status and the full result (spike finding 5).
- **S-03.5** Given a fix-issue task, when the agent calls `job_status` or `job_result`, then the answer is the same as today (context.md §2.1, *kept* rows).

### S-04 The operator stays in control

As the operator, I want every decision about an agent-started task to stay mine, and to see the task in my own commands, so that letting an agent start tasks gives it nothing I have not chosen.

- **S-04.1** Given the server's tool list and the thin CLI's commands, when they are checked against `DECISIONS`, then no tool or command signs, revokes, authorises, approves, releases, or cancels for the operator or the customer; the agent's `stop` of its own task is not such a cancel (context.md §3, *Operator decisions are listed once*; context.md §2.5, `os_mcp.rs`).
- **S-04.2** Given an agent-started task, when the operator runs `hyalos os show <task>` and `hyalos tasks`, then `hyalos tasks` lists it, and once it has a hyalOS job `hyalos os show <task>` shows it with the same fields an operator-started hyalOS task has (context.md §1, *`list_tasks` already lists hyalOS tasks*; *What an agent could be told afterwards*).
- **S-04.3** Given an agent-started run, when the monitor starts, then every credential the program's contract needs reaches it by descriptor only, and the agent credential is in no environment of the run (ADR-0151; context.md §1, *Credentials leave v1's store only by descriptor*; *The server holds no engine key*).
- **S-04.4** Given an agent-started task waiting on the operator's signature, when the agent calls `list_approvals`, then the answer is the one a test pins in the slice that follows tasks (DS4).
- **S-04.5** Given the change set of every slice, when `cargo xtask lines` runs, then the trusted core is no larger than at `5523b6a` (29,521 lines), the first slice having removed in advance what the later ones add, and every part is within its budget (ADR-0154; ADR-008, ADR-009, ADR-010; context.md §1, *Line budgets*).

### S-05 The customer authorises exactly what the agent asked for

As the customer, I want to authorise the exact task and inputs the agent asked for, and to know that no other run can use my authorisation, so that the record I verify is the one I agreed to.

- **S-05.1** Given an agent-started task, when the customer is asked to authorise it, then they learn the task identity before authorising, from the start reply, relayed by the agent's user as the operator relays it today, and the input records afterwards, from their own verifier (DN3, answered 2026-12-06).
- **S-05.2** Given the customer authorised that task identity at their notary, when the agent passes the customer's identifier to Hyalos for that task (DN2, answered 2026-12-06) and the program is signed, then the run starts and the notary serves it.
- **S-05.3** Given an authorisation for a different task identity reaches the agent-started run, when the run starts, then the notary refuses it before any session is served. Nothing is spent, no record is written, and the task ends failed with a reason code (ADR-0152; context.md §1, *Where a customer's authorisation is checked*).
- **S-05.4** Given anything the agent can pass to Hyalos, when it reaches a run, then it cannot make an authorisation acceptable for a task identity the customer did not authorise.
- **S-05.5** Given an agent-started run that succeeded, when the customer runs their own `hyalos-verify` on its record and the ledger, then it verifies exactly as an operator-started record does (`docs/operations/hyalos-tasks.md`, the Customer item under step 7, `:214-217`).

### S-06 The same tools on the thin CLI

As an operator or a script, I want every new tool to be a thin-CLI command, so that I can make the same call without an MCP client (ADR-0075).

- **S-06.1** Given each new tool, when its thin-CLI command runs, then it makes the same call and prints the tool's text, or its structured content with `--json`. `COMMANDS` and the server's tool list stay equal, in order (context.md §3, *The thin CLI*; context.md §2.5, `mcp.rs`).
- **S-06.2** Given a new command, when the tool answers with an error, then the command exits 1. When the usage is bad, it exits 2.
- **S-06.3** Given the existing six tools and seven commands (the six pairs of `COMMANDS`, `core/hyalos/src/tools_cmd.rs:19-26`, and `stop`, which is `TASK_METHODS`' `tasks/cancel` at `:31` and no tool), when they are called after this work, then their names, arguments and answers are unchanged.
- **S-06.4** Given the work is done, when a reader opens `docs/operations/mcp.md` and `docs/operations/hyalos-tasks.md`, then the first lists every new tool and command, and the second no longer says `status` and `result` cannot show a hyalOS task. The rule that no driving agent gets a step that needs a passphrase, a credential or a decision is still there (`docs/operations/hyalos-tasks.md:9`, `:212`).

### S-07 An Archon workflow proves it end to end

As a workflow author, I want a committed Archon workflow, a second workflow I launch by hand to pass the customer's identifier, and their operations page, so that the end-to-end path is proven on bot1 and can be repeated.

- **S-07.1** Given the committed example workflow and a bot1 set up for hyalOS, when it runs against the advisories task, then it starts the task, follows it through the operator's signature and the customer's authorisation, reads the result, and ends with a record the customer's `hyalos-verify` accepts. The run's ids are recorded in the proof slice's progress file.
- **S-07.2** Given the example's MCP config, when it is read, then it names the credential only as `$HYALOS_AGENT_CREDENTIAL` and holds no secret (spike finding 1).
- **S-07.3** Given a bash node in the example that uses a substituted value, when Archon substitutes it, then the value is assigned unquoted, and the node fails when a status cannot be read (spike finding 2).
- **S-07.4** Given the example's wait step, when it polls, then it decides only on the terminal status, never on having seen an intermediate state, and the workflow's `report` step reads the result and reports success only when `job_result` says `succeeded` (spike finding 5).
- **S-07.5** Given the operations page for driving Hyalos from Archon, when a reader follows it, then it says to set `DO_NOT_TRACK=1` or `ARCHON_TELEMETRY_DISABLED=1`, and it gives the agent no step that needs a passphrase, a credential or a decision (spike finding 6; `docs/operations/hyalos-tasks.md:9`).
- **S-07.6** Given the example's driving nodes, when they are read, then each has only Hyalos's MCP tools and `allowed_tools: []` (spike finding 4).

## Rules and examples

### S-01 Start a hyalOS task the operator set up

Rule: a start succeeds only for a task the operator set up, with arguments that pass every check, and its reply holds ids and digests only.

| ID | Given | When | Then |
|---|---|---|---|
| S-01.1.e1 | The advisories task is set up. Valid credential. | Start with its name and four package lines. | Reply holds a v1 task id, a 64-hex task identity, the 64-hex program digest and `waiting_on`. No decision event is logged. |
| S-01.1.e2 | e1's task is still waiting, and OSV answers as before. | Start again with the same inputs. | Refused with a reason code: one task identity has at most one waiting or running agent-started task (settled at the acceptance gate, GT2). |
| S-01.1.e3 | e1's task has ended. | Start again with the same inputs. | A new v1 task id. Its task identity equals e1's only if OSV answered the same. |
| S-01.2.e1 | No task named `nosuch` is set up. | Start `nosuch`. | Refused with a reason code. No task is created and nothing is fetched. |
| S-01.3.e1 | The advisories task is set up. | Start with an extra key `program`. | Refused before any fetch. The reply does not contain the key's value. |
| S-01.3.e2 | The advisories task is set up. | Start with a package line that fails the connector's check. | Refused with a reason code. Nothing waits. The reply does not contain the line. |
| S-01.4.e1 | The agent credential was revoked. | Start the advisories task. | Refused as for any tool. No task is created. |
| S-01.5.e1 | OSV cannot be reached. | Start the advisories task. | Error with a reason code. Nothing waits, and no authorisation is asked for. |

### S-02 Follow the task while it waits on people

Rule: an agent-started task waits, open and visible, until both people have acted, and only their acts move it on.

| ID | Given | When | Then |
|---|---|---|---|
| S-02.1.e1 | Program unsigned, no authorisation. | Agent reads status. | Open, waiting on the operator's signature of the program digest. The job is not `Held`. |
| S-02.2.e1 | Program signed, no authorisation. | Agent reads status. | Open, waiting on the customer's authorisation of the task identity. |
| S-02.3.e1 | Authorisation in place, program unsigned. | Operator runs `hyalos os sign <program>`. | The run starts with no further command from the operator or the customer; after a reboot the next server start or status read picks it up (design R8). The task identity is unchanged. |
| S-02.3.e2 | Program signed, no authorisation. | The customer's authorisation reaches the task. | The run starts with no further command. |
| S-02.3.e3 | Both have acted, and another run holds the hyalOS ledger. | The runner tries to start the run. | The task waits on the ledger, then the run starts once the lock is free. It never ends `os.busy` (settled DN7). |
| S-02.4.e1 | Program unsigned. | Agent calls every tool and thin-CLI command in turn. | The program is still unsigned, and the run has not started. |
| S-02.5.e1 | Waiting on the customer. | Operator runs `hyalos cancel <task>`. | Status reads `cancelled`, with a message naming the operator. The authorisation's attempts are unspent. |
| S-02.6.e1 | Waiting on the operator's signature. | Agent runs `hyalos stop <task>`. | Status reads `cancelled`, with a message naming the agent. Nothing was fetched again and nothing spent. |
| S-02.6.e2 | A task id that names no task, or names an operator-started hyalOS task (DN8). | Agent runs `hyalos stop <task>`. | Refused as an unknown task, as `stop` answers an unknown id today. A fix-issue task keeps today's stop. |
| S-02.7.e1 | Identifier kept and program signed, no job yet. | Operator runs `hyalos os revoke <program>`. | Status reads waiting on the operator's signature. No job is `Held`, and the task is still open. |
| S-02.8.e1 | A waiting agent-started task. | Operator runs `hyalos agent revoke` on the credential that started it. | The task still waits. Once both have acted, its run starts and ends as it would have. |

### S-03 Read the outcome and where the record is

Rule: the result carries only facts from the log's state, and it exists only once the task has ended.

| ID | Given | When | Then |
|---|---|---|---|
| S-03.1.e1 | Run succeeded. | Agent calls the result tool. | Outcome `succeeded`, reason code, task identity, program, record SHA-256 equal to `sha256sum` of the record, and record path. |
| S-03.2.e1 | The notary refused the run (`NoAuthorisation`). | Agent calls the result tool. | Error with outcome `failed` and a reason code. No record path and no monitor text. |
| S-03.3.e1 | Waiting on the operator. | Agent calls the result tool. | Says the task has not ended. No result fields. |
| S-03.4.e1 | The poller read status only at the start, then after the end. | Reads status, then result. | Terminal status and the full result. |
| S-03.5.e1 | A fix-issue task that opened a PR. | Agent calls `job_result`. | The same answer as before this work, still marked untrusted. |

### S-04 The operator stays in control

Rule: nothing the agent can call makes a decision, and the operator sees and ends agent-started tasks with their own commands.

| ID | Given | When | Then |
|---|---|---|---|
| S-04.1.e1 | The tool list after this work. | Checked against `DECISIONS` and for any sign or admit tool. | No match. |
| S-04.1.e2 | An MCP call naming `os sign` as a tool. | Called. | Refused, as `os_mcp.rs` checks today. |
| S-04.2.e1 | An agent-started task that ended succeeded. | Operator runs `hyalos os show <task>`. | Status, the job's outcome and reason with `descriptor_held`, and the link, as for an operator-started run. |
| S-04.2.e2 | An agent-started task that is still waiting. | Operator runs `hyalos tasks`. | Listed as open. |
| S-04.3.e1 | An agent-started run whose contract needs a credential. | The monitor starts. | The credential arrives as an open descriptor. Neither the credential nor `HYALOS_AGENT_CREDENTIAL` is in the run's environment or arguments. |
| S-04.3.e2 | The credential file is a symlink. | The run prepares. | Refused with an `os.*_credential_unusable` reason, as for an operator-started run. |
| S-04.5.e1 | A slice after the first adds lines to `core/`. | `cargo xtask lines`. | Trusted core at or below 29,521. Exits 0. |
| S-04.5.e2 | A slice would take the trusted core above 29,521. | `cargo xtask lines` and review. | Fails ADR-0154's rule as ADR-008 applies it, and the slice does not merge until it removes the difference. |

### S-05 The customer authorises exactly what the agent asked for

Rule: a run is served only under an authorisation for its own task identity, and nothing the agent passes changes that.

| ID | Given | When | Then |
|---|---|---|---|
| S-05.1.e1 | Agent started the advisories task with four package lines. | Customer is asked to authorise. | The agent's user relays the task identity from the start reply. After the run, the customer reads the input records it covered from the record their own verifier accepted (`inputs_hex`). |
| S-05.2.e1 | Customer authorised that task identity with `--attempts 1`. | The authorisation reaches the run, and the program is signed. | The run is served and ends with a record. |
| S-05.3.e1 | An authorisation for another task identity reaches the run. | The run starts. | Refused before any session. Nothing spent, no record, task ends failed with a reason code. |
| S-05.3.e2 | An older round of an authorisation for the right task, after `--again`. | The run starts. | Refused before any session, as ADR-0152's newest-round check says. |
| S-05.4.e1 | The agent passes a well-formed identifier the customer never issued. | It reaches the run. | Refused before any session. Nothing is spent. |
| S-05.5.e1 | An agent-started run succeeded. | Customer runs `env -i PATH=/usr/bin:/bin hyalos-verify` on its record and ledger. | Verifies. |
| S-05.5.e2 | The record file was changed after the run. | Customer verifies. | Refused by the verifier. |

### S-06 The same tools on the thin CLI

Rule: each new tool has exactly one command that makes the same call, with the existing exit codes, and the old surface does not move.

| ID | Given | When | Then |
|---|---|---|---|
| S-06.1.e1 | A started agent task. | Status by its tool, and by its command with `--json`. | The same structured content. |
| S-06.1.e2 | A tool added without a command. | The `mcp.rs` tool-list test runs. | Fails. |
| S-06.2.e1 | An unknown task id. | `hyalos result`, or the new `hyalos pass-authorisation`. | Exits 1 with the tool's error. |
| S-06.2.e2 | A missing required argument. | The new start command. | Exits 2 with usage. |
| S-06.3.e1 | A fix-issue start, by `hyalos start <owner/repo> <n>`. | Run. | The same behaviour as before this work. |
| S-06.4.e1 | The docs after the last slice. | `cargo xtask docs`. | Exits 0. `mcp.md` lists the new commands, and `hyalos-tasks.md:212`'s statement is gone. |

### S-07 An Archon workflow proves it end to end

Rule: the committed example drives the task on bot1 only through Hyalos's tools, and it carries the spike's lessons in its own text.

| ID | Given | When | Then |
|---|---|---|---|
| S-07.1.e1 | bot1 set up. The operator and customer act when asked. | The workflow runs. | It ends with status `completed` and the outcome `succeeded`, and a record the customer's verifier accepts. The ids are recorded. |
| S-07.1.e2 | The operator never signs. | The workflow runs. | It reports the task still waiting on the signature, or stopped by its own limit. It never reports success. |
| S-07.2.e1 | The committed MCP config. | Searched for a credential value. | Only `$HYALOS_AGENT_CREDENTIAL` appears. |
| S-07.3.e1 | `start` outputs task `131`. | The bash node assigns it. | The variable holds `131`, not `'131'`. |
| S-07.3.e2 | The status cannot be read. | The wait node runs. | The node fails. |
| S-07.4.e1 | A short wait ends between two polls. | The wait node polls. | It reaches the terminal status and goes on. |
| S-07.5.e1 | The operations page. | Read. | It says to set `DO_NOT_TRACK=1` or `ARCHON_TELEMETRY_DISABLED=1`, and lists no agent step that needs a decision. |
| S-07.6.e1 | The workflow's driving nodes. | Read. | Each has `allowed_tools: []` and only Hyalos's MCP server. |

## Failure modes

| Failure | Trigger | Expected behaviour | What the user sees | Criterion |
|---|---|---|---|---|
| Unknown task name | The agent names a task the operator did not set up | Refused before anything is fetched | Agent: an error with a reason code | S-01.2 |
| Bad inputs | An unknown key, an empty list or a line holding a newline; or a malformed package line | The first three are refused before any fetch. A malformed package line is refused by the connector's own check. In each case nothing waits, and nothing is echoed | Agent: an error with a reason code, without the input | S-01.3 |
| Fetch fails | OSV cannot be reached | No waiting task, and no authorisation asked for | Agent: an error with a reason code | S-01.5 |
| Operator never signs | The program stays unsigned | The task waits, open, with no time limit, until the operator signs or cancels, or the agent stops it (settled DN4) | Agent: waiting on the operator's signature | S-02.1 |
| Customer never authorises | No authorisation reaches the task | The task waits, open, with no time limit, until the authorisation arrives, the operator cancels, or the agent stops it (settled DN4) | Agent: waiting on the customer's authorisation | S-02.2 |
| Operator ends a waiting task | `hyalos cancel <task>` | Task cancelled, nothing spent | Agent: `cancelled`, with a message naming the operator | S-02.5 |
| Wrong authorisation | An identifier for another task, an older round, or one never issued | Refused before any session, nothing spent, no record | Agent: failed with a reason code. Operator: the monitor's text in the run's output only | S-05.3, S-05.4 |
| Runner stops mid-wait | Server exit, crash or reboot | Resumed from the log, the wait kept | Agent: the same status after the resume | Reliability (Non-functional requirements); plan 3.1 |
| Poller misses states | A wait shorter than the poll interval | Terminal status and result still readable | Agent: the terminal status | S-03.4 |
| Agent tries to decide | A call naming a sign or authorise action | Refused | Agent: an error | S-04.1 |
| Ledger busy | Another run holds the ledger lock | The run waits for the lock, then starts (settled DN7) | Agent: waiting on the ledger | S-02.3 |
| Leftover job | A process of a killed engine's monitor that `restart` cannot kill (`os.busy: job`) | The runner releases the lock and retries at every poll, with no limit, then starts once it is gone (settled DN7; design §2.4, wait-and-run row) | Agent: waits on a leftover job | S-02.3; plan 5.3 |
| Budget overrun | A slice adds `core/` lines without removing as many | The slice does not merge | Developer: `cargo xtask lines` or review fails | S-04.5 |
| Workflow quoting | Archon quotes a substituted value | The value is assigned unquoted, and a failed read fails the node | Workflow author: a failed node, not a false success | S-07.3 |
