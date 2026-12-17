// governed-by: ADR-0020
//! `toron watch` on the serve that owns the store (`POST /v1/watch`).
//!
//! The watch runs here, beside the bus it reads, so a watcher never opens
//! the store itself: toron serve stays its only writer. The answer is NDJSON:
//! one line per matching event in the binding watch shape `{kind, id,
//! pubkey, content, tags, created_at}`, plus control lines that carry a
//! `watch` key and are never printed: `{"watch":"live"}` once the replay is
//! drained, and `{"watch":"end","reason":...}` when the watch stops on its
//! own (`done`, `timeout`, `idle` with `secs`, or `closed`).
//!
//! A CLI with no serve to ask runs the same [`run`] on its embedded store.

use std::collections::HashSet;
use std::time::Duration;

use nostr::prelude::Event;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use toron_core::bus::{Filter, SubscriptionEvent};
use toron_core::mailbox::Mailbox;
use toron_core::nostr::kinds::toron_kind;

use crate::plane::Usage;

/// The default kinds: chat, reactions, crew joins and leaves (ADR-0023),
/// jobs, receipts and role binds (ADR-0027 E4).
pub const DEFAULT_KINDS: &str = "9,7,39002,43001,20001,30013";

/// One watch request: the CLI's flags as they cross the wire.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WatchSpec {
    pub project: String,
    /// The watcher (required only to watch kind 1059, p-gated to self).
    #[serde(default, rename = "as")]
    pub as_name: Option<String>,
    /// Comma-separated kind allowlist.
    pub kinds: String,
    #[serde(default)]
    pub channel: Option<String>,
    /// Stop after the first match; needs `timeout_ms`.
    #[serde(default)]
    pub once: bool,
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    /// Stop after this many seconds with no event.
    #[serde(default)]
    pub idle_exit: Option<u64>,
}

/// Why a watch stopped on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchEnd {
    /// `--once` printed its match.
    Done,
    /// `--once` hit its deadline.
    Timeout,
    /// No event for `idle_exit` seconds.
    Idle(u64),
    /// The bus closed the subscription.
    Closed,
}

impl WatchEnd {
    /// The control line that ends a served watch.
    pub fn line(self) -> String {
        let v = match self {
            Self::Done => json!({"watch": "end", "reason": "done"}),
            Self::Timeout => json!({"watch": "end", "reason": "timeout"}),
            Self::Idle(secs) => json!({"watch": "end", "reason": "idle", "secs": secs}),
            Self::Closed => json!({"watch": "end", "reason": "closed"}),
        };
        v.to_string()
    }

    /// Read a control line back; `None` for an event line.
    pub fn parse(v: &Value) -> Option<Self> {
        if v.get("watch")?.as_str()? != "end" {
            return None;
        }
        Some(match v.get("reason").and_then(Value::as_str) {
            Some("done") => Self::Done,
            Some("timeout") => Self::Timeout,
            Some("idle") => Self::Idle(v.get("secs").and_then(Value::as_u64).unwrap_or(0)),
            _ => Self::Closed,
        })
    }
}

/// The marker line sent once the stored events are replayed.
pub const LIVE_LINE: &str = r#"{"watch":"live"}"#;

/// A watch checked against the store and ready to run.
pub struct Prepared {
    spec: WatchSpec,
    filter: Filter,
}

fn parse_kinds(s: &str) -> anyhow::Result<Vec<u16>> {
    s.split(',')
        .filter(|k| !k.trim().is_empty())
        .map(|k| {
            k.trim()
                .parse::<u16>()
                .map_err(|e| Usage(format!("bad kind {k:?}: {e}")).into())
        })
        .collect()
}

