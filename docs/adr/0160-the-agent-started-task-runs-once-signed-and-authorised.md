# ADR-0160: The agent-started task runs once the program is signed and its authorisation is kept

**Status:** Accepted

## Context

An agent-started hyalOS task waits, open and with no job, until the agent stops it or the operator cancels it ([ADR-0156](0156-an-agent-starts-a-hyalos-task-that-waits.md), [ADR-0157](0157-the-operator-cancels-a-waiting-agent-started-task.md)). It waits on two things nobody else can give: the operator's signature of its program ([ADR-0148](0148-schema-27-signed-programs-and-linked-records.md)) and the customer's identifier, which the agent hands it ([ADR-0158](0158-the-agent-hands-a-waiting-task-the-customers-authorisation.md)). Once both are in place the task should run with no further command, as one job, and the agent should read its result as it reads a fix-issue task's. The operator's `hyalos os run` already runs a program, ending an unsigned one's job `Held` for the operator; an agent's task has no operator to resolve a hold. The `hyalos-kernel-agent` pack decides this in its design (§2.4, §2.5) and its ADR-003.

## Decision

- **When it runs.** The task's runner polls the log and the task's files. Once the program stands and a well-formed identifier is kept, it waits for the hyalOS ledger lock, with no limit and never answering `os.busy`, and tries the run under it.
- **The order under the lock.** The operator's run is split so that both paths share its steps:
  1. `restart`, which ends a job a killed runner left `failed engine.restarted`. A leftover process it cannot kill makes the runner write `task-<id>.busy`, release the lock and try again at the next poll, with no limit;
  2. `prepare`, on the waiting directory's guest and inputs, then the check that the facts it re-reads still make `task.created`'s request (`os.inputs_changed` if not);
  3. a first admission, `admit_program`, which is new;
  4. `Engine::start_os_job_on`, a new method that records `job.started` on the existing open task, then the staged copy's rename and the `job` marker, as the operator's run does;
  5. the second admission, against the log as it now stands, then the credentials by descriptor ([ADR-0151](0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md)), the monitor with a fixed 30-minute deadline, and `end_os_job` with its link.
- **Each admission, by stage.** One pure function maps the stage and the answer:
  - `Admitted` goes on;
  - `Unsigned` before the job discards the staged copy, releases the lock and leaves the task waiting on the signature;
  - `Unsigned` after the job ends it `failed os.program_unsigned`;
  - `Forbidden` before the job ends the task with no job and its reason; after the job, it ends the job `failed` with its reason.

  An agent-started job never ends `Held`, and a task never has a second job.
- **A refusal before the job.** A `prepare` refusal, `os.inputs_changed` or a first-admission `Forbidden` writes `task-<id>.refused` holding the reason code alone, then `task.completed` with no job, as an agent stop does.
- **Reading it.** `job_status` and `hyalos status` read `running job <job>` while the job runs. They read `completed`, `ended <outcome> (<reason>)` once it has ended, and the same with `failed` for a refusal before the job. `job_result` and `hyalos result` answer a succeeded run with `task`, `outcome`, `reason`, `hyalos_task`, `program`, `record_sha256` and `record`, the path of the run's record, not marked untrusted. Any other end is a tool error carrying the outcome and reason, never the monitor's text. `hyalos os show` shows the task as it shows an operator-started one.

## Consequences

- An agent's task runs without the operator acting again, and only within what the operator signed and the policy permits. A revoke before the job puts the task back to waiting; one after the job started fails it.
- The operator's `hyalos os run` keeps its arguments, output and `Held` end.
- The first admission adds a policy evaluation per try. It writes nothing, so a task waiting on the signature costs no events.
- No event, wire message, tool schema or manifest changes. `job_result`'s description names `start_os_task`.
