# An agent starts a hyalOS task

| | |
|---|---|
| **Status** | done |
| **Type** | Feature |
| **Size** | M — 6 slices |
| **Modifiers** | security, integration, public-api |
| **Issues** | #626–#631 (Slices 1–6) · epic #632 |
| **Owner** | retroboot |
| **Opened** | 2026-12-06 |

## Brief

**The problem.** Hyalos's vision is "one tool an agent can use without getting you into trouble":
any agent, whether Claude Code, Hermes or an Archon workflow, hands work to Hyalos (`docs/prd/hyalos.md`).
For v1's fix-issue workflow that is true today. A driving agent calls the MCP server's `start_job`,
or the matching thin CLI command, and Hyalos runs the job contained and holds for the operator.

hyalOS tasks have no such door:
- `hyalos os fetch`, `os run` and `os show` are operator commands only;
- no MCP tool names them;
- `hyalos status` and `result` do not show a hyalOS task (`docs/operations/hyalos-tasks.md` step 7.5).

An agent that wants a hyalOS task's attested record, such as the advisories task over a package list,
cannot ask for one.

**The outcome wanted.** A driving agent, holding only an agent credential the operator issued:
- asks Hyalos to run a hyalOS task the operator has set up;
- follows it while it waits on the people whose steps it needs;
- gets back the outcome and where the record is, ready for the customer to verify.

The agent never decides anything. Signing a program stays the operator's decision, and authorising
a task stays the customer's, at their notary. The agent can only start what those two people allow.

**The scope.**
- The MCP tool or tools, and their thin-CLI commands (ADR-0075), for starting, following and reading
  a hyalOS task.
- How the customer's per-run authorisation reaches a run an agent started.
- An Archon workflow that drives one end to end on bot1, as the proof.

