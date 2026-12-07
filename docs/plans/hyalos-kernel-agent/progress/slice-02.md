# Slice 2 — The hyalOS start helper

| | |
|---|---|
| **Status** | done |
| **Issue** | #627 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-07 |

hyalOS's operator side is **9,783** lines, within the 12,000 budget. The helper adds 267 to `connect`, which was 500 before, and `core/` is unchanged. The count is a replay of `crates/xtask/src/hyalos.rs`'s `counted` and `count_rust`; CI's `lint` job runs `cargo xtask lines`.

## Preflight

Checked against the branch's tree at `0753861`, which is `main` after Slice 1. No difference touches this slice's Contracts.

| Citation | Holds? |
|---|---|
| `hyalos-os/connect/src/bin/hyalos-source-osv.rs:1-5`: arguments `<packages> <out> <whole-file>...`, exit 0, 2 or 1 | Holds |
| `core/hyalos/src/os_cmd.rs:127-135`: the exit-code mapping, and `:136` `read_facts` | Holds. The match is at `:131-135`, the `os.helper_timeout`-as-signal arm at `:127-128`, and `read_facts` at `:136` |
| `core/hyalos/src/os_launch.rs:36` `HELPER_LIMIT` 30 s; `:84` kill and wait; `:50-58` `PATH` alone; `:60-66` `PATH` and `HOME=/nonexistent` | Holds |
| `core/hyalos/src/os_settings.rs:85-93` `binary`; `:99-104` `install_safe` | Holds |
| `core/hyalos/src/run_cmd/os.rs:50` `KINDS`; `:105` `Facts::parse`; `:392-400` `read_facts` | Holds |
| `hyalos-os/audit/src/contract.rs:32` `KINDS: [i32; 2] = [NOTIFY, CHAT]`; `record.rs:17-18` | Holds |
| `core/hyalos/tests/os_run.rs:972-993`: the KINDS pin test | Holds |
| `hyalos-os/monitor/src/bindings.rs:96`, `:101-102` | Holds |
| `hyalos-os/connect/Cargo.toml`: `ureq` and `serde_json` only, no `libc` or `rustix` | Holds |
| `hyalos-os/review/scope.toml:14-17`; `crates/xtask/src/hyalos.rs:17` `BUDGET` 12,000 | Holds |
| `.github/workflows/ci.yml:279`, `:280`, `:297`: the hyalOS job's clippy and test commands | Holds |
| `docs/operations/hyalos-tasks.md:36`, `:40`: the install step | Holds |

## Acceptance

`cargo` does not run on the developer's host. CI's `hyalos-os` job is the evidence for the build, the lints and the tests. Its run on this PR is recorded in the PR.

