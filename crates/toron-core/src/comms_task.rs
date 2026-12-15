// governed-by: ADR-0040, ADR-0041
//! Task sends on the comms inbox, owned by `toron serve` (architecture
//! proposal step 2: one writer for toron's store).
//!
//! One send resolves every address to an npub (`npub`, `pin`, or
//! `pin@project`), builds one `task@1` envelope per recipient
//! ([`task_envelope`], pure) and appends it through
//! [`crate::outbox::send_and_recover`]: the intent is journaled before the
//! append and an unknown outcome is reconciled, never retried blind.
//!
//! Idempotency: the msg id for `(sender, task id, recipient)` is recorded in
//! an intent file under `<data>/comms/outbox/<sender>/` before the journal
//! sees it, so a retry with the same task id re-sends the SAME msg id
//! ([`plan_send`]). Each run mints under an epoch claimed from the log
//! (`InboxStore::claim_epoch`), so two runs never share an epoch. A
//! different payload under an existing msg id is `PayloadConflict`: never a
//! replay.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

use crate::contracts::task_v1::TaskV1;
use crate::delivery::Reject;
use crate::envelope::{
    Class, ContextId, ContractId, ENVELOPE_V, Envelope, MsgId, Recipient, TaskId, is_npub_hex,
};
use crate::inbox::{InboxError, InboxStore};
use crate::outbox::{self, SendState};

/// Typed send failures. Every one of them means: nothing was appended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SendError {
    Disabled,
    BadAddress {
        token: String,
    },
    UnknownAddress {
        token: String,
        why: String,
    },
    /// ADR-0019 D12: the sender has not arrived in this project, or the
    /// address names another project. Refused, not parked (mail has no
    /// steer payload to park).
    Unarrived {
        token: String,
        why: String,
    },
    AmbiguousAddress {
        token: String,
        why: String,
    },
    NoSender,
    /// The log (or the intent record) holds different content under this
    /// producer triple, or a task id was reused with a different brief.
    PayloadConflict {
        msg_key: String,
    },
}

impl std::fmt::Display for SendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Disabled => write!(
                f,
                "comms inbox is off: TORON_COMMS_INBOX=0 or [comms] inbox_log = false (default is on; nothing sent)"
            ),
            Self::BadAddress { token } => write!(
                f,
                "bad address {token:?}: use an npub (64 hex), pin, or pin@project (nothing sent)"
            ),
            Self::UnknownAddress { token, why } => {
                write!(f, "unknown address {token}: {why} (nothing sent)")
            }
            Self::Unarrived { token, why } => {
                write!(f, "unarrived {token}: {why} (nothing sent)")
            }
            Self::AmbiguousAddress { token, why } => write!(
                f,
                "ambiguous address {token}: {why} — address it by npub or pin@project (nothing sent)"
            ),
            Self::NoSender => write!(
                f,
                "no sender: pass --from <pin|npub> or set FLYWHEEL_MAIL_AS / AGENT_NAME (nothing sent)"
            ),
            Self::PayloadConflict { msg_key } => write!(
                f,
                "payload conflict on {msg_key}: the log (or this task id's recorded brief) holds different content under this id; not replayed, not re-sent. Use a new --param task_id"
            ),
        }
    }
}

impl std::error::Error for SendError {}

/// A parsed address. Names are resolved to npubs once, at the edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    Npub(String),
    Pin {
        pin: String,
        project: Option<String>,
    },
}

impl Address {
    /// The pin, for a pane lookup (an npub has no pane name here).
    pub fn pin(&self) -> Option<&str> {
        match self {
            Self::Pin { pin, .. } => Some(pin),
            Self::Npub(_) => None,
        }
    }
}

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Pure: parse one address token.
pub fn parse_address(token: &str) -> Result<Address, SendError> {
    let t = token.trim();
    if is_npub_hex(t) {
        return Ok(Address::Npub(t.to_string()));
    }
    let bad = || SendError::BadAddress {
        token: token.to_string(),
    };
    match t.split_once('@') {
        Some((pin, project)) if is_name(pin) && is_name(project) => Ok(Address::Pin {
            pin: pin.to_string(),
            project: Some(project.to_string()),
        }),
        Some(_) => Err(bad()),
        None if is_name(t) => Ok(Address::Pin {
            pin: t.to_string(),
            project: None,
        }),
        None => Err(bad()),
    }
}

/// Pure: classify toron's whois failure for a name.
pub fn classify_resolve_error(token: &str, why: &str) -> SendError {
    let w = why.to_ascii_lowercase();
    if w.contains("ambiguous") || w.contains("split") || w.contains("more than one key") {
        SendError::AmbiguousAddress {
            token: token.to_string(),
            why: why.to_string(),
        }
    } else {
        SendError::UnknownAddress {
            token: token.to_string(),
            why: why.to_string(),
        }
    }
}