/// Check `spec` and build its bus filter; a caller mistake is a [`Usage`]
/// error. Kind 1059 stays p-gated to the watcher's own inbox (ADR-0020
/// Spec 6).
pub async fn prepare(mailbox: &Mailbox, spec: WatchSpec) -> anyhow::Result<Prepared> {
    if spec.once && spec.timeout_ms.is_none() {
        return Err(Usage("--once requires --timeout-ms (no infinite hang in CI)".into()).into());
    }
    let kinds = parse_kinds(&spec.kinds)?;
    let spec = WatchSpec {
        project: mailbox.canonical_project(&spec.project).await,
        ..spec
    };
    let mut filter = Filter::new().kinds(kinds.iter().map(|k| toron_kind(*k)));
    if let Some(channel) = &spec.channel {
        filter = filter.custom_tag(nostr::filter::SingleLetterTag::LOWERCASE_H, channel);
    }
    if kinds.contains(&1059) {
        let name = spec.as_name.as_deref().ok_or_else(|| {
            Usage("--as <name> is required to watch kind 1059 (p-gated to self)".into())
        })?;
        let whois = mailbox.whois(&spec.project, name).await.map_err(|_| {
            Usage(format!(
                "unknown agent name: {name} for project {}",
                spec.project
            ))
        })?;
        filter = filter.custom_tag(nostr::filter::SingleLetterTag::LOWERCASE_P, &whois.npub);
    }
    Ok(Prepared { spec, filter })
}

/// One event in the binding watch shape.
pub fn event_line(ev: &Event) -> String {
    let tags: Vec<Vec<String>> = ev.tags.iter().map(|t| t.clone().to_vec()).collect();
    json!({
        "kind": ev.kind.as_u16(),
        "id": ev.id.to_hex(),
        "pubkey": ev.pubkey.to_hex(),
        "content": ev.content,
        "tags": tags,
        "created_at": ev.created_at.as_secs(),
    })
    .to_string()
}

/// The raw `t` tag slug, skipping `toron:`-internal tags: project-scoped
/// events must match, un-scoped ones pass as project-agnostic.
fn raw_project_tag(tags: &[Vec<String>]) -> Option<&str> {
    tags.iter().find_map(|t| {
        if t.first().map(String::as_str) != Some("t") {
            return None;
        }
        let c = t.get(1)?;
        (!c.starts_with("toron:")).then_some(c.as_str())
    })
}

