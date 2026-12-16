// governed-by: ADR-0003
// governed-by: ADR-0020
// governed-by: ADR-0023
// governed-by: ADR-0050
#![forbid(unsafe_code)]

//! The two-plane commands: channel/react (plane S), job (plane J),
//! presence (plane N), `wait`, and `watch` (plane W).
//!
//! toron serve is the only writer of its store, so every verb but `watch`
//! goes to serve: channels, reactions, jobs and `wait` as one
//! [`toron_mcp::plane::PlaneVerb`] on `/v1/plane`, presence through
//! `/v1/admin`. The MCP tools of the same names call the same routes
//! (ADR-0050), so the CLI and MCP cannot drift. This module only reads
//! flags and files, fills pane defaults, and prints.
//!
//! `watch` tails the wake socket, falling back to the local bus.
//!
//! Exit codes: 2 for a usage error (serve answers 400), 1 for a lost job
//! claim (the claim JSON is still printed), 4 for `watch --idle-exit`.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Context;
use nostr::prelude::Event;
use serde_json::{Value, json};
use toron_core::bus::{Bus, Filter, SubscriptionEvent};
use toron_core::mailbox::Mailbox;
use toron_core::nostr::kinds::toron_kind;

use crate::cli::{
    ChannelCommand, JobCommand, JobStateArg, JobStatusArg, PresenceCommand, PresenceStateArg,
    WatchArgs,
};

pub(crate) use toron_mcp::plane::rebuild_store;

const PRESENCE_TTL_SECS: u64 = 60;

/// Usage error → exit 2 (clig.dev, ADR-0003). Unknown `--as` and malformed
/// invocations clap cannot express (e.g. `--once` without `--timeout-ms`)
/// land here.
#[derive(Debug)]
pub struct UsageError(pub String);

/// Idle exit → exit 4 (extension to ADR-0003's 0/1/2/3 vocabulary). `watch
/// --live --idle-exit <secs>` gives up after N seconds with no matching
/// event: a silently-disconnected bus subscription delivers nothing AND
/// never errors (observed live as a zombie `toron watch` child whose host
/// saw a quiet workspace for 14 minutes), so the consumer's Died→respawn
/// path needs a timer, not an error it will never get.
#[derive(Debug)]
pub struct IdleExit {
    pub secs: u64,
}

impl std::fmt::Display for IdleExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "watch --live: no event for {}s (idle exit)", self.secs)
    }
}

impl std::error::Error for IdleExit {}

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for UsageError {}

/// Pretty-print a JSON value to stdout.
fn print_json(value: &Value) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// Collect all events matching `filter` via a TRUSTED subscription (the CLI
/// holds the bus by construction — like the workflow host), draining replay
/// until the EOSE-equivalent marker.
async fn collect_trusted(bus: &dyn Bus, filter: Filter) -> anyhow::Result<Vec<Event>> {
    let mut sub = bus.subscribe_trusted(filter).await?;
    let mut events = Vec::new();
    while let Some(SubscriptionEvent::Event(e)) = sub.next().await {
        events.push(e);
    }
    Ok(events)
}

/// The pane env ladders, shared with the TUI (one ladder, never two copies).
pub(crate) fn pane_project(flag: Option<&str>) -> Option<String> {
    resolve_presence_project(flag, &live_env)
}

/// Acting pin: `--as`, else AGENT_NAME.
pub(crate) fn pane_agent(flag: Option<&str>) -> Option<String> {
    resolve_presence_as(flag, &live_env)
}

/// CLI-side presence projection path (`<root>/presence.jsonl`). The bus
/// never stores 20001 (ephemeral contract); this last-wins file lets a
/// separate process read another process's heartbeat within the TTL.
/// bd-m5ym: the Mailbox data_dir is `<root>/projects` in production, so the
/// root is lifted via `mailbox_root` — never `projects/presence.jsonl`.
fn presence_file(mailbox: &Mailbox) -> PathBuf {
    toron_core::config::mailbox_root(mailbox.data_dir()).join("presence.jsonl")
}

/// One presence projection row: the last heartbeat per npub inside the TTL.
pub(crate) type PresenceRow = toron_core::bus::presence::PresenceSpoolRow;

/// Load the cross-process presence projection through the shared core reader:
/// last heartbeat per npub, newest ts wins. `pub(crate)`: the TUI's Agents tab
/// joins this with the roster — one projection reader, so the two surfaces
/// cannot disagree about who is live.
pub(crate) fn read_presence(mailbox: &Mailbox, project: &str, now_secs: u64) -> Vec<PresenceRow> {
    let ttl = std::env::var("TORON_PRESENCE_TTL_SECS")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .unwrap_or(PRESENCE_TTL_SECS);
    toron_core::bus::presence::read_spool(
        &presence_file(mailbox),
        Some(project),
        now_secs,
        std::time::Duration::from_secs(ttl),
    )
}

