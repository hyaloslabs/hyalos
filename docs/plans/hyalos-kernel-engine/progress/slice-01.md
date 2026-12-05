# Slice 1 — hyalOS prints the program digest and the facts admission needs

| | |
|---|---|
| **Status** | done |
| **Issue** | #588 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-04 |

## Preflight

Checked against the branch's tree at `0c8a9e3`.

| Citation | Holds? |
|---|---|
| `hyalos-os/audit/src/record.rs:343` `framed_task` | Holds (`pub fn framed_task` at 343 before this change) |
| `hyalos-os/audit/src/record.rs:286-292` `task_v5`, `current_task` | Holds |
| `hyalos-os/audit/src/record.rs:17-18` `NOTIFY` 0, `CHAT` 1 | Holds |
| `hyalos-os/audit/src/contract.rs:32` `KINDS`; `:78-93` `Contract::parse` | Holds |
| `hyalos-os/monitor/src/main.rs:1010-1020` the `task` arm | Holds: it printed the identity and `guest <hex>` |
| `hyalos-os/monitor/src/main.rs:826` the one-kind rule | Holds (`contract.may_touch.len() > 1`, line 824) |
| `hyalos-os/monitor/src/main.rs:1055-1083` a refusal prints `refused: …` on standard error and exits 1 | Holds |
| `hyalos-os/attest/probes/advisories.sh:119` reads the first line only | Holds (`task=${task_out%%$'\n'*}`) |
| `hyalos-os/monitor/src/contract_tests.rs:404-405`, `hyalos-os/monitor/tests/audit_cli.rs:281-290`, `hyalos-os/monitor/src/live_tests.rs:830` pin two lines | Holds |
| `hyalos-os/monitor/tests/advisories_evidence.rs:160` test-name form | Holds |
| `hyalos_profile::CURRENT` is `hyalos.profile/2` | Holds (`hyalos-os/profile/src/lib.rs:69`) |

No difference touches this slice's Contracts.

## Acceptance

`$IDS` = `engine_s_02_3 engine_s_02_3_e1 engine_s_02_3_e2 engine_1_1 engine_1_2`. Each has a new `fn` in this PR's diff (Verify rule 1's `git diff` check, run locally: every ID matched). 1.3 is proven by a grep.

| ID | How it is shown |
|---|---|
| S-02.3 | `hyalos-os/audit/tests/program_digest.rs`: `engine_s_02_3_no_digest_without_a_contract_and_its_code_records` (no digest for a non-canonical contract, missing code records or a bad guest hash), with the e1 and e2 tests below |
| S-02.3.e1 | `engine_s_02_3_e1_one_changed_byte_of_guest_contract_or_code_changes_the_digest` (digest level: four vectors, base, guest, contract `questions` and code byte changed, each computed by `RECORD.md`'s `printf … \| sha256sum` recipe quoted in the file's header, and cross-checked in Python); `hyalos-os/monitor/tests/task_facts.rs`: `engine_s_02_3_e1_task_prints_another_program_for_a_changed_code_record` (command level) |
| S-02.3.e2 | `engine_s_02_3_e2_a_changed_data_record_leaves_the_digest` (digest level: no data, changed and replaced data records all give the base vector); `engine_s_02_3_e2_task_prints_the_same_program_over_changed_data` (the slice's Dry run as a test: the last advisory data record with one byte changed keeps `program` and changes the task) |
| 1.1 | `engine_1_1_task_prints_the_five_fact_lines_in_order` (the committed advisory inputs and guest; every line framed by hand from `RECORD.md`; line 1 and 2 as before); `engine_1_1_task_prints_may_touch_none_for_a_contract_granting_none`. The three earlier tests now pin the first two lines unchanged and the three new ones |
| 1.2 | `engine_1_2_task_prints_nothing_for_a_contract_that_does_not_parse`, `engine_1_2_task_prints_nothing_for_a_contract_granting_two_kinds`: exit 1, empty standard output |
| 1.3 | `grep -q '^## Program digest' hyalos-os/RECORD.md && grep -qF 'hyalos.program/1' hyalos-os/RECORD.md` exits 0; `program_digest` sits beside `framed_task` in `record.rs` |

Verify commands 1 to 7 and Verify rules 2, 3 and 5 are proven by this PR's CI run (the `hyalos-os` and `lint` jobs), not on the developer's host: building `hyalos-os` there crashed the WSL VM. Verify rule 4's no-skip `git diff` grep printed nothing.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI's run is the evidence for every `cargo` line | A cold `hyalos-os` release build crashes the developer's WSL VM | n |

## Decisions

- **Too few code records.** Inputs that hold fewer records than `1 + code` have no program digest, and `task` refuses them like an unparseable contract (exit 1, nothing on standard output). C11 named only the unparseable contract; the monitor would refuse such inputs too (`Contract::accepts`).
- **"Prints nothing"** means nothing on standard output, which the engine reads. The usual `refused: <message>` line still goes to standard error, as every monitor refusal does (`main.rs:1074-1076`); the engine treats any non-zero exit as `os.facts_unreadable` and does not read it.
- **One parse.** `task` parses the contract once with `Contract::parse` for `may_touch` and `questions`, and `program_digest` parses it again with the same function to find `code`; there is no second parser (ADR-008).
- **The refusal text for two kinds** is the one `live` already uses ("a live run may grant at most one effect kind").

## Discoveries

- For Slice 6: `task` puts all five lines out with one `println!`, after every check, so a refusal never leaves a partial line set for the engine to read.
- Every slice's local Verify should be read as "CI runs it": no `cargo` build or test is run on the developer's host.
