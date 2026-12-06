//! The operator's public chain of commitments. Every run adds two links: an intent before the run
//! (so a run cannot be repeated until the model says something convenient without it showing) and
//! a result after it. Each link names the one before it, and each link's hash is signed and entered
//! in a public transparency log (Sigstore's Rekor). The rule an auditor applies: every entry the log
//! holds under the operator's key must be a link of one unbroken chain. A second record for a task,
//! a hidden fork or an unlogged record all break that rule in a way anyone can see.
//!
//! Only salted hashes leave the machine. The log is public and permanent.

use crate::{Reason, sha};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
#[allow(unused_imports)]
pub(crate) use hyalos_audit::chain::{
    Audited, Auditor, Claim, LogSource, REKOR, REKOR_KEY, inclusion_root, node, public_der,
    public_pem,
};
use serde_json::{Value, json};
#[cfg(all(test, feature = "test-trust"))]
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{ErrorKind, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const CALENDAR: &str = "https://alice.btc.calendar.opentimestamps.org/digest";
const OTS_HEADER: &[u8] =
    b"\x00OpenTimestamps\x00\x00Proof\x00\xbf\x89\xe2\xe8\x84\xe8\x92\x94\x01\x08";

pub(crate) struct Ledger {
    dir: PathBuf,
    key: PathBuf,
    agent: ureq::Agent,
}

fn openssl(args: &[&str]) -> Option<Vec<u8>> {
    let output = Command::new("openssl").args(args).output().ok()?;
    output.status.success().then_some(output.stdout)
}

impl Ledger {
    /// Opens the chain in `dir`, making the operator's signing key on first use (mode 600).
    pub(crate) fn open(dir: &str, home: &str) -> Option<Self> {
        let key = PathBuf::from(format!("{home}/.config/hyalos-spike/ledger-key.pem"));
        fs::create_dir_all(dir).ok()?;
        if !key.exists() {
            let path = key.to_str()?;
            openssl(&[
                "genpkey",
                "-algorithm",
                "EC",
                "-pkeyopt",
                "ec_paramgen_curve:P-256",
                "-out",
                path,
            ])?;
            Command::new("chmod").args(["600", path]).status().ok()?;
        }
        Some(Self::at(PathBuf::from(dir), key))
    }

    /// The engine's ledger directory (C9 of `docs/plans/hyalos-kernel-engine`): the key
    /// `<dir>/ledger-key.pem` and the links in `<dir>/ledger`, both made by `ledger-init`. No key is
    /// made here and `HOME` is not read, so a directory without them does not open.
    pub(crate) fn open_engine(dir: &Path) -> Option<Self> {
        let (links, key) = (dir.join("ledger"), dir.join("ledger-key.pem"));
        (links.is_dir() && key.is_file()).then(|| Self::at(links, key))
    }

    fn at(dir: PathBuf, key: PathBuf) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(30))
            .build();
        Self { dir, key, agent }
    }

    fn public_key(&self) -> Option<String> {
        Some(B64.encode(openssl(&["pkey", "-in", self.key.to_str()?, "-pubout"])?))
    }

    /// The SHA-256 of the operator public key's DER bytes, which a version 2 intent names.
    pub(crate) fn fingerprint(&self) -> Option<String> {
        let public = openssl(&["pkey", "-in", self.key.to_str()?, "-pubout"])?;
        Some(sha(&public_der(std::str::from_utf8(&public).ok()?)?))
    }

    /// The chain's links in order, as the exact bytes that were hashed and logged.
    pub(crate) fn links(&self) -> Vec<Vec<u8>> {
        read_links(&self.dir)
    }

    /// Adds a link: names the previous one, signs it, enters it in the public log, then keeps it.
    /// A link that could not be logged is not kept. Returns its number and its exact bytes, whose
    /// hash is the link's.
    pub(crate) fn append(&self, mut link: Value) -> Result<(usize, Vec<u8>), Reason> {
        let fail = Reason::LedgerFailed;
        let links = self.links();
        link["seq"] = json!(links.len());
        link["prev"] = json!(links.last().map(|l| sha(l)).unwrap_or_default());
        let bytes = serde_json::to_vec(&link).map_err(|_| fail)?;
        let pending = self.dir.join("pending.json");
        fs::write(&pending, &bytes).map_err(|_| fail)?;
        let (key, file) = (
            self.key.to_str().ok_or(fail)?,
            pending.to_str().ok_or(fail)?,
        );
        let signature = openssl(&["dgst", "-sha256", "-sign", key, file]).ok_or(fail)?;
        let entry = json!({"apiVersion": "0.0.1", "kind": "hashedrekord", "spec": {
            "data": {"hash": {"algorithm": "sha256", "value": sha(&bytes)}},
            "signature": {"content": B64.encode(signature), "publicKey": {"content": self.public_key().ok_or(fail)?}},
        }});
        let logged = self
            .agent
            .post(&format!("{REKOR}/log/entries"))
            .set("content-type", "application/json")
            .send_string(&entry.to_string())
            .map_err(|_| fail)?
            .into_string()
            .map_err(|_| fail)?;
        let seq = links.len();
        fs::write(self.dir.join(format!("{seq:05}.rekor.json")), logged).map_err(|_| fail)?;
        fs::rename(&pending, self.dir.join(format!("{seq:05}.json"))).map_err(|_| fail)?;
        Ok((seq, bytes))
    }

    /// The time the log's stored reply gives for a link. The monitor uses it only to know how long
    /// to wait. The audit verifies every signed time itself.
    pub(crate) fn signed_time(&self, seq: usize) -> Option<u64> {
        let reply: Value =
            serde_json::from_slice(&fs::read(self.dir.join(format!("{seq:05}.rekor.json"))).ok()?)
                .ok()?;
        reply
            .as_object()
            .filter(|o| o.len() == 1)?
            .values()
            .next()?["integratedTime"]
            .as_u64()
    }

    /// Asks a Bitcoin timestamp calendar to anchor a link's hash. The proof is pending until the
    /// calendar's next Bitcoin transaction confirms, so it is kept, not verified, here.
    pub(crate) fn timestamp(&self, seq: usize) -> Option<()> {
        let digest = crate::unhex(&sha(self.links().get(seq)?))?;
        let mut reply = Vec::new();
        let response = self
            .agent
            .post(CALENDAR)
            .set("accept", "application/vnd.opentimestamps.v1")
            .send_bytes(&digest)
            .ok()?;
        std::io::Read::read_to_end(
            &mut std::io::Read::take(response.into_reader(), 1 << 16),
            &mut reply,
        )
        .ok()?;
        fs::write(
            self.dir.join(format!("{seq:05}.ots")),
            [OTS_HEADER, &digest, &reply].concat(),
        )
        .ok()
    }
}

