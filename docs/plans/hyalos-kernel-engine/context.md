# Context — what exists today

Every citation below was checked on 2026-12-04 at commit `f11959f`. Preflight (README rule 2) means
re-checking the ones your slice touches. Line numbers drift: search for the symbol beside each one.

Every expected output below comes from reading the code, `CLAUDE.md` and CI's workflow. The two line
counts in §1 were confirmed by running `cargo xtask lines` at `f11959f`: `trusted core: 28594 / 30000
lines (95.3%)` and `hyalOS: 11141 / 12000 lines (92.8%)`.

## 1. Repository shape

**Two Cargo workspaces, one repository.**

- The main workspace is `core/*` and `crates/*` (`Cargo.toml:3`). It builds the `hyalos` binary, which is the engine and also, by launching itself, the broker (`CLAUDE.md:3`; `docs/adr/0002-one-binary-two-processes-sandboxes.md:11`).
- hyalOS is a separate workspace, `hyalos-os/`, with its own lockfile and `deny.toml`. Its members are `monitor`, `attest`, `attest-check`, `profile`, `audit`, `verify` and `connect`. `kernel-image` and `guest` are excluded and keep their own manifests (`hyalos-os/Cargo.toml:3`, `hyalos-os/Cargo.toml:6`; `CLAUDE.md:49`).
- The hyalOS monitor is the package `task-kernel` (`hyalos-os/monitor/Cargo.toml:2`). CI calls it as `-p task-kernel` (`.github/workflows/ci.yml:323`).
- No `core/` crate depends on a `hyalos-os/` crate. The engine reaches hyalOS only across a process boundary. Changing that needs a new ADR that amends ADR-0017 (`docs/plans/hyalos-kernel/decisions/ADR-001-hyalos-is-its-own-workspace-in-this-repository.md:34`; `docs/adr/0130-hyalos-os-is-its-own-workspace.md`, Decision).
- Dependency edges between `core/` crates are a table in `crates/xtask/src/main.rs:43` (`CORE`). `hyalos` may depend on types, log, policy, substrate, engine, broker and plugin. `hyalos-broker` and `hyalos-plugin` depend only on `hyalos-types`. A new crate or edge edits that table and the ADR (`CLAUDE.md:51`).
- `hyalos-types`, `hyalos-log`, `hyalos-policy` and `hyalos-engine` are deterministic. Their `clippy.toml` bans `SystemTime`, `Instant`, `HashMap`, `HashSet`, `RandomState` and `fs::read_dir` (`CLAUDE.md:52`; `core/engine/clippy.toml:8-17`). Spawning a process or reading the clock therefore lives in the `hyalos` crate, as the broker's launch does (`core/hyalos/src/launch.rs:154`, `BrokerProcess::launch_confined`).

**Line budgets.**

- The trusted core has a 30,000-line budget (`crates/xtask/src/main.rs:27`, `BUDGET`). `core_lines` (`crates/xtask/src/main.rs:379`) counts Rust under `core/*/src/` up to each file's first `#[cfg(test)]` line, skipping blanks and `//` lines (`count_rust`, `crates/xtask/src/main.rs:478`). It counts `.cedar` and `.cedarschema` files by the same rule (`count_cedar`, `crates/xtask/src/main.rs:492`).
- By that rule I recount 28,594 lines, which leaves 1,406. This matches the README Constraint (`docs/plans/hyalos-kernel-engine/README.md:29`). Per crate: types 3,683; log 1,247; policy 464; engine 3,236; broker 5,066; substrate 1,381; plugin 1,287; hyalos 12,230.
- Three parts have budgets of their own: `broker/src/model` 1,200, `hyalos/src/mcp` 1,000 and `plugin/src` 3,000 (`crates/xtask/src/main.rs:31-38`). Over its budget a part fails the check even when the total is under (`crates/xtask/src/main.rs:421`).
- hyalOS has its own budget of 12,000 (`crates/xtask/src/hyalos.rs:14`, ADR-0133). It counts Rust files outside `tests/` and `*_tests.rs` by the same `count_rust` rule (`crates/xtask/src/hyalos.rs:46`). I recount 11,141, which leaves 859. This matches the README Constraint. hyalOS lines do not count against the trusted core (`docs/adr/0130-hyalos-os-is-its-own-workspace.md:27`).
- `cargo xtask lines` prints `trusted core: {total} / 30000 lines (…%)` (`crates/xtask/src/main.rs:435`) and `hyalOS: {total} / 12000 lines (…%)` (`crates/xtask/src/hyalos.rs:251`).

**Conventions every slice meets** (`CLAUDE.md`).