/// bd-1wwc: presence flag/env resolution (functional core). Flags win;
/// blank values read as absent. `env` is a provider so tests inject a map
/// while production reads the process environment (laziness-protocol: never
/// demand what the pane already knows).
fn resolve_presence_project(
    flag: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    nonblank(flag.map(str::to_string)).or_else(|| nonblank(env("TORON_PROJECT")))
}

/// `--as`, else `AGENT_NAME`. The same two rungs as `guard_agent`.
fn resolve_presence_as(flag: Option<&str>, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    nonblank(flag.map(str::to_string)).or_else(|| nonblank(env("AGENT_NAME")))
}

fn nonblank(s: Option<String>) -> Option<String> {
    s.filter(|v| !v.trim().is_empty())
}

/// Production env provider for the resolvers above.
fn live_env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

fn parse_kinds(s: &str) -> anyhow::Result<Vec<u16>> {
    s.split(',')
        .map(|k| {
            k.trim()
                .parse::<u16>()
                .map_err(|e| anyhow::anyhow!("bad kind {k:?}: {e}"))
        })
        .collect()
}

/// Build one event line in the binding watch shape `{kind, id, pubkey,
/// content, tags, created_at}` as NDJSON. `created_at` is gap 1 fix: the
/// dispatcher needs a persisted plane-S cursor to avoid replay storms.
///
/// ONE mapping, two transports: the in-process tail and the wake.sock
/// tail (slice B, ADR-0036) both print through here, so consumers cannot
/// tell the transport apart (BrainMsg mapping byte-identical).
pub(crate) fn format_watch_line(
    kind: u16,
    id: &str,
    pubkey: &str,
    content: &str,
    tags: &[Vec<String>],
    created_at: u64,
) -> String {
    let v = serde_json::json!({
        "kind": kind,
        "id": id,
        "pubkey": pubkey,
        "content": content,
        "tags": tags,
        "created_at": created_at,
    });
    serde_json::to_string(&v).expect("watch event serializes")
}

/// Print one event in the binding watch shape (see [`format_watch_line`]).
fn print_watch_event(ev: &Event) {
    let tags: Vec<Vec<String>> = ev.tags.iter().map(|t| t.clone().to_vec()).collect();
    println!(
        "{}",
        format_watch_line(
            ev.kind.as_u16(),
            &ev.id.to_hex(),
            &ev.pubkey.to_hex(),
            &ev.content,
            &tags,
            ev.created_at.as_secs(),
        )
    );
}

/// Raw `t` tag slug with the `toron:`-internal skip (mirrors
/// [`event_project`]: project-scoped tags match, internal tags and
/// un-scoped events pass through as project-agnostic).
fn raw_project_tag(tags: &[Vec<String>]) -> Option<&str> {
    tags.iter().find_map(|t| {
        if t.first().map(String::as_str) != Some("t") {
            return None;
        }
        let c = t.get(1)?;
        if c.starts_with("toron:") {
            return None;
        }
        Some(c.as_str())
    })
}

/// Shared watch emit gate over raw tag vectors (bd-981p, slice B): the
/// socket tail and the in-process paths filter here, never in two
/// places, so the cutover cannot drift them apart. Returns true when the
/// event passes (the caller prints it through [`format_watch_line`]).
pub(crate) fn watch_gate(
    seen: &mut HashSet<String>,
    id: &str,
    tags: &[Vec<String>],
    project: &str,
    channel: Option<&String>,
) -> bool {
    if !seen.insert(id.to_string()) {
        return false;
    }
    if let Some(slug) = raw_project_tag(tags)
        && slug != project
    {
        return false;
    }
    if let Some(ch) = channel {
        let h = tags
            .iter()
            .find(|t| t.first().map(String::as_str) == Some("h"))
            .and_then(|t| t.get(1));
        if h != Some(ch) {
            return false;
        }
    }
    true
}

/// Shared watch emit gate (bd-r328, minimize-reader-load): dedup +
/// project + channel in one place so the snapshot pump and the live tail
/// cannot drift apart. Returns true when the event was printed (the
/// `--once` signal).
fn watch_emit(seen: &mut HashSet<String>, args: &WatchArgs, ev: &Event) -> bool {
    let tags: Vec<Vec<String>> = ev.tags.iter().map(|t| t.clone().to_vec()).collect();
    if !watch_gate(
        seen,
        &ev.id.to_hex(),
        &tags,
        &args.project,
        args.channel.as_ref(),
    ) {
        return false;
    }
    print_watch_event(ev);
    true
}

