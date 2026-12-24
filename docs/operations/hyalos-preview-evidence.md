# The preview's evidence: a controlled series and a way back

This page is for the operator and the customer of a hyalOS preview install ([hyalos-tasks.md](hyalos-tasks.md)). It covers two things.

- **A controlled series** of the advisories task ([hyalos-tasks.md](hyalos-tasks.md#tasks-the-agent-starts)), started from one client, on one installed candidate in one environment. Ten consecutive attempts must each succeed, each make its one test post, and each pass the customer's audit. Failed attempts stay in the series.
- **A return to an earlier install** after the series, without losing history, keys or the ledger.

`preview/trials.py` does the comparisons and the scoring. It decides nothing and starts nothing: every run, signature, authorisation, post and audit is its owner's. Nothing here retries a submission, a handoff, an authorisation or a delivery.

## Who does what

- **You, the operator:** freeze the candidate, the environment and the client path; run the checks before each attempt. **Decision:** sign the program. Look at the test destination before the launch and after the result. Give the customer the evidence, and run `trials.py`.
- **The agent's user:** starts the task from the client, once per attempt, and passes the customer's identifier in their own terminal ([archon.md](archon.md), [hermes.md](hermes.md)).
- **The customer:** authorises the exact task identity with a fresh canary. Verifies each record with their own verifier and keys ([verify-a-hyalos-record.md](verify-a-hyalos-record.md)), and runs the altered-copy check once.

## Freeze the series

Start a new numbered series after the client was demonstrated: attempt 1 is the first run you count. Write down, before attempt 1:

- **the candidate:** the set's commit and inventory SHA-256, as `build.py check` takes them ([hyalos-tasks.md](hyalos-tasks.md));
- **the environment:** the host, its kernel and the date;
- **the client path:** for example `archon 0.6.2, hyalos-os-task` or `hermes 1.0.8, MCP over loopback`.

Pass them to every attempt as `--candidate`, `--environment` and `--client`. The score counts a streak only on one candidate, one environment and one client path. A change starts the count again; it does not continue it.

Keep the series file private: it holds receipts and paths. `trials.py` writes it with mode 0600.

## Before each attempt

1. Run `readiness.py check` with the head of your last recorded change ([hyalos-tasks.md](hyalos-tasks.md#check-that-it-is-ready)). It covers the set, the settings, the model credential's pin, the webhook, the ledger and the canary's state. Ask the customer whether `canary status` reads `fresh`: a pass older than 24 hours is stale.
2. Check that the public log answers (`rekor.sigstore.dev`) and that OSV and the model provider answer. An outage is an attempt that fails, not a reason to skip a number.
3. Look at the test destination and note its newest post. That is your checkpoint before the launch.

## Run one attempt

1. Note the time with `date -u +%FT%TZ`. That is `--launched`.
2. Start the task from the client, once, with the four package lines ([archon.md](archon.md#run-it), [hermes.md](hermes.md#run-it)). Note the time the reply holds all three identifiers: `--identified`. Note the identity and program from the reply.
3. Sign the program, if needed. The customer authorises the exact identity, and the agent's user passes the identifier.
4. Follow the task to its result. Note the time of the result: `--finished`.
5. Save what the engine says, in your own terminal:

   ```
   hyalos result "$TASK" --json > result.json
   hyalos os show "$TASK" > show.txt
   ```

   The result's `record` names the run's directory, `RUN`: it holds `record`, `record.salt`, `record.attest/`, `guest` and `inputs`.
6. Look at the test destination again. Write every post that arrived after your checkpoint into `posts.json`, as `[{"id": "<message id>", "content": "<the message as posted>"}]`, and `[]` if there was none. Keep this file private.
7. Give the customer the record with its two sidecars, the guest, the `inputs` file and the ledger's links. The customer runs their verifier ([verify-a-hyalos-record.md](verify-a-hyalos-record.md#5-run-it)) and tells you its exit.

If the client's start reply was lost, look with `hyalos tasks` before asking again ([hermes.md](hermes.md#run-it)), and count what happened under the same attempt number.

## Compare and record

```
python3 -I preview/trials.py compare --series series.jsonl --attempt <n> \
  --candidate <commit>:<inventory sha256> --environment <label> --client <label> \
  --set <set> --guest <trusted guest> --authorised <identity> --program <program> \
  --result result.json --show show.txt --run "$RUN" --posts posts.json --audit-exit <exit> \
  --launched <time> --identified <time> --finished <time>
```

`--guest` is the trusted copy, for example the set's `guest/micropython.wasm`, not the run's. `--authorised` is the identity the customer authorised, and `--program` the one you signed.

It checks, and records:
- the job: one, and `Succeeded`, in `os show`;
- the identity and the program: the same in the result, the record and `os show` as the ones authorised and signed;
- the record: its SHA-256 equal to the result's and the one `os show` gives, and the result naming this run's record;
- the guest: the run's bytes equal to the trusted guest's, and the record naming its hash;
- the inputs: every input the record holds equal, in order, to the run's `inputs` file, which must be the whole `hyalos.inputs/2` framing with no trailing bytes;
- the first three inputs, byte for byte the set's contract, SDK and script;
- the post: exactly one, whose id is the record's receipt and whose content is the message Discord's formatter makes of the record's body (`hyalos-os/connect/src/discord.rs`);
- the customer's audit: exit 0.

It prints the attempt's public row and appends it to the series. A failed attempt is recorded like any other.

| Exit | Means |
|---|---|
| 0 | The attempt counts |
| 1 | It does not: the row's last column names each reason, such as `job.not_succeeded` or `audit.inconclusive` |
| 2 | Stop. The delivery was missing, doubled, to another id, altered, or came from a run that should have posted nothing. Or the attempt number is out of order, or some evidence could not be read |

**After a stop on delivery.** Do not resend anything, and start no other attempt. Look at the destination and work out what was posted and by which run. Then record that you have:

```
python3 -I preview/trials.py reconcile --series series.jsonl --attempt <n>
```

The attempt still does not count, and the next one is `<n+1>`.

## Score and publish

```
python3 -I preview/trials.py score --series series.jsonl
python3 -I preview/trials.py publish --series series.jsonl
```

`score` prints the streak now and at most, M1 for each client, and whether M2 is met. Exit 0 only when ten consecutive attempts count.

- A failed job breaks the streak even when its record passes the audit.
- So does a refused (1) or inconclusive (2) audit, a gap in the attempt numbers, or a v1 task, job, receipt or record that appears twice anywhere in the series.
- The same hyalOS task identity may recur: it is the same task with the same inputs.
- **M1** passes only if every measured launch reached all three identifiers in under 600 seconds. An unmeasured launch rules out a blanket pass.

`publish` prints every attempt as a Markdown row, failures included. A row holds the attempt, the date, the client, the v1 task and job, whether it counts, the receipt's verdict, the audit's exit, the two times and the reasons. It holds no receipt id, no post, no path and no identifier. That is what to publish.

## Check that an altered copy is refused

Once in the series, separately from the ten audits, the customer runs:

```
python3 -I preview/trials.py altered --run "$RUN" --verifier <absolute path to hyalos-verify> \
  --links <links> --operator-public operator.pub --notary-public notary.pub --guest <trusted guest>
```

It copies the record and its sidecars and changes one hex digit of the copy's first input. Then it runs the verifier on the copy with `PATH=/usr/bin:/bin` as its whole environment. It exits 0 only if the verifier refused the copy (1) and the original's SHA-256 is unchanged. An inconclusive 2 is neither.

## Return to an earlier install

Rehearse this on copies before you need it, after the series and before any switch. Nothing here truncates the live log, starts a second chain or switches anything by itself.

What can go back depends on the event versions the earlier engine reads. The current engine writes version 27, which v0.1.10 is the first release to read.

- **An earlier engine that reads version 27** (v0.1.10 or later) can carry on the current log.
- **An earlier engine that does not** (v0.1.9 and before) cannot read the log at all once the current engine has written to it. Its own backup from before the change is all it can use.

`hyalos log verify` does not tell the two apart: it checks the chain and the decisions, and passes on a log the engine cannot open. Check with a command that opens the engine, such as `hyalos tasks`.

1. **Freeze.** Make sure no job runs and no client is connected ([hyalos-tasks.md](hyalos-tasks.md#which-engine-a-client-starts)). Record the head: `hyalos log verify` prints `head <seq>:<hash>`. Write it down somewhere other than this machine.
2. **Archive the later history, with its reader.**
   - Back it up with the current engine: `hyalos log backup <archive> --expect-head <head>`.
   - Keep the current engine's binary beside the archive. It is the one that reads every event in it.
   - Record both files' SHA-256.
3. **Try the earlier engine on a copy**, in a private directory of your own:
   - restore the archive with `hyalos log restore` as in [keys-and-recovery.md](keys-and-recovery.md#move-to-another-machine);
   - put a copy of `engine.key` beside it (mode 0600, in a directory of mode 0700) and run `hyalos init`, which checks the key against the log;
   - then, with the earlier engine, run `hyalos log verify --expect-head <head>` and `hyalos tasks`.
   - If `hyalos tasks` lists every task, the earlier engine can carry on this log. If it refuses `this build reads up to version 25`, it cannot.
4. **If it cannot**, nothing is restored over the live log. The earlier install's own backup from before the change (item 3 of [the upgrade](hyalos-tasks.md#upgrade-an-existing-install)) is what it can read. Check that backup in isolation, the same way, with the earlier engine and its own head. Record the gap: the events after that head are in the archive only, readable only by the retained current binary. Going back then means leaving those events behind. Stay on the current install unless you accept that, and say so in your evidence.
5. **Before any switch**, repeat the checks of [an upgrade](hyalos-tasks.md#upgrade-an-existing-install) (`readiness.py upgrade`):
   - the head;
   - the keys, backed up apart from the log;
   - the ledger, which stays the current one: `readiness.py chain compare` against your last inventory;
   - and one coding job on a disposable test issue ([getting-started.md](getting-started.md)).
   The ledger is never rolled back: there is one live chain.
6. Delete the private copies, and the copy of `engine.key` with them.

## What was shown

On the project's test host, December 24, 2026:

- **The comparisons, on real evidence.** `compare` was run on three earlier real runs of the advisories task.
  - Two successes (v1 tasks 170 and 180, jobs 171 and 181): every comparison held, against the committed contract, SDK and script and the checked-in guest. The posts were not checked at the destination, so their delivery stayed unproven.
  - One failed job (v1 task 165, job 166, `os.monitor_failed`): its record passes the customer's audit with exit 0, and `compare` counts it out with `job.not_succeeded`.
- **The altered-copy check.** On record 171, the customer's verifier refused the copy (exit 1), and the original was unchanged.
- **The way back, on fixtures.** Logs were written under a fixture key: three tasks by the earlier engine, then two by the current engine at version 27.
  - v0.1.10 verified a copy of the later log at its head and listed all five tasks.
  - v0.1.9 passed `log verify` on that copy, but `hyalos tasks` refused: `event 4: event schema version 27 was written by a newer Hyalos; this build reads up to version 25`.
  - v0.1.9 restored its own backup from before the change in isolation, verified it at that head and listed three tasks. Events 4 and 5 were in the archive, which the current binary read.
  - The live fixture log and the three binaries were unchanged.

Not yet shown: a counted series of ten, and a return on a real install with its own key, ledger and a coding job.

`preview/test_trials.py` checks every comparison, the score and the altered-copy check on synthetic evidence with a stub verifier, and CI's lint job runs it.
