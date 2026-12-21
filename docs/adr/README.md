# Architecture Decision Records

One decision per file, named `NNNN-short-title.md`, numbered in the order proposed.

## Rules

- **Immutable once accepted.** Do not edit the Context, Decision or Consequences of an accepted ADR. To change a decision, write a new ADR and mark the old one `Superseded by ADR-NNNN`. Only the Status line of the old ADR changes.
- **Proposed ADRs may be edited freely** until the planning session accepts, changes or rejects them.
- **Statuses:** `Proposed`, `Accepted`, `Rejected`, `Superseded by ADR-NNNN`.
- Start from [`0000-template.md`](0000-template.md).
- Trusted-core paths require human code-owner review ([ADR-0014](0014-tracker-holds-status.md)).

## Index

| ADR | Title | Status |
| --- | --- | --- |
| [0001](0001-rust-for-the-trusted-core.md) | Rust for the trusted core | Accepted |
| [0002](0002-one-binary-two-processes-sandboxes.md) | One binary, two processes, sandboxes | Accepted |
| [0003](0003-event-log-is-the-database.md) | The event log is the database | Accepted |
| [0004](0004-one-signed-manifest-per-job.md) | One signed manifest per job, enforced only by the broker | Accepted |
| [0005](0005-provenance-is-a-type.md) | Provenance is a type; step roles are checked at install | Accepted |
| [0006](0006-plugins-are-skills-and-wasm-components.md) | Plugins are Agent Skills and WASM components; MCP servers run contained | Accepted |
| [0007](0007-capability-based-marketplace-trust.md) | Marketplace trust is capability-based and automated | Accepted |
| [0008](0008-cedar-for-policy.md) | Cedar for policy | Accepted |
| [0009](0009-gates-answer-allow-deny-unknown.md) | Every gate answers allow, deny or unknown | Accepted |
| [0010](0010-mcp-primary-interface-two-principals.md) | MCP is the primary interface; two principals | Accepted |
| [0011](0011-pluggable-substrates.md) | Pluggable substrates; best isolation by default; attestation recorded | Accepted |
| [0012](0012-humans-approve-only-irreversible-actions.md) | Humans set policy and approve only irreversible actions | Accepted |
| [0013](0013-deterministic-simulation-and-evidence-gated-releases.md) | Deterministic simulation testing and evidence-gated releases | Accepted |
| [0014](0014-tracker-holds-status.md) | The tracker holds status; PRDs hold intent; ADRs hold decisions | Accepted |
| [0015](0015-project-named-hyalos.md) | The project is named Hyalos | Accepted |
| [0016](0016-agent-runtime-and-broker-protocols.md) | Agent runtime, broker protocols and model credentials | Accepted |
| [0017](0017-workspace-layout-and-trusted-core-boundary.md) | Workspace layout and the trusted-core boundary | Accepted |
| [0018](0018-event-log-format-and-verification.md) | Event log format and verification | Accepted |
| [0019](0019-typed-events-and-in-memory-projections.md) | Typed events and in-memory projections | Accepted |
| [0020](0020-gate-answers-timeouts-and-holds.md) | Gate answers, timeouts and holds in the engine | Accepted |
| [0021](0021-backup-and-restore-of-the-event-log.md) | Backup and restore of the event log | Accepted |
| [0022](0022-engine-keys-generation-storage-backup-and-loss.md) | The engine's keys: generation, storage, backup and loss | Accepted |
| [0023](0023-event-schema-versions-and-upcasting.md) | Event schema versions and upcasting | Accepted |
| [0024](0024-event-origins-and-time-order.md) | Event origins and time order | Accepted |
| [0025](0025-releasing-a-hold-stakes-authority-and-evidence.md) | Releasing a hold: stakes, authority and evidence | Accepted; its rule that re-evaluation releases a hold superseded by [ADR-0155](0155-removals-and-the-tool-schemas-pay-for-the-agents-lines.md) |
| [0026](0026-compacting-the-log-by-signed-snapshot.md) | Compacting the log by signed snapshot | Accepted; its rule that the engine names every field superseded for the plain records by [ADR-0125](0125-the-state-holds-the-snapshot-s-record-types.md) |
| [0027](0027-recording-the-pruning-of-an-archive.md) | Recording the pruning of an archive | Accepted |
| [0028](0028-auditing-snapshots-against-their-archives.md) | Auditing snapshots against their archives | Accepted |
| [0029](0029-cancelling-a-held-task-and-recording-a-refusal.md) | Cancelling a held task, and recording a refusal | Accepted; its rule that re-evaluation records a refusal superseded by [ADR-0155](0155-removals-and-the-tool-schemas-pay-for-the-agents-lines.md); its rule that only a held task can be cancelled amended by [ADR-0157](0157-the-operator-cancels-a-waiting-agent-started-task.md) |
| [0030](0030-hardening-the-engines-key-owner-and-core-dumps.md) | Hardening the engine's key: its owner, and core dumps | Accepted |
| [0031](0031-the-signed-manifest-and-its-admission.md) | The signed manifest and its admission | Accepted |
| [0032](0032-the-substrate-interface-and-its-contract.md) | The substrate interface and its contract | Accepted |
| [0033](0033-the-shipped-policy-schema-baseline-and-proofs.md) | The shipped policy schema, baseline and proofs | Accepted |
| [0034](0034-the-operator-policy-store-and-minting-within-policy.md) | The operator policy store and minting within policy | Accepted |
| [0035](0035-the-private-channel-between-engine-and-broker.md) | The private channel between the engine and the broker | Accepted |
| [0036](0036-the-simulated-world-and-the-log-scan.md) | The simulated world and the log scan | Accepted; its rule that failure rates are fixed in the code superseded by [ADR-0104](0104-fault-schedules-swept-in-ci.md) |
| [0037](0037-model-protocol-adapters-and-their-line-budget.md) | Model protocol adapters and their line budget | Accepted |
| [0038](0038-model-calls-from-the-sandbox-and-the-provider-key-file.md) | Model calls from the sandbox, and the provider key file | Accepted |
| [0039](0039-tls-to-model-providers.md) | TLS to model providers | Accepted |
| [0040](0040-the-sandbox-image.md) | The sandbox image | Accepted |
| [0041](0041-an-init-in-the-sandbox-and-the-image-tests-further-checks.md) | An init in the sandbox, and the image test's further checks | Accepted |
| [0042](0042-the-egress-gate-and-the-allowlisting-proxy.md) | The egress gate and the allowlisting proxy | Accepted |
| [0043](0043-choosing-the-substrate-recording-it-and-doctor.md) | Choosing the substrate, recording it on the job, and `hyalos doctor` | Accepted |
| [0044](0044-minting-per-job-github-tokens-from-the-app.md) | Minting per-job GitHub tokens from the App | Accepted |
| [0045](0045-forge-tokens-up-to-4-kib.md) | Forge tokens up to 4 KiB, and revoking a token the engine cannot use | Accepted |
| [0046](0046-the-git-proxy.md) | The git proxy | Accepted |
| [0047](0047-forge-content-as-typed-values-and-derived-taint.md) | Forge content as typed values, and taint derived from the step | Accepted |
| [0048](0048-opening-a-pull-request-and-the-content-gate-on-its-text.md) | Opening a pull request, and the content gate on its text | Accepted |
| [0049](0049-git-in-the-sandbox-image.md) | Git in the sandbox image | Accepted |
| [0050](0050-running-one-job-from-the-command-line.md) | Running one job from the command line | Accepted |
| [0051](0051-provider-hosts-the-egress-gate-never-reaches.md) | Provider hosts the egress gate never reaches | Accepted |
| [0052](0052-reading-the-jobs-issue-from-github.md) | Reading the job's issue from GitHub | Accepted |
| [0053](0053-an-interrupted-run-ends-its-job.md) | An interrupted run ends its job | Accepted; its `broker.stopped` row, and its `sandbox.failed` row for a lost sandbox, superseded by [ADR-0106](0106-a-dependency-lost-mid-job-holds-the-task.md) |
| [0054](0054-the-content-gate-on-what-a-push-carries.md) | The content gate on what a push carries | Accepted |
| [0055](0055-data-flows-name-where-the-jobs-data-may-go.md) | Data flows name where the job's data may go | Accepted |
| [0056](0056-the-gvisor-substrate.md) | The gVisor substrate | Accepted |
| [0057](0057-recording-a-jobs-attestation.md) | Recording a job's attestation | Accepted |
| [0058](0058-the-firecracker-microvm-substrate.md) | The Firecracker microVM substrate | Accepted |
| [0059](0059-tainted-text-cannot-reach-an-actor-prompt-by-type.md) | Tainted text cannot reach an actor's prompt, by type | Accepted |
| [0060](0060-the-workflow-document-and-the-check-at-install.md) | The workflow document, and the check at install | Accepted |
| [0061](0061-reader-steps-run-in-the-broker.md) | Reader steps run in the broker, and the engine gets typed values | Accepted |
| [0062](0062-the-fix-issue-workflow-and-its-runner.md) | The fix-issue workflow, and the runner that mints only from the check | Accepted |
| [0063](0063-gated-handles-for-raw-text.md) | Gated handles: the broker holds raw text, a human releases it by digest | Accepted; its rule that only a human releases a handle superseded by [ADR-0103](0103-policy-releases-an-issue-written-only-by-the-repository-s-writers.md) |
| [0064](0064-results-a-harness-submits-and-the-broker-reads.md) | Results a harness submits through `hyalos-submit`, and the broker reads as typed values | Accepted |
| [0065](0065-the-content-gate-on-what-a-tainted-job-publishes.md) | The content gate on what a tainted job publishes, and the ported red-team corpus | Accepted |
| [0066](0066-plugin-authored-text-and-the-grant-that-bounds-it.md) | Plugin-authored text, and the grant that bounds the job it steers | Accepted |
| [0067](0067-the-mcp-server-and-the-conformance-suite.md) | The MCP server, its two transports, and the conformance suite it passes | Accepted |
| [0068](0068-the-driving-agents-credential.md) | The driving agent's credential, issued and revoked in the log | Accepted |
| [0069](0069-jobs-the-driving-agent-starts-as-mcp-tasks.md) | Jobs the driving agent starts, as MCP tasks that outlive the server | Accepted |
| [0070](0070-the-operators-signature-on-every-human-decision.md) | The operator's signature on every human decision | Accepted |
| [0071](0071-merging-after-the-operators-approval.md) | Merging a pull request after the operator's approval | Accepted |
| [0072](0072-marking-untrusted-data-in-results.md) | Marking untrusted data in the driving agent's results | Accepted |
| [0073](0073-clients-on-older-mcp-revisions-are-unsupported.md) | Clients on older MCP revisions are unsupported until they move | Accepted |
| [0074](0074-approvals-shown-to-the-driving-agent.md) | Approvals are shown to the driving agent as read-only tool results | Accepted |
| [0075](0075-the-thin-cli-for-the-agents-tools.md) | The thin CLI: one command for each of the driving agent's tools | Accepted |
| [0076](0076-the-set-up-hyalos-skill-and-the-setup-checklist.md) | The set-up-hyalos skill and the setup checklist | Superseded by [ADR-0077](0077-handing-the-operator-one-step-at-a-time.md); its starter policy by [ADR-0082](0082-the-starter-policy-permits-merge.md) |
| [0077](0077-handing-the-operator-one-step-at-a-time.md) | Handing the operator one step at a time | Superseded by [ADR-0080](0080-setup-asks-the-operator-in-their-own-terminal.md) |
| [0078](0078-agent-started-runs-wait-for-the-operator-to-release-the-issue.md) | Agent-started runs wait for the operator to release the issue | Accepted |
| [0079](0079-readers-hold-the-provider-to-their-fields-schema.md) | Readers hold the provider to their fields' schema | Accepted |
| [0080](0080-setup-asks-the-operator-in-their-own-terminal.md) | Setup asks the operator in their own terminal | Accepted; its account of `github-app` superseded by [ADR-0084](0084-setup-creates-the-github-app-from-a-manifest.md) |
| [0081](0081-prebuilt-releases.md) | Prebuilt releases: a static binary that names its image by digest | Accepted; its release check and pull-request check jobs superseded by [ADR-0107](0107-a-release-runs-a-complete-job-before-it-publishes.md) |
| [0082](0082-the-starter-policy-permits-merge.md) | The starter policy permits merge | Accepted |
| [0083](0083-a-fix-issue-pull-request-closes-its-issue.md) | A fix-issue pull request closes its issue | Accepted; its closing line beside the harness's own superseded by [ADR-0122](0122-a-pull-request-says-it-closes-its-issue-once.md) |
| [0084](0084-setup-creates-the-github-app-from-a-manifest.md) | Setup creates the GitHub App from a manifest | Accepted |
| [0085](0085-the-capability-vocabulary.md) | The capability vocabulary | Accepted; its rule that the policy's actions are exactly the vocabulary's superseded by [ADR-0103](0103-policy-releases-an-issue-written-only-by-the-repository-s-writers.md) |
| [0086](0086-the-plugin-runtime-s-crate-and-line-budget.md) | The plugin runtime's crate and line budget | Accepted |
| [0087](0087-plugins-run-in-the-broker-with-capabilities-as-host-imports.md) | Plugins run in the broker, with capabilities as host imports | Accepted |
| [0088](0088-the-capability-diff-an-operator-reads.md) | The capability diff an operator reads | Accepted |
| [0089](0089-installing-an-agent-skill-and-running-it-in-the-job-s-sandbox.md) | Installing an Agent Skill and running it in the job's sandbox | Accepted |
| [0090](0090-a-plugin-index-served-as-release-assets.md) | A plugin index served as release assets | Accepted |
| [0091](0091-the-install-policy-a-capability-ceiling-the-operator-signs.md) | The install policy, a capability ceiling the operator signs | Accepted |
| [0092](0092-update-checks-that-keep-the-old-version-running.md) | Update checks that keep the old version running | Accepted |
| [0093](0093-verifying-a-plugin-release-s-sigstore-bundle.md) | Verifying a plugin release's Sigstore bundle with one pinned library | Accepted |
| [0094](0094-the-marketplace-release-pipeline.md) | The marketplace release pipeline | Accepted; its rule on `release.yml`'s triggers superseded by [ADR-0097](0097-the-trusted-root-snapshot-the-pipeline-signs-and-importing-a-newer-one.md) |
| [0095](0095-checking-the-marketplace-s-protection-settings.md) | Checking the marketplace's protection settings | Accepted; its account of the App's grant superseded by [ADR-0096](0096-the-settings-check-s-app-from-a-manifest-and-its-own-grant-checked.md) |
| [0096](0096-the-settings-check-s-app-from-a-manifest-and-its-own-grant-checked.md) | The settings check's App, from a manifest, with its own grant checked | Accepted |
| [0097](0097-the-trusted-root-snapshot-the-pipeline-signs-and-importing-a-newer-one.md) | The trusted-root snapshot the pipeline signs, and importing a newer one | Accepted |
| [0098](0098-revoking-a-proven-malicious-release.md) | Revoking a proven-malicious release | Accepted |
| [0099](0099-installing-from-an-offline-bundle-within-a-maximum-age.md) | Installing from an offline bundle within a maximum age | Accepted |
| [0100](0100-automated-evidence-on-every-release.md) | Automated evidence on every release | Accepted |
| [0101](0101-a-third-party-mcp-server-runs-in-the-job-s-sandbox.md) | A third-party MCP server runs in the job's sandbox | Accepted |
| [0102](0102-composing-skills-components-and-deterministic-steps.md) | Composing skills, components and deterministic steps in a workflow | Accepted |
| [0103](0103-policy-releases-an-issue-written-only-by-the-repository-s-writers.md) | Policy releases an issue written only by the repository's writers | Accepted |
| [0104](0104-fault-schedules-swept-in-ci.md) | Fault schedules, swept in CI | Accepted; its rule that `simulation` is required by name superseded by [ADR-0105](0105-the-required-check-gathers-ci-s-split-jobs.md) |
| [0105](0105-the-required-check-gathers-ci-s-split-jobs.md) | The required check gathers CI's split jobs | Accepted; its list of gathered jobs superseded by [ADR-0108](0108-the-job-state-machine-s-tla-spec-and-its-model-check.md), its documentation-only skip of `lint` by [ADR-0119](0119-lint-runs-on-every-pull-request.md) |
| [0106](0106-a-dependency-lost-mid-job-holds-the-task.md) | A dependency lost mid-job holds the task | Accepted; its table of losses extended by [ADR-0123](0123-a-provider-out-of-credit-holds-the-task.md) |
| [0107](0107-a-release-runs-a-complete-job-before-it-publishes.md) | A release runs a complete job before it publishes | Accepted |
| [0108](0108-the-job-state-machine-s-tla-spec-and-its-model-check.md) | The job state machine's TLA+ spec and its model check | Accepted |
| [0109](0109-property-based-contract-suites-at-every-boundary.md) | Property-based contract suites at every boundary | Accepted |
| [0110](0110-the-red-team-reach-is-recorded-per-release-and-may-not-regress.md) | The red-team reach is recorded per release and may not regress | Accepted |
| [0111](0111-a-tag-requires-its-evidence-and-a-human-pushes-it.md) | A tag requires its evidence, and a human pushes it | Accepted |
| [0112](0112-learnings-queried-over-the-event-log.md) | Learnings queried over the event log | Accepted |
| [0113](0113-skills-drafted-from-successful-runs-are-tainted-and-read-only.md) | Skills drafted from successful runs are tainted and read-only | Accepted |
| [0114](0114-a-draft-is-trusted-only-after-it-replays-from-the-signed-log.md) | A draft is trusted only after it replays from the signed log | Accepted |
| [0115](0115-mit-licence-and-dco-sign-off.md) | MIT licence, DCO sign-off, and a secrets scan of the full history | Accepted |
| [0116](0116-request-bodies-are-bounded-per-job-and-across-the-broker.md) | Request bodies are bounded per job and across the broker | Accepted |
| [0117](0117-the-model-relay-passes-only-the-request-fields-it-knows.md) | The model relay passes only the request fields it knows | Accepted; its drop of an unknown field superseded by [ADR-0120](0120-the-model-relay-refuses-a-request-field-it-does-not-know.md) |
| [0118](0118-the-broker-confines-itself-with-landlock.md) | The broker confines itself with Landlock | Accepted; its unconfined run without Landlock superseded by [ADR-0121](0121-no-broker-runs-without-landlock.md) |
| [0119](0119-lint-runs-on-every-pull-request.md) | Lint runs on every pull request | Accepted |
| [0120](0120-the-model-relay-refuses-a-request-field-it-does-not-know.md) | The model relay refuses a request field it does not know | Accepted |
| [0121](0121-no-broker-runs-without-landlock.md) | No broker runs without Landlock | Accepted |
| [0122](0122-a-pull-request-says-it-closes-its-issue-once.md) | A pull request says it closes its issue once | Accepted |
| [0123](0123-a-provider-out-of-credit-holds-the-task.md) | A provider out of credit holds the task | Accepted |
| [0124](0124-ci-caches-builds-and-runs-specialised-jobs-by-path.md) | CI caches builds and runs specialised jobs by path | Accepted |
| [0125](0125-the-state-holds-the-snapshot-s-record-types.md) | The state holds the snapshot's record types | Accepted |
| [0126](0126-error-text-is-derived.md) | Error text is derived | Accepted |
| [0127](0127-a-plugin-update-is-never-older-than-the-release-it-replaces.md) | A plugin update is never older than the release it replaces | Accepted |
| [0128](0128-a-policy-update-trusts-only-a-current-signed-index.md) | A policy update trusts only a current signed index | Accepted |
| [0129](0129-plan-packs-live-in-docs-plans.md) | Plan packs live in `docs/plans/`, and the tracker still holds status | Accepted |
| [0130](0130-hyalos-os-is-its-own-workspace.md) | hyalOS is its own Cargo workspace | Accepted |
| [0131](0131-a-verifier-release-is-confirmed-two-ways.md) | A verifier release is confirmed two ways, from a tag a human pushed | Accepted |
| [0132](0132-the-hyalos-machine-runner-is-confined.md) | The hyalOS machine runner is confined | Accepted; its core-dump consequence superseded by [ADR-0144](0144-the-machine-runner-leaves-no-core-dump.md) |
| [0133](0133-hyalos-has-a-line-budget-and-a-list-of-unsafe-files.md) | hyalOS has a line budget and a list of files that may use `unsafe` | Accepted |
| [0134](0134-hyalos-profile-2-moves-to-wasmi-2-0-3.md) | `hyalos.profile/2` moves to `wasmi` 2.0.3, and profile 1's records still replay | Accepted |
| [0135](0135-hyalos-review-scope-and-advisory-check.md) | hyalOS's review scope follows its lockfiles, and its upstreams' advisories fail a daily check | Accepted |
| [0136](0136-hyalos-spike-contract-check.md) | hyalOS checks a draft contract under spike profiles, behind `spike-contract` | Superseded by [ADR-0138](0138-hyalos-abi-2-and-record-version-5.md) |
| [0137](0137-hyalos-spike-2-floats-and-a-kernel-image-that-names-its-profile.md) | `hyalos.spike/2` allows deterministic floats, and a spike kernel image names its own profile | Superseded by [ADR-0138](0138-hyalos-abi-2-and-record-version-5.md) |
| [0138](0138-hyalos-abi-2-and-record-version-5.md) | hyalOS frames its inputs, and `hyalos.abi/2` and record version 5 carry a task's contract | Accepted |
| [0139](0139-the-triage-contract-accepts.md) | The triage contract accepts 200 records of at most 720 bytes | Superseded by [ADR-0146](0146-the-triage-contract-accepts-non-ascii-records.md) |
| [0140](0140-the-question-limit-ceiling.md) | The question limit's ceiling and the call time it is measured from | Accepted |
| [0141](0141-the-provider-credential-has-two-pinned-lengths.md) | The provider's credential has two pinned lengths, 106 and 108 | Accepted |
| [0142](0142-an-int-range-is-sent-as-an-enum.md) | An `int` question's range is sent to the provider as an enum, of at most 100 values | Accepted |
| [0143](0143-a-guest-is-a-binary-module-on-every-backend.md) | A guest is a binary module on every backend, and no text parser runs on its bytes | Accepted |
| [0144](0144-the-machine-runner-leaves-no-core-dump.md) | The machine runner gives up its core dump before any task byte arrives | Accepted |
| [0145](0145-the-micropython-guest-checks-utf-8-natively.md) | The MicroPython guest checks UTF-8 natively, with a committed patch that makes upstream's check strict | Accepted |
| [0146](0146-the-triage-contract-accepts-non-ascii-records.md) | The triage contract accepts 200 records of at most 720 bytes, measured over ASCII and non-ASCII fills | Accepted |
| [0147](0147-the-hyalos-outsider-rule.md) | The hyalOS outsider rule governs the task's author, not who wrote its inputs | Accepted |
| [0148](0148-schema-27-signed-programs-and-linked-records.md) | Schema 27: the operator signs a hyalOS program, the engine links a job's record, and a hyalOS job holds its credentials by descriptor | Accepted |
| [0149](0149-the-run-program-action-and-the-program-signature-rule.md) | Cedar admits a hyalOS program only when the operator's decision on it stands: the `run_program` action and `baseline.program_needs_signature` | Accepted |
| [0150](0150-hyalos-is-set-up-in-v1s-config-directory.md) | hyalOS is set up in v1's config directory: the settings file, the install directory the engine starts hyalOS binaries from, the store layout and the ledger directory | Accepted |
| [0151](0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md) | hyalOS credentials leave v1's store only by descriptor: the engine opens what a step needs, never reads it, checks the model credential with `attest pinned` and hands the rest to the monitor | Accepted |
| [0152](0152-the-notary-refuses-a-run-whose-task-is-not-the-authorised-one.md) | The notary refuses a run whose task is not the authorised one, before serving it: the first line carries the run's intent link | Accepted |
| [0153](0153-the-notary-and-the-test-stand-ins-leave-hyalos-budget.md) | The notary and the test stand-ins leave hyalOS's budget: the customer's notary and canary get a 2,500-line budget of their own, and test-only binaries move to an uncounted test kit | Accepted |
| [0154](0154-v1s-trusted-core-stays-at-30000-lines.md) | v1's trusted core stays at 30,000 lines, and a change pays for its lines: no raise before the independent review, new feature work goes to hyalOS, and the client/daemon split is the way out | Accepted |
| [0155](0155-removals-and-the-tool-schemas-pay-for-the-agents-lines.md) | Removals and the tool schemas pay for the agent's lines: the re-evaluation path goes, the MCP tool schemas move to `tools.json`, and code written twice is written once, taking the trusted core to 29,077 | Accepted |
| [0156](0156-an-agent-starts-a-hyalos-task-that-waits.md) | An agent starts a hyalOS task the operator set up, with `start_os_task` or `hyalos start-os`: the runner fetches through `hyalos-task-start`, records `task.created` under `os-start.lock`, and the task waits until the agent stops it or the operator cancels it | Accepted |
| [0157](0157-the-operator-cancels-a-waiting-agent-started-task.md) | The operator cancels a waiting agent-started task: a human's `task.cancelled` is legal for an open task with no job, which `hyalos cancel` asks for only for an agent-started task | Accepted |
| [0158](0158-the-agent-hands-a-waiting-task-the-customers-authorisation.md) | The agent hands a waiting task the customer's authorisation with `pass_authorisation` or `hyalos pass-authorisation`, which checks only its form and keeps the first one in a file; `job_status` reads what a waiting task waits on | Accepted |
| [0159](0159-tasks-jobs-holds-and-agents-are-the-snapshot-s-types-too.md) | Tasks, jobs, holds and agents are the snapshot's types too: one type each instead of two with a conversion each way, the stored form unchanged, taking the trusted core to 29,269 lines | Accepted |
| [0160](0160-the-agent-started-task-runs-once-signed-and-authorised.md) | The agent-started task runs once the program is signed and its authorisation is kept: two admissions around `Engine::start_os_job_on`, a refusal before the job ends the task with no job, the job never ends `Held`, and `job_result` gives the record | Accepted |
| [0161](0161-the-request-shapes-that-fit-in-the-hidden-bytes.md) | The request shapes that fit in the hidden bytes: only two bytes after a 106-byte credential, whose eight endings the probe sends; every other shape cannot be formed, the API-key case stays a limit, and the canary keeps its one shape | Accepted |
| [0162](0162-the-supervised-notary-starts-only-on-existing-state.md) | The supervised notary starts only on existing state: `notary --existing` refuses a missing signing key, transport key or run sequences file and writes nothing, and the customer's systemd units run it, restart it up to a start limit and check the canary every 12 hours, never authorising or resetting | Proposed |
