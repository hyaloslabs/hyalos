# Hyalos

Clean-room Rust rewrite of hivrr: one `hyalos` binary (engine and broker) that runs coding agents in sandboxes holding no secrets, with every decision in a signed, hash-chained event log. Spike rigs under `spikes/` are not part of the workspace and not trusted core. hyalOS is a separate Cargo workspace in `hyalos-os/` (ADR-0130).

This file holds the rules. The design is in the ADRs: start at [`docs/adr/README.md`](docs/adr/README.md) and read the ADRs for the code you touch (the map below). Operator procedures are in `docs/operations/`.

## Documentation rules (see docs/README.md)

- Intent and scope: `docs/prd/`. Never put status there.
- Decisions: `docs/adr/NNNN-title.md`, one per file, from `0000-template.md`. Add new rows to `docs/adr/README.md`.
- Never edit Context, Decision or Consequences of an **Accepted** ADR. Write a new ADR that supersedes it and change only the old one's Status line. **Proposed** ADRs may be edited.
- A feature's ADR goes in with the feature as Proposed, may change in review, and is set to Accepted (Status line and README row) in that pull request's last commit before it merges. Superseding one also changes the old ADR's Status line and row in the same commit.
- Status lives in GitHub issues (epics as parent issues, milestones M1 to M4), not in this repo. `docs/planning/` is working material only.
- A change that a rule below names (a new tool, event, wire message, schema version) updates the ADR that owns it, or adds one.

## Two principals (ADR-0010, ADR-0070)

The driving agent and the operator are different principals, and an agent working on this repository is held to the same split:
- Never read, print or ask for a secret: `engine.key`, `operator.key`, `provider.keys`, `github-app.pem`, the operator's passphrase, an agent credential.
- Never run a decision: `hyalos approve`, `cancel`, `release`, `merge`, `policy approve`, `agent issue|revoke`, `plugin install`, `plugin policy set`, `os sign|revoke`, `run --release-issue`. Nor tag a release (`.github/scripts/tag-release.sh`, or pushing a `v*` or `verifier-v*` tag, ADR-0111, ADR-0131). The operator runs them in a terminal of their own (`tools_cmd::DECISIONS`).
- No MCP tool decides. A new MCP tool needs its thin-CLI command in the same change (`tools_cmd::COMMANDS`, ADR-0075).

## Rules for the code

- **Fail closed.** Every gate and check proceeds only on an on-time allow. An error, a timeout or anything it cannot read is `unknown` (the engine holds) or a refusal, never allow (ADR-0009, ADR-0020).
- **Echo nothing.** A secret or a tainted value never reaches `Debug`, an error message, a log line, or a reply to the sandbox or the agent. Map it to a `ReasonCode`.

## Before pushing

