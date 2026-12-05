# ADR-0150: hyalOS is set up in v1's config directory: the settings file, the store layout and the ledger directory

**Status:** Accepted. Superseded in part by [ADR-0151](0151-hyalos-credentials-leave-v1s-store-only-by-descriptor.md), under which `attest pinned` takes the model credential as its standard input.

## Context

The engine is to start hyalOS's monitor and its helpers as a step of a v1 task (`docs/plans/hyalos-kernel-engine`). Until now an operator runs them by hand from `hyalos-os/`: the monitor finds its ledger signing key under `$HOME/.config/hyalos-spike/`, its ledger in the current directory, and `openssl` on `PATH`, and it makes the ledger key on first use. The engine starts its own children with a cleared environment ([ADR-0035](0035-the-private-channel-between-engine-and-broker.md)), and hyalOS's test builds read `HYALOS_TRUST_*` and `HYALOS_TEST_*` variables. Whatever binary the engine starts it trusts, so where it finds hyalOS's binaries is a decision; and the customer's verifier needs the public half of the operator's ledger key.

Keys and settings already live in v1's config directory (`core/hyalos/src/paths.rs`, [ADR-0018](0018-event-log-format-and-verification.md)). The pack decided the shape (its ADR-006 and ADR-009); this ADR records it for the repository.

## Decision

**The settings file.** `<config>/hyalos-os/settings` holds `key = value` lines with exactly four keys: `install`, an absolute directory; `notary_address`, `host:port` with a host of letters, digits, `.` and `-` and a port from 1 to 65535; `notary_transport_public`, lowercase hex of even length up to 1,024 digits; and `notary_signer_public`, 66 lowercase hex digits, the forms `attest` takes. Blank lines are allowed. Any other line is refused `os.settings_invalid`: an unknown or repeated key, a value outside its form, a line with no `=`, and a comment, since a comment could hold anything. A missing `install` is `os.settings_invalid`, a missing notary key `os.notary_unset`, and no file `os.not_set_up`. A closed key set with typed values is what "holds no secret" means. A refusal names the key or the line's number, never a value and never an unknown key's name (`hyalos::os_settings`).

**The install directory.** The engine starts a hyalOS binary only by its path in `install`, never by a name looked up on `PATH`. The directory and each binary it starts must be a directory and a regular file, neither a symbolic link, owned by the engine's user or by root, and writable by neither group nor others, as the monitor's own check on its tools is; otherwise the command is refused `os.install_unsafe` and nothing starts, and a missing binary is `os.binary_missing`. No binary is pinned by hash.

**How a binary is started.** `hyalos::os_launch` starts it with a cleared environment that holds exactly `PATH=/usr/bin:/bin`, for the `openssl` its ledger runs, so no `HYALOS_TRUST_*`, `HYALOS_TEST_*` or provider variable of the engine's reaches it, with no standard input. A helper is killed after a limit, 30 seconds for the commands (`os.helper_timeout`); one that cannot be started, ends by a signal or exits outside its contract is `os.helper_failed`. The limit is a parameter of the function that waits, so a test passes a short one.

**The store layout.** Inside `<config>`, `hyalos-os/` holds the settings, the bindings and the credential files hyalOS uses, and `hyalos-ledger/` holds the ledger key `ledger-key.pem` and the links directory `ledger/` and nothing else. The ledger directory is the one config path the monitor may ever be given.

**The ledger key.** `task-kernel ledger-init <dir>` makes `<dir>` (mode 700), the key `<dir>/ledger-key.pem`, written straight into a file made with mode 600, and `<dir>/ledger/`. It exits 1 if `<dir>` exists and is not empty, and 2 for any other failure. `task-kernel ledger-public <dir>` prints the key's public half as PEM, and exits 1 when there is no key. The hand run's own key creation is unchanged. `hyalos os ledger init` runs `ledger-init` on `<config>/hyalos-ledger` and refuses a directory that is not empty `os.ledger_exists` before starting it; `hyalos os ledger public` runs `ledger-public` and prints the PEM for the customer's `hyalos-verify --operator-public`, and refuses `os.ledger_missing` with no key and `os.ledger_unsafe` when the key is not a regular file owned by the engine's user with mode 600.

**Setup, not a decision.** Neither ledger command writes an event, asks for the operator's passphrase or is an MCP tool, so neither is in `tools_cmd::COMMANDS` or `DECISIONS`.

## Consequences

- An operator sets hyalOS up once: write the settings file, put hyalOS's binaries in a directory they or root own, and run `hyalos os ledger init`. An existing ledger is moved into `hyalos-ledger/` whole, its key and links together, and `init` is then not run.
- Upgrading hyalOS is replacing the binaries in `install`; no hash is pinned, so whoever can write that directory decides what the engine runs. The owner and mode check keeps that to the engine's user and root.
- The settings file cannot carry a comment or a key it does not know. A new setting is a new documented key.
- The engine reads no key: it checks the ledger key's owner and mode and leaves reading it to `task-kernel`.
