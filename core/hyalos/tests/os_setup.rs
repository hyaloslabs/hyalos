//! Slice 4 of `docs/plans/hyalos-kernel-engine` (S-09.1, S-09.2, ADR-0150): hyalOS is set up in v1's
//! config directory. The settings file has exactly four keys and holds no secret, and no refusal
//! echoes a value. `hyalos os ledger init` makes the ledger key once, in `<config>/hyalos-ledger`,
//! and `hyalos os ledger public` prints its public half. Both start the install directory's
//! `task-kernel`, never one on `PATH`, with only `PATH=/usr/bin:/bin`, and write no event.
//!
//! The binary runs against the stub install directory (`os_fixture`). Each runs in full or fails.

mod os_fixture;

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

use hyalos::os_cmd;
use hyalos::os_settings::{self, OsSettings, install_safe};
use os_fixture::{
    Machine, NOTARY_ADDRESS, NOTARY_SIGNER_PUBLIC, NOTARY_TRANSPORT_PUBLIC, Res, STUB_PUBLIC, text,
};

/// A value shaped like a provider credential. It must never be echoed.
const SECRET: &str = "sk-ant-oat01-PLANTED-7f3a-credential-value";

fn code(result: Result<OsSettings, os_settings::Refused>) -> String {
    match result {
        Ok(_) => "accepted".into(),
        Err(refused) => refused.0.as_str().to_string(),
    }
}

