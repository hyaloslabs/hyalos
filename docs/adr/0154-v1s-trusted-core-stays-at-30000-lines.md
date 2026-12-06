# ADR-0154: v1's trusted core stays at 30,000 lines, and a change pays for its lines

**Status:** Proposed

## Context

[ADR-0017](0017-workspace-layout-and-trusted-core-boundary.md) caps the trusted core, `core/`, at 30,000 lines: the code one person can review end to end. At `9978ff9` it is 29,521 lines, 98.4% (#616). The `hyalos-kernel-engine` pack's handoff added about 930 lines to `core/hyalos`, which is now 12,887 lines, 44% of the core. The next feature of any size would not fit.

These are the options #616 weighed:

- **Move the commands that hold no secret and make no decision into a separate binary outside the trusted core.** We checked `core/hyalos` module by module, and almost nothing qualifies:
  - `setup_ask` reads the passphrase and the provider keys, and records signed decisions.
  - `app_manifest` receives the GitHub App's private key.
  - `setup_cmd` parses the operator's key file to check it.
  - `log_cmd` opens the log and `engine.key`.
  - `tools_cmd`, `runs` and `run_cmd` reach the engine.
  - `os_cmd` signs.

  Only `doctor` (137 lines) is free of both. Moving code into a `crates/` dependency of the binary would only hide it from the count: it would still run in the process that holds the keys.
- **Split the CLI into a thin client outside the trusted core and a daemon inside it.** This is the largest saving, but it is a redesign of how every command reaches the engine.
- **Raise the budget.** This grows what a reviewer must read before the independent review (#63) has taken place.

## Decision

**The trusted core's budget stays at 30,000 lines, and no ADR raises it before the independent review (#63) has reported.**

- **A change pays for its lines.** A change that adds lines to `core/` removes at least as many elsewhere in `core/`, or it waits. `cargo xtask lines` already fails above 30,000, and this ADR adds no new check. It records that the answer to a full budget is removal, not a raise.
- **New feature work goes to hyalOS** by default. There, [ADR-0153](0153-the-notary-and-the-test-stand-ins-leave-hyalos-budget.md) leaves about 2,500 lines of room. A plan pack that touches `core/` states the lines it adds and what it removes to pay for them.
- **The client/daemon split is the way out** if v1 needs a feature that removal cannot pay for. It is planned as its own pack, with an ADR that supersedes this one, and is not started before then.

## Consequences

- **The reviewer's task stays bounded.** The independent review reads at most 30,000 lines of core, the number the PRD promised.
- **v1 grows only by removal.** Dead code, duplicated helpers and superseded paths in `core/hyalos` become the room any v1 fix needs. A fix that cannot find the lines waits for the split.
- **Small changes pay too.** A security fix to `core/` is held to the same rule, which is the cost we accept. A fix too urgent to wait for removals may go over the budget only through a new ADR that names it.
- **The obvious split does not work.** Splitting setup or the reports into a separate binary was examined and rejected, as the Context explains, so the next person to look at the budget need not repeat that analysis.
