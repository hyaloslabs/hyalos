# ADR-001: The agent passes the customer's authorisation to its run

**Status:** accepted (developer, 2026-12-06)

**Proposed by:** developer

## Context

A hyalOS run is served by the customer's notary only under an authorisation identifier that the
customer makes for one task identity (`notary authorize`). Today the customer gives it to the
operator, who passes it to `hyalos os run --authorisation` (context.md §1, *Where a customer's
authorisation is checked*). A run an agent started needs the identifier to reach it some other
way. The identifier is not a secret (`docs/operations/hyalos-tasks.md:183`), and the notary refuses,
before any session, a run whose intent names a task other than the authorised one (ADR-0152).

## Options

1. **The operator passes it with a new command.** Keeps the agent out of the path. Rejected: the
   operator would act on every run, although passing the identifier decides nothing, and it gives
   the operator a step the agent could take with no added power.
2. **The engine asks the notary for it by task identity.** Rejected: it changes the notary's
   protocol, which the Brief puts out of scope, and makes the engine a client of the customer's
   service.
3. **The agent passes it, through a tool and its thin-CLI command.** Chosen: the identifier is not a
   secret, the notary binds it to its task, and a wrong one is refused before anything is spent.

## Decision

The agent hands Hyalos the customer's identifier for one of its waiting tasks, through an MCP tool
and its thin-CLI command (ADR-0075). Hyalos checks only its form (64 ASCII letters and digits, as
`os run` does) and keeps it for that task; the run starts once the program is also signed. Handing
it over is not a decision: the customer made the authorisation, and the notary enforces it.

## Consequences

- The customer gives the identifier to the agent's user, not to the operator.
- An agent can spend a customer's attempts only on the task the customer authorised; a wrong or
  stale identifier fails the run `os.monitor_failed` with nothing spent (ADR-0152).
- The repository records this in a new ADR (0155 or later) in the slice that builds it.