/// Boundary: resolve one address to an npub through the mailbox roster.
pub async fn resolve(
    mb: &crate::mailbox::Mailbox,
    default_project: &str,
    token: &str,
) -> Result<String, SendError> {
    match parse_address(token)? {
        Address::Npub(n) => Ok(n),
        Address::Pin { pin, project } => {
            let p = project.as_deref().unwrap_or(default_project);
            mb.comms_npub(p, &pin)
                .await
                .map_err(|e| classify_resolve_error(token, &format!("{e:#}")))
        }
    }
}

/// Pure: one `task@1` envelope.
pub fn task_envelope(
    sender: &str,
    to: &str,
    msg: MsgId,
    context: &str,
    task_id: &str,
    task: &TaskV1,
) -> Result<Envelope, Reject> {
    let env = Envelope {
        v: ENVELOPE_V,
        msg,
        from: sender.to_string(),
        to: Recipient::Npub(to.to_string()),
        class: Class::Task,
        contract: ContractId::new("task", 1),
        context: ContextId(context.to_string()),
        task: Some(TaskId(task_id.to_string())),
        generation: 0,
        causation: None,
        deadline_ts_us: None,
        lease_ms: None,
        body: serde_json::to_value(task).map_err(|e| Reject::bad_envelope(e.to_string()))?,
    };
    env.validate()?;
    Ok(env)
}

/// Pure: a refusal text from the log that means "different content under
/// this triple" (toron#18). Never read as a replay: a recorded intent that
/// hits it lost its triple to a concurrent writer, so it is re-minted.
pub fn is_payload_conflict(why: &str) -> bool {
    why.contains("payload conflict")
}

/// What to do for one recipient.
#[derive(Debug, Clone, PartialEq)]
pub enum SendPlan {
    /// The recorded envelope is already in the log: nothing to send.
    AlreadyAppended { env: Envelope, offset: u64 },
    /// The recorded envelope never landed and its epoch is still current:
    /// send the SAME msg id again (the log appends it once).
    Resend(Envelope),
    /// Nothing recorded, or the record can no longer land (stale epoch, so
    /// it was never delivered): mint a new msg id.
    Mint,
}

/// Pure: plan one recipient from the intent record and the log's answers.
pub fn plan_send(
    recorded: Option<Envelope>,
    recorded_offset: Option<u64>,
    store_epoch: Option<u64>,
) -> SendPlan {
    match (recorded, recorded_offset) {
        (Some(env), Some(offset)) => SendPlan::AlreadyAppended { env, offset },
        (Some(env), None) if store_epoch.is_none_or(|cur| env.msg.epoch >= cur) => {
            SendPlan::Resend(env)
        }
        _ => SendPlan::Mint,
    }
}

/// Pure: the intent-file key for `(task id, recipient)`.
pub fn intent_key(task_id: &str, recipient: &str) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(task_id.as_bytes());
    h.update(b"\n");
    h.update(recipient.as_bytes());
    hex::encode(&h.finalize()[..12])
}

fn comms_dir(state_dir: &Path, sender: &str) -> PathBuf {
    state_dir.join("comms").join("outbox").join(sender)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// One recipient's result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SentRow {
    pub to: String,
    pub npub: String,
    pub msg_id: String,
    /// `appended`, `already-appended`, `unknown`, or `refused: ...`.
    pub state: String,
    pub offset: Option<u64>,
    /// The recipient's log head after the send: the mark a wake line names.
    pub head: u64,
}

/// Rounds a send may take when a concurrent sender's epoch claim fences it
/// (the refused append never landed, so minting again cannot duplicate).
const MAX_ROUNDS: usize = 24;

/// One sender's turn (bd-or1zt): the critical section that owns the journal
/// epoch claim. It used to be a process-local mutex, which serialized nothing
/// between the `__send` SUBPROCESSES a parallel workflow stage spawns
/// (pane.rs `Command::new(exe) __send --confirm`, one per `dispatch_job`
/// leaf): each child claimed its own journal epoch, and a claim fences every
/// lower epoch at once, so each child fenced the other's in-flight append and
/// two DMs from one actor livelocked until `MAX_ROUNDS`.
///
/// The turn is an advisory `flock` on `comms/outbox/<sender>/.turn.lock`:
/// one lock per sender whether the contender is a task or a process, and the
/// kernel releases it when the holder dies (a crashed sender cannot wedge the
/// gate the way a stale lock FILE could).
pub struct SenderTurn {
    file: std::fs::File,
}

