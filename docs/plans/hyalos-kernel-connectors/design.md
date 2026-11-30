# Design — hyalOS: connectors outside the kernel

Every path is relative to the repository root. Citations to "context §N" are to this pack's
[`context.md`](context.md); a `path:line` citation was opened at `a4a448e` for this design because
`context.md` does not name it. Criterion IDs are the prd's; ADR numbers are this pack's `decisions/`.

## 1. Architecture

The work splits into three time-ordered stages: **connect** (before the run, no model, no monitor),
**run** (the monitor and the kernel, no credential bytes), and **effect** (one tool, one credential,
one request). The monitor's only new duties are to read the operator's bindings, check them before
the guest loads, hold one open credential descriptor, and start one effect tool by a fixed name.

```mermaid
flowchart LR
  subgraph connect["Connect (before the run)"]
    PL["declared package list (customer)"] --> OSV["hyalos-source-osv"]
    OSV -->|"fixed-shape HTTPS (ureq)"| OSVAPI["api.osv.dev"]
    OSV --> FI["framed inputs (hyalos.inputs/2)"]
  end
  FI --> TASK["task-kernel task: identity the customer authorises"]
  subgraph run["Run (monitor: task-kernel)"]
    LIVE["live command: preflight"] --> BIND["bindings.rs: bindings file, tool path, credential open + fstat"]
    LIVE --> DECL["declared_run_as: intent link, guest, result link"]
    DECL --> MODE["Mode::Live -> Live::effect(kind, body)"]
    DECL --> ATT["attest tool (unchanged)"]
  end
  FI --> LIVE
  BF["$HOME/.config/hyalos-spike/bindings (operator)"] --> BIND
  CF["credential file (operator, 0600)"] -.->|"opened, never read"| BIND
  subgraph effect["Effect (one tool per kind, beside the monitor)"]
    GH["hyalos-effect-github (kind 0)"] -->|"HTTPS"| GHAPI["api.github.com"]
    DC["hyalos-effect-discord (kind 1)"] -->|"HTTPS"| DCAPI["discord.com webhook"]
  end
  MODE -->|"argv: destination; stdin: body; fd 3: credential"| GH
  MODE -->|"stdin: body; fd 3: credential"| DC
  DECL --> REC["record: kind, body, receipt"]
  REC --> AUD["replay / audit / verify (kind-agnostic, plus SOURCE_LIMIT line)"]
```

### Components and responsibilities

| Component | Where | Responsibility | Serves |
|---|---|---|---|
| Connector crate `hyalos-connect` | new workspace member `hyalos-os/connect/` (library plus three binaries), added to `hyalos-os/Cargo.toml:3` (context §2, "Connector tools and the credential handoff") | Shared library: read a credential from descriptor 3, build the one HTTPS agent, the two effect templates and body rules, receipt extraction, the framed-file writer. Three binaries, one per connector | S-01.1, S-01.6, S-03, S-04, S-06; ADR-001, ADR-010 |
| `hyalos-effect-github` | `hyalos-os/connect/src/bin/` | Kind `0`: posts one issue comment with the bound token | S-03.1, S-03.3, S-03.6; G3 |
| `hyalos-effect-discord` | `hyalos-os/connect/src/bin/` | Kind `1`: posts one Discord webhook message | S-04.1 to S-04.5; ADR-004 |
| `hyalos-source-osv` | `hyalos-os/connect/src/bin/` | Fetches OSV advisories for a package list and writes the framed inputs, or nothing | S-06.1 to S-06.8; ADR-005 |
| Bindings module | new `hyalos-os/monitor/src/bindings.rs` | Parses the bindings file, finds the one granted kind's binding, locates its tool beside the monitor, opens and checks its credential file | S-01.4, S-01.5, S-01.7, S-01.8, S-02.2, S-02.5, S-02.7; ADR-002, ADR-003, ADR-009 |
| `live` command | `hyalos-os/monitor/src/main.rs:778-870` (context §1, "How a live run is wired today") | Loses `<owner/repo> <issue>`; gains the `<kind | none>` argument (ADR-011), the one-kind and expected-kind checks and the bindings preflight, before the guest loads and before any chain link | S-01.4, S-02.2, S-02.6, S-02.8, S-03.2 |
| `Live` and `run_tool` | `hyalos-os/monitor/src/live.rs:111-129`, `live.rs:186-238`, `live.rs:338-381` (context §2, §3) | `Live::notify` and its `gh` call are removed; `Live::effect` starts the bound tool through a generalised `run_tool` that also hands descriptor 3 | S-01.1, S-01.2, S-03.5; NFR Performance |
| `Mode::effect` | `hyalos-os/monitor/src/main.rs:98-113` (context §2) | The live arm passes `kind` to `Live::effect` | S-02.1 |
| Contract and record kinds | `hyalos-os/audit/src/record.rs:12-17`, `hyalos-os/audit/src/contract.rs:31-32` (context §2) | `CHAT = 1` beside `NOTIFY = 0`; `KINDS = [NOTIFY, CHAT]` | S-05.1, S-05.4 |
| Generator | `hyalos-os/generate/generate.py:29`, `:152-196`, `:245-303` (context §2) | Kind table names group and method and uses both; one class per group | S-05.2, S-05.3 |
| `EFFECTS.md` | new `hyalos-os/EFFECTS.md` | Each kind's meaning, outside the pinned `hyalos.abi/2` | S-05.6; ADR-006 |
| Audit report | `hyalos-os/audit/src/report.rs:11`, `report.rs:108` (context §2) | One new `SOURCE_LIMIT` line on every version 5 pass | S-07.1, S-07.2; ADR-007 |
| Advisories task | new `hyalos-os/tasks/advisories/` | Contract, script, generated SDK, package list | S-09; ADR-005 |
| Evidence | new `hyalos-os/evidence/advisories/` | The live record, its data, presentations, keys and audit report | S-10.2, S-10.3; M1 |
| Outsider ADR | new `docs/adr/0147-*.md` and its row in `docs/adr/README.md` | The hyalOS outsider rule | S-08; ADR-008 |
| Probe scripts | `hyalos-os/attest/probes/one_process.sh:74`, `:246-247`; `two_machines.sh:83` (context §2) | Check the bindings file instead of `gh auth status`; call `live` without `<owner/repo> <issue>` | S-03.5; M2 |

**What stays untouched.** Replay's `sent`, `pre_effect` and `Grants::legacy`
(`hyalos-os/audit/src/replay.rs:71`, `:120`, `:226`), the machine runner's effect channel, the
verifier, `attest`, and the `hyalos.abi/2` section of `hyalos-os/ABI.md` all stay as they are
(context §2). They read effects by kind only, so kind `1` needs no change there (S-05.5, S-05.7,
M5).

### Where trust sits

- The monitor opens each credential file with the standard library's default close-on-exec flag,
  checks it with `fstat` on the open descriptor, and never calls `read` on it (S-01.2, S-01.8;
  ADR-001). Because the descriptor is close-on-exec, the machine runner (started with only its
  channel, `hyalos-os/monitor/src/runner.rs:501-512`) and every `attest` call inherit nothing; only
  the effect tool receives it, duplicated onto descriptor 3 in that one child (S-01.1, S-01.4).
- Passing descriptor 3 takes `pre_exec`, which has no safe form; it lives in
  `hyalos-os/monitor/src/live.rs`, already on `UNSAFE_FILES` (`crates/xtask/src/hyalos.rs:16-39`,
  context §1). The tools read descriptor 3 by opening `/proc/self/fd/3` with the safe `fs` API, so
  no file in `hyalos-os/connect/` needs `unsafe` and none joins the list.
- Tools are found only as fixed names in the monitor's own executable directory (ADR-009). The
  environment of every tool is cleared, so no setting reaches it (S-01.6).
- Templates and body rules are in the tool, which is the last code before the network; the monitor
  checks only the receipt's shape on the way back.

### Line budget

hyalOS has 1,552 lines left (context §1, "Line budget"). The estimate below counts non-test code
only, by `cargo xtask lines` rules (`crates/xtask/src/hyalos.rs:44-52`).

| Part | Estimated lines |
|---|---|
| `connect` library: descriptor read, agent, templates, body rules, receipts, frame writer | 190 |
| `hyalos-effect-github` | 60 |
| `hyalos-effect-discord` | 60 |
| `hyalos-source-osv`: list parse, two request shapes, reply parse, records, atomic write | 230 |
| `monitor/src/bindings.rs` | 120 |
| `live.rs`: `Live::effect`, `run_tool` generalised, `pre_exec`; less `Live::notify` (about 45) | 50 net |
| `main.rs`: `live` usage, stub form, preflight call, one-kind check | 30 net |
| `audit`: `CHAT`, `KINDS`, `SOURCE_LIMIT` | 6 |
| Hardening rules of §2.16 (dumpable, `O_PATH` tool, `fstat` checks, id and URL forms, `close_range`, core limit) | 90 |
| **Total** | **about 836**, leaving about 715 |

