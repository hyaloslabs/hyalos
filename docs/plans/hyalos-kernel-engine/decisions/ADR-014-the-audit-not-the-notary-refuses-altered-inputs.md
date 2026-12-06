# ADR-014: The audit, not the notary, refuses a run over inputs other than those authorised

**Status:** accepted (developer, 2026-12-05); superseded by repository ADR-0152 (#611)

**Proposed by:** executor (Slice 9, `progress/slice-09.md`); accepted by the developer on 2026-12-05

## Context

ADR-005 says "a run over inputs that differ from those authorised is refused by the notary, as today", and the prd's S-07.5.e2 expected the notary to refuse, no effect to be sent and the step to end `failed`. That is not what hyalOS does. During a run the notary checks only the authorisation identifier, its round and its budget (`hyalos-os/RECORD.md`, "The link"; `spend` in `hyalos-os/attest/src/bin/notary.rs`). It never sees the run's task or inputs. It serves the session and signs a ticket naming the authorised task. The run goes on, its effect may be sent, and the audit refuses the record afterwards because the ticket's task is not the record's (`hyalos-os/audit/src/audit.rs`).

## Options

1. **Keep S-07.5.e2 and change the notary in this pack**, so the operator tells it the run's task and it refuses a mismatch before serving. Rejected here: it changes the link's first message, the notary and `attest`, a hyalOS contract outside this pack.
2. **Restate S-07.5.e2 as the audit's refusal, and plan the notary change as a hyalOS follow-up.** Chosen.

## Decision

A run over inputs other than those the customer authorised is served by the notary and refused by the audit, whose check finds that the notary's signed ticket names another task. The notary does not see the run's inputs, so an effect may already have been sent. Refusing before serving is a planned hyalOS change (#611). S-07.5.e2 is proven at the hyalOS level by a test on the local-notary world.

## Consequences

- ADR-005's Status line gains "amended by ADR-014, a run over inputs other than those authorised is refused by the audit, not by the notary".
- The prd's S-07.5.e2 row and failure modes, design §6's level table and plan.md Slice 9 say so.
- Slice 10's evidence and its security and operations pages must not say the notary refuses altered inputs before serving.
