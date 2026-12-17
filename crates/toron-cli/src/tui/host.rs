// governed-by: ADR-0003
// governed-by: ADR-0031
//! Effectful edge for the Swarm Board: `LiveHost` and `FakeHost`.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{Value, json};
use toron_core::bus::presence::PresenceSpoolRow;
use toron_core::mailbox::WhoIs;
use toron_core::mailbox::board::{BoardMessage, BoardReadResult};
use toron_core::mailbox::reservations::Reservation;

use super::compose::{extract_mentions, validate_board_draft};
use super::model::{
    BoardPost, Diagnostic, FlywheelPanel, LeaseRow, ReceiptCounts, RosterRow, SealedInboxCounts,
    SettingsState, SourceInfo, ToronHealthSignals,
};
use super::msg::{Effect, Msg, Op};

pub const DEFAULT_EFFECT_TIMEOUT: Duration = Duration::from_secs(10);
const HEALTH_HTTP_TIMEOUT: Duration = Duration::from_millis(250);
const FLYWHEEL_SNAPSHOT_TIMEOUT: Duration = Duration::from_secs(5);
const BOARD_LIMIT: usize = 200;

pub fn effect_timeout() -> Duration {
    std::env::var("TORON_TUI_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .map(Duration::from_millis)
        .unwrap_or(DEFAULT_EFFECT_TIMEOUT)
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub trait TuiHost: Clone + Send + Sync + 'static {
    fn run(&self, effect: Effect) -> impl Future<Output = Msg> + Send;
    fn now_unix(&self) -> u64;
    fn settings(&self) -> SettingsState;
}

/// The live board: every read and post goes through toron serve's `/v1`
/// routes (or the same router on the embedded store when no serve runs),
/// so the board never opens a store that serve owns.
#[derive(Clone)]
pub struct LiveHost {
    v1: crate::comms::V1,
    project: String,
    agent: Option<String>,
    settings: SettingsState,
}

impl LiveHost {
    pub async fn connect(args: &crate::cli::TuiArgs) -> anyhow::Result<Self> {
        let project = crate::plane::pane_project(args.project.as_deref()).ok_or_else(|| {
            anyhow::anyhow!(
                "pass --project or export TORON_PROJECT (no project in flags or pane env)"
            )
        })?;
        let agent = crate::plane::pane_agent(args.agent.as_deref());

        let v1 = crate::comms::V1::resolve().await?;
        let (kind, detail, data_dir, daemon_loopback) = match &v1 {
            crate::comms::V1::Embedded(mb) => (
                "embedded",
                "durable root (no daemon configured)".to_string(),
                mb.data_dir().display().to_string(),
                false,
            ),
            crate::comms::V1::Daemon { base, .. } => {
                if !crate::mailbox_source::daemon_url_is_loopback(base) {
                    anyhow::bail!(
                        "configured daemon is remote ({base}); refusing remote store (bd-d41q)"
                    );
                }
                let root = serve_data_root(base).await.unwrap_or_default();
                ("daemon (loopback)", base.clone(), root, true)
            }
        };

        let mut host = Self {
            v1,
            project: project.clone(),
            agent: agent.clone(),
            settings: SettingsState {
                project,
                agent,
                npub: None,
                source: SourceInfo {
                    kind: kind.to_string(),
                    detail,
                    data_dir,
                    daemon_loopback,
                },
                refresh_ms: args
                    .refresh_ms
                    .clamp(SettingsState::MIN_REFRESH_MS, SettingsState::MAX_REFRESH_MS),
                relative_time: true,
                chart_window_hours: 24,
            },
        };
        if let Some(pin) = host.agent.clone() {
            host.settings.npub = host
                .agents()
                .await
                .ok()
                .and_then(|all| all.into_iter().find(|w| w.name == pin))
                .map(|w| w.npub)
                .filter(|n| !n.is_empty());
        }
        Ok(host)
    }

    pub fn v1(&self) -> &crate::comms::V1 {
        &self.v1
    }

    pub fn project(&self) -> &str {
        &self.project
    }

    fn require_agent(&self) -> anyhow::Result<&str> {
        self.agent
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("no acting pin — pass --as or export AGENT_NAME"))
    }

    /// One `/v1` call whose answer must be 200.
    async fn ask(&self, path: &str, body: Value) -> anyhow::Result<Value> {
        let (status, v) = self.v1.call(path, body, 0).await?;
        if status == 200 {
            return Ok(v);
        }
        anyhow::bail!(
            "toron serve failed ({status}): {}",
            v["error"].as_str().unwrap_or("no error text")
        )
    }

    async fn admin(&self, verb: Value) -> anyhow::Result<Value> {
        self.ask("/v1/admin", verb).await
    }

    async fn agents(&self) -> anyhow::Result<Vec<WhoIs>> {
        let v = self
            .admin(json!({"verb": "agents", "project": self.project}))
            .await?;
        Ok(serde_json::from_value(v["agents"].clone())?)
    }

    async fn read_channel(&self, channel: &str) -> anyhow::Result<Vec<BoardMessage>> {
        let v = self
            .ask(
                "/v1/board/read",
                json!({"project": self.project, "channel": channel, "since_seq": 0,
                       "limit": BOARD_LIMIT}),
            )
            .await?;
        Ok(serde_json::from_value::<BoardReadResult>(v)?.messages)
    }

    async fn fetch_board(&self) -> anyhow::Result<Vec<BoardPost>> {
        let mut posts: Vec<BoardPost> = self
            .read_channel("main")
            .await?
            .into_iter()
            .map(|m| board_post(m, None))
            .collect();

        let channels = self
            .ask(
                "/v1/plane",
                json!({"verb": "channel_list", "project": self.project, "all": true}),
            )
            .await
            .map(|v| v["channels"].as_array().cloned().unwrap_or_default())
            .unwrap_or_default();
        for ch in channels {
            let id = ch["id"].as_str().unwrap_or_default();
            if id.is_empty() || id == "main" {
                continue;
            }
            let Ok(messages) = self.read_channel(id).await else {
                continue;
            };
            let label = ch["name"].as_str().filter(|n| !n.is_empty()).unwrap_or(id);
            posts.extend(messages.into_iter().map(|m| board_post(m, Some(label))));
        }

        posts.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.event_id.cmp(&b.event_id))
        });
        Ok(posts)
    }

    async fn fetch_roster(&self) -> anyhow::Result<Vec<RosterRow>> {
        let agents = self.agents().await?;
        let presence: Vec<PresenceSpoolRow> = serde_json::from_value(
            self.admin(json!({"verb": "presence_list", "project": self.project}))
                .await?["rows"]
                .clone(),
        )?;
        let now = now_unix();
        let mut by_npub: HashMap<String, (String, u64)> = HashMap::new();
        for row in presence {
            by_npub.insert(row.npub, (row.state, now.saturating_sub(row.ts)));
        }

        let mut rows: Vec<RosterRow> = agents
            .into_iter()
            .map(|w| {
                let live = by_npub.get(&w.npub);
                let status = live
                    .map(|(s, _)| s.clone())
                    .unwrap_or_else(|| "offline".to_string());
                let retired = status == "done" || w.pane_id.as_deref() == Some("retired");
                RosterRow {
                    lease_count: 0,
                    name: w.name,
                    npub: w.npub,
                    program: w.program,
                    model: w.model,
                    status,
                    online: live.is_some(),
                    retired,
                    age_secs: live.map(|(_, age)| *age),
                }
            })
            .collect();
        rows.sort_by(|a, b| {
            a.retired
                .cmp(&b.retired)
                .then_with(|| b.online.cmp(&a.online))
                .then_with(|| a.name.cmp(&b.name))
        });
        Ok(rows)
    }

    async fn fetch_leases(&self) -> anyhow::Result<Vec<LeaseRow>> {
        let v = self
            .admin(json!({"verb": "leases", "project": self.project}))
            .await?;
        let rows: Vec<Reservation> = serde_json::from_value(v["leases"].clone())?;
        Ok(rows
            .into_iter()
            .map(|r| LeaseRow {
                id: r.id,
                holder: r.agent_name,
                path: r.path_pattern,
                exclusive: r.exclusive,
                expires_at: (r.expires_ts_us.unwrap_or(0).max(0) as u64) / 1_000_000,
            })
            .collect())
    }

    async fn fetch_receipts(&self) -> anyhow::Result<ReceiptCounts> {
        let v = self.admin(json!({"verb": "receipts"})).await?;
        let mut counts = ReceiptCounts::default();
        for r in v["receipts"].as_array().into_iter().flatten() {
            match r["state"].as_str() {
                Some("owed") => counts.owed += 1,
                Some("acked") => counts.acked += 1,
                Some("resulted") => counts.resulted += 1,
                Some("degraded") => counts.degraded += 1,
                _ => {}
            }
        }
        Ok(counts)
    }

    async fn fetch_sealed_counts(&self) -> anyhow::Result<SealedInboxCounts> {
        let Some(agent) = self.agent.as_deref() else {
            return Ok(SealedInboxCounts::default());
        };
        let v = self
            .admin(json!({"verb": "inbox_counts", "project": self.project, "agent": agent}))
            .await?;
        let count = |k: &str| usize::try_from(v[k].as_u64().unwrap_or(0)).unwrap_or(0);
        Ok(SealedInboxCounts {
            total: count("total"),
            unread: count("unread"),
        })
    }

    async fn probe_toron_health(&self) -> ToronHealthSignals {
        let stuck_queued_sends = toron_core::queued_send::pending()
            .map(|v| v.len())
            .unwrap_or(0);
        let wake_publish_failures = self
            .admin(json!({"verb": "counters"}))
            .await
            .ok()
            .and_then(|v| v["wake_publish_failures"].as_u64())
            .unwrap_or(0);
        let skip_http = std::env::var("TORON_TUI_NO_HTTP_PROBE").ok().as_deref() == Some("1");
        let (daemon_reachable, daemon_latency_ms) =
            if self.settings.source.daemon_loopback && !skip_http {
                let endpoint = self.settings.source.detail.clone();
                tokio::task::spawn_blocking(move || probe_http_endpoint(&endpoint))
                    .await
                    .unwrap_or((false, None))
            } else {
                (!self.settings.source.daemon_loopback, None)
            };
        let (wake_liveness_ok, wake_never_stamped) =
            if self.settings.source.daemon_loopback && !skip_http {
                let root = std::path::Path::new(&self.settings.source.data_dir);
                let wake_sock_exists = toron_core::bus::wake::wake_sock_path(root).exists();
                (
                    daemon_reachable && wake_sock_exists,
                    daemon_reachable && !wake_sock_exists,
                )
            } else {
                (true, false)
            };
        ToronHealthSignals {
            daemon_reachable,
            daemon_latency_ms,
            wake_liveness_ok,
            wake_never_stamped,
            wake_publish_failures,
            stuck_queued_sends,
        }
    }

    async fn probe_flywheel_snapshot(&self) -> Option<FlywheelPanel> {
        if std::env::var("TORON_TUI_NO_FLYWHEEL").ok().as_deref() == Some("1")
            || std::env::var("TORON_UNDER_TEST").is_ok()
        {
            return None;
        }
        let project = self.project.clone();
        let flywheel_bin =
            std::env::var("TORON_FLYWHEEL_BIN").unwrap_or_else(|_| "flywheel".to_string());
        let fut = tokio::process::Command::new(flywheel_bin)
            .args(["snapshot", &project])
            .output();
        let out = tokio::time::timeout(FLYWHEEL_SNAPSHOT_TIMEOUT, fut)
            .await
            .ok()?
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let val: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
        let diagnostics: Vec<Diagnostic> = val
            .get("diagnostics")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let degraded: Vec<String> = val
            .get("degraded")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default();
        let pin_count = val
            .get("pins")
            .and_then(|v| v.as_array())
            .map_or(0, Vec::len);
        Some(FlywheelPanel {
            project: val
                .get("project")
                .and_then(|v| v.as_str())
                .unwrap_or(&project)
                .to_string(),
            dispatcher: val
                .get("dispatcher")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown")
                .to_string(),
            degraded,
            pin_count,
            diagnostics,
        })
    }

    async fn post_board(&self, body: &str) -> anyhow::Result<BoardPost> {
        let agent = self.require_agent()?;
        validate_board_draft(body)?;
        let v = self
            .ask(
                "/v1/board/post",
                json!({"project": self.project, "channel": "main", "author": agent,
                       "body": body, "mentions": extract_mentions(body)}),
            )
            .await?;
        Ok(board_post(serde_json::from_value(v)?, None))
    }
}

