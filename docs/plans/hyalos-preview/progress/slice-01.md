# Slice 1 — Explain Archon waits and reconnect by id

| | |
|---|---|
| **Status** | done |
| **Issue** | #647 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-21 |

## Preflight

Checked on `issue/647`, forked from `main` at `d809fcf`.

| Citation | Holds |
|---|---|
| `.archon/scripts/hyalos-wait.sh:22-44`: polls status only, exits 0, 3, 4, 5 | yes |
| `.archon/workflows/hyalos-os-task.yaml:10-50`: start, wait, report; report reads `job_result` and claims success only on `succeeded` | yes |
| `docs/operations/archon.md:45-76`: second checkout for the handoff, wait exits | yes |
| `core/hyalos/src/os_agent.rs:410-441`: `waiting`, the fixed waiting messages | yes (410–442) |
| `core/hyalos/tests/os_agent.rs:882-899`: a status read resumes a stopped runner | yes |
| `core/hyalos/src/mcp_cmd.rs:1101-1149`: `os_task_view`, record fields on linked success | yes |
| `core/hyalos/src/mcp/mod.rs:605-626`: `taskId`, `status`, `statusMessage` in a task's fields | yes |
| ADR-0158's waiting messages match `os_agent::waiting` | yes |

No contract has drifted.

## Acceptance

| ID | How it was shown |
|---|---|
| S-01.1 | `.archon/scripts/test-wait.sh` cases `s01_1_*` |
| S-01.1.e1 | `s01_1_e1`: both parties, then the customer and the agent's user once the signature arrives, while the status stays `working`; one timestamped line per change; `s01_1_e1_dup`: no duplicates |
| S-01.1.e2 | `s01_1_e2`: no `statusMessage` shows `task 7: working` alone |
| S-01.1.e3 | `s01_1_e3`: ledger, leftover job (retries by itself) and `running job 42` told apart |
| S-01.1 (unsafe text) | `s01_1_unknown`: unknown text and a known form with a bad digest give the fixed line, echoing neither; `s01_1_malformed`: not JSON, not an object, a non-string or unknown status, a non-string message and another task's `taskId` exit 4 with empty stdout; `s01_1_legacy`: no `taskId` is accepted |
| S-01.2 | `.archon/scripts/test-wait.sh` cases `s01_2_*`, and the new Reconnect section of `docs/operations/archon.md` |
| S-01.2.e1 | `s01_2_e1_resume`: automatic resumption; `s01_2_e1_operator`: the operator's `hyalos run --resume 7`; both make only `status 7 --json` calls; `s01_2_e1_other`: a recovery step naming another task exits 4 without echo |
| S-01.2.e2 | `s01_2_e2_cancelled` exit 3 (operator's reason not echoed); `s01_2_e2_unreadable` exit 4 and `s01_2_e2_exhausted` exit 5, each with empty stdout and the reconnect command; exactly `WAIT_POLLS` calls; no call but status; `s01_2_e2_bad_id`: a non-numeric id exits 4 and calls nothing |
| S-01.2.e3 | `s01_2_e3`: `ended failed (os.refused)` completes with exit 0 and shows the failure; `s01_2_e3_report`: the report node calls `job_result` and claims success only on `succeeded` |

Verify, run locally from the worktree:

```
$ bash -n .archon/scripts/hyalos-wait.sh            # exit 0
$ WAIT_INTERVAL=0 WAIT_POLLS=2 bash .archon/scripts/test-wait.sh
test-wait: every case passed
$ WAIT_INTERVAL=0 WAIT_POLLS=5 bash .archon/scripts/test-wait.sh
test-wait: every case passed
```

Against `main`'s `hyalos-wait.sh` the same test fails 22 assertions, so it tells the two apart. `cargo test --locked -p hyalos --test os_agent` is left to CI's test job: this project runs no cargo build or test on the maintainer's machine. CI's lint job now runs the two script checks on every pull request.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Use a stub result to test the report node's interpretation offline | The test checks the report prompt's text instead | The report node is a model node; offline, only its prompt can be checked. Slice 5 records the real client's behaviour | n |
| `cargo test --locked -p hyalos --test os_agent` in Verify | Run by CI, not locally | Project rule: no local cargo | n |

## Decisions

- A task id that is not a number exits 4 before any call, without echoing it. Before, it went to `hyalos status`, which failed and gave 4 as well.
- An operator's cancel reason is shown as `cancelled by the operator`, never echoed: it is free text.
- The fix-issue hold message (`held for the operator's decision (hyalos approve N)`) is one of the known forms, so the same script reads both kinds of task.
- Every line names who acts: the operator, the customer with the agent's user, or nobody (it carries on by itself).

## Discoveries

- An MCP task's status can be `failed` (`TaskState::Failed`), which the script, like the one before it, does not treat as terminal: it would poll until exhausted (exit 5). Agent-started hyalOS tasks never answer `failed` (`os_task_view` ends them `completed` or `cancelled`), so nothing changed here, to keep the exit codes as they were. Worth deciding if the wait is ever used for another kind of task.
- Slice 5 should record what Archon shows from the node's stderr in a real run.
