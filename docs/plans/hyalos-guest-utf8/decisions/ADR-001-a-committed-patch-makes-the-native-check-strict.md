# ADR-001: A committed patch makes the native check strict

**Status:** accepted

**Proposed by:** developer

## Context

Issue #532 asks for a guest built with `MICROPY_PY_BUILTINS_STR_UNICODE` and its UTF-8 check, so that `bytes.decode` validates natively and the SDK needs no Python walk. The pinned upstream check, `unicode_encoding_check` (`py/unicode.c:183-209` at `0fd6c573`), counts continuation bytes from the lead byte only. It accepts overlong forms, surrogates and code points above U+10FFFF, which the SDK's walk and the monitor's `from_utf8` refuse (`context.md` §1). A record it accepts would pass the SDK's skip and then be refused `ModelRefused` at its question.

## Options

1. **The loose upstream check alone.** Turn on unicode `str` and trust `decode`. Rejected: it changes what "not UTF-8" means for the SDK's skip, and a surrogate or overlong title loses the task's effect at the monitor.
2. **The loose check plus a narrow native scan.** Keep upstream unpatched; after `decode` succeeds, use `bytes.find` for the lead bytes where the loose check is wrong (`C0`, `C1`, `E0`, `ED`, `F0`, `F4`, `F5` to `F7`) and check the following byte in Python. Rejected: a hostile record full of those leads still costs Python bytecode per hit, so it can still exhaust the fuel, and the rule is split across two languages.
3. **Keep the Python walk.** Rejected: it is the cost #532 exists to remove.
4. **A committed patch to `unicode_encoding_check`.** `build.sh`'s `build()` applies one patch file to the extracted pinned tree before `make`, so the function accepts exactly what `std::str::from_utf8` accepts, and its ASCII mode is unchanged. Chosen by the developer on 2026-11-29.

## Decision

The guest turns on `MICROPY_PY_BUILTINS_STR_UNICODE`, and one committed patch makes `unicode_encoding_check` strict UTF-8 in its UTF-8 mode. `build.sh` applies it inside `build()` and stops when it does not apply.

## Consequences

- Every path that calls the function (`py/objstr.c:303`, `:2446`, `:2466`) becomes strict at once; the ASCII path (`:378`) must keep working.
- The repository now carries a change to third-party code, recorded in the guest's repository ADR (S-05.1).
- The guest's hash changes, so every committed version 5 record is re-recorded (ADR-003).