/// One board message as a row, prefixed with its channel when not `main`.
fn board_post(m: BoardMessage, channel: Option<&str>) -> BoardPost {
    BoardPost {
        seq: m.seq,
        event_id: m.event_id,
        author: m.author,
        body: match channel {
            Some(label) => format!("[#{label}] {}", m.body),
            None => m.body,
        },
        mentions: m.mentions,
        created_at: m.created_at.max(0) as u64,
    }
}

/// The store root a serve reports on `/health`.
async fn serve_data_root(base: &str) -> Option<String> {
    let url = format!("{base}/health");
    tokio::task::spawn_blocking(move || {
        let config = ureq::config::Config::builder()
            .timeout_global(Some(HEALTH_HTTP_TIMEOUT))
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let text = agent
            .get(&url)
            .call()
            .ok()?
            .body_mut()
            .read_to_string()
            .ok()?;
        let v: Value = serde_json::from_str(&text).ok()?;
        v["data_root"].as_str().map(str::to_string)
    })
    .await
    .ok()
    .flatten()
}

fn probe_http_endpoint(endpoint: &str) -> (bool, Option<u64>) {
    let config = ureq::config::Config::builder()
        .timeout_global(Some(HEALTH_HTTP_TIMEOUT))
        .http_status_as_error(false)
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let started = std::time::Instant::now();
    match agent.get(endpoint).call() {
        Ok(_) => (true, Some(started.elapsed().as_millis() as u64)),
        Err(_) => (false, Some(started.elapsed().as_millis() as u64)),
    }
}

