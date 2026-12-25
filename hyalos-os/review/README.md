# hyalOS review package

hyalOS has not yet been independently reviewed. This package is what a reviewer needs to start one
without asking its authors: what is in scope, what it defends against, the interface a guest sees,
the limits we already know, the commit to read, and the commands to build and test it. Engaging a
reviewer and closing what they find is tracked in #491. #63 is the separate review of v1's trusted
core (`core/`), and this package does not cover it.

`cargo xtask review-package` checks this file in CI: every section below is present, the commit
under review is an ancestor of the checked-out tree, the sentence that opens this file is here, no
other line claims the code is already reviewed, and every code reference written as
`` `path.rs::name` `` resolves.

## What hyalOS is

hyalOS runs one signed WebAssembly program, the guest, over a task's inputs. The task's contract,
input record 0, states what the guest may ask an approved model, under closed answer types, and
which one effect it may perform. Every run is written to a signed, hash-chained record that a
customer can replay and audit alone. No credential reaches the guest or the kernel, and the monitor
never reads one: each reaches the one tool that uses it as an open file descriptor. It is its own
Cargo workspace under `hyalos-os/` (ADR-0130), x86-64 Linux with KVM only.

```text
  KVM machine, ring 3 only          machine runner                 holder: task-kernel live (unconfined)
  +------------------------+        Landlock + seccomp             +--------------------------------+
  | kernel image + wasmi   | port   +----------------------+ one   | Host rules and the contract,   |
  |   signed guest         |------->| vCPU loop, first     |------>| deadline, the operator's chain |
  +------------------------+ 0x1000 | parse of each request| socket+--------------------------------+
                                    +----------------------+ pair      | each model call    | the one effect
                                                                       v                    v
                                                 attest ask: model credential   effect tool: credential on 3,
                                                 and transport key on 3 and 4   body on stdin, empty environment
                                                       | TLS link                     |
                                                       v                              v
                                                 customer's notary -> provider   GitHub (kind 0) or Discord (kind 1)
```

