# Slice 5 — Demonstrate Archon and the installed Hermes path

| | |
|---|---|
| **Status** | done |
| **Issue** | #651 |
| **PR** | #664 |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-22 |

The guide, the Hermes profile and its check are done, and Hermes 1.0.8's protocol and profile were checked on bot1. What needs the owners (an agent credential, a signature, an authorisation, paid model calls, a Discord post) the owners waived on December 24, 2026; the steps not run are under **Decisions**.

## Preflight

Checked on `issue/651`, forked from `main` at `3349baf`.

| Citation | Holds |
|---|---|
| `.archon/workflows/hyalos-os-task.yaml:10-50`: `start` with the four package lines, `wait`, `report` | yes |
| `.archon/workflows/hyalos-os-pass.yaml:8-20`: one bash node runs `hyalos pass-authorisation` | yes |
| `.archon/mcp/hyalos.json:2-9`: `hyalos mcp` from `PATH`, the credential as `$HYALOS_AGENT_CREDENTIAL` | yes |
| `docs/operations/archon.md:26-35`, `:45-76`: telemetry off, driving nodes limited to Hyalos; the handoff and the wait | yes; Slice 1 moved the wait to lines 61 onward |
| `docs/operations/mcp.md:28-57`: the tools and their commands; the client table with Hermes Agent 1.0.3 | yes |
| `core/hyalos/src/mcp_cmd.rs:441-452`, `:468-499`: `start_os_task` answers task, identity, program and `waiting_on`; `pass_authorisation` checks the form and keeps it | yes (`start_os_task` from 421, `waiting_on` at 443-451; `pass_authorisation` at 471-497) |
| `core/hyalos/src/mcp/mod.rs:418-423`, unit test at `:973`: `initialize` refused with `-32601` | yes (the test is `removed_and_unknown_methods_are_404_and_initialize_is_told_the_revision`, from 958) |
| `docs/adr/0073-clients-on-older-mcp-revisions-are-unsupported.md:9-13`, `:20-24` | yes |
| `docs/planning/spike-92-findings.md:29`: Hermes 0.19.0 not run, its client reproduced | yes |
| `core/hyalos/src/os_agent.rs:410-441`, `core/hyalos/tests/os_agent.rs:882-899`: status messages; a status call resumes a stopped runner | yes |
| `docs/operations/hyalos-tasks.md:183`, `:251-253`: a repeated authorisation; a waiting task keeps its first identifier | moved by Slices 2 to 4; the text is under "The agent's path", "After the customer's `--again`" |
| design.md §2 Hermes check: `protocol: stateless` makes a rejected `server/discover` an error, not a fallback | **differs**, see Deviations; the contract still holds |

No difference touches this slice's Contracts. ADR-0073 stands: Hermes is shown over MCP 2026-07-28 only, and the server's negotiation is unchanged. No file under `core/` changed.

## Acceptance

bot1 is the project's test host. Hermes ran there from its published image, `nousresearch/hermes-agent:v1.0.8` (`sha256:9e2becbb852d515be0261ae813bffbfc5bd0389446e90e7518f93b4d58be90a0`), against `hyalos-mcp-conformance` built from `3349baf`. That program serves the engine's own MCP protocol layer (`mcp::Server`, with its `initialize` refusal) and admits any caller, so no credential was issued. A scratch loopback proxy in front of it wrote one line per JSON-RPC message (method, id, the `_meta` protocol version, the status and error code), never a body or a header value. A scratch chat endpoint stood in for the model and wrote the names of the tools each request offered. Nothing was paid for or posted.