impl Drop for SenderTurn {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// The turn's lock file lives with the sender's outbox, so one state dir
/// means one turn — which is exactly the scope the epoch claim has.
pub fn sender_turn_path(state_dir: &Path, sender: &str) -> PathBuf {
    comms_dir(state_dir, sender).join(".turn.lock")
}

/// Boundary: take the sender's turn, waiting until it is free. Acquiring on
/// the blocking pool keeps a parked Tokio worker from holding the gate.
pub async fn take_sender_turn(state_dir: &Path, sender: &str) -> Result<SenderTurn> {
    let path = sender_turn_path(state_dir, sender);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
    }
    let turn = tokio::task::spawn_blocking(move || {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)?;
        file.lock()?;
        Ok::<_, std::io::Error>(SenderTurn { file })
    })
    .await
    .context("sender turn task")??;
    Ok(turn)
}

/// Pure: the backoff before retry round `round` (>= 1) given a random
/// draw: `1 + draw % (25 * round + 1)` ms. Every contender draws its own, so
/// they stop moving in step (a fixed `25 * round` kept them in lockstep and
/// let the rounds run out).
pub fn backoff_ms(round: usize, draw: u64) -> u64 {
    1 + draw % (25 * round as u64 + 1)
}

/// A fresh random draw per call.
fn random_draw() -> u64 {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("os random source");
    u64::from_le_bytes(b)
}

/// A run label for the epoch claim: this process plus a random draw.
fn run_id() -> String {
    format!("toron:{}:{:016x}", std::process::id(), random_draw())
}

/// Boundary: re-append a recorded envelope that the log already holds. The
/// log answers `replay` for identical content and `PayloadConflict` for
/// different content; a fenced epoch cannot be re-appended, so it is
/// accepted on the lookup alone.
async fn verify_recorded(store: &InboxStore, env: &Envelope) -> Result<()> {
    match store.append_envelope(env).await {
        Err(InboxError::PayloadConflict { msg_key }) => {
            Err(SendError::PayloadConflict { msg_key }.into())
        }
        _ => Ok(()),
    }
}

/// Boundary: append one task to every recipient, exactly once per
/// `(sender, task id, recipient)`.
#[allow(clippy::too_many_arguments)]
pub async fn append_task(
    store: &InboxStore,
    state_dir: &Path,
    sender: &str,
    recipients: &[(String, String)],
    context: &str,
    task_id: &str,
    task: &TaskV1,
) -> Result<Vec<SentRow>> {
    let dir = comms_dir(state_dir, sender);
    std::fs::create_dir_all(&dir).with_context(|| format!("create {}", dir.display()))?;
    let run = run_id();
    let _turn = take_sender_turn(state_dir, sender).await?;
    let body = serde_json::to_value(task)?;

    outbox::send_and_recover(store.clone(), sender.to_string(), Vec::new())
        .await
        .map_err(|e| anyhow!("recover sender intents: {e}"))?;

    type Done = (String, String, Option<u64>);
    let mut done: Vec<Option<Done>> = vec![None; recipients.len()];
    let mut last_why: Vec<Option<(String, String)>> = vec![None; recipients.len()];
    let paths: Vec<PathBuf> = recipients
        .iter()
        .map(|(_, npub)| dir.join(format!("{}.json", intent_key(task_id, npub))))
        .collect();

    for round in 0..MAX_ROUNDS {
        if done.iter().all(Option::is_some) {
            break;
        }
        if round > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(backoff_ms(
                round,
                random_draw(),
            )))
            .await;
        }
        let store_epoch = store.producer_epoch(sender).await?;
        let mut resend: Vec<(usize, Envelope)> = Vec::new();
        let mut mint: Vec<usize> = Vec::new();
        for i in 0..recipients.len() {
            if done[i].is_some() {
                continue;
            }
            let recorded: Option<Envelope> = std::fs::read_to_string(&paths[i])
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok());
            if let Some(env) = &recorded
                && (env.body != body || env.context.0 != context)
            {
                return Err(SendError::PayloadConflict {
                    msg_key: env.msg.key(),
                }
                .into());
            }
            let offset = match &recorded {
                Some(env) => store.lookup(&env.msg).await?,
                None => None,
            };
            match plan_send(recorded, offset, store_epoch) {
                SendPlan::AlreadyAppended { env, offset } => {
                    match verify_recorded(store, &env).await {
                        Err(e) if is_payload_conflict(&e.to_string()) => {
                            let _ = std::fs::remove_file(&paths[i]);
                            last_why[i] =
                                Some((env.msg.key(), "msg id taken by a concurrent writer".into()));
                        }
                        other => {
                            other?;
                            done[i] =
                                Some((env.msg.key(), "already-appended".into(), Some(offset)));
                        }
                    }
                }
                SendPlan::Resend(env) => resend.push((i, env)),
                SendPlan::Mint => mint.push(i),
            }
        }

        resend.sort_by_key(|(_, e)| (e.msg.epoch, e.msg.seq));
        let mut fresh: Vec<(usize, Envelope)> = Vec::new();
        if !mint.is_empty() {
            settle_batch(store, sender, &resend, &paths, &mut done, &mut last_why).await?;
            let claim = store
                .claim_epoch(sender, &run)
                .await
                .context("claim an epoch")?;
            for (seq, i) in mint.iter().enumerate() {
                let msg = MsgId {
                    producer: sender.to_string(),
                    epoch: claim.epoch,
                    seq: seq as u64,
                };
                let env = task_envelope(sender, &recipients[*i].1, msg, context, task_id, task)
                    .map_err(|r| anyhow!("task@1 refused: {r}"))?;
                write_atomic(&paths[*i], serde_json::to_string(&env)?.as_bytes())?;
                fresh.push((*i, env));
            }
            settle_batch(store, sender, &fresh, &paths, &mut done, &mut last_why).await?;
        } else {
            settle_batch(store, sender, &resend, &paths, &mut done, &mut last_why).await?;
        }
    }

    let mut rows: Vec<SentRow> = recipients
        .iter()
        .enumerate()
        .map(|(i, (to, npub))| {
            let (msg_id, state, offset) = done[i].clone().unwrap_or_else(|| {
                let (key, why) = last_why[i].clone().unwrap_or_default();
                (
                    key,
                    format!("refused: fenced out after {MAX_ROUNDS} rounds: {why}"),
                    None,
                )
            });
            SentRow {
                to: to.clone(),
                npub: npub.clone(),
                msg_id,
                state,
                offset,
                head: 0,
            }
        })
        .collect();
    for row in &mut rows {
        row.head = store.head(&row.npub).await?;
    }
    Ok(rows)
}

