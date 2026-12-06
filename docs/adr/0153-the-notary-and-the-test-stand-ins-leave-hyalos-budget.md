# ADR-0153: The notary and the test stand-ins leave hyalOS's budget

**Status:** Accepted

## Context

[ADR-0133](0133-hyalos-has-a-line-budget-and-a-list-of-unsafe-files.md) caps hyalOS's own non-test code at 12,000 lines, because that code is what an independent reviewer reads. At `9978ff9` it was 11,506 lines (#616). After #619 it is about 11,520, leaving under 500 lines for whatever comes next.

The `attest` crate is the largest part, at 3,772 lines. It holds two kinds of code that the budget was not meant to weigh.

**The customer's programs.** The notary (`attest/src/bin/notary.rs`, 1,265 lines) and the canary (`attest/src/bin/canary.rs`, 418 lines) run on the customer's host, under the customer's trust, not the operator's. The threat model relies on them, so the review must cover them. But they are a different principal's code: they change when the customer's side changes, and the operator's side does not grow when they do. Counting both sides against one number means a fix on either side is paid for by the other.

**Programs that exist only for tests.** These binaries add about 320 lines:
- `standin` (241 lines), a stand-in model provider;
- `forging-notary` (67 lines), behind `forge-ticket`;
- `free-text-ask` (12 lines), behind `free-text`.

ADR-0133 already leaves out test code (`tests/`, `*_tests.rs`, anything after `#[cfg(test)]`). These are left in only because they are binaries under `src/bin/`. `standin` also builds by default, with no feature required.

## Decision

**hyalOS's code is counted as two budgets: the operator's side at 12,000 lines, as before, and the customer's notary at 2,500 lines. Code that exists only for tests is moved out of both.**

- **A crate for the notary.**
  - `notary.rs` and `canary.rs` move from `attest` into a new crate, `hyalos-os/notary`, which depends on `attest`'s library for the link's protocol.
  - `cargo xtask lines` counts that crate against a budget of its own, 2,500 lines, by the same rules as ADR-0133, and fails above it.
  - The rest of `hyalos-os/` keeps the 12,000-line budget.
  - Code the notary shares with the operator's tool (`attest/src/lib.rs`) stays in `attest` and counts against the 12,000.
- **A test kit.**
  - `standin`, `forging-notary` and `free-text-ask` move to a crate, `hyalos-os/testkit`, that is never in a release build.
  - `cargo xtask lines` names it in a short list of test-kit crates and does not count it.
  - A check fails if any crate that is not a test kit depends on it other than as a dev-dependency.
  - The `forge-ticket` and `free-text` features move with their binaries. `attest`'s release check keeps showing that a default build has neither.
- **What does not change:**
  - **`unsafe`:** `UNSAFE_FILES` follows the moved files under their new paths, and the check is unchanged.
  - **Review:** the review package's scope still covers the notary and the canary.
  - **Other files:** `scope.toml` and the review package name the new paths.
  - **Third-party code:** it stays uncounted, as before.

## Consequences

- **More room on the operator's side.** It drops by about 2,000 lines, to about 9,500 of 12,000, which leaves about 2,500 lines of room for the next pack.
- **More code for a reviewer.** This is a budget raise for the review, not a saving. The most a reviewer reads rises from 12,000 to 14,500 lines. We accept that because the notary is a separate principal's program and is already in the review's scope, and the split lets each side's size be watched on its own.
- **Tests stay in the review's reach.** The test kit is outside the count, as other test code already is. A reviewer can read it, but its size no longer competes with shipped code.
- **A clearer customer install.** Customers install the notary from its own crate, and `standin` is no longer in a default build of `attest`.
- **Moving code takes an ADR.** Moving code between the two budgets, or raising either, needs a new ADR.
