// governed-by: ADR-0020
// governed-by: ADR-0023
// governed-by: ADR-0050
#![forbid(unsafe_code)]

//! The shared plane verbs (ADR-0020 Spec 2): channels and reactions
//! (plane S), jobs (plane J) and waiting on a receipt. toron serve is the
//! only writer of its store, so these run there: the CLI sends one
//! [`PlaneVerb`] to `/v1/plane` and the MCP tools of the same names call the
//! same route, so the two surfaces share one implementation.
//!
//! Plane P (private NIP-17 gift-wrap) stays `send_message`. These verbs
//! never gift-wrap: kind-9 posts are plaintext to channel members.
//!
//! Identity (ADR-0018): writes sign with the acting agent's REGISTERED key
//! (ncryptsec under `{project}/agents/{name}/key.ncryptsec`). An unknown
//! agent is a [`Usage`] error; no write path generates a key.
//!
//! Channel lifecycle is persisted on the bus so the in-memory `ChannelStore`
//! rebuilds from replay: kind 39000 group metadata (close adds `closed`),
//! kind 39002 member snapshots, legacy 40/41 ingested. Posts (kind 9) and
//! reactions (kind 7) ride the bus as their own events.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::Context;
use nostr::prelude::{Event, EventId, Keys, Kind, PublicKey, Tag, Timestamp};
use rmcp::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use toron_core::bus::{Bus, Filter, SubscriptionEvent};
use toron_core::mailbox::{Mailbox, aliases, collect_replay};
use toron_core::nostr::event::build_event;
use toron_core::nostr::kinds::toron_kind;
use toron_workflow::channels::{
    CHANNEL_CREATE_LEGACY, CHANNEL_MESSAGE, CHANNEL_MESSAGE_LEGACY, CHANNEL_METADATA_LEGACY,
    ChannelStore, REACTION, order_lifecycle_events,
};
use toron_workflow::coalesce::MentionCoalescer;
use toron_workflow::jobs::{
    ClaimArrivals, JobError, JobRequest, JobResult, JobState, build_job_cancel, build_job_claim,
    build_job_error, build_job_progress, build_job_result, claim_author_conflict, first_claimer,
    first_claimer_by_arrival, job_parent, job_state, job_state_by_arrival,
};
use toron_workflow::mention::{build_job_from_coalesced, wire_mention_dispatch};

/// A request the caller got wrong (unknown agent, bad flag combination):
/// `/v1/plane` answers 400 and the CLI exits 2.
#[derive(Debug)]
pub struct Usage(pub String);

impl std::fmt::Display for Usage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Usage {}

/// Kinds whose arrival re-checks the receipt store during [`Wait`]: the
/// store is the truth, the bus is the wake.
pub const WAIT_WAKE_KINDS: &[u16] = &[9, 14, 1059, 20001, 30013, 43001, 43004, 30031, 39002];

/// Create a channel (kind 39000, signed by the creator).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChannelCreate {
    pub project: String,
    /// Creating agent's registered pin.
    pub who: String,
    /// Channel id (the `h` tag).
    pub channel: String,
    /// Display name.
    pub name: String,
    /// Private channel: only members read it.
    #[serde(default)]
    pub private: bool,
}

/// Join a channel (kind 39002 member snapshot).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChannelJoin {
    pub project: String,
    pub who: String,
    pub channel: String,
    /// Succeed without a new snapshot when already a member.
    #[serde(default)]
    pub if_missing: bool,
}

/// Leave, close (creator only) or purge (creator or operator, closed
/// channels only) a channel.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChannelAct {
    pub project: String,
    pub who: String,
    pub channel: String,
}

/// List channels; private ones show only to a member named in `who`.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChannelList {
    pub project: String,
    pub who: Option<String>,
    /// Include closed channels.
    #[serde(default)]
    pub all: bool,
}

/// A channel's members.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChannelMembers {
    pub project: String,
    pub channel: String,
}

/// Post to a channel (kind 9). Each name in `mention` must appear as
/// `@name` in the body; a mention dispatches a 43001 job to that agent.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChannelPost {
    pub project: String,
    pub who: String,
    pub channel: String,
    pub body: String,
    /// Split a long body into numbered posts of at most 700 characters.
    #[serde(default)]
    pub split: bool,
    #[serde(default)]
    pub mention: Vec<String>,
    /// Seconds to wait until each post reads back from the channel; the
    /// call fails when it does not.
    pub wait_ack: Option<i64>,
}

/// Read a channel's posts and reactions, newest first.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct ChannelRead {
    pub project: String,
    pub who: String,
    pub channel: String,
    pub limit: Option<i64>,
    /// RFC 3339 time or a relative offset (`30s`, `15m`, `6h`, `7d`).
    pub since: Option<String>,
    /// Only this agent's events, with a delivered-post count.
    pub author: Option<String>,
}

/// React to a channel post (kind 7).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct React {
    pub project: String,
    pub who: String,
    /// Event id of the post.
    pub to: String,
    pub emoji: String,
    /// The post's channel; looked up from the post when absent.
    pub channel: Option<String>,
}

/// Job state filter.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStateFilter {
    Open,
    Claimed,
    Done,
    Error,
}

/// List jobs in a project, newest first.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct JobList {
    pub project: String,
    pub who: Option<String>,
    pub assignee: Option<String>,
    pub state: Option<JobStateFilter>,
}

/// One job by its 43001 request id.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct JobShow {
    pub project: String,
    pub job_id: String,
}

/// Claim, or cancel (requester or operator only), a job.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct JobAct {
    pub project: String,
    pub who: String,
    pub job_id: String,
}

/// Report progress on a claimed job (43003).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct JobProgress {
    pub project: String,
    pub who: String,
    pub job_id: String,
    pub body: String,
}

/// Result status.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Ok,
    Failed,
}

/// Report a job's result (43004).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct JobResultReport {
    pub project: String,
    pub who: String,
    pub job_id: String,
    pub status: JobStatus,
    pub body: Option<String>,
    /// Witness JSON object recorded with the result.
    pub witness: Option<Value>,
}

/// Report a job error (43006).
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct JobErrorReport {
    pub project: String,
    pub who: String,
    pub job_id: String,
    pub message: String,
}