/// Boundary: send one batch through `mail.append` and fold the outcomes
/// into `done`. A refusal that is not a payload conflict means the append
/// never landed (fenced by a newer claim, or a seq gap): the intent is
/// dropped so the next round mints fresh. A payload conflict is a lost
/// race with a concurrent writer that took our triple: the intent is
/// dropped the same way, so the next round re-mints (the task-id reuse
/// check runs on the recorded brief before this point).
async fn settle_batch(
    store: &InboxStore,
    sender: &str,
    batch: &[(usize, Envelope)],
    paths: &[PathBuf],
    done: &mut [Option<(String, String, Option<u64>)>],
    last_why: &mut [Option<(String, String)>],
) -> Result<()> {
    if batch.is_empty() {
        return Ok(());
    }
    let report = outbox::send_and_recover(
        store.clone(),
        sender.to_string(),
        batch.iter().map(|(_, e)| e.clone()).collect(),
    )
    .await
    .map_err(|e| anyhow!("mail.append: {e}"))?;
    for (i, env) in batch {
        let key = env.msg.key();
        match report.sent.get(&key) {
            Some(SendState::Refused(why)) if is_payload_conflict(why) => {
                let _ = std::fs::remove_file(&paths[*i]);
                last_why[*i] = Some((key, why.clone()));
            }
            Some(SendState::Refused(why)) => {
                let _ = std::fs::remove_file(&paths[*i]);
                last_why[*i] = Some((key, why.clone()));
            }
            Some(SendState::Settled(o)) => {
                done[*i] = Some((key, "appended".into(), Some(*o)));
            }
            Some(_) | None => match store.lookup(&env.msg).await? {
                Some(o) => done[*i] = Some((key, "appended".into(), Some(o))),
                None => last_why[*i] = Some((key, "append not confirmed".into())),
            },
        }
    }
    Ok(())
}

/// One task send, as `toron serve` takes it on `/v1/task/send`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSend {
    pub project: String,
    /// The sender: npub, pin, or pin@project.
    pub from: String,
    /// The recipients: npub, pin, or pin@project each.
    pub to: Vec<String>,
    pub task_id: String,
    pub task: TaskV1,
}

/// Why a send appended nothing: a typed refusal, or a store failure.
#[derive(Debug)]
pub enum SendFailure {
    Refused(SendError),
    Store(anyhow::Error),
}

impl From<anyhow::Error> for SendFailure {
    fn from(e: anyhow::Error) -> Self {
        match e.downcast::<SendError>() {
            Ok(r) => Self::Refused(r),
            Err(e) => Self::Store(e),
        }
    }
}

