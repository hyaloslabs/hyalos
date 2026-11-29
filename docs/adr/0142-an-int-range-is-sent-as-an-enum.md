# ADR-0142: An `int` question's range is sent to the provider as an enum, of at most 100 values

**Status:** Accepted

## Context

A contract's schema may give a question the closed type `int`, with a range from `min` to `max`.
Slice 6 of `docs/plans/hyalos-kernel-capsules` built the version 5 request from it, and design.md
§2.3 of that pack maps an `int` to the output schema
`{"type":"integer","minimum":lo,"maximum":hi}`. The attest tool (`hyalos-os/attest/src/lib.rs`)
and `attest-check` both build that schema and read the range back from it when they verify a
request, since verify rebuilds the request from the type it reads.

The provider refuses that schema:
`400: For 'integer' type, properties maximum, minimum are not supported`. It accepts
`{"type":"integer"}` and `{"type":"integer","enum":[…]}`. The stand-in accepts any schema, so the
tests passed, and no `int` question has worked against the real provider. Slice 10's measured run
found it: its `int` probe was refused `provider`, after a ticket was spent (#517, PR #535).

An `int` range in a contract is any `i32` pair with `min <= max`. Today's corpus has good files
whose range runs to `i32::MAX` and from `i32::MIN`.

## Decision

An `int` type's request schema is `{"type":"integer","enum":[lo,…,hi]}`: every integer of the
range, in order. The provider then enforces the range itself, as it enforces a `choice`'s words.
The type's canonical bytes in the contract are unchanged (`{"type":"int","min":lo,"max":hi}`).

Verify reads the range back from the enum. It refuses an enum that is empty, holds a value outside
`i32`, or is not exactly every integer from its first value to its last in order (a gap, a repeat
or another order). It also refuses a schema that still carries `minimum` and `maximum`, since that
is no longer a type's schema. The attest tool and `attest-check` each also check the type they read
against its bounds.

An `int` type holds at most 100 values (`max − min < 100`, `MAX_INT_VALUES`), since its request
lists every one:

- The contract parser (`hyalos-os/audit/src/contract.rs`), the attest tool and `attest-check`
  refuse a wider type.
- `attest-check` keeps its own copy of the cap, held equal to the attest tool's by a test.

The corpus follows the cap:

- `good/int-max-2147483647` becomes `good/int-max-100` (1 to 100), and `good/int-min-i32` becomes
  `good/int-min-lowest` (−94 to 5). These are the twins of `bad/int-max-2147483648` and
  `bad/int-min-past`, which still test the `i32` limits.
- `bad/int-max-101` and `bad/int-min-below` test the cap at each end.
- The pack's plan names the two renamed files. The pack is not edited; this ADR records the change.

The request template changes, so the release's template digest and `RELEASE` change with it
(ADR-015 of the pack). An old notary refuses the new tool at its first line, and the customer
re-runs `canary check` after upgrading.

## Consequences

- An `int` question now works against the provider. The provider holds the reply to the range, and
  the attest tool's existing check of the reply (`Closed::value`) still refuses any value outside it.
- A contract can no longer ask for an `int` of more than 100 values. A wider count belongs in more
  than one question, or a `choice`. The limit is in the parser, so such a contract is refused before
  it runs.
- No committed presentation or evidence carries an `int` type, so nothing already recorded stops
  verifying.
- A notary and an attest tool from before this change refuse each other by `RELEASE`, as for any
  template change.
