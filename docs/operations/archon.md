# Driving a hyalOS task from Archon

Archon is a YAML workflow engine for coding agents. This page runs the advisory-triage task ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts)) from Archon through Hyalos's MCP server ([mcp.md](mcp.md#hyalos-tasks-the-agent-starts)). The example is committed at the repository root:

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

## The wait node

`.archon/scripts/hyalos-wait.sh <task>` reads `.status` of `hyalos status <task> --json` every 30 seconds, for at most 120 polls (60 minutes). `WAIT_INTERVAL` and `WAIT_POLLS` change the two. It ends only on a terminal status, and it reads no result:

| Exit | When |
| --- | --- |
| 0 | `completed`: the task ended. `report` reads how |
| 3 | `cancelled`: you cancelled it, or the agent stopped it before it ran |
| 4 | The status could not be read, such as an unknown task |
| 5 | 120 polls passed without an end |

A poll can miss a short state. A run that starts and ends within one interval is seen only as `completed`, which is all the workflow needs. A failed run reads `completed` too, and `report` says it failed.

Any exit but 0 fails the node, and the workflow does not report success. When the wait gives up at its limit, the Hyalos task keeps waiting: cancel it with `hyalos cancel <task>`, or have the agent stop it with `hyalos stop <task>`. Its node timeout is set above the 60-minute loop, so the loop's limit is what ends it.

The workflows assign each value Archon substitutes unquoted (`task=$start.output.task`), then quote the variable. Archon already shell-quotes a substituted value, so wrapping it in quotes again would make `'131'` of `131`.
