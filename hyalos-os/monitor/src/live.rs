//! The real world, held by the monitor: one model provider, reached only through the attestation
//! tool and the customer's notary, and the one effect a contract grants, performed by its kind's
//! tool. This process never holds the model credential, and never reads an effect's credential. It
//! hands the open file to the tool on descriptor 3.

// One of the files allowed `unsafe` (`UNSAFE_FILES` in crates/xtask/src/hyalos.rs, ADR-0133).
#![allow(unsafe_code)]

use crate::{Reason, bindings::EffectTool, sha};
use hyalos_audit::{AnswerType, Contract};
use serde_json::Value;
use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    os::{fd::AsRawFd, unix::process::CommandExt},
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
    pub(crate) fn from_env(record: &str) -> Option<Self> {
        let tool = env::var("HYALOS_ATTEST")
            .ok()
            .filter(|tool| !tool.is_empty())?;
        let settings = NOTARY_SETTINGS
            .iter()
            .map(|name| {
                Some((
                    name.to_string(),
                    env::var(name).ok().filter(|value| !value.is_empty())?,
                ))
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            tool,
            dir: format!("{record}.attest"),
            settings,
        })
    }
}

pub(crate) struct Live {
    /// With no notary configured, every model call is refused.
    attest: Option<Attest>,
    asked: usize,
    /// The run's intent hash, once its intent link is in the public log. Every attested call
    /// names it, with the call's position, inside the attested request.
    intent: String,
    /// The second the first call may start, from the log's signed time for the intent link.
    not_before: Option<u64>,
    /// A version 5 run's contract, input record 0, whose canonical type each question names. `None`
    /// for versions 1 to 4, whose questions are today's template.
    contract: Option<Contract>,
    /// The granted kind's tool and its open credential file, held from the bindings preflight until
    /// the tool has been waited for. `None` when the contract grants no kind.
    effect: Option<EffectTool>,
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
/// open its descriptors through `/proc/<pid>/fd` (design §2.16 A1). `live` calls it before it
/// opens any credential file.
pub(crate) fn not_dumpable() -> Result<(), &'static str> {
    // SAFETY: a plain system call on integers that changes only this process's dumpable flag.
    let set = unsafe { libc::prctl(libc::PR_SET_DUMPABLE, 0 as libc::c_ulong) };
    (set == 0)
        .then_some(())
        .ok_or("the monitor cannot make itself non-dumpable")
}

/// In the effect tool's process, between `fork` and `exec`: no core file, the credential on
/// descriptor 3 and nothing else open above it (design §2.16 A3, A13). An `Err` stops the spawn,
/// so nothing runs.
fn hand_over(fd: i32) -> io::Result<()> {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: async-signal-safe system calls on integers and a local `rlimit`. `dup2` copies the
    // credential onto descriptor 3, or `fcntl` clears its close-on-exec flag when it is already 3.
    let done = unsafe {
        libc::setrlimit(libc::RLIMIT_CORE, &none) == 0
            && if fd == 3 {
                libc::fcntl(3, libc::F_SETFD, 0) == 0
            } else {
                libc::dup2(fd, 3) == 3
            }
            && libc::syscall(libc::SYS_close_range, 4u32, u32::MAX, 0u32) == 0
    };
    if done {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Runs a tool on one input. A file `handed` becomes the tool's descriptor 3: an effect's
/// credential. `Err(failed)` when the tool could not be run, or when it or anything it started
/// still holds its output at the limit.
fn run_tool(
    mut command: Command,
    input: &[u8],
    handed: Option<&File>,
    failed: Reason,
) -> Result<(bool, Vec<u8>), Reason> {
    if let Some(fd) = handed.map(File::as_raw_fd) {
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
                hand_over(fd)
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
            intent: String::new(),
            not_before: None,
            contract,
            effect,
        }
    }

    /// False when no notary is configured, and so the run must not start.
    pub(crate) fn has_notary(&self) -> bool {
        self.attest.is_some()
    }

    /// Names the run every later attested call is made for, and the time the log signed for its
    /// intent link. Without that time no call is made.
    pub(crate) fn bind(&mut self, intent: &str, signed_time: Option<u64>) {
        self.intent = intent.to_string();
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
            .args(["ask", &file, &self.intent, &position])
            .args(typed.as_ref().map(|(canonical, _)| canonical))
            .envs(attest.settings.iter().map(|(name, value)| (name, value)));
        let (succeeded, output) = run_tool(command, question, None, Reason::ModelUnavailable)?;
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
        let (succeeded, said) =
            run_tool(command, body, Some(&tool.credential), Reason::EffectFailed)?;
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
