# ADR-007: A wrong guest check is a guest bug, not a refusal, and who merges each slice

**Status:** accepted (developer, 2026-11-29)

**Proposed by:** author (cold-read); accepted for the developer by the Facilitator in cold-read round 1, the developer having delegated every checkpoint answer but a real security issue on 2026-11-29

## Context

ADR-006 rejected treating the patched check as a trust boundary. Its reason was that a wrong guest check "can only skip a record or lose an effect, which fails closed". The cold read's Trust reviewer (PT1) showed that this premise is false as stated:

- A check that is too strict skips a valid record, and the run ends `ok` with a lower count.
- A check that is too loose keeps a bad record. The monitor refuses that record only when its bytes reach a question. `hyalos-os/tasks/triage/script.py:47-54` counts a record with no tab, or with a number field that is not decimal, as `other` without asking, so `total` can be wrong with no `ModelRefused`.

The same reviewer (PT2) found that no one is named to merge each slice's pull request, although the slices form a chain and S-05.2 ties ADR acceptance to the last commit before the merge.

This ADR amends ADR-006 on both points. It does not change ADR-006's decision that the patch is not a `hyalos-os/review/scope.toml` row.

## Options

1. **Keep ADR-006's decision and correct its premise.** Chosen. A wrong guest check gives a wrong result inside the guest program, in the same way a bug in `script.py` or in today's Python `_utf8` walk would. hyalOS never trusts a guest program to be correct. It attests which guest and script ran, by hash, and the record replays byte for byte, so a wrong count can be reproduced and audited. The monitor's own checks, its strict `from_utf8` on every question (`hyalos-os/monitor/src/live.rs:289`) and its input limits, are unchanged. The patched check moves a correctness property from Python code in the SDK into C code in the guest. Both are inside the attested program, so the trust boundary does not move. A wrong check is caught before merge by S-01.1's comparison with `std::str::from_utf8` and its boundary sweep.
2. **Treat the patch as a boundary**: an independent review of `strict-utf8.patch`, an independent rebuild, or a `scope.toml` row. Rejected: the guest is not trusted for correctness by any part of hyalOS, so a review would protect a property the system never relies on. `scope.toml`'s rows are Cargo lockfile crates (ADR-0135).
3. **Add a guard in the SDK or the script** that proves every kept record strict or makes it reach a question. Rejected: it duplicates the patched check in Python, which is the fuel cost this pack removes. S-01.1 already proves the native check equals `from_utf8`.

## Decision

- The premise in ADR-006, Options 1 is replaced: a wrong patched check is a correctness bug in the attested guest program. It can give a wrong `ok` count. It is caught before merge by S-01.1, and after merge it can be reproduced from the record. It is not a new trust boundary, because the guest's correctness is not a trust assumption of hyalOS.
- **Merging.** The executor, driving each slice with `ship-issue`, merges that slice's pull request once CI's `hyalos-os` and `lint` jobs pass and the review loop is clean. It merges with `gh pr merge --squash --delete-branch --admin`. The developer gave the executor a standing approval to do this for green, reviewed pull requests on this repository (main needs a code-owner review), and the developer's `gh` login on the executor's host holds the admin right. If the merge is refused, the executor stops and asks the developer, and does not retry another way. The next slice starts from the updated `origin/main`. Each new ADR's Accepted commit is the last commit pushed before that merge. If review asks for a change after it, the change goes in a new commit, and the Accepted change moves to a final commit pushed after it.

## Consequences

`README.md`'s Brief, the prd's Reliability requirement and Failure modes, and `design.md`'s security modifier say "a wrong result inside the guest, caught by S-01.1", not "fails closed". ADR-0145 states the corrected premise when it says why the patch is not a `scope.toml` row.
