# ADR-0151: hyalOS credentials leave v1's store only by descriptor, opened by the engine

**Status:** Accepted

## Context

A hyalOS step that asks questions and has an effect uses three secrets: the model bearer credential `attest` sends, the operator's transport private key `attest` loads for the notary, and the effect credential the effect tool posts with (`docs/plans/hyalos-kernel-engine`, pack ADR-003). Until now each lived under `$HOME/.config/hyalos-spike/`, where a hand run's monitor and `attest` opened them, so hyalOS was a second credential holder beside v1's. The broker's `provider.keys` cannot serve: it holds an API key the broker sends as `x-api-key` and keeps to itself ([ADR-0038](0038-model-calls-from-the-sandbox-and-the-provider-key-file.md)), and `attest` pins a bearer credential of 106 or 108 bytes ([ADR-0141](0141-the-provider-credential-has-two-pinned-lengths.md)).

[ADR-0150](0150-hyalos-is-set-up-in-v1s-config-directory.md) put the bindings and the credential files in v1's config directory, `<config>/hyalos-os/`, and starts hyalOS binaries from the install directory with a cleared environment. The monitor and `attest` already take their credentials on descriptors named by `HYALOS_*_FD` variables, and the monitor forwards each, unread, to the one tool that uses it. What remained was how the engine opens them and hands them over: the processes the step starts run as the engine's user, `<config>` also holds `engine.key` and `operator.key`, and the workspace forbids `unsafe`, so there is no `pre_exec` to place descriptors in a child.

## Decision

**What is in the store.** `<config>/hyalos-os/` holds `bindings` in today's format (one line per effect kind: the kind, its destination and the absolute path of its credential file, separated by single spaces and ending in a newline), each effect credential file `bindings` names, `model.key` (the bearer credential, in the form `attest` reads) and `transport.key`. `provider.keys` stays the broker's.

**What a step opens.** For an admitted program, `hyalos os run` (`hyalos::run_cmd::os`) opens only what its contract needs. With an effect kind, it reads `bindings`, and only then: the file must pass the rule below and have the structure the monitor's parser checks (three fields, a kind the engine knows, an absolute path, no kind twice; the destination is the monitor's to check), have a line for the kind, and that line's path must lie in `<config>/hyalos-os/` with no `..`. Anything else is `os.bindings_unusable`, so a credential only under `~/.config/hyalos-spike/` is never used. It then opens the credential that line names. With questions, it opens `model.key` and `transport.key`. With neither, it opens nothing, and with no effect kind it does not read `bindings`.

**How a file is opened.** Each file is opened `O_RDONLY | O_CLOEXEC | O_NOFOLLOW | O_NONBLOCK`, so a link is refused and a FIFO cannot block the engine, and is checked by `fstat` alone: a regular file owned by the engine's user, with no group or other permission, of 1 to 4,096 bytes. The engine never reads a credential's bytes. A file that does not exist is `os.<name>_missing`, any other failure `os.<name>_unusable`, for the names `effect_credential`, `model_credential` and `transport_key`. Each is a reason code with no path, value or contents.

**The bindings descriptor.** The admitted kind's line, byte for byte with its newline, is written into a memfd made close-on-exec and sealable, set to mode 600 so the monitor's owner and mode check passes, and sealed against writing, growing, shrinking and further seals. The other lines never leave the engine. That line's credential path is the one path into `<config>/hyalos-os/` the monitor can learn, and the monitor never opens it while it holds that credential's descriptor.

**The model credential is checked before the monitor starts.** On a second, separate open of `model.key`, the engine runs the install's `attest pinned` with that open as its standard input, a cleared environment holding `PATH=/usr/bin:/bin` alone, no argument but `pinned` and no other descriptor; `attest` applies its pinned-length check and exits 0 or 1, printing nothing. Exit 1 ends the job `failed os.model_credential_refused`; any other end is `os.helper_failed`, and a run past the 30-second helper limit `os.helper_timeout`. This changes [ADR-0150](0150-hyalos-is-set-up-in-v1s-config-directory.md)'s "with no standard input" for this one helper. Its reads move only its own open's offset.

**The handoff.** The open descriptors go to `task-kernel live` alone, named by `HYALOS_BINDINGS_FD`, `HYALOS_EFFECT_FD`, `HYALOS_MODEL_FD` and `HYALOS_TRANSPORT_FD`, each the decimal number of a descriptor the monitor inherits; a variable is set only when its descriptor is handed. Just before that spawn the engine clears `FD_CLOEXEC` on the handed descriptors alone (`rustix::io::fcntl_setfd`, safe code), and it closes its copies as soon as the spawn returns, or on any failure before it, so it holds none while the step runs. `hyalos os run` starts children from one thread, so no other child can inherit them. No credential and no path into `<config>/hyalos-os/` is in any process's environment or arguments.

**Failing closed.** A credential that is missing, unusable or refused ends the job `failed` with its code through the same write that ends any hyalOS job, with no record link, before the monitor starts, so the notary is never contacted.

## Consequences

- The operator keeps every credential in v1's config directory, and the engine is the only process that opens one from there. An existing `hyalos-spike` file must be moved into `<config>/hyalos-os/` and named in `bindings` there.
- The engine holds credential descriptors from opening them until the monitor is started, not for the life of the step.
- The engine reads no credential, so a malformed transport key or effect credential is found by `attest` or the tool during the run and ends the job `failed os.monitor_failed`.
- The processes a step starts run as the engine's user and could still open the store by path; only the guest's machine runner is confined from it. The descriptors limit what each process is handed, not what it could reach.
- A test of the handoff runs the tests of its file one at a time, since a descriptor cleared for one test's spawn could reach another test's child in the same process.