/// Dedup, project and channel in one place.
fn passes(seen: &mut HashSet<String>, ev: &Event, spec: &WatchSpec) -> bool {
    if !seen.insert(ev.id.to_hex()) {
        return false;
    }
    let tags: Vec<Vec<String>> = ev.tags.iter().map(|t| t.clone().to_vec()).collect();
    if raw_project_tag(&tags).is_some_and(|slug| slug != spec.project) {
        return false;
    }
    if let Some(ch) = &spec.channel {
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

/// Run a prepared watch: replay the stored matches, then follow the bus.
/// `emit` gets every line and returns false once nobody is listening, which
/// ends the watch quietly (`Ok(None)`).
pub async fn run(
    mailbox: &Mailbox,
    prepared: Prepared,
    mut emit: impl AsyncFnMut(String) -> bool,
) -> anyhow::Result<Option<WatchEnd>> {
    let Prepared { spec, filter } = prepared;
    let deadline = spec
        .timeout_ms
        .filter(|_| spec.once)
        .map(|ms| tokio::time::Instant::now() + Duration::from_millis(ms));
    let mut sub = mailbox.bus().subscribe_trusted(filter).await?;
    let mut seen = HashSet::new();
    loop {
        let wait = match (deadline, spec.idle_exit) {
            (Some(at), _) => at,
            (None, Some(secs)) => tokio::time::Instant::now() + Duration::from_secs(secs),
            (None, None) => tokio::time::Instant::now() + Duration::from_secs(u32::MAX.into()),
        };
        let next = match tokio::time::timeout_at(wait, sub.next()).await {
            Ok(next) => next,
            Err(_) if deadline.is_some() => return Ok(Some(WatchEnd::Timeout)),
            Err(_) => return Ok(Some(WatchEnd::Idle(spec.idle_exit.unwrap_or(0)))),
        };
        match next {
            None | Some(SubscriptionEvent::Closed(_)) if spec.once => {
                return Ok(Some(WatchEnd::Timeout));
            }
            None | Some(SubscriptionEvent::Closed(_)) => return Ok(Some(WatchEnd::Closed)),
            Some(SubscriptionEvent::Eose) => {
                if !emit(LIVE_LINE.to_string()).await {
                    return Ok(None);
                }
            }
            Some(SubscriptionEvent::Event(ev)) => {
                if !passes(&mut seen, &ev, &spec) {
                    continue;
                }
                if !emit(event_line(&ev)).await {
                    return Ok(None);
                }
                if spec.once {
                    return Ok(Some(WatchEnd::Done));
                }
            }
        }
    }
}

/// Run a prepared watch in its own task; its lines, control lines included,
/// arrive on the returned channel, which closes when the watch ends. Dropping
/// the receiver stops the watch.
pub fn spawn(mailbox: Mailbox, prepared: Prepared) -> tokio::sync::mpsc::Receiver<String> {
    let (tx, rx) = tokio::sync::mpsc::channel::<String>(256);
    tokio::spawn(async move {
        let lines = tx.clone();
        let emit = async move |line: String| lines.send(line).await.is_ok();
        let end = tokio::select! {
            end = run(&mailbox, prepared, emit) => end,
            () = tx.closed() => return,
        };
        let last = match end {
            Ok(Some(end)) => end.line(),
            Ok(None) => return,
            Err(e) => {
                json!({"watch": "end", "reason": "closed", "error": format!("{e:#}")}).to_string()
            }
        };
        let _ = tx.send(last).await;
    });
    rx
}

/// `POST /v1/watch`: 400 `{error, usage: true}` for a bad request, else a
/// 200 NDJSON stream that ends with the watch (or when the caller leaves).
pub async fn v1_watch_handler(
    axum::extract::State(mailbox): axum::extract::State<Mailbox>,
    axum::Json(spec): axum::Json<WatchSpec>,
) -> axum::response::Response {
    use axum::response::IntoResponse as _;
    let prepared = match prepare(&mailbox, spec).await {
        Ok(p) => p,
        Err(e) => {
            let status = if e.downcast_ref::<Usage>().is_some() {
                axum::http::StatusCode::BAD_REQUEST
            } else {
                axum::http::StatusCode::UNPROCESSABLE_ENTITY
            };
            return (
                status,
                axum::Json(json!({ "error": format!("{e:#}"), "usage": true })),
            )
                .into_response();
        }
    };
    let rx = spawn(mailbox, prepared);
    let body = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv()
            .await
            .map(|line| (Ok::<_, std::convert::Infallible>(line + "\n"), rx))
    });
    (
        [(axum::http::header::CONTENT_TYPE, "application/x-ndjson")],
        axum::body::Body::from_stream(body),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
    use toron_core::index::schema;

    async fn mailbox(dir: &tempfile::TempDir) -> Arc<Mailbox> {
        let db = dir.path().join("index.sqlite");
        let pool = schema::connect(db.to_str().unwrap())
            .await
            .expect("connect");
        schema::migrate(&pool).await.expect("migrate");
        let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
            .await
            .expect("bus");
        Arc::new(
            Mailbox::new(
                Arc::new(bus),
                dir.path().to_path_buf(),
                Some(toron_core::keys::generate()),
            )
            .with_index_pool(pool),
        )
    }

    fn chat(body: &str, channel: &str) -> Event {
        toron_core::nostr::event::build_event(
            &toron_core::keys::generate(),
            toron_kind(9),
            body,
            vec![
                toron_core::nostr::Tag::parse(["h", channel]).unwrap(),
                toron_core::nostr::Tag::parse(["t", "demo"]).unwrap(),
            ],
            toron_core::nostr::Timestamp::now(),
        )
        .expect("event")
    }

    fn spec(idle_exit: Option<u64>) -> WatchSpec {
        WatchSpec {
            project: "demo".into(),
            kinds: "9".into(),
            idle_exit,
            ..Default::default()
        }
    }

    /// Stored matches come first, then the live marker, then live events;
    /// another channel's post is filtered out.
    #[tokio::test]
    async fn replays_then_marks_live_then_follows() {
        let dir = tempfile::tempdir().unwrap();
        let mb = mailbox(&dir).await;
        mb.bus().publish(chat("stored", "a")).await.unwrap();
        let prepared = prepare(
            &mb,
            WatchSpec {
                channel: Some("a".into()),
                ..spec(Some(1))
            },
        )
        .await
        .unwrap();
        let publisher = mb.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            publisher.bus().publish(chat("other", "b")).await.unwrap();
            publisher.bus().publish(chat("live", "a")).await.unwrap();
        });
        let mut lines = Vec::new();
        let end = run(&mb, prepared, async |l: String| {
            lines.push(l);
            true
        })
        .await
        .unwrap();
        assert_eq!(end, Some(WatchEnd::Idle(1)));
        let bodies: Vec<String> = lines
            .iter()
            .map(|l| {
                let v: Value = serde_json::from_str(l).unwrap();
                v["content"].as_str().unwrap_or("<live>").to_string()
            })
            .collect();
        assert_eq!(bodies, ["stored", "<live>", "live"]);
    }

    /// A silent bus ends the watch after the idle window, not before and
    /// not long after (the zombie-watch contract; the CLI exits 4).
    #[tokio::test]
    async fn idle_exit_fires_on_silence() {
        let dir = tempfile::tempdir().unwrap();
        let mb = mailbox(&dir).await;
        let prepared = prepare(&mb, spec(Some(1))).await.unwrap();
        let started = std::time::Instant::now();
        let end = run(&mb, prepared, async |_l: String| true).await.unwrap();
        assert_eq!(end, Some(WatchEnd::Idle(1)));
        let took = started.elapsed();
        assert!(took >= Duration::from_millis(900), "took {took:?}");
        assert!(took < Duration::from_secs(5), "took {took:?}");
    }

    /// An event inside the window restarts the idle clock.
    #[tokio::test]
    async fn idle_exit_resets_on_event() {
        let dir = tempfile::tempdir().unwrap();
        let mb = mailbox(&dir).await;
        let prepared = prepare(&mb, spec(Some(1))).await.unwrap();
        let publisher = mb.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(600)).await;
            publisher.bus().publish(chat("alive", "a")).await.unwrap();
        });
        let started = std::time::Instant::now();
        let end = run(&mb, prepared, async |_l: String| true).await.unwrap();
        assert_eq!(end, Some(WatchEnd::Idle(1)));
        assert!(started.elapsed() >= Duration::from_millis(1500));
    }

    /// `--once` ends on its first match, or on its deadline.
    #[tokio::test]
    async fn once_ends_done_or_timeout() {
        let dir = tempfile::tempdir().unwrap();
        let mb = mailbox(&dir).await;
        let once = WatchSpec {
            once: true,
            timeout_ms: Some(300),
            ..spec(None)
        };
        let prepared = prepare(&mb, once.clone()).await.unwrap();
        let end = run(&mb, prepared, async |_l: String| true).await.unwrap();
        assert_eq!(end, Some(WatchEnd::Timeout));
        mb.bus().publish(chat("hit", "a")).await.unwrap();
        let prepared = prepare(&mb, once).await.unwrap();
        let end = run(&mb, prepared, async |_l: String| true).await.unwrap();
        assert_eq!(end, Some(WatchEnd::Done));
    }

    #[tokio::test]
    async fn once_needs_a_deadline() {
        let dir = tempfile::tempdir().unwrap();
        let mb = mailbox(&dir).await;
        let err = prepare(
            &mb,
            WatchSpec {
                once: true,
                ..spec(None)
            },
        )
        .await
        .err()
        .expect("usage error");
        assert!(err.downcast_ref::<Usage>().is_some());
    }
}
