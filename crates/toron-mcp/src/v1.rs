// governed-by: ADR-0041
// governed-by: ADR-0050
//! The `/v1/*` routes of toron serve. toron serve is the only writer of its
//! store, so every one-shot CLI command and every verb MCP tool
//! ([`crate::tools::verbs`]) runs one of these: the CLI over HTTP (or
//! in-process through [`call`] with no serve running), the MCP tools
//! in-process through [`call`]. One implementation per verb.

use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};

/// Read the next batch of a pin's inbox (and commit the cursor unless
/// `peek`).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Next {
    pub project: String,
    /// The reading pin.
    pub who: String,
    /// Only this stream of the inbox.
    pub stream: Option<String>,
    /// Read without committing the cursor.
    #[serde(default)]
    pub peek: bool,
    /// Report whether an urgent message is pending (`urgent_pending`).
    #[serde(default)]
    pub urgent: bool,
}

/// Post to a project board channel.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct BoardPost {
    pub project: String,
    #[serde(default = "default_board_channel")]
    pub channel: String,
    /// The posting pin.
    pub author: String,
    pub body: String,
    /// Pins the post mentions.
    #[serde(default)]
    pub mentions: Vec<String>,
    /// Refused unless public: secret traffic goes by `send_message`.
    pub sensitivity: Option<String>,
}

/// Read a board channel after `since_seq`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct BoardRead {
    pub project: String,
    #[serde(default = "default_board_channel")]
    pub channel: String,
    #[serde(default)]
    pub since_seq: i64,
    #[serde(default = "default_board_limit")]
    pub limit: i64,
}

/// Wait for a board post after `since_seq` (or one mentioning `recipient`).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct BoardWait {
    pub project: String,
    #[serde(default = "default_board_channel")]
    pub channel: String,
    #[serde(default)]
    pub since_seq: i64,
    /// Only posts that mention `recipient`.
    #[serde(default)]
    pub mentions_only: bool,
    /// The waiting pin.
    pub recipient: Option<String>,
    #[serde(default = "default_board_wait_ms")]
    pub timeout_ms: i64,
}

fn default_board_channel() -> String {
    "main".to_string()
}

const fn default_board_limit() -> i64 {
    50
}

const fn default_board_wait_ms() -> i64 {
    5_000
}

/// A JSON integer as the unsigned count the store takes (negative is 0).
fn unsigned(v: i64) -> u64 {
    u64::try_from(v).unwrap_or(0)
}

async fn v1_next_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<Next>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    let store = match mailbox.inbox_store() {
        Ok(s) => s,
        Err(e) => {
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let reader = match mailbox.comms_npub(&req.project, &req.who).await {
        Ok(r) => r,
        Err(e) => {
            return (
                axum::http::StatusCode::BAD_REQUEST,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let degraded = match mailbox
        .ingest_delivered_mail(&req.project, &req.who, &store)
        .await
    {
        Ok(_) => None,
        Err(e) => Some(format!("{e:#}")),
    };
    let batch = match store.next(&reader, req.stream.as_deref(), req.peek).await {
        Ok(b) => b,
        Err(e) => {
            return (
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let now_us = mailbox.now_us();
    mailbox
        .record_inbox_poll(&req.project, &req.who, now_us)
        .await;
    if !req.peek {
        let _ = mailbox.note_committed_read(&req.project, &req.who).await;
    }
    let urgent_pending = if req.urgent {
        toron_core::inbox::urgent_pending(&batch.items)
    } else {
        false
    };
    (
        axum::http::StatusCode::OK,
        axum::Json(serde_json::json!({
            "batch": batch,
            "degraded": degraded,
            "urgent_pending": urgent_pending,
        })),
    )
}

/// Answer a delivered message: accept it, or reject it with a reason.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Ack {
    pub project: String,
    /// The recipient pin.
    pub who: String,
    /// The message key (`producer:epoch:seq`).
    pub msg: String,
    pub accept: bool,
    /// Required when rejecting.
    pub reason: Option<String>,
}

/// Mark an accepted task done, citing its evidence.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Done {
    pub project: String,
    /// The assignee pin.
    pub who: String,
    /// The task id.
    pub task: String,
    /// Evidence references (commits, paths, URLs).
    pub evidence: Vec<String>,
}

/// Append one signed envelope to the comms log (captain or operator).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Append {
    /// The envelope JSON.
    pub envelope: String,
    /// Whose fact this is; a captain names its own project.
    #[serde(default)]
    pub project: Option<String>,
    /// Claim a fresh epoch for the producer and start it at seq 0.
    #[serde(default)]
    pub mint: bool,
    /// Sign as toron serve's operator key, replacing `from`.
    #[serde(default)]
    pub as_operator: bool,
}

/// Send one envelope from a pin's outbox (and retry its stuck sends).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct InboxSend {
    pub project: String,
    /// The sending pin; the envelope's `from` must be its key.
    pub who: String,
    /// The envelope JSON; absent only retries stuck sends.
    pub envelope: Option<String>,
}

/// Every message of one task the pin may see.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct InboxTask {
    pub project: String,
    pub who: String,
    pub task: String,
}

/// One message by key (`producer:epoch:seq`).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct InboxMsg {
    pub project: String,
    pub who: String,
    pub key: String,
}

/// A pin in a project (whose inbox cursor to read).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Seat {
    pub project: String,
    pub who: String,
}

