# ADR-006: The patched check is no new trust boundary, and who runs each step

**Status:** accepted (developer, 2026-11-29); amended by ADR-007, the premise of Options 1 and who merges each slice

**Proposed by:** author (spec); accepted for the developer by the Facilitator at the spec ADR checkpoint, the developer having delegated every checkpoint answer but a real security issue on 2026-11-29

## Context

The acceptance gate's Trust reviewer asked which steps need a KVM host or docker, who owns them, whether the patched check needs a review-scope row, and what a bad rebuild or a new import does.

## Options

1. **Treat the patched check as a boundary**: add MicroPython to `hyalos-os/review/scope.toml` and require an independent rebuild. Rejected: the monitor's own strict `from_utf8` still refuses a bad question, so a wrong guest check can only skip a record or lose an effect, which fails closed; and `scope.toml`'s rows are Cargo lockfile crates (ADR-0135).
2. **Treat it as guest code, as today.** Chosen, with the step owners below.

## Decision

- The patch is recorded in the guest's repository ADR, not in `scope.toml`.
- The upstream source stays trusted by its pinned commit. A rebuild whose hash differs from `spikes/438/README.md`'s is a stop. The builder's own `build.sh` run is the reproducibility proof.
- A rebuilt guest that gains a WebAssembly import is a stop.
- The executor runs every step but the KVM legs, which CI's `hyalos-os` job runs with `HYALOS_REQUIRE_KVM=1`; records are written on the process backend. The executor sets each new ADR to Accepted in its pull request's last commit.
- The search and the re-record runs use a `test-trust` build with the stand-in model, kept out of default builds by `no_stand_in` and `no_stand_in_v5`.

## Consequences

No slice runs KVM locally. A KVM failure shows only in CI, so a slice waits for CI before it is done.
