# Slice 6 — The GitHub effect tool

| | |
|---|---|
| **Status** | done |
| **Issue** | #565 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-03 |

## Preflight

Checked on the branch's base, `7eb5354`. `B`, the figure `cargo xtask lines` prints there, is `hyalOS: 10634 / 12000 lines` (Slice 5's final count; this slice's counted additions, 76 + 24 + 1, give the 10735 measured after).

| Citation | Holds |
|---|---|
| `hyalos-os/monitor/src/live.rs:340-347` `Live::notify`: refuses a non-UTF-8 body and one holding `FENCE`, and builds `Digest sent by one bounded task on the hyalOS kernel spike.\n\n~~~~text\n<body>\n~~~~\n` (the closing fence line ends with a newline) | holds |
| `live.rs:21` `const FENCE: &str = "~~~~"` | holds |
| `progress/slice-04.md` 4.1: status `201`; `html_url` `https://github.com/hyaloslabs/hyalos-forge-test/issues/1#issuecomment-7395250180`, the first of design §2.16 A9's forms | holds |
| `hyalos-os/connect/src/lib.rs` from Slice 5: `credential`, `credential_at`, `body`, `origin(fixed: &str, lookup: impl FnOnce(&'static str) -> Result<String, VarError>)`, `post`, `silence`, `finish`, `Failed`, `MAX_BODY`, `MAX_CREDENTIAL`, `MAX_REPLY`, `TIMEOUT` | holds |
| `hyalos-os/connect/src/bin/hyalos-effect-discord.rs`, `tests/discord.rs`, `tests/responder/mod.rs`, `tests/release.rs` (the patterns to follow) | holds |
| `.github/workflows/ci.yml:294` the workspace test step with `hyalos-connect/test-switches`, `:306-309` the step "Test the connectors' release build" (`--test release`, no feature) | holds; no CI change needed |
| `hyalos-os/EFFECTS.md` third paragraph: "Kind `0`'s tool is not in this tree yet" | holds; changed by this slice |
| Design §2.6, §2.7, §2.16 A6, A9, A11, A17, A18, B1, B2 | as cited by the plan |

## Acceptance

Tests ran locally on the executor's host with `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml -p hyalos-connect` only, with `--features test-switches` and, for `tests/release.rs`, without it. `hyalos-connect` has no KVM test; **no KVM test and no other package's tests were run locally**. No test printed a `skipped:` line. The whole workspace, every KVM leg included, is proven by this PR's CI `hyalos-os` job.