/// Boundary: resolve every address, then append the task to each recipient
/// exactly once per `(sender, task id, recipient)`. `data_dir` holds the
/// intent files and the sender's turn lock.
pub async fn send_task(
    mb: &crate::mailbox::Mailbox,
    store: &InboxStore,
    data_dir: &Path,
    req: &TaskSend,
) -> Result<Vec<SentRow>, SendFailure> {
    if req.to.is_empty() {
        return Err(SendFailure::Refused(SendError::BadAddress {
            token: String::new(),
        }));
    }
    let sender = resolve(mb, &req.project, &req.from)
        .await
        .map_err(|e| match e {
            SendError::UnknownAddress { token, why } => SendError::Unarrived {
                token,
                why: format!("sender has not arrived in {}: {why}", req.project),
            },
            other => other,
        })
        .map_err(SendFailure::Refused)?;
    let mut recipients = Vec::with_capacity(req.to.len());
    for t in &req.to {
        let npub = resolve(mb, &req.project, t)
            .await
            .map_err(SendFailure::Refused)?;
        recipients.push((t.clone(), npub));
    }
    Ok(append_task(
        store,
        data_dir,
        &sender,
        &recipients,
        &req.project,
        &req.task_id,
        &req.task,
    )
    .await?)
}
#[cfg(test)]
mod tests {
    #[test]
    fn backoff_is_jittered_bounded_and_never_zero() {
        for round in 1..=MAX_ROUNDS {
            let mut seen = std::collections::BTreeSet::new();
            for d in 0..2000u64 {
                let ms = backoff_ms(round, d);
                assert!((1..=25 * round as u64 + 1).contains(&ms), "{ms} @ {round}");
                seen.insert(ms);
            }
            assert!(seen.len() > 1);
        }
        assert_ne!(random_draw(), random_draw());
    }

    #[tokio::test]
    async fn one_sender_one_turn_distinct_senders_distinct_locks() {
        let dir = tempfile::tempdir().unwrap();
        let held = take_sender_turn(dir.path(), A).await.unwrap();
        std::fs::create_dir_all(sender_turn_path(dir.path(), A).parent().unwrap()).unwrap();
        let peer = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(sender_turn_path(dir.path(), A))
            .unwrap();
        assert!(
            peer.try_lock().is_err(),
            "same sender takes turns across processes"
        );
        std::fs::create_dir_all(sender_turn_path(dir.path(), B).parent().unwrap()).unwrap();
        let other = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(sender_turn_path(dir.path(), B))
            .unwrap();
        assert!(
            other.try_lock().is_ok(),
            "other senders do not wait for A's turn"
        );
        other.unlock().unwrap();
        drop(held);
        assert!(
            peer.try_lock().is_ok(),
            "the turn is released when its holder drops it"
        );
        peer.unlock().unwrap();
    }

    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn task_from_text(text: &str) -> TaskV1 {
        TaskV1 {
            title: text.lines().next().unwrap_or("task").to_string(),
            brief: text.to_string(),
            scope_paths: Vec::new(),
            acceptance: Vec::new(),
            bead: None,
        }
    }

    fn task() -> TaskV1 {
        task_from_text("Fix the doorbell\nsecret brief body")
    }

    fn msg(epoch: u64, seq: u64) -> MsgId {
        MsgId {
            producer: A.into(),
            epoch,
            seq,
        }
    }

    #[test]
    fn addresses_parse_to_npub_pin_or_pin_at_project() {
        assert_eq!(parse_address(A), Ok(Address::Npub(A.into())));
        assert_eq!(
            parse_address("AmberFixture@comms-p2-fixture"),
            Ok(Address::Pin {
                pin: "AmberFixture".into(),
                project: Some("comms-p2-fixture".into())
            })
        );
        assert_eq!(
            parse_address("AmberFixture"),
            Ok(Address::Pin {
                pin: "AmberFixture".into(),
                project: None
            })
        );
        for bad in ["", "a b", "x@", "@p", "a@b@c", "pin;rm"] {
            assert!(
                matches!(parse_address(bad), Err(SendError::BadAddress { .. })),
                "{bad:?}"
            );
        }
        assert!(matches!(
            classify_resolve_error("Amber", "pin Amber is split: more than one key"),
            SendError::AmbiguousAddress { .. }
        ));
        assert!(matches!(
            classify_resolve_error("Nobody", "unknown agent name: Nobody"),
            SendError::UnknownAddress { .. }
        ));
    }

    #[test]
    fn task_envelope_is_npub_addressed_and_valid() {
        let env = task_envelope(A, B, msg(3, 0), "comms-p2-fixture", "t-1", &task()).unwrap();
        assert_eq!(env.to, Recipient::Npub(B.into()));
        assert_eq!(env.contract, ContractId::new("task", 1));
        assert_eq!(env.msg.key(), format!("{A}:3:0"));
        assert!(task_envelope(A, "AmberFixture", msg(3, 0), "c", "t", &task()).is_err());
        let empty = TaskV1 {
            brief: " ".into(),
            ..task()
        };
        assert!(task_envelope(A, B, msg(3, 0), "c", "t", &empty).is_err());
    }

