# ADR-0140: The question limit's ceiling and the call time it is measured from

**Status:** Proposed

## Context

A task's contract declares how many model questions it may ask, `L`, and Slice 11 of
`docs/plans/hyalos-kernel-capsules` enforces a ceiling on that number, `QUESTION_CEILING`, and a
run deadline that grows with it (design.md §2.8):

`live_deadline(data_records, L) = max(600, data_records × 35 + 60, ceil(L × CALL_SECONDS × 1.5))`

The pack set 200 as a provisional ceiling. Neither the ceiling nor `CALL_SECONDS` can be chosen
from the stand-in: a stand-in session is fast and costs nothing, and the provider is neither. This
ADR records one measurement against the real provider through the real notary, on each of the two
paths a customer may run, and the values taken from it (ADR-010, ADR-014 option 3, ADR-016 and
ADR-022 of the pack).

The measurement is the developer's (ADR-031 of the pack): it reads the developer's own provider
credential, posts one public issue comment per path and writes one public log link per path. The
executor built the tools and scripts it uses and wrote this ADR as Proposed. The developer runs
`hyalos-os/attest/probes/one_process.sh` and `hyalos-os/attest/probes/two_machines.sh` after the
customer's setup for each path (Slice 10's Contracts), fills the figures below from what they
print, and sets this ADR to Accepted in the pull request's last commit.

Each probe run, on its path:

- builds its own `task-kernel` (`--features test-trust` only) and `attest` (no feature) into
  `<out>/target`, outside the repository, and prints both build commands;
- makes one timing call, on the largest title the triage task asks on its largest accepted input,
  and three probes, one per closed type (`bool`, `int`, `choice`), each under a run of its own and
  each checked with `attest check --version 5` against the real provider roots;
- restarts the notary, then runs the triage task once at version 5 with `live --version 5` on the
  largest accepted input (200 records of 720 bytes, ADR 0139), checks each of its presentations,
  and prints `notary report` and `notary tickets`.

## Decision

The values below are taken from the measurement. `CALL_SECONDS` is the slower of the two paths:
for each path, the larger of the timing call's operator-side wall time and the mean live call time
on that path, and then the larger of the two paths' figures. The margin is 1.5.

### Per path

| path | call time | bytes per attestation | concurrency | public log link | comment | timing call sha-256 |
| --- | --- | --- | --- | --- | --- | --- |

### Failed runs

A failure after a ticket was spent is a row here; a failure with no ticket spent, re-run under the
same authorisation, is not (ADR-035 of the pack).

| failed run | path | public log link | comment |
| --- | --- | --- | --- |
| 1, 2026-11-29 (#536): 3 of 5 tickets spent, on the timing call, the `bool` probe and the `int` probe, which was refused `provider` because the provider refuses an integer schema with `minimum` and `maximum` (fixed by ADR-0142, PR #540) | one process | none: it stopped before `live` | none |

### Probes

Each probe asked `The build fails on a clean checkout` under the type given. A reply outside its
type would have stopped the measurement before `live`.

| probe | type | reply |
| --- | --- | --- |

### Figures

Concurrency: 1. It is recorded from the notary's code, not from the provider: the notary admits one session at a time with `Semaphore::new(1)` (`hyalos-os/attest/src/bin/notary.rs`), and a second connection during a session is refused busy, as the test `t_link_a_second_connection_during_a_session_is_refused_busy` (`hyalos-os/attest/tests/notary.rs`), which CI runs, shows.

Deadline: live_deadline(200, 200) = max(600, 200 × 35 + 60, ceil(200 × <CALL_SECONDS> × 1.5)) = <N> s

Measured run: <seconds> s, within the deadline (computed, not enforced).

QUESTION_CEILING = <N, chosen by the developer from the figures above, at most 200>

CALL_SECONDS = <the larger of the two paths' call time figures>

Model: one process <name>; two machines <name>

Roles: the developer acted as customer and operator.

Trust: <to be written by the developer after the measured run, in the form Slice 10's Contracts give>

## Consequences

- Slice 11 enforces `QUESTION_CEILING` on a contract's declared `L` and the deadline formula above
  with `CALL_SECONDS`, in place of today's formula.
- A model or provider that is slower than the one measured here can make a run at the ceiling miss
  its deadline. The 1.5 margin covers ordinary variation, not a change of model; a new measurement
  and a new ADR follow such a change.
- The measurement's records, logs, build directories and ledger keys stay outside the repository.
  Only this ADR is committed, and the committed chain under `hyalos-os/evidence/ledger/` is not
  extended (ADR-039 of the pack).
