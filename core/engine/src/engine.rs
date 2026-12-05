//! The engine's loop over the log: submit an event, append it, project it (ADR-0003, ADR-0019).

use std::fmt;
use std::path::Path;

use hyalos_log::{
    Anchor, CompactError, Head, Log, LogError, LogKey, NewEvent, PublicKey, StoredEvent,
    VerifyError, read_verified,
};
use hyalos_policy::{
    Action, GateRequest, JobFacts, LoadError, Outcome, Policies, PolicyRequest, TargetFacts,
};
use hyalos_types::event::SCHEMA;
use hyalos_types::snapshot::{STATE_VERSION, StateImage};
use hyalos_types::{
    AgentId, AgentName, Answer, Attestation, CommitSha, CredentialTier, Digest, Event, EventError,
    Grant, HoldId, InstallPolicy, JobId, JobOutcome, MergeMethod, OperatorKey, OperatorPublic,
    Origin, PluginName, PluginSource, ReasonCode, Resolution, Schema, Signed, SubstrateName,
    TaskId, Timestamp, Writers,
};

use crate::state::{Pruned, RuleViolation, State};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("{0}")]
    Log(LogError),
    /// The existing log does not verify against the engine's key, so it is not loaded.
    #[error("the event log failed verification: {0}")]
    Verify(VerifyError),
    /// A stored event could not be read back.
    #[error("event {seq}: {error}")]
    Event { seq: u64, error: EventError },
    /// The schema table the engine was given is inconsistent (ADR-0023).
    #[error("the event schema table is not valid: {0}")]
    Schema(String),
    /// An event was refused because it is not legal for the current state.
    #[error("refused: {0}")]
    Rule(RuleViolation),
    /// A stored event is not legal for the state before it. The log is damaged or was written by a
    /// buggy engine.
    #[error("event {seq} is not legal where it sits in the log: {violation}")]
    Replay { seq: u64, violation: RuleViolation },
    /// The log's latest snapshot could not be used as the state to start from (ADR-0026).
    #[error("the log's snapshot cannot be used: {0}")]
    Snapshot(String),
    /// A policy document was refused before anything was written: it is not valid Cedar, or it does
    /// not match the shipped schema (ADR-0008, ADR-0034).
    #[error("{0}")]
    Policy(LoadError),
    /// The log was not compacted. It is as it was.
    #[error("{0}")]
    Compact(CompactError<String>),
    /// An event was appended but could not be projected. This cannot happen, since it was checked
    /// first. The engine stops accepting events rather than continue with state it cannot trust.
    #[error("the engine's state no longer matches its log; restart it")]
    Poisoned,
    /// A human decision needs the operator's signature, and this engine was not given the operator's
    /// key (ADR-0070). Nothing was written.
    #[error("a human decision must be signed with the operator's key, and none was given")]
    NoOperatorKey,
}

impl From<LogError> for EngineError {
    fn from(e: LogError) -> Self {
        EngineError::Log(e)
    }
}

/// Rebuilds the state from stored events. The same events always give an equal state.
pub fn replay(events: &[StoredEvent]) -> Result<State, EngineError> {
    replay_with(&SCHEMA, events)
}

/// [`replay`] under another schema: events written at an older version are upcast as they are read
/// (ADR-0023).
pub fn replay_with(schema: &Schema, events: &[StoredEvent]) -> Result<State, EngineError> {
    replay_from(schema, State::default(), events)
}

/// Carries on from `state`, which is the state a snapshot stood for, through the events that follow
/// it (ADR-0026). With the empty state it is a replay from the beginning.
pub fn replay_from(
    schema: &Schema,
    mut state: State,
    events: &[StoredEvent],
) -> Result<State, EngineError> {
    for e in events {
        let event = Event::decode_with(schema, &e.kind, e.schema_version, &e.payload)
            .map_err(|error| EngineError::Event { seq: e.seq, error })?;
        state
            .apply_written(e.seq, e.at, e.origin, e.schema_version, &event)
            .map_err(|violation| EngineError::Replay {
                seq: e.seq,
                violation,
            })?;
    }
    if let Some(job) = state.unfinished_hold() {
        return Err(EngineError::Replay {
            seq: state.last_seq(),
            violation: RuleViolation::UnfinishedHold(job),
        });
    }
    Ok(state)
}

/// The state a snapshot stood for.
fn state_of(anchor: &Anchor) -> Result<State, String> {
    let image =
        StateImage::decode(anchor.state_version, &anchor.state).map_err(|e| e.to_string())?;
    if image.last_seq != anchor.seq {
        return Err(format!(
            "it stands for event {} but its state ends at event {}",
            anchor.seq, image.last_seq
        ));
    }
    State::from_image(image)
}

/// The log's state: its latest snapshot, if it has one, then the events that follow.
fn restored_state(schema: &Schema, log: &Log) -> Result<State, EngineError> {
    state_from(schema, log.latest_anchor()?.as_ref(), &log.events()?)
}

/// The state a snapshot stood for, if there is one, carried on through `events`.
pub(crate) fn state_from(
    schema: &Schema,
    anchor: Option<&Anchor>,
    events: &[StoredEvent],
) -> Result<State, EngineError> {
    let base = match anchor {
        Some(anchor) => state_of(anchor).map_err(EngineError::Snapshot)?,
        None => State::default(),
    };
    replay_from(schema, base, events)
}

