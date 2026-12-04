//! The OSV source connector (`docs/plans/hyalos-kernel-connectors`, design.md §2.9):
//! `hyalos-source-osv <packages> <out> <whole-file>...` writes `<out>` as `hyalos.inputs/2`, the
//! whole files first and then one data record per (declared entry, advisory) pair, and exits 0. It
//! exits 2 with no file when OSV lists no advisory for any entry, and 1 with no file and nothing
//! printed on any failure. It runs before the run, with no model, guest or monitor.

#![forbid(unsafe_code)]

use hyalos_connect::{Failed, TIMEOUT, frame, origin, osv, pending, publish, silence};
use std::{fs, path::PathBuf};

fn main() {
    silence();
    #[cfg(feature = "test-switches")]
    if std::env::var_os("HYALOS_TEST_CONNECT_PANIC").is_some() {
        panic!("test switch");
    }
    std::process::exit(match run() {
        Ok(true) => 0,
        Ok(false) => 2,
        Err(Failed) => 1,
    });
}

fn run() -> Result<bool, Failed> {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [list, out, whole @ ..] = &args[..] else {
        return Err(Failed);
    };
    let entries = osv::packages(&fs::read(list).map_err(|_| Failed)?)?;
    let taken = |path: &PathBuf| fs::symlink_metadata(path).is_ok();
    if whole.is_empty() || taken(out) || taken(&pending(out)) {
        return Err(Failed);
    }
    let read = |path: &PathBuf| fs::read(path).map_err(|_| Failed);
    let mut records = whole.iter().map(read).collect::<Result<Vec<_>, _>>()?;
    let data = osv::records(&origin(osv::ORIGIN, std::env::var), &entries, TIMEOUT)?;
    if data.is_empty() {
        return Ok(false);
    }
    records.extend(data);
    publish(out, &frame(&records)?)?;
    Ok(true)
}
