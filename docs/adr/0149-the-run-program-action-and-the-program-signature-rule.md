# ADR-0149: Cedar admits a hyalOS program only when the operator's decision on it stands

**Status:** Proposed

## Context

[ADR-0147](0147-the-hyalos-outsider-rule.md) says a task the operator did not write or sign waits for the operator, and that who wrote a task's inputs does not gate it. It leaves the engine to apply that rule to a signed contract. [ADR-0148](0148-schema-27-signed-programs-and-linked-records.md) adds the operator's signed decision on a hyalOS program, `program.decided`, and the state's `programs`, which says whether a program's decision stands. A program is the guest, the contract and the contract's `code` records, and never the data records (pack ADR-002, `docs/plans/hyalos-kernel-engine`).

What may run is decided by Cedar ([ADR-0008](0008-cedar-for-policy.md)). The operator's policy sits on top of a shipped baseline it cannot remove, and CI proves the baseline's properties under the most permissive operator policy ([ADR-0033](0033-the-shipped-policy-schema-baseline-and-proofs.md)). An operator policy of `permit (principal, action, resource);` must still not run a program the operator never signed. Whether a program's contract may touch an effect kind is the operator's policy to say.

## Decision

**The action.** The schema gains `run_program`, in the routine tier, with the shared `Job`, `Target` and `Facts`. No fact is added, so no other request changes. `Action::RunProgram` joins `Action::ALL` (14 actions) and `Action::DECISIONS` (2). It is a decision about a task, not a capability a job holds, so the capability vocabulary leaves it out, no manifest can name it, and `permissions_for` refuses it as it refuses `release_issue`. The comment on the `approved` fact says that for `run_program` it means the operator's decision on the program stands.

**The baseline rule.** The baseline gains:

```cedar
@id("baseline.program_needs_signature")
forbid (principal, action == Action::"run_program", resource)
unless { context.approved };
```

`crates/policy-proof` proves the property that goes with it: under the baseline with every operator permit, no `run_program` request is allowed unless `approved` holds, for every action the schema has.

**Admission.** `Engine::admit_program(program, may_touch) -> Admission` answers `Admitted`, `Unsigned` or `Forbidden(reason)` and writes nothing. It loads the policy in force, then reads from the state whether the operator's decision on `program` stands. It asks `run_program` once for the target named `program` and once for each kind in `may_touch` as `effect.<kind>`. Each request is for a tainted job with an empty repo and a zero budget, with `approved` set to whether the decision stands and every other fact false. An empty `may_touch` asks about no kind.

- A program whose decision does not stand is `Unsigned`, whatever the policy says. The run holds it for the operator.
- A standing program is `Admitted` only when every request is allowed.
- A denial is `Forbidden(os.policy_forbids)`.
- A policy that does not load, or a request that cannot be answered, is `Forbidden(os.policy_unavailable)`.

An operator's permit names `run_program` and may test `resource.name`. A permit of `Action::"routine"` covers it too. Who wrote the task's data records is not a fact and is never asked.

## Consequences

- An operator policy can admit a signed program and its effect kinds, but can never admit an unsigned one. The proof in CI checks this.
- An existing operator policy has no permit for `run_program`. Until the operator approves one that does, a signed program is `Forbidden(os.policy_forbids)`. The operations page the setup slice adds shows the permit.
- `Action::DECISIONS` holds two actions, and the vocabulary test asks every other action as a capability.
- The manifest is unchanged. Its pinned bytes in `core/types/tests/manifest.rs` do not move, and it has no task field.
- `admit_program` trusts the facts it is given, the program digest and the kinds. Where they come from is the run's business (pack ADR-008).
