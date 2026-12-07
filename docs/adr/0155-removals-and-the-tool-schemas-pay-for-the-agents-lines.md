# ADR-0155: Removals and the tool schemas pay for the agent's lines

**Status:** Accepted

## Context

[ADR-0154](0154-v1s-trusted-core-stays-at-30000-lines.md) keeps the trusted core at 30,000 lines. Its second bullet says a change that adds lines to `core/` removes at least as many first, and that a plan pack touching `core/` states the lines it adds and what pays for them. The `hyalos-kernel-agent` pack lets a driving agent start, follow and read a hyalOS task. Its Slices 3 to 5 add about 380 lines to `core/`. At `5523b6a` the core was 29,521 lines. The pack's first slice pays in advance: it removes at least 430 lines, with no change in behaviour, before any later slice adds one.

A read-only sweep at `5523b6a` found what can go (the pack's `context.md` §2.8). One item is a feature with no caller. [ADR-0025](0025-releasing-a-hold-stakes-authority-and-evidence.md) lets a hold be released by asking its gate again: `Engine::reevaluate_hold` writes a `hold.resolved` by `reevaluated` on a fresh, on-time allow. [ADR-0029](0029-cancelling-a-held-task-and-recording-a-refusal.md) has the same call write `hold.refused` on a deny. Outside the engine's tests, nothing calls it: the broker, the runner and the operator's commands release a hold only by a decision (`Engine::decide_hold`). The rest of the sweep is code written twice, and the MCP tool schemas, about 187 counted lines of `json!` in `core/hyalos/src/mcp_cmd.rs`.

## Decision

**The re-evaluation path goes.** `Engine::reevaluate_hold`, its `Reevaluation` result, the engine's `open_hold` helper and the `ReevaluatedAnotherRequest` rule are removed. The error texts that named the call now name `decide_hold` alone, and say that `hold.refused` is no longer written. A hold is released only by a decision at the tier of its action. This replaces ADR-0025's rule "Re-evaluation releases only on a fresh, on-time allow" and ADR-0029's rule that `Engine::reevaluate_hold` writes `hold.refused`. Nothing else in either ADR changes:
- The stakes table keeps its "fresh gate allow" column, so a log that holds such a release still opens and is still checked.
- `Resolution::Reevaluated` stays, so an old `hold.resolved` by `reevaluated` still replays.
- `hold.refused` stays an event, so an old one still replays.
- `submit` and `submit_all` still refuse `hold.refused` raw, and the broker still may not send it.

No event, wire message, manifest or `SCHEMA_VERSION` changes. Two tests replay old logs: `an_old_log_holding_hold_refused_still_replays` and `an_old_log_with_a_reevaluated_release_still_replays`, both in `core/engine/tests/cancel.rs`.

**The tool schemas move to JSON.** Every MCP tool's `inputSchema` and `outputSchema` moves to `core/hyalos/tools.json`, with `approval_schema` and `learnings_schema` as named entries. The file is loaded with `include_str!`, as `core/hyalos/src/workflow_run.rs` loads the shipped workflow. It is read once through a fallible path: `EngineTools::new` returns an error that its three callers report before serving anything. The file is not Rust, so `cargo xtask lines` does not count it. Names, titles and descriptions stay in Rust, and `core/hyalos/src/mcp/` is unchanged. `tools_list_matches_the_base_commit_fixture` pins the whole `tools/list` answer against a fixture written from the base commit. `local_1_3_the_schema_limits_match_max_tasks` pins the file's literal `maximum` of 100 to `MAX_TASKS`.

**What was written twice is written once.** Each candidate, with what happened to it:

| Candidate | What happened |
|---|---|
| The MCP tool schemas, `approval_schema` and `learnings_schema` (`mcp_cmd.rs`) | Moved to `tools.json`, loaded with `include_str!` |
| `Engine::reevaluate_hold`, `Reevaluation`, `open_hold`, `ReevaluatedAnotherRequest` | Removed, as above |
| The bare Cedar evaluator in `core/policy/src/cedar.rs` (`ParseError`, `Query`, `parse`, `ids`, `judge`, `build`) | Kept. The errored-`forbid` tests call the bare `parse`, and none runs under `load_with`. The evaluator can go only once those tests move with their assertions unchanged. |
| `merge_cmd`'s copy of `run_cmd`'s `Failure`, and its token-revoke text | Shared: `merge_cmd` uses `run_cmd::Failure` and `run_cmd::revoke`. The runner's `revoke` calls the same function. |
| The six local `fn code` copies of `ReasonCode::new(text).unwrap_or_else(ReasonCode::unavailable)` | One helper, `hyalos_types::reason::code`. The test-only copy in `core/engine/src/learnings.rs` stays. |
| The flag-value loop in `log_cmd`, `run_cmd/parse.rs`, `merge_cmd`, `plugin_cmd` and `mcp_cmd` | One helper, `hyalos::value`, with the same error text |
| The `Stamps` clock and the open-task check in `run_cmd/drive.rs` and `run_cmd/release.rs` | Shared as `Stamps::after` and `open_task` |
| The 16 `submit_checked(at, Origin::Engine, …)` calls | One helper, `Engine::by_engine` |
| The broker's admitted-and-live check in three handlers (`core/broker/src/serve.rs`) | Kept. A helper costs more lines than it saves: the manifest it would return is borrowed while `self.held` is borrowed mutably. |
| The `Ending` choice in the container and microVM substrates | Shared as `hyalos_substrate::Ending::of`, in the same order: a stop, the deadline, a lost run, then the exit code |
| `tier_group`, used only by a policy test | Moved into `core/policy/tests/shipped.rs` |
| The sweep beyond §2.8: the `Display`, `Debug` and serde impls of `PluginName`, `AgentName`, `SubstrateName` and `ReasonCode` | One `text_type!` macro in `hyalos-types`. Each type keeps its own error text. |
| The sweep: the short-code check of `ReasonCode`, `AgentName` and `SubstrateName` | One `is_code` function in `hyalos-types` |
| The sweep: 22 `eprintln!("hyalos: …")` and exit-code arms in the `hyalos` crate's commands | One helper, `hyalos::fail`, with the same text and exit codes. The broker's `hyalos broker:` lines are left as they are. |
| The sweep: the methods `ActorPrompt` and `ReaderPrompt` share | One `shared_prompt!` macro. Only `ReaderPrompt` takes tainted text, as before. |
| The sweep: the ten decision kinds listed in `Event::decided_by`, `signed` and `with_signed` | One `decision!` pattern |

**Together they pay for Slices 3 to 5.** After this change the trusted core is 29,077 lines, 444 fewer than at `5523b6a`. Each later slice of the pack spends from this figure, and none takes the core above 29,521 (ADR-0154).

## Consequences

The engine has one way to release a hold, a decision. A future feature that asks a gate again needs its own ADR and its own lines. It cannot revive this path for free.

The tool schemas are data that a reviewer reads as JSON, beside the code that serves them. They are pinned twice, by the fixture and by the existing name tests. A schema edited in the file alone fails the fixture test.

The macros make four type definitions and two prompt types shorter but less explicit. Each macro sits beside the types it serves, or in `hyalos-types`' `lib.rs`, and writes only what the hand-written impls wrote.
