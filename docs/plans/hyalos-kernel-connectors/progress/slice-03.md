# Slice 3 — The hyalOS outsider rule is a repository ADR

| | |
|---|---|
| **Status** | done |
| **Issue** | #562 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-30 |

## Preflight

Checked on the branch's base, `63937b2`.

| Citation | Holds |
|---|---|
| The last index row is ADR-0146 at `docs/adr/README.md:162` | holds |
| `docs/adr/0000-template.md` exists | holds |
| 0147 is free | holds |
| Python ADR-008 `:40-42`, the monitor is the boundary | holds (the passage is at `:40-48`) |
| Capsules ADR-001, capsules ADR-004, parent ADR-003, this pack's ADR-002 and ADR-008 | hold |
| `docs/plans/hyalos-kernel/README.md:54`, the parent's statement | holds |

## Acceptance

Each is a structural check or a recorded read of the ADR, as the slice's Verify gives them.

| ID | How it was shown |
|---|---|
| S-08.1 | `docs/adr/0147-the-hyalos-outsider-rule.md`, Decision: "The hyalOS outsider rule governs who wrote the task, not who wrote its inputs", and "What `docs/plans/hyalos-kernel-connectors` enforces of the rule", which names the customer's authorisation of the exact task identity and the operator's bindings |
| S-08.1.e1 | The index row's title is the H1's text, which states the rule |
| S-08.2 | Decision: "ADR-0103's gate does not carry over", because input text reaches only closed answers and one templated effect body |
| S-08.3, S-08.3.e1 | `git diff --stat` of `docs/adr/0103-*` against the merge base is empty |

The slice's Verify block was run on the PR's last commit: every command gave its expected output.

## Deviations

None.

## Decisions

- The developer accepted ADR-0147 on 2026-11-30, before the last commit set it to Accepted.
- The ADR says that until v1 admits hyalOS tasks, nothing in hyalOS checks a task's author, and that the bindings are built by this pack's later slices, so it claims no more than the tree holds.

## Discoveries

- The engine pack's admission must apply the rule to a signed contract; the ADR's Consequences say so.
