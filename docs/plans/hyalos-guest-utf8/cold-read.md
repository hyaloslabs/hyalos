# Cold read

| | |
|---|---|
| **Model** | Haiku (Agent tool, model: haiku, Explore) |
| **Input** | Pack path and repository read access only; no conversation context |
| **Rounds** | 2 |
| **Result** | pass |

## Round 1 — 2026-11-29

Reader a, Haiku (Agent tool, model: haiku, Explore), thought through Slices 1, 2 and 3. It checked 33 citations: 28 held and 5 held in part. It reported the mermaid fences and three shell fences outside a Verify heading as code. Reader b, the same model, thought through Slice 4. It checked 25 citations: 22 held and 3 held in part, and it reported the same fences. Both trees came from `origin/main` at `1445311`, with the pack copied in from the working copy. Both readers were read-only Explore agents. Their trees were removed before the after-read guard ran, so that guard was not checked for this round.

Review panel before the readers: Editor sonnet, 8 findings (1 blocking); Fact-checker sonnet, 6 findings (1 blocking); Test engineer sonnet, 12 findings (5 blocking); Trust reviewer opus, 5 findings (2 blocking). Every blocking finding was fixed before the readers ran. Re-check 1, with all four roles on the fixed pack: Editor 8 findings, Fact-checker 6, Test engineer 5 and Trust reviewer 3, none blocking. Fixed 9, held 0. Trust: Questionnaire answered by the Facilitator for the developer, who delegated every checkpoint answer but a real security issue.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PE1 | y | editor | plan.md Slices 1 and 2, Stop conditions | A wider patch was a stop in one place and a recorded deviation in another | Fixed before the readers. A new import is the only stop. Any other widening is a recorded deviation that Slice 2 carries into ADR-0145 |
| PF1 | y | fact | plan.md Slice 2 Verify, S-03.2.e2 | The `/\.attest/` filter missed `triage.record.attest/` | Fixed before the readers: `\.attest/` |
| PF2 | y | fact | plan.md Slice 3, scripted dry run | Fill 4 at 900 gives 675, not 720 or more | Fixed before the readers: the stub uses 1000, 990 and 980, which give 750, 742 and 735 |
| PV1 | y | test | plan.md Slice 4 Verify | `cargo test` got several filters before `--` | Fixed before the readers: the filters go after `--` |
| PV2 | y | test | plan.md Slice 4 Verify, 4.2 | `git status --porcelain` is never empty after `git add` | Fixed before the readers: that test is dropped, and `git diff --exit-code` against the index stays |
| PV3 | y | test | plan.md Slices 3 and 4 Verify | Ignored tests would pass | Fixed before the readers: `--list --ignored` counts expect 0 |
| PV4 | y | test | plan.md Slice 1, 1.4 | Zero fuzz was not proven | Fixed before the readers: the dry run changes the first context line of the first hunk, and a grep checks for `--fuzz=0` |
| PV5 | y | test | plan.md Slice 1 Verify | The file list left out the README Status change | Fixed before the readers: README.md is in the list and in Files |
| PT1 | y | trust | ADR-006, README, prd, design | "A wrong check fails closed" is false: it can give a wrong `ok` count | Fixed before the readers by ADR-007, accepted for the developer. A wrong check is a bug in the attested guest, caught by S-01.1, and is not a trust boundary. Restatements in README.md, prd.md and design.md were corrected. The Facilitator judged this a correctness claim, not a security hole: the monitor's checks are unchanged and the guest's correctness was never trusted |
| PT2 | y | trust | plan.md, ADR-006 | Nobody was named to merge each slice | Fixed before the readers by ADR-007 and the Shared contract: the executor merges after green CI and a clean review |
| PE2–PE8, PF3–PF6, PV6–PV12, PT3–PT5 and re-check items | n | various | various | Non-blocking wording, citation drift, weak oracles and missing failure rows | Adopted: literal counts (35209, 70609, 47009), drifted line ranges corrected, `git diff --quiet` on keys, failure rows for a missing container tool or `patch`, stand-ins named, the image removed before the pin-side build, golden restore on failure, `CASES` outcome literals allowed to change only with an S-03.5 entry, a fixed `should_panic` message, scratch files under `$tmp` |
| aQ1 | y | trust | ADR-007, Merging | The `--admin` approval was claimed but not recorded | Fixed in ADR-007's Decision: the developer's standing approval for green, reviewed pull requests, the developer's `gh` login holds the right, and a refused merge is a stop. ADR-007 was accepted earlier in this round; the clarification adds no new decision, so it was made in place rather than in a new ADR, and this row records that. Checklist line proposed for trust-reviewer: **T7** Every step that bypasses a protection (an admin merge, a forced push) cites where the developer approved it, and says what happens if it is refused. |
| aQ2 | n | reader | README.md header and How to execute | No issues exist yet | Re-classed non-blocking: Publish creates the issues and sets Status `published` (README rule 1 runs only after Publish) |
| aQ3, bQ1 | y | reader | context.md §4 | Shell commands in a fence outside a Verify heading | Fixed: the commands are a list of inline code |
| aQ4–aQ9, bQ2–bQ7 | n | reader | design.md §1, §3, §4 | Mermaid fences read as code | Re-classed non-blocking: `pack-format.md` §6 allows `mermaid` fences holding a diagram, and these hold only diagrams |
| aQ10, aQ11, bQ8, bQ9 | y | reader | design.md Modifier: performance | Shell commands in a fence outside a Verify heading | Fixed: written as inline code |
| aQ12, aQ13, bQ17 | n | reader | design.md §1 and §2 | The upstream source is outside the repository | Stands: preflight reads it in the fetched tree, and the Fact-checker confirmed the cited lines in the pinned cache |
| aQ14 | n | reader | plan.md Slice 3 | No rule for non-monotonic search results | Adopted: Slice 3 step 3 says bisect as ADR-0139 does, check R_max + 1, and record any non-monotonic pair |
| aQ15 | n | reader | plan.md Slice 2 step 5 | The stand-ins' launch | Stands: the test starts them (`live_tests.rs:1252-1268`). Slice 2 names the build command |
| aQ16 | n | reader | prd S-02.1.e3 | "A loop over bytes" was undefined | The reader's default is right: no `_utf8(` and no per-byte loop in `read_inputs` |
| aQ17 | n | reader | plan.md Slice 2 step 2 | `docker rmi` changes the local cache | Stands: it runs on the executor's own host, and it is skipped when the image is absent |
| aQ18, bQ14 | n | reader | plan.md Slice 4 step 5 | `InputLimit` was not checked | Holds: `Reason::InputLimit` exists (`hyalos-os/monitor/src/abi_tests.rs:143`) |
| aQ19 | n | test | plan.md Slice 4 Verify | The Python writer was not checked for fills 2 and 3 | Adopted: `input … 2` and `… 3` with literal counts 70609 and 47009. Same as PV4 of the re-check |
| bQ10 | n | reader | plan.md Slice 4 step 4 | How `declared` selects fill 4 | Adopted: `ascii` for `largest.record`, `CAPSULES_FILL=4` for `largest-wide.record`, fixed paths, each SHA-256 printed |
| bQ11 | n | reader | plan.md Slice 4 step 2 | The `input` argument count | Adopted: 4 or 5 arguments (`measure-accepts.sh:132`) |
| bQ12 | n | reader | plan.md Slice 4 Contracts | Two declared records, one hash column | Adopted: the field rows hold `largest.record`'s hash, and `largest-wide.record`'s hash sits beside the 4-byte fill's R_max |
| bQ13 | n | reader | plan.md Slice 4 step 6 | Test ids against suffix renames | Adopted: keep the `capsules_8_3_` and `capsules_11_6_` prefixes and rename the suffixes. Earlier progress files stay as history |
| bQ15 | n | reader | plan.md Slice 4 Verify | Several libtest filters in one command | Stands: libtest takes several filters after `--` |
| bQ16 | n | reader | plan.md Shared contract | `on_both_with` location | Adopted: cited at `hyalos-os/monitor/src/abi_tests.rs:179` |