/// `ledger-init <dir>` and `ledger-public <dir>`, the engine's ledger setup (C19 of
/// `docs/plans/hyalos-kernel-engine`, ADR-0150): the key is `<dir>/ledger-key.pem` and the links go
/// in `<dir>/ledger/`. The exit code: 0 when done; 1 when `init` finds `<dir>` not empty, or `public`
/// finds no key; 2 for any other failure. The hand run's [`Ledger::open`] is not changed.
pub(crate) fn command(init: bool, dir: &Path) -> u8 {
    let refuse = |code: u8, why: &str| {
        eprintln!("refused: {why}");
        code
    };
    let key = dir.join("ledger-key.pem");
    if !init {
        if !key.exists() {
            return refuse(1, "no ledger key in this directory");
        }
        let public = key
            .to_str()
            .and_then(|path| openssl(&["pkey", "-in", path, "-pubout"]));
        return match public {
            Some(pem) if std::io::stdout().write_all(&pem).is_ok() => 0,
            _ => refuse(2, "cannot read the ledger key"),
        };
    }
    // The directory holds the ledger key and links and nothing else (ADR-009 of the plan).
    match fs::read_dir(dir).map(|mut entries| entries.next().is_some()) {
        Ok(true) => return refuse(1, "the ledger directory is not empty"),
        Err(error) if error.kind() != ErrorKind::NotFound => {
            return refuse(2, "cannot read the ledger directory");
        }
        _ => {}
    }
    // The key is written straight into a file made with mode 600, never into a wider one first.
    let made = (|| {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .ok()?;
        let pem = openssl(&[
            "genpkey",
            "-algorithm",
            "EC",
            "-pkeyopt",
            "ec_paramgen_curve:P-256",
        ])?;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&key)
            .and_then(|mut file| file.write_all(&pem))
            .ok()?;
        fs::create_dir(dir.join("ledger")).ok()
    })();
    made.map_or_else(|| refuse(2, "cannot make the ledger key"), |()| 0)
}

fn read_links(dir: &Path) -> Vec<Vec<u8>> {
    (0..)
        .map_while(|seq| fs::read(dir.join(format!("{seq:05}.json"))).ok())
        .collect()
}

#[cfg(all(test, feature = "test-trust"))]
#[path = "audit_tests.rs"]
pub(crate) mod audit_tests;

#[cfg(all(test, feature = "test-trust"))]
#[path = "forgery_tests.rs"]
mod forgery_tests;

#[cfg(all(test, feature = "test-trust"))]
#[path = "fixture_tests.rs"]
mod fixture_tests;
