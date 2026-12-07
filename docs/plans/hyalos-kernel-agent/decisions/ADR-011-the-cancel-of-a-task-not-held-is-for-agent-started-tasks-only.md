# ADR-011: The cancel of a task that is not held reaches agent-started tasks only

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** author (cold-read), under the developer's standing delegation of planning answers; accepted for the developer in cold-read round 7

## Context

This amends ADR-007. ADR-007 makes a human's `task.cancelled` legal for an open task with no job, so
the operator can end a waiting agent-started task. The engine cannot tell an agent-started task from
a fix-issue task. As ADR-007 reads, the operator's cancel would also reach a fix-issue task that is
open with no job, such as one whose hold was just released, while its runner is about to write
`job.started`. That runner watches only its own `task-<id>.cancel` file
(`core/hyalos/src/run_cmd/drive.rs:142-144`), not the log, and the pack's non-goal keeps the
fix-issue path unchanged (prd.md, Non-goals). The panel's Trust reviewer found this in cold-read
round 7's panel pass (PT2), and its re-check found the race between the command's check and the
write (PT5).

## Options

1. **Keep ADR-007's rule for every task.** Rejected: an operator's cancel can end a live fix-issue
   run between its hold and its first job, with no defined end for its runner, against the non-goal.
2. **Check only in `hyalos cancel`.** Rejected: the check runs before the write, so a fix-issue
   task released between the check and the append is still cancelled.
3. **The engine's rule is held, or open with no job at all, and `Engine::cancel_task` takes whether
   the task is agent-started, checked against the caught-up state inside each write attempt.**
   Chosen.

## Decision

- On replay, `task.cancelled` by a human is legal for a held task or for an open task that has had
  no job at all (not merely no running job). Its payload does not change.
- `Engine::cancel_task` takes an `agent_started` argument. Inside each write attempt, against the
  state it has caught up to, it accepts a held task, or an open task with no job only when
  `agent_started` is true.
- `hyalos cancel` passes `agent_started` as true only when the task's `task-<id>.json` is a start
  document of the hyalOS kind whose `os_request(hyalos_task, program)` equals the task's
  `task.created` request. A planted document with another request does not match.
- So the fix-issue path is unchanged: a fix-issue task is cancelled only while held, as today.

## Consequences

- design.md DR1 and §2.4, and plan.md Slice 3 (3.3, 3.4, Contracts, tests), carry this rule.
- Repository ADR 0157, written in Slice 3, records both the engine rule and the command's condition.
- The command check and the argument add about 5 lines to `core/`, taken from Slice 1's margin.