### Contradictions

| Item | Resolution |
|---|---|
| aK1 (reader): ADR-0139 cites `record.rs:15` for `MAX_QUESTION`, while context.md cites `:11` | context.md is right. Slice 4 step 6 has ADR-0146 cite `:11`. ADR-0139 is Accepted and stays as it is |
| aK2 (reader): README rules expect published issues, but the header says Status `sliced` | Not a contradiction before Publish. See aQ2 |
| aK3 (reader): ADR-006 Options 1 still says "fails closed" | ADR-006's Status line says ADR-007 amends it. Accepted ADRs are not edited |
| aK4 (reader): `capsules_11_6` "hard-codes 144000" | It is `c * 720`. The plan's instruction holds, so nothing changed |
| aK5, bC2 (editor): prd S-03.3 says "the new ADRs", while the plan allows only ADR-0145 | prd.md changed to "ADR-0145, the guest ADR". Checklist line proposed for editor: **E7** Every count or plural a criterion states ("the new ADRs", "the tests") matches the number of items its slices name. |
| aK6 (reader): S-04.3.e2 says one record, the design says a 200-record run | Both hold: the test offers a 200-record run with one record of 721 bytes, and the refusal is the same |
| bC1 (reader): the Slice 4 stop cited S-04.2 for the declared run | Changed to S-04.3 |
| bC3 (reader): ADR-007 Consequences names the Brief | The Brief's answer list (README.md, under Brief) was corrected. The OutOfFuel "fails closed" is a different sentence and stays |
| bC4 (reader): the import failure row cited S-01.4 | prd.md changed to A1 (Slice 1, 1.1) |