/// Wait until the receipt for `corr` exists, then return it.
#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Wait {
    pub project: String,
    pub corr: String,
    /// Seconds (default 30; 0 waits without limit).
    pub timeout: Option<i64>,
}

/// One plane verb as `/v1/plane` takes it.
#[derive(Debug, Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum PlaneVerb {
    ChannelCreate(ChannelCreate),
    ChannelJoin(ChannelJoin),
    ChannelLeave(ChannelAct),
    ChannelClose(ChannelAct),
    ChannelPurge(ChannelAct),
    ChannelList(ChannelList),
    ChannelMembers(ChannelMembers),
    ChannelPost(ChannelPost),
    ChannelRead(ChannelRead),
    React(React),
    JobList(JobList),
    JobShow(JobShow),
    JobClaim(JobAct),
    JobProgress(JobProgress),
    JobResult(JobResultReport),
    JobError(JobErrorReport),
    JobCancel(JobAct),
    Wait(Wait),
}

/// Run one plane verb.
pub async fn run(mailbox: &Mailbox, verb: PlaneVerb) -> anyhow::Result<Value> {
    match verb {
        PlaneVerb::ChannelCreate(a) => channel_create(mailbox, a).await,
        PlaneVerb::ChannelJoin(a) => channel_join(mailbox, a).await,
        PlaneVerb::ChannelLeave(a) => channel_leave(mailbox, a).await,
        PlaneVerb::ChannelClose(a) => channel_close(mailbox, a).await,
        PlaneVerb::ChannelPurge(a) => channel_purge(mailbox, a).await,
        PlaneVerb::ChannelList(a) => channel_list(mailbox, a).await,
        PlaneVerb::ChannelMembers(a) => {
            let store = rebuild_store(mailbox, &a.project).await?;
            Ok(json!({ "channel_id": a.channel, "members": store.members(&a.channel) }))
        }
        PlaneVerb::ChannelPost(a) => channel_post(mailbox, a).await,
        PlaneVerb::ChannelRead(a) => channel_read(mailbox, a).await,
        PlaneVerb::React(a) => react(mailbox, a).await,
        PlaneVerb::JobList(a) => job_list(mailbox, a).await,
        PlaneVerb::JobShow(a) => {
            let events = collect_jobs(mailbox, &a.project).await?;
            let job = request_from(&events, &a.project, &a.job_id)?;
            let arrivals = claim_arrivals(mailbox.bus().as_ref(), &events).await?;
            Ok(job_row(&job, &events, arrivals.as_ref()))
        }
        PlaneVerb::JobClaim(a) => job_claim(mailbox, a).await,
        PlaneVerb::JobProgress(a) => {
            let (keys, job) = job_actor(mailbox, &a.project, &a.who, &a.job_id).await?;
            let ev = build_job_progress(&keys, job, &a.body, Timestamp::now())?;
            mailbox.bus().publish(ev.clone()).await?;
            Ok(json!({ "job_id": a.job_id, "kind": 43003, "event_id": ev.id.to_hex() }))
        }
        PlaneVerb::JobResult(a) => job_result(mailbox, a).await,
        PlaneVerb::JobError(a) => {
            let (keys, job) = job_actor(mailbox, &a.project, &a.who, &a.job_id).await?;
            let err = JobError { message: a.message };
            let ev = build_job_error(&keys, job, &err, Timestamp::now())?;
            mailbox.bus().publish(ev.clone()).await?;
            Ok(json!({ "job_id": a.job_id, "kind": 43006, "event_id": ev.id.to_hex() }))
        }
        PlaneVerb::JobCancel(a) => job_cancel(mailbox, a).await,
        PlaneVerb::Wait(a) => wait(mailbox, a).await,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

/// The project slug an event is scoped to (`toron:`-prefixed `t` values are
/// internal markers, not slugs).
fn event_project(ev: &Event) -> Option<&str> {
    ev.tags.iter().find_map(|t| {
        let c = t.content()?;
        (t.kind() == "t" && !c.starts_with("toron:")).then_some(c)
    })
}

/// Project-scoped events must match the slug; un-scoped events (reactions,
/// DM-path jobs) pass through.
fn in_project(ev: &Event, project: &str) -> bool {
    event_project(ev).is_none_or(|slug| slug == project)
}

/// Every stored event matching `filter`, drained to the replay marker.
async fn collect_trusted(bus: &dyn Bus, filter: Filter) -> anyhow::Result<Vec<Event>> {
    let mut sub = bus.subscribe_trusted(filter).await?;
    let mut events = Vec::new();
    while let Some(SubscriptionEvent::Event(e)) = sub.next().await {
        events.push(e);
    }
    Ok(events)
}

/// `name`'s registered key (ADR-0018); an unknown name is a [`Usage`] error.
async fn resolve_agent(mailbox: &Mailbox, project: &str, name: &str) -> anyhow::Result<Keys> {
    let whois = mailbox
        .whois(project, name)
        .await
        .map_err(|_| Usage(format!("unknown agent name: {name} for project {project}")))?;
    let canonical = mailbox.canonical_project(project).await;
    let path = aliases::project_root(mailbox.data_dir(), &canonical)
        .join("agents")
        .join(&whois.name)
        .join("key.ncryptsec");
    toron_core::keys::load_encrypted_key(&path, "toron-dev").map_err(|e| {
        anyhow::anyhow!(
            "agent {} has no usable local key at {} ({e}); register the agent first",
            whois.name,
            path.display()
        )
    })
}

/// `name`'s public key; an unknown name is a [`Usage`] error naming `what`.
async fn agent_pubkey(
    mailbox: &Mailbox,
    project: &str,
    name: &str,
    what: &str,
) -> anyhow::Result<PublicKey> {
    let whois = mailbox
        .whois(project, name)
        .await
        .map_err(|_| Usage(format!("unknown {what}: {name} for project {project}")))?;
    PublicKey::from_hex(&whois.npub).context("whois npub parses")
}

/// Rebuild the channel store from bus lifecycle events (39000/39002, legacy
/// 40/41). Lenient: a malformed event is skipped. The TUI reads the same
/// projection.
pub async fn rebuild_store(mailbox: &Mailbox, project: &str) -> anyhow::Result<ChannelStore> {
    let store = ChannelStore::new();
    let filter = Filter::new()
        .kinds([
            Kind::GroupMetadata,
            Kind::GroupMembers,
            toron_kind(CHANNEL_CREATE_LEGACY),
            toron_kind(CHANNEL_METADATA_LEGACY),
        ])
        .hashtag(project);
    let events = collect_replay(mailbox.bus().as_ref(), filter).await?;
    for ev in order_lifecycle_events(events) {
        let _ = store.apply_lifecycle(&ev);
    }
    Ok(store)
}

/// The `h` tag of an event (channel binding).
fn event_channel(ev: &Event) -> Option<String> {
    ev.tags
        .iter()
        .find(|t| t.kind() == "h")
        .and_then(|t| t.content())
        .map(str::to_string)
}

/// One channel's posts and reactions (kind 9/42 + 7), project-scoped,
/// newest first. Shared by `channel_read` and the TUI's post pane.
pub async fn collect_channel_events(
    mailbox: &Mailbox,
    project: &str,
    channel_id: &str,
    since_secs: u64,
) -> anyhow::Result<Vec<Event>> {
    let filter = Filter::new()
        .kinds([
            toron_kind(CHANNEL_MESSAGE),
            toron_kind(CHANNEL_MESSAGE_LEGACY),
            toron_kind(REACTION),
        ])
        .custom_tag(nostr::filter::SingleLetterTag::LOWERCASE_H, channel_id);
    let mut events = collect_trusted(mailbox.bus().as_ref(), filter).await?;
    events.retain(|ev| {
        in_project(ev, project)
            && ev.created_at.as_secs() >= since_secs
            && event_channel(ev).as_deref() == Some(channel_id)
    });
    events.sort_by_key(|ev| std::cmp::Reverse(ev.created_at.as_secs()));
    Ok(events)
}

/// `since` (RFC 3339 or relative offset) to unix seconds. `last` has no
/// high-water cursor here and fails instead of meaning 0.
fn parse_since(s: &str) -> anyhow::Result<u64> {
    let spec = toron_core::time_spec::parse(s).map_err(|e| Usage(format!("since {e}")))?;
    let now_secs = now_ms() / 1000;
    Ok(spec
        .resolve_since(now_secs, None)
        .map_err(|e| Usage(format!("since {e}")))?)
}

fn tag(parts: [&str; 2]) -> Tag {
    Tag::parse(parts).expect("two-part tag")
}

/// Publish channel metadata (kind 39000); `closed` makes it the tombstone.
async fn publish_metadata(
    bus: &dyn Bus,
    keys: &Keys,
    project: &str,
    channel: &str,
    name: &str,
    private: bool,
    closed: bool,
) -> anyhow::Result<Event> {
    let mut tags = vec![
        tag(["d", channel]),
        tag(["h", channel]),
        tag(["name", name]),
        tag(["private", if private { "true" } else { "false" }]),
    ];
    if closed {
        tags.push(tag(["closed", "true"]));
    }
    tags.push(tag(["t", project]));
    let content = if closed {
        "channel-close"
    } else {
        "channel-create"
    };
    let ev = build_event(keys, Kind::GroupMetadata, content, tags, Timestamp::now())?;
    bus.publish(ev.clone()).await?;
    Ok(ev)
}

/// Publish a kind-39002 member snapshot after join/leave.
async fn publish_members(
    bus: &dyn Bus,
    keys: &Keys,
    channel: &str,
    project: &str,
    members: &[String],
) -> anyhow::Result<Event> {
    let mut tags = vec![
        tag(["d", channel]),
        tag(["h", channel]),
        tag(["t", project]),
    ];
    tags.extend(
        members
            .iter()
            .filter_map(|m| PublicKey::from_hex(m).ok())
            .map(Tag::public_key),
    );
    let content = serde_json::to_string(members).unwrap_or_else(|_| "[]".into());
    let ev = build_event(keys, Kind::GroupMembers, content, tags, Timestamp::now())?;
    bus.publish(ev.clone()).await?;
    Ok(ev)
}

async fn channel_create(mailbox: &Mailbox, a: ChannelCreate) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    store.create_channel(
        &keys.public_key(),
        &a.channel,
        &a.name,
        a.private,
        Some(&a.project),
    )?;
    let ev = publish_metadata(
        mailbox.bus().as_ref(),
        &keys,
        &a.project,
        &a.channel,
        &a.name,
        a.private,
        false,
    )
    .await?;
    Ok(json!({
        "channel_id": a.channel,
        "name": a.name,
        "private": a.private,
        "creator": keys.public_key().to_hex(),
        "event_id": ev.id.to_hex(),
    }))
}

async fn channel_join(mailbox: &Mailbox, a: ChannelJoin) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    let member = keys.public_key().to_hex();
    if a.if_missing && store.is_member(&a.channel, &keys.public_key()) {
        return Ok(json!({
            "channel_id": a.channel, "member": member, "event_id": null, "if_missing": true,
        }));
    }
    store
        .join(&a.channel, &keys.public_key())
        .with_context(|| format!("join {} as {}", a.channel, a.who))?;
    let members = store.members(&a.channel);
    let ev = publish_members(
        mailbox.bus().as_ref(),
        &keys,
        &a.channel,
        &a.project,
        &members,
    )
    .await?;
    Ok(json!({ "channel_id": a.channel, "member": member, "event_id": ev.id.to_hex() }))
}

