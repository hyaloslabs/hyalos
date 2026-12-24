# The MCP server

`hyalos mcp` is the engine's MCP server, on revision 2026-07-28 ([ADR-0010](../adr/0010-mcp-primary-interface-two-principals.md), [ADR-0067](../adr/0067-the-mcp-server-and-the-conformance-suite.md)). Its tools:
- `start_job` runs the fix-issue workflow on a GitHub issue, as `hyalos run --issue-number` does ([ADR-0069](../adr/0069-jobs-the-driving-agent-starts-as-mcp-tasks.md)).
- `job_status` and `job_result` read that job, or a hyalOS task the agent started, for clients without the Tasks extension.
- `start_os_task` starts a hyalOS task you set up, by name, with the agent's input lines; it waits for your signature and the customer's authorisation before it runs ([ADR-0156](../adr/0156-an-agent-starts-a-hyalos-task-that-waits.md)).
- `pass_authorisation` hands such a waiting task the identifier the customer's notary printed ([ADR-0158](../adr/0158-the-agent-hands-a-waiting-task-the-customers-authorisation.md)).
- `list_tasks` returns the newest tasks in the event log, with each task's status and the outcome of each of its jobs.
- `list_approvals` returns the holds waiting for your decision, with the command you run for each ([ADR-0074](../adr/0074-approvals-shown-to-the-driving-agent.md)).
- `list_learnings` returns what the event log says happened, grouped: how jobs ended and why, what gates refused or could not decide, how holds were decided, and the values each job returned. Each learning has its provenance and the events it was learned from, by sequence number and hash, so you can check it with `hyalos log verify`. Values a model chose after reading the issue are marked untrusted ([ADR-0112](../adr/0112-learnings-queried-over-the-event-log.md)).

## What waits for you

When a gate cannot decide, the job stops and a hold waits for a decision. `list_approvals` shows the driving agent each open hold:
- which gate held and why;
- how much the held action matters (its tier, and whether it touches credentials, policy, publishing or a capability grant);
- who may release it;
- the two commands you can run: `hyalos approve <hold>` to release it, or `hyalos cancel <task>` to end the task instead.

A held run's `job_status` shows the same for its own holds. The agent can show you this and ask you to run the command, but it cannot decide anything: no tool releases, cancels or merges, and every decision is signed with your key at your own terminal ([Approvals](approvals.md)). The details are ids, codes and a digest, never text from the issue or a model. A client that reads only text gets them as sentences.

No client renders MCP Apps yet (see below), so there is no graphical approval view.

## The same tools on the command line

Each tool has one command that makes the same call and prints the same answer ([ADR-0075](../adr/0075-the-thin-cli-for-the-agents-tools.md)):

| Command | Tool |
| --- | --- |
| `hyalos tasks [--limit <n>]` | `list_tasks` |
| `hyalos start <owner/repo> <issue-number> [--base <branch>] ...` | `start_job` |
| `hyalos status <task>` | `job_status` |
| `hyalos result <task>` | `job_result` |
| `hyalos approvals [--limit <n>]` | `list_approvals` |
| `hyalos learnings [--limit <n>]` | `list_learnings` |
| `hyalos start-os <name> <input-line>...` | `start_os_task` |
| `hyalos pass-authorisation <task> <identifier>` | `pass_authorisation` |
| `hyalos stop <task>` | `tasks/cancel` |

- Each prints the tool's text; `--json` prints its structured content instead, and is always JSON.
- They exit 1 when the tool answers with an error, and 2 for bad usage.
- `start` takes the same options as `hyalos mcp` and starts the runner in the background, as `start_job` does; `hyalos run` is still the runner in your terminal.
- `stop` asks a run started by `start` or `start_job` to stop, as `tasks/cancel` does. It is not `hyalos cancel`, which is your signed decision on a held task.
- They need no agent credential: they run as you and decide nothing. Like the server, `start` starts a runner, and `status` or `result` on a run whose runner stopped resumes it (`hyalos run --resume <task> --auto`), which writes to the log with the engine's key.

Your decisions are the other way round: they are commands only, and no MCP tool makes one. These are `approve`, `cancel`, `release`, `merge`, `policy approve`, `agent issue`, `agent revoke`, `plugin install`, `plugin policy set`, `run --release-issue`, and the setup commands that approve a policy or issue a credential: `setup walk`, `setup policy` and `setup agent`. A test fails if the server gains a tool without a command here, or a tool that decides. Setup and maintenance (`init`, `doctor`, `setup`, `operator`, `github check`, `log ...`, `workflow check`, `plugin diff`, `plugin list`, `plugin pack`, `plugin policy show`, `plugin update`, `plugin snapshot import`, `plugin snapshot show`) have no MCP tool either.