### Citations checked

| Citation | Holds |
|---|---|
| a `spikes/438/micropython/port/mpconfigport.h:7`, `:22-24` | yes |
| a `hyalos-os/generate/generate.py:225`, `:233-262`, `:298-307` | yes |
| a `spikes/438/micropython/build.sh:22-24`, `:52-64` | yes |
| a `spikes/438/micropython/build.sh:66-74` | partly |
| a `spikes/438/README.md:103-104`; `hyalos-os/ABI.md:109`; `hyalos-os/monitor/src/live.rs:289`; `hyalos-os/audit/src/audit.rs:99-101` | yes |
| a `hyalos-os/monitor/src/live_tests.rs:1162-1167`; `contract_tests.rs:800`, `:986` | yes |
| a `contract_tests.rs:1039-1046` | partly |
| a `contract_evidence_tests.rs:43-49`, `:410`, `:478-494`; `measure-accepts.sh:74-77`; `tasks/triage/contract` | yes |
| a `docs/adr/README.md:160`; `CLAUDE.md:11-12`, `:44`; `ci.yml:240`, `:294-298`; `record.rs:11` | yes |
| a `hyalos-os/profile/src/lib.rs:62-69` | partly |
| a `port/main.c:31`, `:59-69`; `Containerfile:9-12`; `script.py:47-54`; `tests/generate.rs:350-358`; commit `1445311`; `docs/adr/0137-…:3` | yes |
| a context.md "24 files outside this pack" | partly |
| a `py/unicode.c:183-209` | partly (not in the repository) |
| b `contract_evidence_tests.rs:43-49`, `:135-136`, `:362-377`, `:281-296` | yes |
| b `contract_evidence_tests.rs:158-208`, `:410-428` | partly |
| b `contract_tests.rs:800`, `:803-815`, `:986`, `:1039-1046`; `generate.py:225-262`, `:298-307` | yes |
| b `measure-accepts.sh:101-109`, `:45-79`, `:74-77`, `:112-127`, `:129-134`; ADR-0139 `:15`, `:17-22`; `docs/adr/README.md:153`, `:155`, `:160` | yes |
| b `mpconfigport.h:7`, `:22-24`; `build.sh:22-24`, `:35`, `:38-47`, `:52-64`, `:74`; `spikes/438/README.md:103-104`; `ci.yml:240`, `:294-298`; `CLAUDE.md:11-12`, `:44`; `live_tests.rs:1162-1167` | yes |
| b `profile_tests.rs:93-124` | partly |
| b `review/scope.toml` header; upstream `py/unicode.c:183-209`, `py/objstr.c:303`, `:378`, `:2446`, `:2466`; plan.md 35209 and 750/742/735 arithmetic | yes |

## Round 2 — 2026-11-29

