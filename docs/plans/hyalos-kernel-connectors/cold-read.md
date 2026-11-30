# Cold read

| | |
|---|---|
| **Model** | Haiku (Agent tool, model: haiku, Explore), one new reader per group of at most three slices |
| **Input** | Pack path and repository read access only; no conversation context |
| **Rounds** | 6 |
| **Result** | COLD READ PASSED after round 6 |

## Round 1 — 2026-11-30

Four readers, each Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` with the pack copied in; every guard held. Reader a (Slices 1, 2, 3) checked 30 citations, 26 held and 4 partly. Reader b (Slices 4, 5, 6) checked 31, 27 held, 3 partly and 1 not (`inputs.rs:97` cited as `frame`). Reader c (Slices 7, 8, 9) checked 36, 31 held, 4 partly and 1 not (`crates/xtask/src/hyalos.rs:29-30` cited in prd for `pre_exec`). Reader d (Slices 10, 11) checked 26, 24 held and 2 partly. Every reader found shell function definitions in `text` fences in `plan.md`'s Shared contract, which is code.

Review panel before the readers: Fact-checker, Test engineer, Editor and Trust reviewer, each on the default model through the Agent tool, then two re-checks. Every blocking panel finding was fixed before the readers ran except PE13 (design R11 against plan 7.9), held and counted as blocking for this round.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| PE13 | y | editor | `design.md` §7 R11; `plan.md` Slice 7, 7.9 | R11 said both runner-check tests use `live … 0` with a temporary HOME; 7.9 had `core_s_04_1` use `live … none` with no HOME | R11 rewritten to name all three tests: `core_s_04_1` moves to `live … none` with a `[]` contract built by `digest_contract_with` and stops at `refused: no home`; the two `refused_commands` tests use `live … 0` with a temporary HOME. Plan 7.9 made to match |
| aQ3, bQ2, cQ11, dQ1 | y | editor | `plan.md`, Shared contract, three `text` fences | Shell functions (`count`, `need`, `kvmgate`) and a loop in `text` fences outside Verify: code | The fences are removed; the Shared contract describes the helpers in prose, and each slice's Verify `bash` fence defines what it uses. Checklist line proposed for editor: E-next "A `text` fence holds a tree or a layout; a shell function, loop or awk program there is code, wherever it sits." |
| aQ1, aQ2, bQ5, cQ1, cQ2, dQ3 | n (re-classed) | reader | `context.md` §4, two `bash` fences | Shell commands outside a Verify heading | Re-classed non-blocking: `context.md` §4 is where verification commands are recorded, and the slice skill takes Verify commands from it (`pack-format.md` §6 allows commands; they are not code). README now says so under Read order |
| bQ6, cQ03–cQ10, dQ2 | n (re-classed) | reader | `design.md`, `plan.md`, `mermaid` fences | Mermaid read as code | Re-classed non-blocking: `pack-format.md` §6 allows `mermaid` for diagrams. README now states each fence tag's use |
| aQ20 | y | test | `design.md` §2.14, §2.16 B7; `plan.md` Slice 10 | The measuring run on `fetched.input` would be refused by the very `accepts` it sets | B7: the measuring run uses a measuring contract whose `accepts` is the ceiling (`records` 200, `record_bytes` and `bytes` 16,777,216); Slice 10 follows. Checklist line proposed for test: V-next "A measurement that sets a gate's limit names the limit it runs under." |
| dQ12 | y | test | `plan.md` Slice 11, Verify | No exact setup: notary state, fresh measurement HOME and XDG_STATE_HOME, the kernel image build | Slice 11 Verify gives each command and its working directory; the kernel image is built as CI builds it (`ci.yml:280`, the hyalOS job's kernel clippy step) |
| dQ11, dC3 | y | editor | `decisions/ADR-005`, `prd.md` S-06.8, `design.md` §2.10 | One record per advisory, or per (entry, advisory) pair | ADR-012 (amends ADR-005): one record per pair. prd S-06.8, design §2.10 and A8, Slices 9 and 10 follow. Accepted by the Facilitator for the developer, who delegated planning checkpoints |
| dQ10, dC4 | y | test | `design.md` §2.9, §2.16 A8; `plan.md` Slice 10 Stop | Connector capped ids, ceiling counts records | A8: the connector also fails before writing when records would pass 200; Slice 9 criterion and test; Slice 10 stop fires at fetch time |
| dQ5, dC1 | n | editor | `plan.md` Slice 11 Acceptance | S-10.2.e1 mapped to the inputs check | Slice 11 maps it to the prd row; the inputs `cmp` is its own Verify line |
| dQ6 | n | test | `plan.md` Slice 10 | How the input path reaches the ignored test | Plan addition `CONNECTORS_MEASURE_INPUT`; the script derives the values from the run |
| dQ7, dQ8, dQ14, dQ15 | n | reader | `plan.md` Slices 10, 11 | Re-fetch bound; usage on missing file; working directories; spaces in HOME | Reader defaults adopted |
| dQ9, cQ28 | n | test | `plan.md` Slices 9, 10 | Suggested paths did not name every test Verify needs | Each Suggested path names them |
| dQ13, dC6 | n | test | `design.md` §6; `plan.md` Slice 11 | Backend and file of the S-10.3.e1 test | Process backend if the record replays there, else `_kvm` via `kvm_backend`; in `contract_evidence_tests.rs` |
| dQ16, dC5 | n | fact | `plan.md` Slices 10, 11 | Line-only citations | Symbols added. Checklist line proposed for fact: F-next "Every `path:line` in plan and progress names its symbol." |
| bQ1, cQ30 | n (re-classed) | reader | `plan.md` Slice 4 | Slices 5, 6, 7, 9 need Slice 4's results | The dependency is stated in each header and Stop; it is the intended order |
| bQ7, bQ10, bK3 | n | trust | `design.md` §2.16 B2, §6; `plan.md` 5.9 | Override order and release check | B2: form check first, then origin only. Release test calls the library's origin function in a no-feature build and checks the binaries' bytes; no test reaches a real host (DL9) |
| bQ8, bK6 | n | test | `plan.md` 4.2; `design.md` §2.8, R2 | Probe cannot tell scalars from UTF-16 units | 4.2 adds an astral-plane case; the tool counts scalars unless the probe shows otherwise, which is a stop |
| bQ9, bK4, cQ19, cK1, aC1 | n | editor | `design.md` §2.4, §2.7, A9; prd S-03.1 | Three receipt rules; `/pull/` | §2.7 defers to A9; A9 accepts `/issues/` or `/pull/` with the bound number; the tool applies it |
| bQ11 | n | test | `plan.md` Slice 5 | Empty or non-graphic credential | 5.10 added |
| bQ12, bQ15 | n | reader | `plan.md` Slice 5 | JSON crate; User-Agent | `serde_json` (covered, `scope.toml:412`); User-Agent values are plan additions |
| bQ14, bK7, cK7 | n | editor | `design.md` §1; `plan.md` Line budget | Two partitions of 836 lines | design §1 says the plan's shares govern stops |
| bK1 | n | editor | `README.md` Scope | "one fixed-shape request" also for the source | README distinguishes effect tool and source connector |
| bK2 | n | editor | `plan.md` Shared contract | KVM rule wording | Reworded; `hyalos-connect` has no KVM tests |
| bK5, aQ23, aC4 | n | editor | `design.md` §2.2, A6 | Owner/repo set | §2.2 says A6 governs |
| aQ8, aQ9 | n | test | `plan.md` Slice 1 | No run can make a v4 kind-1 record; no test guest | Replay and legacy legs are unit tests on the audit Host and `Grants::legacy`; one test guest like `v5_guest` |
| aQ10, aQ13, aC5 | n | test | `plan.md` Slice 1 | Corpus names; 1.4 test | Files and PATHS rows named; `1_4` in the loop |
| aQ11, aQ12 | n | reader | `plan.md` Slice 1 | SDK class layout; EFFECTS.md table | Reader defaults adopted |
| aQ14–aQ18 | n | reader | `plan.md` Slices 2, 3 | Regeneration command; `SOURCE_LIMIT` home; ADR status, slug, H1 | Reader defaults adopted |
| aQ19, aC2 | n | editor | prd S-06.1 | Contract as record 0 | Design governs; prd S-06.1 already reads as the connector's output, and no file changed |
| aQ21 | n | reader | repository ADRs | No repository ADR named for the tools | EFFECTS.md and the pack's ADRs; ADR-0147 is the outsider rule; raised in review |
| aQ22 | n | fact | `context.md` §1 | `hyalos-os/advisories/` not listed | Noted; no collision with planned paths |
| aQ24 | n | reader | `design.md` §2.2, §2.7 | `#` split | The monitor splits at `#` and passes two arguments |
| cQ16, cQ17, cQ23–cQ27 | n | reader | `plan.md` Slices 7, 8, 9 | Mechanisms left open | Reader defaults adopted (temp dir; `prctl` from `live.rs` before `prepare`; in-process stand-in; triage-framed `expected.input`; framing writer in `connect`, cross-checked; `hard_link` publish; `inputs_tests.rs`) |
| cQ18, cK6 | n | editor | `design.md` §2.4 | How long the credential is held | §2.4: from preflight until the tool is waited for |
| cQ20, cK5 | n | reader | prd S-01.8; design §2.3 | Execute bits | Design's stricter rule stands |
| cQ21, cK8 | n | editor | prd S-02.2.e1 | Number or name | prd row says the number, `1` |
| cQ22, cK9 | n | reader | prd S-07.1.e1 | Live row only in Slice 11 | Split stands |
| cQ29 | n | reader | `design.md` §2.9 | No overall deadline | Per-request limit; worst case recorded in progress |
| cK2 | n | editor | `design.md` §2.6, A11 | Cap or refuse | §2.6 refuses over 4,096 bytes |
| cK3 | n | editor | `design.md` §4, A14 | Rename replaces | `hard_link` then remove, std only |
| cK4 | n | fact | prd Assumptions | `hyalos.rs:29-30`, `runner.rs:507` | Plan cites 34-35 and 508; prd row left as the Planner's note. Checklist line proposed for fact: F-next covers it |
| bX1 | n | fact | `design.md` §2.9 | `inputs.rs:97` cited as `frame` | `frame` is at 75; 97 is the command. Non-blocking: no Contract rests on it |

