//! The real world, held by the monitor: one model provider, reached only through the attestation
//! tool and the customer's notary, and the one effect a contract grants, performed by its kind's
//! tool. This process never holds the model credential, and never reads an effect's credential. It
//! hands the open file to the tool on descriptor 3.

// One of the files allowed `unsafe` (`UNSAFE_FILES` in crates/xtask/src/hyalos.rs, ADR-0133).
#![allow(unsafe_code)]

use crate::{Reason, bindings::EffectTool, hex, sha};
use hyalos_audit::{AnswerType, Contract};
use serde_json::Value;
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::process::CommandExt,
    },
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LABELS: [&str; 4] = ["bug", "feature", "security", "other"];
/// The longest kind `0` receipt the monitor records (design §2.4).
const MAX_RECEIPT: usize = 512;
/// The tool holds the 30-second session deadline. This ends its process if it is still running.
const TOOL_LIMIT: Duration = Duration::from_secs(35);
/// More than the tool's one line can be.
const MAX_SAID: u64 = 64 * 1024;
/// The measured time of one attested call, in seconds, to the hundredth: ADR 0140's figure, set
/// once for version 5 (S-08.2).
pub(crate) const CALL_SECONDS: f64 = 2.96;

/// design.md §2.8's deadline, in seconds: the larger of today's room for every data record's call
/// to take its whole 35-second limit, `max(600, data_records × 35 + 60)`, and the time for `l`
/// questions at `call_seconds` each with a margin of 1.5, `ceil(l × call_seconds × 1.5)`. The call
/// time is taken in whole hundredths of a second, so the last term is exact integer arithmetic.
pub(crate) fn deadline_with(data_records: usize, l: u32, call_seconds: f64) -> u64 {
    let hundredths = (call_seconds * 100.0).round() as u64;
    let asked = (u64::from(l) * hundredths * 3).div_ceil(200);
    600u64.max(data_records as u64 * 35 + 60).max(asked)
}

/// The deadline of a run of `data_records` data records whose contract may ask `l` questions, at
/// the measured call time. `live` reaches it through `live_limit`; the tests name it.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn live_deadline(data_records: usize, l: u32) -> u64 {
    deadline_with(data_records, l, CALL_SECONDS)
}

/// The limit `live` gives a run of these inputs at the measured call time.
pub(crate) fn live_limit(inputs: &[Vec<u8>]) -> Duration {
    live_limit_with(inputs, CALL_SECONDS)
}

/// The limit of a run of these framed inputs: record 0's contract gives `l`, its `questions`, and
/// the data records are the rest after it and its `code` records. Inputs whose record 0 is no
/// contract get today's limit, `max(600, inputs × 35 + 60)`: the run is refused `BadContract`
/// before its guest loads, so the limit never matters.
pub(crate) fn live_limit_with(inputs: &[Vec<u8>], call_seconds: f64) -> Duration {
    let seconds = match inputs.first().and_then(|bytes| Contract::parse(bytes)) {
        Some(contract) => {
            let data_records = inputs.len().saturating_sub(1 + contract.code as usize);
            deadline_with(data_records, contract.questions, call_seconds)
        }
        None => 600u64.max(inputs.len() as u64 * 35 + 60),
    };
    Duration::from_secs(seconds)
}

/// How far past the intent's signed time the first call waits. A session in the intent's own second
/// is refused by the audit (ADR-008).
const PAST_INTENT: u64 = 2;
/// The longest that wait may be. A log's time further ahead of this clock refuses the run.
const MAX_WAIT: u64 = 10;
/// What the tool needs to reach the notary. A run with any of them missing is refused.
const NOTARY_SETTINGS: [&str; 5] = [
    "HYALOS_NOTARY_ADDRESS",
    "HYALOS_NOTARY_TRANSPORT_PUBLIC",
    "HYALOS_NOTARY_SIGNER_PUBLIC",
    "HYALOS_NOTARY_AUTHORISATION",
    "HYALOS_OPERATOR_TRANSPORT_KEY",
];

/// The attestation tool, where its presentations go, and the settings it is started with.
pub(crate) struct Attest {
    pub(crate) tool: String,
    pub(crate) dir: String,
    pub(crate) settings: Vec<(String, String)>,
}

