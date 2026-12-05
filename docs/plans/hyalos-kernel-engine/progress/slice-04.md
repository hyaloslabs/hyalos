# Slice 4 — hyalOS is set up in v1's config directory

| | |
|---|---|
| **Status** | done |
| **Issue** | #591 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `8e3cc49`.

| Citation | Holds? |
|---|---|
| `hyalos-os/monitor/src/ledger.rs:42-45`, the hand run's ledger key creation in `Ledger::open` | Holds (`open` at 46, the key path and `genpkey` at 47-58). Not changed by this slice |
| `hyalos-os/monitor/src/main.rs:872`, the hand run's ledger in the current directory | Holds |
| `hyalos-os/monitor/src/bindings.rs:119-123`, the monitor's `installed` owner and mode check | Holds (`installed` at 119, `guarded` at 98) |
| `hyalos-os/monitor/src/main.rs:1055-1083`, a refusal is `refused: …` on standard error and exit 1 | Holds (now at 1070-1100) |
| `core/hyalos/src/paths.rs:5-22`, v1's config directory | Holds |
| `core/hyalos/src/main.rs:34`, a subcommand dispatch; Slice 2's `os` arm | Holds (`os` at 46) |
| `core/hyalos/src/os_cmd.rs` from Slice 2, `os sign\|revoke` | Holds |
| `core/hyalos/tests/setup_ask.rs:90-100`, shell-script stubs written by a test | Holds (`claude()` at 92) |
| `core/hyalos/Cargo.toml:25`, `rustix` with `process` | Holds |
| `hyalos-os/attest/src/main.rs:114-116`, the notary settings `attest` reads; `notary.rs:1302`, `transport <hex>` | Holds. The signer key is 66 lowercase hex digits (`hyalos-os/evidence/advisories/notary.pub`), the transport key the hex of a DER `SubjectPublicKeyInfo` (`attest/src/lib.rs:864`) |
| `core/hyalos/src/tools_cmd.rs` `COMMANDS` (6) and `DECISIONS` (15) | Holds |
| Trusted core at `8e3cc49`: 28,890 counted lines; hyalOS 11,164 | Holds (by the same rule as `cargo xtask lines`) |

No difference touches this slice's Contracts.

## Acceptance

No `cargo` build, test, clippy or xtask command was run on the developer's host, because compiling crashes the WSL VM. Only `cargo fmt --all` and `cargo fmt --manifest-path hyalos-os/Cargo.toml --all` (rustfmt) ran. Every Verify command, and the claim that each test below passes and none skips, has this PR's CI run as its evidence. The line counts below were made by a script that reimplements `cargo xtask lines`' rule over `core/*/src` and the Cedar files, and `count_rust` over hyalOS's non-test files.

`$IDS` for Verify rule 1: `engine_s_09_1 engine_s_09_1_e2 engine_s_09_2 engine_s_09_2_e1 engine_s_09_2_e2 engine_4_1 engine_4_2 engine_4_3 engine_4_4`. Each has a new `fn` in this PR's diff. S-09.1.e1 (the engine starts the monitor) is Slice 6's. Verify rule 4's no-skip `git diff` grep printed nothing.

