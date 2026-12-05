//! hyalOS set up in v1's config directory (ADR-0150): the settings file and where hyalOS's files
//! are kept (C6, C7 of `docs/plans/hyalos-kernel-engine`).
//!
//! `<config>/hyalos-os/` holds the settings file, the bindings and the credentials.
//! `<config>/hyalos-ledger/` holds the ledger key and its links and nothing else; it is the one
//! config path the monitor is ever given (ADR-009 of the plan pack).
//!
//! The settings file holds `key = value` lines with exactly four keys: `install`, the absolute
//! directory the engine starts hyalOS binaries from, never `PATH`; `notary_address` (`host:port`);
//! and the notary's two public keys in lowercase hex, as `attest` takes them. A closed key set with
//! typed values is what "holds no secret" means, so any other line is refused. No refusal names a
//! value or an unknown key: each is a reason code and what it is about.

use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use hyalos_types::ReasonCode;

/// The settings, bindings and credentials, in v1's config directory.
pub const OS_DIR: &str = "hyalos-os";
/// The ledger key and its links, in v1's config directory.
pub const LEDGER_DIR: &str = "hyalos-ledger";

/// A refusal: its reason code, and what it is about, a key's name or a line's number, never a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused(pub ReasonCode, pub String);

pub fn refused(code: &str, about: &str) -> Refused {
    let code = ReasonCode::new(code).unwrap_or_else(ReasonCode::unavailable);
    Refused(code, about.into())
}

/// The ledger key in `ledger`, never read here: a regular file owned by `user` with mode 600
/// (`os.ledger_unsafe`), or none (`os.ledger_missing`).
pub fn ledger_key_safe(ledger: &Path, user: u32) -> Result<(), Refused> {
    match std::fs::symlink_metadata(ledger.join("ledger-key.pem")) {
        Ok(m) if m.is_file() && m.uid() == user && m.mode() & 0o777 == 0o600 => Ok(()),
        Ok(_) => Err(refused("os.ledger_unsafe", "ledger-key.pem")),
        Err(_) => Err(refused("os.ledger_missing", "ledger-key.pem")),
    }
}

/// A checked settings file. `notary` is the address, the transport public key and the signer
/// public key, in that order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsSettings {
    pub install: PathBuf,
    pub notary: [String; 3],
}

impl OsSettings {
    /// Reads `<config>/hyalos-os/settings`: `os.not_set_up` when there is none.
    pub fn load(config: &Path) -> Result<Self, Refused> {
        match std::fs::read_to_string(config.join(OS_DIR).join("settings")) {
            Ok(text) => Self::parse(&text),
            Err(e) if e.kind() == ErrorKind::NotFound => Err(refused("os.not_set_up", "settings")),
            Err(_) => Err(refused("os.settings_invalid", "settings")),
        }
    }

    /// Only blank lines and `key = value` lines with one of the four keys, each once and in its
    /// form, else `os.settings_invalid`; a notary key left out is `os.notary_unset`.
    pub fn parse(text: &str) -> Result<Self, Refused> {
        let mut values: [Option<String>; 4] = Default::default();
        for (n, line) in text.lines().enumerate() {
            let (key, value) = line.split_once('=').unwrap_or_default();
            match slot(key.trim(), value.trim()).filter(|at| values[*at].is_none()) {
                Some(at) => values[at] = Some(value.trim().into()),
                None if line.trim().is_empty() => {}
                None => return Err(refused("os.settings_invalid", &format!("line {}", n + 1))),
            }
        }
        let install = values[0].take().map(PathBuf::from);
        let install = install.ok_or_else(|| refused("os.settings_invalid", "install"))?;
        let [_, Some(address), Some(transport), Some(signer)] = values else {
            return Err(refused("os.notary_unset", "notary"));
        };
        let notary = [address, transport, signer];
        Ok(Self { install, notary })
    }

    /// The path of `name` in the install directory, once the directory and the binary pass C6's
    /// owner and mode rule for `user` (`os.install_unsafe`). It is never looked up on `PATH`.
    pub fn binary(&self, name: &str, user: u32) -> Result<PathBuf, Refused> {
        let path = self.install.join(name);
        let safe = install_safe(&self.install, true, user) && install_safe(&path, false, user);
        match (path.exists(), safe) {
            (false, _) => Err(refused("os.binary_missing", name)),
            (true, false) => Err(refused("os.install_unsafe", name)),
            (true, true) => Ok(path),
        }
    }
}

/// C6's owner and mode rule, as the monitor's `installed` applies it: `path` is a directory (`dir`)
/// or a regular file, not a symbolic link, owned by `user` or root, and writable by neither its
/// group nor others.
pub fn install_safe(path: &Path, dir: bool, user: u32) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| {
        let kind = if dir { m.is_dir() } else { m.is_file() };
        kind && (m.uid() == user || m.uid() == 0) && m.mode() & 0o022 == 0
    })
}

/// The place of `key` among the four, if `value` is in its form.
fn slot(key: &str, value: &str) -> Option<usize> {
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    let (host, port) = value.rsplit_once(':').unwrap_or_default();
    let named = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    let port = port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|p| p > 0);
    let (len, hex) = (value.len(), value.bytes().all(hex));
    let (at, ok) = match key {
        "install" => (0, Path::new(value).is_absolute()),
        "notary_address" => (1, !host.is_empty() && host.bytes().all(named) && port),
        "notary_transport_public" => (2, hex && len.is_multiple_of(2) && (2..=1024).contains(&len)),
        "notary_signer_public" => (3, hex && len == 66),
        _ => return None,
    };
    ok.then_some(at)
}