impl Attest {
    /// `None` unless the tool and every notary setting are configured.
    pub(crate) fn from_env(record: &str, engine: bool) -> Option<Self> {
        Self::from_vars(record, engine, |name| env::var(name).ok())
    }

    /// The same from the variables `var` finds. In engine mode the transport key comes on a
    /// descriptor, so its path is neither needed nor passed on (5.6 of the engine plan).
    pub(crate) fn from_vars(
        record: &str,
        engine: bool,
        var: impl Fn(&str) -> Option<String>,
    ) -> Option<Self> {
        let set = |name: &str| var(name).filter(|value| !value.is_empty());
        let tool = set("HYALOS_ATTEST")?;
        let names = &NOTARY_SETTINGS[..NOTARY_SETTINGS.len() - usize::from(engine)];
        let settings = names
            .iter()
            .map(|&name| Some((name.to_string(), set(name)?)))
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            tool,
            dir: format!("{record}.attest"),
            settings,
        })
    }
}

/// The `HYALOS_*_FD` variables an engine-started monitor may be given, in `Handed`'s order.
const HANDED: [&str; 4] = [
    "HYALOS_BINDINGS_FD",
    "HYALOS_EFFECT_FD",
    "HYALOS_MODEL_FD",
    "HYALOS_TRANSPORT_FD",
];
/// The refusal of a named descriptor that cannot be used.
const NOT_HANDED: &str = "a descriptor the engine named is not an open regular file";

/// What the engine hands a monitor it starts (C9 of `docs/plans/hyalos-kernel-engine`): the hyalOS
/// ledger directory, and the files the `HYALOS_*_FD` variables name, adopted here and nowhere else.
/// Only the bindings are ever read; each other file goes, unread, to the one tool that uses it.
pub(crate) struct Handed {
    pub(crate) ledger: PathBuf,
    pub(crate) bindings: Option<File>,
    pub(crate) effect: Option<File>,
    pub(crate) model: Option<File>,
    pub(crate) transport: Option<File>,
}

impl Handed {
    /// Engine mode, which `HYALOS_LEDGER_DIR` turns on: the monitor leads a session of its own, closes
    /// every descriptor above 2 that no variable names, and makes each named one close-on-exec, so
    /// neither the machine runner nor `openssl` inherits one. `Ok(None)` on a hand run, which names
    /// none of these variables.
    pub(crate) fn take() -> Result<Option<Self>, String> {
        let named = HANDED.map(|name| env::var(name).ok());
        let Some(ledger) = env::var_os("HYALOS_LEDGER_DIR") else {
            if named.iter().any(Option::is_some) {
                return Err("a descriptor is named with no ledger directory".into());
            }
            return Ok(None);
        };
        // SAFETY: `setsid` takes no argument and changes only this process's session.
        if unsafe { libc::setsid() } < 0 {
            return Err("the monitor cannot lead a session of its own".into());
        }
        let mut fds = [None; 4];
        for (fd, value) in fds.iter_mut().zip(&named) {
            if let Some(value) = value {
                let number = value.parse::<i32>().ok();
                *fd = Some(
                    number
                        .filter(|n| *n > 2 && n.to_string() == *value)
                        .ok_or(NOT_HANDED)?,
                );
            }
        }
        let mut kept: Vec<i32> = fds.iter().flatten().copied().collect();
        kept.sort_unstable();
        if kept.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(NOT_HANDED.into());
        }
        let mut low = 3;
        for high in kept.iter().copied().chain([i32::MAX]) {
            let (from, to) = (low as u32, (high - 1) as u32);
            // SAFETY: a system call on integers. Nothing here owns a descriptor above 2 yet, and the
            // named ones are left open.
            if high > low && unsafe { libc::syscall(libc::SYS_close_range, from, to, 0u32) } != 0 {
                return Err("the monitor cannot close the descriptors it was not named".into());
            }
            low = high.saturating_add(1);
        }
        let mut files = [None, None, None, None];
        for (file, fd) in files.iter_mut().zip(fds) {
            let Some(fd) = fd else { continue };
            // SAFETY: a system call on an integer. It fails on a descriptor that is not open, and
            // otherwise sets close-on-exec on it.
            if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } != 0 {
                return Err(NOT_HANDED.into());
            }
            // SAFETY: `fd` is open, one variable alone names it, and nothing else here owns it.
            let adopted = unsafe { File::from_raw_fd(fd) };
            if !adopted.metadata().is_ok_and(|meta| meta.is_file()) {
                return Err(NOT_HANDED.into());
            }
            *file = Some(adopted);
        }
        let [bindings, effect, model, transport] = files;
        Ok(Some(Self {
            ledger: PathBuf::from(ledger),
            bindings,
            effect,
            model,
            transport,
        }))
    }
}