async fn channel_leave(mailbox: &Mailbox, a: ChannelAct) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    store
        .leave(&a.channel, &keys.public_key())
        .with_context(|| format!("leave {} as {}", a.channel, a.who))?;
    let members = store.members(&a.channel);
    let ev = publish_members(
        mailbox.bus().as_ref(),
        &keys,
        &a.channel,
        &a.project,
        &members,
    )
    .await?;
    store.settle_authority(&a.channel);
    Ok(json!({
        "channel_id": a.channel,
        "member": keys.public_key().to_hex(),
        "event_id": ev.id.to_hex(),
        "authority_settled": true,
    }))
}

/// Retire a channel (creator only, idempotent): posts and joins refuse
/// afterwards; history stays until purge.
async fn channel_close(mailbox: &Mailbox, a: ChannelAct) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    let ch = store
        .get(&a.channel)
        .with_context(|| format!("channel not found: {}", a.channel))?;
    store
        .close(&a.channel, &keys.public_key())
        .with_context(|| format!("close channel {} as {}", a.channel, a.who))?;
    let ev = publish_metadata(
        mailbox.bus().as_ref(),
        &keys,
        &a.project,
        &a.channel,
        &ch.name,
        ch.private,
        true,
    )
    .await?;
    store.settle_authority(&a.channel);
    Ok(json!({
        "channel": a.channel,
        "closed": true,
        "already_closed": ch.closed,
        "tombstone_id": ev.id.to_hex(),
        "authority_settled": true,
    }))
}