async fn watch(mailbox: &Mailbox, args: &WatchArgs) -> anyhow::Result<()> {
    let args = WatchArgs {
        project: mailbox.canonical_project(&args.project).await,
        ..args.clone()
    };
    if args.live {
        return watch_live(mailbox, &args).await;
    }
    if args.once && args.timeout_ms.is_none() {
        return Err(anyhow::Error::from(UsageError(
            "--once requires --timeout-ms (no infinite hang in CI)".to_string(),
        )));
    }
    if !args.once {
        return watch_live(mailbox, &args).await;
    }
    watch_once(mailbox, &args).await
}

/// Build the bus filter for a watch invocation. One construction, two
/// callers (`watch_live`, `watch_once`) — the cutover cannot drift them
/// apart. 1059 gift-wrap stays p-gated to the watcher's own inbox
/// (ADR-0020 Spec 6).
async fn watch_filter(
    mailbox: &Mailbox,
    args: &WatchArgs,
    kinds: &[u16],
) -> anyhow::Result<Filter> {
    let self_npub = if kinds.contains(&1059) {
        let name = args.as_name.as_deref().ok_or_else(|| {
            UsageError("--as <name> is required to watch kind 1059 (p-gated to self)".to_string())
        })?;
        let whois = mailbox.whois(&args.project, name).await.map_err(|_| {
            UsageError(format!(
                "unknown agent name: {name} for project {}",
                args.project
            ))
        })?;
        Some(whois.npub)
    } else {
        None
    };
    let mut filter = Filter::new().kinds(kinds.iter().map(|k| toron_kind(*k)));
    if let Some(channel) = &args.channel {
        filter = filter.custom_tag(nostr::filter::SingleLetterTag::LOWERCASE_H, channel);
    }
    if let Some(np) = &self_npub {
        filter = filter.custom_tag(nostr::filter::SingleLetterTag::LOWERCASE_P, np);
    }
    Ok(filter)
}

