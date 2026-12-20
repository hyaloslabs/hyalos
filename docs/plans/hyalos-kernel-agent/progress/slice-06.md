# Slice 6 — The operations pages and the Archon proof on bot1

| | |
|---|---|
| **Status** | done |
| **Issue** | #631 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-20 |

## bot1: its preparation and the proof runs

The slice first stopped on its preflight condition: "Stop if bot1 lacks Archon or `~/projects/archon-spike` (A1), `/dev/kvm` (A2), a built install with `hyalos-task-start`, or a notary with a fresh canary (design.md §7 R11). The developer prepares bot1 before this slice; the executor does not set it up."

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

**Second proof run, 2026-12-20: succeeded.** The evidence is under *Proof on bot1* below. After it, the developer revoked the credential and cancelled task 175, the S-07.1.e2 run, which read `cancelled (operator, cancelled.operator)`.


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

## Proof on bot1

The developer played the operator, the agent's user and the customer, each step in their own terminal on bot1. The executor read the outputs on bot1 and ran only reads: `status`, `result`, `os show` and the customer's `hyalos-verify`.

Agent credential issued: 2026-12-20, `hyalos agent issue archon-agent` (agent 160), by the developer. The executor never read or printed it.
Agent credential revoked: 2026-12-20, `hyalos agent revoke 160`, by the developer (`hyalos agent list`: `revoked … (agent.revoked)`). The developer also revoked the older `claude-code` (2) and `archon-spike` (130) credentials.