/// Remove a CLOSED channel's bus events (creator or operator only; audited
/// to `{data_dir}/channel_purge.log`).
async fn channel_purge(mailbox: &Mailbox, a: ChannelAct) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    let ch = store
        .get(&a.channel)
        .with_context(|| format!("channel not found: {}", a.channel))?;
    if !ch.closed {
        anyhow::bail!(
            "channel {} is still open: close it first (lifecycle: open -> closed -> purged)",
            a.channel
        );
    }
    let caller = keys.public_key().to_hex();
    let is_creator = ch.creator == caller;
    let is_operator = mailbox
        .operator()
        .is_some_and(|op| op.public_key().to_hex() == caller);
    if !is_creator && !is_operator {
        anyhow::bail!(
            "purge refused: {} is neither the channel creator nor the operator",
            a.who
        );
    }
    let filter = Filter::new()
        .kinds([
            Kind::GroupMetadata,
            Kind::GroupMembers,
            toron_kind(CHANNEL_CREATE_LEGACY),
            toron_kind(CHANNEL_METADATA_LEGACY),
            toron_kind(CHANNEL_MESSAGE),
            toron_kind(CHANNEL_MESSAGE_LEGACY),
            toron_kind(REACTION),
        ])
        .custom_tag(nostr::filter::SingleLetterTag::LOWERCASE_H, &a.channel);
    let ids: Vec<String> = collect_trusted(mailbox.bus().as_ref(), filter)
        .await?
        .iter()
        .filter(|ev| in_project(ev, &a.project))
        .filter(|ev| event_channel(ev).as_deref() == Some(a.channel.as_str()))
        .map(|ev| ev.id.to_hex())
        .collect();
    let removed = mailbox
        .bus()
        .purge_ids(&ids)
        .await
        .map_err(|e| anyhow::anyhow!("purge failed: {e}"))?;
    let log_path = mailbox.data_dir().join("channel_purge.log");
    let _ = toron_core::jsonl::append_row(
        &log_path,
        &json!({
            "ts": chrono::Utc::now().to_rfc3339(),
            "project": a.project,
            "channel": a.channel,
            "by": a.who,
            "role": if is_creator { "creator" } else { "operator" },
            "removed_events": removed,
        }),
    );
    Ok(json!({
        "channel": a.channel,
        "purged": removed,
        "audit_log": log_path.display().to_string(),
    }))
}

