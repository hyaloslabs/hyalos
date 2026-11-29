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
ADR-022 of the pack). The developer chose to measure the one-process path only; the two-machine
path is recorded below as not measured.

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
| one process | 2.96 s | 106,176,946 (1,253,036 sent + 104,923,910 received) | 1 | link 1 in /home/chad/.local/state/hyalos-measure/20261129T154609Z-one-process/ledger | https://github.com/hyaloslabs/hyalos/issues/541#issuecomment-7258513967 | `5e9d3be87325e44316b68441331a0a76b770a617bf8a55a1a6b532bcc300f95e` |
| two machines | not measured | not measured | 1 | none | none | none |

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
| bool | `bool` | `false` |
| int | `int`, 0 to 9 | `0` |
| choice | `choice` of bug, feature, security, other | `bug` |

The one-process call time is the larger of the timing call's operator-side wall time, 2.96 s, and
the mean live call time, 2.750 s over 200 calls. Bytes per attestation are those the notary's link
carried, sent by the notary and received by it.

The notary reported, for the live run: 200 sessions attested and 0 refused, in one life of the
serving process; 2.049 s of notary CPU per attestation; a peak of 685,576 KB of memory, one figure
for the process. `live` took 558.32 s of wall time for 203 inputs and 200 inferences.

### Figures

Concurrency: 1. It is recorded from the notary's code, not from the provider: the notary admits one session at a time with `Semaphore::new(1)` (`hyalos-os/attest/src/bin/notary.rs`), and a second connection during a session is refused busy, as the test `t_link_a_second_connection_during_a_session_is_refused_busy` (`hyalos-os/attest/tests/notary.rs`), which CI runs, shows.

Deadline: live_deadline(200, 200) = max(600, 200 × 35 + 60, ceil(200 × 2.96 × 1.5)) = max(600, 7060, 888) = 7060 s

Measured run: 558.32 s, within the deadline (computed, not enforced).

QUESTION_CEILING = 200

CALL_SECONDS = 2.96, the one-process figure, since the two-machine path was not measured

Model: one process claude-haiku-5-5; two machines not measured

Roles: the developer acted as customer and operator.

Trust: every HYALOS_TEST_ and HYALOS_TRUST_ variable was unset on the operator's machine (the probe printed `HYALOS_TEST_ and HYALOS_TRUST_ variables: none set`); the measured `task-kernel` (`--features test-trust` only) and `attest` (no feature) were the script's own builds into `<out>/target`, `cargo build --release --locked -p task-kernel --features test-trust --target-dir /home/chad/.local/state/hyalos-measure/20261129T154609Z-one-process/target` and `cargo build --release --locked -p attest --bin attest --target-dir /home/chad/.local/state/hyalos-measure/20261129T154609Z-one-process/target`; each of the 204 presentations, the timing call, the three probes and the 200 live calls, passed `attest check --version 5` against the real provider roots; the notary's signing key came from `notary public` on the notary host, while the transport key still came from the notary's standard output at its start, as today, trusted on the two-machine path through the SSH host key pinned at setup step A, a path not measured here, and on the one-process path through the local `coproc`; the operator's ledger key was a fresh one made on first use (`hyalos-os/monitor/src/ledger.rs:43-60`) under the measurement's own `HOME`, outside the repository, with its chain under `/home/chad/.local/state/hyalos-measure/20261129T154609Z-one-process/ledger`, so the committed chain under `hyalos-os/evidence/ledger/` was not extended, and it is named by the operator key hash of the run's intent link, `00000.json`, read with `jq -r .operator`: operator 6d4e82081cef7a5d857899d915dcc4d9582b86554600d8aaf9a12c0987617169; neither the probe nor this fill read `ledger-key.pem`. The notary host's clock is trusted for the canary's freshness and for the certificate time `attest check` checks against (`connection_info.time`), with no new check. The customer authorised the identity the probe prints with `--print-task`, `636e1dfaf123656cb6266ec0da62b8ab247157614d87da65534dda9e1c4141fb`, accepted because the developer holds both roles. No binary was copied to a notary host, since the two-machine path was not measured, so there are no `copied` lines.

## Consequences

- Slice 11 enforces `QUESTION_CEILING` on a contract's declared `L` and the deadline formula above
  with `CALL_SECONDS`, in place of today's formula.
- A model or provider that is slower than the one measured here can make a run at the ceiling miss
  its deadline. The 1.5 margin covers ordinary variation, not a change of model; a new measurement
  and a new ADR follow such a change.
- The measurement's records, logs, build directories and ledger keys stay outside the repository.
  Only this ADR is committed, and the committed chain under `hyalos-os/evidence/ledger/` is not
  extended (ADR-039 of the pack).