/// The state of the log at `path`, after checking it against the engine's public key: its latest
/// snapshot, then the events that follow. It needs no secret, so the MCP server reads tasks with it
/// while `hyalos run` writes (ADR-0067).
pub fn read_state(path: &std::path::Path, key: &PublicKey) -> Result<State, EngineError> {
    let contents = read_verified(path, key).map_err(EngineError::Verify)?;
    state_from(&SCHEMA, contents.anchor.as_ref(), &contents.events)
}

/// Every archive the log at `path` records as pruned (ADR-0026), after checking the log against the
/// engine's public key. It needs no secret, so an operator or auditor can ask. Records from before
/// the latest snapshot are in the snapshot, so compacting does not lose them.
///
/// It reads only those records. It does not replay the log, so it works on a log whose other events
/// this build could not rebuild a state from, which is the case `hyalos log verify` exists for.
pub fn pruned_archives(
    path: &std::path::Path,
    key: &PublicKey,
) -> Result<Vec<Pruned>, EngineError> {
    let contents = read_verified(path, key).map_err(EngineError::Verify)?;
    let mut out = Vec::new();
    if let Some(anchor) = &contents.anchor {
        let image = StateImage::decode(anchor.state_version, &anchor.state)
            .map_err(|e| EngineError::Snapshot(e.to_string()))?;
        out.extend(image.pruned);
    }
    for e in contents
        .events
        .iter()
        .filter(|e| e.kind == "archive.pruned")
    {
        let event = Event::decode(&e.kind, e.schema_version, &e.payload)
            .map_err(|error| EngineError::Event { seq: e.seq, error })?;
        if let Event::ArchivePruned {
            last_seq,
            last_hash,
        } = event
        {
            out.push(Pruned {
                seq: e.seq,
                at: e.at,
                last_seq,
                last_hash,
            });
        }
    }
    Ok(out)
}

/// What a compaction did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Compaction {
    /// The last event moved to the archive, which the new snapshot stands for.
    pub head: Head,
    /// How many events were moved.
    pub events: u64,
}

/// What the engine decided about a gate's outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ruling {
    /// The request may go ahead.
    Proceed,
    /// This request is refused; the job carries on.
    Refused,
    /// The job has ended held and this hold is the open decision (ADR-0009).
    Held(HoldId),
}

/// What happened when a held gate was asked again (ADR-0025).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reevaluation {
    /// The gate answered allow in time, and the hold is released.
    Released(Head),
    /// The gate refused. That is recorded as a fact (`hold.refused`); the hold is still open and the
    /// task is still held, and only a decision or a later allow changes that (ADR-0029).
    Refused(Head),
    /// The gate did not answer allow in time (unknown, a timeout or a late allow). Nothing was written
    /// and the task is still held.
    StillHeld,
}

/// The approved operator policy cannot be loaded now. Nothing is allowed on its account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyUnavailable {
    /// The event that approved the document, if there is one.
    pub since: Option<u64>,
    pub error: LoadError,
}

impl fmt::Display for PolicyUnavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.since {
            Some(seq) => write!(
                f,
                "the operator policy approved at event {seq} cannot be used, so requests that depend on it are held until a replacement is approved: {}",
                self.error
            ),
            None => write!(f, "the shipped policy cannot be used: {}", self.error),
        }
    }
}

impl std::error::Error for PolicyUnavailable {}

/// Who decided a hold at the tier of its action (ADR-0012). A fresh allow from the gate is not a
/// decision; it goes through [`Engine::reevaluate_hold`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decider {
    Policy,
    Verifier,
    Human,
}

impl Decider {
    fn resolution(self) -> Resolution {
        match self {
            Decider::Policy => Resolution::Policy,
            Decider::Verifier => Resolution::Verifier,
            Decider::Human => Resolution::Human,
        }
    }
}

/// The refusal for an event that only a dedicated engine call may write, if `origin` could otherwise
/// have submitted it. An origin that may not send the kind at all is told that instead, by the state.
fn through_the_api(origin: Origin, event: &Event) -> Option<RuleViolation> {
    if !event.may_come_from(origin) {
        return None;
    }
    match event {
        Event::HoldResolved { .. } => Some(RuleViolation::ResolveThroughTheEngineApi),
        Event::TaskCancelled { .. }
        | Event::HoldRefused { .. }
        | Event::PolicyApproved { .. }
        | Event::HandleReleased { .. }
        | Event::AgentIssued { .. }
        | Event::AgentRevoked { .. }
        | Event::MergeApproved { .. }
        | Event::PluginInstalled { .. }
        | Event::PluginPolicySet { .. }
        | Event::ProgramDecided { .. }
        | Event::RecordLinked { .. } => {
            Some(RuleViolation::ThroughTheEngineApi { kind: event.kind() })
        }
        _ => None,
    }
}

/// The record a hyalOS job's monitor wrote, as [`Engine::end_os_job`] links it (ADR-0148).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLink {
    /// The hyalOS task identity, not the v1 task.
    pub task: Digest,
    pub program: Digest,
    /// The SHA-256 of the record file.
    pub record: Digest,
    /// The monitor's exit as a code: `os.ok`, `os.monitor_failed` or `os.monitor_signalled`.
    pub outcome: ReasonCode,
}

/// Whether a hyalOS program may run, as [`Engine::admit_program`] answers (ADR-0149).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    /// The operator's decision on the program stands, and the policy allows it and each kind.
    Admitted,
    /// No operator decision on the program stands, so it waits for the operator.
    Unsigned,
    /// The policy forbids it (`os.policy_forbids`) or cannot answer (`os.policy_unavailable`).
    Forbidden(ReasonCode),
}

