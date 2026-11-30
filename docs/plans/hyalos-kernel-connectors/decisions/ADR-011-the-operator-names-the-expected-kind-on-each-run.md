# ADR-011: The operator names the expected effect kind on each run

**Status:** accepted (developer, 2026-11-30); amended by ADR-013, a real run parses the whole bindings file and uses only the granted kind's binding

**Proposed by:** author (spec, from the adversarial read); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec design checkpoint

## Context

This ADR amends ADR-002 and ADR-003. The adversarial read of the design (design.md §2.16, A2) found that a standing bindings file covering every kind, with `live` taking no destination, lets a contract's `may_touch` alone decide whether the effect goes to the operator's GitHub issue or their Discord channel. ADR-003's rejected option 1 named exactly this risk ("the task would still choose between destinations"), and ADR-003's chosen option still allowed it at authoring time. Today the operator types the destination on every run (`hyalos-os/monitor/src/main.rs:801`, `:818-820`).

## Options

1. **Keep ADR-002 and ADR-003 as they are.** Rejected: the task's author chooses between the operator's destinations, which breaks prd G2.
2. **One bindings file per run, given on the command line.** Rejected: it moves a credential path onto the command line and makes every run carry its own file.
3. **The operator names the expected kind on each real run (`live <guest> <inputs> <record> <kind | none>`), and the run is refused before the guest loads unless `may_touch` is exactly that kind, or empty for `none`.** Chosen.

## Decision

A real `live` run takes the expected kind as its fourth argument, a kind's number or `none`. Preflight refuses, before the guest loads and before any chain link, a contract whose `may_touch` is not exactly `[<kind>]`, or not `[]` when the argument is `none`. Only that kind's binding is read and only its credential file is opened. A stub run is unchanged.

## Consequences

The operator decides on every run where the effect may go, as today; the bindings file only says how. ADR-002's destination-by-binding and ADR-003's one-kind rule stand, now with the operator's per-run choice on top.