impl TuiHost for LiveHost {
    fn run(&self, effect: Effect) -> impl Future<Output = Msg> + Send {
        let this = self.clone();
        async move {
            match effect {
                Effect::LoadBoard => match this.fetch_board().await {
                    Ok(rows) => Msg::BoardLoaded(rows),
                    Err(e) => failure(Op::Board, e),
                },
                Effect::LoadRoster => match this.fetch_roster().await {
                    Ok(rows) => Msg::RosterLoaded(rows),
                    Err(e) => failure(Op::Roster, e),
                },
                Effect::LoadLeases => match this.fetch_leases().await {
                    Ok(rows) => Msg::LeasesLoaded(rows),
                    Err(e) => failure(Op::Leases, e),
                },
                Effect::LoadReceipts => match this.fetch_receipts().await {
                    Ok(counts) => Msg::ReceiptsLoaded(counts),
                    Err(e) => failure(Op::Receipts, e),
                },
                Effect::LoadSealedCounts => match this.fetch_sealed_counts().await {
                    Ok(counts) => Msg::SealedCountsLoaded(counts),
                    Err(e) => failure(Op::SealedCounts, e),
                },
                Effect::ProbeToronHealth => Msg::ToronHealthLoaded {
                    signals: this.probe_toron_health().await,
                    now_unix: now_unix(),
                },
                Effect::ProbeFlywheelSnapshot => Msg::FlywheelSnapshotLoaded {
                    panel: this.probe_flywheel_snapshot().await,
                    now_unix: now_unix(),
                },
                Effect::PostBoard { body } => match this.post_board(&body).await {
                    Ok(post) => Msg::BoardPosted(post),
                    Err(e) => failure(Op::Post, e),
                },
                Effect::Quit => Msg::Inflight(0),
            }
        }
    }

