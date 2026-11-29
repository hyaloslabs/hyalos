# ADR-0143: A guest is a binary module on every backend, and no text parser runs on its bytes

**Status:** Proposed

## Context

`hyalos-os/monitor` and `hyalos-os/audit` took `wasmi` 2.0.3 with its default features, which
include `wat`. With `wat` on, `wasmi::Module::new` passes a binary guest (`\0asm`) through
unchanged and parses any other bytes as WebAssembly text (`wasmi-2.0.3/src/module/mod.rs:236-237`).
The in-process backend and the audit's replay both load a guest through `Module::new`
(`hyalos_audit::in_process`), so they accepted a guest written as text.

The kernel image builds `wasmi` with `default-features = false` and `stable`, `validate`,
`memory64`, `portable-dispatch` and `libm`: no `wat`. It refused the same bytes, `InvalidModule`.
Issue #490 found the difference while reviewing Slice 11 of `docs/plans/hyalos-kernel-core`.

That difference breaks two things:

- S-01.3 of that pack says both backends refuse a guest outside the interface with the same reason.
  `ABI.md` says a guest is a `wasm32-unknown-unknown` module, and a text guest is not one. One
  backend accepted it and the other refused it.
- A verifier replaying an attacker's record ran the `wat` text parser on attacker-chosen bytes.
  `hyalos-os/review/scope.toml` excludes that parser's internals from the review. The `hyalos-verify`
  release builds the audit library, so the parser was in it too.

The issue left open whether the fix changes what `hyalos.profile/2` means. An execution profile
names the interpreter, its version, its settings and its limits, and changing any of them makes a
new profile (ADR-002 of `docs/plans/hyalos-kernel`, ADR-0134). The profile has no field for a text
front end, and the kernel image, built from the same profile, never had one.

## Decision

- The monitor and the audit build `wasmi` with `default-features = false` and the default set less
  `wat`: `stable`, `std`, `validate`, `memory64` and `auto-dispatch`. Every other feature is
  unchanged, the dispatch included, so a binary guest loads and runs exactly as before.
- A guest is a binary module on every backend. Text is refused `InvalidModule` before any parse,
  in process, on KVM and in replay, and no text parser runs on a guest's bytes in the monitor, the
  audit or `hyalos-verify`.
- `wat` stays a direct dependency of the monitor, used only where text is wanted: the test-only
  `attacks` command, which compiles its cases to binary itself, and the tests. The audit keeps it as
  a dev-dependency.
- `hyalos.profile/2` keeps its name and meaning. It always described binary modules, and this
  change makes the in-process backend and the audit agree with the kernel image, which already
  enforced that. No profile is added.
- The test `issue_490_a_text_guest_is_refused_alike_on_both_backends` (`monitor/src/abi_tests.rs`)
  holds it. A text guest that the interface allows once compiled is refused `InvalidModule` by
  `in_process` and by each backend, while its binary form runs.

## Consequences

- The two backends agree on one more input, and the review no longer has to treat a text parser as
  part of a guest's path. `scope.toml`'s `wasmi` and `wat` rows say so, and the review package no
  longer lists #490 as an open issue.
- A record whose guest was text could only ever have been made on the process backend. Such a
  record now fails to replay, `InvalidModule`. No committed record is one: every committed record
  and pin still replays unchanged.
- The release `hyalos-verify` loses the `wat` parser. A customer gets that only with a new verifier
  release, which is the operator's decision (ADR-0131).
- A later `wasmi` with a new default feature does not reach the monitor or the audit silently. Each
  feature they use is named.
