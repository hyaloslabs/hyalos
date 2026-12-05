# ADR-004: How a hyalOS step ends, and the one event that links its record

**Status:** accepted (developer, 2026-12-04); amended by ADR-010, `held` means only an unsigned program, and an interrupt fails the step; amended by ADR-013, a record the engine cannot read is not linked

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

Parent ADR-003 says the log stores the record's hash and verdict, never its task data, and a verifier never needs the log. `live` ends `ok` or `refused:<reason>`, prints free text, and exits 0 or 1 (context.md §2.1); the audit's verdict comes later, from the customer, against the public log (context.md §2.3). The public result link's `transcript` is a salted hash. The monitor prints no hash of its record. An effect or a timestamp can fail after the record is committed.

## Options

1. **Record the audit's verdict.** Rejected: the audit is the customer's, needs the public log, and runs later; the engine would have to run it or wait.
2. **Parse the monitor's `refused:` text into reason codes.** Rejected: free text from a process that saw task data would steer the log, and it costs a table that drifts.
3. **Distinct monitor exit codes.** Rejected for now: hyalOS lines, and no consumer needs the distinction yet.
4. **One link event holding the job, task identity, program digest, the record file's SHA-256 and the outcome; outcome `ok` on exit 0, otherwise one generic code (another for a signal); written whenever a record file exists after the monitor exits.** Chosen.

## Decision

After the monitor exits, if a record file exists at the step's record path, the engine writes one new event naming the job, the task identity, the program digest, the SHA-256 of the record file and the outcome. The outcome is `ok` on exit 0, a generic failure code on any other exit, and a signal code when killed. With no record file, no link event is written. The step then ends with one `job.ended`: `succeeded` on exit 0, `held` for an unsigned program or an operator hold, `deadline_exceeded` at the run's `--minutes` on the engine's monotonic clock, otherwise `failed` with a reason code. Nothing the monitor prints is copied into the log.

## Consequences

- One new event: `SCHEMA_VERSION` 26 to 27, its payload pinned, the all-kinds test and the pinned state image updated, written only by its `Engine` method.
- The engine reads the record file once to hash it, and holds none of its bytes afterwards.
- An operator who needs the reason for a refusal reads the monitor's own output or the record, not the log.
