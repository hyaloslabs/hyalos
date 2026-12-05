# ADR-007: The pack adds at most 1,000 counted trusted-core lines net

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

The trusted core is at 28,594 of 30,000 counted lines at `f11959f`, and parent ADR-003 says the adapter must stay small or pay for itself. Raising the budget needs an ADR against ADR-0017.

## Options

1. **Only the 30,000 total.** Rejected: one pack could leave no room for any other trusted-core work.
2. **A named removal first.** Rejected: no removable code is known yet, and ADR-001 keeps the reader step, the likeliest candidate.
3. **A cap of 1,000 net added lines, with removals counting against it.** Chosen.

## Decision

Every slice merged together leaves `cargo xtask lines` printing `trusted core:` at or below 29,594, with every part budget held. `plan.md` estimates each slice's counted lines; a slice whose estimate would take the pack past the cap names code to remove from `core/`, or the pack stops for the developer.

## Consequences

- At least 406 lines stay free for other work.
- Design favours putting logic in hyalOS's own workspace, whose budget is separate, over the engine.
