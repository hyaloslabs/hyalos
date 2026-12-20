//! Slice 7 of `docs/plans/hyalos-kernel-connectors`: the operator's bindings file and the bindings
//! preflight, `bindings::prepare` (design §2.2, §2.3, §2.16 A4 to A6, A16). Each test works in a
//! temporary home and tool directory of its own, and none starts a program (but the shell that
//! writes a stand-in tool, [`write_program`]), reads a real home or reaches a network.

use crate::bindings::{self, EffectTool, destination, effective_uid, parse};
use hyalos_audit::Contract;
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// A made-up token. No test sends it anywhere.
pub(crate) const TOKEN: &str = "ghp_madeUpToken0123456789abcdefTOKEN";

pub(crate) const UNUSABLE: &str = "the bindings file is not usable";

/// The refusal for a kind whose tool is not usable beside the monitor.
pub(crate) fn not_installed(kind: i32) -> String {
    format!("effect kind {kind}'s tool is not installed beside the monitor")
}

/// The refusal for a kind whose credential file is not usable.
pub(crate) fn credential_unusable(kind: i32) -> String {
    format!("effect kind {kind}'s credential file is not usable")
}

/// Writes `bytes` to `path` and gives it `mode`.
pub(crate) fn write_mode(path: &Path, bytes: &[u8], mode: u32) {
    let _ = fs::remove_file(path);
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Writes a program a test will start to `path`, mode `mode`. A shell of its own writes it, so no
/// descriptor that wrote it is ever open in this process: a child another test forks at that
/// moment cannot inherit one and still hold the file open for writing when the monitor starts it,
/// which would refuse the start as busy (`ETXTBSY`, #615).
pub(crate) fn write_program(path: &Path, bytes: &[u8], mode: u32) {
    let _ = fs::remove_file(path);
    let mut shell = Command::new("/bin/sh")
        .args(["-c", "cat > \"$1\" && chmod \"$2\" \"$1\"", "sh"])
        .arg(path)
        .arg(format!("{mode:o}"))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    shell.stdin.take().unwrap().write_all(bytes).unwrap();
    assert!(shell.wait().unwrap().success(), "{}", path.display());
}

/// An operator's world of its own: a home holding the bindings directory, a directory for the
/// tools, one for what stand-in tools write, and one a run starts in. Removed when dropped.
pub(crate) struct Bound {
    pub(crate) dir: PathBuf,
}

impl Drop for Bound {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Bound {
    pub(crate) fn new(label: &str) -> Self {
        let dir = env::temp_dir().join(format!("hyalos-bound-{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (sub, mode) in [
            ("", 0o755),
            ("home", 0o700),
            ("home/.config", 0o700),
            ("home/.config/hyalos-spike", 0o700),
            ("tools", 0o755),
            ("seen", 0o755),
            ("run", 0o755),
        ] {
            let path = dir.join(sub);
            fs::create_dir_all(&path).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        }
        Self { dir }
    }

    pub(crate) fn home(&self) -> PathBuf {
        self.dir.join("home")
    }

    pub(crate) fn tools(&self) -> PathBuf {
        self.dir.join("tools")
    }

    /// A file a stand-in writes.
    pub(crate) fn seen(&self, name: &str) -> PathBuf {
        self.dir.join("seen").join(name)
    }

    pub(crate) fn config(&self) -> PathBuf {
        self.home().join(".config/hyalos-spike")
    }

    pub(crate) fn bindings(&self) -> PathBuf {
        self.config().join("bindings")
    }

    /// Writes the bindings file, mode `0600`.
    pub(crate) fn bind(&self, text: &str) {
        write_mode(&self.bindings(), text.as_bytes(), 0o600);
    }

    /// A credential file in the bindings directory.
    pub(crate) fn credential(&self, name: &str, bytes: &[u8], mode: u32) -> PathBuf {
        let path = self.config().join(name);
        write_mode(&path, bytes, mode);
        path
    }

    /// The token file, mode `0600`, holding `TOKEN` and a newline.
    pub(crate) fn token(&self) -> PathBuf {
        self.credential("github.token", format!("{TOKEN}\n").as_bytes(), 0o600)
    }

    /// Kind `0` bound to `owner/repo#7` with the token.
    pub(crate) fn bind_github(&self) {
        self.bind(&format!("0 owner/repo#7 {}\n", self.token().display()));
    }

    /// A stand-in tool of `name` in the tool directory: a shell script with this body, mode `0755`.
    pub(crate) fn tool(&self, name: &str, body: &str) {
        let script = format!("#!/bin/sh\nPATH=/usr/bin:/bin\n{body}\n");
        write_program(&self.tools().join(name), script.as_bytes(), 0o755);
    }

    /// Kind `0`'s stand-in. It notes each start, its arguments, its environment, its descriptor 3's
    /// offset before any read (B4), its descriptor 3, its standard input and its core-file limit,
    /// then answers `receipt`. It fails, sending nothing, unless the offset is `0`.
    pub(crate) fn github_tool(&self, receipt: &str) {
        let seen = |name: &str| self.seen(name).display().to_string();
        self.tool(
            "hyalos-effect-github",
            &format!(
                "echo started >> '{started}'\n\
                 printf '%s\\n' \"$@\" > '{args}'\n\
                 env > '{env}'\n\
                 pos=\n\
                 while read -r key value; do [ \"$key\" = pos: ] && pos=$value; done < /proc/self/fdinfo/3\n\
                 echo \"$pos\" > '{pos}'\n\
                 [ \"$pos\" = 0 ] || exit 1\n\
                 cat <&3 > '{fd3}'\n\
                 cat > '{stdin}'\n\
                 ulimit -c > '{core}'\n\
                 echo '{receipt}'",
                started = seen("started"),
                args = seen("args"),
                env = seen("env"),
                pos = seen("pos"),
                fd3 = seen("fd3"),
                stdin = seen("stdin"),
                core = seen("core"),
            ),
        );
    }

    /// What a stand-in wrote to `name`, or nothing.
    pub(crate) fn read_seen(&self, name: &str) -> String {
        fs::read_to_string(self.seen(name)).unwrap_or_default()
    }

    /// The bindings preflight for a contract granting `kinds`, from this world's home and tools.
    pub(crate) fn prepare(&self, kinds: &str) -> Result<Option<EffectTool>, String> {
        bindings::prepare(
            &Contract::parse(&granting(kinds)).unwrap(),
            self.home().to_str().unwrap(),
            &self.tools(),
        )
    }
}

/// A canonical contract that asks nothing and grants `kinds`, written as JSON (`[0]`).
pub(crate) fn granting(kinds: &str) -> Vec<u8> {
    format!(
        r#"{{"asks":[],"may_touch":{kinds},"questions":0,"code":0,"accepts":{{"records":1,"record_bytes":64,"bytes":64}},"returns":{{"bytes":16}}}}"#
    )
    .into_bytes()
}

/// The refusal a preflight gave. Every refusal is fixed text.
fn refused(prepared: Result<Option<EffectTool>, String>) -> String {
    match prepared {
        Ok(_) => "prepared".to_string(),
        Err(message) => message,
    }
}

/// A world with kind `0` bound and its tool beside the monitor.
fn github_world(label: &str) -> Bound {
    let bound = Bound::new(label);
    bound.bind_github();
    bound.github_tool("unused");
    bound
}

fn monitor_source(file: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap()
}

/// S-02.7: the bindings are one file at a fixed path under the operator's home, beside the other
/// `hyalos-spike` files; a binding names its credential's absolute path, never the credential.
#[test]
fn connectors_s_02_7_monitor_the_bindings_are_one_file_naming_credential_paths() {
    let bound = github_world("s-02-7");
    let tool = bound.prepare("[0]").unwrap().unwrap();
    assert_eq!(tool.kind, 0);
    assert_eq!(tool.program, bound.tools().join("hyalos-effect-github"));
    assert_eq!(tool.args, ["owner/repo", "7"]);
    assert_eq!(
        bound.bindings(),
        bound.home().join(".config/hyalos-spike/bindings")
    );
    // The credential itself in place of its path is no binding.
    bound.bind(&format!("0 owner/repo#7 {TOKEN}\n"));
    assert_eq!(refused(bound.prepare("[0]")), UNUSABLE);
    // Nor is a relative path, nor a file anywhere but the fixed path.
    bound.bind("0 owner/repo#7 github.token\n");
    assert_eq!(refused(bound.prepare("[0]")), UNUSABLE);
    fs::rename(bound.bindings(), bound.home().join("bindings")).unwrap();
    assert_eq!(refused(bound.prepare("[0]")), UNUSABLE);
}

/// S-02.5.e1 and design §2.2: the whole file is parsed, so any malformed line makes it unusable
/// whatever the grant, and only the granted kind's binding is used and its credential opened.
#[test]
fn connectors_s_02_5_e1_monitor_the_whole_file_is_parsed_and_only_the_granted_kind_is_used() {
    let bound = github_world("s-02-5-e1");
    let token = bound.token();
    // Kind 1's credential is missing, then a world-readable file, then one nobody may read: none
    // of them is opened, so the run passes its preflight.
    let open_to_all = bound.credential("discord.webhook", b"https://x\n", 0o644);
    let closed = bound.credential("closed.webhook", b"https://x\n", 0o000);
    for kind_1 in [bound.config().join("missing"), open_to_all, closed] {
        bound.bind(&format!(
            "0 owner/repo#7 {}\n1 discord {}\n",
            token.display(),
            kind_1.display()
        ));
        let tool = bound.prepare("[0]").unwrap().unwrap();
        assert_eq!((tool.kind, tool.args.len()), (0, 2));
    }
    // A malformed line for a kind the contract does not grant still makes the file unusable.
    let good = format!("0 owner/repo#7 {}\n", token.display());
    for line in [
        "1 slack /x".to_string(),
        "1 discord relative".to_string(),
        format!("0 other/repo#8 {}", token.display()),
        "2 discord /x".to_string(),
    ] {
        bound.bind(&format!("{good}{line}\n"));
        assert_eq!(refused(bound.prepare("[0]")), UNUSABLE, "{line}");
    }
    // A contract granting nothing needs no binding at all.
    fs::remove_file(bound.bindings()).unwrap();
    assert!(bound.prepare("[]").unwrap().is_none());
}

/// Design §2.2's whole-file rules, line by line, and A6's destination form for kind `0`.
#[test]
fn connectors_s_02_5_e1_monitor_any_malformed_part_makes_the_file_unusable() {
    let good = "0 owner/repo#7 /t\n1 discord /w\n";
    let parsed = parse(good.as_bytes()).unwrap();
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[0].path, Path::new("/t"));
    for bad in [
        "",
        "\n",
        "0 owner/repo#7 /t",
        "0 owner/repo#7  /t\n",
        " 0 owner/repo#7 /t\n",
        "0 owner/repo#7 /t extra\n",
        "0 owner/repo#7\n",
        "00 owner/repo#7 /t\n",
        "+0 owner/repo#7 /t\n",
        "2 owner/repo#7 /t\n",
        "-1 owner/repo#7 /t\n",
        "0 owner/repo#7 /t\n0 owner/repo#8 /u\n",
        "0 owner/repo#7 /t\n\n",
        "0 owner/repo#7 t\n",
        "1 Discord /w\n",
        "1 discord#1 /w\n",
    ] {
        assert!(parse(bad.as_bytes()).is_none(), "{bad:?}");
    }
    assert!(parse(b"0 owner/repo#7 /\xff\n").is_none(), "not UTF-8");
    for good in [
        "o/r#1",
        "Octo-Org/my.repo_x-1#42",
        "a/b#1000000000000000000000",
    ] {
        assert!(destination(0, good).is_some(), "{good}");
    }
    for bad in [
        "owner/repo",
        "owner/repo#0",
        "owner/repo#07",
        "owner/repo#",
        "owner/repo#7a",
        "owner/repo#-7",
        "owner/repo/x#7",
        "owner#7",
        "/repo#7",
        "owner/#7",
        "own.er/repo#7",
        "own_er/repo#7",
        "owner/.#7",
        "owner/..#7",
        "owner/re po#7",
        "owner/repo#7#8",
        "discord",
    ] {
        assert!(destination(0, bad).is_none(), "{bad}");
    }
    assert!(destination(1, "discord").is_some_and(|args| args.is_empty()));
    assert!(destination(1, "owner/repo#7").is_none());
    // A file past 4,096 bytes is unusable even when every line parses.
    let bound = github_world("s-02-5-e1-size");
    let line = format!("0 owner/repo#7 {}\n", bound.token().display());
    let padded = format!("{line}1 discord /{}\n", "w".repeat(4096 - line.len() - 12));
    assert_eq!(padded.len(), 4096);
    bound.bind(&padded);
    assert!(bound.prepare("[0]").unwrap().is_some());
    bound.bind(&format!(
        "{line}1 discord /{}\n",
        "w".repeat(4096 - line.len() - 11)
    ));
    assert_eq!(refused(bound.prepare("[0]")), UNUSABLE);
}

/// S-01.7: the tool is the kind's fixed name in the monitor's own directory, and a missing or
/// non-executable tool refuses the run. No setting chooses it: `prepare` takes the directory, and
/// `live` passes the directory of its own executable.
#[test]
fn connectors_s_01_7_monitor_the_tool_is_the_fixed_name_beside_the_monitor() {
    let bound = github_world("s-01-7");
    let program = bound.tools().join("hyalos-effect-github");
    assert_eq!(bound.prepare("[0]").unwrap().unwrap().program, program);
    fs::set_permissions(&program, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(refused(bound.prepare("[0]")), not_installed(0));
    fs::remove_file(&program).unwrap();
    assert_eq!(refused(bound.prepare("[0]")), not_installed(0));
    // Another kind's tool, or the same name elsewhere, is not the tool.
    bound.tool("hyalos-effect-discord", "exit 0");
    bound.tool("gh", "exit 0");
    assert_eq!(refused(bound.prepare("[0]")), not_installed(0));
    // Kind 1's tool has its own fixed name.
    let webhook = bound.credential("discord.webhook", b"https://x\n", 0o600);
    bound.bind(&format!("1 discord {}\n", webhook.display()));
    let tool = bound.prepare("[1]").unwrap().unwrap();
    assert_eq!(tool.program, bound.tools().join("hyalos-effect-discord"));
    assert!(tool.args.is_empty());
    let main = monitor_source("main.rs");
    assert!(main.contains("env::current_exe()"));
    assert!(main.contains("bindings::prepare(&contract, &home, &exe_dir)"));
}

/// S-01.8.e1 and S-01.5.e1, unit: a credential file that is missing, empty, not a regular file, a
/// symbolic link or has any `0o077` mode bit refuses the run, naming only the kind. Kind `1`'s is
/// checked as kind `0`'s is. The check reads metadata only.
#[test]
fn connectors_s_01_8_e1_monitor_a_credential_file_with_any_0o077_bit_is_refused() {
    let bound = Bound::new("s-01-8-e1");
    bound.github_tool("unused");
    bound.tool("hyalos-effect-discord", "exit 0");
    for (kind, place) in [(0, "owner/repo#7"), (1, "discord")] {
        let path = bound.config().join(format!("credential-{kind}"));
        bound.bind(&format!("{kind} {place} {}\n", path.display()));
        let grant = format!("[{kind}]");
        for bit in 0..6 {
            let mode = 0o600 | (1 << bit);
            write_mode(&path, format!("{TOKEN}\n").as_bytes(), mode);
            let message = refused(bound.prepare(&grant));
            assert_eq!(message, credential_unusable(kind), "{mode:o}");
            assert!(!message.contains(TOKEN));
        }
        for mode in [0o600, 0o400] {
            write_mode(&path, format!("{TOKEN}\n").as_bytes(), mode);
            assert!(bound.prepare(&grant).unwrap().is_some(), "{mode:o}");
        }
        write_mode(&path, b"", 0o600);
        assert_eq!(refused(bound.prepare(&grant)), credential_unusable(kind));
        fs::remove_file(&path).unwrap();
        assert_eq!(refused(bound.prepare(&grant)), credential_unusable(kind));
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(refused(bound.prepare(&grant)), credential_unusable(kind));
        fs::remove_dir(&path).unwrap();
        let target = bound.credential(&format!("target-{kind}"), b"x\n", 0o600);
        symlink(&target, &path).unwrap();
        assert_eq!(refused(bound.prepare(&grant)), credential_unusable(kind));
        fs::remove_file(&path).unwrap();
    }
}

/// 7.2 (design §2.16 A4): a tool that is a symbolic link, or a tool or tool directory that another
/// user may write, is refused as a missing tool is. The effective user comes from
/// `/proc/self/status`.
#[test]
fn connectors_7_2_monitor_a_symlinked_or_writable_tool_is_not_installed() {
    let bound = github_world("7-2");
    let program = bound.tools().join("hyalos-effect-github");
    assert!(bound.prepare("[0]").unwrap().is_some());
    // The effective user owns what this test makes.
    assert_eq!(effective_uid(), Some(fs::metadata(&program).unwrap().uid()));
    for mode in [0o775, 0o757, 0o777] {
        fs::set_permissions(&program, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(refused(bound.prepare("[0]")), not_installed(0), "{mode:o}");
    }
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    for mode in [0o775, 0o757] {
        fs::set_permissions(bound.tools(), fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(refused(bound.prepare("[0]")), not_installed(0), "{mode:o}");
    }
    fs::set_permissions(bound.tools(), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(bound.prepare("[0]").unwrap().is_some());
    // A symbolic link to a good tool elsewhere is no tool.
    let elsewhere = bound.dir.join("elsewhere");
    fs::rename(&program, &elsewhere).unwrap();
    symlink(&elsewhere, &program).unwrap();
    assert_eq!(refused(bound.prepare("[0]")), not_installed(0));
    // The tool directory itself as a symbolic link is refused too.
    fs::remove_file(&program).unwrap();
    fs::rename(&elsewhere, &program).unwrap();
    let linked = bound.dir.join("linked-tools");
    symlink(bound.tools(), &linked).unwrap();
    let contract = Contract::parse(&granting("[0]")).unwrap();
    let prepared = bindings::prepare(&contract, bound.home().to_str().unwrap(), &linked);
    assert_eq!(refused(prepared), not_installed(0));
    assert!(monitor_source("bindings.rs").contains("\"/proc/self/status\""));
}

/// 7.3 (design §2.16 A5): a bindings file that is a symbolic link, has a group or other write bit,
/// or sits in a directory that fails the same rule, is not usable.
#[test]
fn connectors_7_3_monitor_a_linked_or_writable_bindings_file_is_not_usable() {
    let bound = github_world("7-3");
    let file = bound.bindings();
    for mode in [0o600, 0o644, 0o640, 0o400] {
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
        assert!(bound.prepare("[0]").unwrap().is_some(), "{mode:o}");
    }
    for mode in [0o620, 0o602, 0o622, 0o666] {
        fs::set_permissions(&file, fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(refused(bound.prepare("[0]")), UNUSABLE, "{mode:o}");
    }
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    for mode in [0o770, 0o707, 0o777] {
        fs::set_permissions(bound.config(), fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(refused(bound.prepare("[0]")), UNUSABLE, "{mode:o}");
    }
    fs::set_permissions(bound.config(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(bound.prepare("[0]").unwrap().is_some());
    // The file as a symbolic link to a good file.
    let real = bound.dir.join("real-bindings");
    fs::rename(&file, &real).unwrap();
    symlink(&real, &file).unwrap();
    assert_eq!(refused(bound.prepare("[0]")), UNUSABLE);
    // The directory as a symbolic link to a good directory.
    fs::remove_file(&file).unwrap();
    fs::rename(&real, &file).unwrap();
    let moved = bound.dir.join("moved-config");
    fs::rename(bound.config(), &moved).unwrap();
    symlink(&moved, bound.config()).unwrap();
    assert_eq!(refused(bound.prepare("[0]")), UNUSABLE);
    // Not a regular file.
    fs::remove_file(bound.config()).unwrap();
    fs::rename(&moved, bound.config()).unwrap();
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert_eq!(refused(bound.prepare("[0]")), UNUSABLE);
}

/// 7.5 (design §2.16 A16): nothing that holds the credential file or a destination derives or
/// implements `Debug`: no code line of the bindings module or of `live.rs` names it or derives a
/// trait.
#[test]
fn connectors_7_5_monitor_nothing_holding_the_credential_or_a_destination_is_debug() {
    for file in ["bindings.rs", "live.rs"] {
        for line in monitor_source(file).lines() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            assert!(!line.contains("Debug"), "{file}: {line}");
            assert!(!line.contains("derive("), "{file}: {line}");
        }
    }
}

/// S-03.5: no hyalOS code outside its tests starts `gh`.
#[test]
fn connectors_s_03_5_monitor_no_non_test_code_starts_gh() {
    fn walk(dir: &Path, found: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap().to_string();
            if path.is_dir() {
                if !["target", "tests", ".git"].contains(&name.as_str()) {
                    walk(&path, found);
                }
            } else if name.ends_with(".rs") && !name.ends_with("_tests.rs") {
                let text = fs::read_to_string(&path).unwrap();
                let code = text.split("#[cfg(test)]").next().unwrap();
                if code.contains("\"gh\"") {
                    found.push(path.display().to_string());
                }
            }
        }
    }
    let mut found = Vec::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join(".."),
        &mut found,
    );
    assert!(found.is_empty(), "{found:?}");
}

/// S-01.2, the second proof (design §2.16 B4): neither the bindings module nor `live.rs` reads the
/// credential file. The first proof is the descriptor's offset, in `live_tests.rs`.
#[test]
fn connectors_s_01_2_monitor_no_read_of_the_credential_file_in_the_source() {
    for file in ["bindings.rs", "live.rs"] {
        for line in monitor_source(file).lines() {
            let Some(at) = line.find("credential") else {
                continue;
            };
            let rest = line[at..].split(';').next().unwrap();
            for call in [".read(", ".read_to_string(", ".read_exact(", ".bytes("] {
                assert!(!rest.contains(call), "{file}: {line}");
            }
            assert!(!line.contains("io::copy("), "{file}: {line}");
        }
    }
}