Reader a, Haiku (Agent tool, model: haiku, Explore), thought through Slices 3 and 4, the slices round 1's fixes touched. It checked 38 citations: 34 held, 2 held in part and 2 could not be checked (the upstream tree is not in the repository; one test name was not located). It reported the six mermaid fences as possible code and found no other code. Editor pass on round 1's diff (sonnet): 3 findings, none blocking, all fixed before this reader. The tree came from `origin/main` at `1445311` with the pack copied in, and its guard matched.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PE1–PE3 (Editor pass) | n | editor | plan.md Slice 3 and 4; prd.md; design.md | Restatements the round 1 fixes left: where `largest-wide.record`'s hash goes, the non-monotonic rule against prd S-04.1, and a failure row citing S-04.2 only | Fixed before this reader: each restatement brought in line. A non-monotonic search is now a stop, so prd S-04.1's definition of R_max stands |
| aF1–aF6 | n | reader | design.md §1, §3, §4 | Mermaid fences | Re-classed non-blocking: `pack-format.md` §6 allows a `mermaid` fence holding a diagram, and each holds only a diagram. Same as round 1's aQ4 |
| aQ-3.1 | n | test | plan.md Shared contract, Fill; Slice 3 Files | The builder's file is gated by `#![cfg(feature = "test-trust")]` (`contract_evidence_tests.rs:10`), and the ungated `generate_tests.rs` calls it | Adopted: the builder is a `pub(crate)` function in `generate_tests.rs`, and Slice 3's Files and the design Fill row say so. The reader's default would have built the right thing, so it stays non-blocking. Checklist line proposed for test-engineer: **V7** For every helper a slice adds to a test module, check the module's `cfg` gates against every caller's, so a gated helper is never called from an ungated test. |
| aQ-3.2 | n | reader | plan.md 3.2 | The fill reader's name and whether `ascii` is accepted | Adopted: it accepts `ascii`, `2`, `3` and `4`, treats no value as `ascii`, and panics `CAPSULES_FILL <value>` on anything else. The name is left to the executor |
| aQ-3.3, aK1 | n | reader | plan.md Slice 3 Outcome | Stop at the first low fill, or run all four | Adopted: run all four, then exit non-zero naming each low fill, as the dry run expects |
| aQ-3.4, aK2 | n | reader | prd S-04.1 against the bisection | The search never probes above R_max + 1 | Stands: ADR-0139's bisection with the R_max + 1 edge check is the method, and a non-monotonic result found on the way is a stop (Slice 3 step 3) |
| aQ-4.1 | n | reader | plan.md Slice 4 step 6 | ADR-0146's file name | Adopted: an example slug, with `include_str!` and the Superseded link using the exact name |
| aQ-4.2, aK3 | n | reader | plan.md 4.3 against step 6 | Test ids against renames | Already answered: keep the `capsules_8_3_` and `capsules_11_6_` prefixes and rename the suffixes (round 1, bQ13) |
| aQ-4.3 | n | test | plan.md Slice 4 Verify | Fills 2 and 3 from Python are checked by counts only | Stands: the counts come from 3.1's formula, which the Rust builder's test also asserts, so both writers meet the same independent oracle |
| aQ-4.4 | n | reader | plan.md Slice 4 Stop conditions | CI time budget | The reader's default matches the stop condition |
| aQ-4.5 | n | reader | design.md §5 S-04.3.e2 | Which layer refuses 721 bytes | The reader's default is right: `execute_as` returns `Err(Reason::InputLimit)` from `Contract::accepts` (`hyalos-os/audit/src/contract.rs:161`) |
| aQ-4.6, aK6 | n | reader | prd S-04.4 | The record-hash column changes from KVM to process backend | Stands: the bytes are equal, which CI's `committed_case` proves. ADR-0146 labels the column with the process backend |

### Contradictions

| Item | Resolution |
|---|---|
| aK4 (test): the builder in a gated module, its caller ungated | Fixed: see aQ-3.1 |
| aK5 (reader): ADR-0139 cites `record.rs:15` | Already handled in round 1 (aK1): ADR-0146 cites `:11` |

### Citations checked

| Citation | Holds |
|---|---|
| a guest size and hash; `spikes/438/README.md:103-104`; `build.sh:20-24`, `:52-64`, `:66-74`; `mpconfigport.h:7`, `:22-24` | yes |
| a `generate.py:225-262`, `:298-307`; `contract_evidence_tests.rs:43-49`, `:135-136`, `:96-148`, `:362-377`, `:410-428`, `:478-494`, `:281-296`, `:263-278` | yes |
| a `contract_evidence_tests.rs:20-22`, `:106-112` | partly |
| a `measure-accepts.sh:73-77`, `:101-109`, `:132`, `:90-94`; `contract_tests.rs:800`, `:986`, `:1039-1046`; `live_tests.rs:1162-1167` | yes |
| a `audit/src/contract.rs:161`; `live.rs:289`; `record.rs:11`; `audit.rs:99-101`; `replay.rs:532-534`; `ci.yml:70`, `:240`, `:294-298` | yes |
| a `docs/adr/README.md:160`; ADR-0139 `:3`; ADR-0137 `:3`; `CLAUDE.md:11-12`; `tests/generate.rs:441`, `:470`, `:498`; `tasks/triage/contract`; `profile_tests.rs:93`; `abi_tests.rs:179`; context.md 24 files; plan.md counts 35209, 70609 and 47009 | yes |
| a upstream `py/unicode.c:183-209`; `capsules_s_01_2_e2` | not checked |

## Result

Pass after 2 round(s) (2 in this run).

### Checklist proposals

- aQ1 → trust-reviewer.md: **T7** Every step that bypasses a protection (an admin merge, a forced push) cites where the developer approved it, and says what happens if it is refused.
- aK5 → editor.md: **E7** Every count or plural a criterion states ("the new ADRs", "the tests") matches the number of items its slices name.
- aQ-3.1 → test-engineer.md: **V7** For every helper a slice adds to a test module, check the module's `cfg` gates against every caller's, so a gated helper is never called from an ungated test.