/// The log together with the state projected from it.
#[derive(Debug)]
pub struct Engine {
    log: Log,
    state: State,
    /// The last event `state` includes. Another process may append after it; the engine reads those
    /// events before it checks one of its own (ADR-0069).
    known: Option<Head>,
    schema: &'static Schema,
    poisoned: bool,
    /// Stamp each write no earlier than the last event caught up to (ADR-0069).
    forward: bool,
    /// The operator's key, given only to a command the operator runs (ADR-0070).
    operator: Option<OperatorKey>,
}

/// How many times a write is checked again after another process appended first.
const WRITE_ATTEMPTS: usize = 8;

impl Engine {
    /// Opens the log at `path` (creating it if it is new) and rebuilds the state from it. An existing
    /// log is verified against `key` before it is read, which costs a pass over every event.
    pub fn open(path: &Path, key: LogKey) -> Result<Self, EngineError> {
        Self::open_with(path, key, &SCHEMA)
    }

    /// [`Engine::open`] under another event schema, so a future version can be run against a log a
    /// past one wrote (ADR-0023). Old events are upcast in memory; the log is not rewritten, and new
    /// events are written at `schema.current`. The table is checked first.
    pub fn open_with(
        path: &Path,
        key: LogKey,
        schema: &'static Schema,
    ) -> Result<Self, EngineError> {
        schema.validate().map_err(EngineError::Schema)?;
        // No "does it exist?" test before opening: that would leave a gap in which the file could
        // appear and be opened unverified. Open (creating it if it is new), then verify that same
        // open file, not the path again. A log that is new and empty verifies trivially.
        let public = key.public();
        let log = Log::open(path, key)?;
        log.verify(&public).map_err(EngineError::Verify)?;
        let state = restored_state(schema, &log)?;
        // Where the state ends, not where the log ends now: another process may have appended since
        // it was read, and the first write reads those events (ADR-0069).
        let known = log.head_at(state.last_seq())?;
        Ok(Self {
            log,
            state,
            known,
            schema,
            poisoned: false,
            forward: false,
            operator: None,
        })
    }

    /// Gives this engine the operator's key, with which it signs each human decision it writes
    /// (ADR-0070). Only a command the operator runs, after the passphrase, has it; without it a human
    /// decision is refused with nothing written.
    pub fn with_operator(mut self, key: OperatorKey) -> Self {
        self.operator = Some(key);
        self
    }

    /// The public half of the operator's key this engine was given, if any.
    pub fn operator(&self) -> Option<OperatorPublic> {
        self.operator.as_ref().map(OperatorKey::public)
    }

