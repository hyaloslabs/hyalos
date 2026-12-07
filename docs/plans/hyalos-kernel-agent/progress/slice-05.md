# Slice 5 — Run the task once both are in place, and read its result

| | |
|---|---|
| **Status** | blocked |
| **Issue** | #630 |
| **PR** | none (no PR is opened) |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-07 |

## Blocked on

**Question for the developer:** the trusted core has 13 lines left under this pack's cap, and this slice needs about 140 by the ledger's estimate (more, going by Slices 3 and 4). How should it be paid for? Either a further removal sweep of `core/`, outside this slice's Files list, of roughly 130 to 250 lines, or a repository ADR that changes ADR-0155's cap of 29,521 (ADR-0154 keeps the trusted core within 30,000).

**Stop condition:** "Stop if `cargo xtask lines` shows the trusted core above 29,521 (**Shared contract**, *The line ledger*; design.md §8 P1; ADR-009 Consequences: find a removal of its own, or stop)."

## Preflight

On `main` at `9deb4c1`, with Slices 1 to 4 merged, the trusted core is **29,508** (the lines check as `cargo xtask lines` counts it; CI's `lint` job on PR #637 reported 29,508 / 30,000). `part core/hyalos/src/mcp` is 931.

| Slice | Estimated | Actual | Trusted core after |
|---|---|---|---|
| 1 | at least 430 removed | 444 removed | 29,077 |
| 3 | about 140 added | 303 added | 29,380 |
| 4 | about 101 added | 128 added | 29,508 |
| 5 | about 140 added | — | about 29,648 or more (over the cap) |

Slice 1 met its target, but Slices 3 and 4 used 190 lines more than their estimates, so the margin is gone. ADR-009's Consequences say a slice that exceeds its estimate must find its own removal or stop. A removal of 130 lines or more would mean editing trusted-core code that this slice's Files list does not name. That is a design choice for the developer, not a deviation, so the slice stops here, before any code.

## Acceptance

None shown: no code was written.

## Deviations

None.

## Decisions

None.

## Discoveries

- Slice 3 cost more than estimated because of the start document's recovery (`tidy_starts`, the stale-start sweep, `write_private`) and the start lock and catch-up in `os_agent.rs`. Slice 4 cost more because of the ordered refusals and the tmp-and-link keep.
- `hyalos-os/Cargo.lock` pins `serde_json` 1.0.149, which RUSTSEC-2026-0649 and RUSTSEC-2026-0650 (published 2026-12-07) affect. The workspace lock was updated in #638. hyalOS's lock needs its own change under its review scope (ADR-0135).