/// One comms verb as `toron serve` takes it on `/v1/comms`. Callers send
/// file contents, never paths: the serve reads nothing from a caller's cwd.
#[derive(Debug, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum CommsVerb {
    Ack(Ack),
    Done(Done),
    Append(Append),
    /// Current role facts of a context.
    Roles {
        context: String,
    },
    /// One agent's role fact in a context.
    RoleOf {
        context: String,
        npub: String,
    },
    /// The context's topology fact.
    ContextOf {
        context: String,
    },
    /// The context's `lead@1` row.
    LeadOf {
        context: String,
    },
    /// One reader's inbox levels: head, its own cursor, and the first unread
    /// and first urgent rows after `after` (default: the cursor).
    Levels {
        npub: String,
        after: Option<u64>,
    },
    Send(InboxSend),
    Task(InboxTask),
    Msg(InboxMsg),
    Cursor(Seat),
}

/// Run one comms verb. `Err` is a typed refusal the CLI shows as such.
async fn comms_verb(
    mailbox: &toron_core::mailbox::Mailbox,
    verb: CommsVerb,
) -> anyhow::Result<Result<serde_json::Value, (serde_json::Value, String)>> {
    use toron_core::envelope::{Envelope, MsgId};
    use toron_core::inbox::InboxError;
    let store = mailbox.inbox_store()?;
    let refusal = |e: InboxError| -> anyhow::Result<(serde_json::Value, String)> {
        Ok(match e {
            InboxError::Reject(r) => (serde_json::to_value(&r)?, r.to_string()),
            e @ InboxError::NoSuchDelivery { .. } => ("no_such_delivery".into(), e.to_string()),
            InboxError::Append(e) => ("append".into(), e.to_string()),
            e => return Err(e.into()),
        })
    };
    let out = match verb {
        CommsVerb::Ack(Ack {
            project,
            who,
            msg,
            accept,
            reason,
        }) => {
            let reader = mailbox.comms_npub(&project, &who).await?;
            store
                .ack(&reader, &msg, accept, reason.as_deref())
                .await
                .map(|s| serde_json::json!({"msg": msg, "recipient": reader, "state": s}))
        }
        CommsVerb::Done(Done {
            project,
            who,
            task,
            evidence,
        }) => {
            let reader = mailbox.comms_npub(&project, &who).await?;
            store.done(&reader, &task, &evidence).await.map(|(msg, s)| {
                serde_json::json!({"task": task, "msg": msg, "recipient": reader, "state": s})
            })
        }
        CommsVerb::Append(Append {
            envelope,
            mint,
            as_operator,
            project: _,
        }) => {
            let mut env = match Envelope::from_json(&envelope) {
                Ok(env) => env,
                Err(r) => return Ok(Err(refusal(InboxError::Reject(r))?)),
            };
            if as_operator {
                let Some(op) = mailbox.operator() else {
                    return Ok(Err((
                        "no_operator".into(),
                        "toron serve holds no operator key".into(),
                    )));
                };
                let op = op.public_key().to_hex();
                if env.to == toron_core::envelope::Recipient::Npub(env.from.clone()) {
                    env.to = toron_core::envelope::Recipient::Npub(op.clone());
                }
                env.from.clone_from(&op);
                env.msg.producer = op;
            }
            if mint {
                let claim = store.claim_epoch(&env.msg.producer, "serve").await?;
                env.msg.epoch = claim.epoch;
                env.msg.seq = 0;
            }
            store.append_envelope(&env).await.map(|ap| {
                serde_json::json!({"msg": env.msg.key(), "stream": env.to.stream(), "offset": ap.offset, "replay": ap.replay})
            })
        }
        CommsVerb::Roles { context } => {
            return Ok(Ok(serde_json::to_value(store.roles(&context).await?)?));
        }
        CommsVerb::RoleOf { context, npub } => {
            return Ok(Ok(serde_json::to_value(
                store.role_of(&context, &npub).await?,
            )?));
        }
        CommsVerb::ContextOf { context } => {
            return Ok(Ok(serde_json::to_value(store.context_of(&context).await?)?));
        }
        CommsVerb::LeadOf { context } => {
            return Ok(Ok(serde_json::to_value(store.lead_of(&context).await?)?));
        }
        CommsVerb::Levels { npub, after } => {
            let head = store.head(&npub).await?;
            let cursor = store.cursor(&npub, &npub).await?;
            let after = after.unwrap_or(cursor);
            let unread = store.unread_head(&npub, after).await;
            let urgent = store.pending_urgent(&npub, after).await;
            match unread.and_then(|u| urgent.map(|g| (u, g))) {
                Ok((unread, urgent)) => Ok(serde_json::json!({
                    "head": head, "cursor": cursor, "unread_head": unread, "pending_urgent": urgent,
                })),
                Err(e) => Err(e),
            }
        }
        CommsVerb::Send(InboxSend {
            project,
            who,
            envelope,
        }) => {
            let sender = mailbox.comms_npub(&project, &who).await?;
            let mut sends = Vec::new();
            if let Some(raw) = envelope {
                match Envelope::from_json(&raw) {
                    Ok(env) if env.from == sender => sends.push(env),
                    Ok(env) => {
                        return Ok(Err(refusal(InboxError::Reject(
                            toron_core::delivery::Reject::SenderIsNotProducer {
                                from: env.from,
                                producer: sender,
                            },
                        ))?));
                    }
                    Err(r) => return Ok(Err(refusal(InboxError::Reject(r))?)),
                }
            }
            toron_core::outbox::send_and_recover(store, sender, sends)
                .await
                .map(|r| serde_json::to_value(r).unwrap_or_default())
        }
        CommsVerb::Task(InboxTask { project, who, task }) => {
            let viewer = mailbox.comms_npub(&project, &who).await?;
            store.by_task(&task, &viewer).await.map(|messages| {
                serde_json::json!({"task": task, "viewer": viewer, "count": messages.len(), "messages": messages})
            })
        }
        CommsVerb::Msg(InboxMsg { project, who, key }) => {
            let Some(msg) = MsgId::parse_key(&key) else {
                return Ok(Err((
                    "bad_key".into(),
                    "key must be producer:epoch:seq".into(),
                )));
            };
            let viewer = mailbox.comms_npub(&project, &who).await?;
            store.read_triple(&msg, &viewer).await.map(|found| {
                serde_json::json!({"key": key, "viewer": viewer, "found": found.is_some(), "message": found})
            })
        }
        CommsVerb::Cursor(Seat { project, who }) => {
            let pos = match mailbox.cursor_position(&project, &who).await {
                Ok(pos) => pos,
                Err(e) => return Ok(Err(("cursor".into(), e.to_string()))),
            };
            Ok(serde_json::json!({
                "project": project,
                "agent": who,
                "cursor_us": pos.cursor_us,
                "cursor_ids": pos.cursor_ids,
            }))
        }
    };
    match out {
        Ok(v) => Ok(Ok(v)),
        Err(e) => Ok(Err(refusal(e)?)),
    }
}