The parts above estimate the code; `plan.md`'s per-slice shares partition the same 836 lines by slice and govern each slice's stop condition.

`generate.py` is Python and not counted (context §1). Each slice runs `cargo xtask lines` and
stops if its running total passes this estimate by more than 50% (see Risks R1).

## 2. Contracts

### 2.1 The `live` command (changed)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `live <guest> <inputs> <record> <kind>` (real run, six argv entries with the program name; `<kind>` is a kind's number or `none`) and `live <guest> <inputs> <record> stub <seed>` (stub run) (ADR-011) | The guest; framed inputs whose record 0 is the contract; a fresh record path. For a real run: `HYALOS_KERNEL`, the notary settings (unchanged, `live.rs:73-79`) and the bindings file (§2.2) | As today: `committed: …`, `ok: …`, then `sent: <receipt>` per effect (`hyalos-os/monitor/src/main.rs:858-868`) | Every error is printed `refused: <message>` (`hyalos-os/monitor/src/main.rs:1035`). New fixed messages, each before the guest loads and before any chain link, in this order after the record-fresh check and before the runner-usable check, so each can be tested on a host without KVM, provided `HYALOS_KERNEL` names a readable stand-in file (`load_backend`, `main.rs:730-741`): `a live run may grant at most one effect kind`; `the contract does not grant exactly the expected effect kind` (a real run whose `may_touch` is neither `[<kind>]`, nor `[]` with `<kind>` `none`; ADR-011); `the bindings file is not usable`; `effect kind <k> has no binding`; `effect kind <k>'s tool is not installed beside the monitor`; `effect kind <k>'s credential file is not usable`. A real run has six arguments and a stub run seven (today's check accepts only seven, `main.rs:781`); any other count prints the new usage `usage: live <guest> <inputs> <record> <kind | none | stub <seed>>`. The bindings preflight runs only for a real run, and reads `$HOME` only when the contract grants a kind (a stub run reads no bindings and no `HOME` for them, whatever the contract grants); a missing `HOME` there is refused `no home` at that point, before the runner check. A run granting no kind reads no `HOME` before the runner check, so its `no home` refusal stays where it is today (`main.rs:831`) | A real run on the process backend is still refused (`main.rs:786-793`). A stub run reads no bindings and performs no real effect (S-02.6). The more-than-one-kind check applies to stub and real runs alike, since it reads only the contract (S-01.4; ADR-003). A message names at most a kind's number, never a path, a destination or a credential byte (S-01.3, S-01.5, S-02.2) |

Serves S-01.4, S-01.5, S-01.7, S-01.8, S-02.2, S-02.5, S-02.6, S-03.2; ADR-002, ADR-003, ADR-009.
The stub form `stub <seed>` keeps today's two positional words (answer to DR2, design checkpoint 2026-11-30).

### 2.2 The bindings file (new)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `$HOME/.config/hyalos-spike/bindings` | Written by the operator, beside `ledger-key.pem` and `anthropic.key` (`hyalos-os/monitor/src/ledger.rs:45`, `hyalos-os/attest/src/main.rs:174-180`) | One line per binding: `<kind> <destination> <credential path>`, fields separated by one space, each line ended by `\n` | The whole file is unusable when: it cannot be read; it passes 4,096 bytes; a line has other than three fields; `<kind>` is not canonical decimal or not in the audit's `KINDS`; a kind appears twice; a destination does not match its kind's form; a credential path is not absolute or holds a space; the file is empty or does not end in `\n`; the file is not a regular file, or its mode has any group or other write bit (`0o022`), since it chooses destinations (answer to DR3, design checkpoint 2026-11-30) | Kind `0`'s destination is `<owner>/<repo>#<issue>`, with `owner/repo` drawn from today's character set (`hyalos-os/monitor/src/live.rs`, `Live::new`: ASCII alphanumerics and `-_./`), narrowed by §2.16 A6, which governs, and `issue` a decimal greater than 0. Kind `1`'s destination is the fixed word `discord`: the webhook URL is the credential (ADR-004), so the credential file names the channel. The file names a credential's path and never its bytes (S-02.7). It is read only by a real run whose contract grants a kind. Such a run parses the whole file, so any malformed line makes it unusable, and only the granted kind's credential file is opened (S-02.5.e1); ADR-011's "only that kind's binding is read" means only that kind's binding is used (ADR-013) |

Serves S-02.1, S-02.4, S-02.5, S-02.7; ADR-002, ADR-011, ADR-013.

### 2.3 Bindings preflight, `bindings::prepare` (new)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `bindings::prepare(contract, home, exe_dir)` | The parsed contract; `$HOME`; the directory of `std::env::current_exe()` | `None` when `may_touch` is empty. Otherwise an `EffectTool { kind, program, args, credential: File }` | The four fixed messages of §2.1 that follow the expected-kind check (the one-kind and expected-kind checks are made by `live` itself, from the contract and its `<kind>` argument, before `prepare` is called; ADR-011). "Not usable" for a credential file means: cannot be opened; opened file is not a regular file (opened with `O_NOFOLLOW`, then `fstat`); size 0; any of the mode bits `0o077` set. "Not installed" means: no file of the fixed name in `exe_dir`, or no execute bit | Never calls `read` on the credential. The `File` is close-on-exec. The program path is `exe_dir` joined with the kind's fixed name (`hyalos-effect-github` for `0`, `hyalos-effect-discord` for `1`); no environment variable, setting or `PATH` lookup takes part (S-01.7; ADR-009). Only under `#[cfg(test)]` or the `test-switches` feature may a test set the directory the tool is taken from, as `notify_program` does today (`live.rs:125-128`); a release build has neither, which the `release_switches` test holds (ADR-009) |

Serves S-01.2, S-01.4, S-01.5, S-01.7, S-01.8, S-02.2, S-02.5; ADR-001, ADR-002, ADR-009.

### 2.4 `Live` and `Live::effect` (changed)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `Live::new(attest, contract, effect: Option<EffectTool>)` | As today, less `repo` and `issue`, plus the prepared tool | `Live` | none new | `repo`, `issue` and `notify_program` are removed (`live.rs:111-129`) |
| `Live::effect(kind, body)` | The kind the guest sent (already checked by `pre_effect` against `may_touch`, `hyalos-os/audit/src/replay.rs:226`) and the body | The receipt, recorded unchanged by `Host::effect` (context §3, "Record the body, replay checks it") | `EffectFailed` when: no tool is prepared or `kind` is not the prepared kind; the tool cannot start, exits non-zero, passes `TOOL_LIMIT` or writes more than `MAX_SAID`; the receipt is not of its kind's shape (kind `0`: one line in exactly the form §2.16 A9 gives for the bound destination, at most 512 bytes; kind `1`: `discord:` then 1 to 20 ASCII digits) | The monitor writes the body to the tool's standard input and nothing else. The credential `File` is dropped once the tool has been started and waited for, so it is held from preflight, across the guest's run, until the effect's tool has been waited for (cold read round 1). The tool is started at most once per run (`MAX_EFFECTS` 1) |
| `Mode::effect`, live arm | `kind`, `body` | `live.effect(kind, body)` | as above | `Record`, `Forced` and `Replay` arms unchanged (`main.rs:98-113`) |

Serves S-01.1, S-01.2, S-02.1, S-03.1, S-04.1, S-04.4; NFR Performance and Reliability.

### 2.5 `run_tool` (changed)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `run_tool(command, stdin, credential: Option<&File>, failed: Reason)` | A prepared `Command`; the bytes for standard input; an optional descriptor to hand as descriptor 3; the reason for any failure | `(succeeded, said)` as today | `Err(failed)` wherever today's code returns `ModelUnavailable` | `attest` calls pass `None` and `ModelUnavailable`, so their behaviour is unchanged (`live.rs:310-315`). Process group, piped stdin and stdout, null stderr, `TOOL_LIMIT` 35 s and `MAX_SAID` 64 KiB are kept (`live.rs:188-238`, context §3). With a credential, a `pre_exec` closure calls `dup2(fd, 3)`, or, when `fd` is already 3, clears its close-on-exec flag with `fcntl`; both are async-signal-safe. The effect tool's `Command` is built with `env_clear()` |

Serves S-01.1, S-01.6; NFR Performance ("a tool failure maps to `EffectFailed`").

