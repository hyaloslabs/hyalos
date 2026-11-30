# Slice 1 — The patched, reproducible guest build

| | |
|---|---|
| **Status** | done |
| **Issue** | #551 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-29 |

## Preflight

The base is `origin/main` at `924a146`. The upstream tree was fetched by an unchanged `build.sh` into a fresh cache. Before any edit, that build printed `micropython.wasm: 249874 bytes, sha256 590822a76c8ccbb2bd74d920bea3134ba671ad96c594f8888657fbd3b7c73b40`, the committed guest.

| Citation | Holds |
|---|---|
| `spikes/438/micropython/build.sh:22-24` (URL, `TAG=v1.29.0`, `SHA=0fd6c573…`) | yes |
| `build.sh:35` (`fail`), `:38-47` (fetch and pin check, `not the pinned` at `:44`) | yes |
| `build.sh:52-64` (`build()`: `git archive` extract at `:55`, port copy at `:56`), `:66-74` (two builds, `cmp`, `cp` to `$out`, last line) | yes |
| `build.sh:10` (the host needs only docker) | yes |
| `spikes/438/micropython/port/mpconfigport.h:7` (ROM level minimum), `:22-24` (bytearray, CPython compat, slice) | yes |
| upstream `py/unicode.c:183-209` (`unicode_encoding_check`, loose: a lead from C0 up takes its length from bits 3–4, and only a lead from F8 up or a non-continuation byte fails) | yes |
| upstream `py/objstr.c:303` (`str(b, enc)` and `bytes.decode`, through `mp_obj_str_make_new`), `:378` (ASCII mode only, for `bytes(s, "ascii")`), `:2446` (`mp_obj_new_str_from_vstr`), `:2466` (`mp_obj_new_str`); `:314` raises `UnicodeError` | yes |
| upstream `py/objstr.c:2121-2130` (`bytes_decode` defaults the encoding to `utf-8` and calls `mp_obj_str_make_new`) | yes |
| upstream `py/mpconfig.h:1370` and `:1375`: `MICROPY_PY_BUILTINS_STR_UNICODE` is off at the minimum ROM level, and `MICROPY_PY_BUILTINS_STR_UNICODE_CHECK` follows it | yes |
| `/dev/kvm` does not open read-write for the executor (`test -r /dev/kvm && test -w /dev/kvm; echo $?` printed `1`) | yes |

### Callers of `unicode_encoding_check` and decode paths (1.3)

`grep -rn unicode_encoding_check "$cache/micropython-src/py"` printed exactly these lines:

| Line | What | Mode |
|---|---|---|
| `py/unicode.c:183` | the definition, which the patch rewrites | — |
| `py/unicode.h:40` | the declaration | — |
| `py/objstr.c:303` | `mp_obj_str_make_new`, the path of `str(b, "utf-8")` and of `bytes.decode()` (`bytes_decode`, `:2121-2130`, defaults the encoding to `utf-8`). `parse_encoding_arg` (`:248`) maps `utf-8` and `utf8` to UTF-8 and `ascii` to ASCII | the caller's |
| `py/objstr.c:378` | `bytes(s, "ascii")` | ASCII only |
| `py/objstr.c:2446` | `mp_obj_new_str_from_vstr` | UTF-8 |
| `py/objstr.c:2466` | `mp_obj_new_str` | UTF-8 |

So `bytes.decode` and `str(b, "utf-8")` reach a UTF-8 check only at `objstr.c:303`, and every UTF-8 caller goes through the one patched function. Preflight found no decode path in `py/` outside `unicode_encoding_check` (prd A3).

## Acceptance

