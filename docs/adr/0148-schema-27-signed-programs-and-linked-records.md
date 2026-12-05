# ADR-0148: Schema 27: the operator signs a hyalOS program, the engine links a job's record, and a hyalOS job holds its credentials by descriptor

**Status:** Accepted

## Context

v1's engine is to run hyalOS steps as its own jobs (the `hyalos-kernel-engine` plan pack). Three facts about such a step are not in the closed event set at schema version 26 (ADR-0019, ADR-0023):

- Whether the operator lets a hyalOS program run. A program is a guest, its contract and the contract's code records, named by its digest (pack ADR-002). The decision is the operator's, like every approval (ADR-0025, ADR-0070). No MCP tool may make it, and no agent may run its command (ADR-0010, ADR-0075).
- Which record a hyalOS job left: the task identity, the program, the record's SHA-256 and the outcome the monitor reported (pack ADR-004). An auditor reads this from the log without opening the record.
- How a hyalOS job holds its credentials. The monitor receives each credential as an open descriptor that the engine opened (pack ADR-003). That is neither `none` nor `broker_held`, and every hyalOS job carries the new tier (pack ADR-012).

The pack puts every schema change in one version, so the later slices add no event, field or tier.

## Decision

Schema version 27 adds two events and one credential tier. No payload of an older kind changes, so no upcast step is added. Logs written at version 26 are read as they are.

- **`program.decided { program, stands, by, reason, signed }`** is an operator decision. `hyalos os sign <program>` writes it with `stands: true` and reason `os.program_signed`. `hyalos os revoke <program>` writes it with `stands: false` and reason `os.program_revoked`. Both commands take the operator's passphrase, sign with `operator.key`, and are in `tools_cmd::DECISIONS`. Neither has an MCP tool. The kind is in `Event::decided_by`, `signed` and `with_signed`, and in `approvals.rs` `DECISIONS`, so `hyalos log verify` checks its signature. Only `Engine::decide_program` writes it. `submit` and `submit_all` refuse it raw, and the broker may not send it. The state refuses:
  - a decider other than `Human`;
  - a sign of a program that already stands, with `os.already_signed`;
  - a revoke of a program that does not stand, with `os.not_signed`.
  A decision stands until a later one reverses it.
- **`record.linked { job, task, program, record, outcome }`** is an engine event. Only `Engine::end_os_job` writes it, in the same write as the job's `job.ended` and before its task's `task.completed`. The state refuses a link for an unknown job, a job still running, a job already linked, and a job that is not a hyalOS job.
- **`CredentialTier::DescriptorHeld`** (`descriptor_held`) is the tier of every hyalOS job. `Engine::start_os_job` writes `task.created` and `job.started` in one write. The `job.started` carries substrate `hyalos`, tier `descriptor_held` and attestation `none` with reason `attestation.hyalos_record`. The record, not the substrate, is what a hyalOS job's evidence rests on.

`STATE_VERSION` goes to 20. Three fields are added to the state and its image:

- `programs` holds the latest decision for each program;
- `links` holds the links, in the order they were written;
- `os_jobs` holds the jobs started with `descriptor_held`.

An image at version 19 or older loads with all three empty (ADR-0026).

## Consequences

- The admission rule (the next slice) can ask the state whether a program stands, and `hyalos os show` can print a job's link without reading the record.
- Signing is per program digest, not per run. A fresh fetch of the same program needs no new signature, and a changed byte of guest, contract or code needs one.
- A log that holds a `program.decided` cannot be read by a build older than version 27. This is true of every schema bump.
- `tools_cmd::DECISIONS` gains `os sign` and `os revoke`. CLAUDE.md lists them with the other decisions an agent must not run.
- A v1 job can never carry a link, because the state accepts one only for a job in `os_jobs`.
