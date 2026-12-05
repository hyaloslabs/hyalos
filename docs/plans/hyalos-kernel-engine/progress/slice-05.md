# Slice 5 — The monitor and attest take engine paths and descriptors, and hand runs are unchanged

| | |
|---|---|
| **Status** | done |
| **Issue** | #592 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `a33f923`.

| Citation | Holds? |
|---|---|
| `hyalos-os/monitor/src/live.rs:76-82` (`NOTARY_SETTINGS`), `:93-110` (`Attest::from_env`, five names) | Holds |
| `hyalos-os/monitor/src/live.rs:200-224` (`hand_over`, one descriptor onto 3), `:226-310` (`run_tool`, now ending at 296), `:409-433` (`effect`, ending at 430) | Holds |
| `hyalos-os/monitor/src/live.rs:351-401` (`infer` passes the settings and does not clear the rest of the environment, `:381`) | Holds |
| `hyalos-os/monitor/src/bindings.rs:16` (`BINDINGS` under `$HOME`), `:68-90` (`parse`), `:128-164` (`prepare`), `:154` (the credential's `open`) | Holds |
| `hyalos-os/monitor/src/ledger.rs:38` (`openssl`, at 39), `:44-45` (the key under `$HOME/.config/hyalos-spike/`, made on first use) | Holds |
| `hyalos-os/monitor/src/main.rs:826` (one effect kind), `:843-844` (`not_dumpable`, then `prepare`), `:872` (the ledger in `ledger`) | Holds |
| `hyalos-os/monitor/src/runner.rs:501-511` (the machine runner's spawn) | Holds (500-516) |
| `hyalos-os/attest/src/main.rs:174-179` (`home`), `:181-199` (`credential`), `:557` (`pinned_credential` before sending) | Holds |
| `hyalos-os/attest/src/lib.rs:59` (`CREDENTIAL_LENGTHS` = [106, 108]), `:483-494` (`pinned_credential`) | Holds |
| `hyalos-os/connect/src/lib.rs:55-76` (the tool reads descriptor 3 by reopening `/proc/self/fd/3`) | Holds |
| `crates/xtask/src/hyalos.rs:25-26` (`monitor/src/live.rs` on `UNSAFE_FILES`); `attest/src/main.rs` is not on it | Holds |
| `hyalos-os/monitor/src/live_tests.rs:1454` (a run stopped at the ledger's open, before the public log) | Holds (the test is at 1458) |
| `hyalos-os/monitor/tests/advisories_evidence.rs:117` (the committed record replays and audits with no engine variable) | Holds |
| Slice 4's `task-kernel ledger-init\|ledger-public` (`ledger.rs:158-212`) | Holds. It left `Ledger::open` unchanged, so the path-taking open for `live` is this slice's |
| hyalOS at `a33f923`: 11,227 counted lines | Holds (by `crates/xtask/src/hyalos.rs`'s rule) |

No difference touches this slice's Contracts.

## Acceptance

No `cargo` build, test, clippy or xtask command was run on the developer's host, because compiling crashes the WSL VM. Only `cargo fmt --manifest-path hyalos-os/Cargo.toml --all` (rustfmt) ran. Every Verify command, and the claim that each test below passes and none skips, has this PR's CI run as its evidence (its `hyalos-os` job runs the full suite with `HYALOS_REQUIRE_KVM`, `_LANDLOCK` and `_CORE_FILE` set, both clippy legs, `cargo xtask hyalos-unsafe`, `review-scope` and `review-package`). No test here needs KVM: the monitor tests use the process backend and stop at the ledger's first use or before it.

`$IDS` for Verify rule 1: `engine_s_03_6 engine_s_03_6_e2 engine_s_04_1 engine_s_04_1_e1 engine_s_04_2 engine_s_04_2_e1 engine_s_04_3 engine_s_04_3_e1 engine_s_04_3_e2 engine_s_04_6 engine_s_04_6_e1 engine_s_09_4 engine_s_09_4_e1 engine_s_09_4_e2 engine_5_1 engine_5_2 engine_5_3 engine_5_4 engine_5_5 engine_5_6`. Each has a new `fn` in this diff (checked with Verify rule 1's `git diff` loop, which printed nothing), and none is ignored. Verify rule 4's no-skip `git diff` grep printed nothing; the new tests assert `mkfifo`, `/bin/sh` and the built programs are present and never return early.

| ID | How it is shown |
|---|---|
| S-03.6 (hyalOS side) | The two tests of S-03.6.e2, and Verify command 9 (below) |
| S-03.6.e2 | `monitor/src/live_tests.rs`: `engine_s_03_6_e2_monitor_side_each_tool_finds_its_handed_descriptor_unread`. The effect's credential and bindings line are handed as `Handed` files (`bindings::prepare_handed`); the stand-in tool records `pos:` from `/proc/self/fdinfo/3` before its first read, `0`, and reads the token. A stand-in `ask` records `pos:` of descriptors 3 and 4 before any read, `3 0` and `4 0`, and they are the handed model credential and transport key. Verify command 9 is the source proof |
| S-04.1 (hyalOS side) | S-04.1.e1 |
| S-04.1.e1 | `attest/tests/engine.rs`: `engine_s_04_1_e1_attest_side_the_model_credential_comes_from_its_descriptor`. A real session (stand-in provider, a notary of the test's own) with a 108-byte bearer credential on descriptor 3 and the transport key on 4, under a fresh `HOME` whose `.config/hyalos-spike/anthropic.key` (and `operator-transport.key`) is a FIFO with a test thread blocked in `open(O_WRONLY)`. The call is answered and `verify` passes its presentation; the thread is still waiting when the call has ended, and the test then wakes it with an `O_NONBLOCK` read open |
| S-04.2 (hyalOS side) | S-04.2.e1 |
| S-04.2.e1 | Monitor side: `engine_s_04_2_e1_monitor_side_ask_gets_numbers_not_credentials_or_a_key_path`: the stand-in `ask`'s `/proc/$$/environ` holds `HYALOS_MODEL_FD=3` and `HYALOS_TRANSPORT_FD=4`, no `HYALOS_OPERATOR_TRANSPORT_KEY` though the monitor's settings held one, and neither it nor `/proc/$$/cmdline` holds a byte of either made-up key or either file's name. Attest side: `engine_s_04_2_e1_attest_side_the_transport_key_path_is_not_used_in_engine_mode`: in engine mode, a good key at `HYALOS_OPERATOR_TRANSPORT_KEY` and the model credential on descriptor 4 is refused at the transport key; the good key on 4 and a missing file at that path reaches the notary address (`unreachable`) |
| S-04.3 (hyalOS side) | S-04.3.e1 and S-04.3.e2 |
| S-04.3.e1 | `engine_s_04_3_e1_attest_side_pinned_refuses_an_api_key_and_reaches_no_network`: an `sk-ant-api` key of 108 bytes, bare, as `key = "…"` and between blank lines, exits 1; a bearer credential of the same length in the same forms exits 0. Each run prints nothing, its environment is cleared but for `HYALOS_NOTARY_ADDRESS` naming a `TcpListener` the test owns, and a non-blocking `accept` finds no connection |
| S-04.3.e2 | `engine_s_04_3_e2_attest_side_pinned_refuses_lengths_outside_106_and_108`: 107 bytes and a newline exits 1, as do 0, 1, 105, 109 and 200; 106 and 108 exit 0; more than 4,096 bytes, or an argument, exits 1; nothing printed and no connection, as above |
| S-04.6 (hyalOS side) | S-04.6.e1 |
| S-04.6.e1 | `engine_s_04_6_e1_attest_side_the_transport_key_comes_from_its_descriptor`: the session of S-04.1.e1 with `HYALOS_OPERATOR_TRANSPORT_KEY` also naming the FIFO at `~/.config/hyalos-spike/operator-transport.key`; the call is answered and neither FIFO is opened |
| S-09.4 | S-09.4.e1 and S-09.4.e2, and the unchanged suite (Verify commands 3 and 4) |
| S-09.4.e1 | `monitor/tests/advisories_evidence.rs`: `engine_s_09_4_e1_monitor_side_the_committed_record_replays_by_hand_with_no_engine_variable`: `task-kernel`'s environment is exactly `HOME` and `PATH`; the committed record prints `replay identical` and audits; one changed body byte fails both. The existing `connectors_s_10_3_e1_*` tests run unchanged (Verify command 3) |
| S-09.4.e2 | `engine_s_09_4_e2_monitor_side_a_hand_run_keeps_the_hyalos_spike_defaults`: the built monitor with no engine variable and a stand-in `openssl` first on `PATH` asks `genpkey … -out $HOME/.config/hyalos-spike/ledger-key.pem`, makes `ledger` where it starts, does not lead a session of its own, and with no `HOME` still refuses `no home` |
| 5.1 | `engine_5_1_monitor_side_a_named_descriptor_that_is_not_an_open_regular_file_is_refused`: a descriptor that is not open (999), a directory, `2`, `x`, or one named by two variables exits 1 with `refused: a descriptor the engine named is not an open regular file`, before `openssl` starts; a descriptor named with no `HYALOS_LEDGER_DIR` is refused too; the same file named once is taken |
| 5.2 | `monitor/src/live.rs`'s test section: `engine_5_2_monitor_side_a_named_descriptor_is_close_on_exec_and_openssl_lacks_it`: the stand-in `openssl`, the monitor's child, finds the named file among the monitor's descriptors with `O_CLOEXEC` in its `fdinfo` flags, and not among its own. Every new `unsafe` is in `monitor/src/live.rs` (`Handed::take`: `setsid`, `close_range`, `fcntl`, `File::from_raw_fd`; `hand_over`'s `F_DUPFD`), each with a `SAFETY` comment; `bindings.rs` and `main.rs` take the adopted `File`; `UNSAFE_FILES` is unchanged (`git diff` of `crates/` is empty; `cargo xtask hyalos-unsafe` in CI). The machine runner starts after `Handed::take`, so it inherits none either |
| 5.3 | `engine_5_3_monitor_side_the_ledger_is_the_engines_directory_and_no_key_is_made`: with `HYALOS_LEDGER_DIR` and no `HOME` at all, the run reaches the ledger and `openssl` is asked `pkey -in <dir>/ledger-key.pem -pubout`; no `ledger` is made where it starts; with the key removed the ledger does not open, `openssl` never starts and no key is made. Each run stops before the public log |
| 5.4 | `monitor/src/live.rs`'s test section: `engine_5_4_monitor_side_setsid_comes_first_and_unnamed_descriptors_are_closed`: the monitor's session id is its pid, and of two inherited descriptors only the named one is still open in it; started with `Command::process_group(0)`, so a group leader, it exits 1 `refused: the monitor cannot lead a session of its own` and starts nothing |
| 5.5 | `engine_5_5_monitor_side_the_bindings_lines_credential_path_is_never_opened`: the handed bindings line names a FIFO at `~/.config/hyalos-spike/github.token` with a thread blocked in `open(O_WRONLY)`; the effect is posted with the handed token and the thread is still waiting when the run has ended |
| 5.6 | `engine_5_6_monitor_side_engine_settings_need_four_notary_names_and_the_key_comes_on_4`: `Attest::from_vars` in engine mode takes the tool and four notary values and leaves out `HYALOS_OPERATOR_TRANSPORT_KEY` even when set; a hand run with four names is `None` and with five keeps all five; the stand-in `ask` finds the transport key on descriptor 4 at offset 0 with `HYALOS_TRANSPORT_FD=4` |

**Verify command 9** printed two lines (exit 0):

```
237:+            let adopted = unsafe { File::from_raw_fd(fd) };
509:+            fs::read_to_string(self.dir.join("seen").join(name)).unwrap_or_default()
```

- Line 237 is in `live.rs`'s `Handed::take`: it adopts a descriptor a `HYALOS_*_FD` variable names as a `File` (5.2). It reads nothing.
- Line 509 is in `live.rs`'s test section (`engine_tests::Engine::seen`, for 5.2 and 5.4): it reads what the stand-in `openssl` wrote.

The bindings descriptor is read by the unchanged line `file.take(MAX_BINDINGS + 1).read_to_end(&mut text)` in `bindings.rs`'s `read_bindings`, so it is not an added line. No added line in `main.rs` matches.

hyalOS: 211 counted lines added (`live.rs` 102, `attest/src/main.rs` 59, `bindings.rs` 31, `main.rs` 16, `ledger.rs` 3), so 11,438 of 12,000, counted by a script that applies `crates/xtask/src/hyalos.rs`'s rule. Trusted core: unchanged, no file under `core/` is touched. CI's `cargo xtask lines` is the binding count.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI's run is the evidence for every `cargo` line | Compiling crashes the developer's WSL VM | n |
| Suggested path 2: `bindings::prepare` adopts the effect descriptor | `live::Handed::take` adopts every named descriptor; `bindings::prepare_handed` takes the adopted bindings and effect `File`s from it | 5.2 puts every new `unsafe` in `live.rs`, which then hands `File`s on | n |
| C9 "`attest` reads the model credential and transport key from descriptors" | `attest` opens `/proc/self/fd/<n>` again, read-only and `O_NONBLOCK`, and checks it is a regular file only its owner can reach, of at most 4,096 bytes | `attest/src/main.rs` is not on `UNSAFE_FILES`, so it cannot adopt a raw descriptor; the effect tools read descriptor 3 the same way (`connect/src/lib.rs:55-57`). A reopened file has an offset of its own, so the handed one is not moved | n |
| C19 "`pinned`, with no arguments" | Any argument, a non-UTF-8 input or more than 4,096 bytes also exits 1 | C19's "1 otherwise"; the engine opens no `model.key` over 4,096 bytes (C18) | n |

## Decisions

- **Engine mode** is `HYALOS_LEDGER_DIR` for the monitor. A `HYALOS_*_FD` variable with no `HYALOS_LEDGER_DIR` is refused, not ignored, so a half-configured start fails closed. For `attest`, engine mode is either `HYALOS_MODEL_FD` or `HYALOS_TRANSPORT_FD` being set; it then reads both from descriptors and never reads `HOME` or `HYALOS_OPERATOR_TRANSPORT_KEY`.
- **Which descriptors are refused** (5.1): not a canonical decimal number above 2, not open, not a regular file, or named by two variables (adopting one descriptor twice would close it twice).
- **`ask` gets both keys or neither.** `Live::handing` takes the model credential and the transport key only as a pair, so one is never placed on the other's number. In engine mode `ask` is always told `HYALOS_MODEL_FD=3` and `HYALOS_TRANSPORT_FD=4` and `HYALOS_OPERATOR_TRANSPORT_KEY` is removed from its environment; with nothing handed, its descriptors 3 and 4 are not open and it fails closed.
- **`hand_over` places one or two files.** Each is first copied with `F_DUPFD` above the places, then `dup2`'d onto 3 (and 4), then everything above is closed. The effect tool's handoff takes the same path with one file.
- **The engine ledger** (`Ledger::open_engine`) needs both `<dir>/ledger-key.pem` and `<dir>/ledger/`, as `ledger-init` makes them, and creates nothing.
- **The handed bindings file is rewound** before it is read, since the engine writes its `memfd` before handing it over. Its owner and mode are checked as the hand run's file is; there is no directory to check.
- **`pinned` reads at most 4,096 bytes** of standard input and applies `credential_in`, the parse `credential` applied before (now shared by both).

## Discoveries

- For Slice 6: start the monitor with `HYALOS_LEDGER_DIR`; it then leads its own session (so the engine must not use `process_group(0)`) and refuses any `HYALOS_*_FD` that is not an open regular file. Its refusals stay `refused: …` on standard error with exit 1. A missing ledger key or `ledger/` is `refused: cannot open the ledger`.
- For Slice 8: the bindings descriptor must hold exactly one line with its newline; its owner must be the engine's user and its mode must have no group or other write bit. The effect credential must be a non-empty regular file with no group or other bit. `ask` needs both the model and transport descriptors; with one missing the call fails `ModelUnavailable` inside the run.
- In engine mode only a granting run makes the monitor non-dumpable, as on a hand run; the model and transport descriptors go only to `ask`, which receives them anyway.
- The engine-mode test fixture (`monitor/src/live.rs`'s `engine_tests::Engine`: a stand-in `openssl` that records the monitor's descriptors, session and flags) can be reused by later hyalOS-side tests.
