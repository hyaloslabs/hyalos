# ADR-011: The monitor receives its one bindings line, path included, and never opens the path

**Status:** accepted (developer, 2026-12-04)

**Proposed by:** Facilitator (slice gate, finding GE14); accepted by the Facilitator for the developer, who delegated planning checkpoints, at the slice checkpoint

## Context

ADR-003 says the monitor "never holds a path into v1's config directory", and ADR-009 says it "is never given a path to `<config>/hyalos-os/`, to any credential file". The monitor needs the effect kind's destination, which only the bindings file holds, and today's bindings format puts a destination and a credential file path on one line (context.md §3, "The operator's effect bindings"). Plan Slice 8 keeps that format (a stop condition), so any line the monitor receives names a credential file path in `<config>/hyalos-os/`.

## Options

1. **Change the bindings format so the monitor's copy has no path.** Rejected: it changes a hyalOS input format that hand runs read (S-09.4), and costs lines on both sides.
2. **The engine rewrites the line with the path removed.** Rejected: a second format in all but name, which the monitor's parser would have to accept.
3. **Hand the monitor only the admitted kind's line, unchanged, and have it never open the path while it holds that credential's descriptor.** Chosen.

## Decision

The bindings descriptor the engine hands the monitor holds exactly one line: the admitted `may_touch` kind's line, byte for byte as in `<config>/hyalos-os/bindings`. That line's credential path is the only path into `<config>/hyalos-os/` the monitor can learn. It names the credential whose descriptor the monitor already holds, and while `HYALOS_EFFECT_FD` is set the monitor never opens it. The monitor's argument list and environment name no path into `<config>/hyalos-os/`; the only path into v1's config directory they name is the ledger directory (ADR-009).

## Consequences

- ADR-003's Status line gains "amended by ADR-011, the monitor's one bindings line names its own credential's path, which it never opens".
- ADR-009's Status line gains "amended by ADR-011" for the same reason.
- Slice 5 tests that a monitor holding `HYALOS_EFFECT_FD` never opens the line's path, and Slice 8 tests that the bindings descriptor holds only the admitted kind's line.
- The other kinds' lines and paths never reach any process the step started.