**S-07.1.e1, S-05.2.e1, S-05.1.e1 and S-05.5.e1** (`hyalos` built from #643's commit `03f4ccf`, the same code as `main` at `cb136fc`):

1. **Start.** The developer ran `archon workflow run hyalos-os-task --workflow-source . --no-worktree` (Archon run `b8e98e6f-449e-4deb-a859-6d0aa992f230`). `start` answered v1 task `170`, hyalOS task `78d440b0072becf4bab1c968e478dc6e606aca6539450e5e31a78326ea27267e` and program `b0fd2d817b3c950dffe3399fecc01a16c1bc8543de4ea841992e7259c3e42141`.
2. **Sign, authorise and pass.**
   - The program was already signed (2026-12-06).
   - The customer ran `notary authorize … --attempts 1 --again`.
   - The developer ran `hyalos-os-pass` from the second checkout (Archon run `42e99928-fe9d-447a-b977-ceac4a2ab1b2`): one bash node, 155 ms, "Task 170 keeps the customer's authorisation." The identifier is not recorded here.
3. **Run and report.**
   - `wait` printed `19:58:55 task 170: working`, then `20:04:26 task 170: completed`, and exited 0.
   - `report` read `job_result`: "The `job_result` outcome for task 170 is **succeeded**, with reason code `os.ok`", with the identity, the program, record SHA-256 `67353091a282336060c0347028db2657c721380a7bf04187fb32afbf353adb63` and record path `/home/chad/.local/share/hyalos/hyalos-os/runs/171/record`.
   - The job, 171, ended `Succeeded os.ok descriptor_held`. Its log line reads `ok: 20 inputs, 17 inferences by claude-haiku-5-5`, and `sent: discord:1584300407163846680`.
4. **Customer.**
   - `sha256sum` of the record gives `67353091a282336060c0347028db2657c721380a7bf04187fb32afbf353adb63`, `job_result`'s `record_sha256`.
   - The guest file in the run directory is named `guest`, and it is byte-identical to the setup's `micropython.wasm`.
   - The command was `env -i PATH=/usr/bin:/bin hyalos-verify /home/chad/.local/share/hyalos/hyalos-os/runs/171/record /home/chad/.config/hyalos/hyalos-ledger/ledger --operator-public /home/chad/.local/state/hyalos-joint/customer/operator.pub --notary-public /home/chad/.local/state/hyalos-joint/customer/notary.pub --guest /home/chad/.local/share/hyalos/hyalos-os/runs/171/guest`. It exited 0. Its report lines include:
     ```
     audit passed
     proven: every link's signature verifies under the operator's public key
     proven: this record is at link 7 of 8, with one result for its run
     proven: all 17 answers were attested by the trusted notary for this run and position, inside the run's window, each with a sequence number equal to its position
     attempt 1 of at most 1 under this authorisation, 3 authorised earlier, for this exact task on this notary
     provider canary: forged body refused at 2026-12-20 18:35:28 UTC, the oldest pass in this record, checked by the customer on this notary
     ```
   - The inputs: the record's 20 `inputs_hex` entries, decoded, equal in order the 20 records framed in the run directory's one `inputs` file (`hyalos.inputs/2`, 20 records, no trailing bytes). Records 0 to 2 are byte for byte the setup's `contract`, `sdk.py` and `script.py`. Records 3 to 19 are the advisory data lines, such as `GHSA-29mw-wpgm-hmr9	npm	lodash	4.17.20	MODERATE	…`. The check parsed the framing with `python3` in place of `jq | xxd`, as neither is known to be on bot1.
5. **IDs.** Archon run `b8e98e6f-449e-4deb-a859-6d0aa992f230`, v1 task `170`, job `171`.

**S-05.5.e2.** A copy of the record with one byte flipped, verified the same way: `refused: this record's task is not the one its guest and inputs give`, exit 1.

**S-07.3.e1.** The dry run of `hyalos-os-task` resolved the wait node's line to `task='131'`, and the shell assigns `131` (`printf "[%s]" "$task"` printed `[131]`).

**S-07.3.e2.** On bot1, `hyalos status 999999 --json` answered `there is no such task` and exited 1. `hyalos-wait.sh 999999` printed `cannot read the status of task 999999` and exited 4, so the node fails.

**S-07.4.e1.** The program of run 2 was already signed, and the identifier went in during the wait. `wait` saw only `working` and then `completed`: the authorised wait and the running job both read `working`, and the job's start (19:58:55 to 20:03:48) was not a state the poll could tell apart. The workflow still reached the terminal status and reported the result.

**S-07.1.e2.** The program could not be left unsigned: it has been signed since 2026-12-06, and `os revoke` would be another decision. So the developer ran the workflow again and the customer authorised nothing, a run that can never get both. The run was Archon `3b787c96-054a-4fac-8a46-b4f4a8bc064b`, with `WAIT_POLLS=2` so the limit came after a minute. `start` answered task `175`. `wait` printed `20:10:24 task 175: working` and `task 175 is still working after 2 polls`, then exited 5. `report` was skipped (upstream failed: wait), and Archon ended "Workflow did not complete successfully". No success was reported. Afterwards task 175 still read `working`, waiting for the customer's authorisation, as `docs/operations/archon.md` says a task does when the wait gives up.

**prd M2.** `hyalos os show` of tasks 165 and 170 lists no `Held` job.

**First run (task 165, job 166).** It ended `failed os.monitor_failed` on the runner's broken pipe, fixed by #643. Its record also passes the customer's audit (exit 0).

## Acceptance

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
| S-05.1 (verifier side), S-05.1.e1 | *Proof on bot1*, step 4: the verifier passes the record, which binds the guest and the inputs to the relayed identity, and the record's 20 decoded `inputs_hex` entries are the 20 framed records of the run's `inputs` |
| S-05.2, S-05.2.e1 | *Proof on bot1*, steps 2 and 3: the identifier went in through the pass workflow's bash node, and the notary served all 17 answers of job 171, which ended with a record |
| S-05.5, S-05.5.e1 | *Proof on bot1*, step 4: `hyalos-verify` under `env -i` exits 0, `audit passed` |
| S-05.5.e2 | *Proof on bot1*: the one-byte copy is refused, exit 1 |
| S-06.4, S-06.4.e1 | The `:212` statement is gone, `mcp.md` lists both tools and both commands, and `cargo xtask docs` is CI's `lint` job on this PR |
| S-07.1, S-07.1.e1 | *Proof on bot1*: Archon run `b8e98e6f…`, task 170, job 171, `completed` and `succeeded`, with the record verified |
| S-07.1.e2 | *Proof on bot1*: the run that is never authorised ends at the wait's limit, exit 5, `report` skipped, no success (see Deviations) |
| S-07.2, S-07.2.e1 | The two credential greps on `.archon/` print nothing, and `HYALOS_AGENT_CREDENTIAL` appears only as `$HYALOS_AGENT_CREDENTIAL` |
| S-07.3, S-07.3.e1, S-07.3.e2 | *Proof on bot1*: `task='131'` assigns `131`, and an unknown task's status fails the wait with exit 4 |
| S-07.4, S-07.4.e1 | The wait-script stub check (only `completed` exits 0) and *Proof on bot1*: the wait saw only `working` and `completed`, and `report` read `succeeded` |
| S-07.5, S-07.5.e1 | `docs/operations/archon.md` sets `DO_NOT_TRACK=1` (or `ARCHON_TELEMETRY_DISABLED=1`), and every passphrase, credential and decision step is the developer's, in their own terminal |
| S-07.6, S-07.6.e1 | `allowed_tools: []` and `mcp:` each appear twice, once for each driving node, and the config names only `hyalos` |
| 6.4 | The two dated lines under *Proof on bot1*, issued and revoked, with no credential |
| prd M2 | *Proof on bot1*: no `Held` job in tasks 165 and 170 |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| The MCP config's top-level key is expected to be `mcpServers`, and the `jq` line reads `.mcpServers \| keys` | The spike's file has no wrapper. Its top-level key is the server's name, `hyalos`, so the `jq` line is `jq -r 'keys \| join(",")'`, which prints `hyalos` | Copied from bot1's `~/projects/archon-spike/.archon/mcp/hyalos.json`, as the Contracts require | n |
| Inputs read from the spike's file and Archon's CLI help | The `inputs:` declaration is from the workflows bundled in bot1's Archon binary, and the `--input` flag is from the CLI help. A bash node reads an input as `INPUTS_<NAME>`, found by a probe workflow on bot1. | The help shows how to supply an input, not how a workflow declares or reads one. `$INPUTS.<name>` is not substituted in a bash node. | n |
| The spike's config runs `/home/chad/.local/bin/hyalos` with `mcp --base main` | The committed config runs `hyalos` from `PATH` with `mcp` | A committed file names no user's home. `--base` matters only to `start_job`. | n |
| The proof needs no code change | Slice 5's runner kept the MCP server's pipe as its stdout, and the monitor's last print panicked once the server had exited (task 165, `os.monitor_failed`). #643 fixed it, and the proof ran on that fix. | Found only by the real monitor printing after a real server had gone. The developer approved the fix as its own PR. | n |
| S-07.1.e2: the operator never signs | The program had been signed since 2026-12-06, so in the run the customer never authorised, and the wait's limit was cut to 2 polls (`WAIT_POLLS=2`) | Leaving it unsigned would take an `os revoke`, another decision. Like the unsigned run, a run that never gets both can never report success. | n |
| Step 4 decodes `inputs_hex` with `jq` and `xxd -r -p` | `python3` decoded `inputs_hex` and parsed `hyalos.inputs/2` from its framing, then compared the records | Neither `jq` nor `xxd` is known to be on bot1. The comparison is exact: the same 20 records, in order, with nothing after them. | n |
| The developer launches the pass workflow while `wait` polls | It is launched from a second checkout | Archon refuses a second workflow in the same checkout | n |

## Decisions

- The wait script parses the status with `python3`, as the spike's node did, since `jq` is not known to be on bot1.

## Discoveries

- Archon does not substitute `$INPUTS.<name>` into a bash node: a declared input reaches it only as `INPUTS_<NAME>`. The pass workflow's first draft, written from the bundled workflows' prompts, would have passed an empty task id. The probe above found it before the proof, and the pass node reads `INPUTS_TASK` and `INPUTS_AUTHORISATION`.
- Archon refuses a second workflow in a checkout while one runs there ("This worktree is in use by `hyalos-os-task`"), even with `--no-worktree`. The pass workflow is launched from a second checkout (`git worktree add --detach`), and `docs/operations/archon.md` step 3 says so.
- The proof's four inputs give the task identity the joint run of 2026-12-06 authorised, so the customer's `notary authorize` needed `--again` for a new round. It was run before the task held any identifier, so the task kept the newest round. The program was the same, already signed, and `os sign` refused it with `os.already_signed`.
- An agent-started runner is a long-lived child of a short-lived MCP server. Anything it or its children print must not go to the server's pipe (#643). The tests now hold this for the runner itself, but only a real monitor printing after its server had exited showed it.
- A workflow is run from its committed checkout with `--workflow-source .`: `archon workflow run` otherwise reads definitions from the repository's base branch, `main`, which has no `.archon/` until this slice merges.
