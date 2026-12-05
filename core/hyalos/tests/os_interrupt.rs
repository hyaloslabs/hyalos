//! Slice 7 of `docs/plans/hyalos-kernel-engine`, S-01.4.e1: the operator presses Ctrl-C while a
//! hyalOS step's monitor runs. `hyalos os run` runs in this process on a thread, with `SIGINT` and
//! `SIGTERM` taken by an [`Interrupt`] as the binary takes them, and once the stub monitor has
//! started, the test sends this process `SIGINT`. The monitor's session is stopped, and `job.ended`
//! is `failed run.interrupted`.
//!
//! This file is its own test executable, so the signal it sends reaches no other test.

use std::time::{Duration, Instant};

use hyalos::interrupt::Interrupt;
use hyalos_types::{Event, JobOutcome};
use rustix::process::{Signal, getpid, kill_process};

mod os_fixture;

use os_fixture::*;

#[test]
fn engine_s_01_4_e1_signal_side_ctrl_c_stops_the_monitors_session_and_ends_the_job_failed() -> Res {
    let m = Machine::new("s-01-4-e1")?;
    m.signed()?;
    m.live("sleep")?;
    let _reaper = m.reaper(vec![]);
    let (again_tx, again) = std::sync::mpsc::channel();
    let began = Instant::now();
    let result = std::thread::scope(|s| -> Res<_> {
        let run = s.spawn(|| {
            let interrupt = Interrupt::on_signals(move |signal| {
                let _ = again_tx.send(signal);
            })
            .map_err(|e| (1, e.to_string()))?;
            m.os_run_until(&interrupt, Instant::now, Duration::from_secs(60))
        });
        let started = m.wait_started();
        if started.is_ok() {
            kill_process(getpid(), Signal::INT)?;
        }
        let result = run.join().map_err(|_| "the run panicked")?;
        started?;
        Ok(result)
    })?;
    let said = match result {
        Ok(said) | Err((1, said)) => said,
        Err((code, said)) => format!("exit {code}: {said}"),
    };
    assert!(began.elapsed() < Duration::from_secs(30), "{said}");
    assert!(said.contains("reason run.interrupted"), "{said}");
    assert!(
        again.try_recv().is_err(),
        "one signal is no second interrupt"
    );
    let ended: Vec<_> = m
        .events()?
        .into_iter()
        .filter_map(|e| match e {
            Event::JobEnded {
                outcome, reason, ..
            } => Some((outcome, reason.as_str().to_string())),
            _ => None,
        })
        .collect();
    assert_eq!(ended, [(JobOutcome::Failed, "run.interrupted".to_string())]);
    let session = m.pid("session").ok_or("the stub never led a session")?;
    wait_for("the monitor's session to be gone", || {
        in_session(session).is_empty()
    })?;
    Ok(())
}