/// `--once`: bounded live subscription (bd-qg6w, wave 3). First gated
/// match prints and exits 0; deadline expiry prints `watch: timeout` and
/// exits 1. Socket first, in-process subscribe fallback (loud) — the 1s
/// snapshot pump is deleted, so replay and timeout cases resolve exactly
/// as before while post-after-start needs a live socket.
async fn watch_once(mailbox: &Mailbox, args: &WatchArgs) -> anyhow::Result<()> {
    let kinds = parse_kinds(&args.kinds)?;
    let timeout_ms = args.timeout_ms.ok_or_else(|| {
        UsageError("--once requires --timeout-ms (no infinite hang in CI)".to_string())
    })?;
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let filter = watch_filter(mailbox, args, &kinds).await?;
    eprintln!("watching kinds={}", args.kinds);
    {
        let mut cfg = crate::wake_sock::WakeSockConfig::try_discover(kinds.clone())?;
        cfg.project = Some(args.project.clone());
        let sock_path = cfg.sock_path.clone();
        let tail = crate::wake_sock::WakeSockTail::new(cfg);
        match tail.connect().await {
            Ok(mut conn) => {
                eprintln!("wake.sock attached at {}", sock_path.display());
                let mut seen: HashSet<String> = HashSet::new();
                let project = args.project.clone();
                let channel = args.channel.clone();
                loop {
                    let remain = deadline.saturating_duration_since(Instant::now());
                    if remain.is_zero() {
                        break;
                    }
                    match tokio::time::timeout(remain, conn.next()).await {
                        Err(_) => break,
                        Ok(Err(e)) => {
                            eprintln!("{e}");
                            break;
                        }
                        Ok(Ok(crate::wake_sock::ConnEvent::Event(ev))) => {
                            if watch_gate(&mut seen, &ev.id, &ev.tags, &project, channel.as_ref()) {
                                println!("{}", crate::wake_sock::format_sock_line(&ev));
                                return Ok(());
                            }
                        }
                        Ok(Ok(crate::wake_sock::ConnEvent::Shed { resync_from })) => {
                            eprintln!(
                                "wake.sock shed (slow consumer) resync_from={resync_from} — replaying from store, then live (LOUD fallback)"
                            );
                            break;
                        }
                        Ok(Ok(_)) => {}
                    }
                }
                if Instant::now() >= deadline {
                    eprintln!("watch: timeout");
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("{e}");
            }
        }
    }
    let replay = collect_trusted(mailbox.bus().as_ref(), filter.clone()).await?;
    let mut seen: HashSet<String> = HashSet::new();
    for ev in replay {
        if watch_emit(&mut seen, args, &ev) {
            return Ok(());
        }
    }
    let mut sub = mailbox.bus().subscribe_trusted(filter).await?;
    loop {
        let remain = deadline.saturating_duration_since(Instant::now());
        if remain.is_zero() {
            eprintln!("watch: timeout");
            std::process::exit(1);
        }
        match tokio::time::timeout(remain, sub.next()).await {
            Err(_) => {
                eprintln!("watch: timeout");
                std::process::exit(1);
            }
            Ok(None) | Ok(Some(SubscriptionEvent::Closed(_))) => {
                eprintln!("watch: timeout");
                std::process::exit(1);
            }
            Ok(Some(SubscriptionEvent::Event(event))) => {
                if watch_emit(&mut seen, args, &event) {
                    return Ok(());
                }
            }
            Ok(Some(_)) => {}
        }
    }
}

/// bd-rkom: live subscription (E7) — the same source the flywheel dispatcher
/// uses (`bus.subscribe`, not a snapshot poll). Every line yields WatchNdjson
/// for the consumer. `--once` is a bounded live subscription with the same
/// source (bd-qg6w, wave 3: the 1s snapshot pump is deleted). No second doorbell.
async fn watch_live(mailbox: &Mailbox, args: &WatchArgs) -> anyhow::Result<()> {
    let kinds = parse_kinds(&args.kinds)?;
    let filter = watch_filter(mailbox, args, &kinds).await?;
    eprintln!("watch --live kinds={}", args.kinds);
    {
        let mut cfg = crate::wake_sock::WakeSockConfig::try_discover(kinds.clone())?;
        cfg.project = Some(args.project.clone());
        let tail = crate::wake_sock::WakeSockTail::new(cfg);
        let mut seen: HashSet<String> = HashSet::new();
        let project = args.project.clone();
        let channel = args.channel.clone();
        match tail
            .run(&mut |ev| {
                if watch_gate(&mut seen, &ev.id, &ev.tags, &project, channel.as_ref()) {
                    println!("{}", crate::wake_sock::format_sock_line(ev));
                }
                true
            })
            .await
        {
            Ok(crate::wake_sock::TailOutcome::Done { .. }) => return Ok(()),
            Ok(crate::wake_sock::TailOutcome::Shed { resync_from }) => {
                eprintln!(
                    "wake.sock shed (slow consumer) resync_from={resync_from} — replaying from store, then live (LOUD fallback)"
                );
            }
            Err(e) => {
                eprintln!("{e}");
            }
        }
    }
    let replay = collect_trusted(mailbox.bus().as_ref(), filter.clone()).await?;
    let mut seen: HashSet<String> = HashSet::new();
    for ev in replay {
        watch_emit(&mut seen, args, &ev);
    }
    let mut sub = mailbox.bus().subscribe_trusted(filter).await?;
    if let Some(idle_secs) = args.idle_exit {
        loop {
            let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(idle_secs);
            match tokio::time::timeout_at(deadline, sub.next()).await {
                Err(_elapsed) => return Err(anyhow::Error::new(IdleExit { secs: idle_secs })),
                Ok(None) => return Ok(()),
                Ok(Some(SubscriptionEvent::Closed(reason))) => {
                    eprintln!("watch --live: subscription closed: {reason}");
                    return Ok(());
                }
                Ok(Some(other)) => {
                    if let SubscriptionEvent::Event(event) = other {
                        watch_emit(&mut seen, args, &event);
                    }
                }
            }
        }
    }
    while let Some(ev) = sub.next().await {
        if let SubscriptionEvent::Event(event) = ev {
            watch_emit(&mut seen, args, &event);
        }
    }
    Ok(())
}

/// One plane verb on serve's `/v1/plane`: its answer, a [`UsageError`] for
/// a 400, or the refusal as an error.
async fn plane(verb: Value, extra_wait_ms: u64) -> anyhow::Result<Value> {
    let (status, v) = crate::comms::call("/v1/plane", verb, extra_wait_ms).await?;
    let error = || {
        v.get("error")
            .and_then(Value::as_str)
            .map_or_else(|| v.to_string(), str::to_owned)
    };
    match status {
        200 => Ok(v),
        400 => Err(UsageError(error()).into()),
        _ => anyhow::bail!("{}", error()),
    }
}

/// The body of one plane verb.
fn verb(verb: &str, args: Value) -> Value {
    let mut body = args;
    body["verb"] = verb.into();
    body
}

/// The array under `key` of an answer (lists print as bare arrays).
fn field(v: &Value, key: &str) -> Value {
    v.get(key).cloned().unwrap_or_else(|| json!([]))
}

const fn job_state(s: JobStateArg) -> &'static str {
    match s {
        JobStateArg::Open => "open",
        JobStateArg::Claimed => "claimed",
        JobStateArg::Done => "done",
        JobStateArg::Error => "error",
    }
}

