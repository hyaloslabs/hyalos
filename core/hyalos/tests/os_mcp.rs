//! S-02.8 and S-02.9 (ADR-0148): signing and revoking a hyalOS program are the operator's
//! decisions, `hyalos os sign` and `hyalos os revoke`, behind the passphrase and listed in
//! `tools_cmd::DECISIONS`. No MCP tool signs, revokes or admits a program, and the server refuses a
//! call that tries.
//!
//! The binary runs as the operator runs it, against a temporary config and data directory, with an
//! operator key the test makes under a throwaway passphrase. None of these tests skips.

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use hyalos_engine::Engine;
use hyalos_log::{Log, LogKey};
use hyalos_types::{Digest, Event, Signed};
use serde_json::{Value, json};

const SEED: [u8; 32] = [12; 32];

type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Machine {
    root: PathBuf,
}

impl Machine {
    fn new(name: &str) -> Res<Self> {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("os-mcp-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("data"))?;
        std::fs::create_dir_all(root.join("config"))?;
        let machine = Self { root };
        machine.install_keys()?;
        Ok(machine)
    }

    /// The engine's key pair and the operator's approval key, as `hyalos init` and `hyalos operator
    /// init` leave them.
    fn install_keys(&self) -> Res {
        let config = self.root.join("config");
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o700))?;
        let public = config.join("engine.pub");
        std::fs::write(
            &public,
            format!("{}\n", LogKey::from_seed(SEED).public().to_hex()),
        )?;
        std::fs::set_permissions(&public, std::fs::Permissions::from_mode(0o444))?;
        let private = config.join("engine.key");
        let hex: String = SEED.iter().map(|b| format!("{b:02x}")).collect();
        std::fs::write(&private, format!("hyalos-engine-key-v1:{hex}\n"))?;
        std::fs::set_permissions(&private, std::fs::Permissions::from_mode(0o600))?;
        let out = self.signed(&["operator", "init"])?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
        }
        Ok(())
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_hyalos"));
        command
            .args(args)
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("HOME")
            .env_remove("HYALOS_AGENT_CREDENTIAL")
            .env("HYALOS_DATA_DIR", self.root.join("data"))
            .env("HYALOS_CONFIG_DIR", self.root.join("config"));
        command
    }

    /// A command that records the operator's decision, the passphrase given on stdin (ADR-0070).
    fn signed(&self, args: &[&str]) -> Res<Output> {
        let mut child = self
            .command(args)
            .arg("--passphrase-stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            writeln!(stdin, "a throwaway passphrase for this test")?;
        }
        Ok(child.wait_with_output()?)
    }

    /// A credential for the driving agent, issued as the operator issues one.
    fn issue(&self) -> Res<String> {
        let out = self.signed(&["agent", "issue", "claude-code"])?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
        }
        Ok(String::from_utf8(out.stdout)?.trim().to_string())
    }

    /// Sends each message to `hyalos mcp` on stdio and returns one parsed answer per line.
    fn stdio(&self, credential: &str, messages: &[Value]) -> Res<Vec<Value>> {
        let mut child = self
            .command(&["mcp"])
            .env("HYALOS_AGENT_CREDENTIAL", credential)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        for message in messages {
            writeln!(stdin, "{message}")?;
        }
        drop(stdin);
        let out = child.wait_with_output()?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
        }
        let mut answers = Vec::new();
        for line in String::from_utf8(out.stdout)?.lines() {
            answers.push(serde_json::from_str(line)?);
        }
        Ok(answers)
    }

    /// Every event in the log, decoded.
    fn events(&self) -> Res<Vec<Event>> {
        let log = Log::open(&self.root.join("data/events.db"), LogKey::from_seed(SEED))?;
        let mut out = Vec::new();
        for e in log.events()? {
            out.push(Event::decode(&e.kind, e.schema_version, &e.payload)?);
        }
        Ok(out)
    }

    /// Whether the program stands in the log's state, if the operator ever decided it.
    fn stands(&self, program: Digest) -> Res<Option<bool>> {
        let engine = Engine::open(&self.root.join("data/events.db"), LogKey::from_seed(SEED))?;
        Ok(engine
            .state()
            .programs()
            .iter()
            .find(|p| p.program == program)
            .map(|p| p.stands))
    }
}

