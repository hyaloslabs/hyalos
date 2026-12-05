# ADR-006: hyalOS is set up in v1's config directory, and the engine starts it from there only

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

Today the monitor, `attest` and the tools find their keys under `$HOME/.config/hyalos-spike/`, their ledger in the current directory, the kernel image and `attest` through environment variables, and `openssl` on `PATH` (context.md §1; prd Assumptions row 1, `false`). The monitor generates its ledger key on first use. The engine starts its children with a cleared environment (`launch_confined`). hyalOS's test builds read `HYALOS_TRUST_*` and `HYALOS_TEST_*` variables. The customer's verifier needs the operator's ledger public key.

## Options

1. **Leave hyalOS's files where they are and run the monitor with the operator's `HOME`.** Rejected: it keeps two credential holders and gives the monitor the whole home directory.
2. **Look up hyalOS binaries on `PATH`.** Rejected: whatever is first on `PATH` would become trusted.
3. **Pin every binary by hash in v1's settings.** Rejected for now: an operator step on every upgrade, for little gain over a directory the operator controls.
4. **One settings file in v1's config directory naming the install directory and the notary's address and keys; a ledger directory of its own; an explicit environment allow-list.** Chosen.

## Decision

v1's config directory gains one hyalOS settings file, holding no secret, that names the install directory and the notary's address and public keys. The engine starts the monitor and helpers only from that directory, with a cleared environment plus an explicit list of variables built from the settings, so no `HYALOS_TRUST_*` or `HYALOS_TEST_*` variable can pass, and a fixed `PATH` of system directories for `openssl`. The ledger key and ledger live in a directory of their own inside v1's config directory that holds no other key. A `hyalos` command creates the ledger key once, and another prints its public half for the customer. A host without the settings, the binaries, the kernel image or `/dev/kvm` refuses the run before `task.created`. A page in `docs/operations/` tells the operator how to move each `hyalos-spike` file. Every path the engine gives hyalOS is optional, so a hand run from `hyalos-os/` still works as today.

## Consequences

- hyalOS gains optional paths for its ledger, key and bindings, at a cost in its 859 remaining lines.
- Creating the ledger key is an operator setup step, not a decision.