const fn presence_state(s: PresenceStateArg) -> &'static str {
    match s {
        PresenceStateArg::Idle => "idle",
        PresenceStateArg::Working => "working",
        PresenceStateArg::Blocked => "blocked",
        PresenceStateArg::Done => "done",
    }
}

/// `--witness`: a JSON object, checked before anything is sent.
fn read_witness(path: &PathBuf) -> anyhow::Result<Value> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("read witness {}", path.display()))?;
    let value: Value =
        serde_json::from_str(&raw).with_context(|| format!("parse witness {}", path.display()))?;
    anyhow::ensure!(
        value.is_object(),
        "witness {} must be a JSON object",
        path.display()
    );
    Ok(value)
}

fn pane_project_or_fail(flag: Option<&str>) -> anyhow::Result<String> {
    pane_project(flag).ok_or_else(|| {
        anyhow::anyhow!("pass --project or export TORON_PROJECT (no project in flags or pane env)")
    })
}

async fn channel(cmd: &ChannelCommand) -> anyhow::Result<()> {
    let act = |v: &str, id: &str, project: &str, who: &str| {
        verb(v, json!({ "project": project, "who": who, "channel": id }))
    };
    let out = match cmd {
        ChannelCommand::Create(a) => {
            plane(
                verb(
                    "channel_create",
                    json!({ "project": a.project, "who": a.as_name, "channel": a.id,
                        "name": a.name, "private": a.private }),
                ),
                0,
            )
            .await?
        }
        ChannelCommand::Join(a) => {
            let mut body = act("channel_join", &a.id, &a.project, &a.as_name);
            body["if_missing"] = a.if_missing.into();
            plane(body, 0).await?
        }
        ChannelCommand::Leave(a) => {
            plane(act("channel_leave", &a.id, &a.project, &a.as_name), 0).await?
        }
        ChannelCommand::Close(a) => {
            plane(act("channel_close", &a.id, &a.project, &a.as_name), 0).await?
        }
        ChannelCommand::Purge(a) => {
            plane(act("channel_purge", &a.id, &a.project, &a.as_name), 0).await?
        }
        ChannelCommand::List(a) => field(
            &plane(
                verb(
                    "channel_list",
                    json!({ "project": a.project, "who": a.as_name, "all": a.all }),
                ),
                0,
            )
            .await?,
            "channels",
        ),
        ChannelCommand::Members(a) => {
            plane(
                verb(
                    "channel_members",
                    json!({ "project": a.project, "channel": a.id }),
                ),
                0,
            )
            .await?
        }
        ChannelCommand::Post(a) => {
            let (body, split) = match (&a.body, &a.file) {
                (Some(b), None) => (b.clone(), false),
                (None, Some(f)) => (
                    std::fs::read_to_string(f)
                        .with_context(|| format!("reading {}", f.display()))?,
                    true,
                ),
                (Some(_), Some(_)) => anyhow::bail!("--body and --file are mutually exclusive"),
                (None, None) => anyhow::bail!("provide --body or --file <path>"),
            };
            let wait_ms = a.wait_ack.map_or(0, |s| s.saturating_mul(1000));
            let v = plane(
                verb(
                    "channel_post",
                    json!({ "project": a.project, "who": a.as_name, "channel": a.id, "body": body,
                            "split": split, "mention": a.mention, "wait_ack": a.wait_ack }),
                ),
                wait_ms,
            )
            .await?;
            let posts = field(&v, "posts");
            let posts = posts.as_array().map(Vec::as_slice).unwrap_or_default();
            for post in posts {
                print_json(post)?;
            }
            if posts.len() > 1 {
                eprintln!("posted {n} chunks ((1/{n})-marked thread)", n = posts.len());
            }
            return Ok(());
        }
        ChannelCommand::Read(a) => {
            let v = plane(
                verb(
                    "channel_read",
                    json!({ "project": a.project, "who": a.as_name, "channel": a.id,
                            "limit": a.limit, "since": a.since, "author": a.author }),
                ),
                0,
            )
            .await?;
            if a.author.is_some() {
                v
            } else {
                field(&v, "events")
            }
        }
    };
    print_json(&out)
}

