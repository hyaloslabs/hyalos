# ADR-0147: The hyalOS outsider rule governs the task's author, not who wrote its inputs

**Status:** Accepted

## Context

The hyalOS plan states one rule on what may run: what the operator created and signed runs, and a
task from an outsider waits (`docs/plans/hyalos-kernel/README.md`, citing
[ADR-0103](0103-policy-releases-an-issue-written-only-by-the-repository-s-writers.md)). It does not
say whether an outsider is whoever wrote the task or whoever wrote the text the task reads.

ADR-0103 gates the second. In v1 an issue's text steers a general agent, so policy may release an
issue only when everyone who wrote it can write to the repository, and a person releases any other.

A hyalOS task is not a general agent. It is a fixed guest, contract, SDK and script:

- A question's answer is a value of a closed type the contract lists, never free text (ADR-004 of
  `docs/plans/hyalos-kernel-capsules`, `decisions/ADR-004-answers-are-closed-types.md`).
- The contract grants each effect kind. The monitor checks the grant and refuses any other kind,
  whatever the SDK or the script does, and a run performs at most one effect
  (`docs/plans/hyalos-kernel-python/decisions/ADR-008-findings-adopt-micropython-monty-is-not-ready.md`).
- Hostile input can still do something inside those grants. It may choose the labels asked, the
  effect's body or the result, and every version 5 audit report says so (`RUNTIME_LIMIT` in
  `hyalos-os/audit/src/report.rs`).

Nearly all the input worth reading comes from outside. A public security advisory, for example, has
no writer who can push to the operator's repository.

## Decision

**The hyalOS outsider rule governs who wrote the task, not who wrote its inputs.** A task that the
operator did not write or sign waits for the operator. The task is its guest, contract, SDK and
script. Who wrote the data records a task reads does not gate the run.

**ADR-0103's gate does not carry over.** It stays the rule for v1's issues, unedited. It exists
because an issue's text reaches a general agent. In hyalOS, input text reaches only closed answers
and one templated effect body, sent to a destination the input cannot name. Gating on the inputs'
writers would hold every run over public data and protect nothing the contract does not already
limit.

**What `docs/plans/hyalos-kernel-connectors` enforces of the rule.** It adds no admission check to
`live`, since admission is v1's (ADR-003 of `docs/plans/hyalos-kernel`). Two things hold the rule:

- **The customer's authorisation.** It names one exact task identity, with the contract, SDK, script
  and data, for each run (ADR-001 of `docs/plans/hyalos-kernel-capsules`,
  `decisions/ADR-001-one-authorisation-per-run.md`). A changed task is another identity, and an
  attested record of it does not verify under the old authorisation.
- **The operator's bindings.** A live run that grants an effect kind is refused unless the operator
  has bound that kind to a destination and a credential (ADR-002 of the pack, built by its later
  slices). A task cannot name either.

## Consequences

- A task may read public text, and no run waits because a stranger wrote that text.
- Whoever signs a task accepts what hostile input can do within its grants. A task's author keeps
  those grants small, and the report states the limit to the auditor.
- The record does not show where its inputs came from, and the report states that too
  (`SOURCE_LIMIT` in `hyalos-os/audit/src/report.rs`).
- Until v1 admits hyalOS tasks, nothing in hyalOS itself checks a task's author. The operator starts
  a `live` run by hand, so a task waits for the operator because only the operator runs it.
- The engine pack's Cedar admission must apply this rule to a signed contract.