/// `/v1/comms`: ack, done and the inbox verbs. 200 with the result, 422 with
/// `{refused, error}` for a typed refusal, 500 for a store failure.
async fn v1_comms_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(verb): axum::Json<CommsVerb>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match comms_verb(&mailbox, verb).await {
        Ok(Ok(v)) => (axum::http::StatusCode::OK, axum::Json(v)),
        Ok(Err((refused, error))) => (
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(serde_json::json!({
                "refused": refused,
                "error": error,
            })),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

/// One `ack-sla-expired` wake per overdue ack-required post.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AckSla {
    pub project: String,
    /// The SLA in seconds (default: the configured one).
    pub sla_secs: Option<i64>,
}

/// Absorb folded-slug agent leftovers, or list them with `dry_run`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Prune {
    pub project: String,
    #[serde(default)]
    pub dry_run: bool,
}

/// Rename an agent; its key and leases follow the new name.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Rename {
    pub project: String,
    pub old_name: String,
    pub new_name: String,
}

/// One receipt by correlation id.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReceiptGet {
    pub corr: String,
}

/// Receipts on record, optionally in one state (owed|acked|resulted).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReceiptList {
    pub state: Option<String>,
}

/// Mark a receipt resulted (the only state set by hand).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ReceiptSet {
    pub corr: String,
    /// Must be `resulted`.
    pub state: String,
    pub result_path: Option<String>,
}

