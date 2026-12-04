# Slice 5 — The `connect` crate and the Discord effect tool

| | |
|---|---|
| **Status** | done |
| **Issue** | #564 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-03 |

## Preflight

Checked on the branch's base, `339dc67`. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 10452 / 12000 lines`.

| Citation | Holds |
|---|---|
| `ureq = "2"` at `hyalos-os/monitor/Cargo.toml:20` | holds |
| The `ureq` review-scope row, `hyalos-os/review/scope.toml:327-334` (`part = "use"`, `covered`), and its `internals` row at `:336` | holds |
| The `webpki-roots` rows at `scope.toml:264` (1.0.12) and `:272` (0.26.11) | holds |
| The `serde_json` row at `scope.toml:412-415`, `part = "internals"`, `excluded` | holds |
| `progress/slice-04.md` records S-04.2.e2 and both 4.2 messages, matching design §2.8 (template, `allowed_mentions`, `"flags": 4`, `?wait=true`; scalar-value count) | holds |
| `hyalos-os/Cargo.toml:3` the members list | holds |
| `crates/xtask/src/hyalos.rs:16-39` `UNSAFE_FILES`, `:34-35` the comment on `pre_exec` | holds |
| `.github/workflows/ci.yml` workspace feature lists (`:276`, `:294`) and the `release_switches` step (`:301-302`) | holds |
| `hyalos-os/monitor/src/live.rs:340-347` `Live::notify`, the template pattern | holds |
| `hyalos-os/monitor/tests/release_switches.rs:1-9`, the release-test header | holds |
| `hyalos-os/connect/tests/fixtures/osv/` exists from Slice 4; nothing else in `connect/` | holds |

## Acceptance

Every test ran locally on the executor's host, with `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect` only. `hyalos-connect` has no KVM test; no KVM test and no other package's tests were run here. No test printed a `skipped:` line. The whole workspace, every KVM leg included, is proven by this PR's CI `hyalos-os` job.

`lib` is `src/lib_tests.rs` (the library against a `127.0.0.1` responder), `bin` is `tests/discord.rs` (the built binary, started through `sh -c 'exec "$0" 3<"$1"'` with an empty environment but the override, and the feature on), `release` is `tests/release.rs`.

