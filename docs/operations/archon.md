# Driving a hyalOS task from Archon

Archon is a YAML workflow engine for coding agents. This page runs the advisory-triage task ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts)) from Archon through Hyalos's MCP server ([mcp.md](mcp.md#hyalos-tasks-the-agent-starts)). To drive the same task from Hermes Agent instead, see [hermes.md](hermes.md). The example is committed at the repository root:

| File | What it is |
| --- | --- |
| `.archon/workflows/hyalos-os-task.yaml` | Three nodes: `start` starts the task, `wait` waits for it to end, and `report` reads its result |
| `.archon/workflows/hyalos-os-pass.yaml` | One bash node that hands the waiting task the customer's identifier |
| `.archon/scripts/hyalos-wait.sh` | The `wait` node's script |
| `.archon/mcp/hyalos.json` | The MCP config of the two driving nodes, `start` and `report` |

Archon runs each node in a fresh git worktree of the repository, so it finds only committed files. Run the workflows from a checkout of this repository.

## Who does what

The workflows decide nothing. No node signs, authorises, cancels or revokes: those steps stay with you and the customer, each in a terminal of their own ([hyalos-tasks.md](hyalos-tasks.md#who-does-what)).

- **You, the operator:** set the task up ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts)), issue the agent a credential with `hyalos agent issue` ([mcp.md](mcp.md#issuing-the-agent-a-credential)), and sign the program with `hyalos os sign <program>`. Revoke the credential when you are done.
- **The agent's user:** exports the credential and launches both workflows, in their own terminal. They relay the task identity to the customer and launch the pass workflow with the identifier the customer returns.
- **The customer:** authorises the task identity at their notary and verifies the record with their own `hyalos-verify`.

## Before you run them

In the terminal you launch Archon from:

```
export DO_NOT_TRACK=1                # or ARCHON_TELEMETRY_DISABLED=1: Archon sends telemetry otherwise
export HYALOS_AGENT_CREDENTIAL=...    # the credential you issued; paste it yourself, never through an agent
```

`hyalos` must be on `PATH`. If your log and keys are not in the default places, also set `HYALOS_DATA_DIR` and `HYALOS_CONFIG_DIR` (or `XDG_DATA_HOME` and `XDG_CONFIG_HOME`). The bash nodes inherit this environment, so the `hyalos` commands they run find your directories as your own terminal does.

The MCP config names the credential only as `$HYALOS_AGENT_CREDENTIAL`, which Archon fills from that environment, so the file is safe to commit. Never write a credential into it.

The `start` and `report` nodes are model nodes. Their prompts and the tools' answers go to the model provider Archon is set up with. **The model provider is an outside party.** It sees the package lines, the task id, the task identity, the program digest and the result's fields. It never sees a credential: Hyalos returns none. Each driving node has `allowed_tools: []` and only Hyalos's MCP server, so it can call only Hyalos's tools.

## Run it

1. Start the task:

   ```
   archon workflow run hyalos-os-task
   ```

   The `start` node calls `start_os_task` with the task name `advisories` and the four package lines of `hyalos-os/tasks/advisories/packages`. It replies with the v1 task id, the hyalOS task identity and the program digest. The `wait` node then polls `hyalos status` for that task.

2. Relay the task identity to the customer. They authorise it at their notary (`notary authorize --dir <notary directory> --task <identity> --attempts 1`) and give you the identifier it prints. **Decision:** sign the program in your own terminal: `hyalos os sign <program>`.

3. Once the customer returns the identifier, launch the pass workflow in your own terminal, while the first workflow's `wait` node keeps polling. Archon runs one workflow at a time in a checkout and refuses a second one there ("This worktree is in use"), so launch it from another checkout of the repository, such as one made with `git worktree add --detach <path>`:

   ```
   archon workflow run hyalos-os-pass --input task=<v1 task id> --input authorisation=<identifier>
   ```

   Its one node is a bash node with no model. It runs `hyalos pass-authorisation <task> <identifier>`, so no model provider sees the identifier. It needs no agent credential: the thin CLI runs as you and decides nothing. The identifier is not a secret, but neither workflow prints it.

4. Once the program is signed and the identifier is kept, the task runs by itself. When it ends, `wait` sees `completed` and `report` reads `job_result`. The workflow reports success only when `job_result`'s outcome is `succeeded`, with the record's SHA-256 and path for the customer to verify ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)).

Any agent credential may pass the identifier for any waiting task, as any may stop one, and so may anyone who runs the thin CLI. The first well-formed identifier kept stands. A wrong one fails the run at the notary, with nothing spent, once the program is signed. While the program is still unsigned, you may end the task with `hyalos cancel <task>`.

### Time it

