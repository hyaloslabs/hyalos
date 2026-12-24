# A repeatable hyalOS preview

| | |
|---|---|
| **Status** | published |
| **Type** | Feature |
| **Size** | L — 8 slices |
| **Modifiers** | integration, infra, security, observability, public-api |
| **Issues** | #647–#654 (Slices 1–8) |
| **Owner** | cedwards-plk |
| **Opened** | 2026-12-20 |

## Brief

A developer on a clean x86-64 Linux KVM host should be able to install a matched preview, run the advisory task from Archon or Hermes, understand a wait, reconnect and verify the record. A task author should be able to test another bounded task without editing Rust. Preserve v1’s engine and coding path. The [previous live proof](../hyalos-kernel-agent/progress/slice-06.md) used a prepared host, private install scripts and one person in three roles.

Cover eight independently testable changes, in order. Show progress and recovery in Archon. Build matched local artifacts. Guide fresh installation and upgrade. Supervise the customer notary and canary on Linux (the Linux subset of [#618](https://github.com/hyaloslabs/hyalos/issues/618)), with a notary that refuses to start on missing state rather than an external guard. Demonstrate both clients over MCP. Hermes Agent 1.0.3 already speaks revision 2026-07-28 and ran the advisories task end to end on 2026-12-20 ([#656](https://github.com/hyaloslabs/hyalos/pull/656)), so Hermes is re-checked on the candidate per ADR-0073 and has no CLI path. Teach authoring with the existing SDK. Exercise an installed candidate and rollback. Publish the preview guide and evidence. Target submission in under ten minutes on a prepared host and ten consecutive end-to-end successes in a controlled environment. Measure cold setup separately.

No new substrate, daemon architecture, inference protocol, production release or claim of independent review. No change to the trust boundary or coding workflow. The operator keeps secrets and decisions, the customer controls authorisation and verification. Label any single-maintainer simulation. Use public inputs and a dedicated test destination. Keep external review tracked separately in #63 and #491.

## Route

- **Feature** adds a supported path from installation through verification.
- **L** separates packaging from setup and repeatability tests from the final guide.
- **Integration, infra, security, observability and public-api** cover clients, distribution, authority, diagnostics and compatibility.

## Read order

1. This README and its execution rules
2. [Repository map](context.md)
3. [Requirements and examples](prd.md)
4. [Design and tests](design.md)
5. [Eight slices and dependency graph](plan.md)
6. `progress/` holds the evidence for each slice once execution starts.
7. [Cold read](cold-read.md) records the planning review.

## How to execute this pack

These rules are the same in every pack. They live here so an executor needs nothing but this
folder and the repository.

1. **Work one slice at a time.** A slice is one issue and one PR. Its issue body carries a line
   `Plan: docs/plans/hyalos-preview · Slice: N`.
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

   Leave this README's Status as it is: it tracks planning only, and the issues say what is
   built ([ADR-0129](../../adr/0129-plan-packs-live-in-docs-plans.md)).
8. **Close the pack when you finish the last slice.** If every other slice's progress file says
   `done`, fill in the **Retro** section of this README in the same PR. Status stays as it is (ADR-0129).

## Open questions

None.

## Retro

Written by Slice 8 on 2026-12-24. The cold read passed after 3 rounds on 2026-12-20, and the pack was revised after the ADR review on 2026-12-21. This table compares what they predicted with what the eight progress files recorded.

| Cold read predicted | What diverged | Slice | Lesson for the next pack |
|---|---|---|---|
| The E2E rows of design §6 (setup, upgrade, services, both clients, the series, the return) run on the test host with the owners | The owners waived every live step: there is no separate customer, and the steps test the guide, not the code. CI and the test host showed the scripts, refusals and fixture rehearsals. The guide shows none of M1, M2 or M3, and says why | 3, 4, 5, 7, 8 | Decide at planning whether real owners will be available. If not, write the measures as ones the test host can reach, or plan the owners' sessions as their own pull request with a date |
| Hermes is re-checked on the candidate, and `protocol: stateless` makes a rejected `server/discover` an error (design §2) | Hermes 1.0.3 and 1.0.8 fall back to `initialize` under `stateless` too. A tools allowlist was not enough: each of 25 platforms needs a row, three plugins must be disabled, and tool search turned off | 5 | Read a client's source at the pinned version before writing a contract about its settings, and test the profile against a stand-in model that logs what it is offered |
| A prior engine's compatibility is shown by verifying the log (aQ3, R5) | `hyalos log verify` passes on a log that the earlier engine cannot open. Only a command that opens the engine, such as `hyalos tasks`, showed v0.1.9's refusal | 3, 7 | Check compatibility with a command that opens the engine, not one that decodes only decisions |
| The receipt is matched at the destination by message id (aQ2) | No tool here reads Discord. `compare` takes the operator's private `posts.json`, written from the destination before and after | 7 | When the evidence lives with an owner, plan the file the owner hands over, not a tool that reaches into their account |
| Archived inputs hit all four bounds, so each fetch is checked (assumption 3) | It held: run 171's inputs are exactly at 17, 142 and 1,822. Slice 7 added `trials.py bounds` for the check | 7 | A measured edge case becomes a check in the procedure, not a note |
| Healthy restarts and customer state are tested under the units (bQ1–bQ4) | The test host has no passwordless root. The units ran under a user manager, which cannot switch users, drop capabilities or enforce the sandbox, so only `systemd-analyze verify` checks the sandbox lines | 4 | Plan a disposable root VM for system units, or say up front that their sandbox is checked statically only |
| The harness takes its limits from `generate.parse` (revision after the ADR review) | `parse` read the limits but did not return them. Slice 6 made the additive change | 6 | Check that a cited function returns what a slice needs, not only that it exists |
| Not predicted: the mutation checks prove that the tests tell a good script from a broken one | One early claim (87 of 87) was void: the harness's copies failed whatever the change, and there was no control. Later counts ran with the unchanged script as a control | 3 | Every mutation harness runs the unchanged code first and must see it pass |
