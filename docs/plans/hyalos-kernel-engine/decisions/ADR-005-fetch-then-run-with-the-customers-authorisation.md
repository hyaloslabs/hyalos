# ADR-005: The joint use is fetch, then run, with the customer's authorisation passed in

**Status:** accepted (developer, 2026-12-04); amended by ADR-014, a run over inputs other than those authorised is refused by the audit, not by the notary

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

The customer authorises one exact task identity, inputs included, at the notary, with an attempt budget (`hyalos-os/RECORD.md:61-70`; capsules ADR-001). The identity covers every input record, so it does not exist until the source connector has fetched the inputs. The monitor reads the authorisation identifier from `HYALOS_NOTARY_AUTHORISATION` (`hyalos-os/monitor/src/live.rs:79`).

## Options

1. **One command that fetches and runs.** Rejected: the customer cannot authorise an identity before it exists.
2. **One command that holds after the fetch until the operator supplies the identifier.** Rejected: a v1 hold is an operator decision, and the authorisation is the customer's; mixing them blurs the two principals.
3. **Change what an authorisation names.** Rejected: it reopens the re-roll defence the attempt budget closes (capsules ADR-001), and the prd's Non-goals keep the authorisation rule.
4. **Two `hyalos` commands: a fetch that writes the framed inputs and prints the task identity, then a run that takes those inputs and the identifier.** Chosen.

## Decision

The fetch command runs the source connector, writes the framed inputs, and prints the task identity and program digest. The customer authorises that identity at their notary. The run command takes the inputs file and the authorisation identifier, which is not a secret, as arguments, and the engine hands the identifier to the monitor. A run over inputs that differ from those authorised is refused by the notary, as today. For the developer's proof on `bot1`, the developer may run the notary and authorise as the customer, and the evidence says so.

## Consequences

- M1 reads "`hyalos` commands", not one command.
- A recurring job means the customer's tooling authorises each fetch; nothing here automates that.