### 2.6 Effect tool process interface (new, both kinds)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos-effect-<name> [destination args]` (kind `0`: two arguments, `<owner/repo> <issue>`; kind `1`: none) | Descriptor 3: the credential file. Standard input: the body, at most `MAX_BODY` 65,536 bytes (`hyalos-os/audit/src/record.rs:12-17`). Arguments: the destination only (kind `0`); none (kind `1`). Environment: empty, and never read, except that a build with `hyalos-connect`'s `test-switches` feature reads the base-URL override of §2.16 B2 | Exit 0 and one line on standard output: the receipt | Exit 1 and nothing on standard output for any failure. The tool prints no reply text, no URL, no token and no body; standard error is unused | The credential is read only from `/proc/self/fd/3`; a credential longer than 4,096 bytes is a failure and is never truncated (A11), with one trailing `\n` trimmed (S-01.8), and must then be non-empty ASCII graphic. With no descriptor 3, the tool fails before any request, whatever its environment holds (S-01.6). Body rules and the template are checked before any connection is opened. At most one request; no retry; redirects off (ureq `redirects(0)`) and any status other than the one expected is a failure; request timeout 30 s, under the monitor's 35-second `TOOL_LIMIT` (ADR-010; S-03.6, S-04.4) |

Serves S-01.1, S-01.3, S-01.6, S-03.6, S-04.4, S-04.5; ADR-001, ADR-010.

### 2.7 Kind `0`, `hyalos-effect-github` (new; replaces `gh`)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos-effect-github <owner/repo> <issue>` | Descriptor 3: a fine-grained token. Body on stdin | Receipt: the reply's `html_url`, which must be exactly the form §2.16 A9 gives | Failure (exit 1, nothing sent) when the body is not UTF-8 or contains the fence `~~~~` (`live.rs:21`); when the destination does not match §2.2. Failure after the one request when the status is not 201, the reply is not JSON, or `html_url` is missing or of another form (S-03.6) | The comment text is today's, byte for byte: `Digest sent by one bounded task on the hyalOS kernel spike.` then a blank line, then the `~~~~text` fence, the body, and the closing `~~~~` line (`live.rs:338-347`; S-03.1). One `POST https://api.github.com/repos/<owner>/<repo>/issues/<issue>/comments` with JSON `{"body": <comment>}`, headers `Authorization: Bearer <token>`, `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28` and a fixed `User-Agent` |

Serves S-03.1, S-03.3, S-03.5, S-03.6; G3.

### 2.8 Kind `1`, `hyalos-effect-discord` (new)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos-effect-discord` | Descriptor 3: the webhook URL. Body on stdin | Receipt `discord:<id>`, `id` taken from the reply's `id` field, digits only (S-04.1) | Failure before any request when: the body is not UTF-8 (S-04.3); it contains three consecutive backticks (the code-block fence; S-04.2.e1); the whole message passes 2,000 characters (S-04.2.e3); the URL is not exactly `https://discord.com/api/webhooks/<digits>/<[A-Za-z0-9_-]+>` (§2.16 A10). Failure after the one request when the status is not 200, the reply is not JSON, or `id` is missing or not 1 to 20 digits (S-04.4) | Message content: the fixed header line `Summary sent by one bounded task on hyalOS.`, a blank line, three backticks then `text`, the body, and three backticks on their own line. Characters are counted as Unicode scalar values (risk R2). One `POST <url>?wait=true` with JSON `{"content": <message>, "allowed_mentions": {"parse": []}, "flags": 4}` (ADR-004 for `allowed_mentions`; §2.16 A10 for `flags` and the URL form). No other reply field and no part of the URL is kept or printed (S-04.5) |

Serves S-04.1 to S-04.5; ADR-004.

### 2.9 `hyalos-source-osv` (new)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos-source-osv <packages> <out> <whole-file>...` | `<packages>`: the customer's list, one entry per line, `<ecosystem> <name> <version>` separated by one space, OSV ecosystem names (S-06.8); each field is 1 to 128 bytes of `[A-Za-z0-9._+:/@-]`, and any other line is malformed. `<whole-file>...`: records written first and whole, in order, as `frame` does (`hyalos-os/monitor/src/inputs.rs:75`, `frame`): the contract, then its code records | Exit 0: `<out>` written as `hyalos.inputs/2` (`inputs.rs:75`, `frame`): the whole files, then one data record per (declared entry, advisory) pair (§2.10, ADR-012). Exit 2: the fetch yields zero data records, that is OSV reports no advisory for every entry; no file (S-06.7). An entry with no advisory adds no record. Exit 1: failure; no file | Exit 1, no file, no reply text echoed, when: the list or a whole file cannot be read or is malformed; `<out>` or `<out>.pending` already exists; a request fails, times out (35 s per request, S-06.6), redirects, or returns another status; a reply passes 1 MiB, is not JSON of the expected shape, or carries a `next_page_token`; the batch reply lists more than 200 distinct ids, or the data records (pairs) would pass 200 (A8; `QUESTION_CEILING`); the result would pass 4,096 records or a record would pass 16,777,216 bytes (`inputs.rs`, `MAX_RECORDS`; `kvm.rs:323`, `RECORD_MAX`) | No model, no guest, no monitor (S-06.1). Requests carry only declared package data (S-06.4): one `POST https://api.osv.dev/v1/querybatch` with the list, then one `GET https://api.osv.dev/v1/vulns/<id>` per distinct id (assumption in prd, probed in S-10.1). OSV takes no credential; if the probe shows one is needed, the tool reads it from descriptor 3 as §2.6 does (S-06.4; stop condition). The file is written to `<out>.pending`, synced and published without replacing as A14 gives, and a `<out>.pending` this run created is removed on every failure (A14; one that already existed is left and refused), so no partial file survives (S-06.3). Output is a pure function of the list, the whole files and the replies (S-06.2) |

Serves S-06.1 to S-06.8; G5; ADR-005, ADR-010.

### 2.10 Advisory data record (new)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| One input record per (declared entry, advisory) pair (ADR-012) | An OSV advisory and the entry that matched it | UTF-8 bytes `<id>\t<ecosystem>\t<name>\t<version>\t<severity>\t<summary>`, no trailing newline | An advisory with no `id` is a reply of the wrong shape (§2.9) | `<severity>` is the advisory's `database_specific.severity` when it is a string, otherwise `-`; the S-10.1 OSV probe confirms the field is present on the declared list's advisories (answer to DR4, design checkpoint 2026-11-30). `<summary>` is the advisory's `summary`, or `-` when absent. In every field, each tab, carriage return and newline becomes one space. Records are ordered by the list's entry order, then by `id` in byte order, so two runs on the same replies agree (S-06.2). The package and version are in every record, so the customer sees them in what they authorise (S-06.8) |

Serves S-06.2, S-06.8, S-09.3.