- Fail closed. Echo nothing: a secret or tainted value never reaches `Debug`, an error message or a log line. Map it to a `ReasonCode` (`CLAUDE.md:25-26`, `CLAUDE.md:63`).
- A new or changed event payload bumps `SCHEMA_VERSION`, adds pinned payloads to `core/types/tests/schema.rs` and updates the owning ADR. A change to what the state keeps bumps the `StateImage` version (`CLAUDE.md:59`).
- A decision event is written only by its `Engine` method. `submit` refuses it raw, and the broker may not send it (`CLAUDE.md:60`).
- A new engine–broker message bumps the wire version (`CLAUDE.md:61`). Manifest bytes are pinned in `core/types/tests/manifest.rs` (`CLAUDE.md:62`).
- No MCP tool decides. A new MCP tool needs its thin-CLI command in the same change (`CLAUDE.md:21`; `core/hyalos/src/tools_cmd.rs:19`).
- A feature's ADR goes in as Proposed and is set to Accepted in the pull request's last commit. Never edit an Accepted ADR's Context, Decision or Consequences (`CLAUDE.md:12`). The last ADR is 0147, so the next free number is 0148 (`docs/adr/README.md:163`).
- Trusted-core and `hyalos-os/` paths need code-owner review (`.github/CODEOWNERS:10`, `.github/CODEOWNERS:13`).

**How the pieces this work touches fit together.**

- A v1 run is a task of jobs. `drive` writes `task.created`, runs each reader, planner or deterministic step as a job the broker answers, then runs the one actor in a sandbox, and writes `task.completed` (`core/hyalos/src/run_cmd/drive.rs:26`, `core/hyalos/src/run_cmd/drive.rs:136`, `core/hyalos/src/run_cmd/drive.rs:442`, `core/hyalos/src/run_cmd/drive.rs:352`).
- A hyalOS run is started by hand. The operator runs the monitor from `hyalos-os/`: `live <guest> <inputs> <record> <kind | none | stub <seed>>` (`hyalos-os/monitor/src/main.rs:723`, `LIVE_USAGE`). The inputs file is already framed. Record 0 is the contract. The monitor runs the guest on KVM when `HYALOS_KERNEL` names the kernel image (`hyalos-os/monitor/src/main.rs:743-750`).
- The monitor's helper processes are the machine runner, the `attest` tool (a TLS prover that talks to a notary), and the effect tool. The ledger's signing key (`ledger-key.pem`), the bindings file and `anthropic.key` live under the operator's `~/.config/hyalos-spike/`, not v1's `~/.config/hyalos`; the ledger directory itself is `ledger` in the current directory (`hyalos-os/monitor/src/ledger.rs:45`, `hyalos-os/monitor/src/main.rs:872`, `hyalos-os/monitor/src/bindings.rs:16`, `hyalos-os/attest/src/main.rs:174-179`, `core/hyalos/src/paths.rs:5-6`, `config_dir`).
- A hyalOS run's evidence is its record file, its attestation presentations and two links in a public log. The verifier and the audit read that public log and no v1 event log (`hyalos-os/audit/src/chain.rs:123`, `LogSource`; `hyalos-os/verify/src/main.rs:179`; `hyalos-os/RECORD.md:50-57`). A search of `hyalos-os/` for `events.db` and `hyalos_log` found no use of either.

**Out of scope, from the Brief, and what fixes each** (README `docs/plans/hyalos-kernel-engine/README.md:27`).

- Moving hyalOS into `core/`: ADR-001 (`docs/plans/hyalos-kernel/decisions/ADR-001-hyalos-is-its-own-workspace-in-this-repository.md:32-34`) and `CLAUDE.md:49`.
- Making hyalOS a `Substrate` driver: parent ADR-003 option 2, rejected (`docs/plans/hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md:25`).
- Building and test jobs stay on the microVM substrate: ADR-003 (`docs/plans/hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md:26`, `:31`).
- A connector catalogue and private task data: the parent Brief, Scope and Ruled out (`docs/plans/hyalos-kernel/README.md:52`, `:62`), and the connectors pack Out (`docs/plans/hyalos-kernel-connectors/README.md:41`).

## 2. What this work changes

Fate reads `open` on every row: this table was written before slicing and is not kept in step with it. `plan.md`'s Files lists are the record of which slice changes each file. The rows describe what exists, grouped by the areas the Brief names.