| ID | How it was shown |
|---|---|
| S-04.1, S-04.1.e1 | lib `connectors_s_04_1_e1_tool_one_request_with_the_template_and_the_receipt` (one request; `POST /api/webhooks/<id>/<token>?wait=true`; `User-Agent: hyalos-effect-discord`; the content is the template ending in the closing fence with no newline; receipt `discord:1234`); bin `connectors_s_04_1_e1_tool_the_binary_prints_the_receipt_of_one_request` (stdout exactly `discord:1234\n`) |
| S-04.2.e1 | lib `connectors_s_04_2_e1_tool_a_body_that_closes_the_block_sends_nothing`; bin `connectors_s_04_2_e1_tool_the_binary_refuses_a_fence_before_any_request` |
| S-04.2.e3 | lib `connectors_s_04_2_e3_tool_a_message_of_2001_scalars_sends_nothing` (2,000 scalars of two-byte text pass, 2,001 are refused); bin `connectors_s_04_2_e3_tool_the_binary_refuses_2001_scalars_before_any_request` |
| S-04.3, S-04.3.e1 | bin `connectors_s_04_3_e1_tool_the_binary_refuses_a_non_utf8_body_before_any_request` |
| S-04.4, S-04.4.e1 | lib `connectors_s_04_4_e1_tool_an_error_status_fails_after_exactly_one_request` (400, 404, 429, 500, and 204), lib `connectors_s_04_4_e1_tool_a_redirect_or_a_bad_id_fails_after_one_request` (302, not JSON, no `id`, a numeric `id`, empty, non-digit, 21 digits); bin `connectors_s_04_4_e1_tool_the_binary_fails_on_an_error_status_after_one_request`. Each counts exactly one request |
| S-04.4.e2 | lib `connectors_s_04_4_e2_tool_no_answer_fails_within_the_timeout_after_one_request` (responder never answers, 500 ms timeout parameter, one request); bin `connectors_s_04_4_e2_tool_the_binary_fails_on_a_redirect_or_a_bad_reply_after_one_request` |
| S-04.5 (tool side) | bin `connectors_s_04_5_tool_no_run_prints_any_part_of_the_url`: on success and on failures (an error reply echoing the URL, an `id` holding the token, a refused body, a malformed URL), neither stdout nor stderr holds the webhook id, its token or `webhooks` |
| S-01.6, S-01.6.e1 (Discord) | bin `connectors_s_01_6_e1_tool_discord_a_credential_in_the_environment_is_not_used`: descriptor 3 closed, the URL in five environment variables; exit 1, silent, no request |
| 5.1 | `hyalos-os/Cargo.toml` lists `connect`; `cargo xtask review-scope`: `51 rows agree with 3 lockfiles`. Both `webpki-roots` reasons extended; a `serde_json` `use`/`covered` row beside the `internals` row |
| 5.2 | Verify's `unsafe` grep: no output. Both crate roots carry `#![forbid(unsafe_code)]`; tests put a file on descriptor 3 through `sh`, and set the override with `Command::env` only; the `set_var` grep: no output. `cargo xtask hyalos-unsafe` passes with `UNSAFE_FILES` unchanged |
| 5.3 | lib `connectors_5_3_tool_a_long_credential_or_a_socket_is_refused` (4,096 bytes pass with and without a trailing newline; 4,097, 4,097 plus newline and 10,000 fail; a Unix socket, a missing path and a directory fail); bin `connectors_5_3_tool_the_binary_refuses_a_long_credential_a_pipe_or_no_descriptor` |
| 5.4 | lib `connectors_5_4_tool_only_an_exact_webhook_url_passes_and_flags_is_4` (13 near-miss URLs, and the request's `flags` is `4`); bin `connectors_5_4_tool_the_binary_refuses_another_url_before_any_request` |
| 5.5 | lib `connectors_5_5_tool_bidirectional_and_c0_controls_are_refused` (every refused scalar, and the neighbours that pass); bin `connectors_5_5_tool_the_binary_refuses_controls_before_any_request` |
| 5.6 | bin `connectors_5_6_tool_every_failure_path_is_silent_exit_1`, and every other bin failure case through the same `silent_failure` assertion (exit 1, empty stdout and stderr) |
| 5.7 | lib `connectors_5_7_tool_effects_md_holds_kind_1s_rules`; kind `1`'s row gains A10's URL form and `"flags": 4`, A17's characters, and B1's 1 MiB cap |
| 5.8 | lib `connectors_5_8_tool_a_reply_over_1_mib_fails_after_the_one_request` (and a reply of exactly 1 MiB passes); bin `connectors_5_8_tool_the_binary_fails_on_a_reply_over_1_mib` |
| 5.9 | release `connectors_5_9_tool_the_override_is_read_only_in_a_test_switches_build`, run with and without the feature (both `ok` locally); lib `connectors_5_9_tool_origin_asks_the_lookup_only_in_a_test_switches_build`. The built release binary holds no `HYALOS_TEST_CONNECT_BASE_URL` (Verify's trace loop: no output). CI gains `hyalos-connect/test-switches` in both workspace feature lists and the step "Test the connectors' release build". The CI count of two `connectors_5_9_tool_… ok` lines is this PR's CI |
| 5.10 | lib `connectors_5_10_tool_an_empty_or_non_graphic_credential_is_refused`; bin `connectors_5_10_tool_the_binary_refuses_an_empty_or_non_graphic_credential` |
| 5.11 | bin `connectors_5_11_tool_the_override_replaces_only_the_origin_after_the_form_check`: a credential naming `http://127.0.0.1:1` is refused with no request; a well-formed one reaches the override's origin with its path and `?wait=true` |
| 5.12 | lib `connectors_5_12_tool_a_body_over_max_body_is_refused_reading_one_byte_past` (an endless input is refused, having read exactly 65,537 bytes); bin `connectors_5_12_tool_the_binary_refuses_a_body_over_65536_bytes` |
| 5.13 | bin `connectors_5_13_tool_a_panic_is_silent_exit_1` (the `test-switches` trigger `HYALOS_TEST_CONNECT_PANIC`: exit 1, not 101, silent, no request); Verify's `fn main() ->` grep: no output |
| 5.14 | lib `connectors_5_14_tool_the_request_body_is_exactly_the_designs_json` |
| 5.15 | bin `connectors_5_15_tool_any_argument_is_refused_before_any_request` (an empty argument, one, and kind `0`'s two) |

### Verify, as run by the executor

The plan's local block, unedited but for running it as a script and filtering compiler progress lines:

```text
fmt: no output; clippy with $f and without: no warning
s_04_1_e1_tool 2   s_04_2_e1_tool 2   s_04_2_e3_tool 2   s_04_3_e1_tool 1   s_04_4_e1_tool 3
s_04_4_e2_tool 2   s_04_5_tool 1      s_01_6_e1_tool_discord 1              5_3_tool 2
5_4_tool 2   5_5_tool 2   5_6_tool 1   5_7_tool 1   5_8_tool 2   5_9_tool 2   5_10_tool 2
5_11_tool 1  5_12_tool 2  5_13_tool 1  5_14_tool 1  5_15_tool 1
--features test-switches: lib 15 passed, bin unit 0, discord 18 passed, release 1 passed, doc 0; 0 failed
--test release (no feature): 1 passed; 0 failed
skipped: lines: none
trace, unsafe, set_var, fn main, echo scan: no output
ci: exit 0
hyalos-unsafe: unsafe only in the 11 listed files, each use with a SAFETY comment
review-scope: 51 rows agree with 3 lockfiles
review-package: ok, 7 sections, 31 code references
hyalOS: 10634 / 12000 lines (88.6%)
```

182 lines added, against a share of 200 and a stop at 300 (B + 300 = 10752). At the root, `cargo fmt --all --check`, `cargo xtask layout` (`21 workspace crates`) and `cargo xtask docs` (`194 references in 3 pages`) pass.

The CI part of Verify (the `hyalos-os` job's conclusion and its two `connectors_5_9_tool_… ok` lines) is proven by this PR's CI run; the executor did not wait for it.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| `origin(tool, lookup)` | `origin(fixed: &str, lookup: impl FnOnce(&'static str) -> Result<String, VarError>)`; `tool` is the tool's fixed origin, `discord::ORIGIN` | A string is the smallest way to name the tool's origin, and the shape later tools pass their own. `&'static str` lets each binary pass `std::env::var` itself | n |
| Files list `tests/discord.rs` and `tests/release.rs` only | Also `src/discord.rs`, `src/lib_tests.rs` and `tests/responder/mod.rs` (the responder, shared by the unit and binary tests) | "`src/lib.rs` (and its modules)"; `lib_tests.rs` keeps the unit tests out of the line count | n |
| The `serde_json` `use` row's `upstream_audit` | `none found (searched 2026-12-03)` | `review-scope` refuses `not searched` on a `covered` row; a web search on 2026-12-03 found per-release crev diff reviews but no audit report | n |

## Decisions

- The Discord-specific pieces (URL form, template, request JSON, receipt, `send`) are in `connect/src/discord.rs`; the binary only checks arguments, reads descriptor 3 and standard input, and calls `discord::send`. The body rules (A17, `MAX_BODY`) and the credential rules are in the library, since kind `0` shares them (Slice 6).
- The binary checks the URL's form right after reading descriptor 3, before reading the body, and `send` checks it again; the override then replaces only the origin.
- The receipt takes `id` only as a JSON string, as Discord sends it (Slice 4's replies); a numeric `id` is a failure.
- The binary's 30-second timeout path is not run as a binary test, since it would take 30 s; the lib test covers no answer with a short timeout parameter, and the binary test covers a request that cannot complete (nothing listening on port 1), which takes the same `ureq` error path.
- `tests/discord.rs` compiles only with `test-switches` (`#![cfg(feature = "test-switches")]`): without the override, a well-formed run would reach `discord.com`.
- `EFFECTS.md`'s third paragraph now says kind `1`'s tool is built from `connect/` but not started by the monitor, and kind `0`'s tool is not in the tree yet.

## Discoveries

- `origin`'s lookup takes `&'static str`, not `&str`: `std::env::var` is generic over its key, so a binary can pass it only for one fixed lifetime. Slices 6 and 9 call it the same way.
- `review-scope` refuses `not searched (utility, …)` on a `covered` row; a `use` row for a utility crate needs a real search.
- `hyalos-os/review/README.md`'s component table does not list `connect/`; no slice names it, and `review-package` does not require it. The review package may want a row once the tools are started by the monitor (Slice 7 or 8).
- With `redirects(0)`, a `302` is not followed; the tool refuses it through its exact-status check (`post` accepts only the one expected status), so it does not depend on how ureq reports a redirect.
- `EFFECTS.md`'s third paragraph must change again in Slices 6, 7 and 8.
