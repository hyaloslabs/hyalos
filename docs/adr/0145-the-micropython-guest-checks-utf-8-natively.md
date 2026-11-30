# ADR-0145: The MicroPython guest checks UTF-8 natively, with a committed patch that makes upstream's check strict

**Status:** Accepted

## Context

The generated SDK skips a data record that is not UTF-8 before any question, because the monitor
refuses a question that is not valid UTF-8 (`hyalos-os/monitor/src/live.rs`, `from_utf8`). Until
now the MicroPython guest's `str` was bytes, its `bytes.decode` checked nothing, and the SDK proved
each record UTF-8 with a Python walk, `_utf8`. An ASCII record took a fast path. A record holding
any byte from 0x80 up was walked byte by byte, at about 60,000 fuel per byte, so non-ASCII task
data could not fit the triage contract's fuel (#532).

MicroPython has a native check. `MICROPY_PY_BUILTINS_STR_UNICODE` makes `str` unicode, and it turns
on `MICROPY_PY_BUILTINS_STR_UNICODE_CHECK`, which makes `bytes.decode` and `str(b, "utf-8")` raise
`UnicodeError` on bytes its check refuses. At the pinned commit, v1.29.0 `0fd6c573`, that check is
`unicode_encoding_check` in `py/unicode.c`. It counts continuation bytes from the lead byte only,
so it accepts overlong forms (`C0 80`, `E0 80 80`), surrogates (`ED A0 80`) and code points above
U+10FFFF (`F4 90 80 80`). The monitor refuses all of these. A record the loose check kept would
pass the SDK's skip and then be refused at its question.

The plan pack `docs/plans/hyalos-guest-utf8` decided this change (its ADR-001 to ADR-007).

## Decision

- **Unicode `str`.** `spikes/438/micropython/port/mpconfigport.h` turns on
  `MICROPY_PY_BUILTINS_STR_UNICODE`. Its check, `MICROPY_PY_BUILTINS_STR_UNICODE_CHECK`, and the
  builtin `UnicodeError` follow by upstream default. No other feature is turned on: `max`, `min`,
  `set` and floats still fail as before (`error NameError`, `error SyntaxError`). In the guest,
  `len`, slicing and `find` now count characters.
- **A committed patch.** `spikes/438/micropython/strict-utf8.patch` rewrites `unicode_encoding_check`
  in `py/unicode.c`, and only that function. In UTF-8 mode it accepts exactly the byte strings
  `std::str::from_utf8` accepts. The lead C2–DF takes one continuation byte. E0 takes A0–BF then one
  more, E1–EC and EE–EF take two, and ED takes 80–9F then one more. F0 takes 90–BF then two more,
  F1–F3 take three, and F4 takes 80–8F then two more. Every continuation byte not given a range is
  80–BF, a sequence cut short fails, and every other lead fails. The ASCII mode is unchanged: any
  byte from 0x80 up fails. Every UTF-8 caller in the pinned tree goes through this one function:
  `py/objstr.c` `mp_obj_str_make_new` (the path of `bytes.decode` and `str(b, "utf-8")`),
  `mp_obj_new_str_from_vstr` and `mp_obj_new_str`.
- **The build.** `spikes/438/micropython/build.sh` applies the patch inside `build()`, to each clean
  extract of the pinned tree, with GNU `patch -p1 --fuzz=0`. A patch whose context does not match
  the pinned tree exactly, or a host with no `patch`, stops the build before it writes a guest.
  Both reproducible builds get the patch, and their outputs must be byte-identical, as before.
- **The SDK.** `hyalos-os/generate/generate.py` drops `_utf8`. `read_inputs` decodes each record
  once and leaves out a record whose decode raises `UnicodeError`. Under CPython the behaviour is
  the same, since `UnicodeDecodeError` is a `UnicodeError`. The committed
  `hyalos-os/tasks/triage/sdk.py` is regenerated.
- **The guest and its records.** `spikes/438/guests/micropython.wasm` is the patched build: 255,077
  bytes, SHA-256 `3adb359ddb180982227ad7929d26568e53dfab365d673095d9f3c67f4ce01028`. The guest before
  this change was 249,874 bytes with SHA-256
  `590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40`, and commit `1445311` holds it.
  The eight version 5 records under `hyalos-os/evidence/contract/` and the golden version 5 set
  under `hyalos-os/audit/tests/golden/v5/` are re-recorded against the new guest. Every case keeps
  its answers, effects and result. The eleven version 4 records under `spikes/438/evidence/` keep
  the old hash, as history.
- **Not a review-scope row.** The patch is not a row of `hyalos-os/review/scope.toml`. That file's
  rows are the crates in hyalOS's Cargo lockfiles (ADR-0135), and the guest is not one of them. Nor
  is the patch a new trust boundary. hyalOS never trusts a guest program to be correct. It attests
  which guest and script ran, by hash, and the record replays byte for byte. A wrong check would
  be a bug inside the attested guest program, as a bug in `script.py` or in the old Python walk
  would be. It could give a wrong count, which can then be reproduced and audited. The monitor's
  own checks are unchanged: its strict `from_utf8` on every question and its input limits.
  `guest_utf8_s_01_1_the_guests_decode_accepts_exactly_what_from_utf8_accepts` holds the patched
  check to `std::str::from_utf8`, in the guest on both backends.

Options rejected:

1. **The loose upstream check alone.** It changes what "not UTF-8" means for the SDK's skip. A
   record holding a surrogate or an overlong form would be kept, and then refused at its question,
   and the task would lose its effect.
2. **Keeping the Python walk.** It is the per-byte cost this change exists to remove.
3. **The loose check plus a narrow native scan.** Upstream stays unpatched, and after `decode`
   succeeds, `bytes.find` locates the leads where the loose check is wrong (`C0`, `C1`, `E0`, `ED`,
   `F0`, `F4`, `F5` to `F7`) and Python checks the byte after each. A hostile record full of those
   leads still costs Python bytecode per hit, and the rule is split across two languages.

## Consequences

- A non-ASCII record costs a native decode, not a Python walk, and every record costs less fuel
  than before: `largest.record`, 200 ASCII records of 720 bytes, fell from 171,504,697 to
  104,872,330. The triage contract's `accepts` limits are re-measured with non-ASCII fills in a
  later change, which supersedes ADR-0139.
- The repository carries a change to third-party code. A new MicroPython pin must carry the patch
  forward, and the build refuses a patch that does not apply exactly.
- The host that builds the guest needs GNU `patch` as well as docker or podman.
- Some upstream paths build a `str` without the check: `mp_obj_new_str_from_utf8_vstr` (used by
  `repr`, the error text of a bad integer literal and loading `.mpy` files), `mp_obj_new_str_copy`
  (string literals the compiler parses) and `mp_obj_new_str_via_qstr` (`chr`, so `chr(0xD800)` is a
  surrogate `str`). None of them decodes a task record. A `str` they build that is not UTF-8 is
  still refused by the monitor if it reaches a question.
