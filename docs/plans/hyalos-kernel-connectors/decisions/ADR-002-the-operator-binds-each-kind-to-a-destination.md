# ADR-002: The operator binds each effect kind to a destination; a contract names only a kind

**Status:** accepted (developer, 2026-11-30); amended by ADR-011, the operator names the expected kind on each run

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

A contract's `may_touch` lists integer kinds and nothing else (context §2, `contract.rs`). Kind `0`'s destination today is the `<owner/repo> <issue>` typed on the `live` command line (context §2). A task's author must not be able to choose where an effect goes, and parent ADR-003 forbids a second permission language.

## Options

1. **A contract field that names the destination.** Rejected: the task's author would choose where the effect goes, and the contract's form would change, which capsules found unnecessary.
2. **Keep `live` arguments for kind `0` and add bindings only for new kinds.** Rejected: two ways to give a destination, one of them unbound to a credential file.
3. **More `HYALOS_*` environment settings.** Rejected: the bindings name credential files, and the monitor's environment reaches its children.
4. **One operator bindings file at a fixed path under the operator's home, naming for each kind its destination and the path of its credential file.** Chosen.

## Decision

The operator keeps one bindings file beside the existing `$HOME/.config/hyalos-spike/` files. Each binding names a kind, its destination and its credential file's path. A live run that grants a kind with no binding, a malformed bindings file, a kind bound twice, or an unsafe credential file is refused before the guest loads with a fixed message naming only the kind (prd S-01.8, S-02). A `stub` run needs no binding.

## Consequences

Two runs of one task under different bindings have the same task identity and send to different places: the record proves what was sent, the binding says where, and the customer trusts the operator for the destination. The `live` command's `<owner/repo> <issue>` arguments go away, and the probe scripts move to the bindings (prd M2).