### 2.11 Effect kinds in the contract, the audit and the SDK (changed)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `record::CHAT` | — | `pub const CHAT: i32 = 1` beside `NOTIFY` (`record.rs:17`) | — | `EffectRecord` unchanged (`record.rs:115-119`) |
| `contract::KINDS` | — | `[NOTIFY, CHAT]` (`contract.rs:32`) | A kind outside it, or kinds not strictly ascending, is no contract (`contract.rs:118-132`) | The contract keeps its six keys (S-02.3). `[0,1]` still parses (ADR-003); `live` refuses it (§2.1) |
| Generator `KINDS` | — | `{0: ("notify", "team"), 1: ("chat", "post")}` (`generate.py:29`) | `parse` refuses a kind not in it, as today | Both values are used: one class `_<Group>` per group present (group name with its first letter upper-cased), each holding its kinds' methods, then `task.<group> = _<Group>()` after `task.ask`, in kind order. For a contract granting kind `0` only, the output is today's bytes, so the triage SDK passes `--check` unchanged (S-05.3; context §2, `generate.py:245-252`, `:281-303`). `hyalos-os/monitor/tests/generate.rs:89` learns `chat` as a public member |
| SDK method `task.chat.post(body)` | `body` bytes | `_hyalos.effect(1, bytes(body))` | as kind `0` | S-05.2 |
| Corpus | `hyalos-os/tasks/corpus/good/`, `bad/` | New files for kind `1` (granting `[1]`), two kinds (`[0,1]`, which parses; ADR-003), unordered kinds (`[1,0]`) and an unknown kind (`[2]`), each placed and named under the corpus twin rule (`hyalos-os/monitor/src/contract_tests.rs:627-749`, where a file's field is its name without its last `-` segment and each field has one good file): `PATHS` gains two rows that both map to the path `may_touch`, one field for `[1]` and its two bad twins `[1,0]` and `[2]` (each one path from `[1]`), and one field for `[0,1]`, which has no bad twin; every good file is one path apart from `base`; every bad file other than `not-canonical` and `unknown-field` has exactly one good twin of the same field, one path apart. A case the rule cannot hold is a unit test in `contract_tests.rs` instead of a corpus file; a seventh key naming a destination is such a case, and `bad/unknown-field` already covers an unknown key (S-02.3.e1; panel PF1, 2026-11-30) | Both parsers must agree (`hyalos-os/monitor/src/contract_tests.rs:593-625`), and the twin test `capsules_3_1_every_bad_corpus_file_has_a_good_twin` passes | S-05.1 |

Serves S-05.1 to S-05.5, S-05.7, S-02.3; ADR-006.

### 2.12 `hyalos-os/EFFECTS.md` (new)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos-os/EFFECTS.md` | — | One row per kind: number, SDK group and method, tool name, binding destination form, credential, body rules, template, request, receipt form, failures. Kinds `0` and `1` from §2.7 and §2.8 | A structural test fails when the kinds it lists differ from `contract::KINDS` | `hyalos-os/ABI.md`'s `hyalos.abi/2` section and its pinned digest (`hyalos-os/monitor/src/abi_tests.rs:12-24`) do not change (S-05.6; ADR-006) |

### 2.13 Audit report line (changed)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `report::SOURCE_LIMIT` | A passing audit with `version >= 5` | One line pushed after `RUNTIME_LIMIT` (`report.rs:108`): `not proven: the record does not show that its inputs came from their source, or that its effect was delivered` | — | Exactly once, last, on every version 5 pass; no other line moves (S-07.2). Versions 1 to 4 are unchanged (S-07.2.e1). The golden version 5 reports (`hyalos-os/audit/tests/golden/v5/*.report`) and the verifier's pinned text (`hyalos-os/verify/tests/cli.rs:209-260`) are regenerated, differing only by this line (S-07.1.e2; ADR-007) |

### 2.14 The advisories task (new)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos-os/tasks/advisories/contract` | — | Canonical contract bytes, no trailing newline, as `tasks/triage/contract`: one schema `priority`, type `choice`, choices `patch-now`, `patch-this-week`, `track`, with a `prompt` of at most 512 bytes (`MAX_PROMPT`, `hyalos-os/audit/src/contract.rs:30`) that says what each choice means, fixed before the measuring run (choice characters allow `-`, `hyalos-os/audit/src/contract.rs:291`); `may_touch` `[1]`; `code` 2; `questions` equal to `accepts.records`; `returns` 4,096 | `InputLimit` before the guest loads for inputs outside `accepts` (S-09.4) | `accepts` is derived from the committed real fetch `hyalos-os/tasks/advisories/fetched.input` by `hyalos-os/tasks/advisories/measure-accepts.sh <input>`: `records` is its data-record count, `record_bytes` its largest record and `bytes` its total, with no headroom, after the guest is shown to finish on it (§2.16 B7) (S-09.1; slice gate PV11, 2026-11-30). A `task-kernel` test is the independent oracle: that input is accepted under the committed contract, and the same input with one record more than `accepts.records` is refused `InputLimit`. `accepts.records` is at most 200, since one question is asked per data record (pair, ADR-012) and `QUESTION_CEILING` is 200 (`contract.rs`) |
| `hyalos-os/tasks/advisories/sdk.py` | the contract | Generated, `--check` passes (S-09.2) | — | Exposes `task.ask.priority` and `task.chat.post` only |
| `hyalos-os/tasks/advisories/script.py` | Data records of §2.10 | Asks each record one `priority` question; sends one body through `task.chat.post`: one line per choice with its count, then a `patch-now ids:` line and each `patch-now` advisory id once, one per line; ends with `task.finish` | A body that would not fit is cut at a line boundary, ending with a fixed `...truncated` line, so the body stays at most 1,800 characters (under §2.8's 2,000 with the template) | Exactly one effect per run (S-09.3) |
| `hyalos-os/tasks/advisories/packages` | — | The declared list for the committed live run (§2.9 form) | — | A few crates pinned at older versions with known advisories, Slice 4's declared list, copied byte for byte, and checked against the measured fetch so it yields between 1 and 200 data records (pairs, ADR-012) (answer to DR5, design checkpoint 2026-11-30) |

Serves S-09.1 to S-09.4; ADR-005.

### 2.15 Evidence, ADR and probe scripts (new or changed)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| `hyalos-os/evidence/advisories/` | The developer's live run (S-10.2) | The record, its `.salt`, its `.attest` presentations, the framed inputs, the package list, the notary's public key as `notary public` prints it, the operator's public key, the audit report, the run's chain links under `ledger/`, and a note that the developer held operator and customer roles | — | No credential and no part of the webhook URL in any file (M3) |
| `docs/adr/0147-*.md` and its row in `docs/adr/README.md` | `docs/adr/0000-template.md` | The hyalOS outsider rule (ADR-008): the task's author is gated, its inputs' writers are not; names ADR-0103 and why its gate does not carry over; states what this pack enforces | — | ADR-0103 unedited (S-08.3). The number is the next free one, 0147 at `a4a448e` (context §1, "Conventions") |
| `hyalos-os/attest/probes/one_process.sh`, `two_machines.sh` | — | `gh auth status` replaced by a check that the bindings file exists; `hyalos-connect`'s binaries built into the same private target directory as the monitor, so the tools sit beside it; `live` called as §2.1 | — | No `gh` in hyalOS non-test Rust (S-03.5; M2) |

Serves S-08.1 to S-08.3, S-10.2, S-10.3, S-03.5; M1, M2, M3, M7.

### 2.16 Hardening rules from the adversarial read and the review panel (mandatory on §2.1 to §2.15)

An adversarial security read of this design on 2026-11-30 found 20 problems (A1 to A20). Each rule below is part of the contract of the section it names and is held by a test or a stop condition.

| Id | Section | Rule |
|---|---|---|
| A1 | §2.3, §2.5 | Before `live` opens any credential file, the monitor calls `prctl(PR_SET_DUMPABLE, 0)` (in `live.rs`, already on `UNSAFE_FILES`), so no same-user process, `attest` and `openssl` included, can open `/proc/<monitor>/fd/<n>` (prd S-01.9). A test's stand-in `attest` tries to open every `/proc/$PPID/fd/*` during a granting run and must fail on the credential's descriptor |
| A2 | §2.1 | The operator names the expected kind on every real run; see ADR-011. A task can no longer choose between the operator's standing destinations |
| A3 | §2.5 | The effect tool's `pre_exec` also sets `RLIMIT_CORE` to zero, as the runner does (`hyalos-os/monitor/src/runner.rs:811-824`, ADR-0144) |
| A4 | §2.3 | A tool or tool directory that fails the mode or owner rule is refused with the same fixed message as a missing tool, `effect kind <k>'s tool is not installed beside the monitor`. Preflight opens the tool with `O_PATH | O_NOFOLLOW`, refuses a symlink with the same message, refuses it when the tool or its directory has any `0o022` mode bit or an owner other than the effective user or root, and the monitor later executes it by that path; since only its owner (the operator, or root) can write the tool or rename into its directory, no other user can swap it between check and use. It is not executed through `/proc/self/fd/<n>`, which A13's `close_range` would close (slice gate PV4, 2026-11-30) |
| A5 | §2.2 | The bindings file is opened with `O_NOFOLLOW`, checked by `fstat` on that descriptor (regular file, owner the effective user, no `0o022` bit) and read from the same descriptor; its directory is refused under the same mode and owner rule |
| A6 | §2.2, §2.7 | Kind `0`'s destination has exactly one `/`; the owner matches `[A-Za-z0-9-]+`, the repository `[A-Za-z0-9._-]+` and is neither `.` nor `..`; the issue is a decimal greater than 0 with no leading zero |
| A7 | §2.9, §2.10 | An OSV id matches `[A-Za-z0-9._:-]{1,64}`, and a `GET` reply whose `id` differs from the requested id is a failure; ids enter no URL or record otherwise |
| A8 | §2.9 | The connector also fails when the data records (pairs, ADR-012) would pass 200, a count the batch reply already gives, so it checks right after that reply and before any `GET`. The batch reply must have exactly one result per declared entry; when its distinct ids pass 200, the connector fails before any `GET` |
| A9 | §2.4 | Kind `0`'s receipt must be exactly `https://github.com/<owner>/<repo>/issues/<issue>#issuecomment-<digits>` or `https://github.com/<owner>/<repo>/pull/<issue>#issuecomment-<digits>` (GitHub answers with `/pull/` when the bound number is a pull request), for the bound destination, with owner and repo compared ASCII case-insensitively (GitHub answers with the repository's own casing) and the issue number exactly; the tool applies the same check, which it can compute from its arguments |
| A10 | §2.8 | The Discord request also sends `"flags": 4` (no embeds); the credential must match `https://discord.com/api/webhooks/<digits>/<[A-Za-z0-9_-]+>` exactly, with nothing after it |
| A11 | §2.6 | A credential longer than 4,096 bytes, after trimming one newline, is a failure before any request; it is never truncated |
| A12 | §2.6 | The tool first checks that descriptor 3 is a regular file (`fs::metadata("/proc/self/fd/3")`) and reads it before opening anything else; a pipe, socket or missing descriptor is a failure. Tests close descriptor 3 in children that must not have it |
| A13 | §2.5 | After the `dup2`, `pre_exec` closes every descriptor from 4 up (`close_range`), as the runner does (`runner.rs:799-809`) |
| A14 | §2.9 | `<out>.pending` is created with `create_new`; the file is published with `fs::hard_link` to `<out>` then removing `<out>.pending`, which std offers with no `unsafe`; the tool removes only a `.pending` it created |
| A15 | §6 | The dry-run search for M3 looks for the whole URL, its token segment and its webhook id, and for the GitHub token and the provider key, each on its own |
| A16 | §2.3, §2.4 | No `Debug` derive or impl on `EffectTool`, on `Live`, or on anything that holds the credential `File` or a destination |
| A17 | §2.7, §2.8 | A body holding U+202A to U+202E, U+2066 to U+2069, or a C0 control other than `\n` and `\t`, is refused before any request |
| A18 | §2.6, prd Observability | Kind `0` takes two arguments. Every tool failure prints nothing and is `EffectFailed` in the monitor |
| A19 | §6 release | The release test copies the monitor alone into a temporary directory, so no tool sits beside it |
| A20 | §2.9 | `RECORD_MAX` is at `hyalos-os/monitor/src/kvm.rs:323` (corrected above) |
| B1 | §2.7, §2.8 | The GitHub and Discord tools read at most 1 MiB of reply, as the OSV connector does; a longer reply is a failure (panel PT5) |
| B2 | §2.6, §6 | The connector binaries' base URL can be overridden only in a build with `hyalos-connect`'s own `test-switches` feature, which the binary tests turn on to reach the `127.0.0.1` responder; the tool first checks the credential's form (A10 for kind `1`), then replaces only the origin with the override; a release build has no override, held by a release test as `release_switches` does for the monitor (panel PT1): the built binaries hold no trace of the variable's name, and the library's origin function takes the environment lookup as a parameter (each binary passes `std::env::var`), so a test passes a lookup that answers the variable without writing the process environment, which edition 2024 makes `unsafe`; built without the feature, it returns the fixed origin without calling the lookup, and the variable's name exists only under `cfg(feature = "test-switches")`; no test reaches a real host (DL9). OSV takes no credential, so for `hyalos-source-osv` the override replaces the origin with no form check |
| B3 | §2.15 | `operator.pub` in the evidence is derived from the run's own `ledger-key.pem` with `openssl pkey -pubout` after the run, never read from the chain links it verifies (panel PT2; the derivation is the one `hyalos-os/monitor/src/ledger.rs:71` makes; `docs/operations/verify-a-hyalos-record.md:62` requires the key to come by a separate channel) |
| B4 | §2.3, §6 | S-01.2 is proven by a stand-in tool that reads `/proc/self/fdinfo/3` before reading the descriptor and fails unless its `pos` is `0`, since a `dup2`'d descriptor shares its file offset with the monitor's; and by a check that `bindings.rs` and `live.rs` call no `read`, `read_to_string` or `io::copy` on the credential `File` (panel PV2) |
| B5 | §6 | The S-06.1.e1 oracle is hand-written: the expected data records for one recorded advisory are written out in the test, not produced by the connector (panel PV3) |
| B6 | §6 | Every KVM unit test takes its backend from `kvm_backend` (`hyalos-os/monitor/src/profile_tests.rs:93`), the `pub(crate)` wrapper of the private gate `gated_kvm_backend` (`:103-131`), which panics under `HYALOS_REQUIRE_KVM`. An integration test, which cannot reach it, gates through a `machine_gate` as `hyalos-os/monitor/tests/release_switches.rs:90-108` does, which also fails under `HYALOS_REQUIRE_KVM`. Either way a KVM test cannot pass by returning early (panel PV4; cold read round 3) |
| B7 | §2.14 | Before `accepts` is fixed, `measure-accepts.sh` runs the guest once on `fetched.input` with the stand-in model under a measuring contract whose `accepts` is the ceiling (`records` 200, `record_bytes` and `bytes` 16,777,216, as `Contract::accepts` allows; `contract.rs:162-173`), so the gate cannot refuse the run that sets it, through a new ignored test in the pattern of `capsules_make_accepts_search` that calls `execute_as` with `Mode::Record`, the path the `run` command takes (`hyalos-os/monitor/src/main.rs:751-777`), as `capsules_make_accepts_search` does, and exits non-zero unless that run finishes; the run must finish with a result and its effect within `hyalos.profile/2`, 200,000,000 fuel and 4 MiB (ADR-0139); `accepts` then equals the measured values, with no headroom; the committed live run (S-10.2) uses this same committed `fetched.input`, never a fresh fetch, so it cannot pass `accepts` (panel PF3, PV8, PT7) |


## 3. Domain model

Core types and operator files this work adds or changes. Names follow the glossary in
`context.md` §5 (binding, effect kind, contract, framed inputs, input record, record, receipt).

```mermaid
erDiagram
  BINDINGS_FILE ||--|{ BINDING : "holds"
  BINDING }o--|| EFFECT_KIND : "binds"
  BINDING ||--|| CREDENTIAL_FILE : "names the path of"
  CONTRACT }o--o{ EFFECT_KIND : "may_touch grants"
  EFFECT_KIND ||--|| EFFECT_TOOL : "has one fixed-name"
  RECORD ||--o| EFFECT_RECORD : "holds at most one"
  EFFECT_RECORD }o--|| EFFECT_KIND : "names"
  PACKAGE_LIST ||--|{ PACKAGE_ENTRY : "declares"
  PACKAGE_ENTRY ||--o{ ADVISORY_RECORD : "yields"
  FRAMED_INPUTS ||--|| CONTRACT : "record 0 is"
  FRAMED_INPUTS ||--|{ INPUT_RECORD : "frames"
  ADVISORY_RECORD ||--|| INPUT_RECORD : "is a data"
  BINDINGS_FILE {
    string path "HOME/.config/hyalos-spike/bindings"
  }
  BINDING {
    int kind
    string destination
    string credential_path
  }
  EFFECT_KIND {
    int number "0 notify, 1 chat"
    string sdk_group
    string sdk_method
  }
  EFFECT_TOOL {
    string name "hyalos-effect-github or hyalos-effect-discord"
  }
  EFFECT_RECORD {
    int kind
    string body_hex
    string receipt
  }
  PACKAGE_ENTRY {
    string ecosystem
    string name
    string version
  }
  ADVISORY_RECORD {
    string id
    string ecosystem
    string name
    string version
    string severity
    string summary
  }
```

The bindings file and package list are never input records and never in a record. Only the
advisory records, the contract and the code records are framed (S-06.8, S-02.4).

## 4. State machines

### Live run

The `live` command's lifecycle, from arguments to the result link. The states before `Declared`
write nothing; the intent link is the first write (context §1, "How a live run is wired today").

```mermaid
stateDiagram-v2
  [*] --> Arguments
  Arguments --> Refused: wrong count
  Arguments --> Preflight: guest, inputs, contract read
  Preflight --> Refused: BadContract, more than one kind, not the expected kind, record in use, runner unusable
  Preflight --> Bound: real run; bindings, tool and credential usable
  Preflight --> Refused: no home, bindings unusable, kind unbound, tool missing, credential unusable
  Preflight --> Declared: stub run, or real run granting no kind
  Bound --> Declared: intent link written
  Declared --> Ended: no notary (NotaryUnreachable, as today)
  Declared --> Running: guest loads
  Running --> Effecting: guest sends a granted kind
  Running --> Ended: finish, or a refusal
  Effecting --> Running: receipt recorded
  Effecting --> Ended: EffectFailed
  Ended --> Resulted: result link written
  Resulted --> [*]
  Refused --> [*]
```

Illegal transitions:

- Refused → Declared: a run refused in preflight never writes a chain link (S-01.5, S-02.2).
- Preflight → Running without Declared: the guest never loads before its intent link.
- Bound → Preflight, or Running → Bound: bindings are read once, before the guest; nothing re-reads
  them during a run (S-02.4).
- Effecting → Effecting, or Running → Effecting a second time: `MAX_EFFECTS` is 1 and `pre_effect`
  refuses a second effect (`EffectLimit`).
- Ended → Effecting: a failed effect is never retried (S-03.6, S-04.4).
- Resulted → Running: a run never resumes after its result link.

### Effect tool invocation

```mermaid
stateDiagram-v2
  [*] --> Started
  Started --> Failed: no descriptor 3, or credential empty or malformed
  Started --> CredentialRead
  CredentialRead --> Failed: body not UTF-8, holds the fence, or too long; destination malformed
  CredentialRead --> Checked
  Checked --> Sent: one request
  Sent --> Failed: error, redirect, timeout, wrong status, no id or URL
  Sent --> Receipted: receipt printed, exit 0
  Receipted --> [*]
  Failed --> [*]
```

Illegal transitions:

- Started → Sent, or CredentialRead → Sent: the body and destination are checked before any
  connection (S-03.3, S-04.2, S-04.3).
- Failed → Sent: no retry, ever (S-04.4, S-03.6).
- Sent → Sent: one request per invocation.
- Failed → Receipted: a failure prints nothing on standard output.

### Source connector run

```mermaid
stateDiagram-v2
  [*] --> Reading
  Reading --> Failed: list or whole file unreadable or malformed; out exists
  Reading --> Fetching
  Fetching --> Failed: request error, timeout, redirect, bad shape, over cap, paging token
  Fetching --> Nothing: no advisory for any entry
  Fetching --> Assembled: records built, within framing limits
  Assembled --> Failed: over the record or size limits; pending write fails
  Assembled --> Written: pending file synced, linked to out, unlinked
  Written --> [*]
  Nothing --> [*]
  Failed --> [*]
```

Illegal transitions:

- Failed → Written, and Nothing → Written: a failure or an empty result leaves no file, not even a
  partial one (S-06.3, S-06.7).
- Fetching → Written without Assembled: nothing is written while a request is outstanding.
- Written → Fetching: one run fetches once; a re-fetch is a new run with a new task identity
  (S-06.5).

## 5. Flows

### Connect, authorise, run, effect

```mermaid
sequenceDiagram
  participant C as Customer
  participant S as hyalos-source-osv
  participant O as api.osv.dev
  participant M as task-kernel (monitor)
  participant N as Notary and attest
  participant K as Guest (KVM)
  participant T as hyalos-effect-discord
  participant D as Discord webhook
  C->>S: packages, out, contract, sdk.py, script.py
  S->>O: POST /v1/querybatch
  O-->>S: ids per entry
  loop each distinct id
    S->>O: GET /v1/vulns/id
    O-->>S: advisory
  end
  S-->>C: framed inputs (exit 0), or no file (exit 2 or 1)
  C->>M: task guest inputs
  M-->>C: task identity
  C->>N: authorise identity (as today)
  M->>M: live preflight: one kind, expected kind, bindings, tool, credential open and fstat
  M->>M: intent link
  M->>K: load guest, read records
  K->>M: infer per data record
  M->>N: attested call per question (unchanged)
  K->>M: effect(1, body)
  M->>T: start: stdin body, fd 3 credential, empty env
  T->>D: POST url?wait=true
  D-->>T: message with id
  T-->>M: discord:id
  M->>M: record kind, body, receipt; result link
```

Serves S-06.1, S-06.5, S-01.1, S-02.1, S-04.1, S-09.3, S-10.2.

### Credential handoff inside the monitor

```mermaid
sequenceDiagram
  participant L as live (main.rs)
  participant B as bindings::prepare
  participant F as Credential file
  participant V as Live::effect
  participant R as run_tool
  participant T as Effect tool
  L->>B: contract, HOME, exe dir
  B->>F: open O_RDONLY, O_NOFOLLOW, close-on-exec
  B->>F: fstat: regular, non-empty, no group or other bits
  B-->>L: EffectTool, or a fixed refusal naming the kind
  Note over L,V: guest runs; the descriptor is not inherited by the runner or attest
  V->>R: command (env cleared), body, credential, EffectFailed
  R->>T: spawn: process group, pre_exec dup2 to fd 3
  T->>T: read /proc/self/fd/3, trim one newline
  T-->>R: receipt line, exit 0
  R-->>V: said
  V->>V: check receipt shape, drop the descriptor
```

Serves S-01.1, S-01.2, S-01.4, S-01.6, S-01.8.

### Replay and audit

Unchanged in shape: `replay` compares kind and body to the record (`replay.rs:71`) and performs
nothing; `audit` adds the `SOURCE_LIMIT` line (§2.13). Serves S-04.6, S-05.5, S-07.1, S-10.3.

## 6. Test strategy

| Level | Proves | How | Fixtures and test data |
|---|---|---|---|
| unit (`connect`) | Templates, body rules, receipt extraction, credential read and trim, the frame writer, OSV reply parsing, record order and determinism, one request and no retry | `#[cfg(test)]` modules in `hyalos-os/connect/src/`. The HTTP functions take a base URL and a timeout as parameters; tests point them at a plain-HTTP responder on `127.0.0.1` built on `std::net::TcpListener`, which counts requests | Recorded OSV replies from the S-10.1 probe, credential-free, under `hyalos-os/connect/tests/fixtures/osv/`; a GitHub and a Discord responder answering fixed bodies |
| integration (`connect` binaries) | The real binaries' descriptor and environment handling, and refusals before any request | `hyalos-os/connect/tests/*.rs` running `CARGO_BIN_EXE_*` with and without descriptor 3, with a credential in the environment, with refusable bodies, and, in a `test-switches` build, failures after the one request against a `127.0.0.1` responder reached through the base-URL override (§2.16 B2); no case reaches a real host | Temporary credential files of mode `0600` and `0644` |
| unit and integration (monitor) | Bindings parsing, preflight refusals and their order, the handoff, `Live::effect`, `run_tool` with a descriptor, no credential in any output | `hyalos-os/monitor/src/bindings_tests.rs` (new) and `live_tests.rs`, using the test world's `run_live` with a `#[cfg(test)]` tool directory holding stand-in scripts, as `poster()` does today (`live_tests.rs:1369-1420`); the `live` command driven as `live_command` does (`hyalos-os/monitor/src/live_tests.rs:938`) with `HOME` set to a temporary directory and `HYALOS_KERNEL` to a readable stand-in file | Stand-in tool scripts that dump arguments, environment and `/proc/self/fd/3` to a file, answer a receipt, fail, or sleep past `TOOL_LIMIT` |
| integration (KVM) | Kind refusal on the KVM backend | Existing KVM test harness; CI sets `HYALOS_REQUIRE_KVM` (context §4) | The triage guest and contract |
| structural | Parser agreement, generator output, ABI pin, `EFFECTS.md` matches `KINDS`, no `gh` started, ADR presence and ADR-0103 unchanged | Corpus test (`contract_tests.rs:593-625`), `monitor/tests/generate.rs`, `abi_tests.rs`, a new test reading `EFFECTS.md`, and the Verify commands `grep` and `git diff` | New corpus files (§2.11) |
| golden | Report lines: one added at version 5, none at 1 to 4; old records replay as before | `hyalos-os/audit/tests/` golden checks and `hyalos-os/verify/tests/cli.rs` | Regenerated `golden/v5/*.report`; unchanged `golden/*.report`; `hyalos-os/evidence/contract/*.record` |
| release | A release build has no stand-in and no switch that picks a tool | Extend `hyalos-os/monitor/tests/release_switches.rs` (its header, lines 1-9, states the pattern) and `hyalos-audit`'s `no_stand_in` tests: a release monitor with no tools beside it refuses a granting run with the fixed message, whatever environment is set. Add `hyalos-os/connect/tests/release.rs`: the connector binaries built without `test-switches` ignore the base-URL override (B2), shown without any request to a real host (DL9); CI runs it in its own no-feature step beside the `release_switches` step | `hyalos-os/connect/tests/release.rs`; a CI step |
| dry run (developer) | Real channels and the end-to-end live record | S-10.1 probes and the S-10.2 live run on the developer's KVM host, recorded in progress files; M3's search: `grep -rFf <credential file>` over the committed evidence and saved output finds nothing | The developer's token, webhook and notary; never committed |

Level at which each prd example row is proven:

| Example | Level |
|---|---|
| S-01.1.e1 | unit and integration (monitor), stand-in tool dumping arguments, environment and descriptor |
| S-01.3.e1 | unit and integration (monitor), failing stand-in; record, links, output and message searched for the token |
| S-01.5.e1 | integration (monitor), `live` command |
| S-01.8.e1 | integration (monitor), `live` command |
| S-01.9.e1 | integration (KVM): a granting run with a stand-in `attest`, and its positive control |
| S-02.8.e1 | integration (monitor), `live` command, refused before the runner check, so no KVM is needed |
| S-01.6.e1 | integration (`connect` binaries) |
| S-02.1.e1 | unit (monitor), stand-in tool records its destination |
| S-02.2.e1 | integration (monitor), `live` command |
| S-02.3.e1 | structural (corpus `bad/unknown-field`) and a unit test in `contract_tests.rs` for a seventh key naming a destination |
| S-02.5.e1 | unit (monitor), kind `1` credential path pointing at an unreadable file, run passes preflight |
| S-02.4.e1 | unit (monitor), two runs, two bindings, one identity |
| S-03.1.e1 | unit (`connect`) for the request body and receipt; unit (monitor) for the end-to-end stand-in |
| S-03.2.e1 | integration (monitor), with a `gh` stub on `PATH` that records being run |
| S-03.3.e1 | integration (`connect` binaries) |
| S-03.4.e1 | golden |
| S-04.1.e1 | unit (`connect`) |
| S-04.2.e3 | unit (`connect`) and integration (`connect` binaries) |
| S-04.2.e1 | unit (`connect`) and integration (`connect` binaries) |
| S-04.2.e2 | dry run (developer probe, S-10.1) |
| S-04.3.e1 | integration (`connect` binaries) |
| S-04.4.e1 | unit (`connect`), responder counts one request |
| S-04.4.e2 | unit (`connect`), responder never answers, short timeout parameter |
| S-04.6.e1 | unit (monitor) replay of a stand-in chat record with a changed body |
| S-05.1.e1 | structural |
| S-05.1.e2 | structural |
| S-05.2.e1 | structural (`monitor/tests/generate.rs`) |
| S-05.3.e1 | structural |
| S-05.4.e1 | unit (process backend and replay) and integration (KVM) |
| S-05.6.e1 | structural (`abi_tests.rs`) |
| S-05.7.e1 | unit (`pre_effect` on a `Grants::legacy` host, `hyalos-os/audit/src/replay.rs:120`, standing in for a version 4 record, since no run can make one that sends kind `1`) |
| S-06.1.e1 | unit (`connect`), against hand-written expected records (B5); the monitor side reads a committed connector output with `read_inputs` |
| S-06.2.e1 | unit (`connect`) |
| S-06.3.e1 | unit (`connect`) |
| S-06.3.e2 | unit (`connect`) |
| S-06.7.e1 | unit (`connect`) |
| S-06.5.e1 | integration (monitor), `task` command on a fixture file and on one byte changed |
| S-07.1.e1 | golden for a stand-in chat record; dry run for the live record |
| S-07.1.e2 | golden |
| S-07.2.e1 | golden |
| S-08.1.e1 | structural (file and index row) |
| S-08.3.e1 | structural (`git diff`) |
| S-09.3.e1 | unit (monitor), stand-in model and stand-in tool on three advisory records |
| S-09.4.e1 | unit (monitor) and integration (`live` command) |
| S-09.1.e1 | structural |
| S-10.1.e1 | dry run (developer and executor probes) |
| S-10.2.e1 | dry run (developer) |
| S-10.3.e1 | dry run (developer), then three committed tests on the evidence record (the untampered record audits; with one body byte changed it replays to `ReplayDiverged`; and its audit fails), in a new integration test `hyalos-os/monitor/tests/advisories_evidence.rs`, since Cargo gives `CARGO_BIN_EXE_task-kernel` only to integration tests (`hyalos-os/monitor/tests/audit_cli.rs:99`). They run the built `task-kernel replay` and `task-kernel audit` as child processes. The audits run offline with `Check::run`'s environment (`hyalos-os/verify/tests/cli.rs:93-125`): a `test-trust` build, the committed links directory as both the links and the stand-in log (`HYALOS_TRUST_LOG_DIR`), and `HYALOS_TRUST_LOG_KEY` at `hyalos-os/audit/tests/golden/log.pub`, which is the public log's own key: the SHA-256 of its DER key bytes (`sha(&self.log_key)`) is the `logID` of the committed real entries in `hyalos-os/evidence/ledger/*.rekor.json`; the live run writes the same kind of reply, `NNNNN.rekor.json`, beside each of its own links in its `ledger/` (`hyalos-os/monitor/src/ledger.rs:113`, `Ledger::append`), and that folder is committed as `hyalos-os/evidence/advisories/ledger/`, so the live run's real entries verify offline under it (`hyalos-os/audit/src/chain.rs:310-312`, `check_entry`); no test reaches the public log. If the record replays only on KVM, the replay legs end `_kvm`, set `HYALOS_KERNEL` to the kernel built as `built_kernel` does, and skip as `machine_gate` decides (`hyalos-os/monitor/tests/release_switches.rs:90-131`): it fails, rather than skips, when `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK` is set |

## 7. Risks

| # | Risk or assumption | Mitigation |
|---|---|---|
| R1 | The tools and monitor changes pass the 1,552 lines left (§1, Line budget; M4) | Each slice runs `cargo xtask lines` and stops when its share passes the estimate by half; shared code sits once in the `connect` library; `Live::notify` is deleted, not kept beside the new path |
| R2 | Discord counts the 2,000-character limit in a unit other than Unicode scalar values, or renders a mention or link inside a code block | The S-10.1 developer probe posts a 2,000-scalar message with multi-byte text and the S-04.2.e2 body; the slice that builds kind `1` stops if either differs |
| R3 | OSV's batch reply shape, paging, or credential need differs from the prd's assumptions | The S-10.1 probe runs before the source slice; a paging token fails closed; a needed credential takes descriptor 3 (§2.9) and is a stop condition |
| R4 | A fine-grained token limited to one repository's issues cannot post a comment | The S-10.1 developer probe; if broader scope is needed, the prd's Security row records the wider scope before kind `0` moves |
| R5 | The credential descriptor leaks into the machine runner or `attest`, or is not on 3 in the tool | Opened close-on-exec; only the effect tool's `pre_exec` duplicates it; a stand-in `attest` and a monitor test check `/proc/self/fd/3` is absent in every other child |
| R6 | With `redirects(0)`, ureq returns a 3xx as a success | The tools require the exact expected status (201 or 200); a responder test answers 302 |
| R7 | A tool is killed after its request left, so the run ends `EffectFailed` while the message was delivered | Accepted limit, stated by `SOURCE_LIMIT` (ADR-007) and the prd Failure modes; never retried |
| R8 | `/proc/self/fd/3` is unavailable where hyalOS runs | hyalOS already needs Linux and KVM; the tool fails closed with nothing sent |
| R9 | The real fetch gives more than 200 data records (pairs, ADR-012), past `QUESTION_CEILING` | The declared list is chosen against the measured fetch (§2.14); `live` refuses with `InputLimit` rather than truncating |
| R10 | Regenerating golden version 5 reports hides an unrelated change | S-07.1.e2 compares old and new reports line by line: they differ only by `SOURCE_LIMIT` |
| R11 | Removing `<owner/repo> <issue>` breaks the probe scripts, the canary test's `gh` stub, and tests that start the built monitor with the old form | One slice moves `live`'s usage, `live_command` (`live_tests.rs:938`), the probes, `hyalos-os/attest/tests/canary.rs:623`, and three existing tests: `core_s_04_1_a_live_run_checks_the_runner_before_its_chain` (`hyalos-os/monitor/src/runner_tests.rs:1186`) moves to `live … none` with framed inputs whose contract grants `[]` (built with `digest_contract_with`, `contract_tests.rs:58`) and no HOME, so it reads no bindings, passes the runner check and stops at `refused: no home` (`main.rs:831`) with no ledger made; the two tests that use `refused_commands` (`hyalos-os/monitor/src/confine_tests.rs:563`) pass `live … 0` with the monitor copied into a temporary directory and a stand-in tool beside it, and a temporary HOME holding a bindings file and a mode-0600 credential, and stop at the runner check their injected failure makes (panel PF2 and PE13; cold read round 1) |
| R12 | Webhook URLs in other hosts' forms (`discordapp.com`, `ptb.discord.com`) are refused | Only `https://discord.com/api/webhooks/` is accepted; the operator binds that form; widening it is a new row in `EFFECTS.md` |

## 8. Pre-mortem

It is six months later and this failed. Why?

| # | Failure story | Maps to |
|---|---|---|
| P1 | A webhook URL turned up in a CI log because an error path formatted a `ureq` error with `Debug` | Mitigation: §2.6 invariant (tools print nothing on failure); stop condition in the slice that builds the Discord tool: any `{:?}` or `Display` of a ureq error or URL in non-test code |
| P2 | The pack ran out of lines halfway through and the second job was never recorded live | R1; stop condition in each slice that adds Rust: running total over its estimate |
| P3 | The attest tool silently inherited the GitHub token descriptor and a later attest change logged open descriptors | R5; stop condition in the slice that adds the handoff: the descriptor-absent test fails |
| P4 | Discord pinged everyone in the customer's channel from a hostile advisory summary | R2; stop condition in the slice that builds kind `1`: S-04.2.e2 not probed and recorded |
| P5 | The source connector wrote advisories in a different order on a second fetch, so customers' authorisations kept failing | §2.10 ordering invariant; S-06.2.e1 |
| P6 | Kind `0` stopped working on the operator's machine after the move because the token lacked a permission | R4; stop condition in the slice that moves kind `0`: S-10.1 token probe not recorded |
| P7 | A tester set an environment variable to point the monitor at a stand-in tool and it shipped in release | ADR-009; release-level test in §6; stop condition in the slice that adds the tool lookup: any non-`#[cfg(test)]` override |
| P8 | Old records stopped auditing because the report change touched versions 1 to 4 | R10; S-07.2.e1 golden check |
| P9 | The generator emitted a different triage SDK and every committed triage task identity changed | §2.11 invariant; S-05.3.e1 as a stop condition in the generator slice |
| P10 | The live run needed more than 200 questions and was refused on the developer's host after the probes were spent | R9; stop condition in the live slice: the measured fetch passes 200 records |

## Modifier: security

**Assets.** The kind `0` GitHub token and the kind `1` Discord webhook URL (the URL is the credential, ADR-004); the operator's bindings file, which chooses destinations; the declared package list, which tells OSV and every verifier what the customer runs; the record and its chain links, which go to a public log and can never be withdrawn (prd M3).

**Entry points.**

| Entry point | Who controls it | What it can reach |
|---|---|---|
| Advisory text from OSV (summary, severity) | Anyone who publishes an advisory | The guest's input records, then one closed answer per question and the body of one effect |
| The guest's effect body | The task, steered by hostile input through the runtime (Python ADR-008) | One templated request to the bound destination |
| The bindings file and credential files | The operator | Which destination and which credential each kind uses |
| The program beside the monitor | Whoever can write the monitor's directory | Every credential the monitor hands out (ADR-009) |
| OSV, GitHub and Discord replies | Those services, or anyone on the path who breaks TLS | The receipt, and the connector's output |

**Mitigations.**

- **Credential handoff.** Opened close-on-exec with `O_NOFOLLOW`, checked by `fstat` (regular, non-empty, no group or other bits), never read by the monitor, duplicated onto descriptor 3 only in the effect tool's `pre_exec`, and dropped after the effect (§2.3 to §2.5; ADR-001). The runner and `attest` inherit nothing (R5).
- **No outside choice of the receiving program.** Tools only by fixed name beside the monitor; the tool's environment is cleared; no release-build override (§2.3; ADR-009; §6 release level).
- **Destination by the operator only.** A contract names a kind; the bindings file names destinations and is itself refused when group- or world-writable (§2.2; ADR-002). A live run grants at most one kind (ADR-003).
- **Template escape.** Kind `0` keeps today's fence rule; kind `1` refuses three backticks, caps the message at 2,000 characters, and sends `allowed_mentions` with an empty `parse` list (§2.7, §2.8; ADR-004). The rendering is confirmed by a developer probe before the kind `1` slice (R2).
- **Echo nothing.** Tools print only a receipt; failures print nothing; no `Debug` or `Display` of a URL, token or HTTP error in non-test code (§2.6; pre-mortem P1; `CLAUDE.md`, "Echo nothing"). Receipts are checked for their kind's exact shape before the monitor records them (§2.4).
- **No retry, no redirect.** One request, exact status required (§2.6; R6).
- **Source honesty is a stated limit.** The report says the record does not show that inputs came from their source or that the effect was delivered (§2.13; ADR-007). The customer authorises the exact inputs (capsules ADR-001).
- **Residual risks.** A flaw in the unconfined holder still reaches the descriptor it holds during the run (ADR-0132 confines only the runner). A hostile advisory may steer the one body within its template (Python ADR-008). The developer holds operator and customer roles for the committed live run, so that record shows the mechanism, not independence (prd S-10.2).
- **Adversarial read.** Done on 2026-11-30, before slicing, as the notary Retro asks: 20 findings, 2 blocking (A1, the monitor's descriptors readable through `/proc` by its other children; A2, a task choosing between standing destinations). All are rules in §2.16, and A2 is ADR-011.

No `auditor` findings exist for this work.

## Modifier: integration

| Service | Contract the tools rely on | Failure modes | Timeouts and retries | How tests fake it |
|---|---|---|---|---|
| GitHub REST, `POST /repos/{owner}/{repo}/issues/{issue}/comments` | `Authorization: Bearer`, JSON `{"body": …}`, status 201, reply `html_url` starting `https://github.com/` (§2.7) | Bad, expired or under-scoped token (401, 403, 404); rate limit (403, 429); redirect; reply without `html_url` | 30 s request timeout inside the monitor's 35 s `TOOL_LIMIT`; no retry; any failure is `EffectFailed` (S-03.6) | A plain-HTTP responder on `127.0.0.1` with the base URL as a test parameter; stand-in tool scripts for the monitor (§6) |
| Discord webhook, `POST <url>?wait=true` | JSON `content`, `allowed_mentions` and `flags` 4; status 200; reply JSON with `id` (§2.8; ADR-004 for `allowed_mentions`, A10 for `flags`) | Deleted or revoked webhook (404, 401); rate limit (429); content over the limit (400); redirect; reply without `id` | As above | The same responder answering fixed bodies, counting requests |
| OSV, `POST /v1/querybatch` then `GET /v1/vulns/{id}` | No credential; batch reply lists ids per query; each advisory is JSON with `id`, optional `summary` and `database_specific.severity` (§2.9, §2.10) | Network error, non-200, a reply over 1 MiB, an unexpected shape, a `next_page_token`, a redirect | 35 s per request; no retry; any failure writes no file (S-06.3, S-06.6) | Recorded, credential-free replies from the S-10.1 probe under `hyalos-os/connect/tests/fixtures/osv/` |

The real services are reached only by the developer's probes, Slice 10's one fetch with `hyalos-source-osv`, and the live run (S-10.1, S-10.2). CI reaches none of them.

## Modifier: data

**What changes in stored data.** No record field and no record version changes: `EffectRecord { kind, body_hex, receipt }` already holds any kind (§2.11). New: the value `1` in `kind`, the receipt form `discord:<id>`, one report line on version 5 audits, the operator's bindings file, and the advisory input-record form (§2.10).

**Expand and contract.**

1. Expand: `CHAT` joins `KINDS` in both parsers, with the corpus and `EFFECTS.md`, while no committed contract grants it. Old records and contracts read as before (S-05.7).
2. Expand: the report gains `SOURCE_LIMIT` on version 5; golden version 5 reports are regenerated in the same change; versions 1 to 4 are untouched (§2.13).
3. Migrate: kind `0` moves from `gh` to its tool and the bindings file; `live` loses `<owner/repo> <issue>` and the probe scripts move with it, in one slice (R11).
4. Contract: `Live::notify`, `repo`, `issue` and `notify_program` are deleted once the tool path is in.

**Backfill.** None. Committed records are evidence and are never rewritten; they replay and audit as before (S-03.4).

**Deploy order.** Parsers and `EFFECTS.md` first, then the report line, then the tools, then the bindings, the handoff and the kind `0` move together, then kind `1` through the handoff, then the source connector, then the task and the live record (the order `plan.md` sets).

**Rollback.** Each step is one pull request reverted on its own. Before the kind `0` move, the operator's `gh` path still works. After it, a revert restores `gh`; the bindings file is then ignored. A verifier released before the report line prints reports without it, which is the old, still-true wording (ADR-007).

## Modifier: public-api

**Consumers.** Task authors (the contract's kinds and the generated SDK's `task.chat.post`); verifier users and authors (`EFFECTS.md`, the report line); operators (the `live` command's arguments, the bindings file, the tools' names, the source connector's command line and exit codes); customers (the advisory input-record form they authorise).

**Versioning.** The guest interface stays `hyalos.abi/2` with its pinned digest (S-05.6; ADR-006). The record stays version 5. The contract's form is unchanged (S-02.3). The new kind is versioned by its row in `EFFECTS.md` and in both kind tables. The `live` command's argument change is a breaking change for operators, made once, in the kind `0` slice.

**Deprecation.** `live <guest> <inputs> <record> <owner/repo> <issue>` is removed, not deprecated: it relied on the ambient `gh` login, which the prd forbids (S-03.2). The usage message names the new form. The probe scripts move in the same pull request.

**Compatibility tests.** The ABI pin (`abi_tests.rs`); the corpus agreement test; the generator's `--check` on the committed triage SDK (S-05.3); golden reports for versions 1 to 5; replay of every committed record under `hyalos-os/evidence/contract/` (S-03.4); a structural test that `EFFECTS.md` lists exactly `KINDS` (§2.12).
