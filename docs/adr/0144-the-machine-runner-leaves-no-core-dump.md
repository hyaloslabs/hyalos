# ADR-0144: The machine runner gives up its core dump before any task byte arrives

**Status:** Proposed

## Context

ADR-0132 confines the machine runner. Its Consequences state that a runner killed by its filter
(`SIGSYS`) may leave a core dump wherever the host's `core_pattern` sends it, and the runner's
memory holds the task's inputs. A core is a way out of the run that no confinement in the runner
closes, because the kernel writes it, or hands it to a helper, after the runner is dead. The hyalOS
review package lists this as a limit, and #492 tracks it.

Two settings stop the kernel from producing a core:

- `PR_SET_DUMPABLE` set to 0 stops every core, a pipe helper's included. It also makes
  `/proc/<runner>` readable only by root, which the holder's diagnostics and the confinement tests
  rely on (Slice 7 of `docs/plans/hyalos-kernel-core`, Discoveries).
- `RLIMIT_CORE` set to 0 stops the kernel writing a core file for a file `core_pattern`. For a pipe
  `core_pattern` the kernel still runs the helper with the whole core and passes it the limit
  (`%c`). `systemd-coredump` stores no core when that limit is 0; a helper that ignores it keeps the
  core. `/proc/<runner>` stays readable.

## Decision

- The runner sets `RLIMIT_CORE` to 0, soft and hard, as the first thing `machine-runner` does: before
  it closes what it inherited, opens KVM, confines itself or reads `Boot` (`no_core_dump` in
  `hyalos-os/monitor/src/runner.rs`). The hard limit is 0, so nothing later in the process can raise
  it again.
- Fail closed. Where the call fails the runner exits `BROKEN` before any byte of the run arrives, and
  the run ends in `KernelFault`, a reason runs already give, so no record changes shape.
- The runner stays dumpable, so `/proc/<runner>` stays readable.
- Tests hold it. `core_s_04_3_both_confinements_hold_before_any_guest_instruction` pins the call,
  its refusal and its place first. `core_s_04_2_a_running_runner_is_sealed` reads a running
  runner's limit as 0 and 0 when it inherited an unlimited one.
  `issue_492_a_runner_killed_by_its_filter_leaves_no_core` (`test-switches`) shows a filter-killed
  runner leaves no core, on a host whose file `core_pattern` writes one for a shell that crashes.
- CI's `hyalos-os` job sets a file `core_pattern` and an unlimited core limit for its tests, with
  `HYALOS_REQUIRE_CORE_FILE` set so the test cannot skip there.

This supersedes ADR-0132's consequence about core dumps and nothing else in it.

## Consequences

- On a host whose `core_pattern` writes a file, or whose pipe helper honours the core limit, such as
  `systemd-coredump`, a runner killed by its filter leaves no core with the task's inputs.
- A pipe helper that ignores the limit it is handed still receives and may keep the core. The review
  package states that limit in place of the broader one. Making the runner non-dumpable would close
  it, at the cost of `/proc/<runner>`. That would be a later decision.
- A host that refuses `setrlimit` runs no KVM run. No such host is known.