The preview's measures time Hyalos's own `hyalos start-os`, not a client ([the measures](hyalos-preview.md#the-three-measures)). If you want Archon's times, note the clock (`date -u`) at the launch of `hyalos-os-task`, at the `start` node's reply with all three of the task id, the task identity and the program, and at `report`'s result. Setting up before the launch is timed apart.

### A lost start reply

If the `start` node failed, or the workflow stopped before it replied, look before you launch again: `hyalos tasks` lists the newest tasks. If one was created, follow it by its id as in [Reconnect to the same task](#reconnect-to-the-same-task). A second launch would start a second task, or be refused `os.task_waiting` while the first waits.

### When the customer authorises again

A waiting task keeps the first identifier it was given, and a second is refused (`os.authorisation_given`). If the customer authorised again (`notary authorize --again`) after you handed one over, the notary accepts only the newest round, so the run would be refused before any session. Stop the waiting task (`hyalos stop <task>`, or `hyalos cancel <task>` while the program is unsigned), wait until `hyalos status <task>` reads `cancelled`, and launch `hyalos-os-task` again. Compare the identity the new `start` reply gives, and have the customer authorise that exact identity before you hand anything over. Nothing retries by itself.

Rehearse this once before the first real handoff, with an identifier the notary never issued and the program unsigned, so that nothing runs. A signature is for the program, not for one task: first check that `hyalos status <task>` reads `waits for the operator to sign program …, and for …`, and if the program is signed already, stop the task and do not rehearse on that install. Then: launch the pass workflow with the dummy, launch it again with a second one and see it refused, then stop the task and start afresh. [hermes.md](hermes.md#rehearse-the-handoff-with-a-dummy-identifier) gives the commands.

## The wait node

`.archon/scripts/hyalos-wait.sh <task>` reads `hyalos status <task> --json` every 30 seconds, for at most 120 polls (60 minutes), by that task's id only. `WAIT_INTERVAL` and `WAIT_POLLS` change the two. It ends only on a terminal status, it reads no result, and it never starts, stops or cancels anything.

### What it shows while the task waits

The status stays `working` from the start until the job ends, so the status alone does not say what the task waits for. Each time the status or its message changes, the script writes one line to the node's stderr: the time, the task, the status, and who can act now. The messages are the fixed set of [ADR-0158](../adr/0158-the-agent-hands-a-waiting-task-the-customers-authorisation.md):

| The task's message | What the wait shows | Who acts |
| --- | --- | --- |
| waits for the operator to sign program *P*, and for the customer's authorisation of hyalOS task *I* | both steps | the operator, and the customer with the agent's user |
| waits for the operator to sign program *P* | `hyalos os sign P` | the operator, in their own terminal |
| waits for the customer's authorisation of hyalOS task *I* | the customer authorises *I* at their notary, then the agent's user runs `hyalos pass-authorisation <task> <identifier>` | the customer and the agent's user |
| waits for the hyalOS ledger, then runs | it runs by itself once the ledger is free | nobody |
| waits on a leftover job | it retries by itself | nobody |
| running job *N* | the job's id | nobody |
| its runner stopped, so it is resuming | the read resumed it, and it carries on | nobody |
| its runner stopped with an error, so it waits for the operator | `hyalos run --resume <task>` | the operator |

The script shows only these forms, with each program digest and task identity checked to be 64 hex characters and each id a number. Any other text is replaced by a fixed line telling you to read it with `hyalos status <task>`, so nothing it cannot vouch for reaches the workflow's output. A status with no message shows the status alone.

### How it ends

| Exit | When | stdout |
| --- | --- | --- |
| 0 | `completed`: the task ended. `report` reads how | `completed` |
| 3 | `cancelled`: you cancelled it, or the agent stopped it before it ran | `cancelled` |
| 4 | The status could not be read: an unknown task, an answer that is not the status JSON, or one about another task | nothing |
| 5 | 120 polls passed without an end | nothing |

A poll can miss a short state. A run that starts and ends within one interval is seen only as `completed`, which is all the workflow needs. A failed run reads `completed` too, and `report` says it failed: the workflow reports success only when `job_result`'s outcome is `succeeded`.

Any exit but 0 fails the node, and the workflow does not report success. When the wait gives up at its limit, or loses the status, the Hyalos task keeps waiting, and the script prints how to follow it again.

### Reconnect to the same task

Nothing about a task lives in the wait: it is all in Hyalos, under the v1 task id `start` answered. To follow the task again after the node failed, the workflow was interrupted or your terminal closed, run the wait with that id, and read the result once it ends:

```
bash .archon/scripts/hyalos-wait.sh <task>
hyalos result <task> --json
```

Do not start the workflow again: that would start a second task. Reading the status resumes a runner that stopped, as the table above shows. To give up on the task instead, cancel it with `hyalos cancel <task>`, or have the agent stop it with `hyalos stop <task>`. The node's timeout is set above the 60-minute loop, so the loop's limit is what ends it.

`.archon/scripts/test-wait.sh` checks all of this against a stubbed `hyalos`, and CI's lint job runs it.

The workflows assign each value Archon substitutes unquoted (`task=$start.output.task`), then quote the variable. Archon already shell-quotes a substituted value, so wrapping it in quotes again would make `'131'` of `131`.
