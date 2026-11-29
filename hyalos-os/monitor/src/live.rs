//! The real world, held by the monitor: one model provider, reached only through the attestation
//! tool and the customer's notary, and one notification channel. This process never holds the
//! model credential. Only the tool reads it.

// One of the files allowed `unsafe` (`UNSAFE_FILES` in crates/xtask/src/hyalos.rs, ADR-0133).
#![allow(unsafe_code)]

use crate::{Reason, sha};
use hyalos_audit::{AnswerType, Contract};
use serde_json::Value;
use std::{
    env, fs,
    io::{Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const LABELS: [&str; 4] = ["bug", "feature", "security", "other"];
const FENCE: &str = "~~~~";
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
    repo: String,
    issue: u64,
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
    /// Test-only: the program a notification is posted with in place of `gh`, so a live test
    /// reaches the effect without changing its process's `PATH`.
    #[cfg(test)]
    pub(crate) notify_program: Option<std::path::PathBuf>,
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

/// Runs the tool on one question. `Err` when it could not be run, or when it or anything it
/// started still holds its output at the limit.
fn run_tool(mut command: Command, question: &[u8]) -> Result<(bool, Vec<u8>), Reason> {
    let no = |_| Reason::ModelUnavailable;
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
        .ok_or(Reason::ModelUnavailable)
        .and_then(|mut stdin| stdin.write_all(question).map_err(no));
    let stdout = child.stdout.take().ok_or(Reason::ModelUnavailable);
    let (Ok(()), Ok(stdout)) = (written, stdout) else {
        end_group(pid);
        let _ = child.wait();
        return Err(Reason::ModelUnavailable);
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
                return Err(Reason::ModelUnavailable);
            }
        }
    };
    match receive.recv_timeout(TOOL_LIMIT.saturating_sub(started.elapsed())) {
        Ok(Ok(said)) => Ok((status.success(), said)),
        Ok(Err(_)) => Err(Reason::ModelUnavailable),
        Err(_) => {
            // Something the tool started still holds the pipe, so its group is still there to end.
            end_group(pid);
            Err(Reason::ModelUnavailable)
        }
    }
}

/// True when nothing of an earlier run is at this record path, so this run cannot overwrite it.
pub(crate) fn record_is_fresh(record: &str) -> bool {
    [record.to_string(), format!("{record}.salt"), format!("{record}.attest"), format!("{record}.pending"), format!("{record}.salt.pending")]
        .iter()
        .all(|path| matches!(fs::symlink_metadata(path), Err(error) if error.kind() == std::io::ErrorKind::NotFound))
}

impl Live {
    pub(crate) fn new(
        repo: &str,
        issue: u64,
        attest: Option<Attest>,
        contract: Option<Contract>,
    ) -> Option<Self> {
        let repo_ok = repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b));
        repo_ok.then(|| Self {
            repo: repo.to_string(),
            issue,
            attest,
            asked: 0,
            intent: String::new(),
            not_before: None,
            contract,
            #[cfg(test)]
            notify_program: None,
        })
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
        let (succeeded, output) = run_tool(command, question)?;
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

    /// Posts the digest as one issue comment, inside a fixed template the task cannot change. The
    /// body sits in a code block, so nothing in it can mention a user or render as a link.
    pub(crate) fn notify(&self, body: &[u8]) -> Result<String, Reason> {
        let text = std::str::from_utf8(body).map_err(|_| Reason::EffectFailed)?;
        if text.contains(FENCE) {
            return Err(Reason::EffectFailed);
        }
        let comment = format!(
            "Digest sent by one bounded task on the hyalOS kernel spike.\n\n{FENCE}text\n{text}\n{FENCE}\n"
        );
        #[cfg(test)]
        let program = self
            .notify_program
            .clone()
            .unwrap_or_else(|| std::path::PathBuf::from("gh"));
        #[cfg(not(test))]
        let program = "gh";
        let mut child = Command::new(program)
            .args([
                "issue",
                "comment",
                &self.issue.to_string(),
                "--repo",
                &self.repo,
                "--body-file",
                "-",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| Reason::EffectFailed)?;
        child
            .stdin
            .take()
            .ok_or(Reason::EffectFailed)?
            .write_all(comment.as_bytes())
            .map_err(|_| Reason::EffectFailed)?;
        let output = child.wait_with_output().map_err(|_| Reason::EffectFailed)?;
        let url = String::from_utf8_lossy(&output.stdout).trim().to_string();
        (output.status.success() && url.starts_with("https://github.com/"))
            .then_some(url)
            .ok_or(Reason::EffectFailed)
    }
}