fn mode(path: &Path, mode: u32) -> Res {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

#[test]
fn engine_s_09_1_settings_side_the_four_keys_load_and_any_other_line_is_refused() -> Res {
    let m = Machine::new("s091")?;
    let loaded = OsSettings::load(&m.config()).map_err(|r| format!("{r:?}"))?;
    assert_eq!(loaded.install, m.install());
    assert_eq!(
        loaded.notary,
        [
            NOTARY_ADDRESS,
            NOTARY_TRANSPORT_PUBLIC,
            NOTARY_SIGNER_PUBLIC
        ]
    );
    // Blank lines and spaces around `=` are fine.
    let spaced = format!("\n  {}  \n\n", m.settings().replace(" = ", "="));
    assert_eq!(code(OsSettings::parse(&spaced)), "accepted");

    let good = m.settings();
    let with = |line: &str| format!("{good}{line}\n");
    let replaced = |key: &str, value: &str| {
        good.lines()
            .map(|l| {
                if l.starts_with(&format!("{key} ")) {
                    format!("{key} = {value}")
                } else {
                    l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let without = |key: &str| {
        good.lines()
            .filter(|l| !l.starts_with(&format!("{key} ")))
            .collect::<Vec<_>>()
            .join("\n")
    };
    for (settings, want) in [
        (with("bindings = /x"), "os.settings_invalid"),
        (with("install = /other"), "os.settings_invalid"),
        (with("# a comment"), "os.settings_invalid"),
        (with("no equals sign"), "os.settings_invalid"),
        (replaced("install", "relative/dir"), "os.settings_invalid"),
        (
            replaced("notary_address", "127.0.0.1"),
            "os.settings_invalid",
        ),
        (
            replaced("notary_address", "127.0.0.1:0"),
            "os.settings_invalid",
        ),
        (
            replaced("notary_address", "127.0.0.1:+80"),
            "os.settings_invalid",
        ),
        (
            replaced("notary_address", "127.0.0.1:65536"),
            "os.settings_invalid",
        ),
        (
            replaced("notary_address", "bad host:80"),
            "os.settings_invalid",
        ),
        (
            replaced("notary_transport_public", "abc"),
            "os.settings_invalid",
        ),
        (
            replaced("notary_transport_public", "ABCD"),
            "os.settings_invalid",
        ),
        (
            replaced("notary_signer_public", &NOTARY_SIGNER_PUBLIC[..64]),
            "os.settings_invalid",
        ),
        (
            replaced("notary_signer_public", &NOTARY_SIGNER_PUBLIC.to_uppercase()),
            "os.settings_invalid",
        ),
        (without("install"), "os.settings_invalid"),
        (without("notary_address"), "os.notary_unset"),
        (without("notary_transport_public"), "os.notary_unset"),
        (without("notary_signer_public"), "os.notary_unset"),
        (String::new(), "os.settings_invalid"),
    ] {
        assert_eq!(code(OsSettings::parse(&settings)), want, "{settings}");
    }

    // No settings file: hyalOS is not set up.
    std::fs::remove_file(m.config().join("hyalos-os/settings"))?;
    assert_eq!(code(OsSettings::load(&m.config())), "os.not_set_up");
    let out = m.run(&["os", "ledger", "init"])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out).1.contains("os.not_set_up"), "{}", text(&out).1);
    assert_eq!(m.stub_log(), "");
    Ok(())
}

#[test]
fn engine_s_09_1_e2_settings_side_a_credential_like_line_is_refused_and_never_echoed() -> Res {
    let m = Machine::new("s091e2")?;
    let good = m.settings();
    for settings in [
        format!("{good}anthropic.key = {SECRET}\n"),
        format!("{good}{SECRET}\n"),
        format!("{good}# {SECRET}\n"),
        good.replace(NOTARY_SIGNER_PUBLIC, SECRET),
        good.replace(NOTARY_ADDRESS, SECRET),
        format!("{SECRET} = /opt/hyalos\n{good}"),
    ] {
        let refused = OsSettings::parse(&settings).err().ok_or("accepted")?;
        assert_eq!(refused.0.as_str(), "os.settings_invalid");
        let shown = format!("{refused:?} {}", refused.1);
        assert!(!shown.contains("PLANTED"), "{shown}");
        assert!(refused.1.starts_with("line "), "{shown}");

        // The command refuses it the same way, echoes nothing, and starts nothing.
        m.write_settings(&settings)?;
        for verb in ["init", "public"] {
            let out = m.run(&["os", "ledger", verb])?;
            let (stdout, stderr) = text(&out);
            assert_eq!(out.status.code(), Some(1));
            assert!(stderr.contains("os.settings_invalid"), "{stderr}");
            assert!(!stdout.contains("PLANTED") && !stderr.contains("PLANTED"));
        }
    }
    assert_eq!(m.stub_log(), "");
    Ok(())
}

#[test]
fn engine_s_09_2_engine_side_the_ledger_key_is_in_a_directory_of_its_own_in_the_config_directory()
-> Res {
    let m = Machine::new("s092")?;
    let out = m.run(&["os", "ledger", "init"])?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out).1);
    // The stub was given exactly `<config>/hyalos-ledger`, and it holds the key and links alone.
    assert_eq!(m.stub_log(), m.started("ledger-init"));
    let mut names = Vec::new();
    for entry in std::fs::read_dir(m.ledger())? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    assert_eq!(names, ["ledger", "ledger-key.pem"]);
    assert_eq!(
        std::fs::metadata(m.ledger().join("ledger-key.pem"))?.mode() & 0o777,
        0o600
    );
    Ok(())
}

/// Also the slice's Dry run (S-09.2): `init` twice and `public` once.
#[test]
fn engine_s_09_2_e1_engine_side_init_makes_one_key_and_a_second_init_is_refused_os_ledger_exists()
-> Res {
    let m = Machine::new("s092e1")?;
    let first = m.run(&["os", "ledger", "init"])?;
    assert_eq!(first.status.code(), Some(0), "{}", text(&first).1);
    let key = m.ledger().join("ledger-key.pem");
    let made = std::fs::read(&key)?;
    let second = m.run(&["os", "ledger", "init"])?;
    assert_eq!(second.status.code(), Some(1));
    assert!(
        text(&second).1.contains("os.ledger_exists"),
        "{}",
        text(&second).1
    );
    // The second is refused before task-kernel starts, and the key is the first one.
    assert_eq!(m.stub_log(), m.started("ledger-init"));
    assert_eq!(std::fs::read(&key)?, made);
    let public = m.run(&["os", "ledger", "public"])?;
    assert_eq!(public.status.code(), Some(0), "{}", text(&public).1);
    assert_eq!(text(&public).0.matches("-----BEGIN").count(), 1);
    println!("{}{}{}", text(&first).0, text(&second).1, text(&public).0);
    Ok(())
}

#[test]
fn engine_s_09_2_e2_engine_side_public_prints_the_public_half_and_refuses_without_a_key() -> Res {
    let m = Machine::new("s092e2")?;
    // No key yet: refused before task-kernel starts.
    let out = m.run(&["os", "ledger", "public"])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out).1.contains("os.ledger_missing"),
        "{}",
        text(&out).1
    );
    assert_eq!(m.stub_log(), "");

    assert_eq!(m.run(&["os", "ledger", "init"])?.status.code(), Some(0));
    let out = m.run(&["os", "ledger", "public"])?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out).1);
    assert_eq!(text(&out).0, STUB_PUBLIC);
    assert!(m.stub_log().ends_with(&m.started("ledger-public")));

    // A key others can read is refused, and so is one that is not a regular file.
    let key = m.ledger().join("ledger-key.pem");
    mode(&key, 0o644)?;
    let out = m.run(&["os", "ledger", "public"])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out).1.contains("os.ledger_unsafe"),
        "{}",
        text(&out).1
    );
    std::fs::remove_file(&key)?;
    std::fs::create_dir(&key)?;
    let out = m.run(&["os", "ledger", "public"])?;
    assert!(
        text(&out).1.contains("os.ledger_unsafe"),
        "{}",
        text(&out).1
    );
    Ok(())
}

