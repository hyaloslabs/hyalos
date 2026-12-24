# Driving a hyalOS task from Hermes Agent

Hermes Agent can drive the advisory-triage task ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts)) through Hyalos's MCP server ([mcp.md](mcp.md#hyalos-tasks-the-agent-starts)), as an [Archon workflow](archon.md) does. It does so over MCP revision 2026-07-28 only. A Hermes that opens with `initialize` is refused and unsupported, and there is no other way in: no command-line path, no older revision ([ADR-0073](../adr/0073-clients-on-older-mcp-revisions-are-unsupported.md)).

This page sets up one Hermes profile that offers its model three tools, `start_os_task`, `job_status` and `job_result`, and nothing else. It checks the profile and the Hermes version before any submission, then runs the task.

## Which Hermes

| Version | Checked | What was shown |
| --- | --- | --- |
| 1.0.3 | December 20, 2026 ([#656](https://github.com/hyaloslabs/hyalos/pull/656)) | Against the engine at `03f4ccf`, over stdio, with a credential: all 8 tools discovered, and the advisories task run once (a one-maintainer simulation) |
| 1.0.8 (`nousresearch/hermes-agent:v1.0.8`, upstream `a6a70598`, MCP SDK 2.3.0) | December 22 and 24, 2026 | Against the engine's MCP protocol layer at `3349baf` (`hyalos-mcp-conformance`, its fixture tools, no credential), over HTTP on loopback: it opens with `server/discover` and sends `_meta` with `2026-07-28` on every request, never `initialize`. The profile below offers its model exactly the tools it includes, and Hermes resolves every platform's tools to the `hyalos` server alone. With `protocol: legacy` it sends `initialize`, is refused with `-32601` and connects to nothing. Not yet checked against the engine's own eight tools |

Check again whenever Hermes changes version, with [the check below](#check-it-before-you-submit). If a version opens with `initialize`, record it in [mcp.md](mcp.md#which-clients-can-connect)'s table as unsupported and run nothing from it.

`protocol: stateless` does not stop Hermes from trying `initialize`. In 1.0.3 and 1.0.8, when `server/discover` is rejected, Hermes falls back to `initialize` whatever the setting says; only `legacy` changes the order. Against Hyalos the fallback can open no session, since the server refuses `initialize`. It shows in the profile's `logs/agent.log` as `falling back to legacy initialize`, which the check reads.

## Who does what

Nothing here decides. No tool the profile offers signs, authorises, cancels or passes the customer's identifier.

- **You, the operator:** set the task up ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts)). **Decision:** issue the agent a credential with `hyalos agent issue hermes` ([mcp.md](mcp.md#issuing-the-agent-a-credential)). Serve the MCP server while Hermes uses it. **Decision:** sign the program with `hyalos os sign <program>`. Revoke the credential when you are done.
- **The agent's user:** sets up the Hermes profile and writes the credential into it, runs the check, talks to Hermes, relays the task identity to the customer, and hands over the identifier the customer returns with `hyalos pass-authorisation` in their own terminal, never through Hermes.
- **The customer:** authorises the exact task identity at their notary and verifies the record with their own `hyalos-verify` ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)).

## Set up the profile

These steps run Hermes from its published image, as the 1.0.8 check did. Hermes keeps its own state in a directory of its own, which holds nothing of Hyalos's but the credential you write into it. In your terminal:

```
IMAGE=nousresearch/hermes-agent:v1.0.8
HERMES_DATA=$HOME/hermes-hyalos            # Hermes's own state
mkdir -p "$HERMES_DATA"
hermes() {
  docker run --rm -i --init --user "$(id -u):$(id -g)" -e HOME=/opt/data --network host \
    -v "$HERMES_DATA:/opt/data" --entrypoint /opt/hermes/bin/hermes "$IMAGE" "$@"
}
docker pull "$IMAGE" && docker image inspect "$IMAGE" --format '{{index .RepoDigests 0}}'
hermes profile create hyalos
```

Record the digest: it is the version you check. Then:

1. Add the settings in `preview/hermes/profile.yaml` to `$HERMES_DATA/profiles/hyalos/config.yaml`, replacing the keys of the same name (`mcp_servers`, `platform_toolsets`, `plugins`, `tools`), and set the model the profile uses there (`model.default`, `model.provider` and its key, as Hermes's own setup writes them). Leave every other key of the profile as Hermes wrote it. Keep this profile for Hyalos alone: set up no messaging platform in it.
2. Write the credential into `$HERMES_DATA/profiles/hyalos/.env` as one line, `HYALOS_AGENT_CREDENTIAL=hyalos-agent-…`. Paste it yourself, never through an agent. Hermes keeps that file at mode 0600 and fills `${HYALOS_AGENT_CREDENTIAL}` in the header from it when it connects, and `mcp test` shows it as `***`. In the 1.0.8 check, after a test and a chat, a dummy credential was in no file of Hermes's state but `.env`, and in no request to the model.
3. Check the profile, with Hermes's own Python, which has the YAML reader the check needs:

   ```
   docker run --rm -i --init --user "$(id -u):$(id -g)" -v "$HERMES_DATA:/opt/data:ro" \
     -v "$PWD/preview:/check:ro" --entrypoint /opt/hermes/.venv/bin/python "$IMAGE" \
     -I /check/hermes_check.py profile /opt/data/profiles/hyalos/config.yaml
   ```

   It prints `ok: profile offers the model start_os_task, job_status and job_result only`, or one `refused:` line for each setting that would offer more, or that the check does not know. Run it again after any change to the profile, after `hermes tools`, `hermes plugins` or `hermes mcp configure`, which rewrite it, and after a Hermes upgrade, whose new platforms or plugins it does not know.

What the settings do:

| Setting | Why |
| --- | --- |
| `mcp_servers.hyalos` with `url` and the `Authorization` header | Hermes in Docker reaches `hyalos mcp --listen 127.0.0.1:8765` on the host (`--network host`). Over stdio, `hyalos mcp` would run inside Hermes's container, and the engine's config directory, with its keys, would have to be mounted there. Over loopback HTTP the engine stays on the host, and Hermes holds only its credential |
| `protocol: stateless` | Revision 2026-07-28 ([above](#which-hermes)) |
| `tools.include: [start_os_task, job_status, job_result]`, prompts and resources off | Start, status and result. `pass_authorisation` is left off: any agent credential could call it ([mcp.md](mcp.md#hyalos-tasks-the-agent-starts)), so the profile does not offer it, and the identifier never passes through the model |
| `sampling.enabled: false` | Hyalos asks the client for nothing; this keeps it so |
| `platform_toolsets`, each of the 25 platforms `[mcp-hyalos]` | No built-in toolset: no terminal, file tools, code execution, browser, memory, delegation or the rest. Hermes has no catch-all row: a platform with none gets its default, `hermes-<platform>`, with the terminal and the file tools, and its gateway starts any platform it finds set up. In the 1.0.8 check, with the telegram row taken out, Hermes resolved telegram's tools to `terminal`, `file`, `code_execution`, `browser` and 13 more. The 25 are the 14 Hermes 1.0.8 builds in and the 11 its bundled platform plugins add |
| `plugins.enabled: []`, `plugins.disabled` naming `hermes-mobile-app-connector`, `qqbot` and `weixin` | A plugin adds toolsets of its own. Hermes 1.0.8 adds those three to `enabled` at start unless `disabled` names them, and `disabled` wins |
| `tools.tool_search.enabled: "off"` | Hermes otherwise hands the model a search bridge (`tool_search`, `tool_describe`, `tool_call`) in place of the tools. Off, the model is offered the three tools themselves |

With these settings the 1.0.8 check saw the model offered exactly the tools the profile includes, by the names `mcp__hyalos__<tool>`, and no other.

A profile is not a sandbox. Hermes itself, its gateway and its plugins' code run with access to its data directory. What the settings limit is what the model can call. Do not infer more from a prompt or from what the model says it can do.

**A native install.** If Hermes runs on the host, not in Docker, it can start the server over stdio instead. Replace `url` and `headers` with:

```
    command: hyalos              # or <set>/engine/hyalos
    args: [mcp]
    env:
      HYALOS_AGENT_CREDENTIAL: "${HYALOS_AGENT_CREDENTIAL}"
```

and check the profile with Hermes's own Python: `<hermes python> -I preview/hermes_check.py profile ~/.hermes/profiles/hyalos/config.yaml`. This form was not part of the 1.0.8 check. As for any client that starts `hyalos mcp`, see [which engine a client starts](hyalos-tasks.md#which-engine-a-client-starts) after an upgrade.

## Check it before you submit

Do this once per Hermes version and engine, before the first task. Serve the MCP server in your own terminal, with no task open that a starting runner would resume ([hyalos-tasks.md](hyalos-tasks.md#which-engine-a-client-starts)):

```
hyalos mcp --listen 127.0.0.1:8765
```

Then, in the agent's user's terminal:

```
hermes --version > hermes.version
sdk=$(docker run --rm --entrypoint /opt/hermes/.venv/bin/python "$IMAGE" \
  -c 'import importlib.metadata as m; print(m.version("mcp"))')
log=$HERMES_DATA/profiles/hyalos/logs/agent.log
from=$(stat -c %s "$log" 2>/dev/null || echo 0)
hermes -p hyalos mcp test hyalos > hermes.test
set --; [ -e "$log" ] && set -- --log "$log" --log-from "$from"
python3 -I preview/hermes_check.py probe --version hermes.version --sdk "$sdk" \
  --test hermes.test "$@"
```

`mcp test` writes no `logs/agent.log` when it connects cleanly, so on a new profile there may be none: the check leaves out `--log` then. A log that is there and cannot be read is `stop`. Expect one line and exit 0:

```
Hermes Agent 1.0.8 (upstream a6a70598), MCP SDK 2.3.0, 8 of 8 tools: supported
```

`mcp test` lists every tool the server has, all eight. The model is offered only the three the profile includes. Any other line:

- **`unsupported`**: the client opened with `initialize`, its log shows the fallback, or its MCP SDK is older than 2. Record the version in [mcp.md](mcp.md#which-clients-can-connect) as unsupported and run nothing from it.
- **`stop`**: the evidence does not say. The version or the SDK is unknown or older than 2.3.0, the test failed for another reason (a credential refused, a server not running), or the tools are not the engine's eight. Find out why before any submission.

## Rehearse the handoff with a dummy identifier

Before the first real handoff, rehearse it once on the real setup, with an identifier the notary never issued. It shows that the identifier stays out of Hermes, and what to do when the customer authorises again. Nothing runs and nothing is spent, but only while the program is unsigned. A signature is for the program, not for one task, so a program you have signed before, for an earlier run, stands for this task too.

1. In Hermes, start the task as in [Run it](#run-it), step 2. Note the v1 task id. Then, in your own terminal, run `hyalos status <task>`. It must read `waits for the operator to sign program …, and for the customer's authorisation of hyalOS task …`. If it reads only `waits for the customer's authorisation …`, the program is signed and a job would start as soon as an identifier is kept: run `hyalos stop <task>` and do not rehearse on this install. Do not sign the program.
2. In the agent's user's terminal, make a dummy identifier and hand it over:

   ```
   head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n' > dummy.id
   hyalos pass-authorisation <task> "$(cat dummy.id)"
   ```

3. Ask Hermes for the task's status. It waits only on your signature, `waits for the operator to sign program …`: the identifier is kept.
4. Look for the dummy in everything Hermes kept:

   ```
   python3 -I preview/hermes_check.py absent dummy.id "$HERMES_DATA"
   ```

   It must print `ok: the dummy value is in none of <n> files`. If it names a file, the identifier reached Hermes: stop, and find out how before any real handoff.
5. In the agent's user's terminal, hand over a second dummy, as if the customer had authorised again (`notary authorize --again`):

   ```
   head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n' > dummy2.id
   hyalos pass-authorisation <task> "$(cat dummy2.id)"
   ```

   It is refused, `os.authorisation_given`: the first identifier stands, and the notary would accept only the newest round.
6. So stop the task: `hyalos stop <task>`. Wait until `hyalos status <task>` reads `cancelled (agent)` before anything starts again: only one task per identity may wait.
7. Start afresh from Hermes. It answers a new v1 task id. Compare the identity it gives with the one before, and have the customer authorise that exact identity before any handoff. Then stop it too, if it was only for the rehearsal.

The same steps are what to do for real when the customer authorises again after you handed over an identifier: the first stands, so stop the waiting task and start afresh. Nothing retries by itself.

## Run it

1. Serve the MCP server in your own terminal: `hyalos mcp --listen 127.0.0.1:8765`. Turn it off when you are done: any process on the machine can reach the port, and the credential is what keeps it out ([mcp.md](mcp.md#over-http-on-loopback)).
2. Start Hermes's chat. It needs the image's own start-up, which runs Hermes's gateway:

   ```
   docker run --rm -it --network host -e HERMES_UID="$(id -u)" -e HERMES_GID="$(id -g)" \
     -v "$HERMES_DATA:/opt/data" "$IMAGE" -p hyalos chat
   ```

   Ask it, once, to call `start_os_task` with the task `advisories` and these four input lines, each one string, in this order, and to reply with the task id, the hyalOS task identity and the program:

   ```
   npm lodash 4.17.20
   npm minimist 1.2.5
   PyPI jinja2 2.11.2
   crates.io time 0.1.43
   ```

   The preview's measures time `hyalos start-os`, not Hermes ([the measures](hyalos-preview.md#the-three-measures)). For Hermes's own time, note the clock at your request and at the reply with all three.
3. Relay the identity to the customer, who authorises it (`notary authorize --dir <notary directory> --task <identity> --attempts 1`) and returns the identifier. **Decision:** sign the program in your own terminal: `hyalos os sign <program>`. The agent's user hands over the identifier in their own terminal: `hyalos pass-authorisation <task> <identifier>`. Never paste it into Hermes.
4. Follow the task. Ask Hermes for `job_status` on the task, or run `bash .archon/scripts/hyalos-wait.sh <task>` in your own terminal, which shows who can act at each step ([archon.md](archon.md#the-wait-node)). Once it reads `completed`, ask Hermes for `job_result`. The run succeeded only if the outcome is `succeeded`, with the task identity, the program, the record's SHA-256 and its path. For Hermes's own time, note the clock at the result too.
5. The customer verifies the record ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)).

**Reconnect.** Nothing about the task lives in Hermes: it is all in Hyalos, under the v1 task id. If the chat closed or Hermes stopped, start a new chat and ask for `job_status` and `job_result` on that id, or run `hyalos status <task>` and `hyalos result <task>` yourself. Never ask Hermes to start the task again: that starts a second task, or is refused `os.task_waiting` while the first waits.

**A lost reply.** If Hermes's call to `start_os_task` failed or its answer was lost, look in your own terminal before asking again: `hyalos tasks` lists the newest tasks. If one was created, follow it by its id.

**When you are done.** Stop `hyalos mcp --listen`. **Decision:** revoke the credential with `hyalos agent revoke <id>` once no task you mean to follow waits on it. A revoked credential stops no task ([mcp.md](mcp.md#issuing-the-agent-a-credential)).

## What Hermes's model provider sees

Hermes sends its prompts, and every tool answer, to the model provider the profile names. **The provider is an outside party.** It sees the package lines, the task id, the task identity, the program digest and the result's fields. It never sees the credential, which Hyalos never returns and Hermes keeps out of the model's context, nor the customer's identifier, which never passes through Hermes.

`preview/test_hermes.py` checks the profile check, the probe's verdicts and the dummy scan, and CI's lint job runs it.