    fn now_unix(&self) -> u64 {
        now_unix()
    }

    fn settings(&self) -> SettingsState {
        self.settings.clone()
    }
}

pub const fn effect_op(effect: &Effect) -> Op {
    match effect {
        Effect::LoadBoard => Op::Board,
        Effect::LoadRoster => Op::Roster,
        Effect::LoadLeases => Op::Leases,
        Effect::LoadReceipts => Op::Receipts,
        Effect::LoadSealedCounts => Op::SealedCounts,
        Effect::ProbeToronHealth => Op::Health,
        Effect::ProbeFlywheelSnapshot => Op::Flywheel,
        Effect::PostBoard { .. } => Op::Post,
        Effect::Quit => Op::Health,
    }
}

fn failure(op: Op, e: anyhow::Error) -> Msg {
    Msg::Failed {
        op,
        message: format!("{e:#}"),
    }
}

#[cfg(test)]
pub mod fake {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::{Msg, TuiHost, now_unix};
    use crate::tui::model::{
        BoardPost, ReceiptCounts, RosterRow, SealedInboxCounts, SettingsState, ToronHealthSignals,
    };
    use crate::tui::msg::{Effect, Op};

    #[derive(Debug, Clone, Default)]
    #[allow(dead_code)]
    pub enum Reply {
        #[default]
        Ok,
        Fail(String),
        Hang,
        After(Duration),
    }