#[test]
fn engine_4_1_engine_side_a_ledger_directory_that_is_not_empty_is_refused_and_nothing_starts() -> Res
{
    let m = Machine::new("41")?;
    std::fs::create_dir_all(m.ledger())?;
    std::fs::write(m.ledger().join("other.key"), "another key")?;
    let out = m.run(&["os", "ledger", "init"])?;
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out).1.contains("os.ledger_exists"),
        "{}",
        text(&out).1
    );
    assert_eq!(m.stub_log(), "");
    assert!(!m.ledger().join("ledger-key.pem").exists());
    assert_eq!(
        std::fs::read_to_string(m.ledger().join("other.key"))?,
        "another key"
    );

    // An empty directory is not refused.
    std::fs::remove_file(m.ledger().join("other.key"))?;
    let out = m.run(&["os", "ledger", "init"])?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out).1);
    Ok(())
}

#[test]
fn engine_4_2_engine_side_ledger_init_and_public_write_no_event() -> Res {
    let m = Machine::new("42")?;
    // Bytes no log would hold: the commands must not open, extend or replace them.
    let log = m.data().join("events.db");
    std::fs::write(&log, "not a log")?;
    for verb in ["init", "public", "init"] {
        m.run(&["os", "ledger", verb])?;
    }
    assert_eq!(std::fs::read_to_string(&log)?, "not a log");
    assert_eq!(std::fs::read_dir(m.data())?.count(), 1);
    Ok(())
}

#[test]
fn engine_4_3_engine_side_task_kernel_starts_from_install_with_only_path() -> Res {
    let m = Machine::new("43")?;
    // A `task-kernel` first on the engine's `PATH`, which must never run.
    let decoy = m.root.join("decoy");
    std::fs::create_dir_all(&decoy)?;
    m.stub(
        &decoy.join("task-kernel"),
        "#!/bin/sh\necho decoy >> 'ROOT/decoy.log'\nexit 0\n",
    )?;
    let out = m
        .hyalos(&["os", "ledger", "init"])
        .env("PATH", format!("{}:/usr/bin:/bin", decoy.display()))
        .env("HYALOS_TRUST_NOTARY", "1")
        .env("HYALOS_TEST_SWITCH", "1")
        .env("ANTHROPIC_API_KEY", SECRET)
        .output()?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out).1);
    assert_eq!(m.stub_log(), m.started("ledger-init"));
    assert!(!m.root.join("decoy.log").exists());
    Ok(())
}