    #[test]
    fn a_retry_resends_the_recorded_msg_id_and_never_mints_twice() {
        let env = task_envelope(A, B, msg(2, 0), "c", "t", &task()).unwrap();
        assert_eq!(
            plan_send(Some(env.clone()), Some(7), Some(2)),
            SendPlan::AlreadyAppended {
                env: env.clone(),
                offset: 7
            }
        );
        assert_eq!(
            plan_send(Some(env.clone()), None, Some(2)),
            SendPlan::Resend(env.clone())
        );
        assert_eq!(
            plan_send(Some(env.clone()), None, None),
            SendPlan::Resend(env.clone())
        );
        assert_eq!(plan_send(Some(env), None, Some(3)), SendPlan::Mint);
        assert_eq!(plan_send(None, None, Some(3)), SendPlan::Mint);
        assert_eq!(intent_key("t", B), intent_key("t", B));
        assert_ne!(intent_key("t", B), intent_key("t", A));
    }

    #[test]
    fn mail_append_reconciles_and_never_blind_retries() {
        use crate::kernel::{DispatchPlan, EffectState, EffectView, plan_attempt};
        for state in [
            EffectState::InFlight,
            EffectState::Unknown,
            EffectState::Accepted,
        ] {
            let view = EffectView {
                state,
                attempt: 1,
                lease_live: false,
            };
            let plan = plan_attempt(Some(&view), &outbox::MAIL_APPEND);
            assert!(
                !matches!(plan, DispatchPlan::RefuseBlindRetry { .. }),
                "{state:?} -> {plan:?}"
            );
        }
    }

    async fn mem_store() -> InboxStore {
        let dir = tempfile::tempdir().unwrap().keep();
        let db = dir.join("index.sqlite");
        let pool = crate::index::schema::connect(&db.to_string_lossy())
            .await
            .unwrap();
        crate::index::schema::migrate(&pool).await.unwrap();
        InboxStore::new(pool)
    }

