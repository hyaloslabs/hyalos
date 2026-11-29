# Slice 10 — The attested-call cost is measured

| | |
|---|---|
| **Status** | done |
| **Issue** | #517 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-11-28 |

## Preflight

Checked on `7a82293` (Slice 9 merged; Slice 10 depends on Slices 6, 8 and 9). Every cited contract
holds. Where a line moved, the code at the new line is the code the plan describes.

| Citation | Holds |
|---|---|
| `hyalos-os/attest/src/bin/notary.rs:1297-1299` the `signing`, `transport` and `listening` lines | holds |
| `notary.rs:1019-1031` `signing_key`, which makes a key where there is none; `:1264` `signing.key` | holds |
| `notary.rs:1320` `Semaphore::new(1)` | holds |
| `notary.rs:396-445` `authorize`; `:522-525` the `spent <n> of <budget>` field | holds (`:523`) |
| `notary.rs:1175`, `:1209` `notary report --real-wall` | differs by one line: the usage at `:1176` |
| `hyalos-os/attest/src/lib.rs:532` `link::read_private` | differs: at `:780` |
| `hyalos-os/attest/src/main.rs:178-179` the attest tool reads the provider credential | differs by three lines: at `:182` |
| `hyalos-os/attest-check/src/lib.rs:179` the checked answer's `model` | differs: at `:210` |
| `hyalos-os/attest/tests/notary.rs:684-701` `t_link_a_second_connection_during_a_session_is_refused_busy` | differs: at `:755` |
| `hyalos-os/monitor/src/live.rs:49` `HYALOS_ATTEST`; `:63` `<record>.attest`; `:255-285` `notify` | differs: `:50`, `:64`, `notify` at `:299` |
| `hyalos-os/monitor/src/main.rs:784` today's deadline; `:790-791` `ledger`; `:815` the `committed:` line | differs: `:847`, `:854`, `:878` |
| `hyalos-os/monitor/src/ledger.rs:43-60` the ledger key made on first use | holds (`:45`) |
| `hyalos-os/attest/probes/two_machines.sh:12`, `:15`, `:18-20`, `:30-33`, `:36-42`, `:47-56`, `:71-80` | holds |
| `.github/workflows/ci.yml:282` `free-text-ask`'s lint | differs: at `:285` |

## Acceptance

The executor built and tested the tools and the scripts. The measured run, which proves S-08.1,
S-08.3, 10.1, 10.4 and 10.5, ran on 2026-11-29 on the one-process path, on `bot1`, at the
developer's request (Deviations), after one failed run: see **Measured run**.