**Not in scope:**
- new hyalOS task kinds;
- changes to the notary's protocol beyond what the authorisation handoff needs;
- the packaged notary (#618).

**Constraints:**
- No MCP tool decides (CLAUDE.md, ADR-0074).
- Every line added to `core/` is paid for by removing as many from `core/` (ADR-0154).
- A credential is handed by descriptor and never read (ADR-0151).
- A run whose task is not the authorised one is refused before it is served (ADR-0152).

### What the Archon spike showed (bot1, 2026-12-06)

An Archon workflow (Archon is a YAML workflow engine for coding agents) drove a v1 fix-issue job
through Hyalos's MCP server. The workflow had three nodes:
- **`start`:** a Claude node whose only tools were `hyalos mcp`'s;
- **`wait`:** a shell step polling `hyalos status`;
- **`report`:** a Claude node reading `job_result`.

The workflow and its MCP config are in `~/projects/archon-spike` on bot1. Everything in this section was
observed there and is not recorded in the repository; the proof slice re-runs it and commits the example.

**Results:**
- **Run 1, `ef0df269`.** Task 131 opened siteseer PR #40. It ran after the operator released the
  issue, so the hold worked with an agent driving. The `wait` node failed on a quoting bug,
  finding 2 below.
- **Run 2, `781ed43a`.** Task 145 opened siteseer PR #41 in about 50 seconds. `wait` saw `working`,
  then `completed`, and `report` read `succeeded` / `pr_opened`, with the model's output marked
  untrusted.

| # | Finding | What it means for this pack |
|---|---|---|
| 1 | An Archon node runs in a fresh git worktree of the workflow's repository, so its `mcp:` config file must be committed. | An MCP config for Hyalos names the credential only as `$HYALOS_AGENT_CREDENTIAL`, filled from Archon's environment, so it is safe to commit. The pack's example config must keep that form. |
| 2 | Archon shell-quotes a value it substitutes into a bash node. `task="$start.output.task"` became `'131'`. | Any example workflow assigns substituted values unquoted, and fails when a status cannot be read. |
| 3 | The agent cannot approve anything. A held run waits for the operator, and the agent sees the wait in `job_status`. | The same shape works for a hyalOS task waiting on a signature or an authorisation. |
| 4 | A Claude node given `allowed_tools: []` and only Hyalos's server used only Hyalos's tools and stayed on its task. | MCP-only nodes are a sound way to drive Hyalos. |
| 5 | Polling every 30 seconds saw no hold in run 2. A short hold can end between two polls. | A workflow must not rely on seeing every state. The terminal status and the result are what count. |
| 6 | Archon sends telemetry unless `DO_NOT_TRACK=1` or `ARCHON_TELEMETRY_DISABLED=1` is set. | The operations page for driving Hyalos from Archon says to set it. |

### Settled after the context gate (2026-12-06)

- **"Waits" means a new wait (DS1).** Today `os run` never waits: an unsigned program ends the job
  `Held` and the operator cancels and runs again, and a run without an accepted authorisation fails
  `os.monitor_failed`. For an agent-started task, the task stays open and visible to the agent until
  the operator has signed its program and the customer's authorisation has reached it. Only then does
  its run start. The agent never ends up with a held job that only the operator's `cancel` can clear.
  This adds `core/` lines, paid for by removal (ADR-0154).
- **Naming the task (DS2).** The agent names a task the operator set up, by name, and gives that
  task's inputs (for the advisories task, the package list). Hyalos fetches. The task identity
  covers the guest and the input records fetched for that list, not the list itself, so what the
  customer learns before authorising is settled with DN3 at the acceptance checkpoint.
- **The spike (DS3).** Findings 1 to 6 are accepted as observed. The proof slice re-runs an Archon
  workflow on bot1 and commits the example workflow and its operations page to the repository.
- **A held hyalOS run in `list_approvals` (DS4).** What the agent is shown is pinned by a test in the
  slice that follows tasks.

### Answered at the acceptance checkpoint (2026-12-06)

- **DN2, the authorisation handoff (developer).** The agent passes the customer's identifier to
  Hyalos for its task, through a tool and its thin-CLI command. The run starts once the program is
  also signed. The notary still refuses any run whose task is not the authorised one (ADR-0152).
- **DN3, what the customer sees (developer).** The start reply gives the task identity, and the
  agent's user relays it, as the operator does today. The customer's own verifier shows the exact
  input records afterwards. (The verifier part is met as plan Slice 6, S-05.1 (verifier side) says: the customer reads the exact input records from the record their own verifier accepted.)
- **GT2** A second start of a task identity is refused while one waits or runs.
- **GT4** Core tests use the `os_fixture` stand-ins and check the identifier reaches the monitor
  unchanged. The notary's task binding is its own tested behaviour (ADR-0152). The verifier's
  operator key comes from the customer, out of band (`docs/operations/hyalos-tasks.md` step 5).
- **GT5** Any agent credential may read or stop a task, as for fix-issue today.
- **GT6** An unreachable notary, a stale canary or used-up attempts end the run
  `failed os.monitor_failed`, as today. The 30-minute deadline counts from the run's start; the
  wait before it has no limit.
- **GT7** The connector's existing input limits apply. The data is as of the fetch, and nothing is
  fetched again.
- **GT8** Stand-ins stay under `tests/`. No new environment variable reaches a release build.
- **GT9** The developer plays operator and customer on bot1, and issues and later revokes the
  proof's agent credential.
- **GT10** The operator sets up a task with a file under `<config>/hyalos-os`, checked like
  `bindings`. It is not signed: nothing runs before `os sign` and the customer's authorisation.
- **DN4, DN6, DN7, DN8** The wait has no time limit (DN4). The agent may stop its own task (DN6).
  A busy ledger is waited for, never refused (DN7). `status` and `result` show agent-started hyalOS
  tasks only; an operator-started one stays `os show`'s (DN8).
- **GT11** A program revoked during the wait puts the task back to waiting on a signature. A
  revoked agent credential does not stop the task, since the runner never holds it. The Archon page
  names the model provider as an outside party.

## Route

- **Feature:** a new capability, a driving agent starting and reading hyalOS tasks, with stories for the agent, the operator and the customer.
- **M:** six slices, as `plan.md` draws them: pay for the lines first, the hyalOS start helper, start a task and let it wait, follow it and hand it the identifier, run it and read the result, and the operations pages with the Archon proof.
- **security, integration, public-api:** a new principal reaches hyalOS and the authorisation crosses to it (security); MCP clients such as Archon and the notary are outside parties (integration); the new tools are a contract agents call (public-api).

## Read order

1. This file, including **How to execute this pack** below
2. [`prd.md`](prd.md): problem, goals, non-goals, stories and acceptance criteria
3. [`context.md`](context.md): what exists today, with file citations, conventions and glossary
4. [`decisions/`](decisions/): the decisions and the options rejected
5. [`design.md`](design.md): architecture, contracts and modifier sections
6. [`plan.md`](plan.md): the slices, their order and acceptance criteria per slice
7. `progress/`: one file per slice once execution starts
8. [`cold-read.md`](cold-read.md): results of the cold-read review of this pack

## How to execute this pack

These rules are the same in every pack. They live here so an executor needs nothing but this
folder and the repository.

1. **Work one slice at a time.** A slice is one issue and one PR. Its issue body carries a line
   `Plan: docs/plans/hyalos-kernel-agent · Slice: N`.
2. **Preflight before editing.** Confirm that every path and symbol `context.md` cites, and that
   your slice touches, still exists as described. Record anything that differs in your slice's
   progress file as a deviation. If the difference touches your slice's **Contracts**, stop.
3. **Mandatory beats guide.** In `plan.md`, every slice's **Outcome**, **Acceptance**,
   **Contracts**, **Stop conditions** and **Verify** are mandatory. **Pattern to follow**,
   **Suggested path** and **Files** are guidance. You may leave the suggested path if every
   mandatory item still holds. Record why in your progress file.
4. **Trace acceptance.** Every acceptance criterion ID in your slice (for example `S-04.2`), and
   every example row under it in the PRD's **Rules and examples** (for example `S-04.3.e1`), must be
   shown to hold. Use a test that names the ID or, where the repo has no test runner, a verification
   step recorded against the ID in your progress file. Follow the levels in the design's **Test
   strategy**.
5. **Stop conditions are hard stops.** When one triggers, stop, leave the branch intact, write the
   blocking question into your progress file with status `blocked`, and report. Do not work around it.
6. **Do not silently edit the plan.** If the PRD, an ADR, `design.md` or another slice turns out to
   be wrong, record it as a deviation. If it changes a contract, that is a stop.
7. **Write your progress file** at `progress/slice-NN.md` (`NN` is the slice number, zero-padded)
   and commit it in the same PR as the slice. Give it these sections, in order:
   - **Header:** Status (`in-progress`, `blocked` or `done`), Issue, PR, Executor model if known,
     Date.
   - **Preflight:** each citation checked, and whether it holds.
   - **Acceptance:** each criterion ID and example ID, and how it was shown.
   - **Deviations:** a table of plan said / reality / why / contract affected (y/n).
   - **Decisions:** choices the plan left open.
   - **Discoveries:** what the next slice or the retro should know.
   - **Blocked on:** only when blocked; the question and the stop condition that triggered.

   If this README's Status is `published`, change it to `executing` in the same commit.
8. **Close the pack when you finish the last slice.** If every other slice's progress file says
   `done`, add a **Retro** section to this README in the same PR and set **Status** to `done`.

## Open questions

None.

## Retro

Written by Slice 6 on 2026-12-20. The cold read passed after 10 rounds, the last on 2026-12-06. This table compares what it predicted with what the six progress files recorded.

| Cold read predicted | What diverged | Slice | Lesson for the next pack |
|---|---|---|---|
| The line budget is tight: the schema move saves about 120 lines, not 170, so Slice 5 might not fit (PF13) | It held, narrowly. Slice 1's sweep found 187 lines against about 148, Slice 3 spent 303 against 165, and Slice 5 spent 190 against 140. The core ended at 29,459, then 29,461 with #643, against the 29,521 cap. | 1, 3, 5 | Estimates of new core code ran 1.4 to 1.8 times low. Budget a pack's slices at about 1.5 times the estimate, or pay for them first. |
| The fixture's "no removed line" check fails on a correct append (PV17) | Every slice that appended to a list changed its last line, as predicted, and the `jq` data compares held | 3, 4 | Compare data, not diff lines. |
| Admission needs `may_touch`, so the order is restart, prepare, admit (bQ2) | It held. Slice 5 also had to catch up with the log after `prepare`, and fail closed when the catch-up after `after_start` fails: two steps the plan did not name. | 5 | Name every read of shared state between two checks. |
| Slice 6's Archon input form is read on bot1 (bS6-1, re-classed non-blocking) | The read was needed and was not enough. The help gives only `--input`, the bundled workflows give `inputs:`, and a probe showed that a bash node gets `INPUTS_<NAME>`, not `$INPUTS.<name>`. The first draft would have passed an empty task id. | 6 | Probe a third-party tool's substitution with a throwaway workflow before writing to it. Reading its help is not enough. |
| bot1 is prepared before Slice 6 (R11) | It was not: `hyalos` was 0.1.10, `hyalos-task-start` and the setup file were missing, the notary was down, and the model credential answered 401. The developer had the executor prepare it, and replaced the credential themselves. | 6 | A pack that ends on a live host lists the host's preparation as a slice step with its own checks, or a script. |
| No cold-read question touched how the runner's output outlives the MCP server | The first proof run's job ended `os.monitor_failed`: the runner kept the server's pipe as its stdout, and the real monitor's last print panicked once the server had exited. #643 fixed it, the only code change after Slice 5. Slice 5's stub monitor printed nothing, and its tests' server stayed up. | 5, 6 | Stubs should do what the real process does at its boundaries: print, exit and outlive its parent. A process that outlives its parent must not keep its parent's pipes. |
| Not predicted | Archon runs one workflow per checkout, the proof's inputs had been authorised on 2026-12-06 (so `--again` was needed), and the program was already signed. All three are recorded in `docs/operations/archon.md` or Slice 6's progress file. | 6 | A live proof on a host with history meets that history. Check the notary's rounds and the program's signature first. |
