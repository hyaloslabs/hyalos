# hyalOS record format

This defines what a run leaves behind and how a verifier reads it. It covers record versions 1, 2, 3 and 4. New runs write version 4. The code that enforces it is `audit/src/`, `attest/src/` and `notary/src/`, and `hyalos-verify` is the customer's program for it.

## What a run leaves

| Path | Holds |
|---|---|
| `<record>` | The transcript, as JSON |
| `<record>.salt` | The salt that hides the transcript's commitment |
| `<record>.attest/NNN.presentation` | The notary's presentation of answer `NNN`, numbered from 0 |
| The public log | The operator's signed chain of links |

## Record versions

A reader refuses any `version` other than 1 to 5, and names it. A record cannot change version: its links carry the same version, and a version 1 record relabelled as 2 has no valid `task`.

Version 3 has the same fields as version 2, with `version: 3` and links of `v: 3`. Its task identity, operator field and provider-proof slot are version 2's. What it adds is in its attestations: every answer must carry one signed canary.

Version 4 has version 3's fields and rules, including the canary, with `version: 4`, links of `v: 4`, a required `profile` and its own task identity. `profile` names the execution profile the run used. The known names are `hyalos.profile/1` and `hyalos.profile/2`, and new runs name `hyalos.profile/2`. A reader refuses any other, naming it (`unknown profile <name>`), and a version 4 record with none (`version 4 record names no profile`). Versions 1 to 3 ran under `hyalos.profile/1` without naming it, leave the field out of their bytes, and are refused if they hold it.

Version 5 is a run under `hyalos.abi/2` (`ABI.md`, ADR-0138). It has version 4's fields and rules with `version: 5`, a required `abi` field naming `hyalos.abi/2`, and its own task identity. Its input record 0 is the task's contract, and the next `code` records are the runtime's code. A reader refuses a version 5 record whose `abi` is missing or names anything else (`a version 5 record must name hyalos.abi/2`), and one under a `hyalos.spike/` profile, in every build (`unknown profile <name>`). Versions 1 to 4 leave `abi` out of their bytes and are refused if they hold it (``unknown field `abi` in a version 4 record``). `ABI.md`'s `hyalos.abi/2` section is pinned, so `run`, `live` and `task` write and name version 5, and every build reads a version 5 record. `bench`, `fuzz` and the test-only `attacks` command still run version 4.

`hyalos.profile/1` is `wasmi` 2.0.2 with fuel metering on, floats off, a start function refused, custom sections ignored, and memory64, multi-memory, tail call, wide arithmetic and custom page sizes off. Its limits are 200,000,000 fuel, 4 MiB of memory, one memory, one table, 4,096 table elements and one instance, and a failed growth traps. A profile's contents never change: a change is a new name. `profile/src/lib.rs` is the one definition both backends build from.

`hyalos.profile/2` is `hyalos.profile/1`'s settings and limits on `wasmi` 2.0.3, which fixes GHSA-qrr7-2g7f-r9rg. A record replays only on the `wasmi` its profile names, or on one checked equal to it. `wasmi` 2.0.2 and 2.0.3 were checked equal, so records under `hyalos.profile/1` still replay and audit on 2.0.3 (ADR-0134). The version 4 task identity includes the profile's name, so a run under `hyalos.profile/2` has another task than the same guest and inputs under `hyalos.profile/1`, and needs its own authorisation.

| Field | Version 1 | Version 2 |
|---|---|---|
| `version` | `1` | `2` |
| `task` | Absent | Required, and equal to the identity below |
| `guest_sha256` | The guest's SHA-256 | The same |
| `inputs_hex` | Each input, in hex | The same |
| `answers` | One entry per model call | The same, and each may hold `provider_proofs` |
| `effects`, `result_hex`, `fuel_used` | What the guest did | The same |

Unknown fields are refused at every level.

An answer holds `schema`, `question_sha256`, `label`, `model`, `response_id` and `attestation`, the SHA-256 of its presentation.

### Task identity

- **Version 1:** the SHA-256 of `<guest hash>:<SHA-256 of the inputs joined with no framing>`. Two different input lists can share it, so it is used only to read old records.
- **Version 2:** the SHA-256, in 64 lowercase hex characters, over the tag `hyalos.task/2`, the guest hash as 32 raw bytes, the input count, then each input's length and bytes. Counts and lengths are 8 big-endian bytes. Version 3 uses it too.
- **Version 4:** the SHA-256, in 64 lowercase hex characters, over the tag `hyalos.task/4`, the profile name's byte length as 8 big-endian bytes, the profile name, then the guest hash and inputs framed as in version 2. It was what a customer authorised for a new run until `hyalos.abi/2` was pinned.
- **Version 5:** version 4's frame under the tag `hyalos.task/5`, over every input record, the contract and any code records included, so one changed byte of any of them changes the identity. `task-kernel task <guest> <inputs>` prints it on its first line and the guest hash on its second, for inputs whose record 0 is the task's contract.

