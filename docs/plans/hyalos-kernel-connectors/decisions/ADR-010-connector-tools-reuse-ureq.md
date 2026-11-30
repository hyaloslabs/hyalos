# ADR-010: Connector tools reach HTTPS through `ureq`

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

The tools post to GitHub and Discord and fetch from OSV. `ureq` 2 is already a dependency of the monitor and the audit with a covered review-scope row (context §2). hyalOS has 1,552 lines left (context §1).

## Options

1. **Shell out to `curl`.** Rejected: it adds an outside program to the trusted path, and the credential would still have to reach it without argv or environment.
2. **A new HTTPS client crate.** Rejected: a new dependency, review-scope row and audit for no gain.
3. **`ureq` 2, already covered.** Chosen.

## Decision

The connector tools use `ureq` 2 with redirects turned off. No new HTTPS dependency is added (prd Non-functional requirements).

## Consequences

Line cost is the tools' own code; the design estimates it against the budget.
