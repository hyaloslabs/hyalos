//! The connector tools' shared library (design.md §1 and §2.6 of
//! `docs/plans/hyalos-kernel-connectors`). An effect tool reads its one credential from descriptor 3
//! and its body from standard input, checks both before any connection, makes one request with
//! redirects off and no retry, and reads at most 1 MiB of the reply.
//!
//! Nothing here formats an error, a URL or a credential: every failure is the empty [`Failed`], and
//! a tool turns it into exit 1 with nothing printed.

#![forbid(unsafe_code)]

pub mod discord;
pub mod github;
pub mod osv;

use std::{
    env::VarError,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write as _},
    path::{Path, PathBuf},
    time::Duration,
};

/// The most bytes a body may hold (`MAX_BODY` in `hyalos-os/audit/src/record.rs`).
pub const MAX_BODY: usize = 65_536;
/// The most bytes a credential may hold once one trailing newline is trimmed (design §2.16 A11).
pub const MAX_CREDENTIAL: usize = 4_096;
/// The most bytes of a reply a tool reads (design §2.16 B1).
pub const MAX_REPLY: usize = 1 << 20;
/// The one request's limit, under the monitor's 35-second `TOOL_LIMIT` (design §2.6).
pub const TIMEOUT: Duration = Duration::from_secs(30);
/// The most records a framed inputs file holds (`MAX_RECORDS` in `monitor/src/inputs.rs`).
pub const MAX_RECORDS: usize = 4096;
/// The longest record (`RECORD_MAX` in `monitor/src/kvm.rs`, the guest heap's size).
pub const RECORD_MAX: usize = 0x100_0000;

/// A failure. It holds nothing, so nothing can be echoed from it.
#[derive(Debug, PartialEq, Eq)]
pub struct Failed;

/// Makes every panic, in any thread, end the process with exit 1 and print nothing (design §2.6).
pub fn silence() {
    std::panic::set_hook(Box::new(|_| std::process::exit(1)));
}

/// Ends a tool: the receipt on one line and exit 0, or exit 1 with nothing printed.
pub fn finish(receipt: Result<String, Failed>) {
    let mut out = io::stdout().lock();
    match receipt {
        Ok(line) if writeln!(out, "{line}").and_then(|()| out.flush()).is_ok() => {}
        _ => std::process::exit(1),
    }
}

/// The credential on descriptor 3 (design §2.6, §2.16 A11, A12).
pub fn credential() -> Result<String, Failed> {
    credential_at(Path::new("/proc/self/fd/3"))
}

/// The credential in the regular file at `path`: one trailing newline trimmed, then 1 to 4,096
/// ASCII graphic bytes. A longer one is refused, never truncated.
pub fn credential_at(path: &Path) -> Result<String, Failed> {
    if !fs::metadata(path).map_err(|_| Failed)?.is_file() {
        return Err(Failed);
    }
    let mut raw = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_CREDENTIAL as u64 + 2).read_to_end(&mut raw))
        .map_err(|_| Failed)?;
    let raw = raw.strip_suffix(b"\n").unwrap_or(&raw);
    if raw.is_empty() || raw.len() > MAX_CREDENTIAL || !raw.iter().all(u8::is_ascii_graphic) {
        return Err(Failed);
    }
    String::from_utf8(raw.to_vec()).map_err(|_| Failed)
}

/// The body on `input`: at most [`MAX_BODY`] bytes of UTF-8 holding no bidirectional control
/// (U+202A to U+202E, U+2066 to U+2069) and no C0 control but `\n` and `\t` (design §2.16 A17).
/// It reads at most one byte past the limit.
pub fn body(input: impl Read) -> Result<String, Failed> {
    let mut raw = Vec::new();
    input
        .take(MAX_BODY as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| Failed)?;
    if raw.len() > MAX_BODY {
        return Err(Failed);
    }
    let text = String::from_utf8(raw).map_err(|_| Failed)?;
    let refused = |c: char| {
        matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
            || (c < ' ' && c != '\n' && c != '\t')
    };
    match text.chars().any(refused) {
        true => Err(Failed),
        false => Ok(text),
    }
}