    async fn rows_for(store: &InboxStore, npub: &str) -> u64 {
        store.head(npub).await.unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn same_task_appends_once_and_a_retry_replays_it() {
        let store = mem_store().await;
        let dir = tempfile::tempdir().unwrap();
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let first = append_task(&store, dir.path(), A, &rcpt, "c", "t-1", &task())
            .await
            .unwrap();
        assert_eq!(first[0].state, "appended");
        let head = rows_for(&store, B).await;
        assert!(head > 0);
        let again = append_task(&store, dir.path(), A, &rcpt, "c", "t-1", &task())
            .await
            .unwrap();
        assert_eq!(again[0].state, "already-appended");
        assert_eq!(again[0].msg_id, first[0].msg_id);
        assert_eq!(again[0].offset, first[0].offset);
        assert_eq!(rows_for(&store, B).await, head, "exactly one envelope");
        let other = append_task(&store, dir.path(), A, &rcpt, "c", "t-2", &task())
            .await
            .unwrap();
        assert_eq!(other[0].state, "appended");
        assert_ne!(other[0].msg_id, first[0].msg_id);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_recorded_intent_whose_triple_another_task_took_is_reminted() {
        let store = mem_store().await;
        let dir = tempfile::tempdir().unwrap();
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let first = append_task(&store, dir.path(), A, &rcpt, "c", "t-1", &task())
            .await
            .unwrap();
        assert_eq!(first[0].state, "appended");
        let taken = MsgId::parse_key(&first[0].msg_id).expect("a msg key");
        let loser = task_envelope(A, B, taken, "c", "t-2", &task()).unwrap();
        let path = dir
            .path()
            .join("comms")
            .join("outbox")
            .join(A)
            .join(format!("{}.json", intent_key("t-2", B)));
        write_atomic(&path, serde_json::to_string(&loser).unwrap().as_bytes()).unwrap();

        let out = append_task(&store, dir.path(), A, &rcpt, "c", "t-2", &task())
            .await
            .expect("a taken triple is a lost race, not a reused task id");
        assert_eq!(out[0].state, "appended");
        assert_ne!(
            out[0].msg_id, first[0].msg_id,
            "the loser mints under a fresh triple"
        );
        assert!(first[0].offset.is_some(), "the winner landed");
        assert!(out[0].offset.is_some(), "both tasks land");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_recorded_intent_that_never_landed_is_sent_with_the_same_msg_id() {
        let store = mem_store().await;
        let dir = tempfile::tempdir().unwrap();
        let claim = store.claim_epoch(A, "crashed-run").await.unwrap();
        assert_eq!(claim.epoch, 0);
        let env = task_envelope(A, B, msg(0, 0), "c", "t-9", &task()).unwrap();
        let path = comms_dir(dir.path(), A).join(format!("{}.json", intent_key("t-9", B)));
        write_atomic(&path, serde_json::to_string(&env).unwrap().as_bytes()).unwrap();
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let rows = append_task(&store, dir.path(), A, &rcpt, "c", "t-9", &task())
            .await
            .unwrap();
        assert_eq!(rows[0].msg_id, env.msg.key(), "same msg id, not a new one");
        assert_eq!(rows[0].state, "appended");
        assert_eq!(store.lookup(&env.msg).await.unwrap(), rows[0].offset);
    }

    fn epoch_of(msg_id: &str) -> u64 {
        msg_id.rsplit(':').nth(1).unwrap().parse().unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_runs_never_share_an_epoch() {
        let store = mem_store().await;
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let d = tempfile::tempdir().unwrap();
        let t = task();
        let (r1, r2, r3) = tokio::join!(
            append_task(&store, d.path(), A, &rcpt, "c", "t-a", &t),
            append_task(&store, d.path(), A, &rcpt, "c", "t-b", &t),
            append_task(&store, d.path(), A, &rcpt, "c", "t-c", &t),
        );
        let rows = [r1.unwrap(), r2.unwrap(), r3.unwrap()];
        let mut epochs: Vec<u64> = rows.iter().map(|r| epoch_of(&r[0].msg_id)).collect();
        for r in &rows {
            assert_eq!(r[0].state, "appended", "a fenced run mints again: {r:?}");
        }
        epochs.sort_unstable();
        epochs.dedup();
        assert_eq!(epochs.len(), 3, "three runs, three distinct epochs");
        let log = store
            .read_stream(crate::inbox::INBOX_STREAM, None)
            .await
            .unwrap();
        assert_eq!(log.len(), 3, "one row per run");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn append_task_takes_its_senders_turn_before_claiming() {
        let store = mem_store().await;
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let dir = tempfile::tempdir().unwrap();
        let held = take_sender_turn(dir.path(), A).await.unwrap();
        let (st, d, r) = (store.clone(), dir.path().to_path_buf(), rcpt.clone());
        let run =
            tokio::spawn(async move { append_task(&st, &d, A, &r, "c", "t-gated", &task()).await });
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert!(!run.is_finished(), "must wait for the sender's turn");
        assert_eq!(
            store
                .read_stream(crate::inbox::INBOX_STREAM, None)
                .await
                .unwrap()
                .len(),
            0,
            "nothing claimed or appended while another run holds the turn"
        );
        drop(held);
        let rows = run.await.unwrap().unwrap();
        assert_eq!(rows[0].state, "appended");
    }

    /// bd-or1zt: the two writers that livelocked were `__send` SUBPROCESSES
    /// (pane.rs spawns one per parallel `dispatch_job` leaf), each with its
    /// own process-local gate. The turn is one flock on the shared outbox, so
    /// the second DM waits for the first instead of claiming an epoch that
    /// fences it. Mutation: drop the `take_sender_turn` call and this test
    /// reproduces `stale epoch ... #journal` (the two claims interleave).
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn two_parallel_dms_from_one_actor_land_instead_of_fencing() {
        let store = mem_store().await;
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let dir = tempfile::tempdir().unwrap();
        let t = task();
        let (risk, oracle) = tokio::join!(
            append_task(&store, dir.path(), A, &rcpt, "c", "t-diverge-risk", &t),
            append_task(&store, dir.path(), A, &rcpt, "c", "t-diverge-oracle", &t),
        );
        for rows in [&risk, &oracle] {
            let rows = rows
                .as_ref()
                .expect("no stale-epoch refusal: the turn serializes the claims");
            assert_eq!(rows[0].state, "appended", "{rows:?}");
            assert!(rows[0].offset.is_some(), "{rows:?}");
        }
        assert_ne!(
            risk.as_ref().unwrap()[0].msg_id,
            oracle.as_ref().unwrap()[0].msg_id,
            "two tasks, two envelopes"
        );
        assert_eq!(
            store
                .read_stream(crate::inbox::INBOX_STREAM, None)
                .await
                .unwrap()
                .len(),
            2,
            "both DMs landed"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn many_concurrent_runs_of_one_sender_all_land_on_distinct_epochs() {
        let store = mem_store().await;
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let dir = tempfile::tempdir().unwrap();
        let mut set = tokio::task::JoinSet::new();
        for i in 0..12 {
            let (st, d, r) = (store.clone(), dir.path().to_path_buf(), rcpt.clone());
            set.spawn(async move {
                append_task(&st, &d, A, &r, "c", &format!("t-many-{i}"), &task()).await
            });
        }
        let mut rows = Vec::new();
        while let Some(r) = set.join_next().await {
            rows.push(r.unwrap().unwrap());
        }
        let mut epochs: Vec<u64> = rows.iter().map(|r| epoch_of(&r[0].msg_id)).collect();
        epochs.sort_unstable();
        epochs.dedup();
        assert_eq!(epochs.len(), 12, "twelve runs, twelve distinct epochs");
        assert!(rows.iter().all(|r| r[0].state == "appended"));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_single_run_needs_no_epoch_file() {
        let store = mem_store().await;
        let dir = tempfile::tempdir().unwrap();
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let rows = append_task(&store, dir.path(), A, &rcpt, "c", "t-1", &task())
            .await
            .unwrap();
        assert_eq!(rows[0].state, "appended");
        assert_eq!(epoch_of(&rows[0].msg_id), 0, "the first claim is epoch 0");
        let mut names: Vec<String> = std::fs::read_dir(comms_dir(dir.path(), A))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                ".turn.lock".to_string(),
                format!("{}.json", intent_key("t-1", B))
            ]
        );
        assert_eq!(store.producer_epoch(A).await.unwrap(), Some(0));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_recorded_intent_fenced_by_a_newer_claim_mints_again() {
        let store = mem_store().await;
        let dir = tempfile::tempdir().unwrap();
        let mine = store.claim_epoch(A, "this-run").await.unwrap();
        assert_eq!(mine.epoch, 0);
        let env = task_envelope(A, B, msg(0, 0), "c", "t-f", &task()).unwrap();
        let path = comms_dir(dir.path(), A).join(format!("{}.json", intent_key("t-f", B)));
        write_atomic(&path, serde_json::to_string(&env).unwrap().as_bytes()).unwrap();
        let other = store.claim_epoch(A, "other-run").await.unwrap();
        assert_eq!(other.epoch, 1);
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let rows = append_task(&store, dir.path(), A, &rcpt, "c", "t-f", &task())
            .await
            .unwrap();
        assert_eq!(rows[0].state, "appended");
        assert_ne!(rows[0].msg_id, env.msg.key(), "a fresh msg id");
        assert!(
            epoch_of(&rows[0].msg_id) > other.epoch,
            "under a fresh claim"
        );
        assert_eq!(
            store.lookup(&env.msg).await.unwrap(),
            None,
            "never delivered"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn different_content_under_a_recorded_triple_is_reminted_never_replayed() {
        let store = mem_store().await;
        let dir = tempfile::tempdir().unwrap();
        let other_task = task_from_text("Another brief entirely");
        let held = task_envelope(A, B, msg(0, 0), "c", "t-held", &other_task).unwrap();
        store.append_envelope(&held).await.unwrap();
        let mine = task_envelope(A, B, msg(0, 0), "c", "t-x", &task()).unwrap();
        let path = comms_dir(dir.path(), A).join(format!("{}.json", intent_key("t-x", B)));
        write_atomic(&path, serde_json::to_string(&mine).unwrap().as_bytes()).unwrap();
        let head = rows_for(&store, B).await;
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        let rows = append_task(&store, dir.path(), A, &rcpt, "c", "t-x", &task())
            .await
            .expect("a taken triple is a lost race, not a reused task id");
        assert_eq!(rows[0].state, "appended");
        assert_ne!(rows[0].msg_id, mine.msg.key(), "never replayed as the id");
        assert!(rows[0].offset.is_some(), "t-x landed under a fresh id");
        assert!(rows_for(&store, B).await > head, "the held row was not it");
        assert_ne!(
            store.lookup(&held.msg).await.unwrap(),
            rows[0].offset,
            "the held content is untouched"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_reused_task_id_with_a_different_brief_is_a_conflict_not_a_silent_resend() {
        let store = mem_store().await;
        let dir = tempfile::tempdir().unwrap();
        let rcpt = vec![("Birch".to_string(), B.to_string())];
        append_task(&store, dir.path(), A, &rcpt, "c", "t-1", &task())
            .await
            .unwrap();
        let changed = task_from_text("A different brief");
        let err = append_task(&store, dir.path(), A, &rcpt, "c", "t-1", &changed)
            .await
            .unwrap_err();
        assert!(matches!(
            err.downcast_ref::<SendError>(),
            Some(SendError::PayloadConflict { .. })
        ));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn toron_payload_conflict_text_is_what_we_classify() {
        let store = mem_store().await;
        let a = task_envelope(A, B, msg(0, 0), "c", "t-1", &task()).unwrap();
        store.append_envelope(&a).await.unwrap();
        let b = task_envelope(A, B, msg(0, 0), "c", "t-2", &task()).unwrap();
        let typed = store.append_envelope(&b).await.unwrap_err();
        assert!(matches!(typed, InboxError::PayloadConflict { .. }));
        let kernel = store
            .append_json(crate::inbox::INBOX_STREAM, &crate::inbox::l16_json(&b))
            .await
            .unwrap_err();
        assert!(is_payload_conflict(&kernel.to_string()), "{kernel}");
        assert!(!is_payload_conflict("stale epoch 0 < 3"));
    }
}
