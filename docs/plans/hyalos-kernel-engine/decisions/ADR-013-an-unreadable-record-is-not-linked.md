# ADR-013: A record the engine cannot read is not linked

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** author (cold-read, finding PT4); accepted by the Facilitator for the developer, who delegated planning checkpoints, in cold-read round 1

## Context

ADR-004 says that "if a record file exists at the step's record path, the engine writes one new event" linking it. The monitor that writes the record has seen task data (design R3), so the file at that path may be a symbolic link, a FIFO, unreadable, or very large, and the engine would then hash something other than a record, or never finish hashing.

## Options

1. **Link whatever the path holds.** Rejected: a FIFO blocks the engine, and a symbolic link makes the engine hash a file the run did not write.
2. **Treat it as no record, under the monitor's exit code.** Rejected: a run that wrote something it should not have would look like a run that wrote nothing.
3. **Open the record `O_NOFOLLOW`, and require a regular file of at most 64 MiB that reads to the end; otherwise end the job `failed os.record_unreadable` with no link.** Chosen.

## Decision

The engine links a record only when the file at the record path, opened `O_NOFOLLOW`, is a regular file of at most 64 MiB that it reads to the end. Otherwise the job ends `failed os.record_unreadable`, and no `record.linked` is written.

## Consequences

- ADR-004's Status line gains "amended by ADR-013, a record the engine cannot read is not linked".
- design C13 and C18 carry the rule and the code, and the prd's failure modes gain its row.