async fn job(cmd: &JobCommand) -> anyhow::Result<()> {
    let act = |v: &str, id: &str, project: &str, who: &str| {
        verb(v, json!({ "project": project, "who": who, "job_id": id }))
    };
    let out = match cmd {
        JobCommand::List(a) => field(
            &plane(
                verb(
                    "job_list",
                    json!({ "project": a.project, "who": a.as_name, "assignee": a.assignee,
                            "state": a.state.map(job_state) }),
                ),
                0,
            )
            .await?,
            "jobs",
        ),
        JobCommand::Show(a) => {
            plane(
                verb(
                    "job_show",
                    json!({ "project": a.project, "job_id": a.job_id }),
                ),
                0,
            )
            .await?
        }
        JobCommand::Claim(a) => {
            let v = plane(act("job_claim", &a.job_id, &a.project, &a.as_name), 0).await?;
            print_json(&v)?;
            if v["won"].as_bool() == Some(true) {
                return Ok(());
            }
            anyhow::bail!(
                "job claim lost: {} already claimed {}",
                v["winner"].as_str().unwrap_or("another agent"),
                a.job_id
            );
        }
        JobCommand::Progress(a) => {
            let mut body = act("job_progress", &a.job_id, &a.project, &a.as_name);
            body["body"] = a.body.clone().into();
            plane(body, 0).await?
        }
        JobCommand::Result(a) => {
            let witness = a.witness.as_ref().map(read_witness).transpose()?;
            let mut body = act("job_result", &a.job_id, &a.project, &a.as_name);
            body["status"] = match a.status {
                JobStatusArg::Ok => "ok",
                JobStatusArg::Failed => "failed",
            }
            .into();
            body["body"] = json!(a.body);
            body["witness"] = json!(witness);
            plane(body, 0).await?
        }
        JobCommand::Error(a) => {
            let mut body = act("job_error", &a.job_id, &a.project, &a.as_name);
            body["message"] = a.message.clone().into();
            plane(body, 0).await?
        }
        JobCommand::Cancel(a) => {
            plane(act("job_cancel", &a.job_id, &a.project, &a.as_name), 0).await?
        }
    };
    print_json(&out)
}

async fn presence(cmd: &PresenceCommand) -> anyhow::Result<()> {
    let out = match cmd {
        PresenceCommand::Publish(a) => {
            let project = pane_project_or_fail(a.project.as_deref())?;
            let pin = pane_agent(a.as_name.as_deref()).ok_or_else(|| {
                anyhow::anyhow!("pass --as or export AGENT_NAME (no pin in flags or pane env)")
            })?;
            crate::comms::admin(
                None,
                json!({ "verb": "presence_publish", "project": project, "pin": pin,
                        "state": presence_state(a.state), "status": a.status }),
            )
            .await?
        }
        PresenceCommand::List(a) => {
            let project = pane_project_or_fail(a.project.as_deref())?;
            field(
                &crate::comms::admin(None, json!({ "verb": "presence_list", "project": project }))
                    .await?,
                "rows",
            )
        }
    };
    print_json(&out)
}

/// `wait --corr`: serve blocks until the receipt lands (0 waits without limit).
async fn wait(a: &crate::cli::WaitArgs) -> anyhow::Result<()> {
    let timeout = a.timeout.unwrap_or(30);
    let extra_ms = if timeout == 0 {
        u64::MAX / 4
    } else {
        timeout * 1000
    };
    let v = plane(
        verb(
            "wait",
            json!({ "project": a.project, "corr": a.corr, "timeout": timeout }),
        ),
        extra_ms,
    )
    .await?;
    println!("{}", serde_json::to_string(&v)?);
    Ok(())
}

/// Run one two-plane command. `watch` reads the store's bus in this process
/// (the wake socket first); every other verb goes to serve.
#[tokio::main]
pub async fn run_plane_command(command: &crate::cli::Command) -> anyhow::Result<()> {
    match command {
        crate::cli::Command::Channel(cmd) => channel(cmd).await,
        crate::cli::Command::React(a) => print_json(
            &plane(
                verb(
                    "react",
                    json!({ "project": a.project, "who": a.as_name, "to": a.to,
                            "emoji": a.emoji, "channel": a.channel }),
                ),
                0,
            )
            .await?,
        ),
        crate::cli::Command::Job(cmd) => job(cmd).await,
        crate::cli::Command::Presence(cmd) => presence(cmd).await,
        crate::cli::Command::Wait(a) => wait(a).await,
        crate::cli::Command::Watch(a) => {
            let mailbox = match crate::mailbox_source::MailboxSource::resolve().await? {
                crate::mailbox_source::MailboxSource::Embedded(mailbox) => mailbox,
                crate::mailbox_source::MailboxSource::Daemon(_) => {
                    std::sync::Arc::new(toron_mcp::demo_mailbox().await?)
                }
            };
            watch(&mailbox, a).await
        }
        _ => anyhow::bail!("not a two-plane command"),
    }
}

