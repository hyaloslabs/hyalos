# ADR-009: The effect tool is found beside the monitor's own executable

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

Whoever chooses the program the monitor starts chooses who receives the credential. `attest` is found through `HYALOS_ATTEST` (context §2).

## Options

1. **An environment setting, as for `attest`.** Rejected: the setting would choose the program that receives a connector credential.
2. **A `PATH` lookup.** Rejected: anything earlier on `PATH` would receive the credential.
3. **A path in the bindings file.** Rejected: the same file would name both the credential and the program it goes to, so one edit redirects both.
4. **A fixed name in the directory of the monitor's own executable.** Chosen: replacing it already means replacing the monitor.

## Decision

The monitor starts each kind's tool by its fixed name from the directory holding the monitor's executable. A missing or non-executable tool refuses the run before the guest loads (prd S-01.7). Test builds may use a stand-in only under `#[cfg(test)]` or `test-switches` (prd Security).

## Consequences

Installing hyalOS puts the tools beside the monitor.