    /// `event` with the operator's signature if it is a human decision: over the event, this log's
    /// key and the last event the engine has read, so it holds for this place in this log only.
    fn sign(&self, event: &Event) -> Result<Event, EngineError> {
        if event.decided_by() != Some(Resolution::Human) || event.signed() != Some(&Signed::None) {
            return Ok(event.clone());
        }
        let key = self.operator.as_ref().ok_or(EngineError::NoOperatorKey)?;
        let bytes = event
            .approval_bytes()
            .map_err(|error| EngineError::Event { seq: 0, error })?;
        let (after, hash) = self.known.map_or((0, [0; 32]), |h| (h.seq, h.hash));
        let approval = key.approve(
            self.log.public_key().as_bytes(),
            after,
            Digest::from_bytes(hash),
            &bytes,
        );
        Ok(event.clone().with_signed(Signed::Operator(approval)))
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Where the latest snapshot stands, if the log was ever compacted: the events up to and including
    /// this one are in archives, and the log holds the ones after it.
    pub fn snapshot_head(&self) -> Result<Option<Head>, EngineError> {
        Ok(self.log.latest_anchor()?.map(|a| a.head()))
    }

    /// Moves every event to a new archive file and replaces them in the log with a signed snapshot of
    /// the state (ADR-0026). The archive is a verified copy of the whole log; `archive` must not exist.
    /// Nothing is deleted: the events are in the archive, and the chain carries on from the snapshot
    /// with every hash unchanged.
    ///
    /// The snapshot is only taken if the log, replayed, gives exactly this engine's state, and once it
    /// is written the log is verified and the state rebuilt from the snapshot is compared with the live
    /// one. Either failing is an error, not a log that quietly differs. `at` is when this is done and
    /// may not be before the last event.
    pub fn compact(&mut self, at: Timestamp, archive: &Path) -> Result<Compaction, EngineError> {
        if self.poisoned {
            return Err(EngineError::Poisoned);
        }
        self.catch_up()?;
        if let Some(previous) = self.state.last_at()
            && at < previous
        {
            return Err(EngineError::Rule(RuleViolation::TimeWentBackwards {
                previous,
                at,
            }));
        }
        let archived = self
            .log
            .archive(archive)
            .map_err(|e| EngineError::Compact(e.map_snapshot(|never| match never {})))?;
        let (schema, live) = (self.schema, &self.state);
        let mut moved = 0u64;
        self.log
            .compact(archived, at, |prior, events| {
                moved = events.len() as u64;
                let base = match prior {
                    Some(anchor) => state_of(anchor)?,
                    None => State::default(),
                };
                let replayed = replay_from(schema, base, events)
                    .map_err(|e| format!("the log does not replay: {e}"))?;
                if &replayed != live {
                    return Err(
                        "the engine's state is not what its log replays to, so it will not be snapshotted"
                            .to_string(),
                    );
                }
                let image = replayed
                    .to_image()
                    .map_err(|job| format!("job {job}'s unknown answer has no hold yet"))?;
                let bytes = image.encode().map_err(|e| e.to_string())?;
                Ok((STATE_VERSION, bytes))
            })
            .map_err(EngineError::Compact)?;

        // The compaction has happened. Prove the log still verifies and still means the same thing,
        // and stop if it does not: the archive holds every event, so nothing is lost.
        self.log
            .verify(&self.log.public_key())
            .map_err(EngineError::Verify)?;
        if restored_state(self.schema, &self.log)? != self.state {
            self.poisoned = true;
            return Err(EngineError::Snapshot(
                "the state rebuilt from the new snapshot differs from the live state; restart the engine and restore from the archive".into(),
            ));
        }
        Ok(Compaction {
            head: archived,
            events: moved,
        })
    }

    pub fn head(&self) -> Result<Option<Head>, EngineError> {
        Ok(self.log.head()?)
    }

    /// Records that the archive ending at `archive` is being deleted from the machine (ADR-0026). It
    /// is written before the file is removed, so a crash leaves a record and a file that can be
    /// removed again, never a missing archive with no record. `archive` must be where a snapshot of
    /// this log stands, so the record cannot be about some other log's file. Recording the same
    /// archive twice is refused; [`Engine::is_pruned`] says whether it was.
    pub fn record_prune(&mut self, at: Timestamp, archive: Head) -> Result<Head, EngineError> {
        if !self.log.has_anchor(archive)? {
            return Err(EngineError::Rule(RuleViolation::NotASnapshotOfThisLog {
                last_seq: archive.seq,
            }));
        }
        self.submit(
            at,
            Origin::Engine,
            Event::ArchivePruned {
                last_seq: archive.seq,
                last_hash: Digest::from_bytes(archive.hash),
            },
        )
    }

    /// Whether the archive ending at `archive` is already recorded as pruned.
    pub fn is_pruned(&self, archive: Head) -> bool {
        self.state
            .is_pruned(archive.seq, &Digest::from_bytes(archive.hash))
    }

    /// Checks `event` against the state, appends it, then projects it. An illegal event is refused
    /// before anything is written, so the log never holds an event that replay would reject.
    pub fn submit(
        &mut self,
        at: Timestamp,
        origin: Origin,
        event: Event,
    ) -> Result<Head, EngineError> {
        // A broker is told it may not send this at all (ADR-0024) before anyone is told about the API.
        if let Some(violation) = through_the_api(origin, &event) {
            return Err(EngineError::Rule(violation));
        }
        self.submit_checked(at, origin, event)
    }

    /// [`Engine::submit`] without the refusal of `hold.resolved`, for the two methods that justify one.
    fn submit_checked(
        &mut self,
        at: Timestamp,
        origin: Origin,
        event: Event,
    ) -> Result<Head, EngineError> {
        if self.poisoned {
            return Err(EngineError::Poisoned);
        }
        if matches!(
            event,
            Event::GateAnswered {
                answer: Answer::Unknown,
                ..
            }
        ) {
            return Err(EngineError::Rule(RuleViolation::UnknownNeedsHold));
        }
        for _ in 0..WRITE_ATTEMPTS {
            self.catch_up()?;
            // Signed after catching up, so the approval names the last event this engine has read.
            let event = self.sign(&event)?;
            let payload = event
                .encode()
                .map_err(|error| EngineError::Event { seq: 0, error })?;
            let at = self.stamp(at);
            self.state
                .check_stamped(at, origin, &event)
                .map_err(EngineError::Rule)?;
            // Replay lets a human decision from before signatures existed through; the engine never
            // writes one.
            if event.signed() == Some(&Signed::Unrecorded) {
                return Err(EngineError::Rule(RuleViolation::HumanDecisionUnsigned));
            }
            let new = NewEvent {
                at,
                origin,
                kind: event.kind(),
                schema_version: self.schema.current,
                payload: &payload,
            };
            let head = match self.log.append_all_after(self.known, &[new]) {
                Err(LogError::Moved) => continue,
                other => other?,
            };
            if self
                .state
                .apply_written(head.seq, at, origin, self.schema.current, &event)
                .is_err()
            {
                self.poisoned = true;
                return Err(EngineError::Poisoned);
            }
            self.known = Some(head);
            return Ok(head);
        }
        Err(EngineError::Log(LogError::Moved))
    }

    /// From now on, stamps each write at the later of the time given and the last event's, read after
    /// catching up with the other writers (ADR-0069). A process whose clock is its own, such as a run,
    /// otherwise has its write refused as `TimeWentBackwards` whenever another process wrote a moment
    /// later in between. Off by default, so a caller that means its time is told when it is not.
    pub fn stamp_forward(&mut self) {
        self.forward = true;
    }

    fn stamp(&self, at: Timestamp) -> Timestamp {
        match (self.forward, self.state.last_at()) {
            (true, Some(last)) => at.max(last),
            _ => at,
        }
    }

    /// Reads and projects what other processes appended since this engine last looked, each event
    /// checked as replay checks it (ADR-0069). The state is unchanged if any of it does not check out,
    /// and the engine then accepts nothing more. A run waiting for the operator's decision, which
    /// another process writes, calls it to see that decision (ADR-0078).
    pub fn catch_up(&mut self) -> Result<(), EngineError> {
        let (events, head) = match self.log.events_after(self.known) {
            Ok(read) => read,
            Err(e) => {
                self.poisoned = true;
                return Err(e.into());
            }
        };
        if events.is_empty() {
            return Ok(());
        }
        match replay_from(self.schema, self.state.clone(), &events) {
            Ok(state) => {
                self.state = state;
                self.known = head;
                Ok(())
            }
            Err(e) => {
                self.poisoned = true;
                Err(e)
            }
        }
    }
    /// Checks a sequence of events against the state, one after another, then writes all of them in
    /// one transaction: every event is written or none is. The sequence must leave nothing owed, so an
    /// unknown answer is accepted only together with its job ending and its hold.
    pub fn submit_all(
        &mut self,
        at: Timestamp,
        events: &[(Origin, Event)],
    ) -> Result<Head, EngineError> {
        if let Some(violation) = events.iter().find_map(|(o, e)| through_the_api(*o, e)) {
            return Err(EngineError::Rule(violation));
        }
        self.write_retrying(at, |_| events.to_vec())
    }

    /// [`Engine::submit_all`] without the refusal of the kinds only an engine call writes, for the
    /// calls that write them. `events` builds the sequence from the state as caught up, on each
    /// attempt, so an event may name the sequence number another in the same write will have.
    fn write_retrying(
        &mut self,
        at: Timestamp,
        events: impl Fn(&State) -> Vec<(Origin, Event)>,
    ) -> Result<Head, EngineError> {
        if self.poisoned {
            return Err(EngineError::Poisoned);
        }
        for _ in 0..WRITE_ATTEMPTS {
            self.catch_up()?;
            let events = events(&self.state);
            match self.write_all(self.stamp(at), &events) {
                Err(EngineError::Log(LogError::Moved)) => continue,
                written => return written,
            }
        }
        Err(EngineError::Log(LogError::Moved))
    }

    /// One attempt at [`Engine::submit_all`] against the state as this engine knows it.
    fn write_all(
        &mut self,
        at: Timestamp,
        events: &[(Origin, Event)],
    ) -> Result<Head, EngineError> {
        // Checked on a copy, so a sequence that fails half way leaves the real state untouched.
        let mut next = self.state.clone();
        for (origin, event) in events {
            let seq = next.last_seq() + 1;
            next.apply_written(seq, at, *origin, self.schema.current, event)
                .map_err(EngineError::Rule)?;
        }
        if next.awaiting_hold() {
            return Err(EngineError::Rule(RuleViolation::UnknownNeedsHold));
        }
        let payloads = events
            .iter()
            .map(|(_, e)| e.encode())
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| EngineError::Event { seq: 0, error })?;
        let batch: Vec<NewEvent<'_>> = events
            .iter()
            .zip(&payloads)
            .map(|((origin, e), payload)| NewEvent {
                at,
                origin: *origin,
                kind: e.kind(),
                schema_version: self.schema.current,
                payload,
            })
            .collect();
        let head = self.log.append_all_after(self.known, &batch)?;
        if head.seq != next.last_seq() {
            self.poisoned = true;
            return Err(EngineError::Poisoned);
        }
        self.state = next;
        self.known = Some(head);
        Ok(head)
    }