/// Bind `role` to `pin` (alias table plus the signed role charter).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RolePin {
    pub project: String,
    pub role: String,
    pub pin: String,
}

/// A role in a project.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct RoleRef {
    pub project: String,
    pub role: String,
}

/// A project.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ProjectRef {
    pub project: String,
}

/// Sign and publish `pin`'s presence heartbeat.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct PresencePublish {
    pub project: String,
    pub pin: String,
    /// idle | working | blocked | done
    pub state: String,
    pub status: Option<String>,
}

/// Read, set (`pin`) or clear the project's captain alias.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CaptainAlias {
    pub project: String,
    #[serde(default)]
    pub pin: Option<String>,
    #[serde(default)]
    pub clear: bool,
}

/// Operator override: a high-importance message signed by the operator key
/// that contact policy cannot block.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct Overseer {
    pub project: String,
    pub to: Vec<String>,
    /// Default "Operator override".
    pub subject: Option<String>,
    pub body: String,
}

/// Store operations a client may ask of the serve that are not comms verbs.
/// toron serve is the only writer of its store, so every one-shot command
/// that used to open the store itself asks here instead.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum AdminVerb {
    AckSla(AckSla),
    Prune(Prune),
    Rename(Rename),
    /// Upsert the pin → pane bindings a spawn made (flywheel's seat record
    /// publishes them; toron reads them to map panes to agents).
    BindAgents {
        project: String,
        bindings: Vec<toron_core::mailbox::agent_bindings::AgentBinding>,
    },
    /// ADR-0037 W2: register `profile` with the key the pin already holds in
    /// another project. `reused_from` is null when there was nothing to reuse.
    ReusePin {
        project: String,
        key_from: Option<String>,
        profile: toron_core::nostr::identity::AgentProfile,
    },
    /// True when `agent` is registered in `project`, registering it with the
    /// key it holds in another project when it has one (ADR-0037 W2).
    EnsureRegistered {
        project: String,
        agent: String,
    },
    /// The guard's roster: `(spelling, key)` pairs for the roster, `agent`
    /// and every spelling, plus leases from other projects escaping into
    /// `repo`.
    GuardRoster {
        project: String,
        agent: Option<String>,
        spellings: Vec<String>,
        repo: Option<String>,
    },
    /// Send one message with explicit tags (a queued send replays its corr).
    Send {
        project: String,
        sender: String,
        to: Vec<String>,
        #[serde(default)]
        cc: Vec<String>,
        #[serde(default)]
        bcc: Vec<String>,
        subject: String,
        body: String,
        #[serde(default)]
        importance: Option<String>,
        #[serde(default)]
        thread: Option<String>,
        #[serde(default)]
        ack_required: bool,
        #[serde(default)]
        tags: Vec<Vec<String>>,
    },
    Receipt(ReceiptGet),
    Receipts(ReceiptList),
    ReceiptSet(ReceiptSet),
    /// Record one receipt (the doorbell's workspace stamps).
    ReceiptUpsert {
        corr: String,
        state: String,
        #[serde(default)]
        wake: Option<String>,
        #[serde(default)]
        due_at: Option<i64>,
        #[serde(default)]
        result_path: Option<String>,
    },
    /// The pin's comms npub and the head of its inbox log.
    Head {
        project: String,
        who: String,
    },
    /// Operator release of every live lease `holder` holds.
    ReleaseByHolder {
        project: String,
        requestor: String,
        holder: String,
        #[serde(default)]
        notify_previous: bool,
    },
    RolePin(RolePin),
    /// Clear `role`'s pin; returns the pin it held.
    RoleUnpin(RoleRef),
    /// Every role pin of a project.
    RoleList(ProjectRef),
    PresencePublish(PresencePublish),
    /// The last heartbeat per agent inside the presence TTL.
    PresenceList(ProjectRef),
    /// How many open jobs name `assignee`.
    OpenJobs {
        project: String,
        assignee: String,
    },
    CaptainAlias(CaptainAlias),
    Overseer(Overseer),
    /// The project's roster.
    Agents(ProjectRef),
    /// The project's live leases.
    Leases(ProjectRef),
    /// The size of `agent`'s inbox and how much of it is unread.
    InboxCounts {
        project: String,
        agent: String,
    },
    /// How many wake publishes this serve has failed.
    Counters,
}