Run what CI runs (the toolchain is pinned in `rust-toolchain.toml`):

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask layout
cargo xtask lines
cargo xtask docs        # the security pages' code and test references resolve
cargo deny check        # if cargo-deny is installed; CI's dependency audit
```

A pull request that changes only `docs/`, `spikes/`, Markdown under `skills/` or Markdown at the root skips the test, simulation, spec, audit, conformance and proof jobs and still reports its required checks (`changes` job in `ci.yml`). `lint`, which runs `cargo xtask docs`, runs on every pull request (ADR-0119).

Tests that need a tool skip without it unless CI's variable is set: `HYALOS_REQUIRE_CONTAINER`, `_GIT`, `_GVISOR`, `_MICROVM`, `_SANDBOX_IMAGE`, `_CVC5`, `_MCP_CONFORMANCE`, `_LANDLOCK`, `_KVM`, `_CORE_FILE`, `_PUBLIC_LOG`. A skip is not a pass; say which ran.

## Code layout (ADR-0017)

- `core/` is the trusted core: everything that runs in the engine or broker process, the CLI included. It has a 30,000-line budget, and parts have their own in `PART_BUDGETS` (`crates/xtask`). Trusted-core paths need code-owner review (`.github/CODEOWNERS`).
- `hyalos-os/` is its own workspace, with its own lockfile and `deny.toml`. Nothing in `core/` depends on it (ADR-0130).
- `crates/` holds the rest: checks, the simulator, test kits, sandbox tools. It is not counted, and `core/` uses it only as dev-dependencies, so none of it is in the binary.
- Dependency edges are a table in `crates/xtask`: only the engine and the `hyalos` crate (the engine process) depend on `hyalos-log`; the broker never depends on the engine, log or substrate crates; the engine never depends on the broker; only the `hyalos` crate depends on the plugin runtime (`hyalos-plugin`), which depends only on `hyalos-types` (ADR-0086). A new `core/` crate or edge edits that table and the ADR.
- `hyalos-types`, `hyalos-log`, `hyalos-policy` and `hyalos-engine` are deterministic (ADR-0013). Time comes from `hyalos_types::Clock` and randomness from `hyalos_types::Entropy`. Their `clippy.toml` bans `SystemTime`, `Instant`, `HashMap`, `HashSet`, `RandomState` and `fs::read_dir`, and any external dependency needs an entry in `EXTERNAL_ALLOWED`.
- `cedar-policy` turns on `serde_json`'s `preserve_order` for the whole build, so nothing may rely on a `serde_json` map's key order. It is pinned `=4.14.1` to match `cedar-policy-symcc`.
- Licences and advisories are `deny.toml`'s; a new dependency may need an entry there.

## Changing what is stored or sent

These are pinned by tests. A change to one bumps its version (except where noted) and updates the ADR that owns it, or adds one:
- **Events** (ADR-0019, ADR-0023): the closed `hyalos_types::Event` set. A new or changed payload bumps `SCHEMA_VERSION`, adds the version's pinned payloads to `core/types/tests/schema.rs` and its upcast steps. The log is never rewritten. A change to what the state keeps bumps the `StateImage` version (ADR-0026).
- **Decisions** (ADR-0025, ADR-0070): `hold.resolved`, `task.cancelled`, `policy.approved`, `handle.released`, `agent.issued|revoked`, `merge.approved`, `plugin.installed` (a human's, or policy's within the install policy), `plugin.policy_set` and `program.decided` (ADR-0148) are written only by their `Engine` method, signed by the operator's key for a human; `submit` refuses them raw and the broker may not send them.
- **The engine–broker channel** (ADR-0035): the closed `hyalos_types::wire` set. A new message bumps the wire version.
- **The manifest** (ADR-0031): pinned bytes and signature in `core/types/tests/manifest.rs`. A new optional field left out of the signed bytes when empty needs no version bump, since older manifests sign the same; anything else bumps the manifest version.
- **Reasons** are `ReasonCode`s, never free text. Forge and model text are tainted types with no `as_str` (ADR-0047, ADR-0059); never add a way out.

## Where things are

| Code | What | ADRs |
| --- | --- | --- |
| `core/types` | Events, schema, manifest, capabilities, wire, provenance, prompts, workflows, results, plugin grants, approvals, merges | 0019, 0023, 0024, 0031, 0035, 0043, 0045, 0047, 0057, 0059, 0060, 0063, 0064, 0066, 0068, 0070, 0071, 0079, 0083, 0085, 0088, 0089, 0090, 0091, 0092, 0097, 0098, 0102, 0103, 0106, 0113, 0114, 0125, 0126, 0127, 0128, 0148, 0155, 0159 |
| `core/log` | The signed SQLite log, compaction, pruning, backup | 0018, 0021, 0026, 0027, 0028, 0126 |
| `core/policy` | Cedar, the shipped baseline and schema, gates, the `run_program` action and its baseline rule | 0008, 0009, 0020, 0033, 0085, 0103, 0126, 0149 |
| `core/engine` | State, holds, cancels, compaction and audit, the policy store, minting, handles, agents, several writers, learnings, drafts, admitting a hyalOS program | 0013, 0024, 0025, 0026, 0027, 0028, 0029, 0031, 0034, 0047, 0055, 0063, 0066, 0068, 0069, 0070, 0071, 0083, 0085, 0089, 0091, 0092, 0097, 0098, 0103, 0112, 0113, 0114, 0125, 0126, 0127, 0128, 0148, 0149, 0155, 0157, 0159, 0160 |
| `core/broker` | Channel, model relay and TLS, egress, git proxy, forge, content gates, readers, handles, results, merge, request-body limits | 0035, 0037, 0038, 0039, 0042, 0046, 0047, 0048, 0051, 0054, 0055, 0061, 0063, 0064, 0065, 0071, 0079, 0083, 0085, 0102, 0103, 0106, 0116, 0117, 0120, 0122, 0123, 0126 |
| `core/substrate` | Containers, gVisor, Firecracker, choosing one, attestation | 0032, 0041, 0043, 0056, 0057, 0058, 0089, 0126 |
| `core/plugin` | The plugin runtime: the Wasmtime host, install, Sigstore verification, the trusted-root snapshot, the revocation list, update checks, the reference skill the marketplace pins (part budget 3,000) | 0006, 0007, 0086, 0087, 0089, 0090, 0093, 0094, 0097, 0098, 0099, 0101, 0102, 0126, 0127, 0128 |
| `core/hyalos` | The binary: keys, log commands, the broker process, its channel and its confinement, doctor, GitHub App, `hyalos run`, the fix-issue workflow, MCP server and its learnings, drafting skills from runs and trusting them after replay, operator commands and merge, thin CLI, setup, the capability diff, hyalOS's settings file, the install directory it starts hyalOS binaries from, the ledger commands and the credentials a hyalOS step is handed by descriptor from v1's store | 0018, 0021, 0022, 0026–0028, 0030, 0035, 0038, 0043, 0044, 0045, 0050, 0052, 0053, 0058, 0062, 0063, 0067–0075, 0078, 0080, 0081, 0082, 0083, 0084, 0088, 0089, 0090, 0091, 0092, 0093, 0097, 0098, 0099, 0101, 0102, 0103, 0106, 0112, 0113, 0114, 0118, 0121, 0126, 0127, 0128, 0148, 0149, 0150, 0151, 0155, 0156, 0157, 0158, 0160 |
| `.github/workflows/ci.yml` | CI's jobs, their time budget, the required check that gathers them, build caching and the specialised jobs run by path; where hyalOS's review-scope and advisory checks run | 0104, 0105, 0108, 0119, 0124, 0135 |
| `.github/workflows/release.yml`, `.github/scripts/release-evidence.sh`, `.github/scripts/tag-release.sh` | A release: the evidence its commit needs, the operator's tag, the static binary, the image by digest, provenance, the complete job it runs before publishing, the red-team reach it must record | 0081, 0107, 0110, 0111 |
| `.github/workflows/release-verifier.yml`, `.github/scripts/build-verifier.sh`, `.github/scripts/check-verifier-rebuild.sh` | A verifier release: its evidence, the reproducible static build, its check in CI, provenance | 0111, 0131 |
| `site/setup`, `.github/workflows/pages.yml` | The setup page that creates the GitHub App from a manifest, and the marketplace settings check's App page | 0084, 0096 |
| `hyalos-os/` | hyalOS: the monitor, its confined machine runner, `attest`, the kernel image, the guest and their evidence, tested by CI's `hyalos-os` job; its line budget and the files that may use `unsafe`; the execution profiles and which `wasmi` replays each; the review scope of its third-party components and the pin policy for TLSNotary, and the package an independent reviewer starts from (`hyalos-os/review/`), and the daily advisory job (`.github/workflows/hyalos-advisories.yml`); the task contract a version 5 run reads as its input record 0 (`hyalos-os/tasks/`) and record version 5, which every build reads and new runs write since `hyalos.abi/2` is pinned; that no build knows a `hyalos.spike/` profile, the Python guest spike's rig being removed; the framed inputs file, the `frame` command and the pinned `hyalos.abi/2` section; the provider credential's pinned lengths; how an `int` range is sent; that a guest is a binary module on every backend; that the machine runner leaves no core dump; that the MicroPython guest checks UTF-8 natively and strictly, and the triage contract's `accepts` limits measured over ASCII and non-ASCII fills; the `ledger-init` and `ledger-public` commands the engine's setup starts; the link's first line, which carries the run's intent link so the notary refuses a run whose task is not the authorised one; the request shapes that fit in the hidden bytes, which the operator's probe sends; the notary's `--existing` start, which makes no key or sequences file, and the customer's systemd units that run it and the canary check (`hyalos-os/notary/systemd/`) | 0130, 0132, 0133, 0134, 0135, 0138, 0141, 0142, 0143, 0144, 0145, 0146, 0150, 0152, 0161, 0162 |
| `preview/` | The preview's release set, built and checked locally since no hyalOS program has a release: `build.py stage` builds it from a clean checkout and writes its inventory, `build.py check` compares a copy with that inventory; `readiness.py`, the operator's read-only gate: `check` before a first task, `upgrade` before switching an existing install, `chain` for the ledger's link inventory; `hermes/profile.yaml`, the Hermes Agent profile that offers its model start, status and result only, and `hermes_check.py`, its check: `profile`, `probe` for the version, the MCP SDK and the tools `hermes mcp test` found, `absent` for the dummy-identifier scan; `trials.py`, the controlled series: `compare` for one attempt's evidence, `reconcile`, `score` for the streak and M1/M2, `publish`, `altered` for the altered-copy audit, `bounds` for fresh inputs against the contract's limits; `test_build.py`, `test_readiness.py`, `test_hermes.py` and `test_trials.py` run in CI's lint job | 0073, 0111, 0131 |
| `crates/xtask` | `layout` and `lines`, with hyalOS's own budget; `hyalos-unsafe`, hyalOS's list of files that may use `unsafe`; `docs`, the check that `docs/security` cites code that exists; `review-scope` and `advisories`, hyalOS's review scope against its lockfiles and its upstreams' advisories; `review-package`, the check that the review package stands alone and claims no review; the release gate's check on the workflows | 0017, 0111, 0133, 0135 |
| `crates/sim`, `crates/world` | Deterministic simulation, the simulated world, fault schedules the `sim` sweep, and the spec's invariants on every run | 0013, 0036, 0104, 0108 |
| `spec/Job.tla`, `.github/scripts/check-spec.sh` | The job state machine's TLA+ spec, its invariants and mutants, and the model check | 0013, 0108 |
| `crates/substrate-contract`, `crates/vm-init` | The contract every substrate passes, its generated half; the microVM's init | 0032, 0041, 0056, 0058, 0109 |
| `crates/props`, `crates/broker-contract`, `crates/plugin-contract` | The property runner on seeded streams; the broker's and the plugin host's property-based contract suites | 0013, 0109 |
| `crates/sandbox-tools`, `images/sandbox` | The sandbox image and the tools in it | 0016, 0040, 0049, 0064, 0089 |
| `crates/policy-proof` | Symbolic proofs of the baseline (cvc5) | 0033, 0149 |
| `crates/mcp-conformance` | The pinned MCP conformance suite | 0067, 0069 |
| `crates/redteam` | The red-team corpus, and its reach recorded per release | 0065, 0110 |
| `crates/sigstore-testkit` | A Sigstore of the tests' own, to sign releases an install verifies | 0093 |
| `hyaloslabs/marketplace` (its own repository) | The skills, their release pipeline, its workflow rules, the evidence every release must pass, the trusted-root snapshot and revocation list it signs and the check on its settings | 0007, 0090, 0094, 0095, 0096, 0097, 0098, 0100, 0128 |
| `skills/set-up-hyalos` | The setup skill (`.claude/skills/set-up-hyalos` links to it; edit this one) | 0078, 0080 |

The image builds from the repository root and must name its target: `--target sandbox -t hyalos-sandbox:latest` for jobs, `--target test -t hyalos-sandbox:test` for the image tests (they skip without that tag), as in `docker build -f images/sandbox/Containerfile --target test -t hyalos-sandbox:test .`. Regenerate the harness lockfile with the image's own npm, not the host's.
