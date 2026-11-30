# ADR-008: The hyalOS outsider rule governs who wrote the task, not who wrote its inputs

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

The parent states the rule as "what the operator created and signed runs, a task from an outsider waits" (ADR-0103). ADR-0103 itself gates v1 on who wrote an issue's text, because v1's actor is a general agent. In hyalOS, input text reaches only closed answers (capsules ADR-004) and one templated effect body, and the audit report states the hostile-input limit (Python ADR-008). Parent ADR-003 gives admission to v1's Cedar policy, built by the engine pack.

## Options

1. **Gate a run on who wrote its inputs, as ADR-0103 does.** Rejected: a public advisory has no "writer of this repository", every run would wait, and the text reaches nothing it could abuse.
2. **Add a new admission check to `live`.** Rejected: parent ADR-003 keeps one admission path, v1's policy.
3. **The rule governs the task's author; this pack enforces it through the customer's authorisation of the exact task and the operator's bindings, and the engine pack's admission enforces it in v1.** Chosen.

## Decision

A new repository ADR under `docs/adr/` states the hyalOS outsider rule: a task the operator did not write or sign waits for the operator; who wrote a task's inputs does not gate it. In this pack the rule is enforced by the customer's authorisation of the exact task identity (capsules ADR-001) and by the operator's bindings (ADR-002). ADR-0103 is not edited (prd S-08).

## Consequences

The engine pack's Cedar admission must apply the same rule to a signed contract.