### 2.1 The adapter: the engine admits, starts, tracks and ends a hyalOS task as a step

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/src/run_cmd/drive.rs` | 26-136 (`drive`) | Before anything is written, it finds a ready substrate (`:62`, `choose`), loads the GitHub App (`:72`) and requires `provider.keys` to exist (`:73-79`). It then opens the engine and writes `task.created` (`:136`). | open |
| `core/hyalos/src/run_cmd/drive.rs` | 229-244 (`job_started`) | Writes `job.started` with the substrate name and attestation it is given and the credential tier `BrokerHeld` (`:239`). | open |
| `core/hyalos/src/run_cmd/drive.rs` | 248-283 (`end`, `end_values`) | Records how a job ended, with its typed values in the same write (`:260`). | open |
| `core/hyalos/src/run_cmd/drive.rs` | 348-360 (`complete`) | Writes `task.completed` when the last job did not end held. | open |
| `core/hyalos/src/run_cmd/drive.rs` | 442-464 (`workflow`) | Runs each typed step with `typed_step`, then the one actor with `actor_job`. | open |
| `core/hyalos/src/run_cmd/drive.rs` | 503-551 (`admit`) | Starts the broker on first use (`:514`) and sends `StartJob` with the signed manifest and a socket of the job's own. | open |
| `core/hyalos/src/run_cmd/step.rs` | 9-185 (`typed_step`) | Runs a reader, planner or deterministic step as a job "with no sandbox". It records `job.started`, mints a manifest (`:82`), has the broker answer (`:128`) and ends with values (`:152`). | open |
| `core/hyalos/src/run_cmd/step.rs` | 187-194 (`broker_substrate`, `no_sandbox`) | Such a job's substrate is named `broker` and its attestation is `Attestation::None("attestation.no_sandbox")`. | open |
| `core/hyalos/src/workflow_run.rs` | 69-98 (`Runnable::new`) | Runs only readers, planners and deterministic steps followed by exactly one actor. Any other shape is `workflow.not_runnable` (`:42`, `:74-79`). | open |
| `core/types/src/manifest.rs` | 41-55 (`Role`), 82-120 (`Manifest`) | `Role` is a closed set of four: reader, planner, actor, deterministic. A manifest holds repo, branch prefix, actions, egress hosts, tools, data flows, budget, deadline, approval, handles, result and closes. It has no task fields. | open |
| `core/types/src/workflow.rs` | 26 (`WORKFLOW_VERSION` = 2), 88-110 (`Step`) | A step has an id, a `Role`, reads, instructions, an optional plugin and an optional output. Version 2 added the deterministic step (ADR-0102). | open |
| `core/hyalos/src/run_cmd/mod.rs` | 127-157 (`Request`) | A run's request names a repo, issue text or number, base, image, harness, budget, minutes, skills and workflow. It has no hyalOS field. `request_digest` names the task (`core/hyalos/src/run_cmd/parse.rs:245`). | open |
| `core/hyalos/src/launch.rs` | 141-205 (`BrokerProcess`, `launch_confined`) | The engine's one example of starting a child process of its own. It only checks that Landlock is available (`:163-164`); the broker child confines itself after reading what it needs (`core/hyalos/src/confine.rs:1-4`). It passes `--sockets` and `--read` arguments (`:183-189`), clears the environment (`:197`) and puts the child in its own process group (`:203`). The child's channel is a Unix socket. | open |
| `core/substrate/src/lib.rs` | 32 (`Substrate`) | The sandbox driver trait: name, isolation, attestation, availability and start. hyalOS does not implement it (ADR-003). | kept |
| `core/substrate/src/spec.rs` | 34-60 (`SandboxSpec`) | A sandbox is asked for an image, a command, an environment, a broker socket, skills, a deadline, memory and a process limit. A hyalOS task has none of these (ADR-003, Context). | kept |
| `hyalos-os/monitor/src/main.rs` | 791-909 (`"live"` arm) | The monitor's whole run. It checks the usage (`:723`), the one-effect-kind rule (`:826`) and the expected kind (`:828-833`). It prepares the effect tool and credential (`:843-844`), checks the machine runner (`:848-850`) and opens the ledger in the current directory (`:872`). It prints `committed: link …` (`:897`), `ok: …` and `sent: …` (`:907`). | open |
| `hyalos-os/monitor/src/main.rs` | 1055-1083 (`main`) | A refusal prints `refused: <message>` on standard error and exits 1. Success exits 0. | open |

### 2.2 Policy admission of a signed contract

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/engine/src/mint.rs` | 139-200 (`mint_manifest`), 261-321 (`asks`) | Mints a signed manifest only after Cedar allows each capability the manifest names. These are its actions, tools, data flows and egress hosts. Each is a `PolicyRequest` judged at `:187`. Nothing in it reads a hyalOS contract. | open |
| `core/policy/src/shipped.rs` | 27-48 (`Action`), 62 (`DECISIONS`) | Thirteen actions, a closed set. A test holds the set equal to the schema's (`core/policy/tests/shipped.rs:114`). `DECISIONS` lists the one action no manifest names. | open |
| `core/policy/policies/schema.cedarschema` | 25-30 (`Facts`), 77 (`release_issue`) | The facts a request carries are `approved`, `subscription_token` and `writers_only`. Each action lists its principal, resource and context. | open |
| `core/policy/policies/baseline.cedar` | 27-34 | The baseline `forbid`s `release_issue` unless everyone who wrote the text can write to the repo, and forbids an irreversible action without an approval. An operator policy cannot remove the baseline (`:1-4`). Nothing in it concerns hyalOS: the outsider rule for a hyalOS program is new work (ADR-0147 `:61`). | open |
| `core/hyalos/src/github.rs` | 77-108 (`permissions_for`) | An exhaustive `match` on `Action`, with no wildcard. A new `Action` variant forces an arm here. | open |
| `core/engine/src/engine.rs` | 932-980 (`release_issue_by_policy`) | The nearest existing example of Cedar admitting a decision other than a capability. It asks `judge_request` with a typed request and writes `handle.released` by `Resolution::Policy` only on an allow. | kept |
| `core/engine/src/engine.rs` | 821-850 (`check_policy`, `approve_policy`), 1145 (`policies`) | The operator's Cedar document is a human decision recorded as `policy.approved`. `policies()` loads it over the shipped schema and baseline. | kept |
| `core/engine/src/approvals.rs` | 20-30 (`DECISIONS`) | Nine decision kinds whose operator signature the log check verifies. | open |
| `hyalos-os/audit/src/contract.rs` | 78-93 (`Contract`, `Contract::parse`), 32 (`KINDS`) | A contract is canonical bytes: asks, `may_touch`, questions, code, accepts and returns. Any other form parses to `None`. It carries no signature field. | kept |
| `hyalos-os/audit/src/record.rs` | 286-292 (`task_v5`, `current_task`) | A task's identity is a SHA-256 over the profile, guest hash and every input record. The contract is input record 0, so any changed byte is another identity (`hyalos-os/RECORD.md:46`). | kept |
| `hyalos-os/RECORD.md` | 61-70 | The customer's authorisation names one task identity and an attempt budget. The notary, not the engine, enforces it. | kept |
| `docs/adr/0147-the-hyalos-outsider-rule.md` | 29-61 | A task the operator did not write or sign waits for the operator. The task is its guest, contract, SDK and script. Who wrote its data records does not gate it. Its Consequences hand the engine pack the job of applying the rule in Cedar to "a signed contract" (`:61`). | kept |