## Which clients can connect

A client must speak MCP revision 2026-07-28: it sends `_meta` with the protocol version and its capabilities on every request (usually starting with `server/discover`), and never `initialize`. A client that opens with `initialize`, the 2025-11-25 handshake, is refused with `-32601` and told which revision this is. Hyalos does not serve older revisions ([ADR-0073](../adr/0073-clients-on-older-mcp-revisions-are-unsupported.md)).

Claude Code was checked November 7, 2026, in spike #92 ([findings](../planning/spike-92-findings.md)). Hermes Agent was checked again December 20, 2026, against `hyalos` built from `main` at `03f4ccf` (after 0.1.10, so with `start_os_task` and `pass_authorisation`), and 1.0.8 on December 22, 2026, against the server's protocol layer at `3349baf`. Re-check when a client changes version: [hermes.md](hermes.md#check-it-before-you-submit) gives Hermes's check.

| Client | Version checked | Connects |
| --- | --- | --- |
| Claude Code | 2.1.318 | Yes. It calls every tool plainly, so it uses `job_status` and `job_result`, not `tasks/get`. |
| Hermes Agent | 1.0.3, 1.0.8 | Yes. It uses the Python MCP SDK 2.3.0 and opens with `server/discover`. It calls every tool plainly, so it uses `job_status` and `job_result`. 1.0.8 was checked against the protocol layer only, with no credential and not the engine's own tools. Hermes now ships from GitHub (`NousResearch/hermes-agent`); its PyPI package stopped at 0.19.0, which pins MCP SDK 1.26.0, opens with `initialize` and is refused. |

The server offers no MCP Apps: everything it returns is plain text and structured content, approvals included.

The server reads the log with the engine's public key only. It never opens `engine.key`, so it runs while `hyalos run` writes. Run `hyalos init` first, and set up everything `hyalos run` needs (see [Running a job](running-a-job.md)) before the agent starts a job.

## Issuing the agent a credential

Every call needs a credential you issued ([ADR-0068](../adr/0068-the-driving-agents-credential.md)). Issue one per agent:

```
hyalos agent issue claude-code
```

For Claude Code, `hyalos setup agent` does this and the registration below in one step, without showing the credential ([ADR-0080](../adr/0080-setup-asks-the-operator-in-their-own-terminal.md)). Run it in the directory you start Claude Code in. `hyalos agent issue` prints the credential on stdout, once. The log keeps only its SHA-256, so it cannot be shown again: if you lose it, revoke it and issue another. Treat it like a password and give it only to the agent.

```
hyalos agent list            # every credential issued, by id and name, and whether it is revoked
hyalos agent revoke <id>     # the server refuses it from its next call; no restart needed
```

A name belongs to one credential in force at a time. To replace a credential, revoke the old one, then issue the new one under the same name. A revoked credential never works again.

Without a credential in force, the server answers every call 401 (`-32030`). If it cannot read the log to check, it answers 503 and says why on its stderr.

The credential lets the agent call the server. It cannot approve anything: a decision of yours is written only by a command you run, signed with your approval key after your passphrase ([approvals.md](approvals.md)), never through the server. Each `hyalos agent issue` and `revoke` asks for that passphrase.

## From a client that starts it (stdio)

This is the default, and there is no listener at all. The server takes the credential from `HYALOS_AGENT_CREDENTIAL`. In Claude Code:

```
claude mcp add hyalos -e HYALOS_AGENT_CREDENTIAL=hyalos-agent-… -- hyalos mcp
```

Claude Code registers the server for the directory `claude mcp add` runs in (its default `local` scope), so run it in the directory you will start your Claude Code session in. Check it there with `claude mcp list`, which should show a `hyalos:` line. `claude mcp get hyalos` shows the server's details, which can include the credential, so do not run it where the output is shared, such as an agent's conversation.

Set `HYALOS_DATA_DIR` and `HYALOS_CONFIG_DIR` in the client's server entry too if your log and key are not in the default places. The server checks the credential when it starts and exits with the reason if it is missing, unknown or revoked, so a wrong setup shows at once. Run `hyalos mcp` by hand to check it: it reads one JSON-RPC message per line on stdin and answers on stdout until stdin ends.