`unit` is `src/github_tests.rs` (the library's `github` module against a `127.0.0.1` responder), `bin` is `tests/github.rs` (the built binary, started through `sh -c 'exec "$0" "$@" 3<"$f"'` with an empty environment but the override, the feature on; every failure asserts exit 1 with empty stdout and stderr), `release` is `tests/release.rs`.

| ID | How it was shown |
|---|---|
| S-03.1, S-03.1.e1 (tool side) | unit `connectors_s_03_1_e1_tool_one_request_with_todays_text_and_the_receipt` (one `POST /repos/owner/repo/issues/7/comments`; `Authorization: Bearer <token>`, `Accept`, `X-GitHub-Api-Version: 2022-11-28`, `User-Agent: hyalos-effect-github`, `Content-Type: application/json`; JSON exactly `{"body": <today's text, written out by hand>}`; receipt the reply's `html_url`); bin `connectors_s_03_1_e1_tool_the_binary_posts_todays_text_and_prints_the_url` (body `3 security`, stdout exactly the URL and a newline, starting `https://github.com/`). The responder's `html_url` is built from each test's destination |
| S-03.3, S-03.3.e1 (tool side) | unit `connectors_s_03_3_e1_tool_a_body_holding_the_fence_sends_nothing`; bin `connectors_s_03_3_e1_tool_the_binary_refuses_the_fence_or_non_utf8_before_any_request`. No request reaches the responder |
| S-03.6 (tool side) | unit `connectors_s_03_6_tool_a_refusal_a_redirect_or_no_url_fails_after_one_request` (401, 403, 404, 200, 302, not JSON, no `html_url`, a numeric `html_url`); bin `connectors_s_03_6_tool_the_binary_fails_on_a_refusal_a_redirect_or_no_url_after_one_request` (and a request that cannot complete). Each counts exactly one request |
| S-01.6, S-01.6.e1 (GitHub tool) | bin `connectors_s_01_6_e1_tool_github_a_token_in_the_environment_is_not_used`: descriptor 3 closed, the token in `GH_TOKEN`, `GITHUB_TOKEN` and three more; exit 1, silent, no request |
| 6.1 | unit `connectors_6_1_tool_only_a6s_destination_form_passes` (4 accepted, 19 refused forms); bin `connectors_6_1_tool_the_binary_takes_exactly_two_arguments_of_a6s_form` (0, 1, 3 arguments, `owner/repo#7` as one, and bad forms, all before any request; a good destination reaches its own path and prints its own URL) |
| 6.2 | unit `connectors_6_2_tool_a17s_characters_are_refused_before_the_template`; bin `connectors_6_2_tool_the_binary_refuses_a17s_characters_before_any_request` |
| 6.3 | bin `connectors_6_3_tool_every_failure_path_is_silent_exit_1` (arguments, descriptor 3 closed or a pipe, five bad tokens, an oversized and a non-UTF-8 body, the fence and two refused characters, all before any request; 500, 200, 302, a non-object reply, another issue, another owner and a reply over 1 MiB after one; the `test-switches` panic trigger, exit 1 not 101), and every other bin failure through the same `silent_failure`. Verify's `fn main() ->` grep: no output; `main` calls `silence()` first |
| 6.4 | unit `connectors_6_4_tool_effects_md_holds_kind_0s_rules`: kind `0`'s row holds A6's destination form, A9's two receipt forms and the ASCII case-insensitive comparison, A17's characters, B1's 1 MiB cap and the `User-Agent` value |
| 6.5 | unit `connectors_6_5_tool_a_reply_over_1_mib_fails_after_the_one_request` (1 MiB + 1 fails after one request; exactly 1 MiB passes); bin `connectors_6_5_tool_the_binary_fails_on_a_reply_over_1_mib` |
| 6.6 | release `connectors_6_6_tool_the_github_tools_override_is_read_only_in_a_test_switches_build`, run with and without the feature (both `ok` locally). The release-built `hyalos-effect-github` holds no `HYALOS_TEST_CONNECT_BASE_URL` (Verify's trace loop: no output). The CI count of two `connectors_6_6_tool_… ok` lines is this PR's CI |
| 6.7 | unit `connectors_6_7_tool_only_a9s_two_forms_for_the_destination_are_receipts` (`/issues/`, `/pull/` and `OWNER/Repo` accepted; another issue, `07`, `77`, another owner or repo, `/discussions/`, an empty or non-digit id, a query, an extra segment, `#issue-`, no fragment, `http`, another host refused); bin `connectors_6_7_tool_the_binary_accepts_only_a9s_forms_for_its_arguments` (a case-only difference is accepted; another issue number fails after one request) |
| 6.8 | bin `connectors_6_8_tool_the_binary_refuses_a_bad_token_before_any_request` (empty, newline only, space, DEL, non-ASCII, `\r\n`, two newlines, 4,097 bytes with and without a newline, all before any request; 4,096 bytes plus a newline are sent whole) |
| 6.9 | bin `connectors_6_9_tool_the_override_replaces_only_the_origin_after_the_checks` (a bad token and a bad argument reach no responder; a good run reaches the override's origin at `/repos/owner/repo/issues/7/comments`); the override is set only by `Command::env` (Verify's `set_var` grep: no output) |
| 6.10 | bin `connectors_6_10_tool_the_binary_refuses_a_body_over_65536_bytes` (65,537 bytes and 1 MiB refused before any request; 65,536 pass). The single-byte-past read is Slice 5's `body`, proven by `connectors_5_12_tool_…` |

### Verify, as run by the executor

The plan's local block, unedited but for running it as a script and filtering compiler progress lines:

```text
fmt: no output; clippy with $f and without: no warning
s_03_1_e1_tool 2   s_03_3_e1_tool 2   s_03_6_tool 2   s_01_6_e1_tool_github 1
6_1_tool 2   6_2_tool 2   6_3_tool 1   6_4_tool 1   6_5_tool 2   6_6_tool 1
6_7_tool 2   6_8_tool 1   6_9_tool 1   6_10_tool 1
--features test-switches: lib 23 passed, bin unit 0 and 0, discord 18 passed, github 12 passed,
  release 2 passed, doc 0; 0 failed
--test release (no feature): 2 passed; 0 failed
skipped: lines: none
trace (both binaries), unsafe, set_var, fn main, echo scan: no output
hyalos-unsafe: unsafe only in the 11 listed files, each use with a SAFETY comment
review-scope: 51 rows agree with 3 lockfiles
hyalOS: 10735 / 12000 lines (89.5%)
```

101 lines added (`src/github.rs` 76, the binary 24, `lib.rs` 1), against a share of 90 and a stop at 135 (B + 135 = 10769). At the root, `cargo fmt --all --check`, `cargo xtask layout` (`21 workspace crates`), `cargo xtask docs` (`194 references in 3 pages`) and `cargo xtask review-package` (`7 sections, … 31 code references`) pass.

The CI part of Verify (the `hyalos-os` job's conclusion and its two `connectors_6_6_tool_… ok` lines) is proven by this PR's CI run; the executor did not wait for it.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Files: modify `src/lib.rs` (and a new module), `tests/release.rs` | Also `src/github_tests.rs` (new) and `src/lib_tests.rs` (its `#[path]` responder module removed) | Unit tests sit in a `*_tests.rs` file, out of the line count, as Slice 5's do. Clippy's `duplicate_mod` refuses the responder file loaded by two `#[path]` modules, so `lib.rs` now declares it once under `#[cfg(test)]` and both test modules `use crate::responder` | n |
| Slice share of 90 lines | 101 lines | The receipt check and the destination check are each about 20 lines after `rustfmt`; still under the 135 stop | n |

## Decisions

- The GitHub pieces (A6 destination, template, A9 receipt, `send`) are in `connect/src/github.rs`; the binary checks the two arguments, reads descriptor 3 and standard input, and calls `github::send`. Body and token rules are the library's shared `body` and `credential`.
- The binary checks its arguments before reading descriptor 3 (as the Discord tool checks its argument count first); checking arguments opens nothing, so A12's "read descriptor 3 before opening anything else" holds. An argument that is not UTF-8 is a failure.
- `Destination` derives nothing, so no `Debug` holds a destination (A16).
- A6 sets no upper bound on the issue number, so none is added; the receipt compares the issue as a string, exactly.
- The tool prints the reply's `html_url` as GitHub sent it, with the repository's own casing; Slice 7's monitor applies the same A9 comparison.
- The `Authorization` value and the request path are built with `concat` and `format!` for the request only; nothing formats the token, a URL or an error for output.
- Kind `0`'s `EFFECTS.md` row also states the token's rules (A11, S-01.8's trim), the 65,536-byte body cap, that the tool's two arguments are the binding split at `#`, and a redirect and a reply over 1 MiB as failures after the request.
- `EFFECTS.md`'s third paragraph now says both tools are built from `connect/` and the monitor starts neither yet.

## Discoveries

- Two test modules cannot both `#[path]` the same responder file under `-D warnings` (`clippy::duplicate_mod`); declare it once in `lib.rs` and `use crate::responder` (Slice 9's OSV unit tests should do the same).
- hyalOS is at 10,735 of 12,000; Slices 5 and 6 together used 283 lines against shares of 290.
- `EFFECTS.md`'s third paragraph must change again when Slice 7 has the monitor start the tools.