### 2.3 The log event that links a record

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/types/src/event.rs` | 17 (`SCHEMA_VERSION` = 26), 48-61 (`SCHEMA`) | Version 26 is the latest. It added `plugin.index_accepted`. | open |
| `core/types/src/event.rs` | 170-413 (`Event`) | The closed set of 25 events. `JobStarted` carries task, substrate, credential tier and attestation (`:180`). `JobEnded` carries job, outcome and reason (`:189`). `JobValues` carries typed values (`:391`). | open |
| `core/types/src/event.rs` | 451 onwards (`kinds!`), 462 (`KINDS: [&str; 25]`) | One table of event kinds. The array length is written by hand. | open |
| `core/types/src/event.rs` | 500-525 (`may_come_from`), 531 (`decided_by`) | Every event except `gate.answered` is the engine's alone. A listing of every variant is required. | open |
| `core/types/src/event.rs` | 107-118 (`CredentialTier`), 120-131 (`JobOutcome`) | The only credential tier is `BrokerHeld` (plus `Unrecorded`). The comment says a credential outside the broker "would be its own, weaker tier". An outcome is succeeded, failed, deadline exceeded or held. | open |
| `core/types/src/snapshot.rs` | 43 (`STATE_VERSION` = 19), 48 (`StateImage`) | The state's image version. A change to what the state keeps bumps it (`CLAUDE.md:59`). | open |
| `core/engine/src/state.rs` | 682 (`SkillTrusted`), 887 and 1304 (`PluginIndexAccepted`) | The state's rules refuse an event and then apply it, for each event kind, in two places. | open |
| `core/engine/src/engine.rs` | 497 (`submit_checked`), 1080 (`accept_index`) | An `Engine` method per event kind. It is `submit_checked(at, Origin::Engine, Event::…)`. | open |
| `core/types/tests/schema.rs` | 716-728 (version 24), 768-780 (version 26), 806-807 | Each version pins one payload per new kind, and a table lists the version that added each kind. | open |
| `core/engine/tests/origin_and_time.rs`, `core/engine/tests/image_records.rs` | 316 and 423-427, 464; 160 and 184 | `origin_and_time.rs` loops over `Event::KINDS` (`:427`, `:464`) and needs an arm per kind (the `plugin.index_accepted` arm is `:316`). `image_records.rs` is a hand-written event list (`:160`) and a pinned state image (`every_shared_record_is_written_exactly_as_pinned`, `:184`); adding the new event to its list changes the pinned `last_seq` and `PINNED`. | open |
| `hyalos-os/RECORD.md` | 50-57 | A hyalOS run adds two links to the public log. The intent link holds the task and guest hash. The result link holds `outcome` (`ok` or `refused:<reason>`) and `transcript`, the SHA-256 of the salt then the transcript's compact JSON. | kept |
| `hyalos-os/audit/src/audit.rs` | 14-19 (`Verdict`), 21-40 (`check`) | The audit's verdict is passed with a report, refused or inconclusive. `live` does not produce one. The verifier exits 0, 1 or 2 (`hyalos-os/verify/src/main.rs:142-157`). | kept |

### 2.4 Credential handoff from v1's store to the monitor

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/src/paths.rs` | 22, 47 (`PROVIDER_KEYS_FILE`) | v1's provider keys are the file `provider.keys` in the config directory. Beside it are `engine.key` and `operator.key` (`:17`, `:19`). | open |
| `docs/adr/0038-model-calls-from-the-sandbox-and-the-provider-key-file.md` | 11 | The broker reads the key file itself, and the keys never pass through the engine or the channel. | kept |
| `core/hyalos/src/run_cmd/drive.rs` | 73-79, 514-522 | The engine only checks that `provider.keys` exists and passes its path to the broker. It never reads it. | open |
| `core/hyalos/src/launch.rs` | 154-205 | The broker is started with an empty environment and the key file's path as an argument. | open |
| `core/hyalos/src/github.rs` | 267 (`GitHubApp::load`), 336 (`mint`), 345 (`mint_for`) | The only other v1 credential the engine holds is the GitHub App key. It mints a per-job installation token for one repo, with the permissions the manifest's actions need. | open |
| `hyalos-os/monitor/src/bindings.rs` | 16, 68-90, 128-164 | Today's handoff. The operator's file `~/.config/hyalos-spike/bindings` binds each effect kind to a destination and a credential file path. `prepare` opens that one file, checks it with `fstat` and never reads it. | open |
| `hyalos-os/monitor/src/live.rs` | 200-224 (`hand_over`), 226-310 (`run_tool`), 409-433 (`effect`) | The monitor starts the kind's tool with the open credential on descriptor 3, an empty environment (`:414`), no core file and a 35-second limit (`:26`). | open |
| `hyalos-os/connect/src/lib.rs` | 55-76 (`credential`, `credential_at`) | The tool reads descriptor 3 as a regular file, trims one newline and accepts 1 to 4,096 ASCII graphic bytes. | open |
| `hyalos-os/connect/src/github.rs` | 78-99 (`send`) | Kind `0`'s tool posts one issue comment with `Authorization: Bearer <token>`. Any token the file holds is used. | open |
| `hyalos-os/monitor/src/main.rs` | 826, 843-844 | A live run grants at most one effect kind. It calls `not_dumpable` before it opens any credential. | open |