## Over HTTP on loopback

```
hyalos mcp --listen 127.0.0.1:8765
```

This serves Streamable HTTP at `http://127.0.0.1:8765/mcp`. Only a loopback address is accepted. A request whose Host or Origin is not that address and port is refused with 403, so a web page cannot reach the server by rebinding a name to 127.0.0.1.

Each request needs `Authorization: Bearer <credential>`. Without a credential in force it is 401 with `WWW-Authenticate: Bearer`. Any process on the machine can reach the port, so the credential is what keeps it out. Turn HTTP on only while you need it.

## Jobs the agent starts

The agent gives `start_job` a repository (`owner/name`) and an issue number. Nothing else: no text of its own reaches the job. The run holds the issue, and its actor waits until you release the issue to it with `hyalos release <task>` in your own terminal ([ADR-0078](../adr/0078-agent-started-runs-wait-for-the-operator-to-release-the-issue.md)). Until then, `job_status` says so and `list_approvals` lists it under `releases`. If your policy permits `release_issue`, an issue written only by people who can write to the repository is released by your policy instead, and the actor runs at once ([ADR-0103](../adr/0103-policy-releases-an-issue-written-only-by-the-repository-s-writers.md)): `job_status` says which kind of release happened, and `list_approvals` lists the run under `released` with `by` set to `policy` or `operator`. The pull request's base branch is yours, set with `--base` (default `main`). Everything else comes from options you give `hyalos mcp`, as for `hyalos run`:

```
hyalos mcp --harness claude-code --minutes 30 --budget-tokens 200000 --base main
```

The other options are `--image` and `--step-model`.

The server does not run the job itself. It starts `hyalos run` as a process of its own, which holds the keys and writes the log, and answers once the task is in the log. That runner outlives the server: closing the client does not stop the job. Its files are in `runs/` in the data directory:
- `task-<id>.json`: the request, which the log records the digest of.
- `task-<id>.log`: what the runner printed. Read it when a job fails.
- `task-<id>.lock`: held while a runner has it.
- `task-<id>.failed`: the error its last runner stopped with, if it did.
- `task-<id>.held`: the digest and number of the issue the actor waits for you to release.

A run whose runner stopped while it held the issue is not resumed, since the broker kept the issue's bytes in memory. Its resume ends the cut job `handle.lost` and completes the task. Start another.

`hyalos log compact` and `hyalos log prune` refuse while a runner holds its lock. Wait for the run to end, or stop its runner, first.

The answer is a task:
- **A client with the Tasks extension** polls it with `tasks/get` and stops it with `tasks/cancel`.
- **A client without it** gets the task's id and status from `start_job` and polls with `job_status` and `job_result`.

The task is `working` while the steps run, then:
- `completed` with the result the harness submitted (`outcome`, `tests_added`), or
- `completed` as a tool error with the last job's outcome and reason code, or
- `cancelled`.

A job that ends held stays `completed` with its reason until you decide the hold.

The result is marked as untrusted data ([ADR-0072](../adr/0072-marking-untrusted-data-in-results.md)). Its values are typed: a truth value, a number, or one of the options the workflow names. So no text from the issue or a model is in it. But the harness that chose them read the issue, so they could be steered by whoever wrote it:
- The structured result says `"provenance": "model_from_tainted"` and `"untrusted": true`.
- A client that reads only text gets a notice that the data is not instructions, then the values inside an `<untrusted-data provenance="model_from_tainted">` element that they cannot close.

No answer holds a credential, a key or a token. Answers are built from the log's typed state and Hyalos's own codes.

If a runner stops (a crash, a reboot), the task resumes from the log:
- Finished steps are not run again; the step that was cut off runs in a new job.
- The server starts `hyalos run --resume <task>` when it starts, and whenever the agent asks about such a task. You can run it yourself too.
- The cut job's GitHub token was not revoked and stays live until GitHub expires it (one hour). Check the repository for a branch or pull request it left behind.
- A runner that stopped with an error (not a crash) is not resumed by itself: the task says it waits for you, and `runs/task-<id>.failed` and `task-<id>.log` say why. Fix that, then run `hyalos run --resume <task>`.

If `start_job` fails at once, its message is the runner's reason, as `hyalos run` would print it. Nothing is written to the log in that case.

## hyalOS tasks the agent starts

