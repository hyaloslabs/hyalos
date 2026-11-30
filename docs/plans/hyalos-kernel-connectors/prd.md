# PRD — hyalOS: connectors outside the kernel

## Problem

A hyalOS task can reach only one real system, and not in the way the parent pack promises. The causes:

1. **Inputs are framed by hand.** A task's `read` call copies records from an inputs file that the operator frames by hand before the run, using the `frame` command. No program fetches a source (context §2, "The source connector").
2. **The one effect uses the operator's ambient login.** Kind `0` runs `gh issue comment` with no change to the environment, so it posts under whatever login the operator's machine holds. No code hands a credential to any tool through a file descriptor (context §1, "Two tools the monitor starts today"; context §2, `Live::notify`).
3. **Nothing is bound to the task or names the credential.** Kind `0`'s destination is the `<owner/repo> <issue>` that the operator types on the `live` command line. Nothing binds an effect kind to a destination or a credential (context §2, "Operator bindings").
4. **The holder is unconfined.** The monitor's own process starts the tools that reach GitHub, and ADR-0132 confines only the machine runner (context §1, "The holder").
5. **Every part knows exactly one effect kind.** The live arm of `Mode::effect` ignores the kind. The audit's `KINDS` and the generator's `KINDS` each hold only kind `0`, and the pinned `hyalos.abi/2` text says "Kind `0` sends one notification" (context §2, "Kind `0` and the new effect kind").
6. **No second, non-GitHub job exists.** The parent lists one as untested and owned by this pack (context §1, "Parent and sibling packs", `docs/plans/hyalos-kernel/coverage.md:61`).
7. **The audit report is silent about where inputs came from.** The report says what the runtime computed. It says nothing about whether a source really served the inputs (context §2, `report.rs`, `RUNTIME_LIMIT`).

## Users and jobs

- **Customer:** authorises one exact task, its inputs included, before each run, and verifies the record afterwards (capsules ADR-001, context §2, "The outsider rule").
- **Operator:** runs the monitor on KVM, holds the credentials, and binds each effect kind to a destination and a credential (context §5, operator).
- **Task author:** writes a task's contract and script against the SDK that the contract yields.
- **Auditor:** anyone who checks a record alone, with `replay`, the audit and the verifier.
- **Verifier author:** maintains a program that reads the interface and the record, and needs to know what each effect kind means.

**Jobs.**

- Customer: "When I authorise a task that reads a real source and posts to a real channel, I want to see the fetched inputs inside what I authorise, and to know that the task cannot choose where its effect goes, so I can approve it without trusting the task's author."
- Operator: "When I run a task, I want to give each effect exactly one narrow credential, which the monitor passes on unread, so a flaw in the monitor or in a task cannot expose or redirect it."
- Task author: "When my contract grants the chat kind, I want an SDK method for it and nothing else, so I can't call what I wasn't granted."
- Auditor: "When I check a connector-fed record, I want it to replay and audit like the triage task's, and its report to say what it does not prove about the source, so I neither over-trust nor under-trust it."
- Verifier author: "When a new effect kind appears, I want its meaning written somewhere I can read, without the pinned `hyalos.abi/2` section changing, so every record I already read stays valid."

## Goals

- G1. Neither the kernel nor the monitor ever holds a connector credential's bytes. Each effect tool receives the one credential its kind needs through a file descriptor, never through its environment or its argument list.
- G2. The operator binds each effect kind to a destination and a credential. A contract names only a kind, so a task cannot redirect an effect, and a run that grants an unbound kind is refused before the guest loads.
- G3. Kind `0` posts its GitHub comment with a token handed over in the same way, and stops relying on the operator's ambient `gh` login.
- G4. A second effect kind sends one message to a chat webhook, inside a fixed template that the task cannot break out of. The contract, the audit, replay, the generator and the SDK all know this kind.
- G5. A source connector fetches OSV advisories for a declared package list before the run, with no model, and writes the framed inputs.
- G6. A dependency-advisory triage job runs live on KVM with a real model, a real notary and a real channel. Its committed record replays and audits like the triage task's.
- G7. The audit report states that the record does not prove the source served the inputs.
- G8. The outsider rule for hyalOS is recorded as an ADR.

## Non-goals

- A connector catalogue. This pack builds one source and one new effect kind (parent Ruled out, "Competing on connectors").
- v1's credential store, the engine-side handoff that feeds the monitor, Cedar admission of a contract, and minting per-task GitHub tokens. These belong to the `hyalos-kernel-engine` pack (parent ADR-003). This pack builds only the monitor's receiving end and the tools.
- More than one effect per run. `MAX_EFFECTS` stays 1 (context §2, `record.rs`).
- Private task data. The second job reads public advisories only (parked in `docs/plans/hyalos-kernel/coverage.md`).
- Attested source reads. A notary attestation of the OSV fetch is out of scope (README Open questions). The report states the limit instead (S-07).
- Proof that an effect was delivered, or that it was the only message. The record holds the body that the guest asked to send. The channel's own copy is outside evidence.
- A contract field that names a destination, or any new permission language. The contract keeps its six fields (README Ruled out; context §5, contract).
- Connectors inside v1's broker or plugin runtime (README Ruled out).
- Gating a run on who wrote its input text, as ADR-0103 does for v1 (README Ruled out).
- A looser authorisation for recurring inputs. Each run's inputs are authorised before that run (capsules ADR-001).
- A support mailbox as the second job (README Ruled out).
- Moving the model credential to the descriptor handoff. `attest` keeps reading its own key file, and the monitor already never holds that credential (context §1; Scout point DS2, held).
- Editing the pinned `hyalos.abi/2` section or ADR-0103.
- Raising the 12,000-line budget without a new ADR (ADR-0133).

