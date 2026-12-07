# ADR-0156: An agent starts a hyalOS task that waits

**Status:** Accepted

## Context

Before this, only the operator ran a hyalOS program: `hyalos os fetch`, then `hyalos os run` with the customer's authorisation identifier ([ADR-0148](0148-schema-27-signed-programs-and-linked-records.md), [ADR-0150](0150-hyalos-is-set-up-in-v1s-config-directory.md)). The `hyalos-kernel-agent` plan pack lets a driving agent start one, through the MCP server or its thin CLI ([ADR-0075](0075-the-thin-cli-for-the-agents-tools.md)), without deciding anything the operator or the customer decides: the operator still signs the program, and the customer still authorises the task. The agent cannot know beforehand which program a task becomes, nor its identity, since both come from the files fetched for it, so a start has to fetch first and then wait. The pack's decisions are its ADR-003 (the task waits before its run), ADR-005 (the operator sets up a task with an unsigned file) and ADR-006 (one waiting task per identity).

## Decision

- **The setup.** The operator writes `<config>/hyalos-os/tasks/<name>`, naming the guest and the files the connector embeds. It is not signed. `core/` checks that the directory exists (`os.task_unknown`) and passes `install_safe` (`os.task_unusable`) before anything starts; the install's `hyalos-task-start` helper checks the file itself.
- **The tool and the command.** `start_os_task` takes exactly `task`, a setup name, and `inputs`, one or more lines with no newline; anything else is `os.arguments_refused`, never echoed. `hyalos start-os <name> <input-line>...` makes the same call. It answers the v1 task id, the hyalOS task identity, the program and what the task waits on (`signature` unless the program stands, and `authorisation`). It decides nothing and logs no decision.
- **The start.** The server writes a start document of the hyalOS kind (`"os_start": 1`) and starts `hyalos run --mcp-start <nonce>`, waiting up to 390 seconds (`FETCH_LIMIT` and `START_WAIT`). The runner writes the input lines to the waiting directory and runs `hyalos-task-start <setup-dir> <name> <packages> <waiting-dir>` through `os_launch::helper` with a 330-second wait. The helper answers the identity and the program, or one of its reason codes; anything else is `os.helper_failed`. The runner rewrites the document with them.
- **The start lock.** Under `<data>/runs/os-start.lock`, retried for 30 seconds before `os.busy: lock`, the runner catches up, finishes any rename a dead runner left undone, removes start entries older than 390 seconds that name no task and whose lock no runner holds, refuses a duplicate of a waiting identity as `os.task_waiting: task <id>`, writes `task.created` with `os_request(identity, program)` as its request, and renames its start files to `task-<id>.…`, the lock first and the document last. Only then does it release the lock and print `task <id>`. A refusal before `task.created` removes its start files and writes nothing.
- **Agent-started.** A task is agent-started only if its `task-<id>.json` is a start document of the hyalOS kind whose request equals its `task.created` request.
- **The wait.** The runner holds `task-<id>.lock` and, every 500 ms, catches up with the log and reads the cancel file. The agent's `tasks/cancel` or `hyalos stop` writes that file, and the runner ends the task with `task.completed` and no job. The operator's `hyalos cancel` ends it with `task.cancelled` ([ADR-0157](0157-the-operator-cancels-a-waiting-agent-started-task.md)). The server resumes a stopped runner as it resumes a fix-issue run, with `hyalos run --resume <id>`. The wait has no time limit. Running the task once it may run is a later slice's.

## Consequences

- An agent can start a hyalOS task and hold its place without being able to sign, authorise or cancel anything for anyone else; `start_os_task` and `start-os` are not decisions, and no tool name contains a decision's word.
- Every agent-started task fetches before it is recorded, so a start can take minutes, and a client that gives up still leaves the runner to finish; a retry is refused `os.task_waiting` naming the task.
- A runner that dies between `task.created` and its last rename leaves a task the operator cannot cancel until the next start or server start finishes the rename. That fails closed.
- No event, wire message or manifest changes. The trusted core grows by about 300 lines.
