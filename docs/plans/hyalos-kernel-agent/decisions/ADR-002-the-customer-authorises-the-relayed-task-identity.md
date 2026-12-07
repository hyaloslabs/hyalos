# ADR-002: The customer authorises the relayed task identity, and the record proves its inputs

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** developer

## Context

The task identity is a hash over the guest and the input records the connector fetched (for
advisories, the contract and code files and one record per package-and-advisory pair from OSV),
not over the agent's package list (`hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-4`). The
customer cannot recompute it from the list. Today the operator relays the hash and the customer
authorises it (`docs/operations/hyalos-tasks.md`, step 7.2).

## Options

1. **The operator relays the identity and the framed inputs file.** Rejected: the operator acts on
   every run, for no more assurance than the record already gives.
2. **The customer recomputes the identity from the framed inputs.** Rejected: it needs a
   customer-side tool that does not exist, outside this pack's scope.
3. **The start reply gives the identity, the agent's user relays it, and the customer's verifier
   shows the input records afterwards.** Chosen: the same trust as today's operator relay.

## Decision

The start tool's reply carries the task identity (and the program digest). The customer authorises
that identity as relayed. What the run read is proven afterwards by the customer's own
`hyalos-verify` over the record.

## Consequences

- No reply carries the input records or the package list (the prd's Privacy row stands).
- A customer who wants to see the records before authorising has no way to in this pack.