## Success measures

- M1. A committed live record of the advisory-triage job, written on the developer's KVM host with a real model, a real notary and a real chat webhook, passes `replay` and `audit`. Its audit report is committed beside it.
- M2. No non-test Rust code in `hyalos-os/` starts `gh`, and the probe scripts that check `gh auth status` and call `live` with `<owner/repo> <issue>` (`hyalos-os/attest/probes/one_process.sh`, `two_machines.sh`) are moved to the bindings.
- M3. A search of the committed live records, their chain links, their audit reports and the logged output of the live runs finds no byte of the GitHub token and no part of the webhook URL.
- M4. `cargo xtask lines` reports at most 12,000 lines, or a new ADR against ADR-0133 says why not. The figure today is 10,448 (context §1, "Line budget").
- M5. The pinned digest of `hyalos.abi/2` is unchanged (`hyalos-os/monitor/src/abi_tests.rs`). Every committed record from before this pack replays and audits with the same outcome as before.
- M6. The corpus test and the generator tests pass with good and bad cases for the chat kind (context §4, "The contract and generator agree").
- M7. A repository ADR under `docs/adr/`, with its row in `docs/adr/README.md`, states the outsider rule for hyalOS.

## Non-functional requirements

| Quality | Target |
|---|---|
| Performance | An effect tool runs under the limits `run_tool` gives the `attest` tool today: its own process group, the 35-second `TOOL_LIMIT` and the `MAX_SAID` output cap (context §3, `run_tool`). Today's kind `0` path, `Live::notify`, has none of these (it waits on `gh` with no limit), so this is new for kind `0`. A tool failure maps to `EffectFailed`, not to `run_tool`'s `ModelUnavailable`. The source connector runs before the run, so it adds nothing to a run's deadline; each of its requests has the same 35-second limit (S-06.6). |
| Reliability | An effect tool sends at most one request and never retries, so a failure never produces a second post (S-04.4). A connector that fails writes no partial file (S-06.3). Every committed record replays byte-identically. |
| Security | The credential reaches only its one tool, by descriptor. It never appears in an environment, an argument list, the record, a chain link, a log line or an error message (S-01; `CLAUDE.md:25-26`, context §1, "Conventions"). A task cannot redirect an effect (S-02). A body cannot break out of its template (S-03.3, S-04.2). Every new stand-in (an effect-tool or webhook stand-in, a GitHub responder, recorded OSV replies) is reachable only under `#[cfg(test)]` or a `test-switches` feature (the monitor's, or `hyalos-connect`'s own, design §2.16 B2), and the `release_switches` and `no_stand_in` tests are extended to prove a release build has none (answer to PT8). The design gets its own adversarial read before slicing (notary Retro, README Key insights). |
| Privacy | The record holds only public advisory data, the model's closed answers and the summary body; the declared package list is committed beside the record, never in it (S-06.8). No credential and no webhook URL is in it (S-01.3, S-04.5). The declared package list is disclosed to OSV and to every verifier of the record. |
| Accessibility | none: there is no user interface. The chat message is plain text inside a fixed template. |
| Observability | Every new refusal has one name. A run with an unbound kind is refused with a message that names the kind and never the credential (S-02.2). An effect tool's failure prints nothing and is always `EffectFailed` in the monitor (design §2.16, A18). |
| Compatibility / portability | The `hyalos.abi/2` section and its digest are unchanged (S-05.6). Records of versions 1 to 5 replay and audit with the same outcome as before (S-03.4, S-05.7); a version 5 report's text gains one line (S-07.1). The committed triage SDK passes `--check` unchanged (S-05.3). The contract keeps its six fields (S-02.3). |
| Maintainability | hyalOS non-test code stays within 12,000 lines, with 1,552 remaining at `a4a448e`, or a new ADR says why not (context §1). `unsafe` appears only in listed files (`cargo xtask hyalos-unsafe`). Every new direct dependency has a review-scope row (context §3). Each connector is a program of its own in `hyalos-os/`. The new tools reach HTTPS through `ureq` 2, which the monitor and the audit already depend on and the review scope already covers (answer to DS1). Plan and progress citations name a symbol beside every line number (capsules Retro). |

## Assumptions