    /// Records a gate's outcome for a running job and says what happens next (ADR-0009, ADR-0020).
    /// An allow or deny is one event. A hold is three, written together: the unknown answer, the job
    /// ending held, and the hold opening. So no crash can leave a task that looks open after a gate
    /// failed to say yes.
    pub fn rule_gate(
        &mut self,
        at: Timestamp,
        origin: Origin,
        job: JobId,
        request: &GateRequest,
        outcome: Outcome,
    ) -> Result<Ruling, EngineError> {
        let task = self
            .state
            .jobs()
            .get(&job)
            .map(|j| j.task)
            .ok_or(EngineError::Rule(RuleViolation::UnknownJob(job)))?;
        let answered = |answer, reason| Event::GateAnswered {
            job,
            gate: request.gate,
            inputs: request.inputs,
            answer,
            reason,
        };
        match outcome {
            Outcome::Proceed { reason } => {
                self.submit(at, origin, answered(Answer::Allow, reason))?;
                Ok(Ruling::Proceed)
            }
            Outcome::Refuse { reason } => {
                self.submit(at, origin, answered(Answer::Deny, reason))?;
                Ok(Ruling::Refused)
            }
            Outcome::Hold { reason, why } => {
                // The gate's answer is recorded as the origin that gave it. Ending the job and opening
                // the hold are the engine's own decisions, so they are recorded as the engine's.
                let head = self.submit_all(
                    at,
                    &[
                        (origin, answered(Answer::Unknown, reason.clone())),
                        (
                            Origin::Engine,
                            // The job ends for the reason the gate held it.
                            Event::JobEnded {
                                job,
                                outcome: hyalos_types::JobOutcome::Held,
                                reason,
                            },
                        ),
                        (
                            Origin::Engine,
                            Event::HoldOpened {
                                task,
                                gate: request.gate,
                                inputs: request.inputs,
                                reason: why,
                                stakes: request.stakes,
                            },
                        ),
                    ],
                )?;
                Ok(Ruling::Held(HoldId::from_seq(head.seq)))
            }
        }
    }
    /// Asks a held gate again. `outcome` is what [`hyalos_policy::ask`] returned for `request`, which
    /// must be the gate and inputs the hold holds. Only an on-time allow releases the hold, recorded
    /// as resolved by re-evaluation with the gate's reason. Unknown, a timeout and a refusal leave it
    /// open and write nothing (ADR-0009, ADR-0025). A hold whose stakes need a decision cannot be
    /// released this way and is refused.
    pub fn reevaluate_hold(
        &mut self,
        at: Timestamp,
        hold: HoldId,
        request: &GateRequest,
        outcome: Outcome,
    ) -> Result<Reevaluation, EngineError> {
        let held = self.open_hold(hold)?;
        if held.gate != request.gate || held.inputs != request.inputs {
            return Err(EngineError::Rule(RuleViolation::ReevaluatedAnotherRequest(
                hold,
            )));
        }
        match outcome {
            Outcome::Proceed { reason } => {
                let head = self.submit_checked(
                    at,
                    Origin::Engine,
                    Event::HoldResolved {
                        hold,
                        by: Resolution::Reevaluated,
                        reason,
                        signed: Signed::None,
                    },
                )?;
                Ok(Reevaluation::Released(head))
            }
            // A refusal is evidence that the action is refused now. It is recorded, and it releases
            // nothing and ends nothing: only a decision does the second, and only an allow the first.
            Outcome::Refuse { reason } => {
                let head =
                    self.submit_checked(at, Origin::Engine, Event::HoldRefused { hold, reason })?;
                Ok(Reevaluation::Refused(head))
            }
            Outcome::Hold { .. } => Ok(Reevaluation::StillHeld),
        }
    }

