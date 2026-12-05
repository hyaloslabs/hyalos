//! The operator's bindings (design §2.2 and §2.3 of `docs/plans/hyalos-kernel-connectors`): the
//! destination and the credential file each effect kind uses. A contract names only a kind. Only a
//! real run whose contract grants a kind reads this file, before the guest loads. It opens that one
//! kind's credential file and checks it with `fstat`, and never reads a byte of it: the kind's tool,
//! found beside the monitor, reads it from descriptor 3. An engine-started monitor is handed the
//! granted kind's one line and its credential, open, instead (C9 of
//! `docs/plans/hyalos-kernel-engine`), and never opens the path that line names (ADR-011).

use crate::live::Handed;
use hyalos_audit::{CHAT, Contract, KINDS, NOTIFY};
use std::{
    fs::{self, File},
    io::{Read, Seek},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

/// The bindings file, under the operator's home, beside `ledger-key.pem` and `anthropic.key`.
const BINDINGS: &str = ".config/hyalos-spike/bindings";
const MAX_BINDINGS: u64 = 4096;
const UNUSABLE: &str = "the bindings file is not usable";

/// The granted kind's tool, the arguments its binding gives it and its open credential file. It
/// derives nothing, so no `Debug` can show a destination or the credential (design §2.16 A16).
pub(crate) struct EffectTool {
    pub(crate) kind: i32,
    pub(crate) program: PathBuf,
    pub(crate) args: Vec<String>,
    pub(crate) credential: File,
}

/// One line of the bindings file.
pub(crate) struct Binding {
    pub(crate) kind: i32,
    pub(crate) args: Vec<String>,
    pub(crate) path: PathBuf,
}

/// The effective user's id: the second field of the `Uid:` line of `/proc/self/status`.
pub(crate) fn effective_uid() -> Option<u32> {
    let status = fs::read_to_string("/proc/self/status").ok()?;
    let ids = status.lines().find_map(|line| line.strip_prefix("Uid:"))?;
    ids.split_whitespace().nth(1)?.parse().ok()
}

/// The tool arguments of a kind's destination, or `None` when it is not of the kind's form. Kind
/// `0`'s is `<owner>/<repo>#<issue>` (design §2.16 A6), split at `#`; kind `1`'s is `discord`.
pub(crate) fn destination(kind: i32, text: &str) -> Option<Vec<String>> {
    if kind == CHAT {
        return (text == "discord").then(Vec::new);
    }
    let (repo, issue) = text.split_once('#')?;
    let (owner, name) = repo.split_once('/')?;
    let named = |s: &str, also: &[u8]| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || also.contains(&b))
    };
    let ok = kind == NOTIFY
        && named(owner, b"-")
        && named(name, b"._-")
        && name != "."
        && name != ".."
        && !issue.is_empty()
        && issue.bytes().all(|b| b.is_ascii_digit())
        && !issue.starts_with('0');
    ok.then(|| vec![repo.to_string(), issue.to_string()])
}

/// Every binding of a whole file, or `None` when any part of it is malformed (design §2.2).
pub(crate) fn parse(bytes: &[u8]) -> Option<Vec<Binding>> {
    let text = std::str::from_utf8(bytes).ok()?.strip_suffix('\n')?;
    let mut out: Vec<Binding> = Vec::new();
    for line in text.split('\n') {
        let [kind, place, path] = line.split(' ').collect::<Vec<_>>()[..] else {
            return None;
        };
        let kind = kind
            .parse::<i32>()
            .ok()
            .filter(|k| k.to_string() == kind && KINDS.contains(k))?;
        if out.iter().any(|b| b.kind == kind) || !path.starts_with('/') {
            return None;
        }
        let args = destination(kind, place)?;
        let path = PathBuf::from(path);
        out.push(Binding { kind, args, path });
    }
    Some(out)
}

/// Opened without following a final symbolic link, and without waiting on a pipe.
fn open(path: &Path, flags: i32) -> std::io::Result<File> {
    fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | flags)
        .open(path)
}

/// No group or other write bit, and owned by the effective user, or by root when `root` allows.
fn guarded(meta: &fs::Metadata, uid: u32, root: bool) -> bool {
    meta.mode() & 0o022 == 0 && (meta.uid() == uid || root && meta.uid() == 0)
}