pub(crate) struct Live {
    /// With no notary configured, every model call is refused.
    attest: Option<Attest>,
    asked: usize,
    /// The run's intent link's exact bytes, once it is in the public log. Every attested call names
    /// their hash, the run, with the call's position inside the attested request, and gives the
    /// notary the bytes, whose task it holds to the authorised one (ADR-0152).
    intent: Vec<u8>,
    /// The second the first call may start, from the log's signed time for the intent link.
    not_before: Option<u64>,
    /// A version 5 run's contract, input record 0, whose canonical type each question names. `None`
    /// for versions 1 to 4, whose questions are today's template.
    contract: Option<Contract>,
    /// The granted kind's tool and its open credential file, held from the bindings preflight until
    /// the tool has been waited for. `None` when the contract grants no kind.
    effect: Option<EffectTool>,
    /// In engine mode, the model credential and the transport key the engine handed, which `ask`
    /// gets on descriptors 3 and 4: both, or none. `None` on a hand run, whose tool finds its own.
    handed: Option<Vec<File>>,
}

/// Waits until this clock reaches `second`. A clock that cannot be read, or a wait longer than
/// `MAX_WAIT`, refuses the run.
fn wait_until(second: u64) -> Result<(), Reason> {
    let now = || {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .map_err(|_| Reason::LedgerFailed)
    };
    if second.saturating_sub(now()?) > MAX_WAIT {
        return Err(Reason::LedgerFailed);
    }
    while now()? < second {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// The reason for a tool that failed, from the one word it printed. Anything else is the reason
/// for a tool that failed in a way it did not name.
pub(crate) fn refusal(said: &[u8]) -> Reason {
    match said.strip_suffix(b"\n").unwrap_or(said) {
        b"unreachable" => Reason::NotaryUnreachable,
        b"deadline" => Reason::NotaryDeadline,
        b"notary-key" => Reason::WrongNotaryKey,
        b"release" => Reason::ReleaseMismatch,
        b"provider" => Reason::ProviderRefused,
        b"authorisation" => Reason::NoAuthorisation,
        // The notary holds no authorisation for the task this run's intent names (ADR-0152). The
        // guest's reasons are `hyalos.abi/2`'s pinned set, so it is told no new one.
        b"task" => Reason::NoAuthorisation,
        b"spent" => Reason::AttemptsSpent,
        b"canary" => Reason::CanaryHeld,
        // A version 5 reply that is not a value of the question's type never reaches the guest.
        b"out-of-type" => Reason::ModelRefused,
        _ => Reason::ModelUnavailable,
    }
}

/// A version 5 answer's `i32`, read from the tool's closed value by the schema's type: `true` 1 and
/// `false` 0, an `int` as it is, a `choice` word as its index. Anything else is `None`.
fn typed_label(said: &Value, answer: &AnswerType) -> Option<i32> {
    let label = match answer {
        AnswerType::Bool => i32::from(said.as_bool()?),
        AnswerType::Int { .. } => i32::try_from(said.as_i64()?).ok()?,
        AnswerType::Choice(choices) => {
            i32::try_from(choices.iter().position(|c| said.as_str() == Some(c))?).ok()?
        }
    };
    answer.holds(label).then_some(label)
}

/// Ends the tool and anything it started. The tool leads its own process group.
fn end_group(pid: u32) {
    // SAFETY: `kill` takes no pointers, and a negative id names only the tool's own group.
    unsafe { libc::kill(-(pid as libc::pid_t), libc::SIGKILL) };
}

/// Makes this process non-dumpable, so no other process of the same user, `attest` included, can
/// open its descriptors through `/proc/<pid>/fd` (design §2.16 A1). `live` calls it first, on
/// every run, before it takes a handed descriptor or opens any credential file (#619).
pub(crate) fn not_dumpable() -> Result<(), &'static str> {
    // SAFETY: a plain system call on integers that changes only this process's dumpable flag.
    let set = unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0 as libc::c_ulong) };
    (set == 0)
        .then_some(())
        .ok_or("the monitor cannot make itself non-dumpable")
}