async fn admin_verb(
    mailbox: &toron_core::mailbox::Mailbox,
    verb: AdminVerb,
) -> anyhow::Result<serde_json::Value> {
    use serde_json::json;
    Ok(match verb {
        AdminVerb::AckSla(AckSla { project, sla_secs }) => {
            let expired = mailbox
                .check_ack_sla_expired(&project, sla_secs.and_then(|s| u64::try_from(s).ok()))
                .await?;
            json!({ "project": project, "expired": expired })
        }
        AdminVerb::Prune(Prune {
            project,
            dry_run: true,
        }) => {
            json!({ "would_absorb": mailbox.folded_slug_leftovers_for(&project).await? })
        }
        AdminVerb::Prune(Prune {
            project,
            dry_run: false,
        }) => {
            let r = mailbox.prune_folded_slugs(&project).await?;
            json!({ "removed": r.removed, "kept": r.kept, "held": r.held })
        }
        AdminVerb::BindAgents { project, bindings } => {
            let pool = mailbox
                .index_pool()
                .ok_or_else(|| anyhow::anyhow!("agent bindings need the index pool"))?;
            let now_us = mailbox.now_us();
            for binding in &bindings {
                toron_core::mailbox::agent_bindings::upsert(pool, &project, binding, now_us)
                    .await?;
            }
            json!({ "project": project, "bound": bindings.len() })
        }
        AdminVerb::Rename(Rename {
            project,
            old_name,
            new_name,
        }) => {
            let r = mailbox.rename_agent(&project, &old_name, &new_name).await?;
            json!({
                "project": r.project_slug,
                "old_name": r.old_name,
                "new_name": r.new_name,
                "pubkey": r.pubkey,
                "leases_repointed": r.leases_repointed,
            })
        }
        AdminVerb::ReusePin {
            project,
            key_from,
            profile,
        } => {
            let from = mailbox
                .pin_reuse_source(&project, &profile.name, key_from.as_deref())
                .await?;
            if let Some(from) = &from {
                let proof = mailbox
                    .prove_pin_possession(from, &profile.name, &project)
                    .await?;
                mailbox
                    .register_agent_reusing(&project, &profile, from, &proof)
                    .await?;
            }
            json!({ "reused_from": from })
        }
        AdminVerb::EnsureRegistered { project, agent } => {
            let mut registered = mailbox.agent_registered(&project, &agent).await;
            if !registered
                && let Some(from) = mailbox.pin_reuse_source(&project, &agent, None).await?
            {
                let proof = mailbox
                    .prove_pin_possession(&from, &agent, &project)
                    .await?;
                let profile = toron_core::nostr::identity::AgentProfile::new(&agent);
                registered = mailbox
                    .register_agent_reusing(&project, &profile, &from, &proof)
                    .await
                    .is_ok();
            }
            json!({ "registered": registered })
        }
        AdminVerb::GuardRoster {
            project,
            agent,
            spellings,
            repo,
        } => {
            let mut keys: Vec<(String, String)> = Vec::new();
            if let Ok(roster) = mailbox
                .list_agents(&project, toron_core::mailbox::ListAgentsOptions::default())
                .await
            {
                keys.extend(roster.into_iter().map(|w| (w.name, w.npub)));
            }
            if let Some(name) = &agent
                && let Some(pk) = mailbox.agent_pubkey_hex(&project, name).await
            {
                keys.push((name.clone(), pk));
            }
            let mut wanted = spellings;
            wanted.extend(agent);
            wanted.sort_unstable();
            wanted.dedup();
            for spelling in wanted {
                if spelling.trim().is_empty() || keys.iter().any(|(s, _)| *s == spelling) {
                    continue;
                }
                if let Ok(who) = mailbox.whois(&project, &spelling).await {
                    keys.push((spelling, who.npub.clone()));
                    keys.push((who.name, who.npub));
                }
            }
            let foreign = match repo {
                Some(repo) => mailbox
                    .active_reservations_escaping_into(&project, &repo)
                    .await
                    .unwrap_or_default(),
                None => Vec::new(),
            };
            json!({ "keys": keys, "foreign": foreign })
        }
        AdminVerb::Send {
            project,
            sender,
            to,
            cc,
            bcc,
            subject,
            body,
            importance,
            thread,
            ack_required,
            tags,
        } => {
            let extra_tags = tags
                .iter()
                .map(|t| toron_core::nostr::Tag::parse(t.iter().map(String::as_str)))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| anyhow::anyhow!("send tag: {e}"))?;
            let sent = mailbox
                .send_message(&toron_core::mailbox::SendMessage {
                    project_slug: project,
                    sender_name: sender,
                    to,
                    subject,
                    body_md: body,
                    cc,
                    bcc,
                    importance,
                    thread_id: thread,
                    ack_required,
                    extra_tags,
                    ..Default::default()
                })
                .await?;
            json!({ "count": sent.count, "verified_sender": sent.verified_sender })
        }
        AdminVerb::Receipt(ReceiptGet { corr }) => {
            let r = mailbox.receipt_store()?.get(&corr).await?;
            json!({ "corr": corr, "receipt": r.as_ref().map(receipt_json) })
        }
        AdminVerb::Receipts(ReceiptList { state }) => {
            use toron_core::mailbox::receipts::ReceiptState;
            let state = state
                .as_deref()
                .map(ReceiptState::parse)
                .transpose()
                .map_err(anyhow::Error::msg)?;
            let all = mailbox.receipt_store()?.list(state).await?;
            json!({ "receipts": all.iter().map(receipt_json).collect::<Vec<_>>() })
        }
        AdminVerb::ReceiptSet(ReceiptSet {
            corr,
            state,
            result_path,
        }) => {
            if state != "resulted" {
                anyhow::bail!("receipt set only takes state resulted (got {state})");
            }
            let corr = <toron_core::mailbox::Corr as std::str::FromStr>::from_str(&corr)
                .map_err(|e| anyhow::anyhow!("invalid corr: {e}"))?;
            let receipt = mailbox
                .receipt_store()?
                .set_resulted(&corr, result_path, mailbox.now_us() / 1000)
                .await?;
            receipt_json(&receipt)
        }
        AdminVerb::ReceiptUpsert {
            corr,
            state,
            wake,
            due_at,
            result_path,
        } => {
            use toron_core::mailbox::receipts::{Receipt, ReceiptState};
            let receipt = Receipt {
                corr,
                state: ReceiptState::parse(&state).map_err(anyhow::Error::msg)?,
                wake: wake
                    .as_deref()
                    .map(toron_core::mailbox::send_tags::Wake::parse)
                    .transpose()?,
                due_at,
                result_path,
                updated_at: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
            };
            mailbox.receipt_store()?.upsert(&receipt).await?;
            receipt_json(&receipt)
        }
        AdminVerb::Head { project, who } => {
            let npub = mailbox.comms_npub(&project, &who).await?;
            let head = mailbox.inbox_store()?.head(&npub).await?;
            json!({ "npub": npub, "head": head })
        }
        AdminVerb::ReleaseByHolder {
            project,
            requestor,
            holder,
            notify_previous,
        } => {
            use toron_core::json::ToJson as _;
            mailbox
                .release_by_holder(&project, &requestor, &holder, notify_previous)
                .await?
                .to_json()
        }
        AdminVerb::RolePin(RolePin { project, role, pin }) => {
            let pin = mailbox.set_role_pin(&project, &role, &pin).await?;
            json!({ "project": project, "role": role, "pin": pin })
        }
        AdminVerb::RoleUnpin(RoleRef { project, role }) => {
            let previous = mailbox.clear_role_pin(&project, &role).await?;
            json!({ "project": project, "role": role, "cleared": previous.is_some(), "previous": previous })
        }
        AdminVerb::RoleList(ProjectRef { project }) => {
            let roles: Vec<_> = mailbox
                .list_role_pins(&project)
                .await?
                .into_iter()
                .map(|(role, pin)| json!({ "role": role, "pin": pin }))
                .collect();
            json!({ "project": project, "roles": roles })
        }
        AdminVerb::PresencePublish(PresencePublish {
            project,
            pin,
            state,
            status,
        }) => {
            use toron_core::nostr::presence::PresenceState;
            let state = match state.as_str() {
                "idle" => PresenceState::Idle,
                "working" => PresenceState::Working,
                "blocked" => PresenceState::Blocked,
                "done" => PresenceState::Done,
                other => anyhow::bail!(
                    "unknown presence state {other:?} (want idle|working|blocked|done)"
                ),
            };
            serde_json::to_value(
                mailbox
                    .publish_presence(&project, &pin, state, status)
                    .await?,
            )?
        }
        AdminVerb::PresenceList(ProjectRef { project }) => {
            let ttl = std::env::var("TORON_PRESENCE_TTL_SECS")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(60);
            let rows = toron_core::bus::presence::read_spool(
                &toron_core::bus::presence::spool_path(&toron_core::config::mailbox_root(
                    mailbox.data_dir(),
                )),
                Some(&project),
                toron_core::nostr::Timestamp::now().as_secs(),
                std::time::Duration::from_secs(ttl),
            );
            json!({ "rows": rows })
        }
        AdminVerb::Agents(ProjectRef { project }) => {
            let agents = mailbox
                .list_agents(&project, toron_core::mailbox::ListAgentsOptions::default())
                .await?;
            json!({ "agents": agents })
        }
        AdminVerb::Leases(ProjectRef { project }) => {
            json!({ "leases": mailbox.list_file_reservations(&project, None, None).await? })
        }
        AdminVerb::InboxCounts { project, agent } => {
            let rows = mailbox
                .fetch_inbox(&toron_core::mailbox::FetchInbox {
                    project_slug: project,
                    agent_name: agent,
                    limit: Some(200),
                    include_bodies: false,
                    ..Default::default()
                })
                .await?;
            let unread = rows.iter().filter(|r| r.read_ts_us.is_none()).count();
            json!({ "total": rows.len(), "unread": unread })
        }
        AdminVerb::Counters => {
            json!({ "wake_publish_failures": mailbox.wake_publish_failures() })
        }
        AdminVerb::OpenJobs { project, assignee } => {
            json!({ "count": count_open_jobs(mailbox, &project, &assignee).await? })
        }
        AdminVerb::CaptainAlias(CaptainAlias {
            project,
            pin,
            clear,
        }) => {
            if clear {
                let previous = mailbox.clear_captain_alias(&project).await?;
                json!({ "project": project, "captain": null, "previous": previous })
            } else {
                if let Some(pin) = &pin {
                    mailbox.set_captain_alias(&project, pin).await?;
                }
                let captain = mailbox.captain_alias(&project).await?;
                let mode = mailbox.project_identity_mode(&project).await;
                json!({ "project": project, "captain": captain, "identity_mode": mode.as_str() })
            }
        }
        AdminVerb::Overseer(Overseer {
            project,
            to,
            subject,
            body,
        }) => {
            use toron_core::json::ToJson as _;
            mailbox
                .send_message(&toron_core::mailbox::SendMessage {
                    project_slug: project,
                    to,
                    subject: subject.unwrap_or_else(|| "Operator override".into()),
                    body_md: format!(
                        "Operator override. Pause current work, handle this, then resume.\n\n{body}"
                    ),
                    importance: Some("high".into()),
                    overseer: true,
                    ..Default::default()
                })
                .await?
                .to_json()
        }
    })
}