/// The whole bindings file, read from the descriptor it was checked on (A5): the one under `home`
/// on a hand run, or the one the engine handed, which has no directory to check.
fn read_bindings(from: Result<&str, File>, uid: u32) -> Option<Vec<Binding>> {
    let (mut file, dir_ok) = match from {
        Ok(home) => {
            let path = Path::new(home).join(BINDINGS);
            let dir = fs::symlink_metadata(path.parent()?).ok()?;
            (
                open(&path, 0).ok()?,
                dir.is_dir() && guarded(&dir, uid, false),
            )
        }
        Err(handed) => (handed, true),
    };
    let meta = file.metadata().ok()?;
    if !(dir_ok && meta.is_file() && guarded(&meta, uid, false)) {
        return None;
    }
    // The engine wrote its copy before handing it over, so it is read from its start.
    file.rewind().ok()?;
    let mut text = Vec::new();
    file.take(MAX_BINDINGS + 1).read_to_end(&mut text).ok()?;
    parse(&text).filter(|_| text.len() as u64 <= MAX_BINDINGS)
}

/// Whether the kind's tool is a regular, executable file in `dir`, neither of them writable by
/// another user (A4). The tool is opened with `O_PATH`, so a symbolic link is seen, not followed.
fn installed(program: &Path, dir: &Path, uid: u32) -> bool {
    let dir_ok = fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir() && guarded(&m, uid, true));
    let tool = open(program, libc::O_PATH).and_then(|file| file.metadata());
    dir_ok && tool.is_ok_and(|m| m.is_file() && m.mode() & 0o111 != 0 && guarded(&m, uid, true))
}

/// The bindings preflight: `None` when the contract grants no kind. Otherwise the granted kind's
/// tool beside the monitor, in `exe_dir`, and its credential file, open and checked. Its refusals
/// name at most the kind. `live` has already checked that the contract grants at most one kind.
pub(crate) fn prepare(
    contract: &Contract,
    home: &str,
    exe_dir: &Path,
) -> Result<Option<EffectTool>, String> {
    prepare_from(contract, home, None, exe_dir)
}

/// The same preflight on what the engine handed: the bindings line and the credential file. The
/// credential path the line names is never opened.
pub(crate) fn prepare_handed(
    contract: &Contract,
    handed: &mut Handed,
    exe_dir: &Path,
) -> Result<Option<EffectTool>, String> {
    prepare_from(contract, "", Some(handed), exe_dir)
}

fn prepare_from(
    contract: &Contract,
    home: &str,
    mut handed: Option<&mut Handed>,
    exe_dir: &Path,
) -> Result<Option<EffectTool>, String> {
    let Some(&kind) = contract.may_touch.first() else {
        return Ok(None);
    };
    let uid = effective_uid().ok_or(UNUSABLE)?;
    let from = match handed.as_mut() {
        Some(handed) => Err(handed.bindings.take().ok_or(UNUSABLE)?),
        None => Ok(home),
    };
    let bindings = read_bindings(from, uid).ok_or(UNUSABLE)?;
    let binding = bindings
        .into_iter()
        .find(|b| b.kind == kind)
        .ok_or_else(|| format!("effect kind {kind} has no binding"))?;
    let name = if kind == NOTIFY {
        "hyalos-effect-github"
    } else {
        "hyalos-effect-discord"
    };
    let program = exe_dir.join(name);
    if !installed(&program, exe_dir, uid) {
        return Err(format!(
            "effect kind {kind}'s tool is not installed beside the monitor"
        ));
    }
    let usable = |m: fs::Metadata| m.is_file() && m.len() > 0 && m.mode() & 0o077 == 0;
    let credential = match handed {
        Some(handed) => handed.effect.take(),
        None => open(&binding.path, 0).ok(),
    };
    let credential = credential
        .filter(|file| file.metadata().is_ok_and(usable))
        .ok_or_else(|| format!("effect kind {kind}'s credential file is not usable"))?;
    Ok(Some(EffectTool {
        kind,
        program,
        args: binding.args,
        credential,
    }))
}