#[test]
fn engine_4_3_engine_side_a_helper_that_hangs_fails_or_prints_no_key_is_refused() -> Res {
    let m = Machine::new("43h")?;
    let env = m.env();
    let short = Duration::from_millis(500);
    // A hang is killed at the helper limit, a parameter here so the test is short.
    m.scenario("hang")?;
    let started = std::time::Instant::now();
    let refused = os_cmd::ledger("init", &env, short)
        .err()
        .ok_or("accepted")?;
    assert!(refused.1.starts_with("os.helper_timeout"), "{}", refused.1);
    assert!(started.elapsed() < Duration::from_secs(20));
    for (scenario, verb) in [("fail", "init"), ("signal", "init"), ("junk", "public")] {
        m.scenario(scenario)?;
        if verb == "public" {
            std::fs::create_dir_all(m.ledger())?;
            std::fs::write(m.ledger().join("ledger-key.pem"), "k")?;
            mode(&m.ledger().join("ledger-key.pem"), 0o600)?;
        }
        let refused = os_cmd::ledger(verb, &env, short).err().ok_or("accepted")?;
        assert_eq!(refused.0, 1);
        assert!(
            refused.1.starts_with("os.helper_failed"),
            "{scenario}: {}",
            refused.1
        );
    }
    // Bad usage is exit 2.
    assert_eq!(
        os_cmd::ledger("rotate", &env, short).err().map(|e| e.0),
        Some(2)
    );
    Ok(())
}

#[test]
fn engine_4_4_engine_side_a_group_or_other_writable_install_or_binary_is_refused_and_nothing_starts()
-> Res {
    let m = Machine::new("44")?;
    for (path, unsafe_mode, safe_mode) in [
        (m.install(), 0o775, 0o755),
        (m.install(), 0o757, 0o755),
        (m.task_kernel(), 0o775, 0o755),
        (m.task_kernel(), 0o757, 0o755),
    ] {
        mode(&path, unsafe_mode)?;
        for verb in ["init", "public"] {
            let out = m.run(&["os", "ledger", verb])?;
            assert_eq!(out.status.code(), Some(1));
            assert!(
                text(&out).1.contains("os.install_unsafe"),
                "{}",
                text(&out).1
            );
        }
        mode(&path, safe_mode)?;
    }
    // A missing binary is refused too.
    std::fs::rename(m.task_kernel(), m.root.join("moved"))?;
    let out = m.run(&["os", "ledger", "init"])?;
    assert!(
        text(&out).1.contains("os.binary_missing"),
        "{}",
        text(&out).1
    );
    assert_eq!(m.stub_log(), "");
    // The install directory as it should be is accepted.
    std::fs::rename(m.root.join("moved"), m.task_kernel())?;
    let out = m.run(&["os", "ledger", "init"])?;
    assert_eq!(out.status.code(), Some(0), "{}", text(&out).1);
    Ok(())
}

#[test]
fn engine_4_4_engine_side_the_owner_must_be_the_engines_user_or_root() -> Res {
    let m = Machine::new("44o")?;
    let me = rustix::process::geteuid().as_raw();
    let dir = m.install();
    assert!(install_safe(&dir, true, me));
    assert!(install_safe(&m.task_kernel(), false, me));
    // A test that is not root cannot make a file another user owns, so the check is asked as if
    // the engine ran as another user. Run as root, the directory is given to another user instead.
    if me == 0 {
        std::os::unix::fs::chown(&dir, Some(54321), None)?;
    }
    let engine = if me == 0 { 0 } else { me + 1 };
    let owner = std::fs::metadata(&dir)?.uid();
    assert!(owner != engine && owner != 0);
    assert!(!install_safe(&dir, true, engine));
    // Owned by root and not writable by others: accepted, whoever the engine runs as.
    for (path, dir) in [("/usr/bin", true), ("/usr/bin/env", false)] {
        let meta = std::fs::metadata(path)?;
        assert_eq!(meta.uid(), 0, "{path} is not root's here");
        assert_eq!(meta.mode() & 0o022, 0, "{path} is writable by others here");
        assert!(install_safe(Path::new(path), dir, me + 1));
    }
    // The wrong kind: a file as the install directory, a directory as a binary.
    assert!(!install_safe(&m.task_kernel(), true, me));
    assert!(!install_safe(&dir, false, me));
    Ok(())
}
