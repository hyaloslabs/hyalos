# ADR-0157: The operator cancels a waiting agent-started task

**Status:** Accepted

## Context

[ADR-0029](0029-cancelling-a-held-task-and-recording-a-refusal.md) lets the operator cancel a held task, and only a held one: `task.cancelled` for a task that is not held breaks the state's rules on replay. An agent-started hyalOS task ([ADR-0156](0156-an-agent-starts-a-hyalos-task-that-waits.md)) waits open, with no job, for the operator's signature and the customer's authorisation. It is never held, so the operator could not end it with `hyalos cancel`; only the agent could stop it. The `hyalos-kernel-agent` pack's ADR-007 and ADR-011 decide that the operator can, and that a fix-issue task keeps today's rule.

## Decision

- On replay, a human's `task.cancelled` is legal for a held task, or for an open task that has had no job at all. A task with a running or ended job is still refused. The payload does not change, so neither does `SCHEMA_VERSION`.
- `Engine::cancel_task` takes `agent_started` as its last argument. Inside each write attempt, against the state it has caught up to, it accepts a held task, or an open task with no job only when `agent_started` is true; otherwise it refuses `TaskNotHeld` and writes nothing.
- `hyalos cancel` passes `agent_started` as true only when the task is agent-started as ADR-0156 defines it: its `task-<id>.json` is a start document of the hyalOS kind whose request equals the task's `task.created` request. A planted document with another request does not match.

## Consequences

- The operator can end a waiting agent-started task with the same signed command they cancel a held task with.
- A fix-issue task is cancelled only while held, as before: its command passes `agent_started` as false, and a released fix-issue task waiting for its job is refused.
- The replay rule is wider than the command: a log in which a human cancelled any open task with no job replays. Only `Engine::cancel_task` writes `task.cancelled`, and it checks the command's condition, so that is the only way such an event enters the log.
- This amends ADR-0029's rule that only a held task can be cancelled.
