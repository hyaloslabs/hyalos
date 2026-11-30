# ADR-002: The guest keeps its path

**Status:** accepted (developer, 2026-11-29)

**Proposed by:** author (spec); accepted for the developer by the Facilitator at the spec ADR checkpoint, the developer having delegated every checkpoint answer but a real security issue on 2026-11-29

## Context

The guest, its build and its port live under `spikes/438/`, whose rig Slice 12 of the capsules pack removed. Seven Rust test files, two probes and CI's path filter name `spikes/438/guests/micropython.wasm` or `spikes/438/` (`context.md` §2, Area E; §1).

## Options

1. **Move the guest, its build and the patch under `hyalos-os/`.** Rejected: it touches every loader, both probes and the path filter for no part of #532, and it makes the change harder to review against the old guest.
2. **Keep the path.** The new guest replaces the file in place, and the patch sits beside `build.sh`. Chosen.

## Decision

The rebuilt guest is written to `spikes/438/guests/micropython.wasm`, and the patch is committed under `spikes/438/micropython/`.

## Consequences

No loader changes. Moving the guest out of `spikes/` stays possible as its own change.
