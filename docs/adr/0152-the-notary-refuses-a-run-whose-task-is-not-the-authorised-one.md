# ADR-0152: The notary refuses a run whose task is not the authorised one, before serving it

**Status:** Accepted

## Context

A customer authorises one exact task identity, which covers the guest and every input record
(`hyalos-os/RECORD.md`, "Task identity" and "The customer's authorisation"). During a run the
notary never saw that task. The operator's first message on the link was
`<release> <run> <authorisation>` (`RECORD.md`, "The link", from the `hyalos-kernel-record` plan
pack's design), and `spend` in `hyalos-os/attest/src/bin/notary.rs` checked only the authorisation:
that its identifier is known, that it is this run's, that it is the task's newest round, and its
budget.

So a run over inputs one byte different from those authorised was served. It got a ticket naming
the authorised task and could send its effect. Only the audit refused its record afterwards,
because the ticket's task is not the record's (`hyalos-os/audit/src/audit.rs`). The
`hyalos-kernel-engine` plan pack's ADR-014 records that limit and restates S-07.5.e2 as the audit's
refusal, and issue #611 plans the change. Finding a mismatch after the effect does not undo it.

The run the notary is told is already bound to the task: `run` is the SHA-256 of the run's intent
link, and the intent link names the task (`RECORD.md`, "The chain"). The notary only needs the
link's bytes to check it.

## Decision

The operator's first message carries the run's intent link:

```text
<release> <run> <authorisation> <intent link, lowercase hex>
```

The intent link is the exact bytes the monitor logged and hashed, at most 1,024 bytes
(`MAX_INTENT_LINK` in `hyalos-os/attest/src/lib.rs`), so the notary reads at most
`RELEASE.len() + 3 + 128 + 2,048` bytes of the line.

Before anything is spent, the notary:

1. hashes the bytes and refuses unless the hash is `run`, and refuses bytes that are not a JSON
   object whose `kind` is `intent` and whose `task` is 64 lowercase hex characters
   (`intended_task`). This is judged before the canary is read;
2. in `spend`, once it has read the named authorisation, refuses unless the intent's `task` is the
   authorisation's task. An unknown or unreadable authorisation is still `authorisation`.

Both refusals answer one new word, `task`, and are logged `refused task`. Nothing is spent: no
ticket and no sequence number. `attest ask` reports the word as `task`, and the monitor maps it to
`NoAuthorisation`, the existing reason "the notary holds no authorisation for this run". The
guest's reasons are `hyalos.abi/2`'s pinned set (`hyalos-os/ABI.md`), so no reason is added.

`attest ask` takes the intent link in place of its hash: `ask <presentation file> <intent link,
hex> <position> [<type>]`. It derives the run as the link's hash, so the run it binds into the
request and the run it tells the notary come from the same bytes. The monitor passes the bytes its
ledger logged. The test hook `HYALOS_TEST_TOLD_RUN` becomes `HYALOS_TEST_TOLD_INTENT`, the hex of
another intent link to tell the notary.

The `attest` crate's version goes from 0.2.0 to 0.3.0, so `RELEASE` changes and a notary and an
`attest` tool on either side of this change refuse each other at the first line with `release`,
before any ticket is spent, as for any link change.

This supersedes the `hyalos-kernel-engine` plan pack's ADR-014 and amends the
`hyalos-kernel-record` pack's link design. No repository ADR defined the first message.

## Consequences

- For an honest runtime, the pack ADR-014 limit is lifted: a run over inputs other than those the
  customer authorised is refused at its first session, before any session is served and before
  any effect can be sent. The monitor ends it `refused:NoAuthorisation` and writes no record.
- An operator who lies about the intent is not stopped by the notary. One that sends an intent link
  naming the authorised task while running other inputs is served, but the audit refuses its
  record. If the link it sent is not the one it logged, the run the notary signed is not the
  record's intent (`the notary was told another run`). If it logged that link, the record's task is
  not the one the ticket names (`the ticket's task is not this record's`). The audit stays the
  check that counts.
- An operator holding the effect credential can always act outside hyalOS, with no run, no notary
  and no record. Nothing here changes that.
- The notary still learns only hashes: the intent link holds the task identity, the guest's hash and
  the operator key's fingerprint, never an input.
- A customer upgrades the notary and the operator's tools together. Until both are upgraded, every
  session is refused `release` and costs no ticket (`hyalos-os/CHANGES.md`).
- The record format, the tickets and the signed extensions do not change, so no record or ticket
  version moves, and every committed record still audits.
