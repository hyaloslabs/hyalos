# Context — what exists today

Every repository citation below was checked on 2026-12-20 at commit `5be59e4`. The Hermes rows, the notary's key creation and the generator's parser were added after the ADR review, checked on 2026-12-21 at `bfe4e2f`. Recheck the ones your slice touches at preflight.

## 1. Repository shape

The root Rust workspace builds the v1 engine, broker and CLI into `hyalos`. Its trusted core cannot depend on hyalOS. Cargo builds and tests hyalOS separately, with separate manifests and lockfiles again for the kernel image and guest (`CLAUDE.md:3`, `CLAUDE.md:48-51`, `hyalos-os/Cargo.toml:1-6`). The engine launches installed programs by absolute directory (`core/hyalos/src/os_settings.rs:8-12`).

The prior Archon proof used private build and install scripts, retained old binaries and backed up the log. A shell disconnect killed the notary. One developer played all three roles (`docs/plans/hyalos-kernel-agent/progress/slice-06.md:28-35`, `docs/plans/hyalos-kernel-agent/progress/slice-06.md:84`). The eight areas below follow the Brief in `docs/plans/hyalos-preview/README.md:15-19`.

## 2. What this work changes

### Progress, recovery and clients

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `.archon/scripts/hyalos-wait.sh` | 22–44 | Polls only status, prints changes and exits 0 completed, 3 cancelled, 4 unreadable or 5 exhausted. | changed in Slice 1 |
| `.archon/workflows/hyalos-os-task.yaml` | 10–50 | Starts advisories with four public package lines, waits, then asks for the actual result. | kept |
| `.archon/workflows/hyalos-os-pass.yaml` | 8–20 | Hands the identifier to the CLI in a Bash node. | kept |
| `.archon/mcp/hyalos.json` | 2–9 | Runs the server from PATH with an environment reference for the credential. | kept |
| `docs/operations/archon.md` | 45–76 | Requires another checkout for concurrent handoff and explains wait exits. | changed in Slices 1 and 5 |
| `docs/operations/mcp.md` | 28–57 | Maps tools to CLI commands. Its client table records Hermes Agent 1.0.3 as connecting, checked against `main` at `03f4ccf` (#656). | changed in Slice 5 only if the candidate's re-check differs |
| `core/hyalos/src/mcp_cmd.rs` | 455–465, 1101–1149 | Resumes stopped runners, resolves coding and OS views, returns record fields on linked success. | kept |

### Local artifacts, setup and supervision

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `docs/operations/getting-started.md` | 9–34 | Installs v1 and walks through coding setup. | kept |
| `docs/operations/hyalos-tasks.md` | 19–50, 54–72, 120–152, 226–238 | Describes manual release builds, migration from a spike, file checks, policy and per-task setup. | changed in Slices 2 and 3 |
| `hyalos-os/CHANGES.md` | 5–18 | Identifies the customer binaries and separate package. | kept |
| `hyalos-os/notary/src/bin/notary.rs` | 1–23, 176–186, 1050–1063, 1294–1304 | Serves one enrolled operator and exposes customer authorisation, ticket and public-key commands. A start makes the signing key, the transport key (`hyalos-os/attest/src/lib.rs:895-907`) and the sequences file when they are absent, and refuses a signing key without its sequences or authorisations without sequences. | changed in Slice 4 |
| `hyalos-os/notary/src/bin/canary.rs` | 1–14 | Records a provider check and exposes freshness and a customer reset. | kept in Slice 4 |

### Authoring, installed proof, rollback and publication

| File | Lines | What it does now | Fate |
|---|---|---|---|
| `hyalos-os/tasks/advisories/contract` | 1 | Caps data at 17 records, 142 bytes each, 1,822 total and 17 questions. | kept in Slice 6 |
| `hyalos-os/generate/generate.py` | 1–10, 152 | `parse` reads a contract exactly as the monitor's `Contract::parse` does, held so by the shared corpus under `hyalos-os/tasks/corpus/`. | read by Slice 6 |
| `hyalos-os/tasks/advisories/script.py` | 18–28, 50–51 | Reads advisory data, asks priority, posts one summary and finishes. | kept |
| `hyalos-os/monitor/tests/advisories_evidence.rs` | 1–9 | Replays committed evidence offline under test trust on the process backend. | kept in Slice 7 |
| `docs/operations/keys-and-recovery.md` | 26–49 | Checks an externally recorded head, backs up the log separately from keys and describes restore. | kept |
| `docs/operations/verify-a-hyalos-record.md` | 54–79 | Separates key sources from supplied evidence and requires public-log access. | kept |
| `README.md` | 7–29 | Links the coding guide and records the lack of independent review. | changed in Slice 8 |

## 3. Shared mechanics to reuse

- Keep credentials and operator decisions out of agent work. Fail closed, report only safe reasons and pair each MCP tool with a CLI command. `CLAUDE.md:16-26`
- Keep the accepted stateless MCP revision 2026-07-28. Hermes 0.19.0, the last PyPI release, used the refused older handshake (`docs/planning/spike-92-findings.md:29`). Hermes now ships from GitHub: 1.0.3 pins MCP SDK 2.3.0, opens with `server/discover` and ran the advisories task live (`docs/operations/mcp.md:52-57`). The server refuses `initialize` with -32601 (`core/hyalos/src/mcp/mod.rs:418-423`, unit test at `:973`). `docs/adr/0073-clients-on-older-mcp-revisions-are-unsupported.md:9-13`, `docs/adr/0073-clients-on-older-mcp-revisions-are-unsupported.md:20-24`
- Start returns task, identity, program and waiting_on. Passing an identifier checks its form and stores it without echo. `core/hyalos/src/mcp_cmd.rs:441-452`, `core/hyalos/src/mcp_cmd.rs:468-499`
- Read statusMessage alongside status. It distinguishes signature, authorisation, ledger, leftover job, running job and recovery. Status by id can resume the runner. `core/hyalos/src/os_agent.rs:410-441`, `core/hyalos/tests/os_agent.rs:882-899`
- Keep telemetry off and restrict driving nodes to Hyalos. The outside model sees prompts and returned fields. `docs/operations/archon.md:26-35`
- Build locked release artifacts in a fresh target directory without test features. Keep the helper, connector, monitor and effects together. `release.yml` publishes only the engine and the verifier (ADR-0111, ADR-0131), so no hyalOS binary has a release and the preview's set is built locally. `docs/operations/hyalos-tasks.md:21-40`
- Check the four settings, owner and modes, descriptor handoff and existing ledger before setup. The operator approves program and effect permissions. `core/hyalos/src/os_settings.rs:53-72`, `docs/operations/hyalos-tasks.md:120-162`
- Task setup binds an owned guest and ordered files. The start helper invokes the OSV connector, then reads task facts. `docs/operations/hyalos-tasks.md:228-238`, `hyalos-os/connect/src/bin/hyalos-task-start.rs:1-8`
- For a new run a repeated authorisation supersedes the earlier round. A waiting task retains its first identifier. `docs/operations/hyalos-tasks.md:183`, `docs/operations/hyalos-tasks.md:251-253`
- Generate the SDK from canonical contract bytes. The existing Python test harness stubs reads, answers, effects and finish. A local harness takes its limits from `generate.parse`, never from a copy of its own. `hyalos-os/generate/generate.py:1-10`, `hyalos-os/generate/generate.py:152`, `hyalos-os/monitor/tests/generate.rs:61-85`
- Back up before schema 27 events. An older binary that cannot read them needs a compatible backup. `core/types/src/event.rs:17`, `docs/operations/hyalos-tasks.md:42-50`
- Sign off commits and obtain code-owner review for trusted-core changes. `CONTRIBUTING.md:9-15`, `CONTRIBUTING.md:64`

The customer check accepts a pass aged 0 through 86,400 seconds inclusive and rejects future or missing state (`hyalos-os/attest/src/lib.rs:704-720`). Any agent credential can pass an identifier. The example uses a human-controlled handoff (`docs/operations/archon.md:49-59`).

## 4. Verify from the repository root

From the root, expect exit 0, no lint failures and zero failed tests. Report tool-dependent skips separately. Use mandatory HYALOS_REQUIRE_* flags per CI for required suites and inspect uncaptured output for early returns. A green workspace summary alone does not establish coverage. The review-package check needs history (`CLAUDE.md:30-44`, `.github/workflows/ci.yml:105-123`).

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked -- --nocapture
cargo xtask layout
cargo xtask lines
cargo xtask hyalos-unsafe
cargo xtask review-scope
cargo xtask review-package
cargo xtask docs
cargo deny check
```

For the SDK, exit 0 means byte equality and 1 means refusal or mismatch (`hyalos-os/generate/generate.py:3-10`). For hyalOS, these CI checks expect clean formatting, lint and passing default-build tests. Use the Linux CI prerequisites and required KVM and Landlock flags for the machine tests. A separate step in the same job builds stand-ins and enables test-only features (`.github/workflows/ci.yml:252-266`, `.github/workflows/ci.yml:276-280`, `.github/workflows/ci.yml:296-320`).

```bash
python3 -I hyalos-os/generate/generate.py --check hyalos-os/tasks/advisories/contract hyalos-os/tasks/advisories/sdk.py
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
export HYALOS_REQUIRE_KVM=1 HYALOS_REQUIRE_LANDLOCK=1
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
```

For live evidence, record task and job ids, result and matching record hash, guest and framed input comparison, customer audit exit 0 and altered-copy refusal exit 1. A failed job once produced an auditable record, so check both outcomes (`docs/plans/hyalos-kernel-agent/progress/slice-06.md:97-115`, `docs/plans/hyalos-kernel-agent/progress/slice-06.md:127`). Simulation requires explicit labelling (`docs/operations/hyalos-tasks.md:17`).

## 5. Glossary

| Term | Meaning |
|---|---|
| Preview | Local matched candidate for x86-64 Linux KVM, with cold setup timed separately from prepared-host submission. `docs/plans/hyalos-preview/README.md:15-19` |
| v1 task / job | Numeric engine request and its execution. A waiting request has no job. `docs/operations/hyalos-tasks.md:242-247` |
| hyalOS task / program | Exact identity the customer authorises / digest the operator signs across data changes. `docs/operations/hyalos-tasks.md:175-185` |
| Notary / canary | Customer service attesting sessions / provider check whose pass stays fresh for 24 hours. `hyalos-os/notary/src/bin/notary.rs:1-7`, `hyalos-os/notary/src/bin/canary.rs:3-12` |
| Record / ledger | Run evidence / signed links used by the customer to verify it separately from the v1 event log. `docs/operations/hyalos-tasks.md:212-220`, `docs/plans/hyalos-kernel-agent/progress/slice-06.md:105-108` |
| Contract / SDK / effect | Declared limits and grants / generated Python interface / action such as a Discord post. `hyalos-os/tasks/advisories/sdk.py:1-19`, `docs/operations/hyalos-tasks.md:159` |
