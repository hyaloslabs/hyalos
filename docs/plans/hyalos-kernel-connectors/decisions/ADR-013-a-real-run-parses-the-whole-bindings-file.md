# ADR-013: A real run parses the whole bindings file and uses only the granted kind's binding

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (cold-read); accepted by the Facilitator for the developer, who delegated planning checkpoints, in cold-read round 4

## Context

This ADR amends ADR-011. ADR-011's Decision says "only that kind's binding is read and only its credential file is opened". Design §2.2 and prd S-02.5 parse the whole bindings file, so a malformed line or a duplicate kind makes the file unusable whatever the grant. Cold-read rounds 3 and 4 found the two readings disagree on whether an unrelated malformed line refuses the run.

## Options

1. **Read only the granted kind's line.** Rejected: a malformed file could go unnoticed until a run grants the broken kind, and a duplicate kind could hide which binding is meant.
2. **Parse the whole file; use only the granted kind's binding; open only its credential.** Chosen: the operator learns of a broken file on the first real run, and no other kind's credential is touched.

## Decision

A real run whose contract grants a kind parses the whole bindings file. Any malformed line, duplicate kind or bad destination makes the file unusable, and the run is refused before the guest loads (design §2.2). Only the granted kind's binding is used, and only its credential file is opened (S-02.5.e1).

## Consequences

ADR-011's "read" means "used". A stub run, and a real run granting no kind, read no bindings file.