### 2.5 A credential inside the TLS prover, for attested model calls

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/attest/src/main.rs` | 174-179 (`home`), 181-199 (`credential`) | The `attest` tool opens `$HOME/.config/hyalos-spike/anthropic.key` itself. It takes the first non-blank line, the part after any `=`, and trims quotes. No descriptor and no argument carries it. | open |
| `hyalos-os/attest/src/main.rs` | 557 | It calls `pinned_credential` before sending. | open |
| `hyalos-os/attest/src/lib.rs` | 59 (`CREDENTIAL_LENGTHS` = [106, 108]), 483-494 (`pinned_credential`), 477-481 (`written_head`) | It refuses any credential beginning `sk-ant-api` and any length outside the set. `written_head` accepts only the bearer header shape. | open |
| `hyalos-os/attest/src/lib.rs` | 418-432 (`request`) | The request builder can write `x-api-key` for an `sk-ant-api` credential, or `Authorization: Bearer` with the OAuth beta header for any other. | open |
| `core/broker/src/model/anthropic.rs` | 27 | v1's Anthropic adapter sends the key in `x-api-key`. | kept |
| `docs/operations/provider-keys.md` | 18 | v1's documented key line is `anthropic.key = sk-ant-...`. | open |
| `docs/adr/0141-the-provider-credential-has-two-pinned-lengths.md` | 18-40 | Why the length is pinned: a longer hidden run could carry a header and body the verifier cannot see. | kept |
| `hyalos-os/monitor/src/live.rs` | 76-82 (`NOTARY_SETTINGS`), 93-110 (`Attest::from_env`), 351-401 (`infer`) | The monitor starts `attest ask` for each question. It passes five notary settings as environment variables and does not clear the rest (`:381`). | open |

### 2.6 What happens to the v1 coding workflow

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/hyalos/workflows/fix_issue.json` | 11, 23, 33 | The shipped workflow: reader `triage`, planner `plan`, actor `fix`. | open |
| `core/hyalos/src/workflow_run.rs` | 29-33 (`FIX_ISSUE`, `fix_issue`) | The workflow ships in the binary and `hyalos run --issue-number` runs it. | open |
| `core/hyalos/src/run_cmd/actor.rs` | 1-411 | The actor job: a sandbox on the chosen substrate, a minted forge token, and the broker's socket. | open |
| `core/hyalos/src/run_cmd/drive.rs` | 62, 570 (`choose`) | Every run picks a substrate before anything is written. | open |
| `core/hyalos/src/tools_cmd.rs` | 19-26 (`COMMANDS`), 34-48 (`DECISIONS`), 50-60 (`USAGE`) | The six MCP tools and their CLI twins. `start` takes `<owner/repo> <issue-number>` and the harness. | open |

### 2.7 The first joint use: v1's reader step

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `core/broker/src/reader.rs` | 46-110 (`run`) | A reader is one model call the broker makes with no tools. The broker reads the issue itself, sends the request through the job's `Relay` with the broker's provider key and returns typed values. `READER_OUTPUT_TOKENS` is 1,024 (`:23`). The call is plain TLS to the provider, not an attested session. | open |
| `core/hyalos/workflows/fix_issue.json` | 9-21 | The `triage` reader returns `kind` (5 choices), `size` (3 choices), `clear` (bool) and `has_repro` (bool). | open |
| `hyalos-os/tasks/triage/contract` | 1 | The hyalOS triage task asks one `classify` question per record, with the four choices bug, feature, security and other, and may touch kind `0`. | kept |
| `hyalos-os/monitor/src/inputs.rs` | 46 (`read_inputs`), 75 (`frame`) | A task's `read` serves records from a framed inputs file written before the run (`hyalos-os/ABI.md:16`, `:74`). | kept |
| `hyalos-os/connect/src/bin/` | `hyalos-source-osv.rs`, `hyalos-effect-github.rs`, `hyalos-effect-discord.rs` | The only source connector reads OSV advisories. There is none for a GitHub issue. | kept |
| `hyalos-os/evidence/fixtures/issues.tsv`, `.github/workflows/ci.yml` | `:323` | A fixture of issue lines that `frame --lines` turns into a framed inputs file in CI. | kept |