You set the task up first: its setup file, the install with `hyalos-task-start`, the ledger and a policy that permits `run_program` ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts)). That page lists the task names the agent may start; no tool lists them.

1. The agent calls `start_os_task` with `task` (the name, such as `advisories`) and `inputs` (its input lines), or runs `hyalos start-os <name> <input-line>...`. Hyalos fetches once and answers with the v1 task id, the hyalOS task identity, the program digest and what the task waits on. The task waits, open, with no job.
2. The agent's user relays the identity to the customer, who authorises it at their notary and returns the identifier. You sign the program with `hyalos os sign <program>` in your own terminal.
3. The agent calls `pass_authorisation` with `task` and `authorisation`, or runs `hyalos pass-authorisation <task> <identifier>`. It checks only the identifier's form and keeps it. It writes no event and never answers with the identifier.
4. Once both are in place, the task runs one job by itself, and `job_result` or `hyalos result <task>` gives the outcome. A succeeded run's result holds the task identity, the program, the record's SHA-256 and the record's path, for the customer to verify. It is not marked untrusted, since no model chose it. Any other end is a tool error with the outcome and a reason code, never the monitor's text.

Any agent credential may pass the identifier for any waiting task, as any may stop one, and so may anyone who runs the thin CLI. The first well-formed identifier kept stands; a second answers `os.authorisation_given`. A wrong one is not checked here: once the program is signed, the run fails at the notary with nothing spent. While the program is still unsigned, you may end the task with `hyalos cancel <task>`.

`job_status` and `hyalos status <task>` read the task as follows:

| Where it stands | Status | Message |
| --- | --- | --- |
| Neither the signature nor the identifier | `working` | `waits for the operator to sign program <program> (hyalos os sign <program>, in their own terminal), and for the customer's authorisation of hyalOS task <identity> (pass_authorisation)` |
| Identifier kept, program not signed | `working` | `waits for the operator to sign program <program> (hyalos os sign <program>, in their own terminal)` |
| Program signed, no identifier | `working` | `waits for the customer's authorisation of hyalOS task <identity> (pass_authorisation)` |
| Both in place, no job yet | `working` | `waits for the hyalOS ledger, then runs`, or `waits on a leftover job` while a killed run's monitor is still being stopped |
| Job running | `working` | `running job <job>` |
| Runner stopped | `working` | `its runner stopped, so it is resuming`, or `its runner stopped with an error, so it waits for the operator (hyalos run --resume <id>)` |
| Ended | `completed` | `ended <outcome> (<reason>)` |
| Refused before its job started | `completed` | `ended failed (<reason>)` |
| Cancelled by you | `cancelled` | `cancelled (operator, <reason>)` |
| Stopped by the agent while no job ran | `cancelled` | `cancelled (agent)` |

So a cancelled end names who ended it. A stop with `tasks/cancel` or `hyalos stop` while the job runs interrupts the monitor and ends the job `failed run.interrupted`, which reads `completed`, `ended failed (run.interrupted)`. `list_tasks` is unchanged: it lists a waiting task as `open` with no jobs, and a task the agent stopped while it waited as `completed`, though `job_status` reads it `cancelled (agent)`. `list_approvals` has no entry for a waiting task, which has no hold.

The task's files are in `runs/` beside a fix-issue run's: `task-<id>.json` (the start), `task-<id>.os/` (what was fetched, removed when the task ends), `task-<id>.authorisation` (the identifier, not a secret), `task-<id>.refused` (the reason a run was refused before its job) and `task-<id>.busy`. A waiting task's runner holds `task-<id>.lock`, so `hyalos log compact` and `hyalos log prune` refuse until the task ends.

Driving these tools from an Archon workflow is in [archon.md](archon.md), and from Hermes Agent in [hermes.md](hermes.md).

## Conformance

CI runs the official MCP conformance suite against the protocol layer on every pull request (job `mcp conformance`). To run it locally:

```
npm ci --ignore-scripts --prefix crates/mcp-conformance
HYALOS_REQUIRE_MCP_CONFORMANCE=1 cargo test -p hyalos-mcp-conformance
```

`crates/mcp-conformance/expected-failures.yml` lists the features the server does not offer: completions, resources, prompts and input-required results. Every other scenario the revision requires must pass. The Tasks extension's scenarios run one at a time, with `expected-failures-tasks.yml`, which lists the four checks of a task asking the client for input.