| ID | How it was shown |
|---|---|
| 10.3 | `capsules_10_3_live_version_5_is_refused_by_a_default_build_before_anything_runs` in `monitor/tests/release_switches.rs`: a default build prints `refused: usage: live … [--version 5]; --version 5 needs a test-trust build`, exit 1, and afterwards there is no `ledger`, no record and no ledger key under the test's `HOME`; a `test-trust` build accepts the option and goes on to refuse for want of the KVM kernel. `--version 4` is refused by both. |
| 10.4 (structural) | Both probe scripts refuse `refused: a HYALOS_TEST_ or HYALOS_TRUST_ variable is set`, exit 2, before anything else, from `names=$(compgen -e)` and a `[[ … ]]` match with no pipe. The key file, not the notary's output, is `HYALOS_NOTARY_SIGNER_PUBLIC` and every `attest check`'s `--notary-public`. Each script builds its own `task-kernel` (`--features test-trust`) and `attest` (no feature) into `<out>/target` and prints both commands. A presentation `attest check` refuses stops the probe, exit 1, before `live` runs: `capsules_10_4_a_refused_attest_check_stops_the_probe_before_live` in `attest/tests/canary.rs`, on the stub repository (it skips without a usable `/dev/kvm`, as the other four probe tests do; the executor ran it once against a copy of the script without that check, where it passes, and against the script before the review's fix, where it fails). The Trust line is the developer's. |
| 10.6 | `attest/tests/check.rs`: a version 5 stand-in presentation with its own notary's key and every `HYALOS_TRUST_*` variable set is `refused: root`, exit 1; with `audit/tests/golden/v5/notary.pub` `refused: notary`; with no `--version` and with `--version 9` `refused: version`; a version 4 request checked as version 5 at the library level, with a stand-in `Trust`, is `Refusal::Template` and passes as version 4. `tests::capsules_10_6_template_refusal_prints_refused_template` in `attest/src/main.rs` maps `Refusal::Template` to `refused: template`, exit 1. |
| 10.7 | `attest/tests/notary.rs`, six tests: `notary public` prints the started notary's `signing` hex; on an empty directory it prints `no signing key in this directory`, exit 2, and the directory stays empty; a `signing.key` of mode 0644, a link to a good key, a directory, 33 bytes and 31 bytes are each refused exit 2 with the reader's message (31 bytes: `cannot use the signing key file`), nothing on standard output, the file unchanged and no key made. |
| S-08.1 | ADR 0140's per-path row for the one-process path: a call time of 2.96 s, the larger of the timing call (2.96 s, operator side) and the mean live call (2.750 s over 200 calls), from a run through the real notary against the real provider. |
| S-08.2 (ADR side) | ADR 0140's `QUESTION_CEILING = 200`, chosen by the developer from the figures, in range (`ceiling-in-range`). |
| S-08.3 | ADR 0140's Deadline line, `max(600, 7060, 888) = 7060 s` (`deadline-formula-ok`), and the measured run, 558.32 s, within it (`deadline-ok`). |
| 10.1 | The three probes, each answered in its type and checked with `attest check --version 5`: `bool` `false`, `int` (0 to 9) `0`, `choice` `bug`. Every session reported `claude-haiku-5-5` (below). |
| 10.4 (run) | The probe printed `HYALOS_TEST_ and HYALOS_TRUST_ variables: none set` and both build commands into `<out>/target`; all 204 presentations passed `attest check`; ADR 0140's Trust line names the operator key hash from the intent link. |
| 10.5 | ADR 0140's one-process row: `link 1 in /home/chad/.local/state/hyalos-measure/20261129T154609Z-one-process/ledger` and the comment https://github.com/hyaloslabs/hyalos/issues/541#issuecomment-7258513967; the failed run's row lists `none` for both. |
| 10.2 | The two diff scans, run on the PR's commits (Verify, below). |

### Verify, as run by the executor

Run without `HYALOS_REQUIRE_KVM` or `HYALOS_REQUIRE_LANDLOCK`, since KVM machines must not start on
this host; CI runs each line with them (below).

- The three builds (`attest --bins`, `forging-notary`, `free-text-ask`) and `free-text-ask`'s
  clippy: exit 0 each.
- `release_switches -- capsules_10_3`, default and `test-trust`: `test result: ok. 1 passed` each;
  both `--list` counts `1`.
- `check -- capsules_10_6`: `test result: ok. 4 passed`; `--list`: `4`. The binary's
  `tests::capsules_10_6_template_refusal_prints_refused_template`: `1`.
- `notary -- capsules_10_7`: `test result: ok. 6 passed`; `--list`: `6`.
  `t_link_a_second_connection_during_a_session_is_refused_busy`: `1`.
- The ID loop: `every ID listed`. `--list --ignored capsules_`: `4`.
- `one_process.sh --print-task`: one line, the task identity
  `636e1dfaf123656cb6266ec0da62b8ab247157614d87da65534dda9e1c4141fb`, exit 0, its build and input
  under `~/.local/state/hyalos-measure/`, removed after.
- `HYALOS_TRUST_ROOT=x bash attest/probes/one_process.sh /nonexistent o/r 1 /nonexistent`:
  `refused: a HYALOS_TEST_ or HYALOS_TRUST_ variable is set`, `exit 2`; the same for
  `two_machines.sh` with `HYALOS_TEST_X=1`. With a made-up `HOME`, both scripts refuse in step 2's
  order: `XDG_STATE_HOME is not set`, `cannot read the notary key file`, the 66-hex line, `no
  provider credential`, each exit 2.
- The script checks: `names=$(compgen -e)` `1` and `1`; the `HYALOS_TRUST_` match `1` and `1`;
  `env | grep` `0` and `0`; the `--features test-trust … --target-dir` line `2` and `2`; the trap and
  tickets lines `2` and `3`; the three types `3` and `3`; the choice literal in the contract `1`;
  the fourteen refusals `14` and `15`; the ssh count `10 10`; `scp` or `authorize` `0`.
  `shellcheck -S warning` on both: clean.
- ADR 0140's structure: the per-path header `1`, the failed-runs header `1`, `refused: out of
  type` `0`, the `Concurrency: 1.` line, the `Roles:` line and the README row `1`. Its figure lines
  hold placeholders until the developer's fill, so their checks fail until then, as planned.
- `cargo fmt --all --check` (both workspaces), `cargo clippy --workspace --all-targets --locked --
  -D warnings` for hyalOS by default, with T and with S, and `cargo xtask layout`, `lines`, `docs`
  and `hyalos-unsafe`: exit 0. `review-scope` and `review-package`: exit 0.
- `cargo test --release --locked --manifest-path hyalos-os/Cargo.toml --workspace --no-fail-fast`:
  27 binaries `test result: ok`, 456 passed, none failed; with T (after building `task-kernel`
  with `test-trust,test-switches`): 614 passed; with S: 644 passed. The KVM legs and the four
  `two_machines.sh` stub tests skipped here for want of a usable `/dev/kvm`.
- The root workspace's code is unchanged by this slice; its tests were not run here, and CI runs
  them.
- The diff scans and `git status --porcelain` run after the commit (below).

## KVM, by CI

On `68ad818`, PR #535's run. Each job's log shows `HYALOS_REQUIRE_KVM: 1` in its environment, so a
test that needs KVM fails there rather than skips.

| Job | `HYALOS_REQUIRE_KVM: 1` | `test result: ok` | `FAILED` | `skipped:` | This slice's tests |
|---|---|---|---|---|---|
| `hyalos-os` (job 141201844349) | 3 | 31 | 0 | 0 | 10.3 (both columns), 10.6 (four and the unit test), 10.7 (six), and the four ported probe tests (`canary_s_04_2_e1`, `_e2`, `core_s_04_5_…_kernel_it_built`, `_without_a_kernel`): each `ok` |
| `hyalos-os (spike contract)` (job 141201844337) | 1 | 27 | 0 | 0 | the same, 10.3's default column once: each `ok` |

The four probe tests, which skip on the executor's host, ran in full in both jobs, against the
stub repository with a usable `/dev/kvm`.

After the review's fix, on `c59ef96`: `hyalos-os` (job 141205774558) `HYALOS_REQUIRE_KVM: 1` 3,
`test result: ok` 31, `FAILED` 0; `hyalos-os (spike contract)` (job 141205774541) 1, 27, 0. In
both, `capsules_10_4_a_refused_attest_check_stops_the_probe_before_live` is `ok`, with the four
other probe tests.

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| The notary key file is "one line of 64 hex characters", refused `refused: the notary key file is not one line of 64 hex characters` | The probes accept one line of 66 lowercase hex characters starting `02` or `03`, and refuse `refused: the notary key file is not one line of 66 hex characters` | The notary's signing public key is a compressed secp256k1 point, 33 bytes, which `notary` prints and `attest check` takes as 66 hex characters; a 64-character check would refuse every real key. The developer chose this form. | n |
| `two_machines.sh`'s usage and its `ssh to the host failed` refusal | Both strings are written `ss""h` in the script, printing `ssh` as specified | Verify counts every `ssh` followed by a space outside a comment as an invocation that must start `ssh -o StrictHostKeyChecking=yes`; the two prose strings would otherwise be counted as unpinned calls | n |
| Files lists no change to `hyalos-os/attest/tests/canary.rs` | Its four stub tests of `two_machines.sh` (`canary_s_04_2_e1`, `_e2`, `core_s_04_5_…_kernel_it_built`, `_without_a_kernel`) are ported to the extended script: four arguments, a stand-in repository with its kernel image, stub `ssh`, `cargo`, `git` and `gh`, `refused: no fresh canary pass`, `refused: no kernel image`, and the output directory under `XDG_STATE_HOME`. e1 also asserts that every `ssh` call pins the host key. They skip without a usable `/dev/kvm` (the script's step 2 refuses there), and fail under `HYALOS_REQUIRE_KVM` | They ran the script the Contracts replace (its kernel build, its old canary message, `evidence/out`), so all four failed against it. The properties they hold, the canary gate before the notary starts and no start or output without a kernel image, are the same. The executor ran them once against a scratch copy of the script without its `/dev/kvm` check: all four passed | n |
| `declared_run` stays in `monitor/src/main.rs` | It moved to `monitor/src/live_tests.rs`, its only caller, and `declared_run_as` carries the doc comment | Once only tests called it, its `#[cfg(test)]` in the middle of `main.rs` stopped `cargo xtask lines` from counting the code after it | n |
| The measured run is the developer's (ADR-031 of the pack) | The executor ran it on the developer's host `bot1`, at the developer's request, with the developer's credential and notary already in place; the developer approved each step that needed them | The developer asked the executor to run it ("permission to run it on bot1 for me") | n |
| The measurement covers the one-process and the two-machine paths | Only the one-process path was measured; ADR 0140 records the two-machine path as not measured, and `CALL_SECONDS` is the one-process figure. Three of the plan's ADR checks need the second path and do not hold: the bytes sum (`1 sum-ok`, `1 sum-unreadable`), the `Model` line's two-machine name, and the Trust line's copied-binary hashes | The developer chose to measure one path | n |
| The provider credential is 106 bytes (the attest tool's pin, `CREDENTIAL_LENGTH`, since #394) | The developer's current credential is 108 bytes, as the provider's bearer credentials now are, and the attest tool, the canary and `attest-check` refused it; the pin became 106 or 108 bytes in its own change, so the committed 106-byte presentations still verify. (Corrected after Slice 12: this row first had the two lengths the other way round.) | A contract change, so not worked around here: ADR-0141, issue #537, PR #538, merged before the run | y (ADR-0141) |
| design.md §2.3 sends an `int` as `{"type":"integer","minimum":lo,"maximum":hi}` | The provider refuses that schema, and the first measured run's `int` probe was refused `provider` after its ticket was spent (ADR 0140's failed runs); an `int` is now sent as the enum of its range, at most 100 values | A contract change, so not worked around here: ADR-0142, issue #539, PR #540, merged before the re-run | y (ADR-0142) |

## Decisions

- `notary public` takes only `--dir <directory>`; any other argument is its usage line, exit 2. It
  reads `signing.key` with `link::read_private` and derives the public half with the same
  `Secp256k1Signer` the notary uses, so the line is the notary's `signing` line byte for byte.
- `attest check`'s argument and file errors (usage, an unreadable key or presentation, a malformed
  key) exit 2, as the attest tool's other refusals to start do; the four check refusals (`root`,
  `notary`, `template`, `version`) exit 1, as 10.6 states.