## Program digest

A program is the guest, the contract (input record 0) and the contract's `code` records. Its data records are not part of it. The program digest is what an operator signs, so a run over freshly fetched data records keeps its signature, and one changed byte of the guest, the contract or a code record makes it another program.

It is the SHA-256, in 64 lowercase hex characters, over the tag `hyalos.program/1` (16 bytes, no terminator), then version 5's frame over the first `1 + code` input records: the profile name's byte length as 8 big-endian bytes, the profile name (`hyalos.profile/2` for a new run), the guest hash as 32 raw bytes, the record count `1 + code` as 8 big-endian bytes, then each record's length as 8 big-endian bytes and its bytes. A contract that does not parse, or inputs holding fewer than `1 + code` records, have no program digest.

With the guest hash in `$G` as `\x` escapes and the contract in `$C`, a contract of 125 bytes naming one code record `c` has this digest:

```sh
printf "hyalos.program/1\0\0\0\0\0\0\0\x10hyalos.profile/2$G\0\0\0\0\0\0\0\x02\0\0\0\0\0\0\0\x7d$C\0\0\0\0\0\0\0\x01c" | sha256sum
```

`task-kernel task <guest> <inputs>` prints five lines, in this order, and nothing else:

```text
<task identity>
guest <guest hash>
program <program digest>
may_touch <kind>
questions <n>
```

`may_touch` is the one effect kind the contract grants, or `none`. `questions` is its question limit. For a contract that does not parse, or one that grants more than one kind, which a live run refuses, it exits 1 and prints nothing on standard output.

## The chain

Each link is one signed JSON entry in the public log. A link's hash is the SHA-256 of its bytes.

