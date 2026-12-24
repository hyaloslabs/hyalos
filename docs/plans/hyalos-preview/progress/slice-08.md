# Slice 8 — Publish the guide and evidence

| | |
|---|---|
| **Status** | done |
| **Issue** | #654 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 |
| **Date** | 2026-12-24 |

The guide is `docs/operations/hyalos-preview.md`, linked from the root README's **Start here**. It gives the route through the preview, the versions and limits that were checked, who does what, the three measures and their clocks, and the dated evidence. As of this date the evidence shows none of M1, M2 or M3. The guide says so, gives each reason, and labels every live run as a one-maintainer simulation.

## Preflight

Checked on `issue/654`, forked from `main` at `ad7e38a`.

| Citation | Holds |
|---|---|
| `README.md:7-29`: the coding guide in **Start here**, and no independent review (status line at 7, **Security** at 30) | yes (**Security** is at line 30, one past the range) |
| `docs/operations/hyalos-tasks.md:17`: where no outside customer is available, the evidence says the record shows the mechanism, not independence | yes |
| `docs/plans/hyalos-kernel-agent/progress/slice-06.md:84`: one developer played all three roles | yes |
| `docs/plans/hyalos-kernel-agent/progress/slice-06.md:28-35`: private build and install scripts, old binaries kept, log backed up | yes |
| `docs/plans/hyalos-kernel-agent/progress/slice-06.md:97-115`, `:127`: run 171's record, audit and altered copy; job 166 failed and still audited | yes (run at 90-115, 166 at 127) |
| context.md §4: simulation needs a label (`docs/operations/hyalos-tasks.md:17`) | yes |
| design.md §2 Trial and guide, §6 Dry run, observability and public-api | yes |
| `docs/operations/hyalos-preview-evidence.md` (Slice 7): `publish` rows, the series' frame | yes; its example client path named Archon 0.6.2, but the version recorded on the test host is v0.18.0. See Deviations |
| Every slice's progress file, 1 to 7: Status `done` | yes |

No difference touches this slice's Contracts. No file under `core/` changed.

## Acceptance

| ID | How it was shown |
|---|---|
| S-08.1 | `README.md` links `docs/operations/hyalos-preview.md`, which links every procedure, `hyalos-preview-evidence.md` and the second task's README. It names the host, the client versions and paths, the customer's services and the return engines that were checked, with dates and commits. The roles are in a table of their own. It gives the clock and target for M1 to M3, and the evidence dated December 24, 2026. The one-maintainer simulation label and the pending independent review (#63, #491) are in the opening note, and the label again under the submissions |
| S-08.1.e1 | The dry run, recorded in the guide's "The dry run" with the command and output of each step, at `ad7e38a` on December 24, 2026. Every link was followed by a script of the executor's own, which resolved each relative path and anchor (`links ok` on the guide, the evidence page and the README). A planted bad anchor and a planted missing file were each reported, so the script tells the two apart. The steps that need no owner were run offline: `test_build`, `test_readiness` (529 runs), `test_units`, `test_hermes`, `test-wait.sh`, `test_trials`, `generate.py --check` on `tasks/count`, and `test_count.py` on each of its seven fixtures, with the outputs its README gives. `trials.py score` on an empty series stops with exit 2, and that is the M2 result: there are no rows. M1 was recomputed by client and phase from every submission on record: tasks 165, 170, 175 and 180. Only Hermes's task 180 has a time to the identifiers, 10 s, and no measured time reaches 600 s. The Archon launches were not timed, so no blanket pass is possible. M3 is withheld, and the owner steps it needs are named |
| S-08.1.e2 | The guide puts each kind of case in a row of its own. **Simulated:** all four submissions, labelled. **Incomplete:** delivery not checked at the destination; times shown as "n/m"; the cost not recorded (#411). **Missed:** no measure is met, and each says why. **Unavailable:** each field shows its reason ("n/m", "none", "not checked"). It gives dates, roles and exact versions, with Archon v0.18.0, Hermes 1.0.3 and 1.0.8, and the engines at `42abe49` (task 165) and `03f4ccf` (the rest). It gives each path's limits: Hermes is supported over loopback HTTP with one profile only, 1.0.3's live run was over stdio, and 1.0.8 was checked against the protocol layer only. It says the independent review is pending. No receipt, post, path or handoff identifier is published |

**Verify.**
- **`cargo xtask docs`:** run by CI's lint job, since no cargo runs on the development machine.
- **`grep -F 'docs/operations/hyalos-preview.md' README.md`:** prints the new **Start here** line.
- **`grep -F 'hyalos-preview-evidence.md' docs/operations/hyalos-preview.md`:** prints its links.
- **The guide's links:** followed as above.

**Skips.** None of the offline scripts skipped. Their steps on a real install were not run: they need the owners.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| S-08.1.e1: recompute M1 and M2 from completed trials | There are no counted trials: M2 is 0 of 10, and M1 has one measured submission, made before the candidate | Every live owner step was waived (Slices 3, 4, 5 and 7). The guide withholds each measure and lists every earlier submission | n: the criterion's "withhold" branch |
| S-08.1.e1: a dated M3 walkthrough against the owner rehearsals | A dated dry run of every step that needs no owner. M3 is withheld | The owner rehearsals were not run. The criterion says to withhold M3 for any step that cannot be reproduced | n |
| Files: create the guide; modify `README.md` and the evidence page | As planned. The evidence page's example client path also changed, from `archon 0.6.2` to `archon 0.18.0` | 0.18.0 is the version recorded on the test host (`docs/operations/archon.md`); no 0.6.2 was ever run | n |
| Verify: `cargo xtask docs` | Run by CI | Project rule: no cargo on the development machine | n |

## Decisions

- The guide is a route, not a copy: each step links to the procedure that holds its commands, so there is one place to change a command.
- **The evidence lists every hyalOS submission on record, by phase,** with the four that came before the preview's slices. Leaving them out would hide the only times measured and the failed job whose record still passed the audit. Each is marked as before the candidate, on a privately scripted install, and not counted.
- The guide publishes task and job numbers, hashes and verdicts only. Run 171's Discord message id and record path are already in the repository's older progress file. They are not repeated, since design §2 publishes only a trial reference and its verdict.
- Slice 8 needs no owner step of its own. Its criterion is met by withholding what the earlier slices' waived steps would have shown. So the slice is done, and the measures stay withheld until a real series is added.
- "Adding to it" says how the next series' `publish` rows go in, and that the measures are rewritten only from those rows.

## Discoveries

- `docs/operations/` has no index of its own. The root README and `docs/README.md` point at the directory, so the guide's entry point is the README's **Start here**.
- A real series, with ten paid runs, ten signatures, ten authorisations and ten posts, is still the one thing that can show M1 and M2. It needs an operator and a customer who are not the same person, or the result is labelled a simulation again.