    #[derive(Clone, Default)]
    pub struct FakeHost {
        inner: Arc<FakeInner>,
    }

    #[derive(Default)]
    struct FakeInner {
        reply: Mutex<Reply>,
        seen: Mutex<Vec<Effect>>,
        settings: Mutex<SettingsState>,
    }

    #[allow(dead_code)]
    impl FakeHost {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn with_reply(reply: Reply) -> Self {
            let host = Self::default();
            *host.inner.reply.lock().expect("reply lock") = reply;
            host
        }

        pub fn seen(&self) -> Vec<Effect> {
            self.inner.seen.lock().expect("seen lock").clone()
        }
    }

    impl TuiHost for FakeHost {
        fn run(&self, effect: Effect) -> impl Future<Output = Msg> + Send {
            let script = self.inner.reply.lock().expect("reply lock").clone();
            self.inner
                .seen
                .lock()
                .expect("seen lock")
                .push(effect.clone());
            async move {
                match script {
                    Reply::Ok => canned(&effect),
                    Reply::Fail(message) => Msg::Failed {
                        op: op_of(&effect),
                        message,
                    },
                    Reply::Hang => std::future::pending().await,
                    Reply::After(d) => {
                        tokio::time::sleep(d).await;
                        canned(&effect)
                    }
                }
            }
        }

        fn now_unix(&self) -> u64 {
            now_unix()
        }

        fn settings(&self) -> SettingsState {
            self.inner.settings.lock().expect("settings lock").clone()
        }
    }

    pub fn canned(effect: &Effect) -> Msg {
        match effect {
            Effect::LoadBoard => Msg::BoardLoaded(vec![BoardPost {
                seq: 1,
                event_id: "ev1".into(),
                author: "AmberFalcon".into(),
                body: "hello swarm".into(),
                mentions: vec![],
                created_at: 1_700_000_000,
            }]),
            Effect::LoadRoster => Msg::RosterLoaded(vec![RosterRow {
                name: "AmberFalcon".into(),
                npub: "npub1live".into(),
                online: true,
                status: "working".into(),
                ..Default::default()
            }]),
            Effect::LoadLeases => Msg::LeasesLoaded(Vec::new()),
            Effect::LoadReceipts => Msg::ReceiptsLoaded(ReceiptCounts::default()),
            Effect::LoadSealedCounts => Msg::SealedCountsLoaded(SealedInboxCounts::default()),
            Effect::ProbeToronHealth => Msg::ToronHealthLoaded {
                signals: ToronHealthSignals::default(),
                now_unix: 1_700_000_000,
            },
            Effect::ProbeFlywheelSnapshot => Msg::FlywheelSnapshotLoaded {
                panel: None,
                now_unix: 1_700_000_000,
            },
            Effect::PostBoard { body } => Msg::BoardPosted(BoardPost {
                seq: 2,
                event_id: "ev2".into(),
                author: "AmberFalcon".into(),
                body: body.clone(),
                mentions: vec![],
                created_at: 1_700_000_010,
            }),
            Effect::Quit => Msg::Inflight(0),
        }
    }

    pub fn op_of(effect: &Effect) -> Op {
        super::effect_op(effect)
    }
}
