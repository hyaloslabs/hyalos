# ADR-003: Every credential comes from v1's config directory, opened by the engine and forwarded unread

**Status:** accepted (developer, 2026-12-04); amended by ADR-009, the monitor may be given the hyalOS ledger directory; amended by ADR-011, the monitor's one bindings line names its own credential's path, which it never opens; amended by ADR-012, every hyalOS job carries the new tier

**Proposed by:** author (spec); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the spec acceptance checkpoint

## Context

This amends parent ADR-003 (`../hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md`), which says "a task's monitor receives only the one credential that task needs". A task that asks questions and has an effect uses three secrets: the model credential `attest` reads from `~/.config/hyalos-spike/anthropic.key`, the operator's transport private key `attest` loads for the notary, and the effect credential the monitor hands to the effect tool on descriptor 3 (context.md §2.4, §2.5). `attest` pins a bearer credential of 106 or 108 bytes and refuses an `sk-ant-api` key (ADR-0141), while v1's broker sends an API key from `provider.keys`, which ADR-0038 keeps the broker's alone. The connectors pack built descriptor handoff into the monitor and its tools.

## Options

1. **Effect credential only from v1's store; `attest` keeps its own files.** Rejected: it leaves two credential holders, which parent ADR-003 forbids.
2. **The monitor opens credential paths in v1's config directory.** Rejected: the monitor would need read access to the directory that holds `operator.key` and `engine.key`.
3. **`attest` and the tools open their own v1 paths.** Rejected for the same reason, in three more processes.
4. **One stored provider key for both broker and `attest`.** Rejected: `attest` needs the pinned bearer credential and the broker sends `x-api-key`; changing either reopens ADR-0141 or ADR-0038.
5. **Each credential is its own file in v1's config directory; the engine opens the ones a step needs and passes descriptors; the monitor forwards each to its one tool unread.** Chosen.

## Decision

The model bearer credential, the operator transport private key and each effect credential are files in v1's config directory, beside and separate from `provider.keys`, which stays the broker's. The effect bindings (kind to destination and credential file) move there too. For a step, the engine opens exactly the files that step needs, never reads them, and passes the open descriptors to the monitor. The monitor never holds a path into v1's config directory, and forwards each descriptor to the one process that uses it (`attest` or the effect tool) without reading it. No credential travels in an environment variable or an argument. This amends parent ADR-003: "each process receives only the credential it uses".

## Consequences

- `attest` gains a descriptor path for its credential and transport key, and the monitor gains a way to receive descriptors from its parent; both cost hyalOS lines, and hand runs keep today's files (prd S-09.4).
- A step whose credential left the broker records a new `CredentialTier` (prd S-04.4).
- The engine process holds open descriptors to secrets for the life of a step; the security pages must say so.
- Parent ADR-003's Status line gains "amended by hyalos-kernel-engine ADR-003".
