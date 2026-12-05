//! Slice 4 of `docs/plans/hyalos-kernel-engine` (C19, ADR-0150): `task-kernel ledger-init <dir>`
//! makes the ledger key once, mode 600, and the links directory, and refuses a directory that is
//! not empty; `task-kernel ledger-public <dir>` prints the key's public half. The binary runs as the
//! engine starts it: a cleared environment holding only `PATH=/usr/bin:/bin`, for `openssl`.
//!
//! These tests need `openssl` there, as every ledger does. They fail without it.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

fn scratch(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("ledger-setup-{label}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn kernel(verb: &str, dir: &Path) -> Output {
    let openssl = Command::new("/usr/bin/openssl")
        .arg("version")
        .env_clear()
        .output();
    assert!(
        openssl.is_ok_and(|out| out.status.success()),
        "these tests need /usr/bin/openssl"
    );
    Command::new(env!("CARGO_BIN_EXE_task-kernel"))
        .arg(verb)
        .arg(dir)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn engine_s_09_2_e1_monitor_side_ledger_init_makes_one_key_and_refuses_a_second_run() {
    let ledger = scratch("init").join("hyalos-ledger");
    let first = kernel("ledger-init", &ledger);
    assert_eq!(
        first.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let key = ledger.join("ledger-key.pem");
    let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&key), 0o600);
    assert!(
        fs::read_to_string(&key)
            .unwrap()
            .starts_with("-----BEGIN PRIVATE KEY-----")
    );
    assert!(ledger.join("ledger").is_dir());
    let mut names: Vec<_> = fs::read_dir(&ledger)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["ledger", "ledger-key.pem"]);
    let before = fs::read(&key).unwrap();

    // The directory is no longer empty: exit 1, the one refusal the engine reads, and the key stays.
    let second = kernel("ledger-init", &ledger);
    assert_eq!(second.status.code(), Some(1));
    assert!(second.stdout.is_empty());
    assert_eq!(fs::read(&key).unwrap(), before);
}

#[test]
fn engine_s_09_2_e1_monitor_side_ledger_init_refuses_a_directory_holding_another_file() {
    let ledger = scratch("other").join("hyalos-ledger");
    fs::create_dir_all(&ledger).unwrap();
    fs::write(ledger.join("other.key"), b"not a ledger key").unwrap();
    let out = kernel("ledger-init", &ledger);
    assert_eq!(out.status.code(), Some(1));
    assert!(!ledger.join("ledger-key.pem").exists());
}

#[test]
fn engine_s_09_2_e2_monitor_side_ledger_public_prints_the_public_half() {
    let ledger = scratch("public").join("hyalos-ledger");
    assert_eq!(kernel("ledger-init", &ledger).status.code(), Some(0));
    let out = kernel("ledger-public", &ledger);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let printed = String::from_utf8(out.stdout).unwrap();
    assert!(
        printed.starts_with("-----BEGIN PUBLIC KEY-----\n"),
        "{printed}"
    );
    assert!(printed.ends_with("-----END PUBLIC KEY-----\n"), "{printed}");
    assert_eq!(printed.matches("-----BEGIN").count(), 1);
    assert!(!printed.contains("PRIVATE"));
    // The same public half as openssl reads from the key itself.
    let expected = Command::new("/usr/bin/openssl")
        .args(["pkey", "-pubout", "-in"])
        .arg(ledger.join("ledger-key.pem"))
        .env_clear()
        .output()
        .unwrap();
    assert_eq!(printed.as_bytes(), expected.stdout);
}

#[test]
fn engine_s_09_2_e2_monitor_side_ledger_public_with_no_key_exits_1() {
    let ledger = scratch("nokey").join("hyalos-ledger");
    fs::create_dir_all(&ledger).unwrap();
    let out = kernel("ledger-public", &ledger);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}