| Assumption | How to validate | If false | Probe |
|---|---|---|---|
| `gh` accepts a token only through its environment or its own config file, so kind `0` needs a tool of its own to receive the token by descriptor | Read `gh help environment` and `gh auth login --help` | `gh` stays as kind `0`'s tool, fed its token through whatever channel it accepts other than the environment or argument list | held: `gh help environment` (gh 2.105.0) names `GH_TOKEN` and `GITHUB_TOKEN`; `gh auth login --with-token` reads standard input only to store the token; `gh issue comment` has no descriptor input |
| A fine-grained GitHub token limited to issue write on one repository can post an issue comment | Post one comment with such a token to a test issue | The operator's token must be broader, and the Security row states the wider scope | not run: changes state (posts with a real token; developer probe slice, S-10.1) |
| The OSV API needs no credential, so the source connector receives none | Send one request without authentication to the OSV query endpoint | The source connector receives its credential by descriptor, like an effect tool (S-06.4) | not run: uses the network (executor probe, S-10.1) |
| OSV's batch query returns advisory ids only, so the full advisories take one further fixed-shape request each | Send one batch query for a package with known advisories and read the reply | The connector makes one request per package list instead, and S-06.1 still holds | not run: uses the network (executor probe, S-10.1) |
| The chosen chat webhook takes one JSON post to one channel, and replies with text that can serve as the receipt | Probe the chosen webhook once with the exact wire shape (S-10.1) | The receipt is defined from what the webhook does return (DN1) | not run: needs the Discord webhook (developer probe slice, S-10.1) |
| Inside the chosen template, the channel renders no mention and no link from the body | Probe once with a body that holds a mention and a link inside the template | The template must also suppress mentions through the platform's own setting, or refuse such bodies (S-04.2) | not run: needs the Discord webhook (developer probe slice, S-10.1) |
| A descriptor other than standard input can be handed to a child process from code within the hyalOS `unsafe` list, or from a new file added to it in review | Read the Rust standard library's `CommandExt` and `run_tool` in `live.rs` | A new file joins the `unsafe` list in review (context §1) | held: the safe API reaches only descriptors 0 to 2 (`hyalos-os/monitor/src/runner.rs:507` hands one as standard input); `crates/xtask/src/hyalos.rs:29-30` says `pre_exec` has no safe form; `live.rs` is on `UNSAFE_FILES` and the monitor depends on `libc` |
| The largest real OSV fetch for the declared package list fits the framing and `accepts` ceilings: at most 200 data records, each one (entry, advisory) pair (`QUESTION_CEILING`, design §2.14), within the framing ceilings of 4,096 records and 16 MiB in total (context §2, `Contract::accepts`) | Run the connector on the declared list once and measure the result, as `measure-accepts.sh` does | The package list is narrowed, or the connector keeps fewer fields per advisory (DN9) | not run: uses the network (executor probe, S-10.1) |
| A webhook post finishes well within the 35-second `TOOL_LIMIT` | Time the probe in S-10.1 | The effect tool's limit is reconsidered in design | not run: needs the Discord webhook (developer probe slice, S-10.1) |
| The work fits within the 1,552 lines left under the budget | Estimate per slice in design, then run `cargo xtask lines` after each slice | A new ADR against ADR-0133 | not run: needs design.md and plan.md (the start, 10,448 of 12,000, held) |

## Story map

| Decide who may run | Connect | Bind | Run | Effect | Judge |
|---|---|---|---|---|---|
| S-08 | S-06 | S-02, S-01 | S-09 | S-03, S-04, S-05 | S-07, S-10 |

## Stories and acceptance criteria

### S-01 An effect tool receives its one credential by descriptor

As an operator, I want the monitor to hand each effect tool its one credential through a file descriptor without reading it, so that a flaw in the monitor, a stray log line or another process cannot expose it.

- **S-01.1** Given a live run whose contract grants a bound kind, when the guest's effect is performed, then the monitor starts that kind's effect tool. The tool receives the bound credential on a file descriptor that the monitor passes. The credential's bytes are in neither the tool's argument list nor its environment (context §1, "Two tools the monitor starts today"; README Ruled out, "A credential in the environment or the argument list").
- **S-01.2** Given the same run, when the monitor hands over the credential, then the monitor reads none of the credential's bytes. It only passes the descriptor on (README Ruled out, "The monitor holding the credential itself").
- **S-01.3** Given any live run, replay or audit, when it ends, whether it passed or was refused, then no byte of any connector credential appears in the record, a chain link, the standard output, the standard error or any error message (`CLAUDE.md:25-26`, context §1, "Conventions").
- **S-01.4** Given a live run, while it is in progress, the monitor holds at most one connector credential: the one bound to the effect kind that the run can perform. A live run whose contract grants more than one kind is refused before the guest loads (answer to DN6; README Key insights, "Sealed `read`").
- **S-01.7** Given a bound kind, when the monitor starts its effect tool, then it starts the program of that kind's fixed name in the directory that holds the monitor's own executable. No setting, environment variable or `PATH` lookup chooses the program that receives a credential. A missing or non-executable tool refuses the run before the guest loads (answer to PT4).
- **S-01.8** Given a binding's credential file, when the `live` command starts, then the run is refused before the guest loads if the file is missing, empty, not a regular file, or carries any permission bit for its group or for others (mode bits `0o077`, design §2.3). The check reads the file's metadata and none of its bytes. The tool, not the monitor, trims one trailing newline (answer to PT2).
- **S-01.5** Given a binding whose credential cannot be opened, when the `live` command starts, then the run is refused before the guest loads and before any chain link is written. The message names the kind and not the credential (context §3, "Refuse before the guest loads").
- **S-01.6** Given an effect tool that is started with no credential on its descriptor, when it runs, then it sends nothing and fails, even if a credential is present in its environment.
- **S-01.9** Given a live run that holds a credential descriptor, when any other process of the same user, a child of the monitor included, tries to open it through `/proc/<monitor pid>/fd`, then it fails: the monitor makes itself non-dumpable before opening any credential (design §2.16, A1).

