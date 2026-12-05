# PRD — hyalOS: the v1 engine runs hyalOS tasks

Tags such as "DN4" and "Trust PT6" name answers the Facilitator gave for the developer at the spec checkpoints on 2026-12-04 (DN for the PRD draft, PT for the Trust reviewer's findings). Each criterion that cites one states the decision in full, so nothing outside this pack is needed to read it.

## Problem

hyalOS and v1 are still two products. A hyalOS task runs only when the operator starts the monitor by hand from `hyalos-os/`, passing it the inputs file, the contract and each credential (context.md §1, "How the pieces this work touches fit together"; §2.1, `hyalos-os/monitor/src/main.rs`, `"live"` arm). The v1 engine never learns that the run happened. Parent ADR-003 (`docs/plans/hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md`, Context) names four duplications that follow:

1. **Two admission paths.** Cedar policy and the operator's approvals decide every v1 job (context.md §2.2, `mint_manifest`). Nothing decides whether a hyalOS contract may run, apart from the operator's choice to type `live`. ADR-0147 says the engine must apply the outsider rule to "a signed contract" (context.md §2.2, `docs/adr/0147-the-hyalos-outsider-rule.md:61`), and no code does that yet.
2. **Two credential holders.** v1 keeps provider keys in `provider.keys`, which only the broker reads (context.md §2.4). The monitor gets effect credentials from the operator's `~/.config/hyalos-spike/bindings`, and `attest` reads `~/.config/hyalos-spike/anthropic.key` itself (context.md §2.4, §2.5). The connectors pack built only the monitor's receiving end of the handoff (`docs/plans/hyalos-kernel-connectors/README.md`, Out).
3. **Two unlinked accounts of one run.** No event in the signed log names a hyalOS run, its record or its outcome (context.md §2.3; §1, "A search of `hyalos-os/` for `events.db` …").
4. **Two permission languages, at risk.** If admission is designed alone, the contract could grow into a second policy language, or the manifest could grow task fields (ADR-003, Decision).

All of this has to fit in the 1,406 lines left in the trusted core's budget (context.md §1, "Line budgets").

## Users and jobs

- **Operator:** runs the v1 engine, writes the Cedar policy, signs approvals with `operator.key`, and holds the provider and connector credentials.
- **Customer (verifier):** the outsider who authorises a task identity, runs the notary, and checks a hyalOS record with `hyalos-verify`. They never see the operator's event log.
- **Maintainer:** keeps the trusted core and hyalOS within their line budgets and their dependency rules, and reviews trusted-core changes.

**Jobs.**

- Operator: "When I want a bounded task to run over untrusted input, I want to start, admit and track it the same way I run any v1 step, so I can keep one policy, one credential store and one account of everything my engine did."
- Customer (verifier): "When I receive a hyalOS record, I want to check it with the tools I already have and nothing from the operator's engine, so I can trust it without trusting the operator's log."
- Maintainer: "When the engine learns to run hyalOS tasks, I want the trusted core to stay within budget and free of hyalOS crates, so I can keep reviewing and counting the trusted base."

## Goals

- G1. The v1 engine admits, starts, tracks and ends a hyalOS task as a distinct kind of step, by starting the monitor as its own process. hyalOS does not become a `Substrate`.
- G2. Cedar policy and the operator's approval rule are the only things that decide whether a signed contract may run. The contract says what the task may do, and the manifest gains no task fields.
- G3. Every credential a hyalOS task uses comes from v1's store. Each process that needs one receives only the credential it needs, and never through its environment.
- G4. The signed event log links each engine-started hyalOS run to its record by hash and outcome. It holds no task data, and a verifier still never needs the log.
- G5. One first joint use runs end to end through the engine: the connectors pack's OSV advisory-triage job, started by two `hyalos` commands, a fetch and then a run, with the operator's one signature of the printed program between them on its first use, after one-time setup (decided 2026-12-04, DN4; ADR-005). Parent ADR-003's candidate, v1's reader step, is replaced as the first joint use and deferred (Non-goals).
- G6. The v1 coding workflow keeps running as it does today, and does not depend on hyalOS.
- G7. The trusted core stays within its 30,000-line budget and hyalOS stays within its 12,000-line budget.

## Non-goals

- Moving hyalOS into `core/`, or adding a dependency from any `core/` crate on a `hyalos-os/` crate (ADR-001; context.md §1).
- Making hyalOS a `Substrate` driver (parent ADR-003, option 2).
- Running build or test jobs on hyalOS. They stay on the microVM substrate.
- A connector catalogue, and more than one effect per run (connectors pack, Out).
- Private task data (parent `coverage.md`, Parked), and attested source reads (connectors pack, Open questions).
- Turning the contract into a second policy language, or adding task fields to the manifest.
- Changing what `hyalos-verify` or the audit read: neither gains a dependency on the event log.
- Changing ADR-0103's issue-writer gate for v1 issues. ADR-0147 leaves it unedited.
- Running the notary for the customer, or changing the customer's authorisation at the notary (`hyalos-os/RECORD.md:61-70`).
- Raising either line budget.
- Moving v1's reader step, or `fix_issue`'s `triage`, onto hyalOS. It needs a GitHub-issue source connector and a contract equal to the reader's four outputs (context.md §2.7), and it would make `fix_issue` need KVM. Deferred to a follow-up issue (decided 2026-12-04, DN4, DN8).
- An MCP tool that starts a hyalOS task. Starting one is a CLI command only (decided 2026-12-04, DN11).
- Putting the audit's verdict in the event log. The audit is the customer's, and runs later against the public log (decided 2026-12-04, DN3).

## Success measures

- M1. The first joint use runs from `hyalos` commands on the operator's machine (fetch, then run; S-07.5), with no command typed in `hyalos-os/`. Its run ends with `task.completed` in the event log.
- M2. An engine-started hyalOS run reads no credential from `~/.config/hyalos-spike/`. The only lasting copy of every credential it uses is in v1's store.
- M3. For every engine-started hyalOS run that produced a readable record (ADR-013) and whose monitor exit the engine saw, the event log holds one link event, and its record hash matches the record file the run wrote.
- M4. `hyalos-verify` gives the same exit code for the joint use's record with or without the operator's `events.db` present.
- M5. `cargo xtask lines` exits 0 on the merged result, with the trusted core at or below 30,000 lines, every part budget held, and hyalOS at or below 12,000 lines.
- M6. The shipped `fix_issue` workflow passes its existing tests unchanged, on a host where no hyalOS monitor is installed.

## Non-functional requirements

| Quality | Target |
|---|---|
| Performance | none: the step's time is the monitor's run and its attested calls (about 1.9 s and 650 MB peak per call, parent README "What the spike measured"), which this pack does not change. The run's `--minutes` bounds it (S-01.5). |
| Reliability | Fail closed. Every hyalOS step that writes `job.started` ends with exactly one `job.ended`: succeeded, failed with a reason code, deadline exceeded, or held. A failed admission, missing credential, monitor refusal or crash, or unreachable notary never leaves the step started and unended. |
| Security | A credential reaches only the one process that uses it, through a descriptor or an equivalent channel; the monitor may hold a descriptor only to forward it unread (S-03.6). Same-user processes the step starts are not confined from v1's store by path; only the guest is (S-03.2). It never travels in an environment variable or an argument list, and never appears in `Debug` output, an error message, a log line or an event (`CLAUDE.md:25-26`, `:63`). The outsider rule holds even under an operator policy that permits everything. |
| Privacy | The event log holds only the job, the task identity, the program digest, the record's hash and its outcome for a hyalOS run. It never holds input records, answers, effect bodies, destinations or credentials. |
| Accessibility | none: the work adds CLI output and log events, and no user interface. |
| Observability | The event log shows, for each hyalOS step, when it started and ended, its task identity, its outcome and reason code, the credential tier it ran under, and the link to its record. |
| Compatibility / portability | Event logs written at schema version 26 and states at `STATE_VERSION` 19 still load. Existing workflow files run unchanged. A host with no hyalOS monitor, and no `/dev/kvm`, runs every v1 workflow without a hyalOS step exactly as today. |
| Maintainability | This pack adds at most 1,000 counted trusted-core lines net (S-08.4). Trusted core at or below 30,000 lines, with every part budget held. hyalOS at or below 12,000 lines. No `core/` → `hyalos-os/` crate edge. Every command in context.md §4 passes. |

## Assumptions

| Assumption | How to validate | If false | Probe |
|---|---|---|---|
| The monitor can be started by a process other than the operator's shell, with its ledger directory, signing key and helper paths given to it, and without reading `~/.config/hyalos-spike/`. | Read `hyalos-os/monitor/src/main.rs` (`"live"` arm), `hyalos-os/monitor/src/ledger.rs:45` and `hyalos-os/monitor/src/bindings.rs:16` for paths that are hard-coded or taken from `$HOME`. | The monitor needs changes to accept those paths, which costs hyalOS lines against its 859 left. | false: the ledger key, bindings and `anthropic.key` paths are fixed under `$HOME/.config/hyalos-spike/` (`hyalos-os/monitor/src/ledger.rs:44-45`, `hyalos-os/monitor/src/bindings.rs:16`, `hyalos-os/attest/src/main.rs:174-178`), the ledger directory is the relative `ledger` (`hyalos-os/monitor/src/main.rs:872`), and a fresh `HOME` is refused `cannot open the ledger` (connectors `progress/slice-11.md:137`). The If-false text applies: S-09 asks for those changes. |
| The monitor reports its outcome, and where its record is, through its exit status and output, without the engine having to read task data. | Read `hyalos-os/monitor/src/main.rs:897-907` and `:1055-1083`, then run a stub `live` and capture stdout, stderr and the exit code. | The monitor needs a small reporting change, or the engine must read the record file itself. | held on the read part: exit 0 with `committed:`, `ok:` and `sent:` lines (`hyalos-os/monitor/src/main.rs:895-908`), `refused: …` and exit 1 (`:1070-1075`); the record path is the caller's argument. The monitor prints no record hash, so the engine hashes the record file (S-05.1). The stub `live` run was not run: changes state. |
| The engine process can start the monitor while the monitor still reaches `/dev/kvm`, the machine runner, `attest`, the effect tool, the notary and the public log. | Compare what the engine gives a child it starts (`core/hyalos/src/launch.rs:154-205`: a cleared environment, its own process group; the broker confines itself) with what a KVM `live` run opens and spawns, then start one from the engine. | The adapter needs a different start for the monitor, and the security review must record it. | not run: needs the adapter. Read part: `launch_confined` only checks Landlock exists and the child confines itself (`core/hyalos/src/confine.rs:1-4`); `env_clear` would drop `HOME`, `HYALOS_KERNEL`, `HYALOS_ATTEST` and the notary variables the monitor reads today (`hyalos-os/monitor/src/live.rs:76-82`, `:94-104`). |
| Anthropic still issues the credential lengths that ADR-0141 pins (106 and 108 bytes), and the operator can hold one in v1's store. | Measure the operator's current `~/.config/hyalos-spike/anthropic.key` and compare it with `CREDENTIAL_LENGTHS` (`hyalos-os/attest/src/lib.rs:59`). | Attested calls cannot run from v1's store until ADR-0141 is amended. | not run: needs the operator's key, which no agent reads. Repository facts: `CREDENTIAL_LENGTHS` is `[106, 108]` (`hyalos-os/attest/src/lib.rs:59`); the developer replaced the key and passed the canary on 2026-12-04 (connectors `progress/slice-11.md:33`, `:42`). |
| The OSV advisory-triage job runs from its committed task files (`hyalos-os/tasks/advisories/`) with no step that needs the developer at a keyboard, once its source connector, credentials and notary settings are given to it. | Read `docs/plans/hyalos-kernel-connectors/progress/slice-11.md`, "The developer's run", and list every command and prompt it used. | The joint use keeps a developer step, and S-07.1 is proven on the developer's host only. | held on the record: one unattended pass on `bot1` (connectors `progress/slice-11.md:121`), no stdin read in `ledger.rs` or `live.rs`. That run used the committed `fetched.input`, not a fresh fetch (`:84`). |
| A live run's public-log write and timestamp request need no interactive prompt, so the run can go unattended from the engine. | Read `docs/plans/hyalos-kernel-connectors/progress/slice-11.md`, "The developer's run", and run a stub `live` with no TTY attached. | The adapter must pass the prompt through, or the joint use stays a hand-attended run. | held on the read part: no stdin, prompt or terminal read in `hyalos-os/monitor/src/ledger.rs` or `live.rs` outside the pipe to a tool; a stub run printed `Bitcoin timestamp requested: true` unattended (connectors `progress/slice-11.md:40`). The stub run with no TTY was not run: changes state. |
| The shipped Cedar schema can take what admission needs without changing the outcome of any existing request. | Run `cargo test -p hyalos-policy` and `cargo test -p hyalos-engine` before and after the schema change. Check that every existing policy test gives the same decision. | Admission needs its own policy document, which risks two admission paths. | not run: needs the schema change. The set test is `core/policy/tests/shipped.rs:114`. |
| The trusted-core lines admission, the link event, the handoff and the adapter need fit in the 1,406 left, or code can be removed to pay for them. | After design, estimate each part's counted lines with `count_rust` rules (`crates/xtask/src/main.rs:478`). Name the removable code. | The pack must name more code to remove, or a new ADR must decide the budget. | now estimated at about 865 of 1,000 in design.md §1 and plan.md; the measured fit is known only once built. Baseline 28,594, 1,406 left (`cargo xtask lines` at `f11959f`). |
| The customer's notary can be reached from the operator's host while the engine runs a step. | Run the joint use against the customer's notary from the engine host. | The joint use runs against a local notary, and M1 is shown only on that setup. | not run: needs a notary and the network. |

## Story map

| Set up and admit | Hand over credentials | Run and track the step | Link the record | Use it end to end | Keep v1 and the budget whole |
|---|---|---|---|---|---|
| S-09, S-02 | S-03, S-04 | S-01 | S-05 | S-07 | S-06, S-08 |

## Stories and acceptance criteria

### S-01 Run a hyalOS task as a step

As the operator, I want the engine to start, track and end a hyalOS task as a step of a v1 run, so that every run my engine makes has one account in my event log.

- **S-01.1** Given a v1 task whose one step is a hyalOS step whose contract is admitted, when the run reaches that step, then the engine starts the monitor as its own process and writes `job.started` for the step, with no `Substrate` chosen for it (context.md §2.1, `job_started`; §2.1, `core/substrate/src/lib.rs:32`, kept).
- **S-01.2** Given a hyalOS step whose monitor exits successfully, when the engine learns the outcome, then it writes `job.ended` with outcome `succeeded`, unless the record file is there and cannot be read (ADR-013: `failed os.record_unreadable`), and the run continues to its next step or to `task.completed` (context.md §2.1, `end`, `complete`).
- **S-01.3** Given a hyalOS step whose monitor refuses or exits non-zero, when the engine learns the outcome, then it writes `job.ended` with outcome `failed` and a reason code. No free text from the monitor is copied into the log (context.md §2.1, `main` "refused: …"; §3, `Failure::new`).
- **S-01.4** Given a hyalOS step still running when the operator interrupts the run (Ctrl-C, `SIGTERM` or the cancel file, `core/hyalos/src/interrupt.rs:19-26`), when the engine sees the interrupt, then it stops the monitor and every process it started, and writes `job.ended` with outcome `failed` and reason `run.interrupted`, as for every v1 job (revised at the design checkpoint on 2026-12-04, ADR-010).
- **S-01.5** Given a hyalOS step whose monitor has not exited by the step's deadline, when the deadline passes, then the engine stops the monitor, and every process it started, and writes `job.ended` with outcome `deadline_exceeded` (context.md §2.3, `JobOutcome`). The deadline is the run's `--minutes` (context.md §2.1, `Request`; decided 2026-12-04, DN5).
- **S-01.6** Given any hyalOS step, when the engine starts the monitor, then the monitor's environment and argument list carry no credential.
- **S-01.7** Given a hyalOS step, when the engine starts the monitor, then it starts it with a cleared environment and an explicit list of variables built from v1's settings (S-09.1). No `HYALOS_TRUST_*` or `HYALOS_TEST_*` variable ever reaches it, whatever the engine's own environment holds (Trust PT6; decided 2026-12-04).
- **S-01.8** Given a step whose host cannot run it (no hyalOS install named in v1's settings, a missing binary or kernel image, no `/dev/kvm`, or missing notary settings), when the run is requested, then it is refused before `task.created` with a reason code, as `drive` refuses a run with no ready substrate (context.md §2.1, `drive`; Trust PT5; decided 2026-12-04).
- **S-01.9** Once `task.created` is written, every failure ends the step with one `job.ended`: `held` only for an unsigned program, `deadline_exceeded` at the deadline (measured on the engine's monotonic clock), and otherwise `failed` with a reason code. A non-zero monitor exit is one generic reason code, and an exit by signal another; the monitor's text is never parsed or copied (Trust PT5, PT9, PT10; decided 2026-12-04).

### S-02 Admit a signed contract by policy

As the operator, I want my Cedar policy and my approval rule to decide whether a signed contract may run, so that one admission path governs everything my engine runs.

- **S-02.1** Given a program the operator signed, whose effect kinds the operator's Cedar policy allows, when the run reaches its step, then the step is admitted and the monitor starts (context.md §2.2, `release_issue_by_policy`, `policies`). A program is the guest, the contract (input record 0) and the contract's `code` records, and never the data records (`hyalos-os/RECORD.md:22` names the contract and `code` records; leaving out the data records is this pack's rule, design C11). The operator signs it by a v1 decision, signed with `operator.key`, that names the program's digest (decided 2026-12-04, DN1).
- **S-02.2** Given a program the operator did not sign, when the run reaches its step, then the monitor does not start and the step is held for the operator's decision on that exact program digest (context.md §2.2, ADR-0147 `:29-61`).
- **S-02.3** Given a program the operator signed, with one byte of its guest, contract or code records changed afterwards, when the run reaches its step, then it is treated as unsigned, because its program digest has changed. A changed data record does not change the program digest (context.md §2.2, `task_v5`).
- **S-02.4** Given a signed contract whose `may_touch` names an effect kind the operator's policy forbids, when the run reaches its step, then the step is refused by policy, the monitor does not start, and the run ends the step `failed` with a reason code (context.md §2.2, `mint_manifest`, `asks`).
- **S-02.5** Given an operator policy that permits every action, when an unsigned program's step is reached, then it still waits for the operator, because the outsider rule for a hyalOS program is a new baseline rule, and an operator policy cannot remove the baseline (context.md §2.2, `baseline.cedar`, and ADR-0147 `:61`).
- **S-02.6** Given a signed program whose data records were written by a stranger, when the run reaches its step, then who wrote the inputs does not gate admission (context.md §2.2, ADR-0147).
- **S-02.7** Given the change is merged, when the manifest tests run, then the pinned manifest bytes in `core/types/tests/manifest.rs` are unchanged, and `Manifest` has no task field (context.md §1, Conventions; §2.1, `Manifest`).
- **S-02.8** Given the MCP server, when any MCP tool is called, then none of them approves or admits a contract. Any new MCP tool has its thin-CLI command in the same change (context.md §1, Conventions, `CLAUDE.md:21`).
- **S-02.9** Given the operator wants a program to run, when they sign it, then they run a `hyalos` decision command that names the program digest. It is added to `tools_cmd::DECISIONS`, has no MCP twin and is never run by an agent. The decision stands until a later operator decision revokes it. A decision signed by any key other than `operator.key` is refused by the log's approvals check (`hyalos log verify`) (context.md §2.2, `approvals.rs`; Trust PT8, PT10; decided 2026-12-04).

### S-03 Hand the effect credential from v1's store

As the operator, I want the one effect credential a task needs to come from v1's store, so that I hold my credentials in one place and a task is handed no other (S-03.2 says what same-user processes can still reach).

v1's store is v1's config directory (context.md §2.4, `paths.rs`). The operator's effect bindings and each credential file move there from `~/.config/hyalos-spike/` (decided 2026-12-04, DN9).

- **S-03.1** Given v1's store holds a credential for the effect kind the admitted contract may touch, when the step runs, then the monitor receives that credential through the descriptor handoff the connectors pack built, and the effect tool uses it (context.md §2.4, `hand_over`, `run_tool`, `credential`).
- **S-03.2** Given v1's store holds credentials for effect kinds `0` and `1`, and the contract may touch only `0`, when the step runs, then only kind `0`'s credential is handed over, and kind `1`'s is handed to no process the step started and opened by none. The processes the step starts run as the engine's user and could reach it by path; only the guest's machine runner is confined, and the security page says so (developer, 2026-12-04).
- **S-03.3** Given the contract may touch a kind for which v1's store holds no credential, when the step is about to start, then it fails closed before the monitor starts, with a reason code that does not echo any credential or its path's contents.
- **S-03.4** Given a credential exists only under `~/.config/hyalos-spike/`, and not in v1's store, when an engine-started step runs, then that credential is not used, and the step fails closed `os.bindings_unusable` or `os.effect_credential_missing` (context.md §1, "The ledger's signing key …"; §2.4, `bindings.rs`).
- **S-03.5** Given a contract whose `may_touch` is empty, when the step runs, then no effect credential is handed over.
- **S-03.6** Given a step that needs credentials, when it starts, then the engine opens each credential file the step needs in v1's store, never reads it, and passes the open descriptors to the monitor. The monitor forwards each to the one tool that uses it without reading it. Its argument list and environment name no credential and no path into `<config>/hyalos-os/`; the only path into v1's config directory it is given is the hyalOS ledger directory (ADR-009). The bindings it receives hold only the admitted kind's line, whose credential path it never opens while it holds that credential's descriptor (Trust PT4; decided 2026-12-04).

### S-04 Bring the model credential to the TLS prover

As the operator and as the customer, I want attested model calls to use a provider credential from v1's store inside the TLS prover, so that one store holds it and the presentation still hides it.

- **S-04.1** Given v1's store holds a provider credential that `attest` accepts, when the task asks a question, then `attest` uses that credential and does not read `~/.config/hyalos-spike/anthropic.key` (context.md §2.5, `home`, `credential`). The credential is a bearer credential of a pinned length (ADR-0141), kept in v1's config directory as its own file, `hyalos-os/model.key`, apart from `provider.keys`, which stays the broker's alone (decided 2026-12-04, DN2, DN7).
- **S-04.2** Given any attested call, when the credential reaches `attest`, then it travels through no environment variable and no argument list (context.md §2.5, `NOTARY_SETTINGS`, `infer` "does not clear the rest").
- **S-04.3** Given a contract whose `questions` is above 0 and v1's store holds only a credential `attest` refuses (an `sk-ant-api` key, or a length outside 106 and 108), when the step is about to start, then it fails closed before any notary contact, with a reason code (context.md §2.5, `pinned_credential`, `CREDENTIAL_LENGTHS`).
- **S-04.4** Given any hyalOS step, whether or not a credential leaves the broker, when `job.started` is written, then its credential tier is not `BrokerHeld` (context.md §2.3, `CredentialTier` comment). It is a new tier that says a hyalOS tool held the credential by descriptor; design names it (decided 2026-12-04, DN10).
- **S-04.5** Given an attested call made this way, when the customer checks its presentation, then the credential's bytes are hidden exactly as they are today (context.md §5, presentation).
- **S-04.6** Given an attested call, when `attest` reaches the notary, then the operator's transport private key also comes from v1's store by descriptor, like the model credential (S-03.6), and the notary's address and public keys come from v1's settings (S-09.1), never from `~/.config/hyalos-spike/` (Trust PT2; decided 2026-12-04).
- **S-04.7** Given a contract whose `questions` is above 0 and no model credential in v1's store, when the step starts, then it ends `failed` with a reason code before the monitor starts. A contract with `questions` 0 needs no model credential (Trust PT4; decided 2026-12-04).

### S-05 Link the record in the event log

As the operator, I want the event log to name each hyalOS run's record by hash and outcome, so that my account and the customer's evidence are linked without my log holding task data.

- **S-05.1** Given a hyalOS step whose monitor wrote a record, when the step ends, then the event log holds one event naming the step's job, its task identity, its program digest, the SHA-256 of the record file and the run's outcome: `os.ok`, or another reason code as S-05.8 says (decided 2026-12-04, DN3).
- **S-05.2** Given a run whose inputs, answers or effect body contain a distinctive string, when the run ends, then no byte sequence of that string appears in `events.db`, and neither does the destination or any credential.
- **S-05.3** Given the change is merged, when the schema tests run, then `SCHEMA_VERSION` is 27, the payloads of both new events (`program.decided` and `record.linked`) and the `descriptor_held` tier are pinned in `core/types/tests/schema.rs`, the all-kinds test `core/engine/tests/origin_and_time.rs` covers both, and the pinned state image in `core/engine/tests/image_records.rs` is updated for them (context.md §1, Conventions; §2.3, `SCHEMA_VERSION`, `schema.rs`, all-kinds tests).
- **S-05.4** Given either new event, when anything other than its `Engine` method tries to write it (a raw `submit`, or the broker), then it is refused (context.md §1, Conventions, `CLAUDE.md:60`; §2.3, `may_come_from`).
- **S-05.5** Given an event log written at schema version 26, when the engine opens it, then it loads, and its events replay into the same state as before.
- **S-05.6** Given a joint-use record and its links, when the customer runs `hyalos-verify` with and without the operator's `events.db` present, then the exit code is the same (context.md §1, "A hyalOS run's evidence …"; §2.3, `audit.rs`).
- **S-05.7** Given a hyalOS step whose monitor refused before it wrote any record, when the step ends, then no event claims a record hash for it, and its `job.ended` carries the reason code.
- **S-05.8** Given a monitor that exits, when a readable record file exists at the step's record path (ADR-013), then the link event is written with the monitor's outcome: `os.ok` on exit 0, `os.monitor_failed` on any other exit, and `os.monitor_signalled` when it was killed by a signal, the engine's own at a deadline or an interrupt included. The step's `job.ended` carries the step's reason code (S-01.9), even when an effect or a timestamp failed after the record was committed. With no record file, no link event is written (Trust PT5; decided 2026-12-04).

### S-06 Keep the v1 coding workflow working

As the operator, I want my coding runs to work as they do today, so that adopting hyalOS tasks never puts my coding jobs at risk.

- **S-06.1** Given a host with no hyalOS monitor installed and no `/dev/kvm`, when the operator runs `hyalos run --issue-number` with the shipped `fix_issue` workflow, then it runs as it does today (context.md §2.6, `fix_issue`, `FIX_ISSUE`). `fix_issue` does not change (decided 2026-12-04, DN8).
- **S-06.2** Given a coding run, when its actor job starts, then it runs in a sandbox on a substrate, with the broker holding its credentials, as today (context.md §2.6, `actor.rs`, `choose`).
- **S-06.3** Given a workflow file accepted before this change, when it is loaded, then it is accepted and runs with the same steps.

### S-07 Run the first joint use end to end

As the operator, I want to run the first joint use with `hyalos` commands alone (a fetch, then a run; S-07.5), so that hyalOS tasks become part of my everyday engine runs rather than a separate tool.

- **S-07.1** Given the operator's credentials in v1's store, an admitted contract for the first joint use, a notary, and a KVM host, when the operator runs the `hyalos` run command over the inputs the fetch command wrote (S-07.5), then the run writes `task.created`, the hyalOS step's `job.started`, `job.ended` and link event, and `task.completed`, and no command was typed in `hyalos-os/`. The task is the OSV advisory-triage job (`hyalos-os/tasks/advisories/`), its inputs fetched by its source connector through the fetch command (decided 2026-12-04, DN4; ADR-005).
- **S-07.2** Given that run's record and its public-log links, when the customer runs `hyalos-verify` and the audit, then the verifier exits 0 and the audit verdict is passed (context.md §2.3, `audit.rs`; §4).
- **S-07.3** Given the same run, when the notary cannot be reached, then no effect is sent, the step ends `failed` with a reason code, and the run ends without claiming success.
- **S-07.4** Given the same run, when the operator lists the run's events, then the operator can tell from them which task identity ran, whether it succeeded, and which record proves it.
- **S-07.5** Given the customer authorises one exact task identity, inputs included (context.md §2.2, `RECORD.md:61-70`), when the operator runs the joint use, then, after the one-time setup (S-09), it is two `hyalos` commands, with the operator's signature (S-02.9) on the program the fetch prints made between them the first time: a fetch that runs the source connector, writes the framed inputs and prints the task identity for the customer to authorise, and a run that takes those inputs and the customer's authorisation identifier. The identifier is not a secret and is an argument; the authorisation rule is unchanged (Trust PT1; decided 2026-12-04).
- **S-07.6** Given the developer proves the joint use on `bot1`, when no outside customer is available, then the developer may run the notary and authorise as the customer, and the evidence states that it did (Trust PT8; decided 2026-12-04).

### S-08 Stay within budget, with hyalOS in its own workspace

As the maintainer, I want the integration to fit the trusted core's budget and keep hyalOS out of `core/`, so that the trusted base stays small enough to review.

- **S-08.1** Given every slice merged, when `cargo xtask lines` runs, then it exits 0. The trusted core is at or below 30,000 lines, every part budget holds, and hyalOS is at or below 12,000 lines (context.md §1, "Line budgets").
- **S-08.2** Given every slice merged, when the dependency graph of every `core/` crate is listed, then no `core/` crate depends on a `hyalos-os/` crate, and any new `core/` crate or edge is in the `CORE` table (context.md §1, `CORE`, ADR-001).
- **S-08.3** Given every slice merged, when CI runs every command in context.md §4, then each exits 0, with the KVM, Landlock and core-file tests run rather than skipped.
- **S-08.4** Given every slice merged, when `cargo xtask lines` runs, then the trusted core is at most 1,000 counted lines above the 28,594 it held at `f11959f`. Code removed from `core/` counts against what is added (decided 2026-12-04, DN6).

### S-09 Set up hyalOS under v1

As the operator, I want one place in v1's configuration that says where hyalOS is installed and how it reaches the notary and the public log, so that the engine starts the right programs with the right keys and nothing else.

- **S-09.1** Given v1's config directory, when the operator sets up hyalOS, then one settings file there names the hyalOS install directory and the notary's address and public keys. It holds no secret. The engine starts the monitor and every helper only from that directory, and never looks one up on `PATH`. The monitor gets a fixed `PATH` of system directories for the `openssl` its ledger runs (context.md §1; Trust PT2, PT7; decided 2026-12-04).
- **S-09.2** Given hyalOS set up under v1, when the monitor needs its ledger signing key and ledger directory, then they live in a directory of their own inside v1's config directory that holds no other key. A `hyalos` command creates the ledger key once, and another prints its public half for the customer's `hyalos-verify --operator-public` (context.md §1; Trust PT3; decided 2026-12-04).
- **S-09.3** Given an operator with today's `~/.config/hyalos-spike/` files, when they move to the engine, then a page in `docs/operations/` names each file, where it goes in v1's config directory (or, for the customer's `notary.pub`, that it stays outside it) and the command that checks it. Moving files is the operator's step; no agent reads or moves a credential (Trust PT8; decided 2026-12-04).
- **S-09.4** Given the monitor, `attest`, the tools and the source connector, when the engine starts them, then each still runs if started by hand from `hyalos-os/` as today, because every path the engine gives them is optional and the hand run's defaults stay (the connectors pack's evidence must still replay; context.md §2.4).

## Rules and examples

### S-01 Run a hyalOS task as a step

Rule: every hyalOS step that starts ends with exactly one `job.ended`, whose outcome follows how the monitor ended.

| ID | Given | When | Then |
|---|---|---|---|
| S-01.1.e1 | An admitted advisory-triage program | The run reaches the step | The monitor starts as its own process, and `job.started` is written with no `Substrate` chosen, naming substrate `hyalos` (C14b) |
| S-01.2.e1 | The monitor exits 0 | The engine reads the outcome | `job.ended` is `succeeded`, then `task.completed` follows |
| S-01.3.e1 | The monitor prints `refused: …` and exits 1 | The engine reads the outcome | `job.ended` is `failed` with a reason code, and the `refused:` text is not in the log |
| S-01.3.e2 | The monitor is killed by a signal mid-run | The engine sees it exit | `job.ended` is `failed` with a reason code, never left unended |
| S-01.4.e1 | The monitor is running | The operator presses Ctrl-C | The monitor's session is stopped, and `job.ended` is `failed` with `run.interrupted` |
| S-01.5.e1 | The monitor is still running at the step's deadline | The deadline passes | The monitor, its machine runner and its tools are stopped, and `job.ended` is `deadline_exceeded` |

Rule: no credential is ever in the monitor's environment or argument list.

| ID | Given | When | Then |
|---|---|---|---|
| S-01.6.e1 | A step whose contract may touch kind `0` | The monitor starts | Neither its environment nor `/proc/<pid>/cmdline` holds the kind `0` token |
| S-01.6.e2 | The operator's own shell exports an Anthropic key | The engine starts the monitor | That key is not in the monitor's environment |

Rule: the monitor starts only from v1's settings, and every failure after `task.created` ends the step once.

| ID | Given | When | Then |
|---|---|---|---|
| S-01.7.e1 | The engine's own environment holds `HYALOS_TRUST_LOG_DIR` | The monitor starts | The monitor's environment has no `HYALOS_TRUST_*` variable |
| S-01.7.e2 | v1's settings name the install directory and notary | The monitor starts | Its environment holds exactly the listed variables |
| S-01.8.e1 | v1's settings name no hyalOS install | The run is requested | Refused before `task.created` with a reason code |
| S-01.8.e2 | The host has no `/dev/kvm` | The run is requested | Refused before `task.created` with a reason code |
| S-01.9.e1 | The monitor exits 1 | The step ends | `job.ended` `failed` with the one generic code |
| S-01.9.e2 | The monitor is killed by `SIGKILL` | The step ends | `job.ended` `failed` with the signal code |

### S-02 Admit a signed contract by policy

Rule: a step starts only when the operator signed its exact program digest and Cedar allows what its contract may touch.

| ID | Given | When the run reaches the step | Then |
|---|---|---|---|
| S-02.1.e1 | Program signed by the operator, `may_touch` `[1]`, policy allows kind `1` | — | Admitted, and the monitor starts |
| S-02.2.e1 | Program signed by no one | — | The monitor does not start, and the step is held for the operator |
| S-02.3.e1 | Signed program, then one byte of the contract's `questions` changed | — | Treated as unsigned, and it is held |
| S-02.3.e2 | Signed program, run again over freshly fetched data records | — | Still signed: admitted, since the data records are not in the program digest |
| S-02.4.e1 | Signed program, `may_touch` `[1]`, policy forbids kind `1` | — | Refused by policy, the step ends `failed` with a reason code, and the monitor never starts |
| S-02.4.e2 | Signed program, `may_touch` `[]`, any policy | — | No effect kind is asked about. Admission depends only on the signature and on the rest of the policy |
| S-02.5.e1 | Operator policy permits every action, program unsigned | — | Still held for the operator |
| S-02.6.e1 | Signed advisory-triage program over OSV records written by strangers | — | Admitted. Who wrote the inputs is not asked |

Rule: admission adds nothing to the manifest and no deciding MCP tool.

| ID | Given | When | Then |
|---|---|---|---|
| S-02.7.e1 | The merged change | `core/types/tests/manifest.rs` runs | The pinned bytes are unchanged |
| S-02.8.e1 | The MCP server's tool list | It is compared with `tools_cmd.rs` `COMMANDS` and `DECISIONS` | No tool approves or admits a contract, and every new tool has a CLI twin |
| S-02.8.e2 | A client calls an MCP tool with a contract to approve | The call is made | It is refused: approval goes through the operator's signed decision only |

Rule: a program is signed only by the operator's decision command, and stays signed until revoked.

| ID | Given | When | Then |
|---|---|---|---|
| S-02.9.e1 | The operator runs the decision command for a program digest | The run reaches the step | Admitted |
| S-02.9.e2 | A later operator decision revokes that digest | The run reaches the step | Held for the operator |
| S-02.9.e3 | A decision naming the digest signed with a key that is not `operator.key` | The log is checked | `hyalos log verify` refuses the log: the decision fails the approvals check, as any v1 human decision under another key does. Admission reads only the state, and `os sign` writes a decision only under `operator.key` |

### S-03 Hand the effect credential from v1's store

Rule: the step receives exactly the effect credential its contract's kind needs, from v1's store, or it does not start.

| ID | Given | When the step runs | Then |
|---|---|---|---|
| S-03.1.e1 | v1's store holds the kind `1` Discord webhook URL, `may_touch` `[1]`, as the advisory-triage contract grants (`hyalos-os/tasks/advisories/contract`) | — | The effect tool posts with that credential, received on descriptor 3 |
| S-03.2.e1 | v1's store holds kind `0` and kind `1` credentials, `may_touch` `[0]` | — | Only kind `0`'s credential is opened for the step |
| S-03.3.e1 | `may_touch` `[1]`, no kind `1` credential in v1's store | — | Fails closed before the monitor starts, with a reason code |
| S-03.3.e2 | The kind `0` credential in v1's store is empty or over 4,096 bytes | — | Fails closed with a reason code, and the credential's bytes are in no message |
| S-03.4.e1 | A kind `0` token only in `~/.config/hyalos-spike/` | — | Not used, and the step fails closed as in S-03.3.e1 |
| S-03.5.e1 | `may_touch` `[]`, `questions` 0 | — | No credential is opened for the step |
| S-03.6.e1 | `may_touch` `[1]`, `questions` 0 | The monitor starts | It holds one descriptor for kind `1`'s credential and one for kind `1`'s bindings line, and its argument list and environment name no path into `<config>/hyalos-os/` |
| S-03.6.e2 | The effect tool runs | It reads descriptor 3 | It holds the credential, and the monitor never read it |

### S-04 Bring the model credential to the TLS prover

Rule: `attest` gets the provider credential from v1's store, through no environment or argument, or the step does not start.

| ID | Given | When | Then |
|---|---|---|---|
| S-04.1.e1 | v1's store holds a 108-byte bearer credential | The task asks a question | `attest` uses it, and `~/.config/hyalos-spike/anthropic.key` is not opened |
| S-04.2.e1 | Any attested call | `attest` is started | Its environment and argument list hold no credential bytes |
| S-04.3.e1 | `questions` above 0, and v1's store holds only an `sk-ant-api` key | The step is about to start | Fails closed before any notary contact, with a reason code |
| S-04.3.e2 | `questions` above 0, and v1's store holds a 107-byte credential | The step is about to start | Fails closed with a reason code that does not echo it |
| S-04.4.e1 | Any hyalOS step, the model credential handed over or not (ADR-012) | `job.started` is written | Its credential tier is not `BrokerHeld` |
| S-04.4.e2 | A v1 reader step in a coding run | Its `job.started` is written | Its tier is still `BrokerHeld` |
| S-04.5.e1 | A presentation from such a call | The customer's attestation check reads it | The credential's bytes are hidden, and the check passes as today |
| S-04.6.e1 | An attested call | `attest` loads the transport key | It comes by descriptor from v1's store, and `~/.config/hyalos-spike/` is not opened |
| S-04.6.e2 | v1's settings lack the notary's address | The run is requested | Refused before `task.created` (S-01.8) |
| S-04.7.e1 | `questions` 17 and no model credential in v1's store | The step starts | `failed` with a reason code, and the monitor never starts |
| S-04.7.e2 | `questions` 0 and no model credential | The step starts | The monitor starts |

### S-05 Link the record in the event log

Rule: the log names the record by hash and outcome and holds no task data.

| ID | Given | When | Then |
|---|---|---|---|
| S-05.1.e1 | A step whose monitor wrote a record | The step ends | One link event holds the job, the task identity, the program digest, the record file's SHA-256 and the outcome `os.ok` |
| S-05.2.e1 | An input record containing the string `CANARY-7f3a` | The run ends | `CANARY-7f3a` appears nowhere in `events.db` |
| S-05.2.e2 | A kind `1` effect to a webhook URL | The run ends | Neither the URL nor the effect body is in `events.db` |
| S-05.7.e1 | The monitor refused before writing any record | The step ends | No link event is written, and `job.ended` carries the reason code |
| S-05.8.e1 | The record is committed, then the effect destination refuses and the monitor exits 1 | The step ends | One link event with the generic failure code, and `job.ended` `failed` |
| S-05.8.e2 | The monitor exits 0 and the record file exists | The step ends | One link event with outcome `os.ok` |

Rule: both new events follow the log's rules for every event.

| ID | Given | When | Then |
|---|---|---|---|
| S-05.3.e1 | The merged change | `core/types/tests/schema.rs` runs | `SCHEMA_VERSION` is 27, and each new kind has a pinned payload and a version row |
| S-05.3.e2 | The merged change | `origin_and_time.rs` and `image_records.rs` run | The loop over `Event::KINDS` reaches both new kinds, the pinned image holds them, and both pass |
| S-05.4.e1 | A raw `submit` of either new event | It is submitted | It is refused |
| S-05.4.e2 | The broker sends either new event | The engine receives it | It is refused |
| S-05.5.e1 | An `events.db` written at version 26 | The engine opens it | It loads and replays to the same state |

Rule: a verifier never needs the event log.

| ID | Given | When | Then |
|---|---|---|---|
| S-05.6.e1 | The joint use's record and links, with `events.db` present | `hyalos-verify` runs | Exit 0 |
| S-05.6.e2 | The same record and links, with no `events.db` anywhere | `hyalos-verify` runs | Exit 0 |
| S-05.6.e3 | That record with one byte altered | `hyalos-verify` runs, with or without `events.db` | The same non-zero exit both times |

### S-06 Keep the v1 coding workflow working

Rule: a workflow with no hyalOS step needs no hyalOS part and behaves as today.

| ID | Given | When | Then |
|---|---|---|---|
| S-06.1.e1 | A host with no `task-kernel` binary and no `/dev/kvm` | `hyalos run --issue-number` runs `fix_issue` | It completes as today |
| S-06.2.e1 | A coding run on a microVM host | The actor starts | It runs on the microVM substrate with a `BrokerHeld` tier |
| S-06.3.e1 | A version 1 workflow file | It is loaded | It is accepted |
| S-06.3.e2 | A version 2 workflow file with a deterministic step | It is loaded | It is accepted, and it runs the same steps as before |

### S-07 Run the first joint use end to end

Rule: two `hyalos` commands, a fetch and then a run, carry out the joint use, and its evidence checks out without the log.

| ID | Given | When | Then |
|---|---|---|---|
| S-07.1.e1 | Credentials in v1's store, an admitted contract, a reachable notary, KVM | The operator runs the `hyalos` run command | `task.created`, `job.started`, `job.ended` `succeeded`, the link event and `task.completed`, in that order |
| S-07.2.e1 | That run's record and links | The customer runs `hyalos-verify` and the audit | Exit 0, and the verdict is passed |
| S-07.3.e1 | The notary is unreachable | The operator runs the command | No effect is sent, the step ends `failed` with a reason code, and no `task.completed` claims success |
| S-07.4.e1 | The finished run | The operator lists its events | They show the task identity, the outcome and the record hash |
| S-07.5.e1 | The fetch command has written the inputs and printed the identity | The customer authorises it and the operator runs the run command with the identifier | The run proceeds |
| S-07.5.e2 | The run command is given inputs that differ by one byte from those the customer authorised | The run is served and its record audited | The audit refuses the record: the notary's signed ticket names the authorised task, which the record's task does not match. The notary does not see the run's inputs, so the run is served and an effect may already have been sent; refusing before serving is a planned hyalOS change (hyalOS follow-up issue). Restated by ADR-014 (developer, 2026-12-05) |
| S-07.6.e1 | The developer runs the notary and authorises on `bot1` | The evidence is committed | It says the developer acted as the customer |

### S-08 Stay within budget, with hyalOS in its own workspace

Rule: the merged work passes the line budgets and the crate-edge rule.

| ID | Given | When | Then |
|---|---|---|---|
| S-08.1.e1 | Every slice merged | `cargo xtask lines` runs | Exit 0. Trusted core at or below 30,000, hyalOS at or below 12,000 |
| S-08.1.e2 | A slice that pushes `hyalos/src/mcp` over 1,000 lines while the total is under budget | `cargo xtask lines` runs | Exit 1, and the slice does not merge |
| S-08.2.e1 | Every slice merged | The `core/` crates' dependencies are listed | No `hyalos-os/` crate appears |
| S-08.3.e1 | CI with `HYALOS_REQUIRE_KVM`, `_LANDLOCK` and `_CORE_FILE` set | The hyalOS job runs | The KVM tests run and pass, and none are skipped |
| S-08.4.e1 | Every slice merged | `cargo xtask lines` runs | `trusted core:` prints at most 29,594 |
| S-08.4.e2 | A slice whose estimate in `plan.md` would take the pack past 1,000 net added lines | The slice is planned | It names code to remove from `core/`, or the pack stops for the developer |

### S-09 Set up hyalOS under v1

Rule: hyalOS's paths and keys come from v1's config directory, and a hand run still works.

| ID | Given | When | Then |
|---|---|---|---|
| S-09.1.e1 | The settings file names an install directory | The engine starts the monitor | It starts that directory's `task-kernel`, not one on `PATH` |
| S-09.1.e2 | The settings file holds a line that looks like a credential | It is loaded | Refused: the settings file holds no secret |
| S-09.2.e1 | No ledger key yet | The operator runs the create command | One key is made in the ledger directory; a second run finds the directory not empty and refuses (ADR-009) |
| S-09.2.e2 | A ledger key exists | The operator runs the print command | Its public half is printed |
| S-09.4.e1 | The connectors pack's committed advisory record | `task-kernel replay` runs by hand | `replay identical` |
| S-09.4.e2 | A hand `live` run with no engine paths given | It runs | It uses today's `~/.config/hyalos-spike/` defaults |

## Failure modes

| Failure | Trigger | Expected behaviour | What the user sees | Criterion |
|---|---|---|---|---|
| Unsigned or altered program | No operator decision names the program's digest | The monitor does not start, and the step is held | The run shows the step held for the operator, with the program digest | S-02.2, S-02.3 |
| Policy forbids an effect kind | `may_touch` names a kind the policy forbids | The step is refused before the monitor starts | `job.ended` `failed` with a policy reason code | S-02.4 |
| Missing effect credential | No credential in v1's store for the kind | Fail closed before the monitor starts | `job.ended` `failed` with a reason code, and no secret shown | S-03.3 |
| Model credential refused | `questions` above 0, and v1's store holds an `sk-ant-api` key or an unpinned length | Fail closed before the notary is contacted | `job.ended` `failed` with a reason code | S-04.3 |
| Monitor refuses | The guest breaks its contract, or the monitor's own checks fail | The step ends failed, and no link claims a record when none was written | `job.ended` `failed` with a reason code | S-01.3, S-05.7 |
| Monitor crashes or is killed | A signal, or an out-of-memory kill | The step ends failed, and every process it started is stopped | `job.ended` `failed` with a reason code | S-01.3 |
| Monitor overruns | Still running at the step's deadline | The monitor and its children are stopped | `job.ended` `deadline_exceeded` | S-01.5 |
| Operator interrupts the run | Ctrl-C, `SIGTERM` or the cancel file while the step runs | The monitor and its children are stopped | `job.ended` `failed` with `run.interrupted` | S-01.4 |
| hyalOS not set up | No install, binary, kernel image, `/dev/kvm` or notary settings | Refused before `task.created` | A reason code, and no event | S-01.8 |
| Notary refuses | Authorisation spent, unknown, not this run's or not the task's newest round | No effect is sent, and the step ends failed | `job.ended` `failed` with a reason code | S-07.5 |
| Audit refuses altered inputs | Inputs that differ from those the customer authorised, under a valid authorisation. The notary does not see the run's inputs (ADR-014) | The run is served and an effect may already have been sent; the audit refuses the record, whose ticket names the authorised task. Refusing before serving is a planned hyalOS change (hyalOS follow-up issue) | `hyalos-verify` exits 1, "the ticket's task is not this record's" | S-07.5.e2 |
| Effect or timestamp fails after the record | Destination refuses, passes 35 s, or the calendar is down | The link event names the record with the failure code | `job.ended` `failed`, and the link event | S-05.8 |
| Public log or OSV unreachable | Network or service down | The run, or the fetch, fails with a reason code | `job.ended` `failed`, or the fetch command exits non-zero | S-01.9, S-07.5 |
| No model credential | `questions` above 0, nothing in v1's store | Fail closed before the monitor starts | `job.ended` `failed` with a reason code | S-04.7 |
| No usable transport key, or a model or effect credential file that is not a regular file, has the wrong owner or mode, is empty or is over 4,096 bytes | `questions` above 0, or the kind's file | Fail closed before the monitor starts | `job.ended` `failed` with a reason code | S-03.3, S-04.7 |
| A malformed transport key | Found by `attest` during the run | The monitor refuses | `job.ended` `failed os.monitor_failed` | S-01.9 |
| An `--authorisation` that is not 64 characters | A mistyped argument | Usage error before `task.created` | `hyalos os run` exits 2 | S-07.5 |
| A guest or inputs file that is missing, unreadable, not a regular file or over 64 MiB | A wrong path or a bad copy | Refused before `task.created` | `os.inputs_unreadable`, no event | S-01.8 |
| A record file that is not a regular file, cannot be read or is over 64 MiB | A faulty monitor | The job ends with no link | `job.ended` `failed os.record_unreadable` | S-05.1 |
| The engine is killed during a step | `SIGKILL` or power loss, at any point after `task.created` | The next `hyalos os run` stops any leftover process of the job and ends it | `job.ended` `failed engine.restarted`, no link, then `task.completed` | S-01.9 |
| Notary unreachable | Network or notary down | No effect is sent, and the step ends failed | `job.ended` `failed` with a reason code | S-07.3 |
| Task data leaks to the log | An implementation copies monitor output into an event | Prevented. The log holds only hashes, outcome and reason codes | Nothing: the canary test fails in CI | S-05.2, S-01.3 |
| Credential leaks through the environment | The monitor or `attest` inherits the engine's environment | Prevented. Credentials travel only by descriptor or an equivalent channel | Nothing: the environment and argv tests fail in CI | S-01.6, S-04.2 |
| Budget overrun | The integration adds more trusted-core lines than are left | `cargo xtask lines` exits 1, and the slice does not merge | CI fails on `lines` | S-08.1 |
| Coding run broken by hyalOS | A host without the monitor runs `fix_issue` | It runs as today | No change | S-06.1 |
| The monitor refuses mid-run | The host clock is behind the public log's, or the `ledger` chain directory is missing or altered | The job ends `failed os.monitor_failed` | The run's failure and the monitor's own refusal on its error output | S-01.2 |