/// In a tool's process, between `fork` and `exec`: no core file, the handed files on descriptors 3
/// and 4 in order, and nothing else open above them (design §2.16 A3, A13; C9 of
/// `docs/plans/hyalos-kernel-engine`). Each is first copied above those numbers, so a file already
/// at 3 or 4 is not lost to the other's placing. An `Err` stops the spawn, so nothing runs.
fn hand_over(fds: &[i32]) -> io::Result<()> {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    let above = 3 + fds.len() as i32;
    let mut copies = [-1; 2];
    // SAFETY: async-signal-safe system calls on integers and a local `rlimit` and array. `F_DUPFD`
    // copies each file to a free number at or above `above`, `dup2` puts the copies on 3 and 4
    // without close-on-exec, and `close_range` closes the copies and everything else above them.
    let done = unsafe {
        libc::setrlimit(libc::RLIMIT_CORE, &none) == 0
            && fds.len() <= copies.len()
            && fds.iter().zip(&mut copies).all(|(&fd, copy)| {
                *copy = libc::fcntl(fd, libc::F_DUPFD, above);
                *copy >= above
            })
            && copies
                .iter()
                .take(fds.len())
                .zip(3..)
                .all(|(&copy, place)| libc::dup2(copy, place) == place)
            && libc::syscall(libc::SYS_close_range, above as u32, u32::MAX, 0u32) == 0
    };
    if done {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Runs a tool on one input. The files `handed` become the tool's descriptors 3 and 4: an effect's
/// credential, or `ask`'s model credential and transport key. `Err(failed)` when the tool could
/// not be run, or when it or anything it started still holds its output at the limit.
fn run_tool(
    mut command: Command,
    input: &[u8],
    handed: &[&File],
    failed: Reason,
) -> Result<(bool, Vec<u8>), Reason> {
    if !handed.is_empty() {
        let fds: Vec<i32> = handed.iter().map(|file| file.as_raw_fd()).collect();
        #[cfg(test)]
        let broken = switch::BREAK_HANDOVER.with(std::cell::Cell::get);
        // SAFETY: the closure runs in the child before `exec` and makes only the async-signal-safe
        // calls of `hand_over`.
        unsafe {
            command.pre_exec(move || {
                #[cfg(test)]
                if broken {
                    return Err(io::Error::from_raw_os_error(libc::EPERM));
                }
                hand_over(&fds)
            })
        };
    }
    let no = |_| failed;
    let mut child = command
        .process_group(0)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(no)?;
    let pid = child.id();
    let written = child
        .stdin
        .take()
        .ok_or(failed)
        .and_then(|mut stdin| stdin.write_all(input).map_err(no));
    let stdout = child.stdout.take().ok_or(failed);
    let (Ok(()), Ok(stdout)) = (written, stdout) else {
        end_group(pid);
        let _ = child.wait();
        return Err(failed);
    };
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut said = Vec::new();
        let read = stdout.take(MAX_SAID).read_to_end(&mut said).map(|_| said);
        let _ = send.send(read);
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < TOOL_LIMIT => {
                std::thread::sleep(Duration::from_millis(20))
            }
            _ => {
                end_group(pid);
                let _ = child.wait();
                return Err(failed);
            }
        }
    };
    match receive.recv_timeout(TOOL_LIMIT.saturating_sub(started.elapsed())) {
        Ok(Ok(said)) => Ok((status.success(), said)),
        Ok(Err(_)) => Err(failed),
        Err(_) => {
            // Something the tool started still holds the pipe, so its group is still there to end.
            end_group(pid);
            Err(failed)
        }
    }
}

/// True when nothing of an earlier run is at this record path, so this run cannot overwrite it.
pub(crate) fn record_is_fresh(record: &str) -> bool {
    [record.to_string(), format!("{record}.salt"), format!("{record}.attest"), format!("{record}.pending"), format!("{record}.salt.pending")]
        .iter()
        .all(|path| matches!(fs::symlink_metadata(path), Err(error) if error.kind() == std::io::ErrorKind::NotFound))
}

