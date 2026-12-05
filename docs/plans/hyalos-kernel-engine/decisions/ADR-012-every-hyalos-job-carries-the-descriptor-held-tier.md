# ADR-012: Every hyalOS job carries the `descriptor_held` tier

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** Facilitator (cold-read panel, finding PE3); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the cold-read panel

## Context

ADR-003 says "A step whose credential left the broker records a new `CredentialTier`". The state keeps no tier per job (`core/engine/src/state.rs:64-73`), so design C17 adds `os_jobs`, the jobs started with the new tier, and C13 refuses a link for any job outside it. A hyalOS step whose contract needs no credential (`may_touch` empty, `questions` 0) would then carry `BrokerHeld` and could not be linked.

## Options

1. **Only steps that hand over a credential carry the tier.** Rejected: a credential-free hyalOS job could not be told from a v1 job, and its record could not be linked.
2. **A second marker for hyalOS jobs beside the tier.** Rejected: more state and more lines for the same fact.
3. **Every hyalOS job's `job.started` carries `descriptor_held`, whether or not a credential is handed over.** Chosen.

## Decision

Every job `hyalos os run` starts writes `job.started` with tier `descriptor_held`. The tier means "a hyalOS step: any credential it used left v1's store by descriptor, outside the broker", and is weaker than `BrokerHeld` either way. `drive`'s jobs keep `BrokerHeld`.

## Consequences

- ADR-003's Status line gains "amended by ADR-012, every hyalOS job carries the new tier".
- prd S-04.4 and its example S-04.4.e1 apply to every hyalOS step.
- `os_jobs` (C17) is exactly the set of jobs started by `hyalos os run`.