### 2.8 Where the kernel and monitor code lands, and the budget

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `crates/xtask/src/main.rs` | 43-70 (`CORE`), 379-448 (`core_lines`) | The edge table and the count. A new `core/` crate or edge is a change to this table. | open |
| `crates/xtask/src/hyalos.rs` | 14, 46, 251 | hyalOS's budget and its count. Raising it takes a new ADR (`:13`). | kept |
| `core/hyalos/src/` | 12,230 counted lines | The largest trusted-core crate. The binary's CLI, run loop, launch and MCP server are here. | open |

## 3. Shared mechanics to reuse

- A decision-or-admission method on `Engine` that asks Cedar and writes one event on allow: `core/engine/src/engine.rs:932` (`release_issue_by_policy`). The plain event writer is `submit_checked(at, Origin::Engine, Event::…)` at `core/engine/src/engine.rs:497`, used by `accept_index` at `core/engine/src/engine.rs:1080`.
- A typed Cedar question: `PolicyRequest` (`core/policy/src/shipped.rs:132`), `Policies::judge_request` (`core/policy/src/cedar.rs:129`) and `Engine::policies` (`core/engine/src/engine.rs:1145`). Only `Proceed` lets the request through (`core/policy/src/gate.rs:44`, `Outcome`), and only an on-time allow gives it (`CLAUDE.md:25`).
- Where an event is touched when one is added, taken from `plugin.index_accepted`, the last one added: variant (`core/types/src/event.rs:370-380`), `kinds!` row and `KINDS` length (`core/types/src/event.rs:451`, `kinds!`; `:462`, `KINDS`), `may_come_from` (`core/types/src/event.rs:500`), the version note (`core/types/src/event.rs:46`), the state's refuse and apply arms (`core/engine/src/state.rs:887`, `core/engine/src/state.rs:1304`), the `Engine` method (`core/engine/src/engine.rs:1080`), and the pinned payload and version row (`core/types/tests/schema.rs:768-807`). The all-kinds test is `core/engine/tests/origin_and_time.rs` (its loops over `Event::KINDS` at `:427` and `:464`, its arms from `:316`); the pinned state image is `core/engine/tests/image_records.rs:184`, with its event list at `:160`.
- A job with no sandbox, recorded in the log: `Run::typed_step` (`core/hyalos/src/run_cmd/step.rs:9`), `broker_substrate` and `no_sandbox` (`core/hyalos/src/run_cmd/step.rs:187-194`), `job_started` (`core/hyalos/src/run_cmd/drive.rs:229`), `end` and `end_values` (`core/hyalos/src/run_cmd/drive.rs:248`, `:260`).
- Failure as a short code, never free text: `Failure::new(code, why)` (`core/hyalos/src/run_cmd/mod.rs:405-410`), used throughout `core/hyalos/src/run_cmd/step.rs`.
- A step's whole signed-manifest path, used by every typed step: `Engine::mint_manifest` (`core/engine/src/mint.rs:139`), then `Run::admit` (`core/hyalos/src/run_cmd/drive.rs:503`). The manifest key is fresh per run (`core/hyalos/src/launch.rs:31`; `core/types/src/manifest.rs:303`).
- Starting a child process the engine owns: `BrokerProcess::launch_confined` (`core/hyalos/src/launch.rs:154`). It uses `env_clear` (`:197`) and its own process group (`:203`), and only checks that Landlock exists (`:163-164`); the child confines itself (`core/hyalos/src/confine.rs:1-4`). The monitor needs `HOME`, `HYALOS_KERNEL`, `HYALOS_ATTEST` and five notary variables from its environment today (`hyalos-os/monitor/src/main.rs:744`, `:836`, `:871`; `hyalos-os/monitor/src/live.rs:76-82`, `:94-104`), and starts each tool in a process group of its own (`hyalos-os/monitor/src/live.rs:249`), so one signal to the monitor's group does not reach its tools.
- Adding a step kind: ADR-0102 added `Role::Deterministic` and workflow version 2 (`core/types/src/manifest.rs:41-46`; `core/types/src/workflow.rs:24-26`; `docs/adr/0102-composing-skills-components-and-deterministic-steps.md`).
- Handing a credential to a child by descriptor: `hand_over` (`hyalos-os/monitor/src/live.rs:200`) and `run_tool` (`hyalos-os/monitor/src/live.rs:226`). The tool reads it with `credential` (`hyalos-os/connect/src/lib.rs:55`).
- The operator's effect bindings: file format and checks at `hyalos-os/monitor/src/bindings.rs:68-90` and `:128`. The kinds are in `hyalos-os/EFFECTS.md:1-12`.
- Tests that need KVM, Landlock or a core file skip without their variable unless CI sets it: `HYALOS_REQUIRE_KVM`, `_LANDLOCK`, `_CORE_FILE` (`CLAUDE.md:44`; `.github/workflows/ci.yml:294-298`). hyalOS test builds need `task-kernel/test-trust`, `hyalos-audit/test-trust`, `task-kernel/test-switches` and `hyalos-connect/test-switches` (`.github/workflows/ci.yml:294`). A stub `live` run still writes the operator's chain to the public log and asks for a timestamp (`docs/plans/hyalos-kernel-connectors/progress/slice-11.md:40`, `:115`).