async fn channel_list(mailbox: &Mailbox, a: ChannelList) -> anyhow::Result<Value> {
    let reader = match &a.who {
        Some(name) => Some(agent_pubkey(mailbox, &a.project, name, "agent name").await?),
        None => None,
    };
    let store = rebuild_store(mailbox, &a.project).await?;
    let channels: Vec<Value> = store
        .list()
        .into_iter()
        .filter(|c| {
            (a.all || !c.closed) && (!c.private || reader.as_ref().is_some_and(|r| c.is_member(r)))
        })
        .map(|c| {
            json!({
                "id": c.id,
                "name": c.name,
                "private": c.private,
                "closed": c.closed,
                "project": c.project,
                "creator": c.creator,
                "members": c.members.iter().collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(json!({ "channels": channels }))
}

async fn channel_post(mailbox: &Mailbox, a: ChannelPost) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    let bodies = if a.split {
        toron_workflow::channels::split_channel_post(&a.body, 700)
    } else {
        vec![a.body.clone()]
    };
    let mut posts = Vec::with_capacity(bodies.len());
    for (i, chunk) in bodies.iter().enumerate() {
        posts.push(post_one(mailbox, &store, &keys, &a, chunk, i == 0).await?);
    }
    Ok(json!({ "posts": posts }))
}

/// One kind-9 post plus its mention dispatch.
async fn post_one(
    mailbox: &Mailbox,
    store: &ChannelStore,
    keys: &Keys,
    a: &ChannelPost,
    body: &str,
    with_mentions: bool,
) -> anyhow::Result<Value> {
    let mut mention_pks: Vec<PublicKey> = Vec::new();
    for name in a.mention.iter().filter(|_| with_mentions) {
        if !toron_workflow::mention::body_mentions(body, name) {
            return Err(Usage(format!(
                "mention {name} requires @{name} in the post body: the p tag alone does not \
                 dispatch a 43001 job. Add '@{name}' to the message body."
            ))
            .into());
        }
        mention_pks.push(agent_pubkey(mailbox, &a.project, name, "mention agent").await?);
    }
    let ev = store
        .post(keys, &a.channel, body, &mention_pks)
        .with_context(|| format!("post to channel {}", a.channel))?;
    mailbox.bus().publish(ev.clone()).await?;

    if !a.mention.is_empty() {
        let mut coalescer = MentionCoalescer::with_defaults();
        let mut jobs = wire_mention_dispatch(&ev, &mut coalescer, keys, Some(&a.project), now_ms());
        for batch in coalescer.force_flush_all() {
            if let Ok(job) =
                build_job_from_coalesced(&batch, keys, Some(&a.project), Timestamp::now())
            {
                jobs.push(job);
            }
        }
        for job in jobs {
            mailbox.bus().publish(job).await?;
        }
    }

    let mut verified = false;
    if let Some(secs) = a.wait_ack {
        let timeout = Duration::from_secs(u64::try_from(secs).unwrap_or(0).max(1));
        verified = wait_for_readback(mailbox, &a.channel, &ev.id.to_hex(), timeout).await?;
        if !verified {
            anyhow::bail!(
                "verify-after-send FAILED: event {} was not readable from channel {} \
                 within {timeout:?}; delivery is NOT confirmed",
                ev.id.to_hex(),
                a.channel
            );
        }
    }
    Ok(json!({
        "event_id": ev.id.to_hex(),
        "kind": 9,
        "channel": a.channel,
        "mentions": mention_pks.iter().map(PublicKey::to_hex).collect::<Vec<_>>(),
        "verified": verified,
    }))
}

/// Poll the channel until the just-published event reads back; false on
/// timeout.
async fn wait_for_readback(
    mailbox: &Mailbox,
    channel: &str,
    event_id: &str,
    timeout: Duration,
) -> anyhow::Result<bool> {
    let filter = Filter::new()
        .kinds([toron_kind(CHANNEL_MESSAGE)])
        .custom_tag(nostr::filter::SingleLetterTag::LOWERCASE_H, channel);
    let deadline = Instant::now() + timeout;
    loop {
        let events = collect_trusted(mailbox.bus().as_ref(), filter.clone()).await?;
        if events.iter().any(|ev| ev.id.to_hex() == event_id) {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn channel_read(mailbox: &Mailbox, a: ChannelRead) -> anyhow::Result<Value> {
    let since = a
        .since
        .as_deref()
        .map(parse_since)
        .transpose()?
        .unwrap_or(0);
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    let ch = store
        .get(&a.channel)
        .with_context(|| format!("channel not found: {}", a.channel))?;
    if ch.private && !store.can_read(&a.channel, &keys.public_key()) {
        anyhow::bail!(
            "not a member of private channel {}: membership is the only gate",
            a.channel
        );
    }
    if ch.closed {
        anyhow::bail!(
            "channel {} is closed (retired); history lives until purge",
            a.channel
        );
    }
    let author_pk = match &a.author {
        Some(name) => Some(agent_pubkey(mailbox, &a.project, name, "author agent").await?),
        None => None,
    };
    let mut events = collect_channel_events(mailbox, &a.project, &a.channel, since).await?;
    if let Some(pk) = &author_pk {
        events.retain(|ev| ev.pubkey == *pk);
    }
    if let Some(limit) = a.limit.and_then(|l| usize::try_from(l).ok()) {
        events.truncate(limit);
    }
    let rows: Vec<Value> = events
        .iter()
        .map(|ev| {
            let react_to = ev
                .tags
                .iter()
                .find(|t| t.kind() == "e")
                .and_then(|t| t.content());
            let mentions: Vec<&str> = ev
                .tags
                .iter()
                .filter(|t| t.kind() == "p")
                .filter_map(|t| t.content())
                .collect();
            json!({
                "event_id": ev.id.to_hex(),
                "channel_id": a.channel,
                "author": ev.pubkey.to_hex(),
                "kind": ev.kind.as_u16(),
                "content": ev.content,
                "react_to": react_to,
                "mentions": mentions,
                "created_at": ev.created_at.as_secs(),
            })
        })
        .collect();
    let mut out = json!({ "channel_id": a.channel, "events": rows });
    if let Some(pk) = &author_pk {
        out["author"] = pk.to_hex().into();
        out["author_name"] = a.author.clone().into();
        out["delivered_posts"] = events
            .iter()
            .filter(|ev| ev.kind.as_u16() == 9)
            .count()
            .into();
        out["newest_post_at"] = events.first().map(|ev| ev.created_at.as_secs()).into();
    }
    Ok(out)
}

/// A channel post event by id (kind 9/42) in `project`.
async fn find_post(mailbox: &Mailbox, project: &str, id: EventId) -> anyhow::Result<Option<Event>> {
    let filter = Filter::new().id(id).kinds([
        toron_kind(CHANNEL_MESSAGE),
        toron_kind(CHANNEL_MESSAGE_LEGACY),
    ]);
    Ok(collect_trusted(mailbox.bus().as_ref(), filter)
        .await?
        .into_iter()
        .find(|ev| ev.id == id && in_project(ev, project)))
}

async fn react(mailbox: &Mailbox, a: React) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let store = rebuild_store(mailbox, &a.project).await?;
    let target = EventId::from_hex(&a.to).map_err(|_| Usage(format!("bad event id: {}", a.to)))?;
    let post = find_post(mailbox, &a.project, target).await?;
    let channel = match &a.channel {
        Some(c) => c.clone(),
        None => post
            .as_ref()
            .and_then(event_channel)
            .with_context(|| format!("cannot resolve channel of event {}", a.to))?,
    };
    let known = store.history(&channel).iter().any(|e| e.event_id == a.to);
    if !known
        && let Some(ev) = post.filter(|ev| event_channel(ev).as_deref() == Some(channel.as_str()))
    {
        let _ = store.hydrate_message(&ev);
    }
    let ev = store
        .react(&keys, &channel, &a.to, &a.emoji)
        .with_context(|| format!("react in channel {channel}"))?;
    mailbox.bus().publish(ev.clone()).await?;
    Ok(json!({ "event_id": ev.id.to_hex(), "kind": 7, "channel": channel, "react_to": a.to }))
}

/// Every job-lifecycle event (43001-43006) in `project`; un-scoped events
/// pass, since DM-path jobs may lack `t`.
async fn collect_jobs(mailbox: &Mailbox, project: &str) -> anyhow::Result<Vec<Event>> {
    let filter = Filter::new().kinds((43001..=43006).map(toron_kind));
    Ok(collect_trusted(mailbox.bus().as_ref(), filter)
        .await?
        .into_iter()
        .filter(|ev| in_project(ev, project))
        .collect())
}

/// The 43001 request event for `job_id` in an already-collected stream.
fn request_from(events: &[Event], project: &str, job_id: &str) -> anyhow::Result<Event> {
    let job = EventId::from_hex(job_id)
        .map_err(|_| Usage(format!("bad job id {job_id} (expected a 43001 event id)")))?;
    events
        .iter()
        .find(|ev| ev.id == job && ev.kind.as_u16() == 43001)
        .cloned()
        .with_context(|| format!("job {job_id} not found in project {project}"))
}

/// The acting agent's keys and the job id, once the job is known to exist.
async fn job_actor(
    mailbox: &Mailbox,
    project: &str,
    who: &str,
    job_id: &str,
) -> anyhow::Result<(Keys, EventId)> {
    let keys = resolve_agent(mailbox, project, who).await?;
    let job = request_from(&collect_jobs(mailbox, project).await?, project, job_id)?;
    Ok((keys, job.id))
}

/// A job request's assignee: the `assignee` tag, else the request body's.
fn request_assignee(ev: &Event) -> Option<String> {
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
}

const fn state_name(state: &JobState) -> &'static str {
    match state {
        JobState::Open => "open",
        JobState::Claimed(_) => "claimed",
        JobState::InProgress(_) => "in_progress",
        JobState::Done(_) => "done",
        JobState::Cancelled => "cancelled",
        JobState::Failed(_) => "error",
    }
}

/// A job's state, with the claimer resolved by arrival order when the store
/// keeps an arrival log.
fn job_state_for(job: EventId, events: &[Event], arrivals: Option<&ClaimArrivals>) -> JobState {
    match arrivals {
        Some(a) => job_state_by_arrival(job, events, a),
        None => job_state(job, events),
    }
}

/// Arrival seq of every claim (43002) in `events`: the store's commit order,
/// which decides a claim race. `None` when the backend keeps no arrival log.
async fn claim_arrivals(bus: &dyn Bus, events: &[Event]) -> anyhow::Result<Option<ClaimArrivals>> {
    let mut out = ClaimArrivals::new();
    let mut missing = false;
    for ev in events.iter().filter(|ev| ev.kind.as_u16() == 43002) {
        match bus.arrival_seq_of(&ev.id.to_hex()).await? {
            Some(seq) => {
                out.insert(ev.id, seq);
            }
            None => missing = true,
        }
    }
    if missing && bus.arrivals_evicted_through().await? == 0 {
        return Ok(None);
    }
    Ok(Some(out))
}

fn job_row(job: &Event, events: &[Event], arrivals: Option<&ClaimArrivals>) -> Value {
    let state = job_state_for(job.id, events, arrivals);
    let claimer = match &state {
        JobState::Claimed(c) | JobState::InProgress(c) => Some(c.clone()),
        _ => None,
    };
    let request: JobRequest = serde_json::from_str(&job.content).unwrap_or_else(|_| JobRequest {
        title: job.content.clone(),
        spec: Value::Null,
        assignee: None,
    });
    json!({
        "job_id": job.id.to_hex(),
        "title": request.title,
        "assignee": request_assignee(job),
        "state": state_name(&state),
        "requester": job.pubkey.to_hex(),
        "claimer": claimer,
        "created_at": job.created_at.as_secs(),
        "spec": request.spec,
    })
}

async fn job_list(mailbox: &Mailbox, a: JobList) -> anyhow::Result<Value> {
    if let Some(name) = &a.who {
        agent_pubkey(mailbox, &a.project, name, "agent name").await?;
    }
    let events = collect_jobs(mailbox, &a.project).await?;
    let arrivals = claim_arrivals(mailbox.bus().as_ref(), &events).await?;
    let mut jobs: Vec<&Event> = events
        .iter()
        .filter(|ev| ev.kind.as_u16() == 43001)
        .filter(|job| {
            let state = job_state_for(job.id, &events, arrivals.as_ref());
            match (a.state, &state) {
                (None, _)
                | (Some(JobStateFilter::Open), JobState::Open)
                | (Some(JobStateFilter::Claimed), JobState::Claimed(_) | JobState::InProgress(_))
                | (Some(JobStateFilter::Done), JobState::Done(_))
                | (Some(JobStateFilter::Error), JobState::Failed(_)) => true,
                (Some(_), _) => false,
            }
        })
        .filter(|job| {
            a.assignee
                .as_ref()
                .is_none_or(|want| request_assignee(job).as_ref() == Some(want))
        })
        .collect();
    jobs.sort_by_key(|job| std::cmp::Reverse(job.created_at.as_secs()));
    let rows: Vec<Value> = jobs
        .into_iter()
        .map(|job| job_row(job, &events, arrivals.as_ref()))
        .collect();
    Ok(json!({ "jobs": rows }))
}

/// Wait until an observed count stops growing, bounded by `wait`. Returns
/// the latest count.
async fn wait_claim_quiescent<F, Fut>(wait: toron_core::policy::Timeout, mut count: F) -> usize
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = usize>,
{
    let start = Instant::now();
    let mut stable = 0u32;
    let mut last = count().await;
    loop {
        if wait.expired(start) {
            return last;
        }
        tokio::time::sleep(wait.poll).await;
        let now = count().await;
        if now == last {
            stable += 1;
            if stable >= 2 {
                return now;
            }
        } else {
            stable = 0;
            last = now;
        }
    }
}

/// Who won the claim race for `job`. The winner is the claim with the lowest
/// arrival seq (SC-28): every process computes the same answer from its own
/// publish. A backend with no arrival log keeps a bounded quiescence wait
/// and the `(created_at, id)` rule.
async fn resolve_claim_winner(
    mailbox: &Mailbox,
    project: &str,
    job: EventId,
) -> anyhow::Result<Option<String>> {
    let claims_of = |events: &[Event]| -> Vec<Event> {
        events
            .iter()
            .filter(|ev| ev.kind.as_u16() == 43002 && job_parent(ev) == Some(job))
            .cloned()
            .collect()
    };
    let claims = claims_of(&collect_jobs(mailbox, project).await?);
    if let Some(arrivals) = claim_arrivals(mailbox.bus().as_ref(), &claims).await? {
        return Ok(first_claimer_by_arrival(job, &claims, &arrivals));
    }
    let quiesce = toron_core::policy::Timeout::new(Duration::from_secs(2))
        .with_poll(Duration::from_millis(50));
    wait_claim_quiescent(quiesce, || async {
        collect_jobs(mailbox, project)
            .await
            .map(|events| claims_of(&events).len())
            .unwrap_or(0)
    })
    .await;
    let claims = claims_of(&collect_jobs(mailbox, project).await?);
    Ok(first_claimer(job, &claims))
}

/// Claim a job: publish a 43002, then resolve the winner from the stored
/// claims. A lost race answers `won: false` with the winner.
async fn job_claim(mailbox: &Mailbox, a: JobAct) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let events = collect_jobs(mailbox, &a.project).await?;
    let request = request_from(&events, &a.project, &a.job_id)?;
    let job = request.id;
    // bd-6setu.6: a review job refuses the pin that authored a node it reads,
    // before the claim is published, so the job stays open for a peer.
    if let Some(conflict) =
        claim_author_conflict(job, &request, &events, &keys.public_key().to_hex())
    {
        anyhow::bail!(conflict.refusal(&a.who));
    }
    let claim = build_job_claim(&keys, job, Timestamp::now())?;
    mailbox.bus().publish(claim).await?;
    let winner = resolve_claim_winner(mailbox, &a.project, job).await?;
    let npub = keys.public_key().to_hex();
    Ok(json!({
        "job_id": a.job_id,
        "kind": 43002,
        "claimer": a.who,
        "npub": npub,
        "won": winner.as_deref() == Some(npub.as_str()),
        "winner": winner,
    }))
}

async fn job_result(mailbox: &Mailbox, a: JobResultReport) -> anyhow::Result<Value> {
    if a.witness.as_ref().is_some_and(|w| !w.is_object()) {
        return Err(Usage("witness must be a JSON object".into()).into());
    }
    if a.body.is_none() && a.witness.is_none() {
        return Err(Usage("a job result needs a body or a witness".into()).into());
    }
    let (keys, job) = job_actor(mailbox, &a.project, &a.who, &a.job_id).await?;
    let result = JobResult {
        status: match a.status {
            JobStatus::Ok => "ok".into(),
            JobStatus::Failed => "failed".into(),
        },
        body: a.body.unwrap_or_default(),
        witness: a.witness,
    };
    let ev = build_job_result(&keys, job, &result, Timestamp::now())?;
    mailbox.bus().publish(ev.clone()).await?;
    Ok(json!({
        "job_id": a.job_id,
        "kind": 43004,
        "status": result.status,
        "event_id": ev.id.to_hex(),
    }))
}

async fn job_cancel(mailbox: &Mailbox, a: JobAct) -> anyhow::Result<Value> {
    let keys = resolve_agent(mailbox, &a.project, &a.who).await?;
    let request = request_from(
        &collect_jobs(mailbox, &a.project).await?,
        &a.project,
        &a.job_id,
    )?;
    let canceller = keys.public_key().to_hex();
    let allowed = request.pubkey.to_hex() == canceller
        || mailbox
            .operator()
            .is_some_and(|op| op.public_key().to_hex() == canceller);
    if !allowed {
        anyhow::bail!(
            "only the job requester or the operator may cancel {} (canceller {})",
            a.job_id,
            a.who
        );
    }
    let ev = build_job_cancel(
        &keys,
        request.id,
        "cancelled by requester",
        Timestamp::now(),
    )?;
    mailbox.bus().publish(ev.clone()).await?;
    Ok(json!({ "job_id": a.job_id, "kind": 43005, "event_id": ev.id.to_hex() }))
}

/// The receipt for `corr` as both surfaces show it.
pub fn receipt_json(r: &toron_core::mailbox::Receipt) -> Value {
    json!({
        "corr": r.corr,
        "state": r.state.as_str(),
        "wake": r.wake.map(toron_core::mailbox::send_tags::Wake::as_str),
        "due_at": r.due_at,
        "result_path": r.result_path,
        "updated_at": r.updated_at,
    })
}

/// Block until the receipt for `corr` lands, re-checking the store on each
/// wake-kind event from the bus. Times out with an error.
async fn wait(mailbox: &Mailbox, a: Wait) -> anyhow::Result<Value> {
    let secs = a.timeout.map_or(30, |t| u64::try_from(t).unwrap_or(0));
    let deadline = (secs > 0).then(|| Instant::now() + Duration::from_secs(secs));
    let canonical = mailbox.canonical_project(&a.project).await;
    let store = mailbox.receipt_store().map_err(|e| {
        anyhow::anyhow!("wait for corr in project {canonical} needs the receipts store: {e}")
    })?;
    let filter = Filter::new().kinds(WAIT_WAKE_KINDS.iter().map(|k| toron_kind(*k)));
    let mut sub = mailbox.bus().subscribe_trusted(filter).await?;
    let timed_out = || {
        anyhow::anyhow!(
            "wait for corr {} in project {canonical} timed out after {secs}s",
            a.corr
        )
    };
    loop {
        if let Some(r) = store.get(&a.corr).await? {
            return Ok(receipt_json(&r));
        }
        match deadline {
            Some(d) => {
                let remain = d.saturating_duration_since(Instant::now());
                match tokio::time::timeout(remain, sub.next()).await {
                    Ok(Some(_)) => {}
                    Ok(None) => tokio::time::sleep(Duration::from_millis(50).min(remain)).await,
                    Err(_) => {
                        return match store.get(&a.corr).await? {
                            Some(r) => Ok(receipt_json(&r)),
                            None => Err(timed_out()),
                        };
                    }
                }
            }
            None => {
                if sub.next().await.is_none() {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
    use toron_core::index::schema;
    use toron_core::mailbox::send_tags::Wake;
    use toron_core::mailbox::{Receipt, ReceiptState};

    async fn test_mailbox(tag: &str) -> (Mailbox, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("tempdir");
        let db = dir.path().join(format!("{tag}.sqlite"));
        let pool = schema::connect(db.to_str().unwrap())
            .await
            .expect("connect");
        schema::migrate(&pool).await.expect("migrate");
        let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
            .await
            .expect("bus");
        let mailbox = Mailbox::new(
            Arc::new(bus),
            dir.path().join("data"),
            Some(toron_core::keys::generate()),
        )
        .with_index_pool(pool);
        (mailbox, dir)
    }

    fn wait_for(corr: &str, timeout: i64) -> PlaneVerb {
        PlaneVerb::Wait(Wait {
            project: "demo".into(),
            corr: corr.into(),
            timeout: Some(timeout),
        })
    }

    /// The wait rides the doorbell kinds, and never asks for a kind the wake
    /// sidecar does not emit (it would park until its timeout).
    #[test]
    fn wait_wake_kinds_cover_the_doorbell() {
        for kind in [9u16, 14, 20001, 30013, 43001, 30031, 39002] {
            assert!(WAIT_WAKE_KINDS.contains(&kind), "doorbell kind {kind}");
        }
        for kind in WAIT_WAKE_KINDS {
            assert!(
                toron_core::bus::wake::WAKE_KINDS.contains(kind),
                "the wake sidecar never emits kind {kind}"
            );
        }
    }

    #[tokio::test]
    async fn wait_unparks_when_the_receipt_lands() {
        let (mailbox, _dir) = test_mailbox("wait-unpark").await;
        let store = mailbox.receipt_store().expect("store");
        let corr = format!("corr-{}", uuid::Uuid::new_v4());
        let waiter = tokio::spawn({
            let (mailbox, corr) = (mailbox.clone(), corr.clone());
            async move { run(&mailbox, wait_for(&corr, 5)).await }
        });
        store
            .upsert(&Receipt {
                corr: corr.clone(),
                state: ReceiptState::Owed,
                wake: Some(Wake::Tasked),
                due_at: None,
                result_path: None,
                updated_at: 1_700_000_000_000_000,
            })
            .await
            .expect("upsert");
        let ev = build_event(
            &toron_core::keys::generate(),
            toron_kind(9),
            "wake",
            vec![tag(["t", "demo"])],
            Timestamp::now(),
        )
        .expect("event");
        let ringer = tokio::spawn({
            let mailbox = mailbox.clone();
            async move {
                for _ in 0..30 {
                    mailbox.bus().publish(ev.clone()).await.expect("publish");
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
            }
        });
        let got = tokio::time::timeout(Duration::from_secs(4), waiter)
            .await
            .expect("timeout")
            .expect("join")
            .expect("wait ok");
        ringer.abort();
        assert_eq!(got["corr"], corr);
        assert_eq!(got["state"], "owed");
    }

    /// A receipt already on record answers at once, with no bus event.
    #[tokio::test]
    async fn wait_answers_from_the_store_without_a_wake() {
        let (mailbox, _dir) = test_mailbox("wait-stored").await;
        let corr = format!("corr-{}", uuid::Uuid::new_v4());
        mailbox
            .receipt_store()
            .expect("store")
            .upsert(&Receipt {
                corr: corr.clone(),
                state: ReceiptState::Owed,
                wake: Some(Wake::Tasked),
                due_at: None,
                result_path: None,
                updated_at: 1_700_000_000_000_000,
            })
            .await
            .expect("upsert");
        let got = run(&mailbox, wait_for(&corr, 1)).await.expect("wait ok");
        assert_eq!(got["corr"], corr);
    }

    #[tokio::test]
    async fn wait_times_out_naming_the_project() {
        let (mailbox, _dir) = test_mailbox("wait-timeout").await;
        let err = run(&mailbox, wait_for("no-such-corr", 1))
            .await
            .expect_err("missing corr times out");
        let msg = err.to_string();
        assert!(msg.contains("timed out"), "{msg}");
        assert!(msg.contains("demo"), "{msg}");
    }

    #[tokio::test]
    async fn claim_winner_is_first_to_land_not_lowest_clock() {
        let (mailbox, _dir) = test_mailbox("claim-order").await;
        let job = EventId::from_hex(&"b3".repeat(32)).expect("job id");
        let first = toron_core::keys::generate();
        let second = toron_core::keys::generate();
        let now = Timestamp::now().as_secs();
        let lands_first = build_job_claim(&first, job, Timestamp::from(now + 100)).expect("claim");
        let lands_second = build_job_claim(&second, job, Timestamp::from(now)).expect("claim");
        mailbox
            .bus()
            .publish(lands_first.clone())
            .await
            .expect("publish");
        assert_eq!(
            resolve_claim_winner(&mailbox, "demo", job)
                .await
                .expect("winner"),
            Some(first.public_key().to_hex()),
            "a lone claim wins at once"
        );
        mailbox
            .bus()
            .publish(lands_second.clone())
            .await
            .expect("publish");
        assert_eq!(
            resolve_claim_winner(&mailbox, "demo", job)
                .await
                .expect("winner"),
            Some(first.public_key().to_hex()),
            "a later claim never overtakes the one that landed first"
        );
        assert_eq!(
            first_claimer(job, &[lands_first, lands_second]),
            Some(second.public_key().to_hex())
        );
    }

    #[tokio::test]
    async fn claim_winner_ignores_other_jobs_and_repeat_claims() {
        let (mailbox, _dir) = test_mailbox("claim-scope").await;
        let job = EventId::from_hex(&"c4".repeat(32)).expect("job id");
        let other = EventId::from_hex(&"d5".repeat(32)).expect("job id");
        let winner = toron_core::keys::generate();
        let rival = toron_core::keys::generate();
        let now = Timestamp::now().as_secs();
        for ev in [
            build_job_claim(&rival, other, Timestamp::from(now)).expect("claim"),
            build_job_claim(&winner, job, Timestamp::from(now + 9)).expect("claim"),
            build_job_claim(&rival, job, Timestamp::from(now)).expect("claim"),
            build_job_claim(&winner, job, Timestamp::from(now + 10)).expect("claim"),
        ] {
            mailbox.bus().publish(ev).await.expect("publish");
        }
        assert_eq!(
            resolve_claim_winner(&mailbox, "demo", job)
                .await
                .expect("winner"),
            Some(winner.public_key().to_hex())
        );
        assert_eq!(
            resolve_claim_winner(&mailbox, "demo", other)
                .await
                .expect("winner"),
            Some(rival.public_key().to_hex())
        );
    }

    #[tokio::test]
    async fn claim_quiescence_returns_fast_on_a_stable_set() {
        let wait = toron_core::policy::Timeout::new(Duration::from_secs(2))
            .with_poll(Duration::from_millis(10));
        let start = Instant::now();
        assert_eq!(wait_claim_quiescent(wait, || async { 1 }).await, 1);
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[tokio::test]
    async fn claim_quiescence_stays_bounded_in_a_storm() {
        let wait = toron_core::policy::Timeout::new(Duration::from_millis(150))
            .with_poll(Duration::from_millis(10));
        let n = std::sync::atomic::AtomicUsize::new(0);
        let seen = wait_claim_quiescent(wait, || {
            let next = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            async move { next }
        })
        .await;
        assert!(seen >= 3, "kept observing until the bound: {seen}");
    }

    #[test]
    fn verbs_parse_from_the_route_body() {
        let v: PlaneVerb = serde_json::from_value(json!({
            "verb": "channel_post", "project": "p", "who": "Ada", "channel": "c", "body": "hi"
        }))
        .expect("channel_post parses");
        assert!(matches!(
            v,
            PlaneVerb::ChannelPost(ChannelPost { split: false, .. })
        ));
        assert!(serde_json::from_value::<PlaneVerb>(json!({"verb": "nope"})).is_err());
    }
}