/// Open kind-43001 jobs in `project` assigned to `assignee`: a request whose
/// folded state is still open.
async fn count_open_jobs(
    mailbox: &toron_core::mailbox::Mailbox,
    project: &str,
    assignee: &str,
) -> anyhow::Result<usize> {
    use toron_core::nostr::kinds::{
        JOB_ACCEPTED, JOB_CANCEL, JOB_ERROR, JOB_PROGRESS, JOB_REQUEST, JOB_RESULT, toron_kind,
    };
    use toron_workflow::jobs::{JobRequest, JobState, job_state};
    let filter = toron_core::nostr::Filter::new().kinds([
        toron_kind(JOB_REQUEST),
        toron_kind(JOB_ACCEPTED),
        toron_kind(JOB_PROGRESS),
        toron_kind(JOB_RESULT),
        toron_kind(JOB_CANCEL),
        toron_kind(JOB_ERROR),
    ]);
    let events = toron_core::mailbox::collect_replay(mailbox.bus().as_ref(), filter).await?;
    let in_project = |ev: &toron_core::nostr::Event| {
        ev.tags
            .iter()
            .find_map(|t| {
                let c = t.content()?;
                (t.kind() == "t" && !c.starts_with("toron:")).then_some(c)
            })
            .is_none_or(|slug| slug == project)
    };
    let assigned = |ev: &toron_core::nostr::Event| {
        ev.tags
            .iter()
            .find(|t| t.kind() == "assignee")
            .and_then(|t| t.content())
            .map(str::to_string)
            .or_else(|| {
                serde_json::from_str::<JobRequest>(&ev.content)
                    .ok()
                    .and_then(|r| r.assignee)
            })
    };
    Ok(events
        .iter()
        .filter(|ev| ev.kind.as_u16() == JOB_REQUEST && in_project(ev))
        .filter(|ev| assigned(ev).as_deref() == Some(assignee))
        .filter(|ev| matches!(job_state(ev.id, &events), JobState::Open))
        .count())
}