### S-02 The operator binds each effect kind to a destination and a credential

As an operator, I want to bind each effect kind to a destination and a credential myself, so that a task chooses only a kind and can never choose where its effect goes.

- **S-02.1** Given a contract that grants a kind and an operator binding for that kind, when a live run performs the effect, then the effect goes to the binding's destination and to no other.
- **S-02.2** Given a contract that grants a kind with no binding, when the `live` command starts, then the run is refused before the guest loads and before any chain link is written, with a fixed message that names the unbound kind's number and nothing else, as the `live` command's other usage refusals are fixed strings (answer to DN7; context §2, "Operator bindings", `main.rs` 796-826).
- **S-02.5** Given a bindings file that cannot be parsed, or binds one kind twice, when the `live` command starts, then the run is refused before the guest loads. A binding for a kind the contract does not grant is never opened (answer to PT7).
- **S-02.6** Given a `stub` run, when it starts, then it needs no binding and performs no real effect, as today (context §5, stub; answer to PT8).
- **S-02.7** Given the operator's bindings, they live in one file at a fixed path under the operator's home, beside the existing `$HOME/.config/hyalos-spike/` files; each binding names a kind, its destination and the path of its credential file, never the credential itself. The `live` command keeps reading the contract's kind from the task and the destination only from this file (answer to DS3). The design fixes the file's form.
- **S-02.8** Given a real run, when the operator starts it, then the operator names the effect kind they expect, or `none`; the run is refused before the guest loads unless the contract's `may_touch` is exactly that kind, or empty for `none`. A contract therefore cannot choose between the operator's standing destinations (ADR-011).
- **S-02.3** Given any contract, when it is parsed, then its form is unchanged: exactly today's six keys, with kinds as integers in `may_touch`. A contract that carries any other field, a destination included, is no contract (context §5, contract; context §2, corpus `bad/`).
- **S-02.4** Given two runs of the same contract under different bindings, when each performs its effect, then each effect goes to its own run's binding. The contract and the task identity do not differ between the two runs.

### S-03 Kind `0` posts through the handoff

As an operator, I want the GitHub comment to use a token that I bind to kind `0`, not my machine's `gh` login, so that the effect uses only the credential I chose for it.

- **S-03.1** Given a kind `0` binding that names a repository, an issue and a token, when a live run's guest sends kind `0`, then the comment is posted to that issue with today's fixed text and fence. The token arrives by descriptor (S-01.1). The receipt is the comment's URL, in one of the two forms design §2.16 A9 allows for the bound repository and issue (context §2, `Live::notify`).
- **S-03.2** Given a machine where `gh` holds a login and there is no kind `0` binding, when a live run that grants kind `0` starts, then it is refused as S-02.2 says, and the ambient login is never used.
- **S-03.3** Given a body that contains the fence, or one that is not UTF-8, when kind `0` is performed, then the run ends `EffectFailed` and nothing is sent, as today (context §2, `Live::notify`).
- **S-03.4** Given every committed record of the triage contract, when it is replayed and audited, then each gives the same outcome as before this pack (context §2, `hyalos-os/evidence/contract/`).
- **S-03.5** Given hyalOS's non-test Rust code, when it is searched, then no code starts `gh`. The probe scripts in `hyalos-os/attest/probes/` use the bindings, not `gh auth status` (Fact-checker PF3).
- **S-03.6** Given GitHub refuses the comment (a bad, expired or under-scoped token), redirects, or answers with a reply that holds no comment URL, when kind `0` is performed, then the run ends `EffectFailed` and no second request is sent (answer to PT7).

### S-04 One message to a chat webhook

As a customer, I want a task to post one summary to a chat channel through the narrowest real credential, so that a non-GitHub job can report without broad access.

- **S-04.1** Given a contract that grants the chat kind and a binding that names a Discord incoming webhook, whose URL is the credential (answer to DN1), when the guest sends a body, then the effect tool sends exactly one request to that webhook, with the body inside the fixed template. The request asks Discord to wait for the message (`wait=true`). The receipt is `discord:` followed by the message's `id` from the reply, digits only; no other field of the reply, and no part of the URL, is kept. The record holds the kind, the body and the receipt (context §3, "Record the body, replay checks it").
- **S-04.2** Given any body, when it is posted, then nothing in it can mention a user, a group or everyone, or render as a link, in the channel. The fixed template puts the body in a code block, and the request turns off every mention (`allowed_mentions` with an empty `parse` list). A body that holds the code-block fence, or whose message would pass Discord's 2,000-character content limit, is refused `EffectFailed` before any request is sent (answer to DN1; context §3, "Fixed template that a body cannot break out of").
- **S-04.3** Given a body that is not UTF-8, when the chat kind is performed, then the run ends `EffectFailed` and nothing is sent.
- **S-04.4** Given a webhook that refuses the post, redirects, answers without a message `id`, or does not answer within the tool's limit, when the effect is performed, then the run ends `EffectFailed` and no second request is sent.
- **S-04.5** Given any chat-kind run, when it ends, then no part of the webhook URL appears in the record, the receipt, a chain link or any output (S-01.3).
- **S-04.6** Given a committed chat-kind record, when a replay sends a different body, then it is refused `ReplayDiverged` (context §2, `replay.rs`, `sent`).

