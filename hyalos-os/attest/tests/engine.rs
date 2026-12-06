//! Slice 5 of `docs/plans/hyalos-kernel-engine`: `ask` as an engine-started monitor starts it, the
//! model credential on descriptor 3 and the transport key on 4 (C9), and `pinned` (C19). Every key
//! and credential is made up, in a directory of the test's own, and no test contacts the real
//! provider.

mod common;

use common::*;
use std::{
    fs,
    io::ErrorKind,
    net::TcpListener,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread::{self, JoinHandle},
    time::Duration,
};

/// A FIFO at a path that must never be opened, and a thread blocked opening it for writing: the
/// kernel wakes that thread when anything opens the FIFO for reading, however briefly.
struct Probe {
    path: PathBuf,
    waiting: JoinHandle<()>,
}

impl Probe {
    fn new(path: &Path) -> Self {
        let made = Command::new("mkfifo").arg(path).status();
        assert!(
            made.is_ok_and(|status| status.success()),
            "mkfifo is needed"
        );
        let (send, receive) = mpsc::channel();
        let at = path.to_path_buf();
        let waiting = thread::spawn(move || {
            send.send(fs::read_link("/proc/thread-self").unwrap())
                .unwrap();
            let _ = fs::OpenOptions::new().write(true).open(at);
        });
        let stat = Path::new("/proc")
            .join(receive.recv().unwrap())
            .join("stat");
        let blocked = (0..250).any(|_| {
            thread::sleep(Duration::from_millis(20));
            fs::read_to_string(&stat).is_ok_and(|text| {
                text.rsplit(')')
                    .next()
                    .is_some_and(|rest| rest.trim_start().starts_with('S'))
            })
        });
        assert!(blocked, "the probe's thread never waited in open");
        Self {
            path: path.to_path_buf(),
            waiting,
        }
    }

    /// Fails if anything opened the FIFO while the thread waited, after waking the thread itself.
    fn assert_unopened(self) {
        thread::sleep(Duration::from_millis(100));
        let opened = self.waiting.is_finished();
        let reader = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&self.path);
        self.waiting.join().unwrap();
        drop(reader);
        assert!(!opened, "{} was opened", self.path.display());
    }
}

/// Writes `bytes` to `path`, a file only its owner can reach.
fn private(path: &Path, bytes: &[u8]) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
}

/// A made-up bearer credential of a pinned length, as a key file holds it.
fn model_key(scratch: &Scratch) -> PathBuf {
    let path = scratch.0.join("model.key");
    private(&path, format!("{}\n", "y".repeat(108)).as_bytes());
    path
}

/// `attest` as the monitor starts it in engine mode: the shell opens `model` on descriptor 3 and
/// `transport` on 4, where the monitor places them, and `exec`s it with `HYALOS_MODEL_FD=3`,
/// `HYALOS_TRANSPORT_FD=4`, `HOME` set to `home` and no key path.
fn engine_tool(home: &Path, model: &Path, transport: &Path) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(format!(
            "exec \"$0\" \"$@\" 3<'{}' 4<'{}'",
            model.display(),
            transport.display()
        ))
        .arg(env!("CARGO_BIN_EXE_attest"))
        .env("HOME", home)
        .env("HYALOS_TRUST_SERVER_NAME", NAME)
        .env_remove("HYALOS_OPERATOR_TRANSPORT_KEY")
        .env("HYALOS_MODEL_FD", "3")
        .env("HYALOS_TRANSPORT_FD", "4");
    command
}

/// One attested call made as the monitor makes it in engine mode, under a fresh `HOME` whose
/// `.config/hyalos-spike/` holds FIFOs at `anthropic.key` and `operator-transport.key`, and, when
/// `key_path`, with `HYALOS_OPERATOR_TRANSPORT_KEY` naming the second. The call is answered with an
/// attested presentation, and neither FIFO was opened.
fn engine_call(label: &str, key_path: bool) {
    let _one = one_at_a_time();
    let scratch = Scratch::new(label);
    let who = operator(&scratch.0.join("operator"));
    let standin = standin(&scratch.0, &[]);
    let notary = notary(&scratch.0.join("notary"), &who.public, &standin.root);
    let spike = scratch.0.join("home/.config/hyalos-spike");
    fs::create_dir_all(&spike).unwrap();
    let probes =
        ["anthropic.key", "operator-transport.key"].map(|name| Probe::new(&spike.join(name)));
    let mut command = engine_tool(&scratch.0.join("home"), &model_key(&scratch), &who.key);
    command
        .env("HYALOS_TRUST_ROOT", &standin.root)
        .env("HYALOS_TRUST_PROVIDER_ADDRESS", &standin.address)
        .env("HYALOS_NOTARY_ADDRESS", &notary.address)
        .env("HYALOS_NOTARY_TRANSPORT_PUBLIC", &notary.transport)
        .env("HYALOS_NOTARY_SIGNER_PUBLIC", &notary.signing)
        .env("HYALOS_NOTARY_AUTHORISATION", &notary.authorisation);
    if key_path {
        command.env(
            "HYALOS_OPERATOR_TRANSPORT_KEY",
            spike.join("operator-transport.key"),
        );
    }
    let presentation = scratch.0.join("presentation");
    let output = run_ask(command, &presentation, INTENT, 0);
    for probe in probes {
        probe.assert_unopened();
    }
    assert_eq!(said(&output)["sequence"], 0);
    let checked = verify(&who, &standin.root, &presentation, &notary.signing).unwrap();
    assert_eq!(checked["position"], 0);
}