| Link | Fields |
|---|---|
| Intent | `v`, `kind: "intent"`, `task`, `guest_sha256`. Versions 2 to 4 add `operator`, the SHA-256 of the operator public key's DER bytes in lowercase hex |
| Result | `v`, `kind: "result"`, `intent` (the intent link's hash), `outcome` (`ok` or `refused:<reason>`), `transcript` |

`transcript` is the SHA-256 of the salt followed by the transcript's compact JSON, and is empty for a refused run. A result's `v` equals its intent's, and both equal the record's version. Because an intent of version 2 or later names the operator key, the same run under another key has another hash.

## The customer's authorisation

`notary authorize --dir <d> --task <hash> --attempts <n> [--again]` is the customer's decision: this exact task may have 1 to 100 attempts. It prints a random 64-character identifier and writes `<d>/authorisations/<identifier>`, mode 600:

```text
hyalos.authorisation/1
task <hash>
attempts <n>
round <r>
prior <p>
end
```

`round` counts the task's authorisations from 0. `prior` is the sum of the budgets authorised before this one. Only the newest round takes new runs. A run already on an older round may finish.

## The notary's state

`<d>/sequences` holds each run's session count and ticket, and is replaced whole in one durable write:

```text
hyalos.sequences/2
<run> <count> <authorisation> <ticket>
end <number of runs>
```

A run from before tickets is written with `- -` and is refused any further session. A `hyalos.sequences/1` file is rewritten as version 2 before serving, and the notary refuses to start on a version 1 file once any authorisation exists.

**Restoring a notary directory is the customer's responsibility.** Restoring a whole directory from a backup returns the tickets spent since that backup, and the notary cannot detect it (ADR-009).

## The customer's provider check

The attestation hides the credential's bytes, so it depends on the provider refusing a request whose real body is not the one shown. The customer checks that this still holds, with their own credential, from a separate `canary` program. The notary never holds a credential.

- `canary check --dir <d> --credential <file>` makes a control, the forged shape and a second control, each on its own connection. Only 200, 400, 200 is a pass. Exit 0 is a pass, 1 an accepted forgery or a latch, and 2 inconclusive or refused to start.
- `canary status --dir <d>` prints `fresh` and exits 0 on a pass from the last 24 hours, and otherwise prints `not fresh` and exits 1.
- `canary reset --dir <d>` writes `held`.

For example, from the customer's crontab:

```text
0 */6 * * * /path/to/canary check --dir <notary-dir> --credential <credential-file>
```

`<d>/canary`, mode 600, is replaced by a durable rename:

```text
hyalos.canary/1
state <passed, held or latched>
checked <unix seconds>
end
```

Anything else reads as no pass. **A 200 on the forged shape latches the state**, and no later pass clears it. Only the customer's `canary reset` does, and it also clears a damaged or lost state. The marker `<d>/canary.init` lets a check tell a lost state from a first check.

The notary opens a session only on a pass at most 24 hours old, judged before anything is spent, and judges it again at signing against the signed session time. A pass that goes stale between the two gets no attestation, and that session's number stays spent.

**One limit of the check itself.** If the directory refuses both the rename and the removal of a non-pass result, for example on a failing disk, the check exits 2 and prints that the state was not updated and the notary must be stopped. The earlier pass may be served until its 24 hours end (ADR-007 of the canary pack).

The gate in the operator's `attest/probes/two_machines.sh` guards that run and proves no independence: the operator runs it. The notary's own refusal and the audit are the checks that count.

## The link

The operator's first message is `<release> <run> <authorisation> <intent link>`. The intent link is the run's intent link's exact bytes, at most 1,024, in lowercase hex: the bytes whose SHA-256 is `run` (ADR-0152). `attest ask` takes the link and derives the run from it.

Before anything is spent, the notary hashes the link's bytes and refuses unless the hash is `run` and the bytes are an intent link, a JSON object whose `kind` is `intent` and whose `task` is a task identity. Once it has read the named authorisation, it refuses unless that `task` is the authorisation's. So a run over inputs other than those the customer authorised is refused at its first session, with no ticket spent and no session served. The notary never sees an input, only the hashes the intent link holds.

It answers one word:

| Word | Meaning |
|---|---|
| `ok` | The session is served. A new run's ticket and the session's number are already saved |
| `release` | Another release. It is compared first, so an older tool hears this |
| `task` | The intent link's hash is not the run, it is no intent link, or it names another task than the authorisation's. Nothing was spent |
| `sequence` | The notary could not save, so nothing was spent |
| `authorisation` | The identifier is unknown, unreadable, not this run's, or not the task's newest round |
| `spent` | No ticket is left for a new run |
| `canary` | The notary holds no fresh pass, so nothing was spent |

The notary checks the link and its hash before the canary, and the task against the authorisation after reading it, before the run's own authorisation, the round and the budget. An operator who sends an intent link naming the authorised task while running other inputs is served, but the audit refuses its record: either the run the notary signed is not the record's intent, or the record's task is not the ticket's. The monitor reports `task` as `NoAuthorisation`.

## The notary's signed extensions

Every attestation carries three, under the notary's one signature. A requester's own extension is refused.

| Extension | Bytes |
|---|---|
| `hyalos.run-sequence/1` | The run as 64 ASCII hex characters, then the session's sequence number as 8 big-endian bytes |
| `hyalos.ticket/1` | 144 bytes: the authorisation and the task as 64 ASCII hex characters each, then the budget, round, prior total and ticket as 4 big-endian bytes each |
| `hyalos.canary/1` | 8 bytes: the pass's unix seconds, big-endian |

## The audit

**Versions 2 to 4.** The audit needs `--guest` and `--operator-public`. It refuses unless all of these hold:

- The record, its links and the chain agree on the version, and the intent names the audited key.
- Each answer's attestation verifies under the trusted notary, for this run and position, inside the run's window, with a sequence number equal to its position.
- Every answer carries one well-formed ticket, all the same, with a budget of 1 to 100 and a ticket below the budget.
- The ticket's task is the task recomputed from the record.
- The guest replays to the same record on the in-process backend.

A pass opens with `audit passed` and states `attempt {ticket + 1} of at most {budget} under this authorisation, {prior} authorised earlier, for this exact task on this notary`.

**Versions 3 and 4** also refuse unless every answer carries exactly one canary, no later than its session and at most 24 hours before it. A pass states `provider canary: forged body refused at <YYYY-MM-DD HH:MM:SS> UTC, the oldest pass in this record, checked by the customer on this notary`.

**Version 2** refuses any attestation carrying a canary, and a pass states `not proven: this record has no provider canary`.

**Version 1.** Audited only with `--legacy-v1`. Any attestation carrying a ticket or a canary is refused. A pass opens with `legacy audit passed: no attempt budget`.

### What a pass does not prove

- The notary's independence is the customer's own.
- The model's name is the provider's claim.
- The answer's correctness is not judged.
- The log is trusted to have shown every entry under the operator's key.
- The request's hidden bytes are not shown, so the call may have used another credential or carried an added header.
- The operator may have asked the provider directly, away from the notary.
- The customer did not authorise this task again after this attestation.
- On versions 3 and 4, the canary tested one forged shape, with the customer's credential, at the time stated. It does not close the hidden API-key case: a request may still have used another credential.
  The other shapes that fit in the hidden bytes are a two-byte ending after a 106-byte credential; the operator's probe, `attest/probes/hidden_header.py`, sends all eight before a release. On 2026-12-20 the provider refused five and answered three as the approved body read intact, and every other shape cannot be formed in the pinned lengths (ADR-0161).
- On version 5, the record does not show that its inputs came from their source, or that its effect was delivered.
- On the KVM backend, a taken-over kernel may have read hardware randomness. `RDSEED` may stay reachable from the kernel on some hosts though CPUID hides it, and `RDRAND` and `RDPID` may too where the host's KVM cannot trap them (on AMD at least). Such a value cannot change a verified result: replay refuses a record whose requests, effects or result differ from what the guest gives. The host probe below shows what a host leaves reachable.

Run counts are stated `under this log key only`.

## The host probe

`task-kernel probe-host` shows which time and randomness instructions this host's KVM leaves reachable to a taken-over kernel. It prints one line for each of `RDTSC`, `RDTSCP`, `RDRAND`, `RDSEED` and `RDPID`, in that order:

```text
RDTSC blocked
RDTSCP blocked
RDRAND blocked
RDSEED reachable
RDPID blocked
```

| Exit | Meaning |
|---|---|
| 0 | Every instruction is blocked |
| 1 | At least one is reachable |
| 2 | It could not test, and standard error names the cause, such as no access to `/dev/kvm` |

Each instruction runs alone on a fresh machine with the real start state and CPUID list, then writes to the monitor's port. Reaching the port is `reachable`, and a fault first is `blocked`. Two controls run first: a `nop` must reach the port and a `ud2` must fault, or the probe exits 2 and prints no verdict.

Blocking is up to the host, so hyalOS does not claim that a taken-over kernel lacks hardware randomness on every host. A reachable instruction does not refuse a run (ADR-002 and ADR-009 of `docs/plans/hyalos-kernel-core`), since replay still refuses any result it changed. The output above is the development host's (Intel, nested KVM under WSL2) on 2026-11-24.

## The verifier

`hyalos-verify` is the customer's program for this format. [`docs/operations/verify-a-hyalos-record.md`](../docs/operations/verify-a-hyalos-record.md) is its guide.

```
hyalos-verify <record-file> <links-dir> --operator-public <file> --notary-public <file> [--guest <file>] [--legacy-v1]
hyalos-verify --version
```

`--guest` is required for every record but version 1. `--legacy-v1` is required for a version 1 record. `--version` prints the version, the source commit or `unknown`, the record versions and the profiles it reads.

| Exit | Result | Output |
|---|---|---|
| 0 | Passed | The report on standard output |
| 1 | Refused | `refused: <the first check that failed>` on standard error, and no report |
| 2 | Inconclusive | `inconclusive: <what could not be checked>` on standard error, and no report |

Each file's size is checked before it is read. A local file over its limit is refused, and a public log reply or list over its limit is inconclusive.

| Input | Limit |
|---|---|
| Transcript | 16 MiB |
| One presentation | 1 MiB |
| One link file | 64 KiB |
| Guest | 16 MiB |
| Key file | 4 KiB |
| Salt | 4 KiB |
| One public log reply | 1 MiB |
| Entries listed under one key | 10,000 |

## The provider-proof slot

An answer of version 2 or later may hold `provider_proofs`, a list of entries:

| Field | Rule |
|---|---|
| `kind` | 1 to 64 bytes of lowercase letters, digits, `.`, `-` or `/` |
| `sha256` | 64 lowercase hex characters, over the proof's bytes as the provider supplied them |

Any other field, a malformed entry, or any entry on a version 1 record is refused. The list is left out of the bytes when empty, and replay copies it unchanged.

**No kind is known, so no proof is checked and none counts as evidence.** An entry cannot change a verdict or remove a limit. The report gives only their number, as `unchecked provider proofs: {n}, which prove nothing`, and never prints a kind.

## The assumption that no provider signs its responses

As of 2026-11-22, no model provider signs its responses in a way this format can check, which is why the notary exists. On 2026-11-02 Anthropic released FlashProve, a provable-inference research prototype. It is not an API feature, so the assumption stands.

**What would reopen it:** a provider offering a verifiable proof through its API. That proof would get a known `kind` and a checker, in a new decision, and only then could it count as evidence.