### S-05 The contract, audit, generator and SDK know the chat kind

As a task author and a verifier author, I want every part that names effect kinds to know the chat kind in the same way, so that a contract that grants it parses, generates, runs, replays and verifies.

- **S-05.1** Given the corpus with new good and bad cases for the chat kind, when both parsers read it, then both accept every `good/` file and refuse every `bad/` file. A contract that grants the chat kind, alone or with kind `0` in strictly ascending order, is accepted. A kind that neither knows is refused (context §2, `contract.rs` `KINDS`, `generate.py` `KINDS`, `hyalos-os/tasks/corpus/`).
- **S-05.2** Given a contract that grants the chat kind, when the generator runs, then it writes an SDK whose chat method calls `effect` with the chat kind's integer, and `--check` passes against it (context §3, "Generate and check an SDK"). The chat kind is `1`, and its SDK method is `task.chat.post(body)`. The generator's kind table names each kind's group and method and uses both, so the triage SDK, whose group is `notify`, stays byte-identical (answer to DN2; Fact-checker PF2).
- **S-05.3** Given the committed triage SDK, when `--check` is run against the triage contract, then it passes unchanged (context §2, `hyalos-os/tasks/triage/sdk.py`).
- **S-05.4** Given a contract that does not grant the chat kind, when the guest sends it, then the run is refused `UnknownEffect`, on both backends and in replay (context §2, `replay.rs` `pre_effect`; `runner.rs`).
- **S-05.5** Given a passing chat-kind record, when the verifier checks it, then it passes, and the verifier gains no code that names a kind (context §2, `hyalos-os/verify/src/main.rs`).
- **S-05.6** Given the pinned `hyalos.abi/2` section, when the chat kind is added, then the section and its digest are unchanged. Each effect kind's meaning is written in a new file, `hyalos-os/EFFECTS.md`, outside every pinned section (answer to DN3; context §2, `ABI.md`, `abi_tests.rs`).
- **S-05.7** Given a record of versions 1 to 4, when it is replayed, then it is still granted kind `0` only (context §2, `replay.rs` `Grants::legacy`).

### S-06 A source connector fetches OSV advisories before the run

As a customer, I want the inputs fetched before the run by a fixed query with no model, so that I can see what was fetched in the task that I authorise.

- **S-06.1** Given a declared package list, when the source connector runs before the run, with no model, no guest and no monitor, then it fetches the OSV advisories for each package with fixed-shape requests. It writes a `hyalos.inputs/2` framed inputs file that `task` and `live` read like any other (context §2, `inputs.rs`; context §3, "Frame inputs").
- **S-06.2** Given the same package list and the same OSV replies, when the connector runs twice, then it writes byte-identical files.
- **S-06.3** Given a request that fails, a reply that is not of the expected shape, a reply over the connector's cap, or a redirect, when the connector runs, then it writes no file, not even a partial one, and exits with a failure. It echoes no reply text.
- **S-06.6** Given any request the connector sends, when it does not finish within 35 seconds, then the connector writes no file and exits with a failure (answer to DN12 and PT6).
- **S-06.7** Given a package list for which OSV returns no advisory, when the connector runs, then it writes no file and exits with its own status for "nothing to triage", distinct from failure, so no run starts. The audit refuses a record with no attested answer, so a run with no question would be unauditable (answer to DN10; `hyalos-os/audit/src/answers.rs`).
- **S-06.8** Given the declared package list, it is the customer's: each entry is an ecosystem, a package name and a version. The list is not an input record. Each data record names its package and version, so the customer sees, in what they authorise, which packages had advisories. One data record is one (declared entry, advisory) pair: its id, its package and version, its severity or `-`, and its summary; an advisory matching two entries gives two records (answer to DN9 and DN12; ADR-012).
- **S-06.4** Given the connector's requests, when they are sent, then each carries only the declared package data. A source that needs a credential receives it on a descriptor, never through its environment or argument list.
- **S-06.5** Given a connector's output, when `task <guest> <inputs>` is run, then it prints the identity that the customer authorises. Any byte that changes after authorisation gives a different identity (context §3, "Compute a task's identity").

### S-07 The audit report states what the record does not prove about its source

As an auditor, I want the report to say that the record does not prove the source served these inputs, so that I do not read a passing audit as proof of the fetch.

- **S-07.1** Given a passing audit of a version 5 record, when the report is written, then it states, in one line, that the record does not show that its inputs came from their source, or that its effect was delivered. Every version 5 report carries the line, because a record cannot tell fetched inputs from framed ones, and the committed version 5 golden reports and the verifier's pinned text are updated with it (answer to DN4 and DN5; README Key insights, "The customer's authorisation already covers the inputs"; context §2, `report.rs`).
- **S-07.2** Given that statement, when the report is written, then it appears exactly once, on its own line, and every other line of the report is unchanged. A report for a version 1 to 4 record does not change.

### S-08 The outsider rule for hyalOS is an ADR