| Id | How it was shown |
|---|---|
| **S-01.2** (build side) | `HYALOS_SPIKE_CACHE=$(mktemp -d) spikes/438/micropython/build.sh` from an empty cache exited 0, and its last line was `micropython.wasm: 255077 bytes, sha256 3adb359ddb180982227ad7929d26568e53dfab365d673095d9f3c67f4ce01028`. Both builds inside it applied the patch (the step is inside `build()`), and the script's own `cmp` passed. A third run, from another empty cache, printed the same line. Slice 2 must reproduce this size and hash |
| S-01.2.e1 | The run above, from an empty cache: exit 0, one size and one SHA-256 printed |
| S-01.2.e2 | A second run on the same cache: exit 0, the same last line |
| **S-01.3** | Both dry runs below exited non-zero through `fail`, before the `cp` to `$out`, and left the committed guest unchanged (`git diff --exit-code -- spikes/438/guests/micropython.wasm` printed nothing and returned 0 each time) |
| S-01.3.e1 | The first context line of the first hunk was changed to ` /* drift */`. `build.sh` printed `build.sh: …/spikes/438/micropython/strict-utf8.patch does not apply to 0fd6c573ea815774668bbb16b8e197c8822368b2` and exited 1. The same drifted patch applied with GNU `patch`'s default fuzz (`patch -p1 --dry-run` on the pinned `py/unicode.c` returned 0), so only the zero-fuzz step refused it |
| S-01.3.e2 | `SHA=` set to forty zeros, with a fresh cache: `build.sh: v1.29.0 is 0fd6c573ea815774668bbb16b8e197c8822368b2 at https://github.com/micropython/micropython, not the pinned 0000000000000000000000000000000000000000`, exit 1 |
| **1.1** | With the built guest in the working tree, `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p task-kernel --bin task-kernel --features test-trust,test-switches capsules_12_4` gave `1 passed` (`capsules_12_4_the_micropython_guest_imports_only_the_abi_2_calls`). It checks imports statically, and no KVM leg ran locally; CI's `hyalos-os` job runs the suite under `HYALOS_REQUIRE_KVM=1`. The printed size, 255,077, is under 1,048,576 (prd A2). The committed guest was then restored with `git checkout` |
| **1.2** | `git diff --exit-code origin/main...HEAD -- spikes/438/guests/micropython.wasm spikes/438/README.md` returns 0: this slice commits neither file |
| **1.3** | The table under Preflight |
| **1.4** | The patch step is `patch -s -p1 --fuzz=0 --no-backup-if-mismatch -d "$work"`, and `grep -c -- '--fuzz=0' spikes/438/micropython/build.sh` prints `1`. S-01.3.e1 above shows that a one-line context drift is refused |
| Missing `patch` (prd Failure modes) | With `PATH` holding links to every tool `build.sh` calls but `patch`: `build.sh: patch is not on PATH; it applies …/strict-utf8.patch`, exit 1, committed guest unchanged |
| Workspace checks (`context.md` §4) | `cargo fmt --manifest-path hyalos-os/Cargo.toml --all --check`, `cargo xtask layout` (`layout ok: 21 workspace crates`), `cargo xtask lines` and `cargo xtask docs` (`docs ok: 194 references in 3 pages`) passed. `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --features task-kernel/test-trust,hyalos-audit/test-trust,task-kernel/test-switches` passed every test once the release binaries CI builds first were built (`forging-notary`, `free-text-ask` and the `attest` stand-ins). Before that, four tests failed only with `… is not built`. Locally every KVM leg skipped; the KVM proof is CI's `hyalos-os` job |
| R6 (`design.md` §6) | `test ! -e "$cache/micropython-build/.git"` returned 0 after the builds |

### The patched check against strict UTF-8

Not required until Slice 2 (S-01.1), but run here before building. The patched function was compiled on the host with a small harness and checked against Python's strict `utf-8` decoder, which accepts the same set as `std::str::from_utf8`, for every byte string of length 1, 2 and 3 (16,843,008 strings). There were 0 mismatches. Slice 2's S-01.1 test is still the proof, since it runs inside the guest and covers 4-byte forms.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Suggested path 4: route a missing `patch` through `fail` | The check runs once, before the fetch, not inside `build()` | It fails before any network or container work. The message still starts `build.sh:` and names `patch` | n |
| Patch step: `patch -p1 --fuzz=0 -d "$work"` | It also passes `-s` and `--no-backup-if-mismatch` | `-s` keeps the build's output to its last line. `--no-backup-if-mismatch` stops GNU `patch` from writing `.orig` files into `$work`, though with zero fuzz none would be written | n |

## Decisions

- The patched function walks the bytes once. Each lead byte gives the count of continuation bytes and the range of the first one (`E0`: A0–BF, `ED`: 80–9F, `F0`: 90–BF, `F4`: 80–8F, others 80–BF), and every later continuation byte must be 80–BF. A truncated sequence fails. The ASCII mode keeps its rule: any byte from 0x80 up fails.
- The `mpconfigport.h` line sits after the existing additions (`:22-24`), with a two-line comment naming the patch.

## Discoveries

- For Slice 2: the new guest is 255,077 bytes with SHA-256 `3adb359ddb180982227ad7929d26568e53dfab365d673095d9f3c67f4ce01028`. `spikes/438/README.md` and every re-recorded record must carry this hash, unless Slice 2's own change to the build moves it.
- Upstream `mp_obj_new_str_from_utf8_vstr` (`py/objstr.c:2454`) skips the check. Its callers are `py/parsenum.c:196` (string literals the compiler parses from source), `py/modbuiltins.c:457` (`chr`) and `py/persistentcode.c:278` (loading `.mpy`). None of them decodes a task record, so none is a decode path under prd A3. ADR-0145 may want to name them.
- The build prints an upstream warning, `nlrsetjmp.c:34: function declared 'noreturn' should not return`, which the unpatched build prints too.