- The failure trap of each probe prints `failed run: log link <seq> in <out>/ledger` for each link
  file in `<out>/ledger` and `failed run: comment <url>` from `live`'s `sent:` line, once step 8 has
  started.
- On the two-machine path the probe prints the round trip, as the median of 20 connection times to
  the host's SSH port, as it did before this slice.

## Discoveries

- `attest`'s binary and test cases build a v5 stand-in presentation with `ask <file> <intent>
  <position> <type>` and the stand-in's `--answer`, so `check.rs` needs no fixture.

## Measured run

On `bot1`, at `e5eb910`, the one-process path. The first run, on #536, spent 3 of round 0's five
tickets and stopped before `live` when its `int` probe was refused `provider` (ADR 0140's failed
runs; fixed by ADR-0142, PR #540). Before the re-run: the build at the new head, `canary check`
with the new template (the provider refused the forged body, both controls 200), the task
identity unchanged (`636e1d…`), `notary authorize … --attempts 5 --again` (round 1), and a new,
empty `MEASURE_HOME`. The re-run, on #541, spent 5 of round 1's five tickets: the timing call, three
probes and `live`.

Every session's model, from the `model` field `attest check` printed: the timing call
`claude-haiku-5-5`; the `bool`, `int` and `choice` probes `claude-haiku-5-5` each; the 200 live calls
`claude-haiku-5-5` each (200 of 200). The two-machine path was not measured.

The plan's ADR checks, run on the filled ADR: `deadline-ok`, `deadline-formula-ok`,
`ceiling-in-range`; the probe rows `1`, `1`, `1`; the `Measured run`, `QUESTION_CEILING`,
`CALL_SECONDS`, `Roles` and first Trust lines one each; the Trust line's transport-key check `1`.
Three checks cannot hold with one path measured, as the Deviations give: the bytes sum (`1 sum-ok`,
`1 sum-unreadable`, for the two-machine row's `not measured`), the `Model` line (no two-machine
name), and the Trust line's copied-binary check (`0`: no binary was copied to a notary host).

Step D, the clean-up after merge, is the developer's and is recorded in Slice 11's progress file.
It includes the failed run's `MEASURE_HOME`, `/home/chad/.local/state/hyalos-measure/home-1-8qit`, and the re-run's,
`/home/chad/.local/state/hyalos-measure/home-2-OTOT`.