As a customer, I want the rule on who may have a task run written down, so that I know what it governs and what this pack enforces.

- **S-08.1** Given `docs/adr/`, when this pack is done, then a new ADR written from `0000-template.md`, with its row in `docs/adr/README.md`, states the outsider rule for hyalOS. The rule governs who wrote the task, not who wrote its inputs. The ADR also states what this pack enforces of the rule (context §1, "Conventions"; context §4; DN11).
- **S-08.2** Given that ADR, when it is read, then it names ADR-0103 and says why v1's input-writer gate does not carry over: input text reaches only closed answers and one templated body (README Ruled out).
- **S-08.3** Given ADR-0103, when this pack is done, then it is unedited.

### S-09 The dependency-advisory triage task

As a customer, I want a second real task that reads advisories, asks closed questions about each and posts one summary, so that the design is proven on a job other than GitHub triage.

- **S-09.1** Given the second job's contract, when it is parsed, then it grants the chat kind only and asks each data record, that is each (declared entry, advisory) pair (ADR-012), one `choice` question: `patch-now`, `patch-this-week` or `track`. Its summary gives the count for each answer and the ids of the `patch-now` records, within the chat kind's limit (answer to DN8). Its `accepts` is fixed by the outcome search `measure-accepts.sh` runs, on the largest real fetch (context §2, `measure-accepts.sh`).
- **S-09.2** Given that contract, when its SDK is generated and committed, then `--check` passes against it.
- **S-09.3** Given framed inputs from the connector, when the script runs with the stand-in model and a stand-in effect tool, then it asks each data record (each pair, ADR-012) its closed questions, sends exactly one summary through the chat kind, and finishes (context §3, "Test a live run without the real service").
- **S-09.4** Given inputs outside the contract's `accepts`, when the run starts, then it is refused `InputLimit` before the guest loads (context §2, `Contract::accepts`).

### S-10 The second job runs live on KVM and its record audits

As an auditor, I want a committed live record of the second job, made with a real model, a real notary and a real channel, so that the design is proven end to end.

- **S-10.1** Given the Discord webhook, a fine-grained GitHub token and OSV, before the slices that rely on them, when each is probed once with the exact wire shape, then the probe's request, with the credential removed, and its reply are recorded in a progress file. The developer runs the webhook and token probes, S-04.2.e2 included, in a developer slice of their own; an executor may run the OSV probes, which need no credential (answer to PT10; README Key insights, "Past packs' lessons").
- **S-10.2** Given the developer's KVM host with a real model, a real notary and a real webhook binding, when the second job runs live, then it writes a record, and the summary appears in the channel. The record, its data and its presentations are committed in a new folder, `hyalos-os/evidence/advisories/`, with the notary's public key as `notary public` prints it and the operator's public key derived from the run's own `ledger-key.pem` (design §2.16 B3), neither taken from the record, its links or the notary's own output; the run's inputs are the committed `hyalos-os/tasks/advisories/fetched.input` (design §2.16 B7) (answer to DS6 and PT3; `hyalos-os/attest/probes/one_process.sh:12`). The developer holds both the operator's and the customer's roles for this run, writes its bindings, and authorises the task identity `task` prints; the evidence states that limit (answer to PT11). The chain links behave as for the triage task (answer to PT5).
- **S-10.3** Given that committed record, when it is replayed and audited, then both pass, and the audit report is committed beside the record.
- **S-10.4** Given the plan, when it is read, then every step that needs the webhook, the provider key or the notary on the developer's host is a developer step with its exact commands, and no other step needs them (README Open questions, "Developer-only live steps").

## Rules and examples

### S-01 An effect tool receives its one credential by descriptor

Rule: a credential reaches its one effect tool only through a passed descriptor, and nowhere else.

| ID | Given | When | Then |
|---|---|---|---|
| S-01.1.e1 | Contract grants kind `0`; kind `0` is bound to a token file | The guest sends kind `0` with a stand-in effect tool that dumps its arguments, its environment and its descriptor | The token is on the descriptor only; the arguments and environment hold no byte of it |
| S-01.3.e1 | Same run, but the stand-in tool fails | The run ends `EffectFailed` | The record, the chain link, the output and the error message hold no byte of the token |
| S-01.5.e1 | Kind `0`'s binding names a credential file that does not exist | `live` starts | Refused before the guest loads and before any link; the message names kind `0` and not the file's contents |
| S-01.8.e1 | Kind `1`'s credential file has mode `0644` | `live` starts | Refused before the guest loads; the message names kind `1` and not the file's bytes |
| S-01.9.e1 | A granting run whose stand-in `attest` opens every `/proc/$PPID/fd/*` | The run asks its question | The open fails on the credential's descriptor; the stand-in finds no credential byte |
| S-01.6.e1 | Effect tool started with the credential in its environment and none on its descriptor | It runs | It sends nothing and fails |

### S-02 The operator binds each effect kind to a destination and a credential

Rule: the destination comes only from the operator's binding, and a granted kind with no binding stops the run before the guest loads.