    /// Ends a held task by a recorded decision (ADR-0029): afterwards it has no open holds, nothing can
    /// start on it, and a later allow from the gate releases nothing. The decider must be allowed at
    /// the stakes of every hold the task has open, and the task must be held; otherwise it is refused
    /// and nothing is written. `reason` is a short code, never free text.
    pub fn cancel_task(
        &mut self,
        at: Timestamp,
        task: TaskId,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::TaskCancelled {
                task,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Records a decision by the tier of the held action: policy for a routine hold, the verifier
    /// agent for an escalated one, a human for an irreversible one or one touching credentials,
    /// policy, publishing or a capability grant (ADR-0012, ADR-0025). A decider not allowed at the
    /// hold's stakes is refused and nothing is written. `reason` is a short code, never free text.
    pub fn decide_hold(
        &mut self,
        at: Timestamp,
        hold: HoldId,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::HoldResolved {
                hold,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Whether `document` could be approved as the operator's policy: valid Cedar that matches the
    /// shipped schema. Ask this before asking a human to approve, so a policy that fails is rejected
    /// first (ADR-0008). It writes nothing.
    pub fn check_policy(document: &str) -> Result<(), LoadError> {
        Policies::load(document).map(|_| ())
    }

    /// Records a human's approval of `document` as the operator's policy, which from this event on is
    /// the policy in force (ADR-0003, ADR-0034). The document is checked again here, whatever was
    /// checked before, and one that fails is refused with nothing written. A policy change is
    /// irreversible and touches policy, so any decider but a human is refused (ADR-0012). `reason` is
    /// a short code, never free text.
    pub fn approve_policy(
        &mut self,
        at: Timestamp,
        document: &str,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        Self::check_policy(document).map_err(EngineError::Policy)?;
        self.submit_checked(
            at,
            Origin::Engine,
            Event::PolicyApproved {
                document: document.to_string(),
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Records a human issuing a credential to a driving agent (ADR-0010, ADR-0068). `credential` is
    /// the SHA-256 of the secret the caller drew and gives the agent; the secret never reaches the
    /// log. Issuing grants a capability, so any decider but a human is refused, as is a credential
    /// issued before (revoked or not) and a name a credential in force already has. The new agent's
    /// id is the returned head's sequence number. Nothing is written if refused.
    pub fn issue_agent(
        &mut self,
        at: Timestamp,
        name: AgentName,
        credential: Digest,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::AgentIssued {
                name,
                credential,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Records the revocation of an agent's credential: the MCP server refuses it from this event on
    /// (ADR-0068). Revoking only takes a capability away, so any decider may. An unknown or already
    /// revoked agent is refused and nothing is written.
    pub fn revoke_agent(
        &mut self,
        at: Timestamp,
        agent: AgentId,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::AgentRevoked {
                agent,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Records a human's decision to release the raw text the broker holds as `handle` to `task`'s
    /// jobs (ADR-0005, ADR-0063). The decision is bound to the digest: a manifest may then name this
    /// handle, and the broker serves only bytes whose SHA-256 it is. Raw forge text reaching an actor
    /// is a human's decision (ADR-0012), so any other decider is refused, as is a task that is
    /// completed or cancelled and a handle already released to it. Nothing is written if refused.
    /// `reason` is a short code, never free text.
    pub fn release_handle(
        &mut self,
        at: Timestamp,
        task: TaskId,
        handle: Digest,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::HandleReleased {
                task,
                handle,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
                writers: None,
            },
        )
    }

    /// Releases `handle` to `task` by policy (ADR-0103), if the operator's policy permits
    /// `release_issue` for a tainted job on `repo` with `budget_tokens`, and everyone who wrote the
    /// held text can write to `repo`. The baseline forbids it otherwise, and the state refuses it
    /// again. Only an allow writes anything: `handle.released` by policy, with the writers. Anything
    /// else is the code it answered with, and nothing is written.
    pub fn release_issue_by_policy(
        &mut self,
        at: Timestamp,
        task: TaskId,
        handle: Digest,
        repo: &str,
        budget_tokens: u64,
        writers: Writers,
    ) -> Result<Head, ReasonCode> {
        let code = |text: &str| ReasonCode::new(text).unwrap_or_else(ReasonCode::unavailable);
        let policies = self
            .policies()
            .map_err(|_| code("handle.policy_unavailable"))?;
        let verdict = policies.judge_request(&PolicyRequest {
            action: Action::ReleaseIssue,
            // The actor it is released to runs tainted whatever it reads (ADR-0047).
            job: JobFacts {
                tainted: true,
                repo: repo.to_string(),
                budget_tokens,
            },
            target: TargetFacts {
                repo: repo.to_string(),
                name: String::new(),
                in_branch_prefix: false,
                protected: false,
            },
            approved: false,
            subscription_token: false,
            writers_only: writers.all_can_write(),
        });
        if verdict.answer != Answer::Allow {
            return Err(verdict.reason);
        }
        self.submit_checked(
            at,
            Origin::Engine,
            Event::HandleReleased {
                task,
                handle,
                by: Resolution::Policy,
                reason: code("handle.policy_released"),
                signed: Signed::None,
                writers: Some(writers),
            },
        )
        .map_err(|_| code("handle.refused"))
    }

    /// Whether hyalOS program `program`, whose contract may touch the effect kinds `may_touch`, may
    /// run (ADR-0149). Cedar is asked `run_program` for the target `program` and for each kind as
    /// `effect.<kind>`, with `approved` set to whether the operator's decision on the program stands,
    /// so the baseline forbids an unsigned program under any operator policy. Who wrote the task's
    /// data records is not asked. Writes nothing.
    pub fn admit_program(&self, program: Digest, may_touch: &[u32]) -> Admission {
        let code = |text: &str| ReasonCode::new(text).unwrap_or_else(ReasonCode::unavailable);
        let Ok(policies) = self.policies() else {
            return Admission::Forbidden(code("os.policy_unavailable"));
        };
        let programs = self.state.programs();
        let stands = programs.iter().any(|p| p.program == program && p.stands);
        let targets = std::iter::once("program".to_string())
            .chain(may_touch.iter().map(|kind| format!("effect.{kind}")));
        for name in targets {
            let verdict = policies.judge_request(&PolicyRequest {
                action: Action::RunProgram,
                // A program runs over data anyone may have written (ADR-0147).
                job: JobFacts {
                    tainted: true,
                    repo: String::new(),
                    budget_tokens: 0,
                },
                target: TargetFacts {
                    repo: String::new(),
                    name,
                    in_branch_prefix: false,
                    protected: false,
                },
                approved: stands,
                subscription_token: false,
                writers_only: false,
            });
            // The first target is always `program`, so a program that does not stand stops here.
            let refused = match verdict.answer {
                _ if !stands => return Admission::Unsigned,
                Answer::Allow => continue,
                Answer::Deny => "os.policy_forbids",
                Answer::Unknown => "os.policy_unavailable",
            };
            return Admission::Forbidden(code(refused));
        }
        Admission::Admitted
    }

    /// Records a human's approval to merge pull request `pr` of `repo` at commit `head`, by `method`,
    /// as `task`'s one merge (ADR-0012, ADR-0071). The task must be open and have no job yet: the
    /// merge job that follows is minted from this approval, and only from it. A merge is
    /// irreversible, so any decider but a human is refused, and a human's needs the operator's key
    /// (ADR-0070). Nothing is written if refused. `reason` is a short code, never free text.
    #[allow(clippy::too_many_arguments)]
    pub fn approve_merge(
        &mut self,
        at: Timestamp,
        task: TaskId,
        repo: &str,
        pr: u64,
        head: CommitSha,
        method: MergeMethod,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::MergeApproved {
                task,
                repo: repo.to_string(),
                pr,
                head,
                method,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Records a human installing plugin `name`, whose files have SHA-256 `digest` in the plugin
    /// store, with `grant` (ADR-0006, ADR-0089). Installing grants capabilities, so any decider but a
    /// human is refused, and a human's needs the operator's key (ADR-0070); a grant the vocabulary
    /// refuses is refused too. A later install of the same name replaces this one. Nothing is
    /// written if refused. `reason` is a short code, never free text.
    #[allow(clippy::too_many_arguments)]
    pub fn install_plugin(
        &mut self,
        at: Timestamp,
        name: PluginName,
        digest: Digest,
        grant: Grant,
        source: PluginSource,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::PluginInstalled {
                name,
                digest,
                grant,
                source,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Records that the trusted-root snapshot with digest `digest`, issued at `signed_at`, was
    /// imported (ADR-0097). The caller has verified it under the snapshot in force; the engine refuses
    /// one no later than the last imported.
    pub fn import_snapshot(
        &mut self,
        at: Timestamp,
        digest: Digest,
        signed_at: Timestamp,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::PluginSnapshotImported { digest, signed_at },
        )
    }

    /// Records that the revocation list with digest `digest`, issued at `signed_at`, was imported
    /// (ADR-0098). The caller has verified it under the trusted-root snapshot in force; the engine
    /// refuses one no later than the last imported.
    pub fn import_revocations(
        &mut self,
        at: Timestamp,
        digest: Digest,
        signed_at: Timestamp,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::PluginRevocationsImported { digest, signed_at },
        )
    }

    /// Records that the signed index at `location`, with digest `digest`, issued at `signed_at`, was
    /// accepted (ADR-0128). The caller has verified it under the trusted-root snapshot in force; the
    /// engine refuses one no later than the last accepted at that location.
    pub fn accept_index(
        &mut self,
        at: Timestamp,
        location: hyalos_types::IndexLocation,
        digest: Digest,
        signed_at: Timestamp,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::PluginIndexAccepted {
                location,
                digest,
                signed_at,
            },
        )
    }

    /// Records that the release installed as `name`, with digest `digest`, is revoked for `reason`, as
    /// the revocation list imported says (ADR-0098). From then on no job is given it. The engine
    /// refuses it for any other release than the one installed, twice, or before a list was imported.
    pub fn revoke_plugin(
        &mut self,
        at: Timestamp,
        name: PluginName,
        digest: Digest,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::PluginRevoked {
                name,
                digest,
                reason,
            },
        )
    }

    /// Sets the install policy (ADR-0091): from then on, a plugin from one of its indexes asking for
    /// nothing beyond its ceiling may be installed by [`Decider::Policy`]. Only a human sets it,
    /// signed with the operator's key.
    pub fn set_install_policy(
        &mut self,
        at: Timestamp,
        policy: InstallPolicy,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::PluginPolicySet {
                policy,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Records the operator's decision that the hyalOS program with digest `program` may run from
    /// this event on (`stands`), or no longer may (ADR-0148). Only a human decides, signed with the
    /// operator's key (ADR-0070). Signing a program that stands, or revoking one that does not, is
    /// refused, and nothing is written. `reason` is a short code, never free text.
    pub fn decide_program(
        &mut self,
        at: Timestamp,
        program: Digest,
        stands: bool,
        decider: Decider,
        reason: ReasonCode,
    ) -> Result<Head, EngineError> {
        self.submit_checked(
            at,
            Origin::Engine,
            Event::ProgramDecided {
                program,
                stands,
                by: decider.resolution(),
                reason,
                signed: Signed::None,
            },
        )
    }

    /// Starts a hyalOS step (ADR-0148): `task.created` for `request`, then the job's `job.started`
    /// on substrate `hyalos` with the `descriptor_held` tier, in one write, so no hyalOS task exists
    /// without its job. The job is the returned one; its task is the event before it.
    pub fn start_os_job(&mut self, at: Timestamp, request: Digest) -> Result<JobId, EngineError> {
        let none =
            ReasonCode::new("attestation.hyalos_record").unwrap_or_else(ReasonCode::unavailable);
        let head = self.write_retrying(at, |state| {
            let started = Event::JobStarted {
                task: TaskId::from_seq(state.last_seq() + 1),
                substrate: SubstrateName::new("hyalos").unwrap_or_else(SubstrateName::unrecorded),
                credentials: CredentialTier::DescriptorHeld,
                attestation: Attestation::None(none.clone()),
            };
            let created = Event::TaskCreated { request };
            vec![(Origin::Engine, created), (Origin::Engine, started)]
        })?;
        Ok(JobId::from_seq(head.seq))
    }

    /// Ends hyalOS job `job` (ADR-0148): `job.ended` with `outcome` and `reason`, then, if the
    /// monitor left a record, its `record.linked`, then `task.completed`, all in one write, so no
    /// crash leaves an ended job with its task open. Only this call writes `record.linked`; the state
    /// refuses a link for a job not started by [`Engine::start_os_job`] or linked already.
    pub fn end_os_job(
        &mut self,
        at: Timestamp,
        job: JobId,
        outcome: JobOutcome,
        reason: ReasonCode,
        link: Option<RecordLink>,
    ) -> Result<Head, EngineError> {
        // A job this engine does not know is refused at its `job.ended`, before its task is named.
        let jobs = self.state.jobs();
        let task = jobs.get(&job).map_or(TaskId::from_seq(0), |j| j.task);
        let mut events = vec![Event::JobEnded {
            job,
            outcome,
            reason,
        }];
        events.extend(link.map(|l| Event::RecordLinked {
            job,
            task: l.task,
            program: l.program,
            record: l.record,
            outcome: l.outcome,
        }));
        events.push(Event::TaskCompleted { task });
        let events: Vec<_> = events.into_iter().map(|e| (Origin::Engine, e)).collect();
        self.write_retrying(at, |_| events.clone())
    }

    /// The policy in force: the shipped baseline with the approved operator policy on top, or the
    /// baseline alone if none was approved. If the approved document no longer validates, which can
    /// happen after an upgrade changes the schema, there is no policy to answer from and what depends
    /// on it is held until the operator approves a replacement (ADR-0008, ADR-0034).
    pub fn policies(&self) -> Result<Policies, PolicyUnavailable> {
        let (since, document) = match self.state.policy() {
            Some(p) => (Some(p.seq), p.document.as_str()),
            None => (None, ""),
        };
        Policies::load(document).map_err(|error| PolicyUnavailable { since, error })
    }

    fn open_hold(&self, hold: HoldId) -> Result<&crate::Hold, EngineError> {
        match self.state.holds().get(&hold) {
            None => Err(EngineError::Rule(RuleViolation::UnknownHold(hold))),
            Some(_) if !self.state.hold_is_open(&hold) => {
                Err(EngineError::Rule(RuleViolation::HoldNotOpen(hold)))
            }
            Some(h) => Ok(h),
        }
    }
}