/// The origin a tool sends its one request to: `fixed`, the tool's own. Only a build with the
/// `test-switches` feature asks `lookup` (each binary passes `std::env::var`) for an override, and
/// only that build holds the variable's name (design §2.16 B2).
pub fn origin(
    fixed: &str,
    lookup: impl FnOnce(&'static str) -> Result<String, VarError>,
) -> String {
    #[cfg(feature = "test-switches")]
    if let Ok(over) = lookup("HYALOS_TEST_CONNECT_BASE_URL") {
        return over;
    }
    #[cfg(not(feature = "test-switches"))]
    let _ = lookup;
    fixed.to_string()
}

/// Makes the one `POST` of `json` to `origin` and `path`, with redirects off, `timeout` for the
/// whole exchange and no retry. Returns the reply, at most [`MAX_REPLY`] bytes, when its status is
/// `status`.
pub fn post(
    origin: &str,
    path: &str,
    headers: &[(&str, &str)],
    json: &str,
    status: u16,
    timeout: Duration,
) -> Result<Vec<u8>, Failed> {
    exchange(origin, path, headers, Some(json), status, timeout)
}

/// Makes one `GET` of `origin` and `path`, as [`post`] makes its `POST`.
pub fn get(
    origin: &str,
    path: &str,
    headers: &[(&str, &str)],
    status: u16,
    timeout: Duration,
) -> Result<Vec<u8>, Failed> {
    exchange(origin, path, headers, None, status, timeout)
}

fn exchange(
    origin: &str,
    path: &str,
    headers: &[(&str, &str)],
    json: Option<&str>,
    status: u16,
    timeout: Duration,
) -> Result<Vec<u8>, Failed> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(timeout)
        .build();
    let method = if json.is_some() { "POST" } else { "GET" };
    let mut request = agent.request(method, &format!("{origin}{path}"));
    for (name, value) in headers {
        request = request.set(name, value);
    }
    let reply = match json {
        Some(json) => request
            .set("Content-Type", "application/json")
            .send_string(json),
        None => request.call(),
    };
    let reply = reply.map_err(|_| Failed)?;
    if reply.status() != status {
        return Err(Failed);
    }
    let mut raw = Vec::new();
    reply
        .into_reader()
        .take(MAX_REPLY as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|_| Failed)?;
    match raw.len() > MAX_REPLY {
        true => Err(Failed),
        false => Ok(raw),
    }
}

/// The `hyalos.inputs/2` bytes of `records`, as the monitor's `frame` writes them (`frame` in
/// `monitor/src/inputs.rs`), or a failure past [`MAX_RECORDS`] or [`RECORD_MAX`].
pub fn frame(records: &[Vec<u8>]) -> Result<Vec<u8>, Failed> {
    if records.len() > MAX_RECORDS || records.iter().any(|r| r.len() > RECORD_MAX) {
        return Err(Failed);
    }
    let mut out = b"hyalos.inputs/2\n".to_vec();
    out.extend_from_slice(&(records.len() as u32).to_be_bytes());
    for record in records {
        out.extend_from_slice(&(record.len() as u32).to_be_bytes());
        out.extend_from_slice(record);
    }
    Ok(out)
}

/// `<out>.pending`, where [`publish`] writes before it publishes.
pub fn pending(out: &Path) -> PathBuf {
    let mut name = out.as_os_str().to_owned();
    name.push(".pending");
    PathBuf::from(name)
}

/// Publishes `bytes` at `out` without replacing anything (design §2.16 A14): `<out>.pending` is
/// created new, written and synced, hard-linked to `out`, which fails if `out` exists, and removed.
/// A pending file this call did not create is left alone; one it created never survives it.
pub fn publish(out: &Path, bytes: &[u8]) -> Result<(), Failed> {
    let pending = pending(out);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)
        .map_err(|_| Failed)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    let linked = written.and_then(|()| fs::hard_link(&pending, out));
    let removed = fs::remove_file(&pending);
    match (linked, removed) {
        (Ok(()), Ok(())) => Ok(()),
        (Ok(()), Err(_)) => {
            let _ = fs::remove_file(out);
            Err(Failed)
        }
        _ => Err(Failed),
    }
}

#[cfg(test)]
mod github_tests;
#[cfg(test)]
mod lib_tests;
#[cfg(test)]
#[path = "../tests/responder/mod.rs"]
mod responder;