### Contradictions

| Item | Resolution |
|---|---|
| dC2 (editor): Slice 10 10.3 usage line against its Verify refusal line | One wording, the usage line and exit 2 |
| aC3 (test): design §2.14 gate against B7 measurement | Same as aQ20 |

### Citations checked

| Citation | Holds |
|---|---|
| a `hyalos-os/monitor/src/live.rs:21` `FENCE` | yes |
| a `hyalos-os/audit/src/contract.rs:32` `KINDS` | yes |
| a `hyalos-os/monitor/src/main.rs:721` `LIVE_USAGE` | partly |
| a `hyalos-os/monitor/src/contract_tests.rs:628` `PATHS` | yes |
| a `hyalos-os/audit/src/report.rs:11` `RUNTIME_LIMIT` | yes |
| a `docs/adr/README.md:162` last row | yes |
| a `hyalos-os/review/scope.toml:327-333` `ureq` | yes |
| a `hyalos-os/monitor/src/runner.rs:799-824` | yes |
| b `hyalos-os/monitor/Cargo.toml:20` `ureq` | yes |
| b `hyalos-os/monitor/src/live.rs:340-347` `Live::notify` | yes |
| b `hyalos-os/audit/src/record.rs:12` `MAX_BODY` | yes |
| b `hyalos-os/audit/src/contract.rs:118-132` | partly |
| b `hyalos-os/monitor/src/inputs.rs:97` as `frame` | no |
| b `.github/workflows/ci.yml:302` | yes |
| b `hyalos-os/generate/generate.py:29` `KINDS` | yes |
| b `hyalos-os/monitor/src/profile_tests.rs:93` `kvm_backend` | yes |
| c `crates/xtask/src/hyalos.rs:29-30` for `pre_exec` | no |
| c `hyalos-os/monitor/src/runner.rs:507` | partly |
| c `hyalos-os/monitor/src/runner_tests.rs:1186`, `:1213` | yes |
| c `hyalos-os/monitor/src/confine_tests.rs:563`, `:574` | yes |
| c `hyalos-os/audit/src/replay.rs:226` `pre_effect` | yes |
| c `hyalos-os/monitor/src/live_tests.rs:1111` `golden_v5` | partly |
| c `hyalos-os/monitor/src/main.rs:970-980` `task` | yes |
| c `hyalos-os/attest/probes/two_machines.sh:83` | yes |
| d `hyalos-os/audit/src/contract.rs:15` `QUESTION_CEILING` | yes |
| d `hyalos-os/audit/src/contract.rs:162-173` `Contract::accepts` | yes |
| d `hyalos-os/monitor/src/ledger.rs:71` | yes |
| d `hyalos-os/monitor/src/contract_evidence_tests.rs:104` | yes |
| d `hyalos-os/monitor/src/kvm.rs:323` `RECORD_MAX` | yes |
| d `hyalos-os/verify/tests/cli.rs:267` | yes |
| d `hyalos-os/monitor/src/main.rs:962`, `:871` | yes |
| d `hyalos-os/monitor/src/runner.rs:507` | partly |