Before a run, `hyalos-source-osv` fetches a task's data and writes the framed inputs, with no
credential. A hand run reads its credentials and bindings from the operator's home. In engine mode
v1's engine (`hyalos os run`, in `core/hyalos`) starts the holder with the credentials as open
descriptors and its ledger directory; the engine's side is out of this package's scope (#63) and is
described in [`docs/security/hyalos-engine-trust.md`](../../docs/security/hyalos-engine-trust.md).
The holder's engine mode is in scope.

| Part | Path | What a reviewer should know |
|---|---|---|
| Kernel image | `hyalos-os/kernel-image/` | `no_std`, `x86_64-unknown-none`, holds the `wasmi` interpreter, built with its portable dispatch (#503). Runs in 64-bit ring 3 with no fault handlers. Its own workspace and lockfile |
| Digest guests | `hyalos-os/guest/` | The two committed Rust guests, both built from `guest/src/lib.rs`: `digest.wasm`, which every version 1 to 4 record names, and `digest-v5.wasm`, built with the `digest-v5` feature, which reads its data after the task's contract (ADR-0138). Its own workspace and lockfile |
| MicroPython guest | `spikes/438/guests/micropython.wasm`, built by `spikes/438/micropython/` | The guest the triage and advisory tasks run: MicroPython v1.29.0 at a pinned commit, a port with no libc, floats, files or clock whose native module wraps the four `hyalos` imports and runs the SDK (record 1) and the script (record 2), and `strict-utf8.patch`, which makes `bytes.decode` accept exactly what `std::str::from_utf8` accepts (ADR-0145). The rest of `spikes/438/` is history |
| Monitor (`task-kernel`) | `hyalos-os/monitor/` | The holder and, re-executed as `machine-runner`, the confined runner. `kvm.rs` builds the machine, `runner.rs` is the channel and confinement, `live.rs` a live run and its engine mode, `bindings.rs` the operator's effect bindings, `inputs.rs` the framed inputs, `ledger.rs` the operator's chain and the `ledger-init` and `ledger-public` commands |
| Audit and replay | `hyalos-os/audit/` | `Host`, the call limits, the contract (`contract.rs`), the program digest, replay, and what an audit states (`report.rs`) |
| Verifier | `hyalos-os/verify/` | `hyalos-verify`, the customer's program |
| Profile | `hyalos-os/profile/` | The execution profiles `hyalos.profile/1` and `/2` |
| Attestation | `hyalos-os/attest/`, `hyalos-os/attest-check/`, `hyalos-os/notary/`, `hyalos-os/testkit/` | `attest` (`ask`, `check`, `pinned`, `link-key`), over TLSNotary; the customer's `notary` and `canary`, in their own crate, `hyalos-notary`, on `attest`'s library; and the stand-in provider `standin` the tests run, in the test kit `hyalos-testkit` (ADR-0153). The notary checks each run's intent link against the authorisation (ADR-0152), and under `--existing`, as its systemd unit starts it, makes no missing key or sequences file (ADR-0162) |
| Connectors | `hyalos-os/connect/` | `hyalos-effect-github` (kind `0`) and `hyalos-effect-discord` (kind `1`), each reading its one credential from descriptor 3 and making one fixed-shape request, `hyalos-source-osv`, which needs no credential and writes the framed inputs or nothing, and `hyalos-task-start`, which checks a task setup file, runs the source connector and prints the task and program digests for the engine, with no credential. [`EFFECTS.md`](../EFFECTS.md) states each kind |
| Tasks and the SDK generator | `hyalos-os/tasks/`, `hyalos-os/generate/generate.py` | The digest, triage and advisory tasks' contracts, scripts and generated SDKs, and the contract corpus (`tasks/corpus/`). `tasks/count/` is an example tested offline only, with a Python harness that stands in for nothing the monitor does. The generator is Python, outside the monitor; its output travels as a code record, bound into the task identity |

The record format is [`RECORD.md`](../RECORD.md), the guest interface [`ABI.md`](../ABI.md), and
what a notary's customer must do on each change [`CHANGES.md`](../CHANGES.md).

**Two kinds of ADR.** The repository's own ADRs have four digits and live under `docs/adr/`
(ADR-0130 to ADR-0153, ADR-0161 and ADR-0162 concern hyalOS; ADR-0156 to ADR-0160 are the engine's
side of a task an agent starts). The plan packs under `docs/plans/` each number their own
decisions with three digits, under `docs/plans/<pack>/decisions/`, from ADR-001 in every pack, so
the same number names different decisions in different packs. This file always names a pack ADR's
pack. The packs that built hyalOS, under the parent `hyalos-kernel`: `hyalos-kernel-notary`,
`hyalos-kernel-record`, `hyalos-kernel-canary`, `hyalos-kernel-verifier`, `hyalos-kernel-core` (the
kernel, the runner's confinement and this package), `hyalos-kernel-python` (the Python guest spike),
`hyalos-kernel-capsules` (the task contract, `hyalos.abi/2` and record version 5),
`hyalos-guest-utf8` (the MicroPython guest's UTF-8 check), `hyalos-kernel-connectors` (the
connectors and bindings), `hyalos-kernel-engine` (the engine handoff) and `hyalos-kernel-agent`
(the task start helper). `hyalos-preview` added the notary's supervised start.

## Scope

**Our own code.** All of `hyalos-os/`: about 9,800 lines of non-test Rust on the operator's side
against a budget of 12,000 (ADR-0133), and about 1,800 in the customer's notary crate against a
budget of its own of 2,500 (`cargo xtask lines`, ADR-0153), and the Python SDK generator. The test
kit, `hyalos-os/testkit/`, is test code, not counted, like the tests. `unsafe` is allowed only in
the eleven files of `crates/xtask/src/hyalos.rs::UNSAFE_FILES`, each use with a `SAFETY` comment
(`cargo xtask hyalos-unsafe`); the connectors' library and tools forbid it outright. Since this
package's first pin (`7a6e648`, 2026-11-25) that code has gained the task contract and
`hyalos.abi/2` with record version 5 (ADR-0138 to ADR-0146), the connector tools and the operator's
bindings, the holder's engine mode (the `HYALOS_*_FD` descriptors and `HYALOS_LEDGER_DIR`,
ADR-0150, ADR-0151), the notary's check of the run's intent link (ADR-0152), the task start helper
`hyalos-task-start` (`hyalos-kernel-agent`), the probe's request shapes that fit in the hidden bytes
(ADR-0161), and the notary's `--existing` start with the customer's systemd units under
`hyalos-os/notary/systemd/` (ADR-0162). The MicroPython
guest's port and patch under `spikes/438/micropython/` are in scope as a guest, which the threat
model treats as hostile.

The test-only code behind Cargo features is in scope too, since a mistake there could leak into a
release build: the monitor's `test-switches` and `test-trust`, the audit's `test-trust`, the
notary's `forge-ticket` and `canary-test-hooks`, `attest`'s `free-text`, the test kit's
`forge-ticket` and `free-text`, the connectors' `test-switches`, and the kernel image's `selftest`. The checks that a default build holds none of it are
`hyalos-os/monitor/tests/release_switches.rs`, `hyalos-os/connect/tests/release.rs`, and
`hyalos-os/audit/tests/no_stand_in.rs`, `no_stand_in_v5.rs` and `no_spike_profile.rs`.

**Code we did not write.** [`scope.toml`](scope.toml) gives every third-party component the claim
rests on one row per part, `use` (how hyalOS uses it) or `internals`, each with its locked version,
its upstream audit status on a stated date, `covered` or `excluded`, and a reason. `cargo xtask
review-scope` fails when a lockfile moves without its row (ADR-0135). In short:

| Component | Covered | Excluded |
|---|---|---|
| `wasmi` 2.0.3 and `wasmi_core`, `wasmi_ir`, `wasmi_collections` 2.0.3, `wasmparser` 0.228.0 | Our configuration and host boundary, and the internals as far as the reviewer judges useful: the changes since the last audited versions (`0.31.0`, `0.36.0` to `0.38.0`), including 2.0.3's new upstream `unsafe` in `wasmi::Error` | Lock-only `wasmparser` versions no guest's path uses (0.244.0, 0.263.0) |
| `kvm-ioctls` 0.25.1, `kvm-bindings` 0.14.2 | Our use: the monitor's `unsafe` boundary | |
| `seccompiler` 0.5.0, `landlock` 0.4.4 | Our use and the policy that results | |
| TLSNotary (`tlsn`, `tlsn-core`, `tlsn-attestation` at tag `v0.1.0-beta.1`, commit `40a0695`) | Our use: trust settings, what we accept and what we report | Its protocol and cryptography (ADR-005 of `hyalos-kernel-core`) |
| `sha2` 0.10.9, `p256` 0.13.2, `k256` 0.13.4 | Our use | Their internals |
| `rustls` 0.23.46, `rustls-webpki` 0.103.17, `webpki-roots` 1.0.12 and 0.26.11, `tokio-rustls` 0.26.6, `ring` 0.17.14, `rcgen` 0.13.2, `ureq` 2.12.1 | Our TLS configuration, the trust anchors, and our own certificate check (`Pin` in `hyalos-os/attest/src/lib.rs`). The connectors reach GitHub, Discord and OSV through `ureq`'s default configuration, so those roots decide where a credential is sent and whether OSV's data is OSV's (the `webpki-roots` rows) | The crates' internals (ADR-008 of `hyalos-kernel-core`) |
| `serde_json` 1.0.157 | Our use in the connectors: the request bodies they send and the replies they read | Its internals |
| `bincode` 1.3.3 | Our use: it decodes untrusted presentations | |
| Utility crates (`serde`, `tokio`, `libc`, `wat` and the rest in `scope.toml`) | | Excluded, each with its reason |

The `ureq` row of `scope.toml` names only the public log, and the `serde_json` row only the Discord
tool. All three connector tools use both crates (`hyalos-os/connect/Cargo.toml`), so read those rows
as covering the GitHub tool and the OSV connector too.

MicroPython is not a row: `scope.toml` lists the crates of hyalOS's Cargo lockfiles, and the guest
is not one (ADR-0145). hyalOS never trusts a guest to be correct; it attests which guest ran, by
hash, and the record replays byte for byte. A flaw in MicroPython or its patch is a bug in the
attested program, unless it lets the guest reach past the interface, which the threat model below
covers for every guest.

A review that follows this package cannot be described as covering TLSNotary's protocol or
cryptography, or the internals of the TLS, signature and hash crates. Moving TLSNotary's pin follows
[`pin-policy.md`](pin-policy.md).

**Out of scope.** v1's trusted core (#63), including the engine's side of a hyalOS run
(`core/hyalos/src/run_cmd/os.rs`, `core/hyalos/src/os_launch.rs`); the spike rigs under `spikes/`
other than the MicroPython guest and its build; the host's kernel and KVM; the host's `openssl`,
which the monitor's ledger runs to sign its links (`hyalos-os/monitor/src/ledger.rs`); the services
the tools reach (the provider, GitHub, Discord, OSV, the public log and the timestamp calendar); and
the operator's machine beyond what the runner can reach.

## Threat model

From the `Modifier: security` sections of the `design.md` of `hyalos-kernel-core`,
`hyalos-kernel-capsules`, `hyalos-kernel-connectors`, `hyalos-kernel-engine`, `hyalos-kernel-agent`
(the task start helper) and `hyalos-preview` (the notary's supervised start).

**Assets.** The operator's chain and signing path (the ledger key); the credentials a run uses: the
model's bearer credential and the operator's transport key, which `attest` uses, and each effect
kind's credential (a GitHub token, a Discord webhook URL); the operator's bindings, which choose
where an effect goes; the customer's authorisation of one exact task; the integrity of a recorded
result; the host itself.

**Entry points.** Guest bytes; the framed inputs: the contract, the code records and the data
records (advisories from OSV or issue titles, untrusted); the five requests the kernel image makes
through port `0x1000`; frames on the runner channel; the kernel image file; the bindings file, or in
engine mode the one bindings line and the descriptors the engine names in `HYALOS_*_FD`; the effect
tool beside the monitor and the replies it and the source connector read; the first message on the
notary link; the task setup file and the guest and whole files it names, and the
`hyalos-source-osv` and `task-kernel` the task start helper runs; the notary's key, transport key
and sequences files when its supervised service restarts it; the environment variables and
arguments that select test behaviour.

**Attacker.** A guest, or a task input, that exploits `wasmi` and so controls the kernel image; from
there, code that exploits the monitor's request handling and so controls the machine runner. A
task input that steers the guest, within its contract, to ask or post what its author did not
intend. A service reply (OSV, GitHub, Discord) shaped to make a tool echo or record something else.
An operator who runs a task over inputs the customer did not authorise, or who presents a forged
record.

| Threat | Mitigation | Test |
|---|---|---|
| A guest exploits `wasmi` and takes over the kernel | Ring 3, read-only code, NX data, no clock: `CR4.TSD` and empty descriptor tables, so any fault shuts the machine down as `KernelFault` | `hyalos-os/monitor/src/ring_tests.rs::core_s_02_2_e1_reading_the_time_counter_faults`, `::core_s_02_4_every_memory_probe_still_faults` |
| A taken-over kernel rewrites its page tables or its privileged state | Ring 3; the tables sit in unmapped pages | `hyalos-os/monitor/src/ring_tests.rs::core_s_02_3_e1_loading_other_page_tables_faults`, `::core_s_02_3_control_registers_descriptor_tables_msrs_and_hlt_fault` |
| A taken-over kernel gathers host identity or randomness | The CPUID allow-list, the host probe, replay | `hyalos-os/monitor/src/cpuid_tests.rs::core_s_03_1_the_kernel_sees_only_the_allowed_list`, `hyalos-os/monitor/src/probe_host_tests.rs::core_s_03_4_e1_a_record_whose_question_rdseed_varied_is_refused_as_diverged` |
| A guest in WebAssembly text reaches a text parser | A guest is a binary module on every backend; text is `InvalidModule` before any parse (ADR-0143) | `hyalos-os/monitor/src/abi_tests.rs::issue_490_a_text_guest_is_refused_alike_on_both_backends` |
| A hostile inputs file or contract confuses the loader | Strict framing, a canonical contract, and the contract's `accepts` checked before the guest loads (`BadInputs`, `BadContract`, `InputLimit`) | `hyalos-os/monitor/src/inputs_tests.rs::capsules_s_02_2_e1_a_length_past_the_end_is_refused_before_the_guest_loads`, `hyalos-os/monitor/src/grants_tests.rs::capsules_s_05_1_e2_n_plus_one_records_is_input_limit_before_the_guest_loads`, `hyalos-os/monitor/src/contract_tests.rs::connectors_s_02_3_e1_a_seventh_key_naming_a_destination_is_no_contract` |
| A guest asks, returns or does more than its contract grants | `Host` refuses an ungranted schema or kind, a question past the limit and a result past `returns.bytes`, on both backends and in replay; a live run grants at most one kind | `hyalos-os/monitor/src/grants_tests.rs::capsules_s_04_2_e1_an_effect_the_contract_lacks_is_unknown_effect`, `::connectors_s_05_4_e1_an_ungranted_chat_kind_is_unknown_effect_kvm`, `hyalos-os/monitor/src/typed_tests.rs::capsules_s_07_1_e1_a_third_question_under_a_limit_of_2_is_question_limit`, `hyalos-os/monitor/src/live_tests.rs::connectors_s_01_4_monitor_a_contract_granting_two_kinds_is_refused` |
| A hostile request exploits the handler | Bounds checks, a fixed-seed fuzzer, and the confined runner around it | `hyalos-os/monitor/src/runner_tests.rs::core_s_05_5_frame_fuzzer`, `hyalos-os/monitor/src/kvm.rs::fuzz` |
| A compromised runner lies to the holder | The holder re-checks every length against `Host`, keeps the single-effect rule, the contract's grants and the deadline | `hyalos-os/monitor/src/runner_tests.rs::core_s_04_4_e2_a_second_effect_request_is_refused`, `::core_s_04_4_a_fuzzed_channel_never_panics_or_performs_an_unasked_effect` |
| A compromised runner attacks the host | Landlock, the seccomp allow-list, an empty environment, inherited descriptors closed | `hyalos-os/monitor/src/confine_tests.rs::core_s_04_2_e2_a_sealed_runner_that_connects_a_socket_is_killed`, `::core_s_04_2_e3_a_sealed_runner_that_starts_a_program_is_killed`, `hyalos-os/monitor/src/runner_tests.rs::core_s_04_1_e1_the_vcpu_runs_in_a_child_with_only_its_kvm_handles_and_the_channel_open` |
| A runner its filter kills leaves the task's inputs in a core file | The runner sets its core limit to 0 before any task byte arrives (ADR-0144) | `hyalos-os/monitor/src/confine_tests.rs::issue_492_a_runner_killed_by_its_filter_leaves_no_core` |
| A host that cannot confine the runner | Refused before the chain is written; no fallback (ADR-0132) | `hyalos-os/monitor/src/confine_tests.rs::core_s_04_3_both_confinements_hold_before_any_guest_instruction` |
| A `live` run executes a guest unconfined | A real `live` run requires the KVM kernel, refused before the ledger opens | `hyalos-os/monitor/src/live_tests.rs::core_s_04_5_e1_a_real_repository_without_a_kernel_is_refused_with_no_chain_link` |
| The monitor reads, or leaks, a credential it hands over | The monitor never reads a credential. The effect credential, opened on a hand run or handed in engine mode, is checked by `fstat` and goes only to the effect tool, on descriptor 3. In engine mode the model credential and transport key go only to `attest ask`, on 3 and 4, named by number, never by path or value. A failing tool leaves no byte of a credential in anything the run writes. The engine, which opens them, never reads one either (out of scope here, #63) | `hyalos-os/monitor/src/live_tests.rs::connectors_s_01_2_monitor_the_descriptor_is_unread_when_the_tool_gets_it`, `::engine_s_03_6_e2_monitor_side_each_tool_finds_its_handed_descriptor_unread`, `::engine_s_04_2_e1_monitor_side_ask_gets_numbers_not_credentials_or_a_key_path`, `::connectors_s_01_3_e1_monitor_a_failing_tool_leaves_no_byte_of_the_token`, `hyalos-os/monitor/src/bindings_tests.rs::connectors_s_01_2_monitor_no_read_of_the_credential_file_in_the_source`, `hyalos-os/attest/tests/engine.rs::engine_s_04_1_e1_attest_side_the_model_credential_comes_from_its_descriptor`, `::engine_s_04_6_e1_attest_side_the_transport_key_comes_from_its_descriptor`; the engine's: `core/hyalos/tests/os_run.rs::engine_s_03_6_engine_side_each_credential_is_opened_and_never_read` |
| A descriptor reaches a process that should not hold it: the runner, `openssl`, another tool, or one a library leaked across `exec` | In engine mode the monitor leads its own session, closes every descriptor above 2 that no variable names, makes the named ones close-on-exec and refuses one that is not an open regular file. A tool's child places only its files on 3 and 4 and closes everything above, with no core file | `hyalos-os/monitor/src/live.rs::engine_5_4_monitor_side_setsid_comes_first_and_unnamed_descriptors_are_closed`, `::engine_5_2_monitor_side_a_named_descriptor_is_close_on_exec_and_openssl_lacks_it`, `hyalos-os/monitor/src/live_tests.rs::engine_5_1_monitor_side_a_named_descriptor_that_is_not_an_open_regular_file_is_refused`, `::connectors_7_1_monitor_the_tool_has_no_core_file_and_a_failed_step_starts_nothing`, `::connectors_s_01_9_e1_monitor_no_child_opens_the_credential_descriptor_kvm` |
| A task, or a loose bindings file, redirects an effect or swaps its credential | A contract names only a kind. The bindings file must be the operator's, writable by no one else, parsed whole, and only the granted kind's line is used; an unbound kind is refused before the guest loads. In engine mode the engine hands the one line in a sealed memfd, and the monitor never opens the credential path it names | `hyalos-os/monitor/src/bindings_tests.rs::connectors_7_3_monitor_a_linked_or_writable_bindings_file_is_not_usable`, `::connectors_s_02_5_e1_monitor_any_malformed_part_makes_the_file_unusable`, `hyalos-os/monitor/src/live_tests.rs::connectors_s_02_2_e1_monitor_an_unbound_kind_is_refused_naming_only_its_number`, `::engine_5_5_monitor_side_the_bindings_lines_credential_path_is_never_opened` |
| Someone else's program receives the credential, or the tool's environment changes what it does | The tool is taken only by its fixed name beside the monitor, a regular file writable by no other user; its environment is empty, and a credential in it is not used | `hyalos-os/monitor/src/bindings_tests.rs::connectors_7_2_monitor_a_symlinked_or_writable_tool_is_not_installed`, `hyalos-os/monitor/src/live_tests.rs::connectors_s_01_1_e1_monitor_the_token_reaches_the_tool_on_descriptor_3_only`, `hyalos-os/connect/tests/github.rs::connectors_s_01_6_e1_tool_github_a_token_in_the_environment_is_not_used`, `hyalos-os/connect/tests/discord.rs::connectors_s_01_6_e1_tool_discord_a_credential_in_the_environment_is_not_used` |
| A body steered by hostile input breaks out of its template | Each kind refuses its fence, bidirectional and C0 controls and an over-long body before any request, and Discord gets every mention off | `hyalos-os/connect/src/lib_tests.rs::connectors_s_04_2_e1_tool_a_body_that_closes_the_block_sends_nothing`, `hyalos-os/connect/tests/github.rs::connectors_s_03_3_e1_tool_the_binary_refuses_the_fence_or_non_utf8_before_any_request` |
| A service reply makes a tool echo a secret or record a false receipt | One request, no redirect, no retry, at most 1 MiB read; nothing printed on failure; the monitor records a receipt only of its kind's exact form for the bound destination | `hyalos-os/connect/tests/discord.rs::connectors_s_04_5_tool_no_run_prints_any_part_of_the_url`, `hyalos-os/monitor/src/live_tests.rs::connectors_7_4_monitor_only_a9s_two_forms_for_the_bound_destination_are_receipts`, `::connectors_8_1_monitor_only_discord_and_1_to_20_digits_is_a_chat_receipt` |
| A hostile OSV reply shapes the inputs | The connector sends only the package list and the ids OSV returned, and writes nothing unless every reply has the exact shape; the contract's `accepts` bounds what it wrote. That the inputs came from OSV is a stated limit of every version 5 report | `hyalos-os/connect/tests/osv.rs::connectors_s_06_3_e2_tool_a_reply_of_another_shape_writes_nothing`, `::connectors_s_06_4_tool_requests_carry_only_the_list_and_ids_from_the_reply`, `hyalos-os/verify/tests/cli.rs::connectors_s_07_1_e2_every_golden_v5_report_ends_with_the_source_limit_once` |
| A loose or swapped task setup file, guest or whole file makes the task start helper fetch or name another task | The setup file must be a regular file, not a symbolic link, mode 600 or 400, owned by the helper's user, and the same file once open; the guest and whole files it names the same, writable by neither group nor others in place of the mode rule. Nothing is fetched until all pass, and a refusal leaves no `guest` or `inputs` it wrote. The guest is copied from the handle checked; the whole files are only checked, and the source connector opens them again by path, so a swap after the check is not caught there, though the printed task digest covers what was fetched | `hyalos-os/connect/tests/task_start.rs::local_2_1_a_symbolic_link_is_unusable`, `::local_2_1_mode_644_is_unusable`, `::local_2_1_a_group_writable_guest_is_unusable`, `::local_2_1_a_group_writable_whole_file_is_unusable` |
| Another program is run in place of the source connector or the monitor | The helper runs only `hyalos-source-osv` and `task-kernel` beside its own executable, each a regular file and not a symbolic link, owned by its user or root and writable by neither group nor others, as their directory must be, and refuses a missing one | `hyalos-os/connect/tests/task_start.rs::local_2_6_a_group_writable_task_kernel_is_refused`, `::local_2_6_a_group_writable_source_osv_is_refused`, `::local_2_6_a_missing_task_kernel_is_refused` |
| A supervised restart of the notary, after its state is lost, enrols a new key or resets its ticket budget without the customer | Under `--existing`, as its systemd unit starts it, the notary makes no missing key, transport key or sequences file and exits writing nothing; a restart keeps the keys and the budget (ADR-0162) | `hyalos-os/attest/tests/notary.rs::existing_s_04_1_e3_a_missing_file_refuses_the_supervised_start_and_writes_nothing`, `::existing_s_04_1_e2_a_supervised_restart_keeps_the_keys_and_the_budget`, `::existing_a_supervised_start_makes_no_directory_and_no_lock` |
| An operator runs a task over inputs the customer did not authorise | The first message carries the run's intent link; the notary refuses `task` unless its hash is the run and its task is the authorisation's, before any ticket is spent or session served (ADR-0152). The monitor reports it `NoAuthorisation` | `hyalos-os/attest/tests/notary.rs::adr_0152_an_intent_naming_another_task_is_refused_task_and_spends_nothing`, `::adr_0152_intent_bytes_that_are_not_the_runs_link_are_refused_task`, `hyalos-os/monitor/src/forgery_engine_tests.rs::engine_s_07_5_e2_a_run_on_inputs_one_byte_different_is_refused_before_it_is_served` |
| A notary or tool of another release serves a run | The release, which ends in a digest of the request templates, is the first thing the notary compares; it answers `release`, which the monitor reports as `ReleaseMismatch`, before the canary is read or any ticket spent | `hyalos-os/attest/tests/notary.rs::adr_0152_a_tool_of_the_release_before_hears_release_and_spends_nothing`, `::capsules_s_06_6_e2_a_run_of_the_old_release_is_refused_and_no_ticket_is_spent` |
| An operator presents a forged record: other inputs under the authorisation, another run told to the notary, a changed body | The audit recomputes the task and checks it against the ticket and the intent, and replay refuses any difference from what the guest gives | `hyalos-os/monitor/src/forgery_tests.rs::record_s_05_7_e2_a_varied_input_under_the_original_authorisation_is_refused`, `::s_03_5_e5_an_operator_who_tells_the_notary_another_run_is_refused`, `hyalos-os/monitor/src/live_tests.rs::connectors_s_04_6_e1_monitor_a_chat_record_replayed_with_a_changed_body_diverges` |
| Test switches weaken a release build | Compiled out, or refused | `hyalos-os/monitor/tests/release_switches.rs::core_s_05_4_every_switch_is_named_only_in_code_built_with_the_feature`, `::core_s_05_4_e2_a_raw_kernel_image_is_refused`, `hyalos-os/connect/tests/release.rs::connectors_5_9_tool_the_override_is_read_only_in_a_test_switches_build` |

The most useful findings are a way from a guest or a task input to anything outside the runner; a
way for the runner to make the holder perform an effect the guest did not ask for, or a second one;
a way for a credential to reach anything but its one tool, or for an effect to reach a destination
the operator did not bind; a run the notary serves over a task the customer did not authorise, for
an operator that does not lie about its intent; a result that replay accepts but the guest did not
produce; and a release build in which a test switch has an effect.

## Interface

**The guest interface: `hyalos.abi/2` for new runs.** [`ABI.md`](../ABI.md) is the contract, with a
section per version; a section is never edited once a backend implements it, and the suite pins each
section's digest (`hyalos-os/monitor/src/abi_tests.rs::capsules_s_02_4_e1_both_interface_sections_hold_their_pinned_digests`).
`hyalos.abi/1` is what every version 1 to 4 record ran under; those records do not carry the name.
`hyalos.abi/2` is pinned, and every new run writes record version 5, which names it in its `abi`
field (ADR-0138). It keeps `/1`'s four imports from module `hyalos` (`read`, `infer`, `effect`,
`return`) and the exports `run` and `memory`, and changes this:

- The inputs file is framed, `hyalos.inputs/2`: at most 4,096 records of any bytes, each at most
  16 MiB. Record 0 is the task's contract, the next `code` records the runtime's code (for the
  MicroPython tasks, the generated SDK and the script), and the rest data. The guest can read
  every record, the contract included.
- The contract (`hyalos-os/audit/src/contract.rs`, canonical JSON bytes only) grants schemas
  (`asks`), effect kinds (`may_touch`), a question limit (`questions`, at most 200, ADR-0140), the
  data it accepts (`accepts`) and the most result bytes (`returns`).
- `infer` takes a schema the contract grants and returns a value of its closed type: `bool` 1 or 0,
  an `int`'s number (a range of at most 100 values, ADR-0142), or a `choice`'s index. The model
  never returns text to the guest.
- `effect` takes a kind the contract grants. What each kind does is in
  [`EFFECTS.md`](../EFFECTS.md), outside the pinned section, so adding a kind leaves it unchanged
  (`hyalos-os/monitor/src/abi_tests.rs::connectors_s_05_6_e1_the_chat_kind_leaves_the_pinned_abi_2_section_as_it_was`).
- New refusals: `BadInputs`, `BadContract` and `InputLimit` at loading, `QuestionLimit` at `infer`,
  `ResultLimit` at `return`.

Both backends, the ordinary process and the kernel image on KVM, are held to `ABI.md` by
`hyalos-os/monitor/src/abi_tests.rs::core_s_01_1_every_call_refuses_as_abi_md_states_on_both_backends`
and the grant tests in `hyalos-os/monitor/src/grants_tests.rs`, and a change to a call fails
`::core_s_01_2_e2_a_limit_raised_without_a_version_change_fails` until the interface gets a new name
(ADR-004 of `hyalos-kernel-core`). The interpreter's settings are the execution profile: new runs
use `hyalos.profile/2`, `wasmi` 2.0.3 (`RECORD.md`, ADR-0134).

**The machine.** `hyalos-os/monitor/src/kvm.rs::start_state`: one virtual CPU, 32 MiB, 64-bit ring
3 (code selector 11, data 19), `CR4` with `PAE` and `TSD`, `RFLAGS` with `IOPL` 3 and interrupts
off, empty GDT and IDT, the User bit on every page entry the kernel may reach, and the page tables
in pages it cannot. `IA32_APIC_BASE` is written to 0 before the start, so KVM does not add the
`APIC` bit to the list below.

**The CPUID list.** `hyalos-os/monitor/src/kvm.rs::allowed_cpuid` gives four leaves, each bit only
where the host has it. Every other bit and leaf reads as zero, or as leaf 1's filtered data where
KVM answers a leaf past the highest:

| Leaf | Exposed |
|---|---|
| `0` | Highest basic leaf `1`; vendor string zeroed |
| `1` | `PAE` only (`EAX` and `EBX`, family, model and APIC ID, are zero) |
| `0x80000000` | Highest extended leaf `0x80000001` |
| `0x80000001` | Long mode and `NX` only |

So the `RDRAND`, `RDSEED`, `RDTSCP` and `RDPID` bits are clear, and no leaf holds host data. Whether
the instructions then fault is the host's (see **Limits**).

**The runner channel, `hyalos.runner/1`.** Internal, with its own version byte
(`hyalos-os/monitor/src/runner.rs::VERSION`). A frame is a 4-byte little-endian length, a version
byte, a type byte (`Boot`, `Reply`, `Input`, `PreInfer`, `PreEffect`, `Infer`, `Effect`,
`Finished`, `Failed`, `Result`) and its fields. `Result` asks the holder whether a result of its
length is granted before any of its bytes are read. Limits: `Boot` 8 MiB (`::BOOT_LIMIT`), a reply
16 MiB and 64 bytes (`::REPLY_LIMIT`), a request 64 KiB and 64 bytes (`::REQUEST_LIMIT`). A reason
is its index in the closed table `::REASONS`, 34 entries in every build. A frame over its limit, of
an unknown type or out of turn ends the run as `KernelFault`.

**The seccomp allow-list.** `hyalos-os/monitor/src/runner.rs::ALLOWED`, installed after the machine
is built and before its first instruction (ADR-0132). Anything else, or any of these outside its
restriction, kills the runner with `SIGSYS`:

| System call | Restriction |
|---|---|
| `ioctl` | Only `KVM_RUN`, only on the virtual CPU |
| `recvfrom` | Only the channel |
| `sendto` | Only the channel, with no address |
| `write` | Only standard error, only under `--trace`, which a release build refuses |
| `mmap` | Only anonymous, never executable |
| `munmap`, `brk` | None |
| `clock_gettime` | Only `CLOCK_MONOTONIC` |
| `close` | None |
| `exit_group` | None |

**Landlock.** `hyalos-os/monitor/src/runner.rs::landlock`, applied after `/dev/kvm` is opened and
before any byte of the run arrives: every file right of ABI 1 is required, and the file, TCP and
scope rights up to ABI 6 are taken where the kernel has them, with no rule granting any back.

**The engine mode.** `HYALOS_LEDGER_DIR` turns it on (`hyalos-os/monitor/src/live.rs::Handed::take`):
the monitor writes its chain in that directory and makes no key there, and takes the files the
engine handed on the descriptors `HYALOS_BINDINGS_FD`, `HYALOS_EFFECT_FD`, `HYALOS_MODEL_FD` and
`HYALOS_TRANSPORT_FD` name, each set only when its descriptor is handed (ADR-0151). It reads only
the bindings line (`hyalos-os/monitor/src/bindings.rs::prepare_handed`). The effect credential goes
to the effect tool, and the model credential and transport key to `attest ask`, which reads them
through `/proc/self/fd` (`hyalos-os/attest/src/main.rs::handed`). A descriptor named with no ledger
directory is refused. Without these variables a hand run keeps its paths under the operator's home.

**The notary link.** TLS 1.3 between `attest` and the customer's notary, each side pinning the
other's self-signed certificate (`Pin` in `hyalos-os/attest/src/lib.rs`; ADR-009 of
`hyalos-kernel-notary`). The operator's first message is `<release> <run> <authorisation> <intent
link>`, the intent link's exact bytes in hex, at most 1,024 bytes
(`hyalos-os/attest/src/lib.rs::MAX_INTENT_LINK`). The notary checks them
(`hyalos-os/attest/src/lib.rs::intended_task`, `hyalos-os/notary/src/bin/notary.rs::spend`) and
answers one word. [`RECORD.md`](../RECORD.md), "The link", states the message, every word and the
order of the checks (ADR-0152).

**The host probe.** `task-kernel probe-host` prints `blocked` or `reachable` for `RDTSC`,
`RDTSCP`, `RDRAND`, `RDSEED` and `RDPID`, each run on a fresh machine with the real start state and
CPUID list, and exits 0 when all are blocked, 1 when any is reachable and 2 when it could not test
(`hyalos-os/monitor/src/probe_host.rs::INSTRUCTIONS`).

## Limits

Each of these is known and accepted for now. A finding that one is worse than stated is in scope.

**Trust and scope.**

- KVM and the host's Linux kernel are trusted. So are the CPU and its microcode.
- Side channels are out of scope, including timing a taken-over kernel controls, such as how long it
  takes to make a request.
- TLSNotary's protocol and cryptography are excluded (ADR-005 of `hyalos-kernel-core`), and so are
  the internals of `rustls`, `rustls-webpki`, `tokio-rustls`, `ring`, `rcgen`, `ureq`, `sha2`,
  `p256` and `k256` (ADR-008 of `hyalos-kernel-core`), and the excluded utility crates
  (`scope.toml`). TLSNotary stays pinned at `v0.1.0-beta.1`.
- The notary's `forge-ticket` and `canary-test-hooks` features are test-only and off by default, and
  so are the other test-only features (**Scope**). The reviewed binaries are built without them, the `attacks` command exists only in a test build, and `forging-notary` and `free-text-ask`
  build only with the test kit's features of those names.
- No `auditor` findings are linked, since none have been run on this code.

**The holder, `attest` and the tools.**

- Only the machine runner is confined. The holder, `attest`, the notary and the connector tools run
  unconfined, as the operator's user, as the engine does (ADR-0132, ADR-0151). The descriptors
  limit what each is handed, not what it could open by path: a flaw in any of them could read any
  file the operator's user can, the credential store included.
- The holder makes itself non-dumpable as the first thing a `live` run does, on every run and before
  it takes a handed descriptor (`hyalos-os/monitor/src/live.rs::not_dumpable`, #619), so no other
  process of that user can open its descriptors through `/proc`. Until then, for the instant between
  `exec` and that call, the descriptors the engine handed it are open in a dumpable process.
- In engine mode the monitor trusts the engine to hand the right files: it checks that each named
  descriptor is an open regular file, and the bindings line's owner and mode, not where they came
  from.
- Kind `0`'s tool has not posted to the real GitHub; its tests use a local responder (the
  `hyalos-kernel-connectors` Retro). Kind `1` posted in the committed live run.
- A hostile data record can still steer the guest within its contract: which closed answers it
  gets, and the one effect body within its kind's template (ADR-008 of `hyalos-kernel-python`). A
  closed answer still carries a little information: one of at most 100 values for an `int`
  (ADR-0142) or 16 for a `choice` (`hyalos-os/audit/src/contract.rs::MAX_CHOICES`), over at most
  200 questions.

**The notary and the record.**

- The notary's check of the intent link (ADR-0152) stops an honest runtime over the wrong inputs. An
  operator who lies, sending an intent link that names the authorised task while running other
  inputs, is served; the audit refuses its record afterwards, by which time its effect may have
  been sent. An operator holding an effect credential can always act outside hyalOS, with no run
  and no record.
- A record does not show that its inputs came from their source, or that its effect was delivered.
  Every version 5 report says so (`hyalos-os/audit/src/report.rs::SOURCE_LIMIT`).
- The notary must be upgraded with the operator's tools: `attest` is 0.3.0, and a notary or tool of
  another release refuses every session `release`, spending nothing (`CHANGES.md`).
- The released verifier `verifier-v0.2.1` reads record versions 1 to 5, as `verifier-v0.2.0` did;
  0.2.1 is built with serde_json 1.0.157 (#639). A customer still holding `verifier-v0.1.0` cannot
  audit a version 5 record.
- The deadline's call time was measured on the one-process path only; the two-machine path is not
  measured, and the question ceiling of 200 is provisional (ADR-0140).
- `RECORD.md`'s "What a pass does not prove" lists the rest, including the hidden bytes of a
  request.

**Randomness and time in a taken-over kernel.**
hyalOS does not claim that a taken-over kernel has no hardware randomness on every host.
The CPUID bits are clear everywhere, but whether `RDRAND`,
`RDSEED` and `RDPID` then fault is up to the host's KVM: AMD's SVM cannot trap `RDRAND` or `RDPID`
at all, and `RDSEED` stays reachable on some Intel hosts (ADR-002 and ADR-009 of
`hyalos-kernel-core`). On such a host a taken-over kernel can read unpredictable values and the
processor ID. It still cannot change a verified result: replay refuses a record whose requests,
effects or result differ from what the guest gives (`hyalos-os/monitor/src/probe_host_tests.rs::core_s_03_4_e1_a_record_whose_question_rdseed_varied_is_refused_as_diverged`,
which shows it only on a host where `RDSEED` is reachable, and elsewhere checks that it faults).
A reachable instruction does not refuse a run. `RDTSC` and `RDTSCP` faulted on every host measured.
Run `task-kernel probe-host` on the host you review. Measured so far:

| Host | `RDRAND` | `RDSEED` | `RDPID` | Where |
|---|---|---|---|---|
| Intel, nested KVM under WSL2 (development host) | blocked | reachable | blocked | This package's dry run, 2026-11-25 |
| `GenuineIntel` Xeon 6975P-C, `kvm_intel` (CI) | blocked | blocked | blocked | CI runs `45547863519`, `45551214113` |
| `GenuineIntel` Xeon Platinum 8573C, `kvm_intel` (CI) | blocked | reachable | blocked | CI run `45556140227` |
| `AuthenticAMD` EPYC 7763, `kvm_amd` (CI) | reachable | reachable | reachable | CI run `45552923599` |

No bare-metal host has been measured.

**The machine.**

- `IOPL` 3 lets the ring 3 kernel run `CLI`, `STI` and `POPF` on the interrupt flag, and use any
  port. Every port exits to the monitor, which answers only `0x1000`. The machine has no interrupt
  controller and no device, so nothing can be delivered.
- The KVM backend refuses a guest over 1 MiB, and only it has a deadline (`Timeout`); the process
  backend has neither (`ABI.md`, "Not part of the interface").
- No record names or hashes the kernel image. A version 1 to 4 record does not name its interface;
  version 5 names `hyalos.abi/2` (ADR-0138).

**The runner.**

- The runner sets its core limit to 0, soft and hard, before any task byte arrives, and refuses
  where it cannot (ADR-0144). A host whose `core_pattern` writes a file gets no core from it, and
  CI shows that. A pipe `core_pattern` still hands the kernel's core to its helper whatever the
  limit: `systemd-coredump` stores none when the limit is 0, but a helper that ignores it keeps the
  task's inputs. The runner is not made non-dumpable, which would stop that too but also stop the
  holder and the tests reading `/proc/<runner>`.
- Landlock's rights after ABI 1 are best effort. The development host has ABI 3, so TCP (ABI 4),
  `IOCTL_DEV` (ABI 5) and the scopes (ABI 6) are not enforced there, and no test records which ABI
  CI's kernel enforces, so `IOCTL_DEV` is untested in CI. The seccomp list blocks sockets, `ioctl`
  other than `KVM_RUN`, and signals on its own.
- The allow-list was measured on the development host and CI's runners, on the pinned toolchain. A
  host, C library or standard library that needs another system call fails closed until it is
  added after a review of that call.
- Splitting the runner out made a run's whole start slower: about 7.0 ms from the run's start to the
  first request, against 3.8 ms before (+85%), from spawning the runner, sending the 2 MB kernel over
  the socket and each request crossing two processes. The core pack's limit, boot to first call,
  stayed within its 20% (about 2.0 ms against 2.1 ms).

**The checks.**

- `cargo xtask hyalos-unsafe` is textual: it does not parse Rust, so `unsafe` in a string or a block
  comment fails it, and `unsafe` that a macro from another crate expands to is not seen by it.
  Third-party `unsafe`, such as `wasmi` 2.0.3's in `wasmi::Error`, is covered through `scope.toml`
  instead (ADR-0133, ADR-0135).
- The audit citations in `scope.toml` are a web search's result on the dates the rows give, not
  proof that no audit exists.
- The presentation differential the pin policy requires before TLSNotary's pin moves does not exist
  yet. The first move adds it.
- `digest.wasm` and `digest-v5.wasm` are reproducible from `guest/src/lib.rs` on the pinned
  toolchain, and `micropython.wasm` from `spikes/438/micropython/build.sh`, which builds twice and
  compares, but no CI check rebuilds any of them.
- `aes` 0.9.0 and `der` 0.8.0, under TLSNotary, are yanked on crates.io with no advisory. They move
  only with TLSNotary's pin.

**`wasmi` 2.0.3.** GHSA-qrr7-2g7f-r9rg named `wasmi` 2.0.2, so new runs use `hyalos.profile/2` on
2.0.3, and profile 1's records replay on 2.0.3 through the checked-equal pair (ADR-0134). A version
5 task identity includes the profile, so a customer authorises it afresh for each run.

**Open issues.** Known, tracked, and not fixed by this package:

- #491: the independent review this package is for. Its scope, which #412 asked for, is
  `scope.toml`.
- #442: whether to prove in zero knowledge that a request's hidden bytes hold no line break.
  ADR-0161 settled #441: the probe sends the eight line-ending pairs that fit, and on the operator's
  runs the provider refused five and read the other three as the approved body. The shape with an
  `x-api-key` header after a junk bearer was not tested and stays a limit (ADR-012 of `hyalos-kernel-notary`).

## Commit under review

`1905e71d5804bf2d51644e3b35563ea474f060bd`

This is `main` when this package was re-pinned, and the commit the releases `v0.1.11` and
`verifier-v0.2.1` were built from: the merge-base of the pull request that re-pins it,
since a file cannot name the commit that adds it. The code under review is that commit. The pull
request changes only this file, so on the commit that merges it this prints nothing:

```bash
git diff --stat 1905e71d5804bf2d51644e3b35563ea474f060bd HEAD -- hyalos-os ':(exclude)hyalos-os/review/README.md'
```

A clone of `main` is at a later commit. Run the commands below from it, since the commit under
review holds the previous version of this file, and run the command above first: while it prints
nothing, hyalOS's code in the clone is the code under review. If it prints anything, the code has
moved since: read the commit above in a separate worktree
(`git worktree add ../under-review 1905e71d5804bf2d51644e3b35563ea474f060bd`), and treat what
changed after it as out of scope. The MicroPython guest is outside `hyalos-os/`; check it the same
way with `git diff --stat <commit> HEAD -- spikes/438/micropython spikes/438/guests`.

## Commands

Run them from a clean clone, at the repository root, on x86-64 Linux, with `git`, `rustup` and a C
compiler installed. The toolchain is pinned in `rust-toolchain.toml` (1.99.1). The first build needs
network access: it downloads every crate from crates.io and fetches TLSNotary and its
dependencies (the `tlsnotary` repositories `tlsn`, `mpz2`, `tlsn-utils` and `rs-merkle`) from GitHub, at the
revisions `hyalos-os/Cargo.lock` pins. Building everything takes several minutes. In the tests the
provider, the notary, GitHub, Discord and OSV are stand-ins; only `hyalos-os/verify/tests/real.rs`
asks the real public log, and skips when it cannot reach it unless `HYALOS_REQUIRE_PUBLIC_LOG` is
set. Tests that need KVM, Landlock or a core file skip without them unless the matching variable is
set, and a skip is not a pass.

**Common setup.**

```bash
git clone https://github.com/hyaloslabs/hyalos.git && cd hyalos
# With no argument, rustup installs the toolchain rust-toolchain.toml names, with its components.
rustup toolchain install
rustup target add x86_64-unknown-none wasm32-unknown-unknown
# The attestation tests run these programs, so they are built first.
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p attest -p hyalos-notary --bins
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-testkit --bin standin
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-testkit --features forge-ticket --bin forging-notary
cargo build --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-testkit --features free-text --bin free-text-ask
```

**On a KVM host.** You need read and write access to `/dev/kvm` (usually membership of the `kvm`
group), and a kernel with Landlock and seccomp. Check both first; each line must print `ok`. The
second asks the confined runner itself to open KVM and apply Landlock and seccomp, and exits non-zero
when it cannot:

```bash
test -r /dev/kvm && test -w /dev/kvm && echo "kvm ok"
cargo run --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel -- machine-runner --check && echo "runner ok"
```

With the variables set, a test that cannot reach KVM or Landlock fails instead of skipping, so a
run that passes has skipped nothing. The core-file test (ADR-0144) also needs a `core_pattern` that
writes a file and a core limit above 0, as CI sets them; this changes a host-wide setting, so do it
only on a host of your own, or leave out `HYALOS_REQUIRE_CORE_FILE` and expect that one test to
print `skipped: … needs a file core_pattern and a core limit above 0`. Run the tests in the
foreground and let them finish.

```bash
# Optional, for the core-file test only (as CI does):
sudo mkdir -p -m 1777 /tmp/hyalos-cores && sudo sysctl -w kernel.core_pattern=/tmp/hyalos-cores/core.%p
ulimit -c unlimited
HYALOS_REQUIRE_KVM=1 HYALOS_REQUIRE_LANDLOCK=1 HYALOS_REQUIRE_CORE_FILE=1 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches
HYALOS_REQUIRE_KVM=1 HYALOS_REQUIRE_LANDLOCK=1 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --test release_switches
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect --test release
HYALOS_REQUIRE_KVM=1 HYALOS_REQUIRE_LANDLOCK=1 cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-audit --test no_stand_in --test no_stand_in_v5 --test no_spike_profile
cargo run --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel -- frame /tmp/hyalos-issues.inputs --lines hyalos-os/evidence/fixtures/issues.tsv
cargo run --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel -- fuzz /tmp/hyalos-issues.inputs 100000
cargo run --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel -- probe-host
```

The four test runs must pass. On the commit under review CI (run `51688737380`) reported, for the
workspace, 891 passed and 6 ignored over 45 test binaries (the ignored ones rewrite committed
evidence and are run only by hand), `release_switches` 9, the connectors' release test 3 and the
audit's default-build tests 4; the workspace step took about eleven and a quarter minutes with a
warm build cache. The fuzzer ends with exit 0 and a line `100000 random requests: …, no crash`. The
probe prints five lines and exits 0 when all five are blocked or 1 when any is reachable; both are
results, to compare with the table under **Limits**. Exit 2 means it could not test.

A KVM host without Landlock is not a supported test host, and the check above fails there. The
runner refuses every run without it (ADR-0132). Only the confinement tests
(`hyalos-os/monitor/src/confine_tests.rs`) and two in `release_switches.rs` name Landlock when they
skip (`needs Landlock`, `needs KVM and Landlock`); the other KVM tests check only `/dev/kvm`, so
expect them to fail rather than skip. How many do has not been measured.

**On a host without KVM.** The same tests, without the variables, keeping their output so each
skipped test can be seen with its reason:

```bash
set -o pipefail
cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches -- --nocapture 2>&1 | tee test.log
grep '^skipped:' test.log
cargo run --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel -- probe-host
```

The tests pass, and each KVM test prints `skipped: <test> needs KVM` (or `needs KVM and Landlock`,
or `needs Landlock`), and the core-file test `needs a file core_pattern and a core limit above 0`.
The probe exits 2 and names the cause.

**The repository's checks** (either host):

```bash
cargo xtask lines
cargo xtask hyalos-unsafe
cargo xtask review-scope
cargo xtask review-package
cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches,hyalos-connect/test-switches -- -D warnings
cargo clippy --locked --manifest-path hyalos-os/Cargo.toml --workspace --all-targets -- -D warnings
# If cargo-deny is installed:
cargo deny --manifest-path hyalos-os/Cargo.toml --config hyalos-os/deny.toml check
```

`.github/workflows/ci.yml`'s `hyalos-os` and `lint` jobs run all of these on every change.

## Findings

**Reporting.** Report a finding privately, as [`SECURITY.md`](../../SECURITY.md) says: on the
repository's **Security** tab, **Report a vulnerability**. Never in a public issue, discussion or
pull request. Name the commit above, the part of the threat model it breaks, and steps or a test that
show it. Never include a real secret.

**Closing.** Each finding is closed in one of two ways, and the finding cites which:

- **Fixed**: by a commit on `main` that fixes it, with a test that fails before the fix. The finding
  cites the fixing commit.
- **Accepted**: by an ADR under `docs/adr/` that states the limit and why it is accepted, and adds it
  to **Limits** here. The finding cites the ADR.

No release or document may claim this review until every finding is closed one of those ways, and
then only for the commit and the scope above. #491 tracks the engagement and
its findings.
