# ADR-0162: The supervised notary starts only on existing state

**Status:** Proposed

## Context

The customer's notary holds three things that a start of `notary` makes when they are absent: the
signing key, the transport key and the run sequences file (`hyalos-os/notary/src/bin/notary.rs`,
`run`; `attest::link::Identity::make_or_load`). That suits the customer's first start, which is
their enrolment. They record the public keys it prints and give them to the operator, who pins them
in `settings` (`notary_signer_public`, `notary_transport_public`), and every record a customer
verifies names that signing key.

Any later start makes the same files when they are absent. A start already refuses a signing key
without its run sequences, and authorisations without sequences, because starting empty would reuse
run numbers (`Sequences::load`). A transport key that is lost is made again, and so is a signing
key when the run sequences are still there. The new key does not match
the operator's pins, so the operator's tool refuses the notary at its next session. Nothing is
signed under a key the customer did not enrol, but the notary they enrolled is gone, and the
customer learns this only from the operator.

In the first live demonstration the notary ran in a terminal and died when the shell disconnected
(`docs/plans/hyalos-kernel-agent/progress/slice-06.md`). The preview supervises it with systemd
(`docs/plans/hyalos-preview`, Slice 4), which restarts it on failure, unattended. A supervisor that
starts the plain `notary` would make a new key whenever one is missing, at any hour and with no one
watching. The design asked for the notary itself to refuse, rather than a guard around it, such as
a unit condition that a supervisor or an edit can drop.

## Decision

**`notary --existing` starts only on the state the customer's enrolment made. It makes none of it.**

- **What it requires.** Before it makes the directory, takes its locks or opens any file, it checks
  that the directory exists and that `signing.key`, `transport.key` and `sequences` are each
  there as a regular file. When one is missing, it exits nonzero, saying which file is missing and
  what the customer can do, and writes nothing. For a key, the action is to put back that one file
  from any backup, since keys never change after enrolment. For the run sequences or the directory,
  it is to restore only from a backup taken with the notary stopped, if the notary has not been
  started since, and after a whole directory that holds a canary state to run `canary reset` and a
  passing check before the notary starts. Either way, without such a backup, the customer enrols a new notary in a new
  directory in the foreground and gives the operator its new keys. A file it cannot look at is a
  matter of owner and mode, and the refusal says so instead of advising a restore.
- **The loaders refuse too.** With `--existing`, the directory is never made, both keys are read
  before a lock is taken or the run sequences are opened, the key readers make no key, and the run
  sequences loader makes no file. So a file removed between the check and the load is still not
  made again, and a key it cannot use refuses the start before anything is written.
- **Everything else is unchanged.** A file that is present is checked as before: a key that others
  can read, a link, a sequences file this program would not have written. A version 1 sequences
  file is still rewritten as version 2 at start. The record, the link between the operator and the
  notary, and the attest protocol do not change, and neither does a start without `--existing`.
- **The units run it.** The customer's systemd units in `hyalos-os/notary/systemd/` start
  `notary --existing`, without `--stop-on-stdin-close`, and restart it on failure up to a start
  limit. A oneshot service, started every 12 hours by a timer, runs `canary check` with the
  customer's credential, kept in a file outside the notary's directory. No unit runs
  `notary authorize` or `canary reset`, or issues budget: those stay the customer's decisions, run
  by hand. `render.py` fills the templates with absolute paths only, and `test_units.py` checks the
  rendered units in CI's lint job.

## Consequences

- A supervised restart reopens the same keys, sequences and authorisations, or it does not start.
  After five refused starts in ten minutes systemd stops trying, and the service stays failed until
  the customer acts. A green service therefore means the enrolled notary, not a new one.
- Enrolment stays a separate step, once, in the foreground, without `--existing`. The customer runs
  it in a private directory and records the public keys it prints before enabling the units.
- A start with `--existing` cannot repair a lost directory. That is deliberate: the run sequences
  hold what has been spent, and making them again would hand back spent tickets. Recovery from a
  lost or damaged directory is the customer's, from their own backup. A missing key can come from
  any backup, alone. Run sequences can come only from a backup taken with the notary stopped, if
  it has not been started since: a session spends before it writes its line, so no file dates the
  last spend, and an older copy hands back spent attempts and reuses run numbers, which no start can
  detect. Once the notary has served, a lost run sequences file in practice means a new enrolment.
  A restored directory also restores any canary state, which may predate a latch, so when it holds
  one the customer runs `canary reset` and a passing check before the notary starts. The notary's
  unit makes the canary's credential inaccessible to it, since both run as one account. The refusal names the action for
  what is missing.
- This guards against state lost by accident across a clean restart. It does not protect the state
  from someone who can write the customer's directory: the notary is the customer's own program
  (ADR-0153), and its directory is theirs to keep.
- Supervision covers Linux with systemd only. Other platforms (#618) and a release binary of the
  notary are outside this decision.