/// Whether `receipt` is kind `0`'s for the bound `repo` (`<owner>/<repo>`) and `issue`: exactly
/// `https://github.com/<owner>/<repo>/issues/<issue>#issuecomment-<digits>` or the same with
/// `/pull/`, the owner and repository compared ASCII case-insensitively and the issue exactly
/// (design §2.16 A9).
pub(crate) fn github_receipt(receipt: &str, repo: &str, issue: &str) -> bool {
    let check = || {
        let rest = receipt.strip_prefix("https://github.com/")?;
        let named = rest.get(..repo.len())?.eq_ignore_ascii_case(repo);
        let rest = rest.get(repo.len()..)?;
        let rest = (rest.strip_prefix("/issues/")).or_else(|| rest.strip_prefix("/pull/"))?;
        let id = rest.strip_prefix(issue)?.strip_prefix("#issuecomment-")?;
        Some(named && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
    };
    receipt.len() <= MAX_RECEIPT && check() == Some(true)
}

impl Live {
    pub(crate) fn new(
        attest: Option<Attest>,
        contract: Option<Contract>,
        effect: Option<EffectTool>,
    ) -> Self {
        Self {
            attest,
            asked: 0,
            intent: Vec::new(),
            not_before: None,
            contract,
            effect,
            handed: None,
        }
    }

    /// In engine mode, the model credential and the transport key `ask` is to get, taken from what
    /// the engine handed: both, or neither, so neither can be taken for the other (C9).
    pub(crate) fn handing(mut self, handed: Option<&mut Handed>) -> Self {
        self.handed = handed.map(
            |handed| match (handed.model.take(), handed.transport.take()) {
                (Some(model), Some(transport)) => vec![model, transport],
                _ => Vec::new(),
            },
        );
        self
    }

    /// False when no notary is configured, and so the run must not start.
    pub(crate) fn has_notary(&self) -> bool {
        self.attest.is_some()
    }

    /// Names the run every later attested call is made for, by its intent link's exact bytes, and
    /// the time the log signed for that link. Without that time no call is made.
    pub(crate) fn bind(&mut self, intent: &[u8], signed_time: Option<u64>) {
        self.intent = intent.to_vec();
        self.not_before = signed_time.map(|time| time.saturating_add(PAST_INTENT));
    }

    /// One question on `schema`, one typed answer that names its presentation. Anything else is a
    /// refusal, and a call is never retried: a retry would take the next sequence number.
    pub(crate) fn infer(
        &mut self,
        question: &[u8],
        schema: i32,
    ) -> Result<(i32, String, String, String), Reason> {
        std::str::from_utf8(question).map_err(|_| Reason::ModelRefused)?;
        // At version 5 the tool is given the schema's canonical type, so it sends that template.
        let typed = match &self.contract {
            Some(contract) => {
                let schema = contract.schema(schema).ok_or(Reason::UnknownSchema)?;
                let canonical = contract
                    .canonical_type(schema.id)
                    .and_then(|bytes| String::from_utf8(bytes).ok())
                    .ok_or(Reason::UnknownSchema)?;
                Some((canonical, &schema.answer))
            }
            None => None,
        };
        let attest = self.attest.as_ref().ok_or(Reason::NotaryUnreachable)?;
        if self.asked == 0 {
            wait_until(self.not_before.ok_or(Reason::LedgerFailed)?)?;
            fs::create_dir(&attest.dir).map_err(|_| Reason::ModelUnavailable)?;
        }
        let position = self.asked.to_string();
        let file = format!("{}/{:03}.presentation", attest.dir, self.asked);
        self.asked += 1;
        let mut command = Command::new(&attest.tool);
        command
            .args(["ask", &file, &hex(&self.intent), &position])
            .args(typed.as_ref().map(|(canonical, _)| canonical))
            .envs(attest.settings.iter().map(|(name, value)| (name, value)));
        // In engine mode `ask` finds both keys on its descriptors and is given no path to either.
        if self.handed.is_some() {
            command
                .env_remove("HYALOS_OPERATOR_TRANSPORT_KEY")
                .envs([("HYALOS_MODEL_FD", "3"), ("HYALOS_TRANSPORT_FD", "4")]);
        }
        let handed: Vec<&File> = self.handed.iter().flatten().collect();
        let (succeeded, output) = run_tool(command, question, &handed, Reason::ModelUnavailable)?;
        if !succeeded {
            return Err(refusal(&output));
        }
        let said: Value = serde_json::from_slice(&output).map_err(|_| Reason::ModelRefused)?;
        let label = match typed {
            Some((_, answer)) => typed_label(&said["label"], answer),
            None => said["label"]
                .as_i64()
                .filter(|l| (0..LABELS.len() as i64).contains(l))
                .and_then(|l| i32::try_from(l).ok()),
        }
        .ok_or(Reason::ModelRefused)?;
        let named = |key: &str| said[key].as_str().unwrap_or_default().to_string();
        // An answer counts only with the presentation that attests it.
        let presentation = named("presentation_sha256");
        let kept = fs::read(&file).map_err(|_| Reason::ModelRefused)?;
        if presentation.is_empty() || sha(&kept) != presentation {
            return Err(Reason::ModelRefused);
        }
        Ok((label, named("model"), named("response_id"), presentation))
    }

    /// Performs the guest's one effect through the prepared tool of its kind: the body on its
    /// standard input, the credential on descriptor 3, an empty environment and the binding's
    /// arguments. The credential is dropped once the tool has been waited for. A kind with no tool
    /// prepared, a tool that fails, or a receipt not of the kind's form is `EffectFailed`.
    pub(crate) fn effect(&mut self, kind: i32, body: &[u8]) -> Result<String, Reason> {
        let tool = (self.effect.take())
            .filter(|tool| tool.kind == kind)
            .ok_or(Reason::EffectFailed)?;
        let mut command = Command::new(&tool.program);
        command.args(&tool.args).env_clear();
        let (succeeded, said) = run_tool(command, body, &[&tool.credential], Reason::EffectFailed)?;
        let said = String::from_utf8(said).map_err(|_| Reason::EffectFailed)?;
        let receipt = said.strip_suffix('\n').unwrap_or(&said);
        let holds = match (kind, &tool.args[..]) {
            (hyalos_audit::NOTIFY, [repo, issue]) => github_receipt(receipt, repo, issue),
            // Kind `1`: `discord:` then the message's id, 1 to 20 ASCII digits (design §2.4).
            (hyalos_audit::CHAT, []) => receipt.strip_prefix("discord:").is_some_and(|id| {
                (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit())
            }),
            _ => false,
        };
        (succeeded && holds)
            .then(|| receipt.to_string())
            .ok_or(Reason::EffectFailed)
    }
}

#[cfg(test)]
pub(crate) mod switch {
    thread_local! {
        /// Test-only: the effect tool's `pre_exec` step fails, as a failed `close_range` would (7.1).
        pub(crate) static BREAK_HANDOVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    /// Test-only: a copy of `file`'s descriptor that survives `exec`, as one a careless library
    /// left open would, so 7.1 can show the tool does not get it.
    pub(crate) fn inheritable(file: &std::fs::File) -> std::os::fd::OwnedFd {
        use std::os::fd::{AsRawFd, FromRawFd};
        // SAFETY: `dup` of a descriptor `file` holds open; the result is checked before use.
        let fd = unsafe { libc::dup(file.as_raw_fd()) };
        assert!(fd >= 0);
        // SAFETY: `fd` is a fresh descriptor that nothing else owns or closes.
        unsafe { std::os::fd::OwnedFd::from_raw_fd(fd) }
    }
}

#[cfg(test)]
pub(crate) mod engine_tests {
    //! Slice 5 of `docs/plans/hyalos-kernel-engine`: the built monitor started as the engine starts
    //! it (5.2, 5.4). A stand-in `openssl`, first on its `PATH`, notes what it was given and what
    //! the monitor holds, then fails, so each run stops at the ledger's first use, before the
    //! public log. No run here needs KVM.

    use super::switch::inheritable;
    use std::{
        env, fs,
        os::{
            fd::AsRawFd,
            unix::{fs::PermissionsExt, process::CommandExt},
        },
        path::PathBuf,
        process::{Command, Output, Stdio},
    };

    /// A directory of its own, removed when dropped: `bin` holds the stand-in `openssl`, `ledger`
    /// is the engine's ledger directory (a key file the monitor never reads, and `ledger/`), `run`
    /// is where the monitor starts, and `seen` holds what the stand-in notes.
    pub(crate) struct Engine {
        pub(crate) dir: PathBuf,
    }

    impl Drop for Engine {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    impl Engine {
        pub(crate) fn new(label: &str) -> Self {
            let dir = env::temp_dir().join(format!("hyalos-engine-{label}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            for sub in ["bin", "ledger/ledger", "run", "seen", "home"] {
                fs::create_dir_all(dir.join(sub)).unwrap();
            }
            fs::write(dir.join("ledger/ledger-key.pem"), b"not a key").unwrap();
            let openssl = dir.join("bin/openssl");
            let script = format!(
                "#!/bin/sh\n\
                 printf '%s\\n' \"$@\" >> '{seen}/args'\n\
                 echo $PPID > '{seen}/pid'\n\
                 cut -d' ' -f6 /proc/$PPID/stat > '{seen}/session'\n\
                 ls -l /proc/$PPID/fd > '{seen}/fds'\n\
                 ls -l /proc/$$/fd > '{seen}/own'\n\
                 grep '^flags:' /proc/$PPID/fdinfo/${{HYALOS_MODEL_FD:-0}} > '{seen}/flags'\n\
                 [ -n \"$HYALOS_MODEL_FD\" ] && cat /proc/$PPID/fd/$HYALOS_MODEL_FD > '{seen}/model'\n\
                 exit 1\n",
                seen = dir.join("seen").display()
            );
            fs::write(&openssl, script).unwrap();
            fs::set_permissions(&openssl, fs::Permissions::from_mode(0o755)).unwrap();
            Self { dir }
        }

        /// A private file of the test's own, open.
        pub(crate) fn file(&self, name: &str) -> fs::File {
            let path = self.dir.join(name);
            fs::write(&path, b"made up").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
            fs::File::open(path).unwrap()
        }

        /// The built monitor's stub `live` run on the digest guest, from `run`, with an environment
        /// of only `PATH` (the stand-in's directory first), `HYALOS_LEDGER_DIR` and `vars`, one given
        /// empty being left out; as the leader of a process group of its own when `leader`.
        pub(crate) fn run(&self, vars: &[(&str, String)], leader: bool) -> Output {
            let monitor = env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .join("task-kernel");
            assert!(monitor.exists(), "the monitor is not built");
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
            let inputs = self.dir.join("inputs");
            let framed = crate::inputs::frame(&crate::contract_tests::digest_inputs());
            fs::write(&inputs, framed).unwrap();
            let mut command = Command::new(monitor);
            command
                .arg("live")
                .arg(root.join("guest/digest-v5.wasm"))
                .arg(&inputs)
                .arg(self.dir.join("run/record.json"))
                .args(["stub", "1"])
                .current_dir(self.dir.join("run"))
                .env_clear()
                .env(
                    "PATH",
                    format!("{}:/usr/bin:/bin", self.dir.join("bin").display()),
                )
                .env("HYALOS_LEDGER_DIR", self.dir.join("ledger"))
                .stdin(Stdio::null());
            for (name, value) in vars {
                if value.is_empty() {
                    command.env_remove(name);
                } else {
                    command.env(name, value);
                }
            }
            if leader {
                command.process_group(0);
            }
            command.output().unwrap()
        }

        /// What the stand-in noted in `name`, or nothing.
        pub(crate) fn seen(&self, name: &str) -> String {
            fs::read_to_string(self.dir.join("seen").join(name)).unwrap_or_default()
        }
    }

    /// What the monitor printed on standard error.
    pub(crate) fn refusal(output: &Output) -> String {
        String::from_utf8_lossy(&output.stderr).trim().to_string()
    }

    /// The refusal at the stand-in `openssl`: the run got past every check before the ledger.
    pub(crate) const AT_OPENSSL: &str = "refused: cannot read the operator's public key";

    /// The test switch that leaves the monitor dumpable, so the stand-in can list its descriptors
    /// (#619). Only a build with the `test-switches` feature reads it.
    fn keep_dumpable() -> (&'static str, String) {
        ("HYALOS_TEST_KEEP_DUMPABLE", "1".to_string())
    }

    /// #619: an engine-started run whose contract grants no effect is non-dumpable before it
    /// starts anything, so the stand-in `openssl`, a process of the same user, can neither list
    /// the monitor's descriptors nor read the model credential it was handed. Its positive control:
    /// the same run left dumpable by the test switch, where the stand-in reads both.
    #[test]
    fn issue_619_a_run_that_grants_no_effect_is_non_dumpable_from_its_start() {
        let engine = Engine::new("619");
        let model = inheritable(&engine.file("named-model"));
        let named = ("HYALOS_MODEL_FD", model.as_raw_fd().to_string());
        let output = engine.run(std::slice::from_ref(&named), false);
        assert_eq!(refusal(&output), AT_OPENSSL);
        assert!(!engine.seen("pid").is_empty(), "the stand-in did not run");
        assert_eq!(
            engine.seen("fds"),
            "",
            "the stand-in listed the monitor's descriptors"
        );
        assert_eq!(
            engine.seen("model"),
            "",
            "the stand-in read the model credential"
        );
        if !cfg!(feature = "test-switches") {
            return;
        }
        for name in ["args", "pid", "fds", "model"] {
            let _ = fs::remove_file(engine.dir.join("seen").join(name));
        }
        let output = engine.run(&[named, keep_dumpable()], false);
        drop(model);
        assert_eq!(refusal(&output), AT_OPENSSL);
        assert!(
            engine.seen("fds").contains("named-model"),
            "the probe cannot list"
        );
        assert_eq!(engine.seen("model"), "made up", "the probe cannot read");
    }

    /// 5.2: a descriptor the engine names is close-on-exec in the monitor before it starts
    /// anything, so `openssl` does not inherit it, nor would the machine runner a KVM run starts
    /// later; the monitor still holds it. Only `live.rs` adopts it, and `UNSAFE_FILES` is unchanged
    /// (`cargo xtask hyalos-unsafe`).
    #[test]
    fn engine_5_2_monitor_side_a_named_descriptor_is_close_on_exec_and_openssl_lacks_it() {
        let engine = Engine::new("5-2");
        let named = inheritable(&engine.file("named-model"));
        let vars = [
            ("HYALOS_MODEL_FD", named.as_raw_fd().to_string()),
            keep_dumpable(),
        ];
        let output = engine.run(&vars, false);
        drop(named);
        assert_eq!(refusal(&output), AT_OPENSSL);
        assert!(
            engine.seen("fds").contains("named-model"),
            "the monitor let it go"
        );
        assert!(
            !engine.seen("own").contains("named-model"),
            "openssl inherited it"
        );
        let flags = engine.seen("flags");
        let flags =
            u32::from_str_radix(flags.trim().trim_start_matches("flags:").trim(), 8).unwrap();
        assert_ne!(flags & libc::O_CLOEXEC as u32, 0, "not close-on-exec");
    }

    /// 5.4: in engine mode the monitor leads a session of its own, and holds no descriptor above 2
    /// that no variable names. Started as a process group's leader, which cannot call `setsid`, it
    /// exits 1 before anything else.
    #[test]
    fn engine_5_4_monitor_side_setsid_comes_first_and_unnamed_descriptors_are_closed() {
        let engine = Engine::new("5-4");
        let named = inheritable(&engine.file("named-effect"));
        let stray = inheritable(&engine.file("stray-file"));
        let vars = [
            ("HYALOS_EFFECT_FD", named.as_raw_fd().to_string()),
            keep_dumpable(),
        ];
        let output = engine.run(&vars, false);
        assert_eq!(refusal(&output), AT_OPENSSL);
        let fds = engine.seen("fds");
        assert!(
            fds.contains("named-effect") && !fds.contains("stray-file"),
            "{fds}"
        );
        assert_eq!(
            engine.seen("session"),
            engine.seen("pid"),
            "no session of its own"
        );
        let _ = fs::remove_file(engine.dir.join("seen/args"));
        let output = engine.run(&vars, true);
        drop((named, stray));
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            refusal(&output),
            "refused: the monitor cannot lead a session of its own"
        );
        assert_eq!(
            engine.seen("args"),
            "",
            "the refused monitor started openssl"
        );
    }
}
