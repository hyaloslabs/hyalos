# ADR-0158: The agent hands a waiting task the customer's authorisation

**Status:** Proposed

## Context

A hyalOS run needs the customer's authorisation: the notary serves a run only for a task identity the customer authorised, and the customer is given a 64-character identifier for it ([ADR-0152](0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md)). When the operator runs a task, they pass the identifier to `hyalos os run --authorisation`. An agent-started task ([ADR-0156](0156-an-agent-starts-a-hyalos-task-that-waits.md)) has no operator at that step. Its start reply gives the task identity, and the agent's user relays it to the customer, who authorises it and gives the identifier back to the agent's user. Something has to carry the identifier from the agent to the waiting task without becoming a decision: the customer made the authorisation, and the notary enforces it. The `hyalos-kernel-agent` pack decides this in its ADR-001 and ADR-002.

## Decision

- **The tool and the command.** `pass_authorisation` takes exactly `task`, an agent-started task's id, and `authorisation`, the identifier. `hyalos pass-authorisation <task> <identifier>` makes the same call ([ADR-0075](0075-the-thin-cli-for-the-agents-tools.md)).
- **The checks, in order.** The first that fails answers:
  1. the task is an agent-started hyalOS task (`there is no such task`);
  2. the identifier is 64 ASCII letters and digits, the check `os run` makes (`os.authorisation_malformed`);
  3. the task is still open (`os.task_not_waiting`);
  4. no well-formed identifier is kept yet, even an identical one (`os.authorisation_given`).
- **Keeping it.** The identifier is kept once in `<data>/runs/task-<id>.authorisation`, mode 600, as the 64 characters and a newline. It is written to `task-<id>.authorisation.tmp`, synced, hard-linked to the final name (which fails if that name exists), and the tmp is unlinked, so the final name never holds a partial file.
  - A final file not in that form is treated as absent and replaced the same way.
  - A failure to write, sync or link is `os.authorisation_unwritable`.
  - The tool writes no event, contacts no notary and starts no run.
  - Its reply holds the task and what it still waits on (`signature`, or nothing), never the identifier.
- **Reading a waiting task.** `job_status`, `hyalos status` and `tasks/get` read an agent-started task from the log, its start document, the authorisation file and the busy file alone. The status is `working`, with a fixed message:
  - what it waits on: the operator's signature of the named program, the customer's authorisation of the named identity, or both;
  - `waits for the hyalOS ledger, then runs`;
  - `waits on a leftover job`;
  - or the fix-issue notes for a stopped runner, which a status read resumes.

  A task the operator cancelled reads `cancelled`, `cancelled (operator, <reason>)`. One the agent stopped while no job ran reads `cancelled`, `cancelled (agent)`. `job_result` answers that a waiting task is still working, and that a cancelled one was cancelled. `list_approvals` has no entry for a waiting task, which has no hold.

## Consequences

- An agent can make a customer's authorisation reach the task it was given for, and no other: a wrong or stale identifier fails the run at the notary with nothing spent (ADR-0152). Any agent credential may pass the identifier for any waiting task, as any may stop one.
- The first well-formed identifier kept stands. A customer who authorises again must have the task stopped and started anew.
- The identifier is not a secret and is kept in a file, not in the log: a run's record and the notary prove what was authorised.
- No event, wire message or manifest changes.