## 4. How verification works here

What CI runs, taken from `CLAUDE.md:33-39` and `.github/workflows/ci.yml`:

One command per line:

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --locked -- -D warnings`
- `cargo test --workspace --locked`
- `cargo xtask layout`
- `cargo xtask lines`
- `cargo xtask docs`
- `cargo deny check`

- Each command exits 0 on a pass. The repo gives no other expected output for them. `cargo xtask lines` prints one `  part core/<part>: <n> / <budget>` line for each part budget, then `trusted core: <n> / 30000 lines (<p>%)` (not printed when a part is over budget, which fails first, `crates/xtask/src/main.rs:422-433`), one line per crate, and `hyalOS: <n> / 12000 lines (<p>%)` (`crates/xtask/src/main.rs:435`, `crates/xtask/src/hyalos.rs:251`). It exits 1 when either total passes its budget (`crates/xtask/src/main.rs:442`).
- CI splits the main workspace tests into `-p hyalos` and `--workspace --exclude hyalos` (`.github/workflows/ci.yml:136-139`). It sets `HYALOS_REQUIRE_CONTAINER`, `_GVISOR`, `_MICROVM`, `_GIT` and `_LANDLOCK` to 1 (`.github/workflows/ci.yml:171-175`). A skip is not a pass, so say which tests ran (`CLAUDE.md:44`).
- `cargo xtask hyalos-unsafe`, `review-scope`, `review-package` and `docs` run in the `lint` job (`.github/workflows/ci.yml:111`, `:116`, `:121`, `:123`). `docs` checks that `docs/security` cites code that exists, so a trusted-core change can break a security page.
- hyalOS has its own job. Its commands, from `.github/workflows/ci.yml:253-350`:

One command per line:

- `cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check`
- `cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches -- -D warnings`
- `cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings`
- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches`
- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches`
- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release`
- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile`

- That job runs with `HYALOS_REQUIRE_KVM`, `_LANDLOCK` and `_CORE_FILE` set to 1 (`.github/workflows/ci.yml:294-298`). A workstation without `/dev/kvm` skips the tests that reach the machine runner (`docs/plans/hyalos-kernel-connectors/README.md:141`).
- The monitor's own commands, for a behaviour that has no test: `frame`, `live`, `audit` and `replay` (`hyalos-os/monitor/src/main.rs:1001`, `:791`, `:911`, `:1002`). `replay` prints `replay identical` on success (`hyalos-os/monitor/src/main.rs:1002-1010`). `audit` prints the report and exits 0 on a pass. The verifier exits 0, 1 or 2 (`hyalos-os/verify/src/main.rs:142-157`).
- A run that spends real money or reaches the public log (`live` with a kind, or a stub run) needs the operator's own keys, a notary and the network. The connectors pack marked each such step as the developer's (`docs/plans/hyalos-kernel-connectors/README.md:131`; `docs/plans/hyalos-kernel-connectors/progress/slice-11.md`, "The developer's run").
- A log, event or schema change is proven by `core/types/tests/schema.rs` (a payload for the new version and a row in the version table, `:768-807`) the all-kinds test `core/engine/tests/origin_and_time.rs` (`:427`, `:464`) and the pinned state image in `core/engine/tests/image_records.rs:184`.

## 5. Glossary

| Term | Meaning |
|---|---|
| hyalOS | The kernel, monitor, notary, record format and verifier in `hyalos-os/`, a separate Cargo workspace (`CLAUDE.md:49`). |
| v1 | The existing Hyalos engine, broker and CLI in `core/` (`CLAUDE.md:3`). |
| trusted core | The code under `core/`, with a 30,000-line budget (`CLAUDE.md:48`). |
| engine | The trusted process that writes the signed event log, mints manifests and controls substrates (`docs/adr/0002-one-binary-two-processes-sandboxes.md:11`). |
| broker | The confined process, started by the engine, that holds provider keys and forge tokens and makes every model call (`docs/adr/0002-one-binary-two-processes-sandboxes.md:13`). |
| v1 task | A task in the event log, the run of one request. It is `task.created` to `task.completed`, and its identity is the sequence number of its first event (`core/hyalos/src/run_cmd/drive.rs:136`). |
| hyalOS task | A guest, contract, SDK and script that the monitor runs. Its identity is a hash of the profile, guest and inputs (`hyalos-os/audit/src/record.rs:286`; `docs/adr/0147-the-hyalos-outsider-rule.md:31-33`). |
| job | One `job.started` to `job.ended` pair inside a v1 task (`core/types/src/event.rs:180-194`). |
| step | One entry in a workflow with a `Role`; a reader, planner or deterministic step is a job the broker answers, and an actor runs in a sandbox (`core/types/src/workflow.rs:88`). |
| adapter | The small piece of engine-process code that parent ADR-003 says starts the monitor as its own process. It does not exist yet and does not implement `Substrate` (`docs/plans/hyalos-kernel/decisions/ADR-003-v1-is-the-control-plane-and-hyalos-runs-bounded-steps.md:32`). |
| manifest | The signed document of what one job may do (`core/types/src/manifest.rs:82`). |
| role | The closed set reader, planner, actor, deterministic (`core/types/src/manifest.rs:41`). |
| reader step | One model call the broker makes with no tools, returning typed values from an issue (`core/broker/src/reader.rs:1-8`). |
| substrate | A driver that starts a sandbox for a job: container, gVisor or microVM (`core/substrate/src/lib.rs:32`). |
| Cedar policy | The operator's policy document, checked over the shipped schema and baseline (`core/engine/src/engine.rs:1145`). |
| baseline | The shipped, un-removable Cedar `forbid` rules (`core/policy/policies/baseline.cedar:1-4`). |
| event, schema version | One entry of the closed signed log set, and the number `SCHEMA_VERSION` that new payloads bump (`core/types/src/event.rs:17`). |
| `provider.keys` | v1's provider key file in the config directory, read by the broker alone (`core/hyalos/src/paths.rs:22`). |
| monitor | The hyalOS program `task-kernel` that runs a guest and performs its calls. It is the trusted part of hyalOS (parent `docs/plans/hyalos-kernel/README.md`, Key insights, "The monitor is the new trusted part"). Its header comment at `hyalos-os/monitor/src/main.rs:1` still calls it "a throwaway spike"; that header is stale. |
| guest | The WebAssembly module whose whole interface is four host calls: read, infer, effect, return (`hyalos-os/ABI.md:74`). |
| kernel image | The bare-metal kernel the monitor boots on KVM to run a guest (`hyalos-os/monitor/src/main.rs:6-8`). |
| machine runner | The separate, confined process that owns a KVM run's machine (`hyalos-os/monitor/src/main.rs:9`; `docs/adr/0132-the-hyalos-machine-runner-is-confined.md`). |
| program | The guest, the contract (input record 0) and the contract's `code` records, without any data record (`hyalos-os/RECORD.md:22` names the contract and `code` records; leaving out the data records is pack ADR-002's and design C11's rule). It is what the operator signs. |
| program digest | The SHA-256 that names a program, over the tag `hyalos.program/1` and those bytes (design.md C11). It is new in this pack. |
| contract | Input record 0: the canonical bytes that list a task's questions, `may_touch` effect kinds, limits and accepted inputs (`hyalos-os/audit/src/contract.rs:78`). |
| framed inputs | The `hyalos.inputs/2` file the monitor reads, written before the run (`hyalos-os/monitor/src/inputs.rs:75`; `hyalos-os/connect/src/lib.rs:181`). |
| effect kind | The number a guest names in `effect`. `0` posts a GitHub issue comment and `1` posts a Discord message (`hyalos-os/audit/src/record.rs:17-18`; `hyalos-os/EFFECTS.md:1-12`). |
| binding | The operator's line that ties an effect kind to a destination and a credential file (`hyalos-os/monitor/src/bindings.rs:68`). |
| effect tool, source connector | A small program beside the monitor that makes one effect request from a credential on descriptor 3, or that writes the framed inputs before a run (`hyalos-os/connect/src/lib.rs:1-8`; `hyalos-os/connect/src/bin/`). |
| `attest` | The tool the monitor starts for each model question. It runs a TLS session with the notary's help and writes a presentation (`hyalos-os/attest/src/main.rs:1-17`). |
| notary | The program the customer runs that co-signs the provider's TLS session without seeing it (`hyalos-os/attest/src/main.rs:9-11`). |
| presentation | The proof of one exchange with the credential's bytes hidden (`hyalos-os/attest/src/main.rs:7`). |
| record, transcript | The record file a `live` run writes, with the guest's inputs, answers and effects; the transcript is its compact JSON (`hyalos-os/monitor/src/main.rs:819`; `hyalos-os/RECORD.md:57`). |
| link, public log | One signed entry (intent or result) in a public transparency log, holding only salted hashes (`hyalos-os/RECORD.md:50-57`; `hyalos-os/monitor/src/ledger.rs:1-8`). |
| authorisation | The customer's decision that one exact task identity may be attempted a fixed number of times (`hyalos-os/RECORD.md:61`). |
| audit, verdict | The offline check of a record against its links and presentations. Its verdict is passed, refused or inconclusive (`hyalos-os/audit/src/audit.rs:14-19`). |
| verifier | The customer's program `hyalos-verify`, which exits 0, 1 or 2 (`hyalos-os/verify/src/main.rs:1-3`, `:142-157`). |
| line budget | The count `cargo xtask lines` compares with 30,000 for the trusted core and 12,000 for hyalOS (`crates/xtask/src/main.rs:27`; `crates/xtask/src/hyalos.rs:14`). |
