# The hyalOS preview

The preview lets you try one hyalOS task end to end, on a host of your own:
- install a matched set of programs, or upgrade an existing v1 install to one;
- start the public advisory-triage task with Hyalos's own commands, `hyalos start-os` and `hyalos pass-authorisation`;
- understand a wait, and reconnect to the same task;
- have the customer verify the record under their own keys;
- go back to an earlier install;
- test a second task offline.

This page is the route through it. An MCP client such as Archon or Hermes Agent can start the same task. A client is its user's to install, run and keep working: its page here is an integration note, and the preview does not measure it ([the measures](#the-three-measures)). Each step links to the procedure that holds the commands. The [evidence](#the-evidence) section says what has been shown so far, and when.

> **What this is not.** The preview is not a release: no hyalOS program has one, so you build the set yourself from a commit. Nothing in it has had an independent security review ([#63](https://github.com/hyaloslabs/hyalos/issues/63), [#491](https://github.com/hyaloslabs/hyalos/issues/491)). Everything shown so far was shown by one maintainer and an agent on the project's test host. That is a **one-maintainer simulation** of the three roles, which shows the mechanism and not the independence between them.

## Where it runs

| | Supported | Checked |
| --- | --- | --- |
| Host | x86-64 Linux with KVM (`/dev/kvm`). Other platforms are [#618](https://github.com/hyaloslabs/hyalos/issues/618) | The project's test host, x86-64 Linux, rustc 1.99.1 |
| Customer services | Linux with systemd, as root, for the system units ([hyalos-customer-services.md](hyalos-customer-services.md)) | `systemd-analyze verify` in CI; the rendered units under a user manager on the test host, not under the system manager |
| The set | Built from one commit with `preview/build.py stage`, then checked with `build.py check` ([hyalos-tasks.md](hyalos-tasks.md#1-build-the-install)) | Staged on the test host at `a846d15` (December 21, 2026) and `34b495f` (December 21) |
| Archon | `hyalos-os-task` and `hyalos-os-pass` ([archon.md](archon.md)) | Archon v0.18.0, December 20, 2026, against engines built before the preview's slices: `42abe49` for task 165, `03f4ccf` for tasks 170 and 175 |
| Hermes Agent | 1.0.8, over MCP 2026-07-28 on loopback HTTP, with the profile in `preview/hermes/profile.yaml` only ([hermes.md](hermes.md)) | 1.0.3 against the engine at `03f4ccf` over stdio, not the loopback HTTP this page supports (December 20, 2026); 1.0.8 against the engine's MCP protocol layer only, with no credential (December 22 and 24) |
| Return to an earlier engine | v0.1.10 reads the current log. v0.1.9 cannot (schema 27), so it returns only to its own backup ([hyalos-preview-evidence.md](hyalos-preview-evidence.md#return-to-an-earlier-install)) | Both, on fixture logs, December 24, 2026 |

The Archon and Hermes rows record what was checked, for a user who brings one of them. Any other client version is unsupported until its check passes: [hermes.md](hermes.md#check-it-before-you-submit) for Hermes. A client that opens with `initialize` is refused, and there is no other path ([mcp.md](mcp.md#which-clients-can-connect), [ADR-0073](../adr/0073-clients-on-older-mcp-revisions-are-unsupported.md)).

The task's inputs are public: the four package lines in `hyalos-os/tasks/advisories/packages`. Its one effect is a Discord post, which must go to a destination kept for tests.

## Who does what

| Who | What is theirs |
| --- | --- |
| **The operator** | The v1 install, its keys, the set, the settings and credentials, the ledger. **Decisions:** `hyalos policy approve`, `hyalos os sign`, `hyalos agent issue` and `revoke`. Looks at the test destination |
| **The customer** | Their notary and canary, and their own verifier and keys. `notary authorize` of the exact task identity, and verifying the record |
| **The agent's user** | Starts the task once with `hyalos start-os` in their own terminal, relays the identity to the customer, and hands over the identifier the customer returns with `hyalos pass-authorisation`, never through a model. A client (Archon or Hermes) and its profile, if they bring one, are theirs |
| **An author** | A task of their own, tested offline with the SDK |

No client and no agent takes a decision. A client, where one is used, holds only the agent credential the operator issued: Hermes in its profile's `.env`, Archon in `$HYALOS_AGENT_CREDENTIAL`. No model sees that credential or the customer's identifier. The identifier goes in through `hyalos pass-authorisation`, run by the agent's user, or Archon's bash-only `hyalos-os-pass` node, which has no model. Each decision runs in its owner's own terminal ([hyalos-tasks.md](hyalos-tasks.md#who-does-what)).

## The route

1. **Build and check the set.** [hyalos-tasks.md, step 1](hyalos-tasks.md#1-build-the-install): `build.py stage` from a clean checkout, then `build.py check` on the copy you install, against the inventory you kept. The customer gets their verifier on their own, from a release or a build of their own ([verify-a-hyalos-record.md](verify-a-hyalos-record.md#1-get-the-verifier)). They never take it from the operator.
2. **Install, or upgrade.**
   - **On a clean host:** follow steps 2 to 6 of [hyalos-tasks.md](hyalos-tasks.md), then [Check that it is ready](hyalos-tasks.md#check-that-it-is-ready) with `readiness.py check`.
   - **On an existing v1 install:** follow [Upgrade an existing install](hyalos-tasks.md#upgrade-an-existing-install). Back the log up first, keep the prior install, and pass `readiness.py upgrade` before you switch.
3. **The customer's services.** [hyalos-customer-services.md](hyalos-customer-services.md): enrol once, check the canary by hand, then enable the notary and the canary's timer under systemd so they outlast a logout.
4. **Start the task.** Run `hyalos start-os advisories <input-line>...` with the four package lines ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts), [mcp.md](mcp.md#hyalos-tasks-the-agent-starts)). The agent's user runs it, in their own terminal. It replies with the v1 task id, the task identity and the program digest. The operator signs the program, the customer authorises the identity, and the agent's user hands the identifier over with `hyalos pass-authorisation <task> <identifier>`. A client of your own calls the same tools, `start_os_task` and `pass_authorisation`: [archon.md](archon.md) and [hermes.md](hermes.md) are notes for those two.
5. **Follow a wait and reconnect.**
   - **The wait:** `bash .archon/scripts/hyalos-wait.sh <task>` says who can act at each step and ends with exit 0, 3, 4 or 5 ([archon.md](archon.md#how-it-ends)). It needs no Archon. `hyalos status <task>` gives one reading.
   - **To reconnect:** run `hyalos status <task>` and `hyalos result <task>` with the same v1 task id, from any terminal. Never start the task again.
   - **Success:** a wait that ends is not a success. Only the outcome `succeeded` from `hyalos result` (the `job_result` tool) is.
6. **The customer verifies the record.** [verify-a-hyalos-record.md](verify-a-hyalos-record.md): the record's hash, the guest, the inputs and `hyalos-verify` under the customer's own keys. Exit 0 passes, 1 refuses and 2 is inconclusive. Check once that an altered copy is refused ([hyalos-preview-evidence.md](hyalos-preview-evidence.md#check-that-an-altered-copy-is-refused)).
7. **The controlled series, and the way back.** [hyalos-preview-evidence.md](hyalos-preview-evidence.md):
   - compare each attempt's evidence with `preview/trials.py`;
   - score ten in a row;
   - publish the rows;
   - return to an earlier install on copies, without losing history, keys or the ledger.
8. **A second task, offline.** [hyalos-os/tasks/count/README.md](../../hyalos-os/tasks/count/README.md): generate and check its SDK, then run it on fixtures that stay inside the contract's limits and on ones that cross them. It needs no Rust, no network and no live effect.

## The three measures

| | Target | Clock |
| --- | --- | --- |
| **M1** | Under 600 seconds, on a prepared host | From running `hyalos start-os` to its reply holding the v1 task id, the task identity and the program digest. Cold setup, from a clean host to `readiness.py check`'s `ready`, is timed apart. So is the time from the start to the result |
| **M2** | Ten consecutive qualifying attempts on one installed candidate, in one environment, all started with `hyalos start-os` | `trials.py score` on a series whose every attempt was recorded with `compare --client cli`. `score` counts a streak under any one label, so keep a client's runs in a series file of their own. A failed attempt stays in the series and starts the count again ([Score and publish](hyalos-preview-evidence.md#score-and-publish)) |
| **M3** | A reader follows this page with Hyalos's own commands: a start, a reconnect, the customer's verification, the way back and the second task, with no private script | A dated replay of every step. One step that cannot be reproduced withholds M3 |

**The measures leave the clients out.** Until December 24, 2026 the pack's [PRD](../plans/hyalos-preview/prd.md) measured M1 for each client and M3 through both client paths. On that date the owner restated them around Hyalos's own commands: Archon and Hermes are their users' responsibility, and a time taken through a client measures that client as much as Hyalos. Runs made from a client stay in the evidence, labelled with the client, and count for none of the three.

## The evidence

Every claim below names its date, where it ran, the version and who played which role. Receipts, posts, paths and handoff identifiers are never published. Each slice's progress file in [`docs/plans/hyalos-preview/progress/`](../plans/hyalos-preview/progress/) holds the full record.

### The measures, as of December 24, 2026

- **M1: not shown.** No `hyalos start-os` has been timed on a preview candidate. The earlier submissions in the table below all came from clients, against engines built before the preview's slices (`42abe49` for task 165, `03f4ccf` for the rest), so none counts. One, from Hermes 1.0.3, reached the three identifiers in 10 seconds.
  - **Cold setup:** not timed. Only the scripted part, from a copied set to the readiness report, was timed: 4 seconds on the test host. That leaves out the owners' steps.
- **M2: not shown. No series has been counted: 0 of 10.** The two earlier successes, jobs 171 and 181, would not count. Their posts were never matched at the destination, and they ran before the candidate.
- **M3: withheld.**
  - **The dry run below:** reproduced every step that needs no owner.
  - **The steps that need the owners:** not replayed on a real install, so they are not reproducible from this evidence. These are a start with `hyalos start-os`, a signature and an authorisation; the customer's system units across a reboot; and a return on a real install with a coding job.

### Submissions

Every hyalOS submission on record, by phase. Times are in seconds. "n/m" is not measured.

| Date | Client | v1 task | Job | To identifiers | To result | Outcome | Post at destination | Customer audit | Counts for M2 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-12-20 | Archon v0.18.0 | 165 | 166 | n/m | n/m | failed, `os.monitor_failed` (fixed by #643) | not checked | 0 | no: failed job |
| 2026-12-20 | Archon v0.18.0 | 170 | 171 | n/m | n/m; the wait saw `working` at 19:58:55 and `completed` at 20:04:26 UTC | succeeded, `os.ok`; 17 inferences by `claude-haiku-5-5`, cost not recorded (#411) | not checked | 0; an altered copy refused (1) | no: no post matched, before the candidate |
| 2026-12-20 | Archon v0.18.0 | 175 | none | n/m | none | the wait gave up after 2 polls (exit 5); the customer authorised nothing, on purpose | none | none | no: no job |
| 2026-12-20 | Hermes 1.0.3, over stdio | 180 | 181 | 10 | 392 | succeeded, `os.ok` | not checked | 0; an altered copy refused | no: no post matched, before the candidate |

All four were one-maintainer simulations: the same person played the operator, the customer and the agent's user, on the test host. They ran on an install made with private build and install scripts, before this page's procedures existed. None reached 600 seconds where it was measured. Sources:
- tasks 165, 170 and 175: [hyalos-kernel-agent Slice 6](../plans/hyalos-kernel-agent/progress/slice-06.md);
- task 180: [#656](https://github.com/hyaloslabs/hyalos/pull/656);
- the audits of 166, 171 and 181, rerun on December 24: [Slice 7](../plans/hyalos-preview/progress/slice-07.md).

### What each part showed

| Part | Date | Shown | Not shown |
| --- | --- | --- | --- |
| Waits and reconnect ([Slice 1](../plans/hyalos-preview/progress/slice-01.md)) | 2026-12-21 | `test-wait.sh` in CI: who can act, a reconnect by id, exits 3, 4 and 5, a failed job shown as failed | What Archon shows from a real run's wait |
| The set ([Slice 2](../plans/hyalos-preview/progress/slice-02.md)) | 2026-12-21 | A real stage on the test host: 16 files, a copy checked, a missing helper, a swapped kernel and a loose mode refused | A second machine's build of the same commit (the bytes need not match; the customer compares with their own build) |
| Install and upgrade ([Slice 3](../plans/hyalos-preview/progress/slice-03.md)) | 2026-12-21 | `readiness.py` in CI, and 13 of its 16 checks on the test host with fixture credentials; an upgrade on a fixture copy of a real log | A clean host with real credentials and `policy approve`; a coding job before and after a switch. Waived by the owners |
| Customer services ([Slice 4](../plans/hyalos-preview/progress/slice-04.md)) | 2026-12-21 | `notary --existing` and the units in CI; a restart keeping the keys and budget, under a user manager on the test host | The system units across a logout and a reboot. Waived by the owners |
| Clients ([Slice 5](../plans/hyalos-preview/progress/slice-05.md)) | 2026-12-22, 2026-12-24 | Hermes 1.0.8 opens with `server/discover` and is refused under `legacy`; the profile offers the model three tools; a dummy credential reaches no file but `.env` | Either client against the engine's own tools with a credential, and a paid run from each. Waived by the owners |
| Second task ([Slice 6](../plans/hyalos-preview/progress/slice-06.md)) | 2026-12-21 | `test_count.py` in CI, every limit crossed alone | Nothing beyond its stated limits: it proves nothing about a live run |
| Series and way back ([Slice 7](../plans/hyalos-preview/progress/slice-07.md)) | 2026-12-24 | `compare` on the real runs above; run 171's inputs at the contract's exact limits; the altered copy refused; returns to v0.1.10 and v0.1.9 on fixture logs | A counted series of ten; a return on a real install with its own key, ledger and a coding job. Waived by the owners |

### The dry run, December 24, 2026

A dry run of this page at `ad7e38a`, run by the maintainer's agent on a development machine (Linux, Python 3.12.3), not on a KVM host. Every link on this page was followed and its target exists. Every step an owner need not take was run, with these results:

| Step | Command | Result |
| --- | --- | --- |
| 1 | `python3 -I preview/test_build.py` | `test-build: every case passed` |
| 2 | `python3 -I preview/test_readiness.py` | `test-readiness: every case passed (529 runs)` |
| 3 | `python3 -I hyalos-os/notary/systemd/test_units.py` | `systemd-analyze verify ran`, `every case passed` |
| 4 | `python3 -I preview/test_hermes.py` | `test-hermes: every case passed` |
| 5 | `WAIT_INTERVAL=0 WAIT_POLLS=2 bash .archon/scripts/test-wait.sh` | `test-wait: every case passed` |
| 7 | `python3 -I preview/test_trials.py` | `test-trials: every case passed` |
| 7 | `python3 -I preview/trials.py score` on an empty series | `stop: the series is empty`, exit 2: there are no rows to score |
| 8 | `generate.py --check` on `tasks/count` | exit 0 |
| 8 | `test_count.py` on each fixture | `packages` 8, `nine-records` 9, `at-the-limits` 8; `ten-records`, `eleven-records`, `long-record` and `many-bytes` refused, each naming its limit, exit 1 |

Steps 2 to 7 on a real install were not run: they need the owners. Every one is listed in its slice's progress file under **Decisions**.

### Adding to it

Run a series as [hyalos-preview-evidence.md](hyalos-preview-evidence.md) says. Then add `trials.py publish`'s rows, the candidate's commit and inventory SHA-256, the environment, the path (`cli`), the date and who played each role. Rewrite the measures above only from those rows. If one person played two roles, say so. A miss at or above 600 seconds, a failed attempt and a field that could not be recorded each stay in the table, with its reason.
