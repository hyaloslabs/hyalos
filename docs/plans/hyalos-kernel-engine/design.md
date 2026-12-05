# Design — hyalOS: the v1 engine runs hyalOS tasks

This design says how the prd is built. It changes nothing the prd asks. Each contract, flow and state names the criteria it serves. Existing code is cited to `context.md` by section; code `context.md` does not name is cited by `path:line` at `f11959f`. Every accepted ADR in `decisions/` is followed: ADR-001 (the first joint use and its command path), ADR-002 (program digest and Cedar), ADR-003 (credentials by descriptor), ADR-004 (how a step ends and the link event), ADR-005 (fetch, then run), ADR-006 (setup in v1's config directory), ADR-007 (the 1,000-line cap), ADR-008 (admitting on the installed `task-kernel`'s facts), ADR-009 (the monitor's ledger directory), ADR-010 (interrupts and held programs), ADR-011 (the monitor's one bindings line), ADR-012 (every hyalOS job's tier), ADR-013 (an unreadable record is not linked) and ADR-014 (the audit, not the notary, refuses altered inputs).

## 1. Architecture

**Where the code lands** (README, To settle). The engine side lives in the existing `hyalos` crate, `core/hyalos/src/`, plus small additions to `hyalos-types`, `hyalos-policy` and `hyalos-engine`. It adds no `core/` crate and no `CORE` edge (context.md §1, `CORE`; S-08.2). Everything that parses task bytes or a contract, or reads a credential's contents, lives in the `hyalos-os/` workspace; the engine reads no task byte and no credential's contents: it copies the guest and inputs, hashes the record file, and parses only its own settings, the bindings lines and the five fact lines, whose budget is separate (ADR-007, Consequences). The engine reaches hyalOS only by starting its installed binaries as processes (context.md §1, "No `core/` crate depends on a `hyalos-os/` crate").

**Shape: a command path of its own, not a workflow shape** (ADR-001, Consequences). `drive` needs a ready substrate, the GitHub App and `provider.keys` before it writes anything (context.md §2.1, `drive` `:62`, `:72`, `:73-79`), and `Runnable::new` accepts only workflows that end in one actor (context.md §2.1, `workflow_run.rs`). A hyalOS task needs none of these. So `hyalos os run` is a new command path beside `drive`. It writes the same events (`task.created`, `job.started`, `job.ended`, `task.completed`) through the same `Engine`. `fix_issue`, `drive`, `Role`, `Manifest`, `WORKFLOW_VERSION` and `Substrate` are not changed (S-02.7, S-06.1 to S-06.3, G1). In S-01.1 and S-01.2, "a workflow with a hyalOS step" means a v1 task whose one job is a hyalOS step (ADR-001, Decision).

**Components.**

| Component | Where | Responsibility | Criteria |
|---|---|---|---|
| `os_cmd` | `core/hyalos/src/os_cmd.rs` (new) | Parses `hyalos os …` commands (§2, C1 to C5). Signing is behind the operator's passphrase, as `agent_cmd.rs` does (`core/hyalos/src/agent_cmd.rs`). | S-02.9, S-07.4, S-07.5, S-09.2 |
| `os_settings` | `core/hyalos/src/os_settings.rs` (new) | Loads and checks the settings file and the store layout (C6, C7). Runs every preflight that happens before `task.created`. | S-01.8, S-09.1, S-04.6 |
| `run_cmd::os` | `core/hyalos/src/run_cmd/os.rs` (new) | The run loop for one hyalOS step: task, job, admission, credential opening, start, wait, stop, end, link. It reuses `Stamps` (`core/hyalos/src/run_cmd/mod.rs:383`), `Failure` (context.md §3) and `Ended` (`core/hyalos/src/run_cmd/report.rs:6`). | S-01, S-02, S-03, S-04, S-05 |
| `os_launch` | `core/hyalos/src/os_launch.rs` (new) | Starts a hyalOS binary from the install directory with the C8 environment, inherited descriptors and working directory, using only safe `std` and `rustix` (no `unsafe`: `Cargo.toml:13-14` forbids it in `core/`). Stops the monitor's whole session, which the monitor makes itself (C9). Modelled on `BrokerProcess::launch_confined` (context.md §3). | S-01.5 to S-01.7, S-03.6, S-09.1 |
| `Engine` additions | `core/engine/src/` | `decide_program`, `start_os_job`, `admit_program` and `end_os_job` (C16), state rules and images (C17). | S-02, S-05 |
| Types additions | `core/types/src/event.rs`, `snapshot.rs` | Two events, one credential tier, schema 27, state 20 (C12 to C14, C17). | S-04.4, S-05.1, S-05.3 |
| Policy additions | `core/policy/`, and the proof in `crates/policy-proof/` | Action `run_program`, its schema entry and one baseline rule (C15), and the symbolic proof that covers the rule. | S-02.1 to S-02.6 |
| Monitor (`task-kernel`) | `hyalos-os/monitor/` | Optional engine paths and descriptors, `task` facts, ledger commands (C8, C9, C10, C19). The hand run keeps its defaults. | S-03.6, S-04.6, S-09.2, S-09.4 |
| `attest` | `hyalos-os/attest/` | Takes the model credential and transport key on descriptors, plus a `pinned` check mode (C9, C19). | S-04.1 to S-04.3, S-04.6 |
| Audit library | `hyalos-os/audit/src/record.rs` | `program_digest` (C11), next to `framed_task` (`hyalos-os/audit/src/record.rs:343`). | S-02.1, S-02.3 |

```mermaid
flowchart LR
  Op[Operator shell] -->|hyalos os fetch / sign / run / show| CLI[hyalos binary: os_cmd]
  CLI --> Set[os_settings: settings file, store layout, preflight]
  CLI --> Loop[run_cmd::os run loop]
  Loop --> Eng[Engine: events.db, state, Cedar]
  Loop --> Lch[os_launch]
  Lch -->|exec from install dir, cleared env, inherited fds named in env| Mon[task-kernel live]
  Lch -->|exec, model credential on stdin| AtP[attest pinned]
  CLI -->|exec| Src[hyalos-source-osv]
  CLI -->|exec| TK[task-kernel task]
  Mon --> Run[machine runner, KVM]
  Mon -->|fds 3 and 4| Att[attest ask]
  Mon -->|fd 3| Eff[effect tool]
  Att --> Notary[customer notary]
  Mon --> PubLog[public log]
  Store[(v1 config dir: hyalos-os/, hyalos-ledger/)] -.opened by.-> Loop
```

**Trusted-core line estimate** (S-08.4, ADR-007). This is an estimate under the `count_rust` and `count_cedar` rules (context.md §1, "Line budgets"). `plan.md` refines it per slice.

| Part | Counted lines, estimate |
|---|---|
| `hyalos-types`: two events, kinds rows, `may_come_from`, `decided_by`, the tier variant, three images (`os_jobs` included) and their upgrade rows | 65 |
| `hyalos-policy`: the `Action` variant, `ALL` and `DECISIONS`, the schema action, the baseline rule | 15 |
| `hyalos-engine`: state refuse and apply arms, four `Engine` methods, `os_jobs`, `through_the_api`, `approvals.rs` | 165 |
| `hyalos`: `os_cmd`, `os_settings`, `run_cmd::os`, `os_launch`, the `permissions_for` arm, two `DECISIONS` rows | 620 |
| **Total** | **about 865 of 1,000** |

No rollback section: this is a Feature, not a Migration or Rewrite.

## 2. Contracts

### Commands (operator-facing)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| C1 `hyalos os fetch <packages> <out> <whole-file>... --guest <guest>` (S-07.5, ADR-005) | The OSV package list, a new output path, the contract then its code files, in order, and the guest | Runs `<install>/hyalos-source-osv <packages> <out> <whole-file>...`, then C10 on `<guest> <out>`. Prints `task <64 hex>` and `program <64 hex>`, exit 0 | Exit 2 for bad usage. Exit 1 with a reason code printed: `os.not_set_up`, `os.binary_missing`, `os.fetch_failed` (connector exit 1), `os.fetch_empty` (connector exit 2; any other exit or a signal is `os.fetch_failed`), `os.facts_unreadable`, and C6's and C18's `os.settings_invalid`, `os.install_unsafe`, `os.helper_timeout` and `os.helper_failed`; `os.helper_timeout` is only for the 30-second helpers (`task-kernel task`), and a connector killed at its 300 seconds is `os.fetch_failed` (Slice 9, 9.4) | Writes no event. Never reads a credential. The connector runs with an environment of exactly `PATH=/usr/bin:/bin` and `HOME=/nonexistent`, no descriptor but its standard streams, and C18's 300-second limit. The customer authorises the printed `task` (RECORD.md:61-70, kept). |
| C2 `hyalos os sign <program>` and `hyalos os revoke <program>` (S-02.9, ADR-002) | A 64-hex program digest and the operator's passphrase for `operator.key` | One `program.decided` event (C12), `stands` true or false. Prints its sequence number | Exit 2 for bad usage. Exit 1 `os.already_signed`, `os.not_signed` (state refusal), or a passphrase or key failure, reported as `core/hyalos/src/agent_cmd.rs` reports one for `agent issue`, with no new code | Both go in `tools_cmd::DECISIONS` as `"os sign"` and `"os revoke"`, so its length goes from 13 to 15 (context.md §2.6, `tools_cmd.rs` `DECISIONS`). Neither has an MCP tool (S-02.8). The pattern is `Engine::issue_agent` (`core/engine/src/engine.rs:856`) and `agent_cmd.rs`. |
| C3 `hyalos os run <guest> <inputs> --authorisation <id> [--minutes <n>]` (S-01, S-07.1, S-07.5) | Guest file, framed inputs file, the customer's 64-character authorisation identifier (not a secret; any other length is a usage error, exit 2), minutes (default 30, as `hyalos run`, `core/hyalos/src/run_cmd/parse.rs:14`; 1 to 1440, anything else a usage error, exit 2) | A v1 task of one hyalOS job (§5, flow 3). Prints the task id, job id, outcome, reason code, `task`, `program` and the record path. Exit 0 when the job succeeded, 1 otherwise, 2 for usage | Refusals before `task.created` (C18, group A), printed with no event written. After `task.created`, every failure ends the job once (C18, group B). | At most one `hyalos os run` at a time, by an exclusive lock on the ledger directory (R8, R9), taken with `try_lock` on the directory's own descriptor, opened read-only, so no lock file is made in it and a held lock refuses at once. Under the lock, the guest and inputs are copied, mode 600, into `<data>/hyalos-os/staging/` (emptied first; `<data>` is v1's data directory, `core/hyalos/src/paths.rs:3`), and C10 reads the copies there. A guest or inputs file that is missing, unreadable, not a regular file or over 64 MiB is refused `os.inputs_unreadable` (group A). Right after `job.started`, and before the monitor starts, the engine renames `staging` to `<data>/hyalos-os/runs/<job id>/`, the run directory, which holds the copies and, after the run, `record`; a failed rename ends the job `failed os.run_dir_failed`. It then writes the marker `<data>/hyalos-os/job`, one `key value` line per field: `job <job id>` at once, and, once the monitor is started, `pid <n>`, `start <n>` (field 22 of `/proc/<pid>/stat`) and `boot <id>` (`/proc/sys/kernel/random/boot_id`). The marker is removed after `job.ended`. The monitor gets the copies, so the facts the engine admitted are about the bytes that run (R3). |
| C4 `hyalos os show <task>` (S-07.4) | A task id | Reads state only. Whether the task is completed. For each job of the task: job id, outcome, reason, and `descriptor_held` when the job is in `os_jobs` (C17). From its link (C13): `task` identity, `program`, `record` SHA-256, link outcome. A held job has no link, so its program digest comes from its `hold.opened` (P6) | Exit 1 `os.no_such_task`, also for a v1 task with no hyalOS job | Prints only what the log holds. It never opens the record. |
| C5 `hyalos os ledger init` and `hyalos os ledger public` (S-09.2, ADR-006) | None | `init` runs `<install>/task-kernel ledger-init <config>/hyalos-ledger` (C19) and makes the key once. `public` runs `ledger-public` and prints the PEM public key for `hyalos-verify --operator-public` | Exit 1 `os.ledger_exists` when `<config>/hyalos-ledger` exists and is not empty, so on a second `init` (ADR-009), `os.ledger_missing` on `public` with no key, and `os.install_unsafe`, `os.helper_timeout` or `os.helper_failed` (C18) from starting the helper | Setup, not a decision: no event (ADR-006, Consequences). |

### Setup and store (operator files)

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| C6 Settings file `<config>/hyalos-os/settings` (S-09.1, S-04.6, ADR-006) | `key = value` lines, exactly these four keys: `install` (absolute directory), `notary_address` (`host:port`), `notary_transport_public` and `notary_signer_public` (the forms `attest` reads today for the same three of `NOTARY_SETTINGS`' five names; context.md §2.5. The other two are C3's authorisation and C7's transport key) | A checked `OsSettings` | Missing file: `os.not_set_up`. `install` or a binary in it with the wrong owner or mode: `os.install_unsafe`. Any unknown key, repeated key or value outside its form: `os.settings_invalid`. A missing notary key: `os.notary_unset`. The message names the key and never echoes the value (S-09.1.e2) | Holds no secret: a closed key set with typed values is what "holds no secret" means. `install` and each binary in it must be a regular file or directory owned by the user or root and not group- or other-writable, as the monitor's `installed` check is (context.md §2.4, `bindings.rs:119-123`). The binaries are never looked up on `PATH`. |
| C7 Store layout in `<config>` (v1's config directory, context.md §2.4, `paths.rs`) (S-03, S-04, S-09.2, ADR-003, ADR-006) | `hyalos-os/settings` (C6). `hyalos-os/bindings`, in today's format (context.md §3, "The operator's effect bindings"). `hyalos-os/model.key`, the bearer credential, in the format `attest` reads today (context.md §2.5, `credential`). `hyalos-os/transport.key`, the operator's transport private key. Each effect credential file that `bindings` names. `hyalos-ledger/ledger-key.pem` and `hyalos-ledger/ledger/`; an existing ledger is moved there with its chain, key and `ledger/` together, and `os ledger init` is then not run | Paths `os_settings` resolves | `os.bindings_unusable` when `bindings` fails C18's `*_unusable` `fstat` rule, is malformed (the engine checks structure only, as the monitor's `parse` does at `hyalos-os/monitor/src/bindings.rs:68-90`: each line is three space-separated fields ending in a newline, the kind is in the engine's copy of `KINDS` (C10), the path is absolute, and no kind has two lines; the place field is copied unchecked, and a bad place fails inside the monitor as `os.monitor_failed`), has no line for the admitted kind, or names a credential path outside `<config>/hyalos-os/` or with `..`; a credential file `O_NOFOLLOW` refuses, such as a symbolic link, is `*_unusable` (C8) | `provider.keys` is untouched and stays the broker's (ADR-0038; S-04.1). `hyalos-ledger/` holds no other key (S-09.2). `notary.pub` is not in the store: it is the customer's verifier input, the notary's signing key from the customer's own record, made once before any run from `notary public`; C6's two notary values come from the same record, the transport value being the `transport <hex>` line the notary prints when it starts (`hyalos-os/attest/src/bin/notary.rs:1302`) (on `bot1` the developer makes it acting as the customer, S-07.6); no run step reads either key back from the notary. How long an authorisation stays valid is the notary's rule; one the notary refuses ends the job `failed os.monitor_failed`. A bindings path outside `<config>/hyalos-os/` is refused, so a `~/.config/hyalos-spike/` file is never used (S-03.4). `docs/operations/` gains a page that maps each `hyalos-spike` file to its place here and names its check command (S-09.3). |

### Process boundaries

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| C8 Engine starts `task-kernel live` (S-01.1, S-01.6, S-01.7, S-03.6, S-04.2, S-04.6, S-09.1) | argv: `<install>/task-kernel live <guest copy> <inputs copy> <run dir>/record <kind \| none>`, where kind is the contract's one `may_touch` kind or `none` (context.md §2.1, `"live"` arm). The environment is exactly: `PATH=/usr/bin:/bin`, `HOME=/nonexistent`, `HYALOS_KERNEL=<install>/hyalos-kernel`, `HYALOS_ATTEST=<install>/attest`, `HYALOS_LEDGER_DIR=<config>/hyalos-ledger`, `HYALOS_NOTARY_ADDRESS`, `HYALOS_NOTARY_TRANSPORT_PUBLIC` and `HYALOS_NOTARY_SIGNER_PUBLIC` from C6, `HYALOS_NOTARY_AUTHORISATION` from C3, and only when handed `HYALOS_BINDINGS_FD`, `HYALOS_EFFECT_FD`, `HYALOS_MODEL_FD` and `HYALOS_TRANSPORT_FD`, each the decimal number of the descriptor the monitor inherits. Working directory is the run directory. The engine starts it in the engine's own process group (no `process_group(0)`), so the monitor can call `setsid` (C9) | The monitor's exit status. Its stdout and stderr pass to the operator's terminal and are never read by the engine | Spawn failure: `os.monitor_start_failed` | The environment is cleared first, so no `HYALOS_TRUST_*`, `HYALOS_TEST_*` or `ANTHROPIC*` variable reaches it (S-01.7.e1, S-01.6.e2). No credential is ever in argv or env (S-01.6). No `unsafe` and no `pre_exec` in `core/`. Every descriptor the engine opens is `O_CLOEXEC`. Right before the spawn the engine clears `FD_CLOEXEC` on only the handed descriptors with `rustix::io::fcntl_setfd` (`rustix` is already a dependency, `core/hyalos/Cargo.toml:25`, and `rustix::io` needs no feature), and closes its copies when the spawn returns. No other thread of the engine starts a process in that window: `os run` starts children from one thread only. The monitor closes every other descriptor above 2 (C9). Each credential and `bindings` is opened `O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK`, as `bindings.rs:90-95` does, so a FIFO cannot block the engine; one that is not a regular file is `*_unusable`. With `may_touch` none, `bindings` is not read and no `HYALOS_BINDINGS_FD` is set; a kind with no line in `bindings` is `os.bindings_unusable`, as is a path with a `..` or any component outside `<config>/hyalos-os/`. The bindings descriptor is a sealed `memfd` (`rustix::fs::memfd_create` with `CLOEXEC` and `ALLOW_SEALING`, `fchmod` to 0600 so the monitor's owner and mode check passes, then `fcntl_add_seals`; Slice 8 adds `rustix`'s `fs` feature) holding only the bindings line for the contract's one `may_touch` kind, copied byte for byte in today's format with its ending newline, which the monitor's parser needs (`hyalos-os/monitor/src/bindings.rs:68-70`); the engine never puts the other lines in it. The argument list and environment name no credential and no path into `<config>/hyalos-os/`; the only config path is `HYALOS_LEDGER_DIR` (S-03.6, ADR-003, ADR-009, ADR-011). |
| C9 Monitor forwards descriptors (S-03.1, S-03.6, S-04.1, S-04.2, S-04.6, S-09.4) | `HYALOS_*_FD` variables from C8 | The effect tool gets the effect credential on descriptor 3, as today (context.md §2.4, `run_tool`). `attest ask` gets the model credential on descriptor 3 and the transport key on descriptor 4, with `HYALOS_MODEL_FD=3` and `HYALOS_TRANSPORT_FD=4` in place of `HYALOS_OPERATOR_TRANSPORT_KEY`. Whatever number the monitor inherits, it places each descriptor at the child's number in that child alone, in the manner of `hand_over` (`hyalos-os/monitor/src/live.rs:200-224`), which places one: for `attest ask`, one `pre_exec` in `live.rs` places both, moving a source already at 3 or 4 to a high number first, then closes every descriptor above 4 | The monitor refuses (exit 1) when a named descriptor is not open, or is not a regular file | In engine mode (`HYALOS_LEDGER_DIR` set), the monitor first calls `setsid`, in `monitor/src/live.rs`, a file already on `UNSAFE_FILES` (`crates/xtask/src/hyalos.rs:25-26`), and exits 1 if it fails. It then closes every descriptor above 2 that no `HYALOS_*_FD` names, and sets `FD_CLOEXEC` on the named ones, before it starts the machine runner (`hyalos-os/monitor/src/runner.rs:501-511`) or `openssl` (`hyalos-os/monitor/src/ledger.rs:38`), so neither inherits one. It reads only the bindings descriptor, never the credential descriptors. While `HYALOS_EFFECT_FD` is set it never opens the bindings line's credential path. With `HYALOS_LEDGER_DIR` set it uses `<dir>/ledger-key.pem` and `<dir>/ledger`, never makes a key, and never reads `HOME`. With `HYALOS_LEDGER_DIR` set, the attested-call settings take the notary values from the environment and the transport key from `HYALOS_TRANSPORT_FD`, and `HYALOS_OPERATOR_TRANSPORT_KEY` is not required (Slice 5, 5.6). With no `HYALOS_*_FD` or `HYALOS_LEDGER_DIR`, every path is today's (S-09.4). |
| C10 `task-kernel task <guest> <inputs>` facts (S-02.1, S-02.3, S-04.7, S-07.5) | Guest and framed inputs | Today's two lines, the task identity then `guest <hex>` (`hyalos-os/monitor/src/main.rs:1010-1020`), and three new lines: `program <64 hex>`, `may_touch <k>` or `may_touch none`, `questions <n>` | Exit 1, printing nothing, for an unparseable contract or one that grants more than one kind, which the monitor also refuses (`hyalos-os/monitor/src/main.rs:826`) | The engine accepts exactly five lines, and treats any non-zero exit or signal as `os.facts_unreadable`, except its own kill at the 30-second helper limit, which is `os.helper_timeout` (C18); each in its fixed form, `may_touch` a kind in the engine's own copy of `KINDS` (context.md §2.2): `core/` cannot depend on `hyalos-os/`, so `core/hyalos/src/run_cmd/os.rs` keeps the list `[0, 1]` as a constant (`NOTIFY` 0 and `CHAT` 1, `hyalos-os/audit/src/record.rs:17-18`), and a test reads `hyalos-os/audit/src/contract.rs:32` and `record.rs` as text, resolves the names in the `pub const KINDS` line through `record.rs`'s `pub const` lines, and fails unless the values are exactly the engine's (Slice 6, 6.8) and at most one. Anything else is `os.facts_unreadable`. Existing consumers read the first line only (`hyalos-os/attest/probes/advisories.sh:119`); three tests pin exactly two lines and change with Slice 1. |
| C11 Program digest (S-02.1, S-02.3, ADR-002) | Profile name (`hyalos_profile::CURRENT.name`, the one `current_task` frames, `hyalos-os/audit/src/record.rs:292`), guest SHA-256, input records 0 to `code` (the contract and its `code` records) | SHA-256 in 64 lowercase hex over the tag `hyalos.program/1`, then version 4's frame: the profile name's length (8 bytes, big-endian), the name, the guest hash as 32 raw bytes, the record count, and each record's length and bytes | None for a contract that does not parse | It is `framed_task` (`hyalos-os/audit/src/record.rs:343`) under its own tag over the first `1 + code` records. No data record is covered (S-02.3.e2), and one changed byte of guest, contract or code changes it (S-02.3.e1). `RECORD.md` gains a "Program digest" section with these bytes, so operator and verifier compute the same value. |
| C19 hyalOS helper modes (S-04.3, S-09.2) | `attest pinned`, with no arguments and the credential on standard input, a regular file (`Stdio::from` an `OwnedFd`, safe `std`); it applies today's `credential()` parse to those bytes (first non-blank line, the part after `=`, surrounding quotes trimmed, `hyalos-os/attest/src/main.rs:181-199`) and gives that value to `pinned_credential`, so a trailing newline is never measured. The engine opens `model.key` twice: one open for `pinned` alone, a second, separate open handed to the monitor, so no read by `pinned` moves the handed file's offset. `task-kernel ledger-init <dir>` and `task-kernel ledger-public <dir>` | `pinned`: exit 0 when `pinned_credential` accepts it (context.md §2.5), 1 otherwise, nothing printed. `ledger-init`: makes `<dir>/ledger-key.pem` (mode 600) and `<dir>/ledger/`. `ledger-public`: prints the public PEM | `ledger-init` exits 1 if `<dir>` exists and is not empty (ADR-009) | `pinned` never contacts a notary or provider. It is started like C8 with a cleared environment, the credential as standard input, and no other descriptor handed. |

### Events, types and policy

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| C12 Event `program.decided { program: Digest, stands: bool, by: Resolution, reason: ReasonCode, signed: Signed }` (S-02.9, ADR-002) | C2; `reason` is `os.program_signed` or `os.program_revoked` | From this event on, `program` stands if `stands`, otherwise not | State refuses `by` other than `Human`, a sign of a digest that already stands, and a revoke of one that does not | A decision: in `decided_by`, in the signature list, in `approvals.rs` `DECISIONS` (9 to 10; context.md §2.2), and in `through_the_api` (`core/engine/src/engine.rs:262`), so only `Engine::decide_program` writes it. Engine origin only. Signed by `operator.key`, so a decision under any other key fails the approvals check (S-02.9.e3). |
| C13 Event `record.linked { job: JobId, task: Digest, program: Digest, record: Digest, outcome: ReasonCode }` (S-05.1, S-05.7, S-05.8, ADR-004) | The record file's SHA-256, computed by streaming the file once, opened `O_NOFOLLOW`. A record that is not a regular file, cannot be read or is over 64 MiB ends the job `failed os.record_unreadable` with no link, whatever the exit, deadline or interrupt (ADR-013) | One link per job | State refuses: an unknown job, a job not ended, a second link for one job, a job not in `os_jobs` (C17) | `task` is the hyalOS task identity, not the v1 `TaskId`. `outcome` is `os.ok`, `os.monitor_failed` or `os.monitor_signalled` only, from the monitor's exit alone: a signal, the engine's own at a deadline or an interrupt included, is `os.monitor_signalled`. The step's reason code is on `job.ended`, not here (S-05.8). No other field exists, so no input, answer, destination or credential can be written (S-05.2). Written only by `Engine::end_os_job`, in the same write as `job.ended`, right after it. `submit_all` runs `through_the_api` on every event (`core/engine/src/engine.rs:601-613`), so `end_os_job` needs its own write of `job.ended`, `record.linked` and `task.completed` (C16) that checks the pair itself, inside Slice 2's estimate. Refused from `submit`, `submit_all` and the broker (S-05.4). |
| C14 `CredentialTier::DescriptorHeld` (serialised `descriptor_held`) (S-04.4, DN10) | — | Every hyalOS job's `job.started` carries it | — | Its doc says a hyalOS tool held the credential, received by descriptor from v1's store, outside the broker: weaker than `BrokerHeld` (context.md §2.3, `CredentialTier`). `drive`'s `job_started` still writes `BrokerHeld` (S-04.4.e2). |
| C14b Schema and job fields (S-05.3, S-05.5) | — | `SCHEMA_VERSION` 27, adding `program.decided`, `record.linked` and the `descriptor_held` tier; no upcast | — | All three land in **one** schema change, so the version is 27 and not 28 (R1). A hyalOS job's `job.started` names substrate `hyalos`, a `SubstrateName` and not a `Substrate` (S-01.1), and attestation `None("attestation.hyalos_record")`, as `broker_substrate` and `no_sandbox` do (context.md §2.1, `step.rs:187-194`). A version 26 log reads unchanged. |
| C15 Cedar `run_program` (S-02.1, S-02.4, S-02.5, S-02.6, ADR-002) | One `PolicyRequest` with `action: RunProgram`, target name `program`, plus one per `may_touch` kind with target name `effect.<kind>`. `job.tainted` true, `job.repo` empty, `budget_tokens` 0, `target.repo` empty, `approved` = the program stands (C12), the other facts false. Each request's principal is the job's `Job` entity and its resource a `Target` whose `name` is `program` or `effect.<kind>` and whose `repo` is empty, so an operator's permit names action `run_program` and may test `resource.name` in a `when`; a permit of `Action::"routine"` covers it too. Slice 3 rewords the `approved` comment in `schema.cedarschema` to say it also means a standing program decision | `Proceed` for every request, or the first denial | — | The schema adds `action run_program in [routine]` with the shared `Facts`, so no fact is added and no existing request changes. The baseline adds `forbid (principal, action == Action::"run_program", resource) unless { context.approved };` as `baseline.program_needs_signature`. `Action::ALL` becomes 14 and `Action::DECISIONS` 2, adding `RunProgram`, so the vocabulary test at `core/policy/src/shipped.rs:206-218`, which asks every action that is not a decision as a capability, leaves it out. `permissions_for` refuses it as it refuses `ReleaseIssue` (context.md §2.2, `github.rs`). Who wrote the data records is never a fact (S-02.6). |
| C16 `Engine` methods (S-02, S-05) | `decide_program(at, program, stands, decider, reason)`; `start_os_job(at, request, job, task_identity)`, which writes `task.created` and the job's `job.started` (substrate `hyalos`, tier `descriptor_held`) in one write, so no hyalOS task exists without its job; `admit_program(&self, program, may_touch) -> Admission`; `end_os_job(at, job, outcome, reason, link: Option<RecordLink>)` | `Admission` is `Admitted`, `Unsigned` (no standing decision) or `Forbidden(reason)`. `end_os_job` writes `job.ended`, then `record.linked` when `link` is given, then `task.completed`, all in one write, so no crash leaves an ended job whose task is open; the held path's gate, `job.ended held` and `hold.opened` are likewise one `rule_gate` write | `os.policy_unavailable` when policies do not load | `admit_program` writes nothing. It checks the standing decision first and then asks Cedar with `approved` set to it, in the shape `release_issue_by_policy` uses (a computed fact in, `judge_request`, write only on allow; that function itself passes `approved: false`, `core/engine/src/engine.rs:938-953`) (context.md §3), so the baseline still forbids an unsigned program under a permit-all policy (S-02.5). |
| C17 State and image (S-05.3, S-02.9) | — | `StateImage` gains `programs: Vec<ProgramImage { program, stands, at }>`, `links: Vec<LinkImage { job, task, program, record, outcome }>` and `os_jobs: Vec<JobId>`, the jobs whose `job.started` tier was `descriptor_held`; `State` gains read accessors `programs()`, `links()` and `os_jobs()`, as `tasks()` and `jobs()` (`core/engine/src/state.rs:432`, `:436`) are, for `os show` (C4) and the restart sweep (R8) (today's `Job` and `JobImage` keep no tier: `core/engine/src/state.rs:64-73`, `core/types/src/snapshot.rs:297-303`). `STATE_VERSION` 20 | — | The upgrade table (`core/types/src/snapshot.rs:424`) gains `(20, "programs", [])`, `(20, "links", [])` and `(20, "os_jobs", [])`, and `core/types/tests/snapshot.rs` gains the version 20 row (`:4`, `:515-517`), so a version 19 image loads (prd NFR, Compatibility). |

### Reason codes

| Name | Inputs | Outputs | Errors | Invariants |
|---|---|---|---|---|
| C18 Reason codes (S-01.3, S-01.8, S-01.9, S-02, S-03.3, S-04.3, S-04.7) | — | **A, before `task.created`** (printed, no event): `os.not_set_up`, `os.settings_invalid`, `os.binary_missing`, `os.kernel_missing`, `os.no_kvm`, `os.notary_unset`, `os.ledger_missing`, `os.facts_unreadable`, `os.busy`, `os.helper_timeout`, `os.install_unsafe`, `os.ledger_unsafe`, `os.marker_unreadable`, `os.inputs_unreadable`. **B, on `job.ended`:** `held` gets `os.program_unsigned` only. `failed` gets `run.interrupted`, `os.policy_forbids`, `os.policy_unavailable`, `os.bindings_unusable`, `os.effect_credential_missing`, `os.effect_credential_unusable`, `os.model_credential_missing`, `os.model_credential_unusable`, `os.model_credential_refused`, `os.transport_key_missing`, `os.transport_key_unusable`, `os.monitor_start_failed`, `os.helper_timeout`, `os.helper_failed`, `os.run_dir_failed`, `os.record_unreadable`, `os.monitor_failed`, `os.monitor_signalled` or `engine.restarted`. `deadline_exceeded` gets `os.deadline`. `succeeded` gets `os.ok`. **C, command refusals** (printed, no event, from C1, C2, C4 and C5): `os.fetch_failed`, `os.fetch_empty`, `os.already_signed`, `os.not_signed`, `os.no_such_task`, `os.ledger_exists`, `os.ledger_missing` (from `public`), `os.helper_timeout`, `os.helper_failed`, `os.install_unsafe`. **Decision reasons** (on `program.decided`, C12): `os.program_signed`, `os.program_revoked` | — | Each is a `ReasonCode` (`core/types/src/reason.rs:27`). Every helper the engine starts before the monitor (`task-kernel task`, `attest pinned`, `ledger-init`, `ledger-public`) is killed after 30 seconds on the monotonic clock (the helper limit and C1's 300-second connector limit are `Duration` parameters of the functions that wait, as the deadline is; the commands pass the constants, so a test passes a short limit and no release path can change them), giving `os.helper_timeout`, so no hang holds the ledger lock: group A for `task-kernel task` (before `task.created`), group B for `attest pinned`, group C for `ledger-init` and `ledger-public`; the connector gets 300 seconds (C1). A helper that cannot be spawned, ends by a signal other than the engine's own kill, or exits outside its contract (for `ledger-init`, any failure other than a non-empty directory; for `ledger-public`, any other than no key; for `attest pinned`, anything but 0 or 1) gives `os.helper_failed`, in the same group as its `os.helper_timeout`; `attest pinned`'s exit 1 stays `os.model_credential_refused`, and for `task-kernel task` only a spawn failure is `os.helper_failed`: its exits and any signal but the engine's own kill stay C10's `os.facts_unreadable`, under `os run` and `os fetch` alike. `os.install_unsafe`: `install` or a binary in it fails C6's owner and mode rule. `os.ledger_unsafe`: `ledger-key.pem` is not a regular file owned by the user with mode 600. No code carries a credential, a path's contents or the monitor's text (S-01.3, S-03.3.e2, S-04.3.e2). `*_unusable` means, by `fstat` alone: not a regular file, the wrong owner, group- or other-accessible, empty, or over 4,096 bytes. The engine never reads a key, so a malformed transport key is found by `attest` during the run and ends `os.monitor_failed`. Any non-zero monitor exit is the one code `os.monitor_failed`. A signal the engine did not send is `os.monitor_signalled` (S-01.9). |

## 3. Domain model

Names follow the glossary in `context.md` §5. "Program" and "program digest" are in the glossary (ADR-002).

```mermaid
erDiagram
  V1_TASK ||--|| JOB : "has one hyalOS job"
  JOB ||--o| RECORD_LINK : "record.linked"
  PROGRAM ||--o{ PROGRAM_DECISION : "program.decided"
  HYALOS_TASK }o--|| PROGRAM : "its records 0..code"
  JOB }o--|| HYALOS_TASK : "runs"
  RECORD_LINK }o--|| PROGRAM : "names"
  RECORD_LINK }o--|| RECORD : "SHA-256 of"
  HYALOS_TASK ||--o{ AUTHORISATION : "customer, at the notary"
  V1_TASK {
    TaskId id
    Digest request
  }
  JOB {
    JobId id
    SubstrateName substrate "hyalos"
    CredentialTier credentials "descriptor_held"
    JobOutcome outcome
    ReasonCode reason
  }
  PROGRAM {
    Digest program "C11"
  }
  PROGRAM_DECISION {
    bool stands
    Resolution by "human"
    Signed signed
  }
  HYALOS_TASK {
    Digest identity "task_v5"
  }
  RECORD_LINK {
    Digest task
    Digest program
    Digest record
    ReasonCode outcome
  }
  RECORD {
    string path "run dir/record"
  }
```

A v1 task's `request` digest for a hyalOS run is the SHA-256 over the bytes of the tag `hyalos.os-request/1` (19 bytes, no terminator), then the hyalOS task identity's 32 raw bytes, then the program digest's 32 raw bytes. These are values C10 has already printed.

## 4. State machines

### hyalOS job (one `job.started` to `job.ended` in a hyalOS v1 task)

```mermaid
stateDiagram-v2
  [*] --> preflight: hyalos os run
  preflight --> refused: group A code, no event
  preflight --> started: task.created, job.started (descriptor_held)
  started --> held_unsigned: no standing decision, gate.answered + job.ended held + hold.opened
  started --> failed_pre: policy forbids, or credential missing or refused
  started --> running: monitor spawned
  running --> ended: monitor exits or is stopped, record hashed
  ended --> succeeded: exit 0, record readable or absent, job.ended (+ record.linked os.ok when readable)
  ended --> failed: non-zero or foreign signal (record.linked if a readable record), or a record the engine cannot read (os.record_unreadable, no link)
  ended --> deadline: monotonic deadline passed, session stopped, record.linked os.monitor_signalled if a readable record
  ended --> interrupted: operator interrupt, session stopped, job.ended failed run.interrupted, record.linked os.monitor_signalled if a readable record
  succeeded --> completed: task.completed
  failed --> completed: task.completed
  failed_pre --> completed: task.completed
  deadline --> completed: task.completed
  interrupted --> completed: task.completed
  refused --> [*]
  completed --> [*]
  held_unsigned --> [*]
```

Serves S-01.1 to S-01.9, S-02.2, S-02.4, S-03.3, S-04.3, S-04.7, S-05.7 and S-05.8. A held task is not completed and is ended by `hyalos cancel` (ADR-0029), as `drive` leaves one (context.md §2.1, `complete`).

Illegal transitions:

- preflight → running: the monitor never starts before `task.created` and `job.started` (S-01.1).
- started → running without `Admitted` from C16 and every needed credential open and checked (S-02.1, S-03.3, S-04.7).
- held_unsigned → running, and failed_pre → running: a refused or held program never starts in this job (S-02.2, S-02.4).
- running → started: a job is never re-admitted. A new attempt is a new `hyalos os run`.
- running → [*] with no `job.ended`: forbidden (prd NFR, Reliability). An engine killed outright is handled by R8.
- ended → a second `job.ended`, or a second `record.linked`: the state refuses both (C13).
- any → `record.linked` before `job.ended` (C13).
- failed, deadline or held → `record.linked` with `os.ok`: `os.ok` only for exit 0. A link after a deadline or interrupt carries `os.monitor_signalled` (ADR-004, C13).
- held_unsigned → completed: only a decision (`hyalos cancel`) ends a held task; after `hyalos os sign` the operator runs `hyalos os run` again (ADR-010).
- completed → any: a completed task takes no further job.

### Program signature

```mermaid
stateDiagram-v2
  [*] --> unsigned
  unsigned --> standing: program.decided stands=true (os sign)
  standing --> revoked: program.decided stands=false (os revoke)
  revoked --> standing: program.decided stands=true (os sign)
```

Serves S-02.1, S-02.2, S-02.9.

Illegal transitions:

- unsigned → revoked: nothing to revoke (`os.not_signed`).
- standing → standing: a second sign of a standing digest is refused (`os.already_signed`).
- revoked → revoked: refused as unsigned → revoked is.
- any → standing by a decider other than `Human`, or under a key other than `operator.key`: refused by the state for a decider other than `Human`, and by the approvals check for the key, which the state never sees (S-02.9.e3).
- any → standing by an MCP tool: no tool writes `program.decided` (S-02.8).

## 5. Flows

### Flow 1: fetch (S-07.5, ADR-005)

```mermaid
sequenceDiagram
  participant Op as Operator
  participant H as hyalos os fetch
  participant S as hyalos-source-osv
  participant T as task-kernel task
  participant C as Customer
  Op->>H: packages, out, contract, code files, --guest
  H->>H: load C6, check install binaries
  H->>S: exec from install dir, cleared env
  S-->>H: exit 0, out written
  H->>T: exec on guest and out
  T-->>H: five fact lines (C10)
  H-->>Op: task <hex>, program <hex>
  Op->>C: task identity
  C-->>Op: authorisation identifier
```

### Flow 2: sign (S-02.9, ADR-002)

```mermaid
sequenceDiagram
  participant Op as Operator
  participant H as hyalos os sign
  participant E as Engine
  Op->>H: program digest, passphrase
  H->>E: decide_program(stands=true, Human, signed by operator.key)
  E->>E: state checks: human, not already standing
  E-->>H: program.decided written
  H-->>Op: sequence number
```

### Flow 3: run (S-01, S-02, S-03, S-04, S-05, S-07.1)

```mermaid
sequenceDiagram
  participant Op as Operator
  participant R as run_cmd::os
  participant E as Engine
  participant A as attest pinned
  participant M as task-kernel live
  participant X as attest ask and effect tool
  Op->>R: guest, inputs, --authorisation, --minutes
  R->>R: check C6 and the ledger directory exist, take the lock, end any leftover job (R8), then the rest of preflight A: C6, binaries, hyalos-kernel, /dev/kvm, ledger key
  R->>R: copy guest and inputs to staging, read C10 facts
  R->>E: start_os_job: task.created + job.started (hyalos, descriptor_held), one write
  R->>R: rename staging to the run directory, write the marker
  R->>E: admit_program(program, may_touch)
  alt Unsigned
    R->>E: rule_gate Manifest gate, job.ended held os.program_unsigned, hold.opened
  else Forbidden
    R->>E: end_os_job failed with Forbidden's reason (os.policy_forbids or os.policy_unavailable), with task.completed in the same write
  else Admitted
    R->>R: when may_touch names a kind, read bindings, copy the admitted line to a memfd and open the effect file; and when questions > 0 the model and transport files (fstat only)
    R->>A: model credential on stdin (when questions > 0)
    A-->>R: exit 0, or 1 gives failed os.model_credential_refused
    R->>M: exec C8, inherited fds; the monitor calls setsid
    M->>X: forward fds per C9
    X-->>M: answers, effect receipt
    M-->>R: exit status
    R->>R: sweep the monitor's session (start time not before the monitor's), hash record if present
    R->>E: end_os_job(job.ended, record.linked, task.completed), one write
  end
  R-->>Op: task, job, outcome, reason, task identity, program, record path
```

When any credential step fails, the job ends `failed` through `end_os_job`, with no link, before the monitor starts (S-03.3, S-04.3, S-04.7). The order of events matches S-07.1.e1: `task.created`, `job.started`, `job.ended`, `record.linked`, `task.completed`.

### Flow 4: stop at the deadline or on an operator interrupt (S-01.4, S-01.5, S-01.9)

```mermaid
sequenceDiagram
  participant R as run_cmd::os
  participant M as monitor session
  participant E as Engine
  loop every 100 ms on the monotonic clock
    R->>M: waitpid, no hang
  end
  alt deadline passed or interrupt set
    R->>M: SIGTERM to the monitor's pid and to the group whose id is that pid, wait up to 5 s
    R->>M: SIGKILL to the pid and to that group
    R->>M: SIGKILL each /proc process whose session is the monitor's pid and whose start time is not before the monitor's
    R->>E: end_os_job deadline_exceeded os.deadline, or failed run.interrupted, with record.linked os.monitor_signalled when a readable record exists, or failed os.record_unreadable when an unreadable one does (C13)
  end
```

The group whose id is the monitor's pid exists only after the monitor's `setsid`; before it, signalling that group fails harmlessly and the signal to the pid still lands. The engine never signals its own group.

Tools and `attest` run in process groups of their own (context.md §3, `live.rs:249`), so the group signal alone misses them. The sweep by session id reaches them, because none of them calls `setsid`. The machine runner shares the monitor's group (`hyalos-os/monitor/src/runner.rs:501-511`). A sweep, with the same start-time guard against a reused pid, also runs after every normal exit, so no tool outlives its step (S-01.5.e1). The interrupt is `Interrupt`'s signal or cancel file (`core/hyalos/src/interrupt.rs:19-26`). An interrupt ends the job `failed` with `run.interrupted`, as every v1 job's does (ADR-010).

## 6. Test strategy

| Level | Proves | How | Fixtures and test data |
|---|---|---|---|
| unit | Event payloads, kinds, origins, schema 27, state 20 upgrade, state refusals, Cedar requests, settings parsing, fact-line parsing, reason mapping | `cargo test --workspace --locked` (`-p hyalos-types`, `-p hyalos-policy`, `-p hyalos-engine`, `-p hyalos`) | Pinned payloads in `core/types/tests/schema.rs`, the all-kinds loop in `core/engine/tests/origin_and_time.rs`, the pinned image in `core/engine/tests/image_records.rs` (context.md §4). A version 26 `events.db` fixture. A permit-all operator policy |
| proof | Under the most permissive operator policy, `run_program` is never allowed without `approved` | `crates/policy-proof` property for `baseline.program_needs_signature` (`crates/policy-proof/src/lib.rs:24`), run in CI | The shipped baseline |
| integration (engine) | The whole run loop against a stub monitor: env, argv, descriptors, deadline, stop, sweep, ending, link, refusals | `cargo test -p hyalos`, with a temporary install directory of shell-script stubs (pattern: `core/hyalos/tests/setup_ask.rs:97`). The stub `task-kernel` prints fixed C10 lines for `task`. For `live` it writes its environment, `/proc/self/cmdline`, `ls -l /proc/self/fd` and fd contents' digests to a file, optionally writes a record, then exits per a scenario file in the install directory. The preflight takes the KVM device path as a parameter, as `drive` takes `detect`, so tests point it at a temp file | Temporary `<config>` with C6 and C7. Token files with distinctive values (for example `TOKEN-KIND0-…`). A stub `attest` for `pinned`. Inputs holding `CANARY-7f3a` |
| integration (hyalOS) | Monitor and `attest` take engine paths and descriptors, keep hand-run defaults, compute the program digest, refuse unpinned credentials | `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features …` (context.md §4), with `HYALOS_REQUIRE_KVM`, `_LANDLOCK` and `_CORE_FILE` set in CI | Committed advisory record and inputs (`hyalos-os/tasks/advisories/`, `hyalos-os/evidence/advisories/`). A local notary as `forgery_tests.rs` builds one. Program-digest test vectors |
| structural | Budgets, crate edges, unchanged manifest bytes, MCP tool list, docs | `cargo xtask lines`, `cargo xtask layout`, `cargo xtask docs`, a `cargo metadata` listing of `core/` crate dependencies, `core/types/tests/manifest.rs`, the `tools_cmd` tests | Baseline 28,594 at `f11959f` |
| developer's run (e2e) | The joint use live on `bot1`: KVM, real notary, real credentials, public log | The developer runs `hyalos os fetch`, authorises as the customer, `hyalos os sign`, `hyalos os run`, `hyalos os show`, `hyalos-verify` with and without `events.db`, and the audit. Recorded in the slice's progress file (context.md §4, "A run that spends real money …") | Operator's credentials in C7, moved by the developer (S-09.3). The developer acts as the customer (S-07.6) |

Level of each example row:

| Example rows | Level |
|---|---|
| S-01.1.e1, S-01.2.e1, S-01.3.e1, S-01.3.e2, S-01.4.e1, S-01.5.e1, S-01.6.e1, S-01.6.e2, S-01.7.e1, S-01.7.e2, S-01.8.e1, S-01.8.e2, S-01.9.e1, S-01.9.e2 | integration (engine) |
| S-02.1.e1, S-02.2.e1, S-02.3.e1, S-02.3.e2, S-02.4.e1, S-02.4.e2, S-02.6.e1, S-02.9.e1, S-02.9.e2 | unit (`admit_program`, state) and integration (engine) for "the monitor starts or does not"; S-01.1.e1, S-02.1.e1 and S-02.6.e1 at the integration level in Slice 8, since their program needs its kind `1` credential |
| S-02.5.e1 | unit and proof |
| S-02.9.e3 | unit (approvals check over a log with a decision signed by another key) |
| S-02.7.e1, S-02.8.e1 | structural |
| S-02.8.e2 | integration (engine): the MCP server refuses an unknown or approving tool call |
| S-03.1.e1, S-03.2.e1, S-03.3.e1, S-03.3.e2, S-03.4.e1, S-03.5.e1, S-03.6.e1 | integration (engine) |
| S-03.6.e2 | integration (hyalOS): the effect tool reads descriptor 3 and the monitor never read it |
| S-03.1.e1 (the tool posts) | developer's run |
| S-04.1.e1, S-04.2.e1, S-04.6.e1 | integration (hyalOS) for `attest` reading descriptors and not opening `hyalos-spike`. Integration (engine) for env and argv |
| S-04.3.e1, S-04.3.e2 | integration (hyalOS) for `attest pinned`. Integration (engine) for failing before the monitor starts |
| S-04.4.e1, S-04.4.e2 | integration (engine) and unit (`drive` still writes `BrokerHeld`) |
| S-04.5.e1 | developer's run, then the existing attestation check over its presentations |
| S-04.6.e2, S-04.7.e1, S-04.7.e2 | integration (engine) |
| S-05.1.e1, S-05.2.e1, S-05.2.e2, S-05.7.e1, S-05.8.e1, S-05.8.e2 | integration (engine): a byte search of `events.db` for the canary, the destination and the token |
| S-05.3.e1, S-05.3.e2, S-05.4.e1, S-05.4.e2, S-05.5.e1 | unit |
| S-05.6.e1, S-05.6.e2, S-05.6.e3 | developer's run on the joint-use record, and integration (hyalOS) on the committed advisory record with no `events.db` anywhere |
| S-06.1.e1, S-06.2.e1, S-06.3.e1, S-06.3.e2 | integration (engine): existing `fix_issue`, actor and workflow tests unchanged, plus one run with no C6 file and no KVM device |
| S-07.1.e1, S-07.2.e1, S-07.4.e1, S-07.5.e1, S-07.6.e1 | developer's run. S-07.4.e1 also integration (engine) for `os show` |
| S-07.3.e1 | integration (engine): a stub exits 1 with no record. Developer's run with the notary stopped |
| S-07.5.e2 | integration (hyalOS) against a local notary: the audit refuses a record served on inputs one byte different from those authorised (ADR-014) |
| S-08.1.e1, S-08.1.e2, S-08.2.e1, S-08.3.e1, S-08.4.e1, S-08.4.e2 | structural (S-08.4.e2 at slicing) |
| S-09.1.e1, S-09.1.e2, S-09.2.e1, S-09.2.e2 | integration (engine). S-09.2 also integration (hyalOS) for `ledger-init` |
| S-09.4.e1, S-09.4.e2 | integration (hyalOS) |

S-09.3 has no example row. Its operations page is checked structurally: it exists, it names every C7 file and `cargo xtask docs` passes.

## 7. Risks

| # | Risk or assumption | Mitigation |
|---|---|---|
| R1 | Adding `program.decided`, `record.linked` and `descriptor_held` in different slices would bump `SCHEMA_VERSION` past 27, against S-05.3. | One slice makes the whole schema change (C14b). Later slices only use it. |
| R2 | The trusted core goes past the 1,000-line cap (ADR-007). The estimate is about 865. | Contract parsing, digesting and credential checks stay in hyalOS (C10, C11, C19). `plan.md` estimates each slice. A slice that would pass the cap stops for the developer (S-08.4.e2). |
| R3 | The engine admits on facts printed by `task-kernel task` (C10), a process that reads stranger-written data records. | The binary comes only from the operator-controlled install directory (C6). Output is five fixed-form lines, strictly parsed. The engine copies guest and inputs into `staging/`, which becomes the run directory (C3), first and gives the monitor the same copies. The monitor enforces the contract itself at run time. ADR-008 accepts this boundary. |
| R4 | A tool that calls `setsid` would escape the session sweep. | hyalOS's tools and `attest` do not (`hyalos-os/monitor/src/live.rs:249` uses `process_group` only). Each tool has a 35-second limit (context.md §2.4). An integration test spawns a grandchild in its own group and checks it is gone. |
| R5 | Existing operator policies have no `permit` for `run_program`, so the first joint use is `failed os.policy_forbids`. | The operations page (S-09.3) shows the permit. The developer's run approves a policy that permits it, effect kind included. |
| R6 | The engine holds open descriptors to secrets for the life of a step (ADR-003, Consequences). | All opened `O_CLOEXEC`. `FD_CLOEXEC` is cleared on the handed ones only for the monitor's spawn, with no `unsafe` (C8), and the engine's copies are dropped when the spawn returns (C8), well within the life of a step that ADR-003 allows. The security page Slice 10 writes under `docs/security` says so, and `cargo xtask docs` checks its citations. |
| R7 | The developer's earlier live runs used a monitor built with `test-trust` (`hyalos-os/attest/probes/advisories.sh:111`). An install built that way would trust test logs. | The operations page gives the install's build command: `--release`, no `--features`, its own `--target-dir`, never `hyalos-os/target/release`, which the test commands build with test features (Slice 10, 10.2). C8 passes no `HYALOS_TRUST_*` variable (S-01.7). |
| R8 | An engine killed outright (`SIGKILL`) leaves a `job.started` with no `job.ended`. | The marker `<data>/hyalos-os/job` (C3) is written and removed under the exclusive lock. The next `hyalos os run` takes the lock, finds a marker whose job has not ended, when the boot id is today's, kills every process whose session id is the marker's pid and whose start time is not before the marker's, and waits at most 5 seconds (a `Duration` parameter, as C18's limits are), polling `/proc`, until none remains (after a reboot no process of it can remain, so nothing is killed). A process that still remains refuses the run `os.busy` (group A) and leaves the marker, so the next run tries again. The process whose pid and start time are the marker's own is killed too, so a monitor killed before its `setsid` is still found. A marker with a job id and no pid (the engine died before the monitor started) has nothing to kill. A marker that does not parse refuses the run `os.marker_unreadable` (group A), for the operator to inspect and remove; a marker naming a job that has already ended is removed. Under the same lock it also ends every job in `os_jobs` (C17) that has no `job.ended`, marker or not, since under the lock no other run can be live: it kills every process whose working directory (`/proc/<pid>/cwd`) is that job's run directory and that leads its own session with no controlling terminal (`/proc/<pid>/stat` session field equal to its pid, `tty_nr` 0), as the monitor does after `setsid`, with that session, so a monitor started before its pid reached the marker is found too and an operator's shell in that directory is not. Then it and only then ends each such job `failed engine.restarted` before preflight, with no link, since the engine never saw the monitor's exit, and completes its task in the same write, as `end_os_job` does for any failed job. A monitor that outlived its engine is therefore stopped before the next run writes the ledger (R9). |
| R9 | Two runs on one ledger would interleave the public chain. | C3's exclusive lock on `hyalos-ledger/`. A second run is refused `os.busy`. |
| R10 | Code that reads the log (`list_tasks`, learnings, `status`) may assume every task has an actor job or substrate. | An integration test runs `hyalos tasks`, `hyalos learnings` and `hyalos status` over a log that holds a hyalOS task. |
| R11 | Anthropic's bearer credential lengths may have changed since ADR-0141 (prd Assumptions). | `attest pinned` (C19) fails closed. The developer measures the key during the move (S-09.3). |
| R12 | The monitor's new optional paths break hand runs or the connectors pack's evidence (S-09.4). | Every new path is only used when its variable is set. `replay identical` on the committed record, and a hand-run default test (S-09.4.e1, e2). |
| R13 | A partly written record (monitor killed mid-write) is linked. | The link names exactly the bytes that exist, with a non-`ok` outcome. The verifier rejects it on its own (S-05.6.e3). |

## 8. Pre-mortem

| # | Failure story | Maps to |
|---|---|---|
| P1 | Two slices each bumped the schema, the log said 28, and S-05.3's tests were edited to match. | R1. Stop condition in the slice that adds the events: every schema change lands in it. |
| P2 | The adapter grew past 1,000 lines and an unplanned refactor took lines out of `drive`, breaking `fix_issue`. | R2. S-06 tests unchanged. Stop condition in every engine slice: an estimate past the cap stops for the developer. |
| P3 | A credential showed up in `/proc/<pid>/environ` because `attest` still read `HYALOS_OPERATOR_TRANSPORT_KEY` as a path, and an operator put the key itself there. | C9: the variable is replaced by a descriptor in engine mode. S-01.6.e1 and S-04.2.e1 tests. Stop condition in the slice that changes `attest`: no secret-bearing variable remains in engine mode. |
| P4 | Tools survived a deadline and posted an effect after `job.ended deadline_exceeded`. | R4, flow 4's sweep, and the S-01.5.e1 test. |
| P5 | The joint use failed on `bot1` because the monitor looked for `$HOME/.config/hyalos-spike` and found `/nonexistent`. | C9 invariants and R12. Stop condition in the slice that runs the joint use: any `hyalos-spike` open is a stop, not a workaround. |
| P6 | The operator could not tell why a run was held, because the hold named no program. | The `hold.opened` inputs digest is the program digest. C3 prints it. `os show` lists it. ADR-010: the held task stays held until `hyalos cancel`, and the operator runs `hyalos os run` again after signing. |
| P7 | A permit-all policy ran an outsider's program because the engine skipped Cedar after finding no decision and the baseline rule had a typo. | The proof level (`policy-proof` property) and S-02.5.e1. |
| P8 | `hyalos tasks` crashed on a task with no actor. | R10. |
| P9 | Admission trusted a swapped inputs file. | R3: the copy into `staging/`, which becomes the run directory (C3). Stop condition in the run-loop slice: the monitor gets only the copies. |

## Modifier: security

**Assets.** The model bearer credential, the operator transport private key, each effect credential (`<config>/hyalos-os/`, C7); the hyalOS ledger key (`<config>/hyalos-ledger/`); `operator.key`, whose signature makes a program decision (C12); the event log's integrity; the customer's task data, which must not reach the log (S-05.2).

**Entry points.**

| Entry point | Who controls it | Mitigation | Criteria |
|---|---|---|---|
| Data records fetched from OSV | Strangers | They never gate admission (ADR-002); they reach `task-kernel task` and the monitor only, which parse them under hyalOS's existing contract checks (ADR-008) | S-02.6 |
| Guest, contract and code records | Anyone who hands the operator a program | Run only when an operator decision names their digest, and the Cedar baseline forbids `run_program` otherwise; a permit-all policy cannot remove it | S-02.1–S-02.5, S-02.9 |
| `hyalos os sign` and `revoke` | The operator only | Decision commands in `tools_cmd::DECISIONS`, behind the operator's passphrase, no MCP twin; signatures checked by `approvals.rs` | S-02.8, S-02.9 |
| The monitor's exit status and printed text | The hyalOS install, exposed to task data | The engine reads only the exit status and the record file's hash; no text is copied (C13, C18) | S-01.3, S-05.2 |
| `task-kernel task` fact lines | The hyalOS install | Five fixed-form lines, strictly parsed, over copies the monitor then runs (C10, ADR-008) | S-02.1, S-02.3 |
| The engine's environment | The operator's shell | The monitor starts with a cleared environment and an explicit list (C8); no `HYALOS_TRUST_*`, `HYALOS_TEST_*` or provider variable passes | S-01.6, S-01.7 |
| Files in `<config>/hyalos-os/` | The operator | Credential files opened, never read, by the engine; `bindings` read for the admitted kind's line only (ADR-011); ownership and mode checked as the monitor's `installed` check does; bindings may not point outside it | S-03.3, S-03.4, S-03.6 |

**Mitigations by threat.** A credential leak through the environment, an argument, `Debug`, an error or a log line: descriptors only (ADR-003, C8, C9), reason codes only (C18), and integration tests that read `/proc/<pid>/environ`, `cmdline` and `events.db` for planted values (S-01.6.e1, S-04.2.e1, S-05.2.e1). A tool outliving its step to post an effect late: the session sweep (flow 4, R4). A swapped inputs file between admission and run: the copies (R3). A forged program decision: the operator-key signature check (S-02.9.e3). A test-trust monitor in production: the environment allow-list and the operations page (R7). The new trust placed in the hyalOS install is recorded in ADR-008 and in the security page this pack adds under `docs/security`, which `cargo xtask docs` checks.

**Auditor findings.** None run for this pack.

## Modifier: integration

| Outside part | Contract | Failure modes | Timeouts and retries | How tests fake it |
|---|---|---|---|---|
| `task-kernel live` (monitor) | C8 argv, environment and descriptors; exit status; record file | Spawn failure, non-zero exit, signal, overrun, killed engine | The run's `--minutes` on the monotonic clock, `SIGTERM` then `SIGKILL` after 5 s and a session sweep (flow 4); no retry | Shell-script stub in a temporary install directory (design §6, integration (engine)) |
| `task-kernel task` | C10 five lines | Unparseable contract, malformed output, a hang | 30 seconds on the engine's monotonic clock, then `SIGKILL` and `os.helper_timeout` (group A); no retry | The same stub prints fixed lines |
| `attest pinned` | C19: credential on standard input, exit 0 or 1 | Refused credential, missing binary, a hang | Exit 1 is `failed os.model_credential_refused`; a missing binary is preflight's `os.binary_missing`; a spawn failure, a signal or another exit is `failed os.helper_failed`; after 30 seconds, `SIGKILL` and `failed os.helper_timeout` (group B); no retry | Stub `attest` |
| `hyalos-source-osv` | C1: `<packages> <out> <whole-file>...`, exit 0, 1 or 2 | OSV down (1), no advisory (2), a hang | 300 seconds, then `SIGKILL` and `os.fetch_failed`; the fetch command never retries | Stub connector; the real one in the developer's run |
| Customer's notary | Settings from C6; authorisation identifier from C3 | Unreachable, refusal (identifier unknown, spent, not this run's or not the newest round). It never sees the run's inputs, so inputs other than those authorised are served and refused by the audit afterwards (ADR-014) | Owned by `attest` and the monitor today; the engine adds none | A local notary as `forgery_tests.rs` builds one (integration (hyalOS)); a stopped notary in the developer's run (S-07.3) |
| Public log and timestamp calendar | The monitor's, unchanged | Unreachable | The monitor's own; on failure after the record, the link names it with the failure code (ADR-004) | Not faked by the engine; the hyalOS job's existing tests |
| Model provider and effect destinations | Unchanged from the connectors pack | 401, outage, 35-second tool limit | The tools' own | The connectors pack's stand-ins; the developer's run |

## Modifier: data

**Schema change, expand only.** One step, in one slice (R1): `SCHEMA_VERSION` 26 to 27 adds the events `program.decided` (C12) and `record.linked` (C13) and the `CredentialTier` value `descriptor_held` (C14), with no upcast, since no older payload changes. `STATE_VERSION` 19 to 20 adds `programs`, `links` and `os_jobs` to `StateImage` with empty defaults in the upgrade table (C17). There is no contract step: nothing is removed.

**Backfill.** None. Older logs hold no hyalOS run.

**Deploy order.** The binary that writes version 27 is the one that reads it; a version 26 log and a version 19 image load unchanged (S-05.5). No hyalOS change is needed for the schema step.

**Rollback.** A binary built before this change refuses a log that holds a version 27 event, as for every schema bump (ADR-0023). Rollback is therefore to keep the new binary or restore the log backup taken before the first hyalOS run (`hyalos log backup`, `core/hyalos/src/log_cmd.rs:90`). The operations page says to take one.

## Modifier: public-api

**Consumers.** The operator (the `hyalos os …` commands, the settings file, the store layout, the event kinds in `hyalos log` output); the customer (the program digest's bytes in `hyalos-os/RECORD.md`, `hyalos-verify`, which does not change); readers of `events.db` (the two new event kinds).

**Versioning.** Events: `SCHEMA_VERSION` 27 (ADR-0019, ADR-0023). State: `STATE_VERSION` 20 (ADR-0026). The program digest is tagged `hyalos.program/1`; a change to its bytes is a new tag. The settings file has a closed key set; a new key is a new documented key, and an unknown key is refused (C6). The `hyalos os` command names are new and listed in `tools_cmd::COMMANDS` or `DECISIONS` as each requires.

**Deprecation.** None: nothing existing changes. Hand runs from `hyalos-os/` keep today's paths (S-09.4); this pack does not deprecate them.

**Compatibility tests.** Pinned payloads for both events in `core/types/tests/schema.rs`; the state-image pin in `core/engine/tests/image_records.rs`; a version 26 log fixture that loads (S-05.5.e1); the manifest pin unchanged (S-02.7.e1); program-digest test vectors in `hyalos-os/audit`; `replay identical` on the connectors pack's committed record (S-09.4.e1).
