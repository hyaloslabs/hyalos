# Slice 7 — A hyalOS step always ends: deadline, interrupt, sweep and restart

| | |
|---|---|
| **Status** | done |
| **Issue** | #594 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`) |
| **Date** | 2026-12-05 |

## Preflight

Checked against the branch's tree at `cf1a786`.

| Citation | Holds? |
|---|---|
| `core/hyalos/src/run_cmd/os.rs` (Slice 6: `run`, `prepare`, `monitor`, `parse_args` returning the minutes, staging under `<data>/hyalos-os/staging`, run directory `<data>/hyalos-os/runs/<job seq>`) | Holds |
| `core/hyalos/src/os_launch.rs` (`helper`, `live`; the monitor starts in the engine's process group) | Holds |
| `core/hyalos/src/interrupt.rs:17-28` (`Interrupt`, `signal()`, the cancel file) | Holds (the struct is at 19) |
| `core/hyalos/tests/run_interrupt.rs:75-93` (the interrupt harness) | Holds |
| `hyalos-os/monitor/src/live.rs` calls `setsid` (now at 157-158), tools use `process_group` only; no `setsid` in `attest` | Holds: no tool or `attest` calls `setsid` (stop condition 2 does not trigger) |
| `core/engine/src/state.rs` `os_jobs()` (526), `jobs()` (454), `Job::is_running` (76); `Engine::end_os_job` writes `job.ended` and `task.completed` in one write | Holds |
| `rust-toolchain.toml` 1.99.1: `std::fs::File::try_lock` is stable | Holds |
| rustix 1.1.6 (`process` feature, already enabled): `kill_process`, `kill_process_group`, `Pid::from_raw`, `Signal::{TERM, KILL}` | Holds; `Cargo.lock` unchanged |

No difference touches this slice's Contracts.

## Acceptance

No `cargo` build, test, check, clippy or xtask command ran on the developer's host, because compiling crashes the WSL VM, and no `hyalos`, `task-kernel` or `attest` binary was run. Only `cargo fmt --all` (rustfmt) ran. Every Verify command, and the claim that each test below compiles, passes and is not skipped, has this PR's CI run as its evidence.

The non-cargo Verify lines ran here:

- Verify command 7, `test -f core/hyalos/src/run_cmd/os.rs && grep -q 'Instant::now' core/hyalos/src/run_cmd/os.rs && ! grep -nE 'SystemTime|elapsed_wall' core/hyalos/src/run_cmd/os.rs core/hyalos/src/os_launch.rs`: no output, exit 0.
- Verify rule 4's no-skip grep over the added test lines (`os_run.rs`, `os_fixture/mod.rs` and the new `os_interrupt.rs`): no output.
- `git diff --exit-code` of `core/hyalos/src/mcp/`, `core/hyalos/tests/mcp.rs` and `core/types/tests/manifest.rs`: no output, exit 0.
- Trusted core, counted by a script that applies `crates/xtask`'s rule (Rust lines before the first column-0 `#[cfg(test)]` under `core/*/src`, plus Cedar files, with no blank line and no line starting `//`). It reproduces the base's 29,250. Result: 29,367 (117 added: `run_cmd/os.rs` +75, `os_launch.rs` +45, `os_cmd.rs` −3). That is above Verify 6's 29,339 (see Deviations). CI's `cargo xtask lines` is the binding count.

`$IDS`: S-01.4, S-01.4.e1, S-01.5, S-01.5.e1, S-01.9, 7.1, 7.2, 7.3, 7.4. The tests are in `core/hyalos/tests/os_run.rs`, except S-01.4.e1, which is in `core/hyalos/tests/os_interrupt.rs`, its own executable, because it sends its own process `SIGINT`. They use the stub install directory's new scenarios (`os_fixture/mod.rs`):
- `sleep` and `quick`: the stub `exec`s `setsid` on itself, starts a runner stand-in in its group and a grandchild in a group of its own (`perl`'s `setpgrp`), and writes the record and the pids.
- `still`: sleeps 5 s, writes the record and exits 0.

Every test holds a `Reaper`, which kills what it started when it is dropped, even on failure.

| ID | How it is shown |
|---|---|
| S-01.4 | `engine_s_01_4_run_side_an_interrupt_stops_the_monitor_and_ends_the_job_failed`: the operator's cancel file (one of `Interrupt`'s ways) while the monitor sleeps gives `failed run.interrupted`, the record is linked `os.monitor_signalled`, the task completes, the stub's session, runner and tool are gone, and the marker is removed |
| S-01.4.e1 | `os_interrupt.rs`: `engine_s_01_4_e1_signal_side_ctrl_c_stops_the_monitors_session_and_ends_the_job_failed`: `Interrupt::on_signals`, as the binary takes them, then `SIGINT` to the process once the stub started: `failed run.interrupted`, no second-signal call, the monitor's session gone |
| S-01.5 | `engine_s_01_5_run_side_the_deadline_stops_the_monitor_and_ends_the_job_deadline_exceeded`: a 2-second deadline ends `deadline_exceeded os.deadline` between 2 and 8 seconds (100 ms poll, 1 s grace), the task completes, the session is gone |
| S-01.5.e1 | `engine_s_01_5_e1_run_side_the_monitor_its_runner_and_its_tools_are_stopped_at_the_deadline`, the Dry run (`-- --nocapture` prints the events): `job.ended` `deadline_exceeded os.deadline`, `record.linked` `os.monitor_signalled`, and no process whose session id is the stub's pid remains in `/proc` |
| S-01.9 (deadline side) | `engine_s_01_9_deadline_side_the_deadline_is_read_from_the_engines_monotonic_clock`: a 30-minute deadline and an injected clock that jumps an hour end the step `deadline_exceeded os.deadline` at once. S-01.9.e1 and e2 are Slice 6's |
| 7.1 | `engine_7_1_sweep_side_a_grandchild_in_its_own_group_is_gone_at_a_normal_end_and_at_the_deadline`: the grandchild, seen during the run in a group of its own within the stub's session, is gone after an exit 0 (`quick`) and after the deadline |
| 7.2 | `engine_7_2_lock_side_a_second_run_is_refused_os_busy_before_task_created`: a second run while the first holds the lock is refused `os.busy`; one `task.created` and one monitor start in all |
| 7.3 | `engine_7_3_restart_side_a_job_a_killed_engine_left_is_stopped_and_ended_before_preflight`, each case on its own machine with a job started and never ended. (a) A marker naming it with today's boot: the process leading the marker's session is killed and the job ends `failed engine.restarted`, its task completed, no link, the marker removed, all before preflight, which then refuses `os.no_kvm`. (b) Another boot id: nothing is killed, and the job still ends. (c) A zombie this test does not reap: the run waits its 1 s and is refused `os.busy`, with the marker kept and nothing written; once reaped, the next run ends the job. (d) A marker with no pid: a session leader with no terminal whose working directory is the run directory is killed, a non-leader there is left alone, and the job ends. (e) A marker that does not parse: `os.marker_unreadable`, nothing written, marker kept. (f) A marker naming an ended job is removed and the run goes on |
| 7.4 | `engine_7_4_clock_side_a_clock_that_stands_still_never_reaches_the_deadline`: the stub sleeps 5 s under a 2-second deadline with a clock that stands still, and the job ends `succeeded os.ok` |

## Deviations

| Plan said | Reality | Why | Contract affected |
|---|---|---|---|
| Verify 6 ceiling 29,339 | Measured 29,367 | The mandatory work (poll and stop, the lock, the marker and the R8 sweep, the `/proc` helpers, the interrupt) did not fit after economies | n: the binding rule is the 1,000-line cap (plan.md:98): 29,367 + 120 (Slices 8 and 9's estimates) = 29,487 ≤ 29,594. Slices 8 and 9 must count against the cap, not their planning ceilings |
| Files: modify `os_run.rs` | S-01.4.e1 is in a new `core/hyalos/tests/os_interrupt.rs` | It sends its own process `SIGINT`, so it is its own executable, as `run_interrupt.rs` is | n |
| Flow 4: `SIGKILL` to the monitor's pid and its group, then to the session | `os_launch::stop` sends `SIGTERM` to the pid and the group and waits; the session sweep's `SIGKILL` then reaches both | The group whose id is the monitor's pid lies within the session whose id is that pid, and was made after the monitor started, so the sweep covers it | n |
| A group A refusal through `refused()` | The lock's, `restart`'s and the marker's refusals are literal `code: about` texts | Saves a helper; the codes are C18's | n |

## Decisions

- `run` takes `stop: &Stop`, `(interrupt, monotonic clock, deadline, wait)`. `run_cmd::os::operator`, which `hyalos os run` calls, takes Ctrl-C and `SIGTERM` (a second exits at once, and R8 ends that job on the next run), turns `--minutes` into the deadline and passes `Instant::now` and `WAIT` (5 s).
- The lock is `File::open(<config>/hyalos-ledger)` then `try_lock`, held until the run returns. A missing directory is `os.ledger_missing`, a held lock `os.busy`.
- `restart` opens its own engine, and only when `events.db` exists, since with no log there is no job to end; so a run refused in preflight still makes no log (`engine_6_3` unchanged).
- R8 kills the marker's processes only when its job is among the unended jobs in `os_jobs` and the boot id is today's. The marker is removed after every job is ended.
- Flow 4: after the poll loop, `os_launch::stop` sends `SIGTERM` to a still-running monitor and to the group its pid leads, then waits up to `WAIT`; `kill_session(pid, start, 0)` then sends `SIGKILL` to the pid and to every session member started at or after the monitor (which covers that group), and the child is reaped. The same sweep runs after every exit.
- A record left by a monitor the engine stopped is linked `os.monitor_signalled` (C13).

## Discoveries

- The stub's `sleep` and `quick` scenarios `exec setsid "$0" session …`, which execs without forking because the stub is not a group leader. The grandchild in a group of its own is made with `perl -e 'setpgrp(0, 0); exec "sleep", "30"'` (`perl-base` is essential on Debian and Ubuntu); `dash` cannot make one without a terminal.
- A killed process the test spawned itself stays a zombie in `/proc` until the test reaps it, which is how 7.3's zombie case gives `os.busy` with the marker kept.
- For Slices 8 to 10: trusted core is 29,367 after this slice, over its planning ceiling. Slices 8 and 9 must count against the 1,000-line cap (29,594 in all), not their planning ceilings: about 227 lines remain for them.
- For Slice 8: `os_launch::live` still takes the variables as a list, and the monitor starts in `monitor` in `run_cmd/os.rs`. The handed descriptors must be closed before the poll loop, which can last up to `--minutes`.
- `Machine::new` now also needs `/usr/bin/setsid` and `/usr/bin/perl`.