/// S-04.1.e1 (`attest`'s side): the model credential comes from its descriptor, a 108-byte bearer
/// credential, and the call is answered; `$HOME/.config/hyalos-spike/anthropic.key` is never
/// opened.
#[test]
fn engine_s_04_1_e1_attest_side_the_model_credential_comes_from_its_descriptor() {
    engine_call("engine-s-04-1-e1", false);
}

/// S-04.6.e1 (`attest`'s side): the transport key comes from its descriptor, and no file under
/// `~/.config/hyalos-spike/` is opened, the transport key's old path included, even when
/// `HYALOS_OPERATOR_TRANSPORT_KEY` names it.
#[test]
fn engine_s_04_6_e1_attest_side_the_transport_key_comes_from_its_descriptor() {
    engine_call("engine-s-04-6-e1", true);
}

/// S-04.2.e1 (`attest`'s side): in engine mode `HYALOS_OPERATOR_TRANSPORT_KEY` is not used. With a
/// good key at that path and the model credential on descriptor 4 the call is refused at the
/// transport key; with the good key on 4 and nothing at that path it gets as far as the notary,
/// which is not listening.
#[test]
fn engine_s_04_2_e1_attest_side_the_transport_key_path_is_not_used_in_engine_mode() {
    let scratch = Scratch::new("engine-s-04-2-e1");
    let who = operator(&scratch.0.join("operator"));
    let model = model_key(&scratch);
    // The question is a file, so a refusal before it is read breaks no pipe.
    let question = scratch.0.join("question");
    fs::write(&question, b"The build fails on a clean checkout").unwrap();
    let call = |transport: &Path, key_path: &Path| {
        let mut command = engine_tool(&scratch.0.join("home"), &model, transport);
        command
            .env("HYALOS_TRUST_PROVIDER_ADDRESS", "127.0.0.1:9")
            .env("HYALOS_NOTARY_ADDRESS", "127.0.0.1:9")
            .env("HYALOS_NOTARY_TRANSPORT_PUBLIC", &who.public)
            .env("HYALOS_NOTARY_SIGNER_PUBLIC", "00")
            .env("HYALOS_NOTARY_AUTHORISATION", "ab".repeat(32))
            .env("HYALOS_OPERATOR_TRANSPORT_KEY", key_path)
            .arg("ask")
            .arg(scratch.0.join("presentation"))
            .args([intent_hex(INTENT).as_str(), "0"])
            .stdin(fs::File::open(&question).unwrap())
            .output()
            .unwrap()
    };
    let refused = call(&model, &who.key);
    assert!(!refused.status.success() && refused.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&refused.stderr).trim(),
        "refused: cannot use the operator's transport key"
    );
    let reached = call(&who.key, &scratch.0.join("nothing-here"));
    assert_eq!(word(&reached), "unreachable");
}

/// `attest pinned` with `bytes` on its standard input, a regular file, and `args` after it, its
/// environment cleared but for a notary address at a listener the test owns: its exit code, once
/// it is shown to have printed nothing and reached no network.
fn pinned(scratch: &Scratch, bytes: &[u8], args: &[&str]) -> Option<i32> {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let input = scratch.0.join("pinned-input");
    fs::write(&input, bytes).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_attest"))
        .arg("pinned")
        .args(args)
        .env_clear()
        .env(
            "HYALOS_NOTARY_ADDRESS",
            listener.local_addr().unwrap().to_string(),
        )
        .stdin(fs::File::open(&input).unwrap())
        .output()
        .unwrap();
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    assert!(
        matches!(listener.accept(), Err(error) if error.kind() == ErrorKind::WouldBlock),
        "pinned reached the network"
    );
    output.status.code()
}

/// S-04.3.e1 (`attest`'s side): an `sk-ant-api` key of a pinned length, in each form `credential`
/// reads, exits 1; a bearer credential of the same length in the same forms exits 0.
#[test]
fn engine_s_04_3_e1_attest_side_pinned_refuses_an_api_key_and_reaches_no_network() {
    let scratch = Scratch::new("engine-s-04-3-e1");
    let api = format!("sk-ant-api03-{}", "x".repeat(95));
    let bearer = "x".repeat(108);
    assert_eq!((api.len(), bearer.len()), (108, 108));
    for (key, code) in [(&api, 1), (&bearer, 0)] {
        for text in [
            format!("{key}\n"),
            format!("model.key = \"{key}\"\n"),
            format!("\n  {key}  \n"),
        ] {
            assert_eq!(pinned(&scratch, text.as_bytes(), &[]), Some(code), "{text}");
        }
    }
}

/// S-04.3.e2 (`attest`'s side): a 107-byte credential followed by a newline exits 1, as does any
/// length outside 106 and 108, more than 4,096 bytes, or an argument; 106 and 108 exit 0.
#[test]
fn engine_s_04_3_e2_attest_side_pinned_refuses_lengths_outside_106_and_108() {
    let scratch = Scratch::new("engine-s-04-3-e2");
    let line = |length: usize| format!("{}\n", "x".repeat(length));
    for length in [0, 1, 105, 107, 109, 200] {
        assert_eq!(
            pinned(&scratch, line(length).as_bytes(), &[]),
            Some(1),
            "{length}"
        );
    }
    for length in [106, 108] {
        assert_eq!(
            pinned(&scratch, line(length).as_bytes(), &[]),
            Some(0),
            "{length}"
        );
    }
    let long = format!("{}{}", line(108), "y".repeat(5000));
    assert_eq!(pinned(&scratch, long.as_bytes(), &[]), Some(1));
    assert_eq!(pinned(&scratch, line(108).as_bytes(), &["extra"]), Some(1));
}