use crate::plane::receipt_json;

/// `/v1/admin`: one [`AdminVerb`]. 200 with the result, 500 with `{error}`.
async fn v1_admin_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(verb): axum::Json<AdminVerb>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match admin_verb(&mailbox, verb).await {
        Ok(v) => (axum::http::StatusCode::OK, axum::Json(v)),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

/// `/v1/task/send`: append one `task@1` per recipient, exactly once per
/// `(sender, task id, recipient)`. toron serve is the only writer of the
/// comms log, so every task send lands here.
async fn v1_task_send_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<toron_core::comms_task::TaskSend>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    use toron_core::comms_task::{SendFailure, send_task};
    let store = match mailbox.inbox_store() {
        Ok(s) => s,
        Err(e) => {
            return (
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            );
        }
    };
    let intents = mailbox.data_dir().join(".serve");
    match send_task(&mailbox, &store, &intents, &req).await {
        Ok(rows) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!({ "rows": rows })),
        ),
        Err(SendFailure::Refused(r)) => (
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(serde_json::json!({ "refused": r, "error": r.to_string() })),
        ),
        Err(SendFailure::Store(e)) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

async fn v1_board_post_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<BoardPost>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match mailbox
        .board_post(
            &req.project,
            &req.channel,
            &req.author,
            &req.body,
            &req.mentions,
            req.sensitivity.as_deref(),
        )
        .await
    {
        Ok(msg) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!(msg)),
        ),
        Err(e)
            if e.downcast_ref::<toron_core::mailbox::board::BoardRefusal>()
                .is_some() =>
        {
            (
                axum::http::StatusCode::BAD_REQUEST,
                axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
            )
        }
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