| ID | Given | When | Then |
|---|---|---|---|
| S-02.1.e1 | Contract grants the chat kind; the chat kind is bound to webhook A | The guest sends its body | One request goes to webhook A |
| S-02.2.e1 | Contract grants the chat kind; no binding for it | `live` starts | Refused before the guest loads and before any chain link; the message names the chat kind by its number, `1`, and nothing else |
| S-02.3.e1 | A contract with a seventh key naming a destination | It is parsed | No contract (`BadContract` when it is input record 0) |
| S-02.5.e1 | A contract granting kind `0` only; bindings for kinds `0` and `1` | `live` runs the task | Kind `1`'s credential file is never opened |
| S-02.8.e1 | Bindings for kinds `0` and `1`; the operator starts `live … 1`; the contract grants `[0]` | `live` starts | Refused before the guest loads; nothing is sent to the GitHub binding |
| S-02.4.e1 | One contract; run 1 bound to webhook A, run 2 bound to webhook B | Each run performs its effect | Run 1 posts to A and run 2 posts to B; the task identity is the same for both |

### S-03 Kind `0` posts through the handoff

Rule: kind `0` posts only with its bound token, never with the machine's `gh` login, and its template is unchanged.

| ID | Given | When | Then |
|---|---|---|---|
| S-03.1.e1 | Kind `0` bound to `owner/repo`, issue 7 and a token; a stand-in that answers with a comment URL | The guest sends `"3 security"` | The stand-in receives today's fixed text with the body inside the fence; the receipt starts `https://github.com/` |
| S-03.2.e1 | `gh` is logged in; no kind `0` binding | A live run that grants kind `0` starts | Refused as S-02.2.e1; `gh` is never started |
| S-03.3.e1 | Body contains the fence | Kind `0` is performed | `EffectFailed`; nothing is sent |
| S-03.4.e1 | `hyalos-os/evidence/contract/choice-security.record` | `replay`, then `audit` | Same outcome as before this pack |

### S-04 One message to a chat webhook

Rule: one templated request per run, which no body can break out of, and no retry.

| ID | Given | When | Then |
|---|---|---|---|
| S-04.1.e1 | Chat kind bound; a stand-in webhook that answers with message `id` `1234` | The guest sends a plain summary | One request with the body inside the template; the record holds the kind, the body and the receipt `discord:1234` |
| S-04.2.e3 | A body that makes the message 2,001 characters | It is performed | `EffectFailed`; no request is sent |
| S-04.2.e1 | A body that would close the template's block | It is performed | `EffectFailed`; no request is sent |
| S-04.2.e2 | A body that holds a mention of everyone and a URL, inside the template | It is posted (developer probe, S-10.1) | The channel shows the text without notifying anyone and without a rendered link |
| S-04.3.e1 | A body that is not UTF-8 | It is performed | `EffectFailed`; no request is sent |
| S-04.4.e1 | A stand-in webhook that answers with an error status | It is performed | `EffectFailed`; exactly one request was received |
| S-04.4.e2 | A stand-in webhook that never answers | It is performed | `EffectFailed` within the tool's limit; one request only |
| S-04.6.e1 | A committed chat-kind record | A replay sends a different body | `ReplayDiverged` |

### S-05 The contract, audit, generator and SDK know the chat kind

Rule: both parsers, replay and the generator agree on exactly the same set of kinds, and nothing pinned changes.

| ID | Given | When | Then |
|---|---|---|---|
| S-05.1.e1 | A good corpus contract with `may_touch` holding the chat kind | Both parsers read it | Both accept it |
| S-05.1.e2 | A bad corpus contract with the chat kind listed before kind `0`, or with a kind neither knows | Both parsers read it | Both refuse it |
| S-05.2.e1 | The second job's contract | `generate.py`, then `--check` | An SDK whose `task.chat.post` calls `effect(1, …)`; the check passes |
| S-05.3.e1 | The triage contract and its committed SDK | `--check` | Passes with no change |
| S-05.4.e1 | The triage contract, which grants kind `0` only; the guest sends the chat kind | On the process backend, on KVM and in replay | `UnknownEffect` |
| S-05.6.e1 | The `hyalos.abi/2` section after the change | The ABI pin test runs | The digest is unchanged |
| S-05.7.e1 | A version 4 record whose guest sends the chat kind (tested as `pre_effect` on a legacy-grants host, since no run can make such a record) | Replay | `UnknownEffect` |

### S-06 A source connector fetches OSV advisories before the run

Rule: the connector either writes a complete framed file that is determined by the replies, or writes nothing.

| ID | Given | When | Then |
|---|---|---|---|
| S-06.1.e1 | A package list with one package that has known advisories | The connector runs | A `hyalos.inputs/2` file that `read_inputs` accepts, holding those advisories |
| S-06.2.e1 | The same list and the same recorded replies | The connector runs twice | The two files are byte-identical |
| S-06.3.e1 | OSV answers one request with an error | The connector runs | No file is written; failure; no reply text is echoed |
| S-06.3.e2 | OSV answers with JSON of an unexpected shape | The connector runs | No file is written; failure |
| S-06.7.e1 | A package list whose packages OSV reports no advisory for | The connector runs | No file is written; the "nothing to triage" status, not the failure status |
| S-06.5.e1 | A connector file whose identity the customer has authorised; one byte is then changed | `task` | A different identity |

### S-07 The audit report states what the record does not prove about its source

Rule: the source limit is stated once, and nothing else in the report moves.