| ID | How it was shown |
|---|---|
| S-05.1 | In part. Hermes Agent 1.0.8, upstream `a6a70598`, MCP SDK 2.3.0 (its Python's `importlib.metadata`). The trace of `hermes -p probe mcp test hyalos`: `server/discover` with `_meta` `2026-07-28`, then `tools/list` with the same, no `initialize`, both answered 200. With `protocol: legacy`: `initialize` four times, each answered 404 `-32601`, and `✗ Connection failed: Method not found: this server speaks the stateless revision only`. `preview/hermes_check.py probe` turns the version, SDK and test output into the record and verdict, and `test_hermes.py` holds its verdicts. **Not shown:** the engine's own 8 tools discovered over an operator-issued credential, on the installed candidate |
| S-05.1.e1 | In part. Version and SDK recorded above, and the tested path documented in `docs/operations/hermes.md` (Docker, HTTP on loopback, the profile in `preview/hermes/profile.yaml`). With that profile, the URL and the tool names swapped for the fixtures', the stand-in model was offered exactly `mcp__hyalos__confirm_delete`, `mcp__hyalos__greet`, `mcp__hyalos__slow_compute`, and `hermes tools list` showed every built-in and plugin toolset off; `hermes_check.py profile` passed it with Hermes's Python and with bot1's. After review, a fresh profile with the 25 platform rows and the three disabled plugins was run again (December 24): the same three tools offered, Hermes's own `_get_platform_tools` resolving every platform to the `hyalos` server alone, and, with the telegram row taken out, telegram resolving to `terminal`, `file`, `code_execution` and 15 more. After `mcp test` and a chat, `plugins` was still as the profile set it, and the checker refused only the fixtures' tool names. **Not shown:** `probe` on the engine's own `mcp test` output, which needs the credential |
| S-05.1.e2 | The server's refusal: `removed_and_unknown_methods_are_404_and_initialize_is_told_the_revision` (`core/hyalos/src/mcp/mod.rs`), in CI's test job. Live, Hermes 1.0.8 under `protocol: legacy` was refused as above, and `probe` gives `unsupported` on that output (`s_05_1_e2_a_client_that_opens_with_initialize_is_unsupported`, and the real output on bot1). No Hermes version checked opens with `initialize` under `stateless`, so `mcp.md` gains no unsupported row |
| S-05.2 | **Not shown** live: it needs the operator's credential and signature, the customer's authorisation, paid model calls and a Discord post. The guides give both paths: Archon (`archon.md`, now with timing, a lost start reply and a second authorisation) and Hermes (`hermes.md`). The profile leaves `pass_authorisation` off (`s_05_1_refused_pass_authorisation_offered`, `s_05_1_the_profile_offers_three_and_never_pass_authorisation`), and the identifier is handed over with `hyalos pass-authorisation` in the user's terminal. A dummy credential, written into the profile's `.env` and used in a test and a chat, was in none of 531 files of Hermes's state but `.env` (427 on the second run), and in no request to the model (`hermes_check.py absent`; the control without `--skip` found it in `.env`). The engine's side is pinned by `os_agent.rs`'s tests in CI: the start answers the three identifiers and decides nothing (`s_01_1_e1_…`), signing and authorisation start one job (`s_02_3_e1_…`, `s_02_3_e2_…`), a succeeded result names the record and its path (`s_03_1_e1_…`), a status call resumes a stopped runner (`local_4_2_…`) |
| S-05.2.e1 | **Not shown** live, as above. Timing is in both guides (launch to the three identifiers, against 600 seconds; launch to the result) |
| S-05.2.e2 | The guide's rehearsal (`hermes.md`, "Rehearse the handoff with a dummy identifier"; `archon.md`, "When the customer authorises again"). The engine's side is pinned in CI: the first identifier kept stands and a second is refused (`local_4_3_pass_authorisation_keeps_the_identifier_once`), a stop ends a waiting task with no job (`s_02_6_e1_stop_side_the_agents_stop_ends_a_waiting_task_with_no_job`), a second start of a waiting identity is refused naming the task (`s_01_1_e2_…`), and once it ended a start gives a new task (`s_01_1_e3_…`). **Not shown:** the rehearsal on a real setup |

**Verify.** `python3 -I preview/test_hermes.py`: every case passed, locally and on bot1 (Ubuntu 24.04.5, `CI=1`, so PyYAML was required and present). CI's lint job runs it. `cargo test --locked -p hyalos --test os_mcp` runs in CI's test job, since no cargo test runs on the development machine. The rest of the slice's Verify (`hermes --version`, `hermes -p hyalos mcp test hyalos` against the engine, the Archon launch) needs the owners' steps.

**Mutation check.** 65 single changes to `hermes_check.py` all fail `test_hermes.py`, and the unchanged script passes in the same harness. They cover:
- each check of the profile removed or loosened: a platform row optional or one platform fewer, a plugin no longer required in `disabled`, unknown settings let through, include items of any type, `timeout` refused;
- each verdict swapped;
- the log offset and a missing log, colour, the tool count and twins;
- the dummy's form, `--skip`, links to a directory or a file let through, an unreadable or missing path, the value echoed;
- a tool dropped from the engine's list.

The first run left 5 uncaught. Cases were added for each: a twin in the include list, another 7-character scheme, a reference with more after it, a Python without PyYAML, and all eight tools and a twin. One change in the harness was rewritten because it changed nothing. After review, the new cases were run against the PR's first checker: each of them fails there.

**Skips.** None in CI's run of `test_hermes.py`. Run as root, the unreadable-file case is skipped, and the test says so.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| design.md §2: `protocol: stateless` in the Hermes profile makes a rejected `server/discover` an error, not a fallback | In Hermes 1.0.3 and 1.0.8 (`tools/mcp/connection.py`, `_negotiate_session`), a rejected `server/discover` falls back to `initialize` under `auto` and `stateless` alike; only `legacy` changes the order | Read in Hermes's source at both versions. The fallback opens no session against Hyalos, which refuses `initialize`, and it is logged; `probe` reads the log for it and refuses | n: no session opens over the old handshake, and the profile still pins `stateless` |
| Verify: `hermes -p hyalos mcp test hyalos` against the engine, before any submission | Run against `hyalos-mcp-conformance` | The engine's server needs an agent credential, which only the operator issues | n |
| Verify: `cargo test --locked -p hyalos --test os_mcp` | CI runs it | Project rule: no cargo on the development machine | n |
| Files: `docs/operations/hermes.md`, `archon.md`, and `mcp.md` only if the re-check differs | Also `preview/hermes/profile.yaml`, `preview/hermes_check.py`, `preview/test_hermes.py`, a lint step in CI, the `preview/` row in CLAUDE.md, and `mcp.md`'s client table | The profile is what keeps `pass_authorisation` and the terminal from the model, so it is committed and checked in CI. The re-check found the same behaviour on a newer version, 1.0.8, which the table now names | n |
| design.md §2: a Hermes profile with no terminal or file tools, by its allowlist and toolsets | The profile gives each of the 25 platforms Hermes 1.0.8 knows a `[mcp-hyalos]` row, and `plugins.disabled` names three plugins | Found in review and on bot1: an unlisted platform falls back to its default toolset, with the terminal and file tools, and Hermes adds those three plugins to `enabled` at start unless `disabled` names them. The check now refuses a profile without each row, the three disabled, or a setting it does not know | n |
| Suggested path: the profile's MCP server entry runs the server | Hermes in Docker reaches `hyalos mcp --listen` on loopback; the stdio form is given for a native install, unchecked | Over stdio the engine's config directory, with its keys, would be mounted into Hermes's container | n |

## Decisions

- **Owners' steps waived.** On December 24, 2026 the owners waived the steps below, which need a real operator, customer and Discord destination, so the slice is done without them. Each in its owner's terminal, on the installed candidate:

  1. **Operator, decision:** `hyalos agent issue hermes`; the agent's user writes the credential into the Hermes profile's `.env`.
  2. **Operator:** `hyalos mcp --listen 127.0.0.1:8765`; **agent's user:** the check in `hermes.md`, expecting `Hermes Agent 1.0.8 (upstream a6a70598), MCP SDK 2.3.0, 8 of 8 tools: supported`.
  3. **All three:** the dummy-identifier rehearsal in `hermes.md` (no signature, nothing runs): `absent` clean, the second identifier refused, the task stopped, a fresh start compared.
  4. **Hermes run:** the advisories task from Hermes with the four package lines (paid model calls); the operator signs; the customer authorises the exact identity with a fresh canary; the agent's user passes the identifier; record the time to the three identifiers and to the result, the outcome, the record's hash against `sha256sum`, one Discord post at the test destination, and the customer's `hyalos-verify` (exit 0, and 1 on an altered copy).
  5. **Archon run:** the same with `archon workflow run hyalos-os-task` and `hyalos-os-pass`, with `DO_NOT_TRACK=1`.
  6. **Operator, decision:** revoke the credential; stop `hyalos mcp --listen`.

- The profile offers the model `start_os_task`, `job_status` and `job_result` only (design §2: the workflow uses start, status and result). `list_tasks`, `list_approvals`, `list_learnings` and `start_job` are left off too: a lost start reply is reconciled by the user with `hyalos tasks`, outside the model (design, integration).
- Turning off every built-in toolset is not enough with Hermes 1.0.8. `platform_toolsets.cli: []` also drops the MCP server's toolset, so the list is `[mcp-hyalos]`. Every other platform needs the same row, or it falls back to its default toolset. The `hermes-mobile-app-connector` plugin adds `mobile_device`, and Hermes turns it, `qqbot` and `weixin` on unless `plugins.disabled` names them, so `plugins.enabled: []` and those three disabled. And with tool search on, the model is offered `tool_search`, `tool_describe` and `tool_call` in place of the tools, so `tools.tool_search.enabled: "off"`. Each was seen on bot1 and each is a refusal in `hermes_check.py`.
- The profile names the credential as `${HYALOS_AGENT_CREDENTIAL}` and the agent's user writes it into the profile's `.env`. `hermes_check.py` refuses a profile with `hyalos-agent-` written anywhere in it.
- `hermes_check.py profile` reads YAML with PyYAML, since Hermes rewrites the profile itself (`_config_version`, plugins). Without PyYAML it refuses rather than guessing. Hermes's own Python has it, and so does CI's Ubuntu.
- `probe` exits 0 only for `supported`, 1 for `unsupported` and 2 for `stop`. An MCP SDK before 2 is `unsupported` (ADR-0073: 1.26.0 speaks 2025-11-25 at most). An SDK from 2.0 to 2.2 is `stop`, since no record says what it speaks.
- The rehearsal of a second authorisation uses a dummy identifier on a task whose program is unsigned, so nothing runs, and it doubles as the leak test the design asks for before a real handoff (R3). A signature is for the program, so the rehearsal first checks with `hyalos status` that it still waits for one, and is not run where the program is signed.
- `absent` refuses a link it meets, to a file or a directory, rather than skip it: a value behind a link would be in no file it read. Hermes's state on bot1 held no links.
- The profile check refuses any setting of the server entry, or of its `tools` map, that it does not know. Hermes 1.0.8 reads more (`transport`, `lazy`, `oauth`, `expose_client_tools` …); `timeout` and `connect_timeout` are allowed.

## Discoveries

- Hermes 1.0.8's chat goes through its gateway, which needs the image's own start-up (s6). With `--entrypoint hermes` the chat fails `Gateway connection timed out; no local fallback`. Other commands (`--version`, `mcp test`, `tools list`, `profile create`) run either way.
- An image built from Hermes's tag without its git metadata reports `vunknown`. The published image reports `v1.0.8 (2026.9.24) · upstream a6a70598`, which `probe` needs, so Slices 7 and 8 should record the published image's digest.
- Hermes 1.0.8 has no catch-all row in `platform_toolsets`: 14 platforms are built in and 11 more come from bundled platform plugins (a2a, buzz, google_chat, irc, line, ntfy, photon, raft, simplex, sms, teams). A Hermes upgrade may add more, so the check is re-run after one.
- Bundled plugins of kind `platform`, `backend` and `model-provider` are on without `plugins.enabled`; only `plugins.disabled` turns them off.
- `hermes mcp test` writes no `logs/agent.log` on a clean connection, so a missing log shows nothing either way. The wire is the evidence: `probe` needs `mcp test` to connect to a server that refuses `initialize`.
- Slice 7: the Hermes trial runs with `hyalos mcp --listen` beside it, and the timing fields are the same as Archon's. Slice 8: `docs/operations/hermes.md` and the client table in `mcp.md` are the pages to link.