async fn v1_board_read_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<BoardRead>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match mailbox
        .board_read(
            &req.project,
            &req.channel,
            unsigned(req.since_seq),
            usize::try_from(req.limit).unwrap_or(0),
        )
        .await
    {
        Ok(res) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!(res)),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

async fn v1_board_wait_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(req): axum::Json<BoardWait>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match mailbox
        .board_wait(
            &req.project,
            &req.channel,
            unsigned(req.since_seq),
            req.mentions_only,
            req.recipient.as_deref(),
            unsigned(req.timeout_ms),
        )
        .await
    {
        Ok(res) => (
            axum::http::StatusCode::OK,
            axum::Json(serde_json::json!(res)),
        ),
        Err(e) => (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            axum::Json(serde_json::json!({ "error": format!("{e:#}") })),
        ),
    }
}

pub fn router(mailbox: toron_core::mailbox::Mailbox) -> axum::Router {
    axum::Router::new()
        .route("/v1/next", axum::routing::post(v1_next_handler))
        .route("/v1/task/send", axum::routing::post(v1_task_send_handler))
        .route("/v1/comms", axum::routing::post(v1_comms_handler))
        .route("/v1/admin", axum::routing::post(v1_admin_handler))
        .route("/v1/board/post", axum::routing::post(v1_board_post_handler))
        .route("/v1/board/read", axum::routing::post(v1_board_read_handler))
        .route("/v1/board/wait", axum::routing::post(v1_board_wait_handler))
        .route("/v1/plane", axum::routing::post(v1_plane_handler))
        .route(
            "/v1/watch",
            axum::routing::post(crate::watch::v1_watch_handler),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            mailbox.clone(),
            crate::seat_gate::v1_gate,
        ))
        .with_state(mailbox)
}

/// Run one `/v1/*` call against `mailbox` in this process, through the
/// same router `toron serve` exposes, so a CLI with no daemon and the daemon
/// share one implementation of every verb.
pub async fn call(
    mailbox: &toron_core::mailbox::Mailbox,
    path: &str,
    body: &serde_json::Value,
) -> anyhow::Result<(u16, serde_json::Value)> {
    use tower::ServiceExt as _;
    let req = axum::http::Request::builder()
        .method("POST")
        .uri(path)
        .header("content-type", "application/json")
        .body(axum::body::Body::from(body.to_string()))?;
    let resp = router(mailbox.clone()).oneshot(req).await?;
    let status = resp.status().as_u16();
    let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX).await?;
    // A body axum rejects before a handler runs comes back as plain text.
    let v = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| serde_json::json!({ "error": String::from_utf8_lossy(&bytes) }));
    Ok((status, v))
}

/// `/v1/plane`: one [`crate::plane::PlaneVerb`]. 200 with the result, 400
/// `{error, usage: true}` for a request the caller got wrong, 422
/// `{refused: "plane", error}` for anything the plane refuses.
async fn v1_plane_handler(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    axum::Json(verb): axum::Json<crate::plane::PlaneVerb>,
) -> (axum::http::StatusCode, axum::Json<serde_json::Value>) {
    match crate::plane::run(&mailbox, verb).await {
        Ok(v) => (axum::http::StatusCode::OK, axum::Json(v)),
        Err(e) if e.downcast_ref::<crate::plane::Usage>().is_some() => (
            axum::http::StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({ "error": format!("{e:#}"), "usage": true })),
        ),
        Err(e) => (
            axum::http::StatusCode::UNPROCESSABLE_ENTITY,
            axum::Json(serde_json::json!({ "refused": "plane", "error": format!("{e:#}") })),
        ),
    }
}
