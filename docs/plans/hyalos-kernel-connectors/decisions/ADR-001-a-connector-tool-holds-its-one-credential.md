# ADR-001: A connector tool holds its one credential, handed to it by descriptor

**Status:** accepted (developer, 2026-11-30)

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

Today the one effect posts through the operator's ambient `gh` login (context §2, `Live::notify`), and no code hands a credential to any tool through a file descriptor (context §1). Parent ADR-003 says connector credentials live in v1's store and a task's monitor receives only the one credential it needs, never through its environment. The model credential already stays out of the monitor: the `attest` tool reads it (context §1). The monitor is the trusted part, so whatever it holds is exposed by any flaw in it.

## Options

1. **The monitor reads the credential and performs the request itself.** Rejected: it puts every connector credential in the trusted process's memory, where a flaw in the monitor or a stray error path could echo it.
2. **The tool reads the credential from an environment variable.** Rejected: parent ADR-003 forbids it, and a child's environment is readable by the same user through `/proc`.
3. **The tool takes the credential, or the webhook URL, as an argument.** Rejected: an argument list is readable by other processes through `/proc`, and a webhook URL is itself the credential.
4. **The effect runs in v1's broker or plugin runtime.** Rejected: the effect must be performed by the mechanism that records it, so replay can refuse a different body (parent Key insights).
5. **Each source and effect kind is a small program; the caller opens the credential file and passes the open descriptor, which the tool reads; the monitor never reads the bytes.** Chosen.

## Decision

Each effect kind and each source has its own connector tool in `hyalos-os/`. The monitor opens the bound credential file and hands the open descriptor to the tool it starts; it reads none of the bytes. The tool reads the credential from that descriptor only, and fails with nothing sent when it finds none there, whatever its environment holds (prd S-01).

## Consequences

The monitor needs code to pass a descriptor other than 0 to 2, which takes `pre_exec` and so the `unsafe` list (prd Assumptions, held). Kind `0` gets a tool of its own, because `gh` takes a token only from its environment or its stored login (prd Assumptions, held). The engine pack later feeds the same descriptor from v1's store; this pack builds only the receiving end. `attest` is unchanged (prd Non-goals).