### Editor pass on the round's fixes

The Editor (default model, Agent tool, Explore) read this round's diff: 12 findings, 2 blocking. E1 (design §2.9 Outputs and Errors still counted by advisory) and E2 (prd S-09.1, S-09.3 and S-09.3.e1 asked per advisory) were fixed to ADR-012's unit. E3 to E12 were fixed as proposed: the remaining advisory-unit wording in design §2.14, R9 and the sequence diagram, prd Assumptions and README; README's one fetch per distinct id; design §6 S-05.7.e1 and S-10.3.e1 rows with prd S-05.7.e1's note; the test-name side rule exempts Slice 10; Slice 11's committed-test block returns to the repository root; symbols beside `provider-keys.md:18` and `ci.yml:280`; 5.9's bytes check is required; aQ19's resolution states that no file changed; `inputs.rs:97` is now `:75`, `frame`.

## Round 2 — 2026-11-30

Four new readers, each Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` with the pack copied in; every guard held. The round-1 fixes touched every slice, so every slice was read again. Reader a (Slices 1, 2, 3) checked 26 citations: 22 held, 2 partly, 2 no (`corpus/good/base`, which the plan does not cite as such; `hyalos.rs:29-30`, in prd only). Reader b (Slices 4, 5, 6) checked 28: 23 held, 4 partly, 1 no (`scope.toml:412` as covered). Reader c (Slices 7, 8, 9) checked 29: 23 held, 6 partly. Reader d (Slices 10, 11) checked 23: 18 held, 5 partly. No reader found code in any fence.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| bQ1, bC2 | y | trust | `plan.md` Slice 5, 5.2, 5.9, 5.11; `design.md` §2.16 B2 | Release and feature tests needed an in-process environment write, which is `unsafe` in edition 2024, while 5.2 bans `unsafe` in `connect` | B2: the origin function takes the environment lookup as a parameter; each binary passes `std::env::var`; tests pass a closure; binary tests use `Command::env`. Plan addition `origin(tool, lookup)`. Checklist line proposed for trust: T-next "A test that must set the process environment says how, since `env::set_var` is `unsafe` in edition 2024." |
| bQ2, bC1, bX1 | y | fact | `plan.md` Slice 5, 5.1 | `serde_json` cited as covered at `scope.toml:412`; that row is `internals`, `excluded` | 5.1: a `use`, covered row is added beside the `internals` row, as `ureq` has both (`scope.toml:327-334`, `:336`); stop if `cargo xtask review-scope` refuses. Checklist line proposed for fact: F-next "A citation that claims a position (covered, excluded, accepted) quotes the field it reads." |
| cQ1, cC3 | y | test | `plan.md` Slice 8, Contracts | No existing mode returns a `discord:` receipt with no program started | The chat golden's effect comes from a test-only stand-in tool program printing `discord:1234`, through the `Live` path, as `poster` (`live_tests.rs:1369-1380`) and `notify_program` (`live.rs:125-128`) do; no new `Mode` arm |
| dQ-01, dK-7 | y | test | `plan.md` Slice 11, S-10.3; `design.md` §6 | The committed audit tests named no log source; without `test-trust` the audit asks the public log | Design §6 and Slice 11: the audits run offline as `Check` does (`hyalos-os/verify/tests/cli.rs:93-125`): a `test-trust` build, the committed links as both links and stand-in log, `HYALOS_TRUST_LOG_KEY` at `audit/tests/golden/log.pub`; stop if the links do not audit that way |
| bQ3 | n (re-classed) | reader | `plan.md` Slices 4 to 6 | How an executor waits for Slice 4's results | README rule 5 and each slice's first Stop condition already say it: stop, status `blocked` |
| cQ2, cC2, dQ-13, dK-6 | n | editor | `design.md` §2.1; `main.rs:781`, `:809`, `:831` | Six- and seven-argument forms; where `HOME` is read | §2.1: six arguments for a real run, seven for a stub; the bindings preflight reads `HOME` only when a kind is granted, before the runner check; Slice 7 tests both forms |
| aC1, cC1 | n | editor | `design.md` §2.4 | Kind 0 receipt rule against A9 | §2.4 defers to A9 |
| aQ11, cQ4, aC3, cC4 | n | editor | prd S-01.8 | Mode rule | prd S-01.8 now names the `0o077` bits |
| cQ5 | n | reader | `design.md` §2.9 | Exit 2 meaning | Zero data records; an entry with no advisory adds none |
| cQ7 | n | reader | B2 for OSV | No credential to check | B2: no form check for OSV |
| cQ9 | n | trust | `design.md` §2.9 | No field rule for the package list | Each field 1 to 128 bytes of `[A-Za-z0-9._+:/@-]` |
| dQ-05 | n | reader | `design.md` §2.14 | No prompt defines the choices | A `prompt` of at most 512 bytes, fixed before measuring |
| dQ-02, dK-4, dK-5 | n | test | `plan.md` Slices 10, 11 | Relative input paths break after `cd` or under `cargo test` | Both scripts resolve with `realpath` first |
| dQ-03, dQ-04, dK-1, dK-2 | n | test | `plan.md` Slice 10 | `questions` must equal `accepts.records`; `records` cap | Set together; 10.5 asserts both and `records` at most `QUESTION_CEILING` |
| dQ-06 | n | reader | `design.md` §2.14 | An id in two pairs | Summary lists each id once; counts per record |
| dQ-11 | n | test | `plan.md` Slice 11 Verify | Placeholders | Exact commands |
| bC6, cC6, dQ-12, dK-8 | n | test | `plan.md` Slices 4, 11 Verify | The awk check matched the preamble | Skips lines before the first slice heading |
| bQ4–bQ13, bC3, bC5 | n | reader | `plan.md` Slices 4 to 6 | Trailing newline; scalar count settled; body over 65,536; function name; bytes check step; two arguments; probe cleanup; full template in 4.1; responder URL; who picks the list; preamble order | Reader defaults adopted |
| aQ1–aQ10, aC2, aC4–aC8 | n | reader | `plan.md` Slices 1 to 3 | EFFECTS.md rows; corpus base; seventh key; Slice 2 status check; golden readers; Python ADR-008 path; outsider gate | Defaults adopted. The monitor's v5 golden reader (`contract_tests.rs:967`) calls `kvm_backend` without a `_kvm` name, so Slice 2 proves it in CI only. ADR-008 stands: the operator decides what may run, and the customer's authorisation is how the identity is bound |
| cQ3, cQ6, cQ8, cQ10–cQ12, cC5, cC7 | n | reader | `plan.md` Slices 7 to 9 | Stand-in beside the monitor; overall deadline; hard links; key-set condition; `v5_golden` parameter; replay of receipts; line shares; Outcome inputs | Defaults adopted |
| dQ-07–dQ-10, dK-3 | n | reader | `plan.md` Slices 10, 11 | List source; public log in Verify; backend; tampered-audit literal; search wording | Defaults adopted; Slice 11's own Verify may audit against the public log, which the developer runs with a network |

### Contradictions

| Item | Resolution |
|---|---|
| dK-3 (editor): prd S-09.1 "outcome search" against B7's single measuring run | B7 governs; the measuring run is the search's one step |

### Citations checked

| Citation | Holds |
|---|---|
| a `hyalos-os/audit/src/replay.rs:120`, `:226` | yes |
| a `hyalos-os/monitor/src/live_tests.rs:1532` `v5_guest` | yes |
| a `crates/xtask/src/hyalos.rs:29-30` | partly |
| a `hyalos-os/tasks/corpus/good/base` | no |
| b `hyalos-os/review/scope.toml:412` `serde_json` | no |
| b `hyalos-os/audit/tests/no_stand_in.rs:21` | yes |
| b `.github/workflows/ci.yml:301-302` | yes |
| b `hyalos-os/monitor/src/live.rs:355-364` | partly |
| c `hyalos-os/monitor/src/main.rs:809`, `:831` | yes |
| c `hyalos-os/monitor/src/live_tests.rs:1466-1470` | partly |
| c `hyalos-os/tasks/triage/sdk.py:44` | partly |
| c `hyalos-os/monitor/src/confine_tests.rs:574` | partly |
| d `hyalos-os/audit/src/contract.rs:162-173` | partly |
| d `hyalos-os/monitor/src/ledger.rs:71` | partly |
| d `hyalos-os/audit/src/replay.rs:505` | yes |
| d `docs/operations/provider-keys.md:18` | partly |

### Editor pass on the round's fixes

The Editor (default model, Agent tool, Explore) read this round's diff and spec edits: 11 findings, none blocking, all fixed as proposed: R11's layout (monitor and stand-in tool in a temporary directory); the test-name rule exempts Slice 10 and names the package; design's Deploy order matches the plan; B2 and 5.9 say `origin` never calls the lookup without the feature; Slice 11 cites attest's `credential` (`hyalos-os/attest/src/main.rs:181-198`) for the key file; the committed tests' child is `task-kernel audit`; the committed-tests block returns to the repository root; argv counts include the program name; the bytes loops skip `.d` files; §2.9 names the whole files as an input; the state diagram shows `no home` at preflight.

## Round 3 — 2026-11-30

Four new readers, each Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` with the pack copied in; every guard held. Every slice was read again. Reader a (Slices 1, 2, 3) checked 19 citations: 17 held, 2 partly. Reader b (Slices 4, 5, 6) checked 33: 30 held, 3 partly. Reader c (Slices 7, 8, 9) checked 32: 27 held, 5 partly. Reader d (Slices 10, 11) checked 24: 22 held, 2 partly. No reader found code in any fence.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| dQ1, dK2 | y | fact | `plan.md` Slice 11, S-10.3, Files; `design.md` §6 | The committed tests were to sit in the unit module `contract_evidence_tests.rs` and use `CARGO_BIN_EXE_task-kernel`, which Cargo sets only for integration tests | Design §6 and Slice 11: a new integration test `hyalos-os/monitor/tests/advisories_evidence.rs` running the built `task-kernel replay` and `audit`; a KVM leg follows `release_switches.rs:90-131`. Checklist line proposed for fact: F-next "A test that names a `CARGO_BIN_EXE_*` sits in an integration test." |
| cQ1 | y | test | `plan.md` Slice 8 | No contract, SDK or script sends kind 1, so the chat golden and stand-in runs cannot be built | Slice 8 adds a test-only chat task under `hyalos-os/monitor/tests/fixtures/chat/`: a contract granting `[1]`, its SDK generated by `generate.py` (`--check` passes), and a script that calls `task.chat.post` once, run on the MicroPython guest |
| dQ2, dK1 | y (re-classed by the author; the reader's default was right but the plan was wrong) | test | `plan.md` Slice 10, 10.4 | With 201 records, `questions` 201 passes `QUESTION_CEILING`, so the run fails `BadContract` before `InputLimit` | The measuring contract keeps `questions` at 200 whatever the input, so the negative run reaches the `accepts` gate |
| dK3 | n | editor | `plan.md` Slice 11 | `Check` runs `hyalos-verify` | Design §6 now says `Check::run`'s environment, applied to `task-kernel audit` |
| dK4 | n | trust | `design.md` B3; `docs/operations/verify-a-hyalos-record.md:62` | `operator.pub` committed with the evidence, though the doc asks for a separate channel | As `two-machines-slice5` does; the evidence README says the key must be confirmed by a separate channel |
| cQ2, cX1 | n | editor | ADR-011 against design §2.2 | One binding read, or the whole file | Design §2.2: the whole file is parsed; only the granted kind's binding is used and its credential opened. ADR-011 is accepted and unchanged |
| bQ6, cQ4 | n | trust | `design.md` A9 | Case of owner and repo in the receipt | A9: ASCII case-insensitive owner and repo, exact issue number |
| cQ14, cX5 | n | editor | `design.md` A8 | When the pairs count is checked | Right after the batch reply, before any `GET` |
| cQ3, cQ5–cQ9, cQ13 | n | reader | `plan.md` Slices 7 to 9 | Kind 1 before Slice 8; effective uid; `pre_exec` failure; `digest_contract_with` visibility; probe scripts; kind argument form; empty list | Defaults adopted (preflight refusal of kind 1 until Slice 8; effective uid from `/proc/self/status`; fail closed; `pub(crate)`; `live … 0`; usage line; malformed) |
| bX1 | n | editor | `plan.md` Slice 5 | Length rule labelled S-04.3 | Labelled S-04.2 (S-04.2.e3); S-04.3 is the non-UTF-8 rule |
| aQ4, aC1, aQ5, aQ6 | n | test | `plan.md` Slices 1 to 3 | Line stop rounding; unenforced counts; golden drift | Stop at 5 or more lines; counts checked with `test`; Slice 2 first regenerates both reports on the base commit |
| a, b, c, d other non-blocking | n | reader | various | Defaults offered | Adopted where the plan was silent; otherwise the pack stands |

### Contradictions

| Item | Resolution |
|---|---|
| bX2 (editor): design §2.14 `packages` chosen against the measured fetch, against Slice 4's choice | Slice 4's list is the one list; Slices 9 and 10 copy it; Slice 10's stop covers a fetch that no longer fits |
| cX2, bX3, cX3 (editor): S-07.1.e1 live Given in Slice 8; prd S-03.1 receipt wording | Split recorded; prd S-03.1 points to A9 |
| cX4 (trust): P6's mitigation covers only the curl probe | Known gaps says so; no slice exercises the real kind-0 tool |

### Citations checked

| Citation | Holds |
|---|---|
| a `hyalos-os/audit/src/report.rs:108` | yes |
| a `hyalos-os/verify/tests/cli.rs:203-260` | yes |
| b `hyalos-os/review/scope.toml:412-415` | yes |
| b `crates/xtask/src/hyalos.rs:34-35` | partly |
| c `hyalos-os/monitor/src/contract_tests.rs:58` | partly |
| c `hyalos-os/monitor/src/live_tests.rs:1111` | partly |
| d `hyalos-os/verify/tests/cli.rs:93-125` | partly |
| d `hyalos-os/attest/probes/one_process.sh:168-182` | partly |
| d `hyalos-os/audit/src/replay.rs:504-505` | yes |

### Editor pass on the round's fixes

The Editor (default model, Agent tool, Explore) read this round's diff: 9 findings, 2 blocking, all fixed. E1: Slice 8's grep for the retired kind-1 message now skips test files, and Slice 8 removes Slice 7's `connectors_7_8_monitor_…` test. E2: design B6 now covers an integration test's `machine_gate`. E3 to E9: Slice 11's child environment is cleared as `Check::run` does; the file is gated `#![cfg(feature = "test-trust")]`; `built_kernel`'s bytes go to a temporary file; the chat contract's `asks`, `questions`, `code` and `accepts` are stated and `V5_GOLDEN` gains its row; `connectors_8_3_monitor_…` sits in `generate.rs`; `connectors_10_6_…` says what it asserts; the round-3 count reads 3. The test-name rule again exempts Slice 10, and design §2.14's `packages` row points to Slice 4's list. DL10 was answered by the Facilitator: `patch-this-week` means severity moderate, read from the record's own field.

## Round 4 — 2026-11-30

Second cold-read run, first round. Four new readers, each Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` with the pack copied in; every guard held. Every slice was read. Reader a (Slices 1, 2, 3) checked 36 citations: 31 held, 5 partly. Reader b (Slices 4, 5, 6) checked 39: 36 held, 3 partly. Reader c (Slices 7, 8, 9) checked 36: 32 held, 4 partly. Reader d (Slices 10, 11) checked 45: 42 held, 3 partly. No reader found code in a fence; three again read `context.md` §4's commands as outside a Verify heading.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| dQ1, dC3 | y | test | `plan.md` Slice 11 Verify | `notary authorize` prints the identifier, and the probe refuses without a non-empty `$state/authorisation` (`one_process.sh:73`, `:89`) | The command writes `> "$state/authorisation"`, then checks it is non-empty |
| dQ2 | y | fact | `design.md` §6 S-10.3.e1 | Whether real log entries verify under `audit/tests/golden/log.pub` | They do: that file is the public log's own key; its SHA-256 equals the `logID` of the committed `evidence/ledger/*.rekor.json` entries (`chain.rs:310-312`, `check_entry`). Design §6 now says so. Checklist line proposed for fact: F-next "A test key named for real evidence is shown to be the real key, by its id." |
| bK2, bQ8 | y (re-classed by the author) | test | `plan.md` Slice 4 Verify | The probe wrote a one-query request, then required one query per list entry | The request is built from `packages` with `awk`, one query per line, in order |
| aQ1, aQ2, bQ2, aC8, bK4 | n (re-classed) | reader | `context.md` §4 | Commands outside a Verify heading | README "Fences in this pack" allows them, as in rounds 1 to 3 |
| bQ1, cS9-1 | n (re-classed) | reader | `plan.md` Slices 4, 9 | The declared list and OSV facts come from Slice 4 | Slice 4 is the developer's; Slice 9's first Stop condition waits for it |
| bK1 | n | editor | `plan.md` Slice 4 step 4 | Who chooses the list | The developer names it; an executor may propose one and use it once confirmed |
| bK6, bQ5 | n | fact | `plan.md` 5.1 | `serde_json` optional | Required: ureq 2.12.1's default features have no `json`; the `use` row is added |
| aC1, cK8 | n | editor | ADR-011 against design §2.2 | Whole bindings file or one line | ADR-013 (amends ADR-011): the whole file is parsed; only the granted binding is used. Accepted by the Facilitator for the developer |
| dQ3, dC1, dC2 | n | trust | `plan.md` 11.1 | Only the webhook was searched | The searches also run for `anthropic.key` and any `github.token` value (A15) |
| dQ4 | n | fact | `plan.md` Slice 10 | Private constants | Tests write 512, 4,092 and 16,777,216 as literals citing `contract.rs:28-30` |
| dQ5 | n | reader | `plan.md` 10.6 | Severity case | Compared ASCII case-insensitively |
| dQ9, dC7 | n | editor | `design.md` §2.1 | Does a stub run read bindings | Only a real run runs the bindings preflight |
| dC5 | n | editor | `plan.md` Test names | Slice 10 names | Slice 10's tests take the exact names its Verify lists |
| cS7-1, cK3 | n | trust | `design.md` A4 | A symlinked tool | `O_PATH | O_NOFOLLOW`; a symlink gets the not-installed message |
| cS8-1 | n | test | `plan.md` 8.3 | Chat contract's `accepts` | 0, 0, 0: the golden run has no data record |
| cS8-2, cK2 | n | test | `plan.md` Slice 8 | `V5_GOLDEN` loop | Three columns, each row naming its replies directory |
| cS9-4, cK6 | n | test | `plan.md` Slices 5, 6, 9 Verify | Binary loops could pass with no binary | Each loop names its binaries and prints `missing:` for an absent one |
| cK4 | n | editor | `design.md` §2.9 | `.pending` removal | Only a `.pending` this run created |
| aC2 | n | editor | prd Compatibility row | Report text changes | Same outcome; a v5 report gains one line |
| a, b, c, d other non-blocking | n | reader | various | Defaults offered | The pack's text stands, or the reader's default is right and needs no edit |

### Contradictions

| Item | Resolution |
|---|---|
| aC7 (editor): G5's connector against the live run's committed `fetched.input` | Deliberate (B7): the committed fetch is the connector's own output, so `accepts` and the live run share one input |
| aC10, bQ12 (editor): §2.8 scalars against R2 | Scalars stand; Slice 4's probe and its stop settle R2 |

### Citations checked

| Citation | Holds |
|---|---|
| a `hyalos-os/monitor/src/main.rs:781` | yes |
| a `hyalos-os/tasks/triage/sdk.py:44` | partly |
| b `hyalos-os/review/scope.toml:327-334`, `:336` | yes |
| b `crates/xtask/src/hyalos.rs:34-35` | partly |
| c `hyalos-os/monitor/src/live_tests.rs:938` | partly |
| c `hyalos-os/verify/tests/cli.rs:203` | yes |
| d `hyalos-os/attest/src/bin/notary.rs:492` | yes |
| d `hyalos-os/audit/src/chain.rs:445-458` | yes |
| d `hyalos-os/monitor/tests/audit_cli.rs:4`, `:99` | yes |

### Editor pass

The Editor checked this round's diff (Agent tool, model: haiku, Explore). E1 and E2 blocking, both fixed; E3 to E9 non-blocking, all adopted.

| Id | Blocking | Fix |
|---|---|---|
| E1 | y | Slice 11 Verify also searches for each `anthropic.key` and `github.token` value (11.1) |
| E2 | y | 7.2 says `O_PATH \| O_NOFOLLOW`, a symlink is refused, and a test covers it (A4) |
| E3 | n | Every `serde_json` mention states the `use` row as required |
| E4 | n | The case rule covers every severity meaning |
| E5 | n | A15 names the provider key |
| E6 | n | Slice 4 step 4: the developer confirms a proposed list before any OSV probe |
| E7 | n | §6 says the DER key bytes' SHA-256 is the `logID` |
| E8 | n | Citations gain their symbols |
| E9 | n | §2.2's Serves line names ADR-011 and ADR-013 |

## Round 5 — 2026-11-30

Second run, round 2. Three new readers, each Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` with the pack copied in; every guard held. Reader a (Slices 4, 5, 6) checked 30 citations: 25 held, 5 partly. Reader b (Slices 7, 8, 9) checked 30: 27 held, 3 partly. Reader c (Slices 10, 11) checked 34: 31 held, 3 partly. No reader found code in a fence.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| bS8-1, bC1 | y | fact | `plan.md` Slice 8 Contracts | The chat task asked no question, and the audit refuses a record with no attested answer (`answers.rs:206-207`, `audit.rs:137`) | The chat task asks one `bool` question, `ready`; `questions` 1; its `.attest` holds one presentation. Checklist line proposed for fact: F-next "A golden record the plan adds passes every check the audit runs, read in the audit's code." |
| cQ-01, cK-02 | y | fact | `plan.md` Slice 11 Contracts; `design.md` §6 | Whether the run's own `ledger/` holds the log replies | It does: the monitor writes `NNNNN.rekor.json` beside each link (`ledger.rs:113`, `Ledger::append`); both files say so. Proposed: names dQ2's line |
| aS4-a, aS6-a | n (re-classed) | reader | `plan.md` Slices 4, 6 | Developer inputs and sequencing | The pack already makes them the developer's (4.5) and Slice 6's stop condition waits on 4.1 |
| aK2, aS5-c | n | editor | `plan.md` S-04.4 | `id` rule | The design's 1 to 20 digits |
| aS5-a | n | reader | `plan.md` 5.13 | Panic exit | The hook calls `std::process::exit(1)` |
| aS4-e | n | test | `plan.md` Slice 4 Verify | `wc -l` undercounts | `grep -c ''` |
| aS4-f | n | test | `plan.md` Slices 4, 11 Verify | An empty pattern matches every file | Each pattern drops empty lines |
| aK1, bC2 | n | editor | `prd.md` S-03.1 | Receipt prefix only | Points to design A9's two forms |
| cQ-02, cK-03 | n | editor | `plan.md` 10.6 | What the model sees | Each question's text is the advisory id and severity only |
| cQ-03, cK-01 | n | editor | `design.md` §2.14 | Summary format | Design matches the plan's `patch-now ids:` line and de-duplicated ids |
| bS7-1, bC4 | n | editor | `plan.md` 7.3 | Root-owned bindings | Not accepted (A5) |
| bS7-2, bC5 | n | test | `plan.md` 7.7, Slice 7 Verify | Refusal tests without KVM | Each sets `HYALOS_KERNEL` to a readable stand-in file |
| bS7-3 | n | fact | `plan.md` 7.7 | `KINDS` is private | Made `pub` and re-exported |
| a, b, c other non-blocking | n | reader | various | Defaults offered | The pack's text stands, or the reader's default is right and needs no edit |

### Contradictions

| Item | Resolution |
|---|---|
| bC3 (editor): S-06.4 "only declared package data" against the `GET` by reply id | Stands: design §2.9 and A8 bound the id to the batch reply's form; the declared data is what leaves the host first |
| bC6, bC7, cK-04 (reader): amended ADRs' Decision text unchanged | By rule: accepted ADRs are not edited; their Status lines name ADR-012 and ADR-013 |

### Citations checked

| Citation | Holds |
|---|---|
| a `hyalos-os/monitor/src/live.rs:340-347` | yes |
| a `hyalos-os/review/scope.toml:336` | partly |
| b `hyalos-os/audit/src/answers.rs:206-207` | yes |
| b `hyalos-os/monitor/src/main.rs:730-741` | yes |
| c `hyalos-os/audit/src/chain.rs:310-312` | yes |
| c `hyalos-os/attest/src/bin/notary.rs:492` | yes |

### Editor pass

The Editor checked round 5's diff (Agent tool, model: haiku, Explore). E1 blocking, fixed; E2 to E7 non-blocking, all adopted.

| Id | Blocking | Fix |
|---|---|---|
| E1 | y | Slice 7's Modify list names `audit/src/contract.rs` and `audit/src/lib.rs` |
| E2 | n | Design §2.1 and §6 name the `HYALOS_KERNEL` stand-in |
| E3 | n | 8.2's test sets the same stand-in |
| E4 | n | 1.2's test sits in `hyalos-audit` |
| E5 | n | Slice 8 Verify counts `task.ask.ready` |
| E6 | n | The chat contract gives `returns` 4,096 |
| E7 | n | §6 cites `Ledger::append` and the full path |

## Round 6 — 2026-11-30

Second run, round 3. Three new readers, each Haiku (Agent tool, model: haiku, Explore), each in its own detached tree of `origin/main` with the pack copied in. Reader a (Slices 1, 4, 5) checked 32 citations: 26 held, 6 partly. Reader b (Slices 7, 8) checked 35: 33 held, 2 partly. Reader c (Slices 10, 11) checked 30: 26 held, 4 partly. No reader found code in a fence. No item is classed Blocking.

### Questions

| Id | Blocking | Role | File | Gap | Resolution |
|---|---|---|---|---|---|
| aQ1 | n (re-classed) | reader | `plan.md` Slice 4 | Developer inputs | Slice 4 is the developer's (4.5); the pack names each input |
| aC3, aQ10 | n | trust | `plan.md` 4.6, Slice 4 Verify | Provider key not searched | Both searches and 4.6 include `anthropic.key` (A15) |
| aC1 | n | reader | `scope.toml:272` | Row said to be excluded | It is a covered `use` row; the pack stands |
| bC1, bQ7-1 | n | editor | `plan.md` Slice 7 Outcome | Every live run reads bindings | Only a real run granting a kind (ADR-013) |
| bC2, bQ7-2 | n | editor | `plan.md` 7.7 | Usage before any file read | The checks sit at `main.rs:781`, before `load_backend` |
| bC4, bQ7-3 | n | fact | `plan.md` Slice 7 Pattern | `pre_exec` precedent | The runner makes the calls after exec; the tool's `pre_exec` is a plan addition, tested by outcome |
| bC3, bQ8-2 | n | test | `plan.md` Slice 8 Verify | Grep skipped test files | Greps every file |
| bQ8-1 | n | test | `plan.md` Slice 8 step 3 | Stand-in chat runs needed KVM | They run in process through `run_live` |
| bQ7-5 | n | editor | `plan.md` 7.8 | Where the 7_8 test sits | `live_tests.rs` |
| cQ4, cK6 | n | reader | `plan.md` Slice 11 setup | Notary stops at once | It makes its key first (`notary.rs:1300-1309`); the probe starts its own |
| cK3, cQ8 | n | fact | `plan.md` S-10.3 | `machine_gate` skip rule | Stated as `machine_gate` decides |
| cK4, cQ7 | n | fact | `plan.md` Slice 11 Contracts | `.ots` files | The ledger folder may hold them |
| cQ1, cK1 | n | editor | `plan.md` 10.3 | Input check order | First, before any build; no triage framing |
| cQ2, cK5 | n | fact | `plan.md` 10.6 | Prompt characters | The parser's set, cited |
| cK2 | n | editor | `plan.md` opening | "Only kind 1 runs against the real service" | Said of the effect tools |
| a, b, c other non-blocking | n | reader | various | Defaults offered | The pack's text stands, or the reader's default is right and needs no edit |

### Contradictions

| Item | Resolution |
|---|---|
| bC5 (reader): S-07.1.e1 live against Slice 8 golden | Design §6 splits it: golden in Slice 8, live in Slice 11 |
| bC6, bC7, bC8 (reader): wording of S-02.2, S-04.1, ADR-011 | The design's fuller rule governs; ADR-011's Status names ADR-013 |

### Citations checked

| Citation | Holds |
|---|---|
| a `hyalos-os/review/scope.toml:264`, `:272` | yes |
| a `hyalos-os/monitor/src/main.rs:721` | partly |
| b `hyalos-os/monitor/src/runner.rs:799-824` | partly |
| b `hyalos-os/audit/src/answers.rs:206-207` | yes |
| c `hyalos-os/monitor/tests/release_switches.rs:90-131` | partly |
| c `hyalos-os/monitor/src/ledger.rs:113` | yes |

### Editor pass

The Editor checked round 6's diff (Agent tool, model: haiku, Explore). E1 was blocking: one of round 6's own fixes had put `connectors_8_2_monitor_…` among the in-process runs, though 8.2 must pass through the `live` command's preflight. Fixed: Slice 8 step 3 now drives it through `live_command`. E2 to E8 non-blocking, all adopted: the 7_8 test's file named; the tool's `close_range` starts at 4 (A13); the real-service sentences name Slice 10's fetch; every credential match is rotated; design §6 states `machine_gate`'s rule; citations gain symbols; the `priority` prompt's meanings avoid `:` and `;`. No cold reader has read these last fixes.

## Result

**COLD READ PASSED** after round 6, the third round of the second run: none of round 6's readers raised a blocking item. The first run ended COLD READ BLOCKED after round 3; rounds 4 and 5 each had blocking items, all fixed. The Editor's check of round 6's fixes found one blocking slip in those fixes (E1) and it is fixed; no reader has read the Editor-pass fixes. Every developer-only item was answered by the Facilitator for the developer, who delegated planning checkpoints.