#[cfg(test)]
mod live_watch_tests {
    use super::*;
    use std::sync::Arc;
    use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
    use toron_core::index::schema;
    use toron_core::mailbox::Mailbox;

    /// bd-nepl: isolate wake-socket discovery for this whole test binary.
    /// Since `serve` started holding the real `$state/wake.sock` (ADR-0036
    /// wiring), default discovery would attach these unit tests to the
    /// MACHINE daemon: their own-bus wakes never arrive there, so the
    /// socket-first branch times out instead of degrading to the in-process
    /// path the test actually exercises (observed on
    /// `live_watch_wait_corr_unparks_on_receipt` after the sidecar landed).
    /// Point discovery at a guaranteed-absent path: connect fails loud and
    /// the degrade lands in-process — byte-identical to pre-sidecar behavior.
    fn isolate_wake_sock() {
        use std::sync::OnceLock;
        static DONE: OnceLock<()> = OnceLock::new();
        DONE.get_or_init(|| {
            let p = std::env::temp_dir().join(format!(
                "toron-test-wake-absent-{}.sock",
                std::process::id()
            ));
            let _ = std::fs::remove_file(&p);
            crate::wake_sock::pin_wake_sock_for_tests(p);
        });
    }

    async fn test_mailbox(
        tag: &str,
    ) -> (
        Mailbox,
        sqlx::SqlitePool,
        std::path::PathBuf,
        std::path::PathBuf,
    ) {
        isolate_wake_sock();
        let db_path = std::env::temp_dir().join(format!(
            "toron-live-watch-{}-{}.sqlite",
            tag,
            uuid::Uuid::new_v4()
        ));
        let pool = schema::connect(db_path.to_str().unwrap())
            .await
            .expect("connect");
        schema::migrate(&pool).await.expect("migrate");
        let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
            .await
            .expect("bus");
        let data_dir = std::env::temp_dir().join(format!(
            "toron-live-watch-data-{}-{}",
            tag,
            uuid::Uuid::new_v4()
        ));
        let mailbox = Mailbox::new(
            Arc::new(bus),
            data_dir.clone(),
            Some(toron_core::keys::generate()),
        )
        .with_index_pool(pool.clone());
        (mailbox, pool, db_path, data_dir)
    }