| ID | How it is shown |
|---|---|
| S-01.1 (helper side) | `s_01_1_e1_four_packages_give_the_two_digest_lines` (`hyalos-os/connect/tests/task_start.rs`). Four package lines give `task <TASK>` and `program <PROGRAM>`, the stand-in `task-kernel`'s fact lines. The waiting directory holds `guest` (the setup's guest), `inputs` (the stand-in connector's output) and `packages`, unchanged. The connector was given `<packages> <waiting>/inputs <contract> <code>` with the environment `PATH` and `HOME=/nonexistent` alone. `task-kernel` was given `task <waiting>/guest <waiting>/inputs`. Also `local_2_5_a_quick_start_leaves_guest_and_inputs` in the helper's source. |
| S-01.1.e1 | The same test |
| S-01.2 (helper side) | `s_01_2_e1_nosuch_is_unknown`: `nosuch`, and a setup directory that does not exist, give `os.task_unknown`, and the connector never starts (no `source.log`). `local_2_1_a_bad_name_is_unknown` covers names outside the grammar. |
| S-01.2.e1 | The same test |
| S-01.5 (helper side) | `s_01_5_e1_the_connectors_exit_codes_are_mapped`: the stand-in's `fail` (exit 1), `other` (exit 3) and `signal` (`kill -9`) give `os.fetch_failed`, and `empty` (exit 2) gives `os.fetch_empty`. Each stand-in writes part of `inputs` first, and no `inputs` or `guest` is left afterwards. `task-kernel` never starts. A connector killed at its limit is `local_2_5_a_fetch_past_its_limit_is_killed`. |
| S-01.5.e1 | The same test |
| 2.1 | In `tests/task_start.rs`: `local_2_1_a_symbolic_link_is_unusable`, `local_2_1_mode_644_is_unusable`, `local_2_1_an_unknown_key_is_unusable` (a `url` line), `local_2_1_a_missing_guest_is_unusable`, `local_2_1_a_bad_name_is_unknown` (`../x` naming a well-formed file outside the directory, `Advisories`, 33 characters, empty), `local_2_1_a_bad_line_is_unusable` (`..` in a path, a relative path, `guest` not first), `local_2_1_a_directory_is_unusable`, `local_2_1_a_group_writable_guest_is_unusable`, `local_2_1_a_group_writable_whole_file_is_unusable`, `local_2_1_a_missing_whole_file_is_unusable` and `local_2_1_mode_400_is_accepted`. Every refusal leaves no `source.log`. In the helper's source: `local_2_1_another_owner_is_refused` (the owner comparison, of two uids, root included), `local_2_1_empty_is_refused` (0 bytes), `local_2_1_oversize_is_refused` (4,097 bytes), `local_2_1_a_linked_or_foreign_guest_is_unusable` (a linked guest and whole file, another owner, a missing guest, directly and through a setup file) and `local_2_1_the_grammar_is_one_guest_then_files`. That makes 16 `local_2_1_` tests. |
| 2.2 | `git diff --stat main...HEAD -- core/ hyalos-os/Cargo.toml hyalos-os/Cargo.lock` prints nothing. hyalOS's operator side is 9,783, within 12,000 (CI's `lint` runs `cargo xtask lines`). |
| 2.3 | `hyalos-task-start` is a `[[bin]]` in `hyalos-os/connect/Cargo.toml`, and the workspace and lockfile are unchanged. The helper reads `args_os` and `current_exe` and no environment variable. It has `#![forbid(unsafe_code)]`. |
| 2.4 | `docs/operations/hyalos-tasks.md:36` installs `hyalos-task-start`. `:40` lists it among the programs the engine starts from `<install>`, and says that it starts `hyalos-source-osv` and `task-kernel` from its own directory. |
| 2.5 | In the helper's source: `local_2_5_a_fetch_past_its_limit_is_killed` (a stand-in that writes part of `inputs` and execs `sleep 30`, under a 1-second limit: `os.fetch_failed`, no `inputs`, its pid gone from `/proc`), `local_2_5_a_slow_task_kernel_is_killed` (`os.helper_timeout`, its pid gone) and `local_2_5_the_fetch_limit_is_300_seconds` (which also pins the 30-second helper limit). |
| 2.6 | In `tests/task_start.rs`: `local_2_6_a_missing_source_osv_is_refused` and `local_2_6_a_missing_task_kernel_is_refused` (`os.binary_missing`), and `local_2_6_a_group_writable_source_osv_is_refused` and `local_2_6_a_group_writable_task_kernel_is_refused` (`os.install_unsafe`). None starts the connector. In the helper's source, `local_2_6_a_setuid_run_is_refused` passes `same_user` two differing uids and gets `os.install_unsafe`. |
| 2.7 | `local_2_7_the_helpers_kinds_are_the_monitors` reads `contract.rs`'s `KINDS` and resolves `NOTIFY` and `CHAT` through `record.rs`, as `core/hyalos/tests/os_run.rs:972-993` does, and compares them as integers with the helper's `[u32; 2]`. `local_2_7_facts_are_read_as_core_reads_them` pins the fact-line reading: a kind outside `KINDS`, a non-canonical number, uppercase hex and a missing final newline are each refused. |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI's `hyalos-os` and `lint` jobs are the evidence for every `cargo` line | A cold `hyalos-os` build crashes the developer's WSL VM | n |
| The helper writes `guest` beside `inputs` | It also removes the `guest` copy, not only `inputs`, on every failure path | A refused start leaves only `packages`, which the runner wrote. Core removes the whole directory on a refusal anyway (design.md §2.3) | n |

## Decisions

- **Spawn failures.** A connector that cannot be started or waited for is `os.fetch_failed`. A `task-kernel` that cannot be started or waited for is `os.facts_unreadable`. Core's `os.helper_failed` is not in the helper's list of codes, and these are the nearest codes that list holds.
- **Wrong argument count.** The helper answers `os.task_unusable` when it is not given exactly four arguments. That is checked after its own user, and before its binaries. Core always passes four.
- **A name that is not UTF-8** is `os.task_unknown`, as one outside the grammar is.
- **`..` is refused as a substring of a path**, not only as a component. That is the stricter reading of "no path holds `..`".
- **The pending inputs.** A failure removes `inputs.pending` too: the name the connector's `publish` uses for a file it has not yet published.
- **`started` takes both limits**, so the unit tests drive the connector and `task-kernel` timeouts through the same function production calls.
- **The review package is not edited.** `hyalos-os/review/README.md` describes the commit under review, and the helper is not in that commit. The package is re-pinned at a release.

## Discoveries

- **For Slice 3:** the helper prints its two lines with a final newline, and a reason code is one line `<code>\n` with exit 1. The helper's own spawn failures map as the Decisions above say, so core reads `os.helper_failed` only when it cannot start or read the helper itself.