fn request(id: u64, method: &str, mut params: Value) -> Value {
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn program() -> Digest {
    Digest::from_bytes([0x3c; 32])
}

#[test]
fn engine_s_02_8_e1_the_tool_list_is_the_commands_and_no_tool_signs_or_admits_a_program() {
    // Structural: both commands are decisions, and no tool or tool command is one of them.
    let decisions = hyalos::tools_cmd::DECISIONS;
    assert!(decisions.contains(&"os sign"), "{decisions:?}");
    assert!(decisions.contains(&"os revoke"), "{decisions:?}");
    for (command, tool) in hyalos::tools_cmd::COMMANDS {
        assert_ne!(command, "os", "{tool}");
        for word in ["sign", "revoke", "program", "admit", "approve", "decide"] {
            assert!(!tool.contains(word), "{tool} is named for a decision");
        }
    }

    // Live: the server offers exactly the tools of `tools_cmd::COMMANDS`.
    let m = Machine::new("tools").unwrap();
    let credential = m.issue().unwrap();
    let answers = m
        .stdio(&credential, &[request(1, "tools/list", json!({}))])
        .unwrap();
    let names: Vec<&str> = answers[0]["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert_eq!(names, hyalos::tools_cmd::COMMANDS.map(|(_, tool)| tool));
    for name in &names {
        for word in ["sign", "revoke", "program", "admit"] {
            assert!(!name.contains(word), "{name}");
        }
    }
}

#[test]
fn engine_s_02_8_e2_an_mcp_call_that_would_sign_or_admit_a_program_is_refused() {
    let m = Machine::new("refused").unwrap();
    let credential = m.issue().unwrap();
    let before = m.events().unwrap();
    let hex = program().to_string();
    let names = [
        "approve_program",
        "sign_program",
        "os_sign",
        "os_revoke",
        "decide_program",
        "admit_program",
    ];
    let calls: Vec<Value> = (1..)
        .zip(names)
        .map(|(id, name)| {
            request(
                id,
                "tools/call",
                json!({"name": name, "arguments": {"program": hex}}),
            )
        })
        .collect();
    let answers = m.stdio(&credential, &calls).unwrap();
    assert_eq!(answers.len(), names.len());
    for (answer, name) in answers.iter().zip(names) {
        assert_eq!(answer["error"]["code"], -32602, "{name}: {answer}");
        assert!(answer.get("result").is_none(), "{name}: {answer}");
    }
    // Nothing was written, and the program does not stand.
    assert_eq!(m.events().unwrap(), before);
    assert_eq!(m.stands(program()).unwrap(), None);
}

#[test]
fn engine_s_02_9_decision_side_os_sign_and_revoke_record_the_operators_signed_decision() {
    let m = Machine::new("sign").unwrap();
    let hex = program().to_string();
    let start = m.events().unwrap().len();

    // Signing writes one decision, signed with the operator's key, and prints its event.
    let out = m.signed(&["os", "sign", &hex]).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let events = m.events().unwrap();
    assert_eq!(events.len(), start + 1);
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("{}\n", events.len())
    );
    let Event::ProgramDecided {
        program: decided,
        stands,
        by,
        reason,
        signed,
    } = &events[start]
    else {
        panic!("not a program.decided: {:?}", events[start]);
    };
    assert_eq!(*decided, program());
    assert!(*stands);
    assert_eq!(*by, hyalos_types::Resolution::Human);
    assert_eq!(reason.as_str(), "os.program_signed");
    assert!(matches!(signed, Signed::Operator(_)), "{signed:?}");
    assert_eq!(m.stands(program()).unwrap(), Some(true));

    // It stands: a second sign is refused, with its code, and writes nothing.
    let again = m.signed(&["os", "sign", &hex]).unwrap();
    assert_eq!(again.status.code(), Some(1));
    let said = String::from_utf8_lossy(&again.stderr).into_owned();
    assert!(said.contains("os.already_signed"), "{said}");
    assert_eq!(m.events().unwrap().len(), start + 1);

    // Revoking withdraws it, until the operator signs it again.
    let out = m.signed(&["os", "revoke", &hex]).unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(m.stands(program()).unwrap(), Some(false));
    let events = m.events().unwrap();
    assert!(matches!(
        &events[start + 1],
        Event::ProgramDecided { stands: false, reason, signed: Signed::Operator(_), .. }
            if reason.as_str() == "os.program_revoked"
    ));
    let again = m.signed(&["os", "revoke", &hex]).unwrap();
    assert_eq!(again.status.code(), Some(1));
    let said = String::from_utf8_lossy(&again.stderr).into_owned();
    assert!(said.contains("os.not_signed"), "{said}");
    assert_eq!(m.events().unwrap().len(), start + 2);

    // Bad usage is exit 2, before the passphrase is read, and writes nothing.
    for args in [
        vec!["os", "sign"],
        vec!["os", "sign", "not-a-digest"],
        vec!["os", "sign", &hex[..62]],
        vec!["os", "bless", &hex],
        vec!["os", "sign", &hex, "extra"],
    ] {
        let out = m.signed(&args).unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
    }
    assert_eq!(m.events().unwrap().len(), start + 2);
}