    #[tokio::test]
    async fn live_watch_yields_kind9_lines() {
        let (mailbox, _pool, db_path, data_dir) = test_mailbox("yield").await;
        let keys = toron_core::keys::generate();
        let ev = toron_core::nostr::event::build_event(
            &keys,
            toron_core::nostr::kinds::toron_kind(9),
            "hello live",
            vec![
                toron_core::nostr::Tag::parse(["h", "test-chan"]).unwrap(),
                toron_core::nostr::Tag::parse(["t", "demo"]).unwrap(),
            ],
            toron_core::nostr::Timestamp::now(),
        )
        .expect("event");
        mailbox.bus().publish(ev.clone()).await.expect("publish");
        let filter =
            toron_core::bus::Filter::new().kinds([toron_core::nostr::kinds::toron_kind(9)]);
        let mut sub = mailbox.bus().subscribe(filter).await.expect("sub");
        let replay = collect_trusted(
            mailbox.bus().as_ref(),
            toron_core::bus::Filter::new().kinds([toron_core::nostr::kinds::toron_kind(9)]),
        )
        .await
        .expect("replay");
        assert!(
            replay.iter().any(|e| e.id == ev.id),
            "replay must contain published kind-9"
        );
        let ev2 = toron_core::nostr::event::build_event(
            &keys,
            toron_core::nostr::kinds::toron_kind(9),
            "second",
            vec![
                toron_core::nostr::Tag::parse(["h", "test-chan2"]).unwrap(),
                toron_core::nostr::Tag::parse(["t", "demo"]).unwrap(),
            ],
            toron_core::nostr::Timestamp::now(),
        )
        .expect("event2");
        mailbox.bus().publish(ev2.clone()).await.expect("publish2");
        let got = tokio::time::timeout(std::time::Duration::from_secs(5), sub.next())
            .await
            .expect("live delivery within 5s");
        assert!(
            got.is_some(),
            "live subscription must yield the kind-9 event"
        );
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    /// Idle-exit contract: `watch --live --idle-exit <secs>` on a bus that
    /// never delivers must return an `IdleExit` error quickly, and the
    /// error must survive as a typed exit-4 mapping in main.rs. This is the
    /// supervisor contract for the zombie-watch defect (half-open bus
    /// subscription: no events, no error, no exit — observed live).
    #[tokio::test]
    async fn live_watch_idle_exit_fires_on_silence() {
        let (mailbox, _pool, db_path, data_dir) = test_mailbox("idle-exit").await;
        let args = WatchArgs {
            project: "demo".into(),
            as_name: None,
            kinds: "9".into(),
            channel: None,
            once: false,
            timeout_ms: None,
            live: true,
            idle_exit: Some(1),
        };
        let started = std::time::Instant::now();
        let res = watch_live(&mailbox, &args).await;
        let elapsed = started.elapsed();
        let err = res.expect_err("silent bus must idle-exit");
        let idle = err
            .downcast_ref::<IdleExit>()
            .expect("error must be the typed IdleExit (main.rs maps it to exit 4)");
        assert_eq!(idle.secs, 1);
        assert!(
            elapsed >= std::time::Duration::from_millis(900),
            "must actually wait the idle window, took {elapsed:?}"
        );
        assert!(
            elapsed < std::time::Duration::from_secs(5),
            "must not hang past the window, took {elapsed:?}"
        );
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    /// Events reset the idle clock: a delivery inside the window keeps the
    /// watch alive, so a healthy busy bus never churns respawns.
    #[tokio::test]
    async fn live_watch_idle_exit_resets_on_event() {
        let (mailbox, _pool, db_path, data_dir) = test_mailbox("idle-reset").await;
        let mailbox = std::sync::Arc::new(mailbox);
        let keys = toron_core::keys::generate();
        let ev = toron_core::nostr::event::build_event(
            &keys,
            toron_core::nostr::kinds::toron_kind(9),
            "keeps the watch alive",
            vec![toron_core::nostr::Tag::parse(["t", "demo"]).unwrap()],
            toron_core::nostr::Timestamp::now(),
        )
        .expect("event");
        let pub_box = mailbox.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            let _ = pub_box.bus().publish(ev).await;
        });
        let args = WatchArgs {
            project: "demo".into(),
            as_name: None,
            kinds: "9".into(),
            channel: None,
            once: false,
            timeout_ms: None,
            live: true,
            idle_exit: Some(1),
        };
        let handle = tokio::spawn(async move {
            let _ = watch_live(&mailbox, &args).await;
        });
        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        assert!(
            !handle.is_finished(),
            "event delivery must reset the idle clock (watch still alive)"
        );
        handle.abort();
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }
}

#[cfg(test)]
mod presence_env_tests {
    use super::{resolve_presence_as, resolve_presence_project};
    use std::collections::HashMap;

    fn env_map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    fn lookup(map: &HashMap<String, String>) -> impl Fn(&str) -> Option<String> + '_ {
        move |k: &str| map.get(k).cloned()
    }

    #[test]
    fn presence_project_precedence() {
        for (flag, env, want) in [
            (
                Some("flag-proj"),
                vec![("TORON_PROJECT", "env-proj")],
                Some("flag-proj"),
            ),
            (None, vec![("TORON_PROJECT", "env-proj")], Some("env-proj")),
            (None, vec![("TORON_PROJECT", "  ")], None),
        ] {
            assert_eq!(
                resolve_presence_project(flag, &lookup(&env_map(&env))),
                want.map(str::to_string),
                "flag={flag:?} env={env:?}"
            );
        }
    }

    #[test]
    fn presence_project_and_as_precedence() {
        assert_eq!(resolve_presence_project(None, &lookup(&env_map(&[]))), None);
        for (flag, env, want) in [
            (
                Some("FlagPin"),
                vec![("AGENT_NAME", "EnvPin")],
                Some("FlagPin"),
            ),
            (
                None,
                vec![
                    ("TORON_AGENT", "OldPin"),
                    ("FLYWHEEL_MAIL_AS", "MailPin"),
                    ("AGENT_NAME", "AgentPin"),
                ],
                Some("AgentPin"),
            ),
            (
                None,
                vec![("TORON_AGENT", "OldPin"), ("FLYWHEEL_MAIL_AS", "MailPin")],
                None,
            ),
            (None, vec![("AGENT_NAME", "AgentPin")], Some("AgentPin")),
            (None, vec![], None),
        ] {
            assert_eq!(
                resolve_presence_as(flag, &lookup(&env_map(&env))),
                want.map(str::to_string),
                "flag={flag:?} env={env:?}"
            );
        }
    }
}
