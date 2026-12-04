# Slice 11 — The second job runs live on KVM, and its record replays and audits

| | |
|---|---|
| **Status** | done |
| **Issue** | #570 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`), for the committed tests, this file and the pack's closing; the live run is the developer's |
| **Live run** | the developer, on `bot1` (KVM), at checkout `997796e` |
| **Date** | 2026-12-04 |

## Preflight

Checked on the branch's base, `997796e`.

| Citation | Holds |
|---|---|
| The `replay` arm (`hyalos-os/monitor/src/main.rs:962`) | holds at `:1002`, the same code (Slices 7 and 8 added lines above it). With `HYALOS_KERNEL` unset, `load_backend` (`:743`) gives `Backend::Process` |
| The `audit` arm (`main.rs:871`) | holds at `:911`, the same code |
| `audit_inputs` (`main.rs:688-711`) | holds (doc comment from `:688`, `fn` at `:690`) |
| `Check` (`hyalos-os/verify/tests/cli.rs:93-125`) | holds at `:86-133` (`struct Check` `:86`, `Check::of` `:97`, `Check::run` `:113`): `env_clear`, `PATH`, `HOME=/nonexistent`, `HYALOS_TRUST_LOG_DIR`, `HYALOS_TRUST_LOG_KEY` at `audit/tests/golden/log.pub` |
| `CARGO_BIN_EXE_task-kernel` (`hyalos-os/monitor/tests/audit_cli.rs:99`) and `#![cfg(feature = "test-trust")]` (`:4`) | hold |
| `machine_gate` and `built_kernel` (`hyalos-os/monitor/tests/release_switches.rs:90-131`) | hold (`machine_gate` `:92`, its `HYALOS_REQUIRE_*` check `:100-101`, `built_kernel` `:111`); not used, see the backend choice |
| `public_key` (`hyalos-os/monitor/src/ledger.rs:71`), `Ledger::append` writing `NNNNN.rekor.json` (`:113`), `Ledger::timestamp` writing `NNNNN.ots` (`:149`) | hold |
| `one_process.sh`'s header (`hyalos-os/attest/probes/one_process.sh:9-13`) | holds |

No stop condition triggered. The contracts are unchanged; only line numbers moved.

## The developer's run

The developer ran plan.md's Slice 11 Verify blocks (setup, run, evidence) in order, through one script outside the repository that stops at the first step without its expected result, prints statuses and the probe's own output only, and makes every search print file names only. Before the measurement home exists, the script also makes Slice 10's stub `live` run (10.8), in throwaway directories.

**First attempt: stopped at the canary.** `canary check` printed `control before, the small body alone: 401` and `verdict: inconclusive, the control was not answered`: the provider rejected the key on `bot1`. The developer replaced the key. Nothing was authorised, posted or logged in that attempt. Its stub run also failed, `refused: cannot open the ledger`, see Discoveries.

**Second attempt: every step passed.**

| Step | Output |
|---|---|
| Builds | ok; `kernel` |
| 10.8 stub run | `committed: link 1 in the public log, Bitcoin timestamp requested: true` / `ok: 20 inputs, 17 inferences by stub, fuel 19586723` / `sent: ` / `exit 0` |
| Fresh measurement home (11.3) | `fresh` |
| Canary | a fresh pass, `exit 0`; the report's canary line: `forged body refused at 2026-12-04 06:44:59 UTC` |
| Task identity | `78d440b0072becf4bab1c968e478dc6e606aca6539450e5e31a78326ea27267e`, as Slice 10 predicted |
| Authorisation | `authorised` (`--attempts 1`) |
| `advisories.sh` | `HYALOS_TEST_ and HYALOS_TRUST_ variables: none set`; `tickets at start: spent 0 of 1`; `live: committed: link 1 in the public log, Bitcoin timestamp requested: true`; `live: ok: 20 inputs, 17 inferences by claude-haiku-5-5, fuel 17806949`; `live: sent: discord:1578302315373531137`; `live wall time: 45.08 s`; 17 `attest check` lines (`000` to `016.presentation`); `sessions: 17 attested, 0 refused, in one life of the serving process`; tickets `spent 1 of 1` |
| Evidence | `cmp` of `advisories.input`: no output; `cmp` of `operator.pub` with the probe's: no output; `replay identical` (on the KVM backend, `HYALOS_KERNEL` set); `audit exit 0`; the source-limit line once |
| 11.1 searches | no match (`clean`) |
| 11.2 | README written, each of the five sentences once |

### What the channel showed (S-10.2.e1)

As the developer saw it, the message body inside its code block:

```text
patch-now: 3
patch-this-week: 8
track: 6
patch-now ids:
GHSA-35jh-r3h4-6jhm
GHSA-r5fr-rjxr-66jc
GHSA-xvch-5gv4-984h
```

It is byte for byte the body the record holds (`effects[0].body_hex`, decoded), and agrees with the input's severities: 1 `CRITICAL` and 2 `HIGH`, 8 `MODERATE`, 6 none.

## Acceptance

### What ran locally, and what did not

This workstation crashes when a test boots a KVM machine, and `/dev/kvm` opens here, so a KVM test would run rather than skip. No `HYALOS_` variable was set. Before running `advisories_evidence`, its selected tests were listed (`-- --skip _kvm --list`: the three below) and each body was read: each runs `task-kernel` as a child with a cleared environment, so `HYALOS_KERNEL` is unset and the replay is on the process backend; none names `machine_gate`, `kvm_backend` or the runner.

Ran locally, from the repository root:

- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --features $fm --test advisories_evidence -- --skip _kvm --nocapture`: `test result: ok. 3 passed; 0 failed`. No line starts `skipped:`.
- `kvmgate`: no output.
- `cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check`: no output. Both clippy runs (with `$f` and without): no warning.
- At the root: `cargo fmt --all --check`; `cargo xtask layout` (`21 workspace crates`); `cargo xtask lines` (`hyalOS: 11141 / 12000 lines (92.8%)`, unchanged: the slice adds a test and evidence only); `cargo xtask docs` (`194 references in 3 pages`); `cargo xtask hyalos-unsafe` (`unsafe only in the 11 listed files`); `cargo xtask review-scope` (`51 rows agree with 3 lockfiles`); `cargo xtask review-package` (`7 sections, … 31 code references`). None of them reads `hyalos-os/evidence/`.
- The developer-side checks that need no credential, on the committed evidence: `cmp evidence/advisories/advisories.input tasks/advisories/fetched.input`: no output (SHA-256 `7d16f849…`, Slice 10's); `cmp` of `packages` with `tasks/advisories/packages`: no output; the source-limit line count: `1`; the README's five-sentence loop: no output; the S-10.4 plan grep: exit 0. A search of the evidence for `/home/`, `/var/tmp` and `webhooks`: no match.

Not run locally: the developer's blocks (they need the provider key, the webhook and KVM), and the CI part of Verify (the `ci.yml` run's conclusion and the three `... ok` lines), which this PR's CI run proves.

| ID | How it was shown |
|---|---|
| S-10.2, S-10.2.e1 | The developer's run: `live: sent: discord:1578302315373531137`; the summary in the channel (above); the record committed under `hyalos-os/evidence/advisories/`. Its inputs are the committed `fetched.input`: `cmp` no output, on `bot1` and again here |
| S-10.3, S-10.3.e1 | The developer's `replay identical` and `audit exit 0` (the networked audit, whose report is committed). The three committed tests in `hyalos-os/monitor/tests/advisories_evidence.rs`, offline: `connectors_s_10_3_e1_monitor_untampered_audit_passes_offline` (the audit succeeds, and its report equals the committed `live.record.report` with `the public log's` read as `the stand-in log's` and the stand-in's marking line second; the record also replays to `replay identical`); `connectors_s_10_3_e1_monitor_tampered_replay_is_replay_diverged` (the first body byte, `p`, changed to `P`: `refused: ReplayDiverged`, no standard output); `connectors_s_10_3_e1_monitor_tampered_audit_fails` (the same change: the literal below, no standard output) |
| S-07.1, S-07.1.e1 (live side) | The committed report holds `not proven: the record does not show that its inputs came from their source, or that its effect was delivered` once: `grep -cxF` gives `1`, and the untampered test asserts it once in the offline report |
| S-10.4 (live side) | Every step needing the webhook, the provider key or the notary is in the developer's blocks of plan.md's Verify, which the developer ran; the plan grep (`discord.webhook`, `github.token`, `anthropic.key` only in Slices 4 and 11): exit 0 |
| 11.1 | The developer's searches over the evidence, the probe's output directory, the probe's saved output and the stub run's output, for the whole webhook URL, its id segment, its token segment and each value of the measurement home's `anthropic.key` (no `github.token` on `bot1`): no match, `clean` |
| 11.2 | The five-sentence loop: no output, on `bot1` and here |
| 11.3 | `fresh`, before the setup |

### The S-10.3.e1 backend choice

**The process backend; no leg ends `_kvm`.** The live record was made on KVM, but `replay` runs on whatever `load_backend` gives, which is `Backend::Process` when `HYALOS_KERNEL` is unset (`main.rs`, `load_backend`), and the audit always replays in its own process. A record made on either backend replays on both, which is the record's design (the golden version 5 triage record is audited the same way by `connectors_s_07_1_e2_…`). The committed tests clear the child's environment, so they never reach a kernel file, the machine runner or `/dev/kvm`, and all three run on the workstation and in CI.

### The tampered audit's literal

```text
refused: this record is not in the chain
```

The audit refuses at the chain (`audit/src/chain.rs`, the `holders` match): no result link's `transcript` is the changed record's commitment (the SHA-256 of the salt and the record), so no link holds the record.

## 10.8: Slice 10's stub run

Slice 10 left its stub `live` run (10.8) to the developer, since it posts a public Rekor entry. The developer made it on `bot1` before the measurement home existed, on the process backend (`HYALOS_KERNEL` unset), from a throwaway directory with a throwaway home, both removed afterwards:

```text
committed: link 1 in the public log, Bitcoin timestamp requested: true
ok: 20 inputs, 17 inferences by stub, fuel 19586723
sent: 
exit 0
```

That is 10.8's expected output: 20 inputs, 17 inferences, and `sent: ` with an empty receipt, since a stub run records the effect without performing it. It posted two links of a throwaway key to the public log and sent nothing to Discord. The first attempt's stub run failed, see Discoveries.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify: the developer's blocks run in one shell, pasted | They ran through one script outside the repository, which runs the same commands in the same order, stops at the first step without its expected result, and adds the 10.8 stub run before the setup | One unattended pass on `bot1`, printing statuses and file names only | n |
| Suggested path 4: the developer writes `evidence/advisories/README.md` | The script wrote it: the opening paragraph and the file table are the executor's draft, the five sentences are fixed | The developer approved the draft by running it | n |
| S-10.4's plan grep is part of the developer's Verify | Run by the executor here; exit 0 | It reads only `plan.md` | n |
| 11.1 searches the evidence, the probe's output directory and its saved output | The stub run's output was searched as well | It is a saved output of this slice's script | n |
| Line citations: `main.rs:962`, `:871`; `cli.rs:93-125` | `:1002`, `:911`; `:86-133` | Slices 7 and 8 added lines above them | n |

## Decisions

- `hyalos-verify`'s differential tests pin how many presentations and log replies are committed under `evidence/`. The new evidence adds 17 presentations and 2 log replies, so this PR moves those counts from 171 to 188 and from 400 to 402 (`verify/tests/differential.rs`). The first CI run failed on the old counts, and the whole `hyalos-verify` package passes locally with the new ones. The plan's Files list did not name this file.
- **The tampered byte.** The first byte of the one effect's body, `p` (`0x70`) of `patch-now`, becomes `P` (`0x50`); every other field is as recorded. The tampered record is written to a scratch directory with copies of the salt and the presentations, so the audit fails on the change and not on a missing file.
- **The untampered audit checks more than success.** It compares the offline report with the committed networked one, line for line, after the stand-in's two wording differences (`the public log's` becomes `the stand-in log's` on the two `proven:` lines that name the log; `test trust settings: the log here is a stand-in` is the second line). So the committed report is shown to be the record's, offline.
- **The untampered test also replays** the record (`replay identical`), the control for the tampered replay.
- **The evidence files** keep the developer's bytes. Git records them as mode 0644; they were 0600 on disk.

## Discoveries

- **A stub run's home needs `.config/hyalos-spike`.** `Ledger::open` (`ledger.rs:44`) makes `ledger-key.pem` in `$HOME/.config/hyalos-spike/` but creates only the links directory, so a run with a fresh, empty `HOME` is refused `cannot open the ledger`. Plan 10.8's command (`HOME="$(mktemp -d)"`) has the same gap; the developer's script now runs `mkdir -p "$stubhome/.config/hyalos-spike"` first. The measured setup was not affected: its Verify makes the directory.
- **A rejected provider key stops at the canary, before anything is spent.** The first attempt's `401` control made the verdict `inconclusive`, so no authorisation, ticket, link or message was used. Probing the key with the canary before authorising is what kept the second attempt's one ticket.
- **Offline audit of real links works.** The committed `NNNNN.rekor.json` replies verify under `audit/tests/golden/log.pub`, so a live run's links serve as their own stand-in log; no separate log is needed for a committed live record.
- **The live summary** is 116 bytes, far under the 1,800-character limit, as Slice 10 predicted. The live run used 17,806,949 fuel and the stub run 19,586,723: the stub's answers take other paths through the script.
