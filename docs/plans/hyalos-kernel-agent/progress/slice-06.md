# Slice 6 — The operations pages and the Archon proof on bot1

| | |
|---|---|
| **Status** | blocked |
| **Issue** | #631 |
| **PR** | none (no PR is opened) |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-20 |

## Blocked on

**Stop condition:** "Stop if bot1 lacks Archon or `~/projects/archon-spike` (A1), `/dev/kvm` (A2), a built install with `hyalos-task-start`, or a notary with a fresh canary (design.md §7 R11). The developer prepares bot1 before this slice; the executor does not set it up."

I checked bot1 read-only over `ssh hivrr-bot` on 2026-12-20:

| Needed | On bot1 |
|---|---|
| Archon (A1) | present, `~/.local/bin/archon`, CLI v0.18.0 |
| `~/projects/archon-spike` (A1) | present, with `.archon/workflows/hyalos-fix-issue.yaml` and `.archon/mcp/hyalos.json` |
| `/dev/kvm` (A2) | present, `crw-rw----+ root kvm` |
| `hyalos` with Slices 3 to 5 | **no**: `~/.local/bin/hyalos` is `0.1.10`, built before `start_os_task` (#642 merged at `42abe49`) |
| `<install>/hyalos-task-start` | **no**: `/home/chad/.local/lib/hyalos-os` holds `attest`, `hyalos-effect-discord`, `hyalos-effect-github`, `hyalos-kernel`, `hyalos-source-osv`, `hyalos-verify` and `task-kernel`, all from 2026-12-06 |
| The task setup file | **no**: `~/.config/hyalos/hyalos-os/tasks` does not exist |
| A notary with a fresh canary | **no** notary process was running |

**Prepared on 2026-12-20**, with the developer's go-ahead to prepare bot1:
- **Build:** `main` at `42abe49` was built on bot1 into `~/.cache/hyalos-agent-build` by `~/.local/state/hyalos-agent/build.sh`.
- **Install:** `~/.local/state/hyalos-agent/install.sh` installed `hyalos` (`~/.local/bin` and `~/.local/lib/hyalos-engine`), the hyalOS programs including `hyalos-task-start` (`~/.local/lib/hyalos-os`), and the notary and canary (`~/.local/state/hyalos-joint/customer`).
- **Rollback:** the 0.1.10 binaries are kept in `~/.local/state/hyalos-agent/prev-0.1.10/`, and the log was backed up first (`log-before-agent.db`, 159 events).
- **Task setup:** the guest and the task's files were copied to `~/.local/share/hyalos-tasks/advisories/` (mode 644), and `~/.config/hyalos/hyalos-os/tasks/advisories` was written (mode 600).
- **Notary:** it runs on `127.0.0.1:7047` from its existing directory, with the same signing and transport keys as the engine's `settings`. The policy in force permits `run_program`.
- **Archon:** it finds both workflows in a checkout of `issue/631` (`~/projects/hyalos-agent`). A real run of `hyalos-os-pass` against task 999999 ran `hyalos pass-authorisation` and failed `there is no such task`, as it should.

**Canary:** the developer replaced the model credential on 2026-12-20, after `canary check` had got 401 on its control. `canary check` then passed ("the provider refused the forged body", exit 0), and `canary status` reads `fresh`. The notary was restarted under `setsid` after it was found to have exited with the ssh session that started it.

**First proof run, 2026-12-20: blocked on a code change.**
- The developer issued the credential and launched `hyalos-os-task`. `start` returned task `165`, hyalOS task `78d440b0…267e` and program `b0fd2d81…42141`.
- The program was already signed from 2026-12-06 (`os.already_signed`), and the customer authorised a new round with `--again`. The identifier went in through `hyalos-os-pass`, launched from a second checkout: "Task 165 keeps the customer's authorisation."
- Job 166 ran: 17 answers were notarised. The customer's `hyalos-verify` passes the record (exit 0, `audit passed`, "all 17 answers were attested", "attempt 1 of at most 1 under this authorisation, 2 authorised earlier").
- But the job ended `failed`, `os.monitor_failed`, and `report` said so.
- `runs/task-165.log` holds the cause: `panicked at …/std/src/io/stdio.rs: failed printing to stdout: Broken pipe (os error 32)`.
- Why: `hyalos run --mcp-start` writes `task <id>` to its stdout, the MCP server's pipe, and then runs the job in the same process with that stdout. The monitor inherits it (`os_launch::live` sets only stdin), and after the record is committed it prints `committed: …` with `println!` (`hyalos-os/monitor/src/main.rs:939`). By then the `start` node's `hyalos mcp` has exited, so the pipe is closed, the print panics, and the monitor exits 101.
- Slice 5's tests did not catch it: their stub monitor prints nothing, and the server stays up while they run.
- Stop condition: "Stop if the proof needs a code change."
- The developer approved the fix as its own PR. #643 (`cb136fc`) points the runner's standard output at the run's log once `task <id>` is sent; its test `local_3_7_…` passed in CI. bot1's `hyalos` was rebuilt from the fix commit `03f4ccf` and installed. Nothing in hyalOS changed.

**Second proof run:** waiting on the developer.

## Preflight

On `main` at `42abe49`, with Slices 1 to 5 merged. `docs/operations/hyalos-tasks.md:9` (the rule), `:165-220` (step 7) and `:212` (the statement this slice replaces) match `context.md`. No difference touches this slice's Contracts.

## What is done

The pages and the example are written:
- `docs/operations/hyalos-tasks.md` covers the task setup file, the agent's path, compaction and reboot while a task waits, `--again`, the replaced `:212` statement, and the two new reason codes.
- `docs/operations/mcp.md` covers both tools and both commands, the §2.2 statuses, who ended a cancelled task, and `list_tasks`.
- `docs/operations/archon.md` is new.
- The example is `.archon/workflows/hyalos-os-task.yaml`, `.archon/workflows/hyalos-os-pass.yaml`, `.archon/scripts/hyalos-wait.sh` and `.archon/mcp/hyalos.json`.

The plan's Verify greps on the pages, the workflows and the config give the expected answers, with the deviation below for the `jq` line. `cargo xtask docs` is CI's.

The wait-script check (6.6), run against the stub `hyalos`:

```
exit 0 calls 1     (completed)
exit 3 calls 1     (cancelled, WAIT_POLLS=2 WAIT_INTERVAL=0)
exit 5 calls 2     (working,   WAIT_POLLS=2 WAIT_INTERVAL=0)
exit 4 calls 1     (not json,  WAIT_POLLS=2 WAIT_INTERVAL=0)
```

The `wait` node's block in `.archon/workflows/hyalos-os-task.yaml` only assigns the substituted task id and runs `bash .archon/scripts/hyalos-wait.sh "$task"`.

MCP config top-level key: hyalos
Workflow input mechanism: `archon workflow run <name> --input <name>=<value>`, one per input. The flag is from Archon's CLI help (`archon workflow run --help` on bot1: "--input <name>=<value> Supply a declared workflow input"). A workflow declares its inputs under a top-level `inputs:` map of `<name>: { description: … }`, the form of the workflows bundled in bot1's Archon binary. A bash node gets each one as the environment variable `INPUTS_<NAME>`, not by substituting `$INPUTS.<name>`, which Archon substitutes only in prompts and `when:`. A throwaway bash-only workflow with no model showed this on bot1 (Archon v0.18.0, 2026-12-20): `--input task="131 x"` gave `$INPUTS.task` as `.task` and `INPUTS_TASK` as `131 x`.
Workflow input keys: `task` and `authorisation`, declared by `.archon/workflows/hyalos-os-pass.yaml` itself, which its bash node reads as `INPUTS_TASK` and `INPUTS_AUTHORISATION`, assigned unquoted and quoted where used.

The `wait` and `pass` bash nodes rely on these variables from the developer's shell: `PATH` (to find `hyalos`), and `HYALOS_DATA_DIR`, `HYALOS_CONFIG_DIR`, `XDG_DATA_HOME` or `XDG_CONFIG_HOME` when set. Neither uses `HYALOS_AGENT_CREDENTIAL`.

## Acceptance

Not yet shown: the end-to-end rows (S-05.1, S-05.2, S-05.5, S-07.1 to S-07.6, 6.4) wait for the proof on bot1.

| ID | How it is shown |
|---|---|
| 6.1 | `docs/operations/hyalos-tasks.md`, *Tasks the agent starts* and step 7.5 |
| 6.2 | `docs/operations/mcp.md`, *hyalOS tasks the agent starts* |
| 6.3 | `docs/operations/archon.md` |
| 6.5 | The reason-code table of `docs/operations/hyalos-tasks.md` |
| 6.6 | The stub check above |
| S-06.4.e1 | `grep -n "do not show a hyalOS task" docs/operations/hyalos-tasks.md` prints nothing |
| S-07.2.e1 | The two credential greps on `.archon/` print nothing |
| S-07.3.e1 (static) | The four quoting greps print nothing |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| The MCP config's top-level key is expected to be `mcpServers`, and the `jq` line reads `.mcpServers \| keys` | The spike's file has no wrapper. Its top-level key is the server's name, `hyalos`, so the `jq` line is `jq -r 'keys \| join(",")'`, which prints `hyalos` | Copied from bot1's `~/projects/archon-spike/.archon/mcp/hyalos.json`, as the Contracts require | n |
| Inputs read from the spike's file and Archon's CLI help | The `inputs:` declaration and the `$INPUTS.<name>` substitution are from the workflows bundled in bot1's Archon binary. The `--input` flag is from the CLI help. | The help shows how to supply an input, not how a workflow declares one. The bundled workflows show it without guessing. | n |
| The spike's config runs `/home/chad/.local/bin/hyalos` with `mcp --base main` | The committed config runs `hyalos` from `PATH` with `mcp` | A committed file names no user's home. `--base` matters only to `start_job`. | n |

## Decisions

- The wait script parses the status with `python3`, as the spike's node did, since `jq` is not known to be on bot1.

## Discoveries

- Archon does not substitute `$INPUTS.<name>` into a bash node: a declared input reaches it only as `INPUTS_<NAME>`. The pass workflow's first draft, written from the bundled workflows' prompts, would have passed an empty task id. The probe above found it before the proof, and the pass node reads `INPUTS_TASK` and `INPUTS_AUTHORISATION`.
- Archon refuses a second workflow in a checkout while one runs there ("This worktree is in use by `hyalos-os-task`"), even with `--no-worktree`. The pass workflow is launched from a second checkout (`git worktree add --detach`), and `docs/operations/archon.md` step 3 says so.
- The proof's four inputs give the task identity the joint run of 2026-12-06 authorised, so the customer's `notary authorize` needed `--again` for a new round. It was run before the task held any identifier, so the task kept the newest round. The program was the same, already signed, and `os sign` refused it with `os.already_signed`.
- A workflow is run from its committed checkout with `--workflow-source .`: `archon workflow run` otherwise reads definitions from the repository's base branch, `main`, which has no `.archon/` until this slice merges.