| ID | How it is shown |
|---|---|
| S-09.1 (settings side) | `core/hyalos/tests/os_setup.rs`: `engine_s_09_1_settings_side_the_four_keys_load_and_any_other_line_is_refused`. The fixture's four keys load; an unknown, repeated or commented line, a line with no `=`, each value outside its form and an empty file are `os.settings_invalid`; a missing notary key is `os.notary_unset`; no file is `os.not_set_up`, and `hyalos os ledger init` then starts nothing. The install half is 4.4 |
| S-09.1.e2 | `engine_s_09_1_e2_settings_side_a_credential_like_line_is_refused_and_never_echoed`. A planted `sk-ant-oat01-PLANTED-…` value as an unknown key's value, a bare line, a comment, a known key's value and an unknown key's name is `os.settings_invalid` naming only the line's number. Neither the refusal's `Debug` nor `hyalos os ledger init\|public`'s output holds it, and the stub never starts |
| S-09.2 | `engine_s_09_2_engine_side_the_ledger_key_is_in_a_directory_of_its_own_in_the_config_directory`: the stub is given exactly `<config>/hyalos-ledger`, which then holds `ledger-key.pem` (mode 600) and `ledger/` alone |
| S-09.2.e1 | Engine side: `engine_s_09_2_e1_engine_side_init_makes_one_key_and_a_second_init_is_refused_os_ledger_exists` (the second `init` exits 1 with `os.ledger_exists` before `task-kernel` starts, and the key is unchanged). Monitor side: `hyalos-os/monitor/tests/ledger_setup.rs`, `engine_s_09_2_e1_monitor_side_ledger_init_makes_one_key_and_refuses_a_second_run` (the real `task-kernel` with only `PATH=/usr/bin:/bin`: a PKCS#8 key of mode 600 and `ledger/`, nothing else, and a second run exits 1) and `engine_s_09_2_e1_monitor_side_ledger_init_refuses_a_directory_holding_another_file` |
| S-09.2.e2 | Engine side: `engine_s_09_2_e2_engine_side_public_prints_the_public_half_and_refuses_without_a_key` (the stub's PEM printed as it is; `os.ledger_missing` with no key, before the stub starts; `os.ledger_unsafe` for a key of mode 644 or a directory). Monitor side: `engine_s_09_2_e2_monitor_side_ledger_public_prints_the_public_half` (one PEM public key, the same bytes `openssl pkey -pubout` gives) and `engine_s_09_2_e2_monitor_side_ledger_public_with_no_key_exits_1` |
| S-09.2 Dry run | The test of the same ID, `engine_s_09_2_e1_engine_side_init_makes_one_key_and_a_second_init_is_refused_os_ledger_exists`, run with `-- --nocapture` (Verify rule 7): `init` twice and `public` once in a temporary `<config>`; the second `init` exits 1 with `os.ledger_exists` and `public` prints one PEM block. Proven by CI's run, not locally |
| 4.1 | `engine_4_1_engine_side_a_ledger_directory_that_is_not_empty_is_refused_and_nothing_starts`: `os.ledger_exists`, the stub never starts, the other file is untouched and no key is made; an empty directory is accepted |
| 4.2 | `engine_4_2_engine_side_ledger_init_and_public_write_no_event`: `events.db` in the data directory holds bytes no log would, and after `init`, `public` and `init` it holds the same bytes and is the data directory's only file. Neither command opens the engine |
| 4.3 | `engine_4_3_engine_side_task_kernel_starts_from_install_with_only_path`: the engine's environment holds `HYALOS_TRUST_*`, `HYALOS_TEST_*`, `ANTHROPIC_API_KEY` and a `PATH` whose first directory holds a decoy `task-kernel`. The stub records `$0` as the install directory's `task-kernel`, its arguments, and from `/proc/$$/environ` an environment of exactly `PATH=/usr/bin:/bin`; the decoy never runs. `engine_4_3_engine_side_a_helper_that_hangs_fails_or_prints_no_key_is_refused`: with a 500 ms limit, a hang is `os.helper_timeout`; an exit of 3, a `SIGKILL` and a `public` that prints no key are `os.helper_failed`; bad usage is exit 2 |
| 4.4 | `engine_4_4_engine_side_a_group_or_other_writable_install_or_binary_is_refused_and_nothing_starts`: the install directory, then the binary, at modes 775 and 757 is `os.install_unsafe` for both commands; a missing binary is `os.binary_missing`; the stub never starts until the directory is put right. `engine_4_4_engine_side_the_owner_must_be_the_engines_user_or_root`: `install_safe` on the test's own directory with another user id is refused (run as root, the directory is first given to another user); `/usr/bin` and `/usr/bin/env`, root's and not writable by others, are accepted for any user; a file as the directory or a directory as a binary is refused |

New tests never skip (Verify rule 4): the fixture fails without `/bin/sh` or `/proc/self/environ`, and the hyalOS test fails without `/usr/bin/openssl`.

Trusted core: 154 counted lines added, so 29,044 in all, which is this slice's ceiling. `hyalos` has all of them: `os_settings.rs` 81, `os_launch.rs` 32, `os_cmd.rs` 39 and `lib.rs` 2. hyalOS: 63 counted lines added (`ledger.rs` 51, `main.rs` 12), so 11,227 of 12,000, with no `unsafe`. CI's `cargo xtask lines` is the binding count.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify runs locally | CI's run is the evidence for every `cargo` line | Compiling crashes the developer's WSL VM | n |
| C19 "`ledger-init` exits 1 if `<dir>` exists and is not empty" | `ledger-init` and `ledger-public` exit 1 only for that (or for no key), and 2 for any other failure. They run from `main` before `main_inner`, whose every refusal is exit 1 | C18 needs the engine to tell "not empty" and "no key" from any other failure (`os.helper_failed`) by the exit status alone | n (C19's exit 1 is as stated; exit 2 is added) |
| C5 `os.ledger_exists` when the directory is not empty | The engine checks the directory itself before starting `task-kernel`, and also maps the helper's exit 1 to it | So a refused `init` starts nothing (4.1) | n |
| C6 "the message names the key" | A line that is refused is named by its number, and a missing key by its name | An unknown key's name could itself be the credential (S-09.1.e2) | n |
| Repository ADR set Accepted in the PR's last commit | `docs/adr/0150-hyalos-is-set-up-in-v1s-config-directory.md` left **Proposed** | Setting it Accepted is the operator's step at merge | n |

## Decisions

- **No comments in the settings file.** A `#` line is refused like any other line that is not one of the four keys, since a comment could hold a credential (S-09.1.e2).
- **The value forms.** `install` is an absolute path; `notary_address` is `host:port` with a host of ASCII letters, digits, `.` and `-` (no IPv6 literal) and a port of 1 to 65535 in digits; `notary_transport_public` is lowercase hex of even length up to 1,024 digits; `notary_signer_public` is 66 lowercase hex digits, the compressed secp256k1 key `notary public` prints.
- **All four keys are needed to load.** C6 makes a missing notary key `os.notary_unset` at load, so `os ledger init` needs the notary's values too. `OsSettings::notary` holds them in the order address, transport, signer for Slice 6.
- **Symbolic links.** `install_safe` reads the entry without following it, as the monitor's `installed` does, so a symbolic link as the install directory or a binary is `os.install_unsafe`.
- **`os ledger public` checks the key first.** No key is `os.ledger_missing` and a key that is not a regular file of the engine's user with mode 600 is `os.ledger_unsafe`, both before `task-kernel` starts. The engine never reads the key.
- **What the helper prints.** `os_launch::helper` reads at most 64 KiB of standard output after the helper exits; a helper that fills the pipe blocks and is killed at the limit. `public`'s output is printed only if it begins `-----BEGIN PUBLIC KEY-----`, else `os.helper_failed`.
- **Refusals.** `os_settings::Refused` is a `ReasonCode` and what it is about. The commands print `<code>: <about>` and exit 1.
- **Not a tool, not a decision.** `os ledger init|public` asks for no passphrase and is in neither `tools_cmd::COMMANDS` nor `DECISIONS` (design.md, Modifier: public-api, "as each requires"). Nothing under `core/hyalos/src/mcp/` changed.
- **The ADR's number** is 0150, the next free one on this base.

## Discoveries

- For Slice 6: `OsSettings::load(config)` then `settings.binary("task-kernel", user)` gives the path to start, and `os_settings::ledger_key_safe(&config.join(LEDGER_DIR), user)` is preflight's ledger key check. `os_launch::helper(binary, args, limit)` already does C18's helper limit for `task-kernel task`; Slice 6 maps its exit codes to `os.facts_unreadable`.
- For Slice 9 (the operations page): the settings file takes no comments, and the operator needs the notary's three values before `hyalos os ledger init`.
- The ceiling is met exactly. Later slices must count against 29,044, and the cap's spare room is now what Slices 6 to 9 estimate (415) against 550 left.