| ID | Given | When | Then |
|---|---|---|---|
| S-07.1.e1 | A passing live record of the second job | `audit` | The report holds the source-and-delivery line once |
| S-07.1.e2 | The committed version 5 triage golden record | `audit` | The report equals its regenerated golden report, which differs from the old one only by that line |
| S-07.2.e1 | A version 1 to 4 golden record | `audit` | The report is byte-identical to its committed golden report |

### S-08 The outsider rule for hyalOS is an ADR

Rule: the rule is recorded once, as a new ADR, and v1's ADR is left untouched.

| ID | Given | When | Then |
|---|---|---|---|
| S-08.1.e1 | `docs/adr/` after the pack | The index is read | A row for the new ADR, whose text states that the rule governs the task's author and not the inputs' writers |
| S-08.3.e1 | ADR-0103 | `git diff` of the pack's commits | No change |

### S-09 The dependency-advisory triage task

Rule: one summary per run, sent only through the chat kind, from inputs within `accepts`.

| ID | Given | When | Then |
|---|---|---|---|
| S-09.3.e1 | Connector inputs with three data records; stand-in model and effect tool | The script runs | Each record's question is asked; exactly one chat effect; the run finishes |
| S-09.4.e1 | Inputs with one more data record than `accepts` allows | `live` or `run` starts | `InputLimit` before the guest loads |
| S-09.1.e1 | The second job's contract | It is parsed | `may_touch` holds the chat kind only |

### S-10 The second job runs live on KVM and its record audits

Rule: the live proof is preceded by recorded probes and ends in a committed record that replays and audits.

| ID | Given | When | Then |
|---|---|---|---|
| S-10.1.e1 | The chosen webhook and OSV | Each is probed once | The request shape, without the credential, and the reply are in a progress file |
| S-10.2.e1 | KVM host, real model, notary and webhook | `live` | `sent: <receipt>` is printed; the summary is in the channel; the record is committed |
| S-10.3.e1 | The committed record with one byte of its body changed | `replay` | `ReplayDiverged`; the audit fails |

## Failure modes

| Failure | Trigger | Expected behaviour | What the user sees | Criterion |
|---|---|---|---|---|
| Contract grants two kinds | A contract with `may_touch` `[0,1]` on `live` | Refused before the guest loads | A one-line refusal | S-01.4 |
| Effect tool missing | The tool is not beside the monitor, or not executable | Refused before the guest loads | A one-line refusal naming the kind | S-01.7 |
| Credential file unsafe | Empty, not a regular file, or group- or world-accessible | Refused before the guest loads | A refusal naming the kind, never the file's bytes | S-01.8 |
| Contract grants another kind than the operator expects | `live … 1` with a contract granting `[0]` | Refused before the guest loads | A one-line refusal | S-02.8 |
| Bindings malformed | The file cannot be parsed, or binds a kind twice | Refused before the guest loads | A one-line refusal | S-02.5 |
| GitHub refuses or redirects | Bad, expired or under-scoped token | `EffectFailed`, no retry | The run ends `EffectFailed` | S-03.6 |
| Tool dies after sending | The tool is killed after its request left | `EffectFailed`; the message may still have been delivered | The run ends `EffectFailed`; the report's line says the record does not show delivery | S-04.4, S-07.1 |
| OSV hangs | A request passes 35 seconds | No file written | Connector exits with a failure | S-06.6 |
| No advisories | Nothing to triage | No file written; no run | Connector exits with its "nothing to triage" status | S-06.7 |
| Granted kind has no binding | The operator forgot to bind a kind | Refused before the guest loads and before any chain link | A one-line refusal that names the kind | S-02.2 |
| Bound credential missing or unreadable | The file was moved, or has the wrong permissions | Refused before the guest loads | A refusal that names the kind, never the credential | S-01.5 |
| Credential leaks into output | An error path formats the credential | Must not happen; the run's output holds none of it | No credential in any output | S-01.3, S-04.5 |
| Ambient `gh` login used | A code path still starts `gh` | Must not happen | No comment is posted without a binding | S-03.2, S-03.5 |
| Body breaks out of the template | Hostile advisory text reaches the summary | `EffectFailed` before any request is sent | The run ends `EffectFailed`; no message appears | S-03.3, S-04.2 |
| Webhook refuses the post or times out | Channel deleted, URL revoked, network down | `EffectFailed`, no retry | The run ends `EffectFailed`; at most one message | S-04.4 |
| Task names an ungranted kind | The script calls an effect that its contract does not grant | `UnknownEffect` | The run ends `UnknownEffect` | S-05.4 |
| Parsers disagree on kinds | One `KINDS` updated without the other | The corpus test fails in CI | A failing test | S-05.1 |
| OSV fetch fails partway | A network error, or a reply of an unexpected shape | No file written | Connector exits with a failure; there is no inputs file to authorise | S-06.3 |
| Fetched inputs exceed `accepts` | The package list grew, or advisories grew | `InputLimit` before the guest loads | The run is refused `InputLimit` | S-09.4 |
| Inputs changed after authorisation | The file was edited or re-fetched | A different task identity | The notary holds no authorisation for it (`NoAuthorisation`) | S-06.5 |
| Report read as proof of the source | The auditor trusts a passing audit | The report states the limit | A source-limit line in the report | S-07.1 |
