// governed-by: ADR-0039
#![forbid(unsafe_code)]

//! Durable event subscriptions (ADR-0039 D3, bd-kz33f).
//! Identity is the hash of (principal, delivery, name, RFC-8785 args), so an
//! identical re-subscribe extends the same row instead of creating a new one.

use async_trait::async_trait;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;

/// Bumped after every stored delivery, so a stream waits on it instead of
/// polling (architecture proposal step 4e). Process-wide: one serve per
/// process, and a stream re-reads only its own subscription when woken.
static APPENDED: std::sync::LazyLock<tokio::sync::watch::Sender<u64>> =
    std::sync::LazyLock::new(|| tokio::sync::watch::channel(0).0);

/// A receiver that changes whenever any subscription gets a delivery.
#[must_use]
pub fn appended() -> tokio::sync::watch::Receiver<u64> {
    APPENDED.subscribe()
}

pub const MAX_PIN_TTL_US: i64 = 24 * 60 * 60 * 1_000_000;
/// A delivery row is a hint, not a second bus: keep the table bounded by both
/// age and count per subscription, pruned on append and by the sweep (ADR-0039).
pub const MAX_DELIVERIES_PER_SUB: i64 = 1000;
pub const DELIVERY_TTL_US: i64 = 24 * 60 * 60 * 1_000_000;

/// Deterministic canonical JSON for identity hashing (RFC 8785 shape: sorted
/// object keys, no insignificant whitespace). Numbers use serde_json's stable
/// rendering; the hash is an identity key, not a signed value.
pub fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => serde_json::to_string(s).expect("string encodes"),
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(canonical_json)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort_unstable();
            let body = keys
                .into_iter()
                .map(|k| {
                    format!(
                        "{}:{}",
                        serde_json::to_string(k).expect("key encodes"),
                        canonical_json(&map[k])
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("{{{body}}}")
        }
    }
}

pub fn args_hash(args: &Value) -> String {
    hex::encode(Sha256::digest(canonical_json(args).as_bytes()))
}

/// The one gap/cursor rule shared by poll and stream: if `after` fell off the
/// pruned end, report a gap and resume from the oldest servable row.
pub fn gap_floor(after: u64, oldest: Option<i64>) -> (bool, i64) {
    let truncated = oldest.is_some_and(|oldest| (after as i64) < oldest - 1);
    let start = oldest
        .map(|o| (after as i64).max(o - 1))
        .unwrap_or(after as i64);
    (truncated, start)
}

fn subscription_id(principal: &str, delivery: &str, name: &str, hash: &str) -> String {
    hex::encode(Sha256::digest(
        format!("{principal}\0{delivery}\0{name}\0{hash}").as_bytes(),
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subscription {
    pub id: String,
    pub principal: String,
    pub delivery: String,
    pub name: String,
    pub args_hash: String,
    pub args: Value,
    pub cursor: u64,
    pub created_us: i64,
    pub expires_us: Option<i64>,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub seq: u64,
    pub payload: String,
    /// When the delivery was stored; used for the Final maxAgeMs replay floor.
    pub created_us: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub events: Vec<Delivery>,
    pub cursor: u64,
    pub has_more: bool,
    pub truncated: bool,
}

/// Count-only view for one participant. Deliberately carries no ids, no
/// payloads and no hints — a signal link learns how busy a seat is, never what
/// the messages say (bd-2ghz8 least-privilege).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrincipalCounts {
    pub pending: u64,
    pub urgent: u64,
    pub waking: u64,
    pub cursor: u64,
}

/// Subscription names whose undelivered events count as urgent.
fn urgent_name(name: &str) -> bool {
    matches!(name, "reservation.conflict" | "ack_sla_expired")
}

#[derive(Clone, Debug)]
pub struct SubscribeSpec {
    pub principal: String,
    pub is_pin: bool,
    pub delivery: String,
    pub name: String,
    pub args: Value,
    pub ttl_us: Option<i64>,
    pub now_us: i64,
}

#[async_trait]
pub trait SubscriptionStore: Send + Sync {
    /// Upsert on identity. A pin's TTL is capped at 24h; the operator may ask
    /// for no expiry (`None`). Identical re-subscribe keeps the same id and
    /// extends the expiry (AE2).
    async fn subscribe(&self, spec: &SubscribeSpec) -> anyhow::Result<Subscription>;

    /// Upsert by `(principal, name, args)` for stock-client `poll`/`stream`
    /// requests that omit `subscriptionId`, reusing any active non-webhook row.
    async fn upsert_by_key(&self, spec: &SubscribeSpec) -> anyhow::Result<Subscription> {
        self.subscribe(spec).await
    }

    /// Resolve a Nostr pubkey (hex) to `(pin_name, project_slugs)` from the
    /// agent roster. Fake stores return `None`.
    async fn resolve_pubkey(&self, _pubkey: &str) -> anyhow::Result<Option<(String, Vec<String>)>> {
        Ok(None)
    }

    async fn get(&self, id: &str) -> anyhow::Result<Option<Subscription>>;
    async fn list_active(&self) -> anyhow::Result<Vec<Subscription>>;

    /// Durable dispatcher position in `bus_events.rowid`. `None` means this
    /// dispatcher never saved one, so it starts at the current head.
    async fn dispatcher_cursor(&self) -> anyhow::Result<Option<u64>>;

    async fn set_dispatcher_cursor(&self, rowid: u64) -> anyhow::Result<()>;

    /// Record that a stream delivered up to `seq`, so a reconnect that
    /// carries no resume point picks up after it instead of replaying.
    async fn mark_delivered(&self, _id: &str, _seq: u64) -> anyhow::Result<()> {
        Ok(())
    }

    async fn append(&self, id: &str, payload: &Value, now_us: i64) -> anyhow::Result<()>;
    async fn poll(&self, id: &str, after: u64, limit: u32) -> anyhow::Result<Page>;
    /// Current head position for one subscription (max delivery seq, 0 when
    /// empty). A null poll cursor starts from here (SEP-3415: no replay).
    async fn head(&self, id: &str) -> anyhow::Result<u64>;
    async fn unsubscribe(&self, id: &str, principal: &str) -> anyhow::Result<bool>;
    /// Execute a kernel Terminate effect against one subscription.
    async fn terminate(&self, id: &str) -> anyhow::Result<()>;
    /// Prune old delivery rows without touching subscription states.
    async fn prune_deliveries(&self, now_us: i64) -> anyhow::Result<()>;
    async fn sweep(&self, now_us: i64) -> anyhow::Result<usize>;

    /// Counts for one participant across its live subscriptions. Polls are
    /// used internally but only the integers escape — no payload, id or hint
    /// is returned to the caller (bd-2ghz8).
    async fn counts_for(&self, principal: &str, now_us: i64) -> anyhow::Result<PrincipalCounts> {
        let mut out = PrincipalCounts::default();
        for sub in self.list_active().await? {
            if sub.principal != principal || sub.expires_us.is_some_and(|e| e <= now_us) {
                continue;
            }
            out.cursor = out.cursor.max(sub.cursor);
            out.waking = out.waking.saturating_add(1);
            let page = self
                .poll(&sub.id, sub.cursor, MAX_DELIVERIES_PER_SUB as u32)
                .await?;
            let n = page.events.len() as u64;
            out.pending = out.pending.saturating_add(n);
            if urgent_name(&sub.name) {
                out.urgent = out.urgent.saturating_add(n);
            }
        }
        Ok(out)
    }
}

#[derive(Clone)]
pub struct SqliteSubscriptionStore {
    pool: SqlitePool,
}

impl SqliteSubscriptionStore {
    pub const fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn effective_ttl(requested: Option<i64>, is_pin: bool) -> anyhow::Result<Option<i64>> {
    match (requested, is_pin) {
        (None, true) => Ok(Some(MAX_PIN_TTL_US)),
        (None, false) => Ok(None),
        (Some(ttl), true) if ttl <= 0 || ttl > MAX_PIN_TTL_US => Ok(Some(MAX_PIN_TTL_US)),
        (Some(ttl), _) => Ok(Some(ttl)),
    }
}

type SubRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    i64,
    i64,
    Option<i64>,
    String,
);

fn parse_args(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or_else(|_| serde_json::json!({}))
}

fn row_to_sub(
    (
        id,
        principal,
        delivery,
        name,
        args_hash,
        args_raw,
        cursor,
        created_us,
        expires_us,
        state,
    ): SubRow,
) -> Subscription {
    Subscription {
        id,
        principal,
        delivery,
        name,
        args_hash,
        args: parse_args(&args_raw),
        cursor: cursor as u64,
        created_us,
        expires_us,
        state,
    }
}

#[async_trait]
impl SubscriptionStore for SqliteSubscriptionStore {
    async fn subscribe(&self, spec: &SubscribeSpec) -> anyhow::Result<Subscription> {
        let SubscribeSpec {
            principal,
            is_pin,
            delivery,
            name,
            args,
            ttl_us,
            now_us,
        } = spec;
        let ttl = effective_ttl(*ttl_us, *is_pin)?;
        let now_us = *now_us;
        let expires = ttl.map(|t| now_us.saturating_add(t));
        let hash = args_hash(args);
        let args_json = canonical_json(args);
        let id = subscription_id(principal, delivery, name, &hash);
        if let Some(row) = self.get(&id).await? {
            let expires = ttl.map(|t| now_us.saturating_add(t));
            sqlx::query(
                "UPDATE event_subscriptions SET expires_us = ?, args = ?, state = 'active' WHERE id = ?",
            )
            .bind(expires)
            .bind(&args_json)
            .bind(&id)
            .execute(&self.pool)
            .await?;
            return Ok(Subscription {
                expires_us: expires,
                args: args.clone(),
                state: "active".into(),
                ..row
            });
        }
        sqlx::query(
            "INSERT INTO event_subscriptions \
             (id, principal, delivery, name, args_hash, args, cursor, created_us, expires_us, state) \
             VALUES (?, ?, ?, ?, ?, ?, 0, ?, ?, 'active')",
        )
        .bind(&id)
        .bind(principal)
        .bind(delivery)
        .bind(name)
        .bind(&hash)
        .bind(&args_json)
        .bind(now_us)
        .bind(expires)
        .execute(&self.pool)
        .await?;
        Ok(Subscription {
            id,
            principal: principal.clone(),
            delivery: delivery.clone(),
            name: name.clone(),
            args_hash: hash,
            args: args.clone(),
            cursor: 0,
            created_us: now_us,
            expires_us: expires,
            state: "active".into(),
        })
    }

    async fn upsert_by_key(&self, spec: &SubscribeSpec) -> anyhow::Result<Subscription> {
        let hash = args_hash(&spec.args);
        let existing = sqlx::query_as::<_, SubRow>(
            "SELECT id, principal, delivery, name, args_hash, args, cursor, created_us, expires_us, state \
             FROM event_subscriptions \
             WHERE principal = ?1 AND name = ?2 AND args_hash = ?3 AND delivery != 'webhook' \
             ORDER BY (state = 'active') DESC, created_us ASC, id ASC LIMIT 1",
        )
        .bind(&spec.principal)
        .bind(&spec.name)
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await?;
        if let Some(row) = existing.map(row_to_sub) {
            let ttl = effective_ttl(spec.ttl_us, spec.is_pin)?;
            let expires = ttl.map(|t| spec.now_us.saturating_add(t));
            let args_json = canonical_json(&spec.args);
            sqlx::query(
                "UPDATE event_subscriptions SET expires_us = ?, args = ?, state = 'active' WHERE id = ?",
            )
            .bind(expires)
            .bind(&args_json)
            .bind(&row.id)
            .execute(&self.pool)
            .await?;
            return Ok(Subscription {
                expires_us: expires,
                args: spec.args.clone(),
                state: "active".into(),
                ..row
            });
        }
        self.subscribe(spec).await
    }

    async fn resolve_pubkey(&self, pubkey: &str) -> anyhow::Result<Option<(String, Vec<String>)>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, project_slug FROM agents WHERE pubkey = ?1 \
             ORDER BY COALESCE(last_active_ts_us, created_ts_us) DESC, id DESC",
        )
        .bind(pubkey)
        .fetch_all(&self.pool)
        .await?;
        let Some((pin, _)) = rows.first().cloned() else {
            return Ok(None);
        };
        let mut projects: Vec<String> = rows
            .into_iter()
            .filter(|(name, _)| *name == pin)
            .map(|(_, slug)| slug)
            .collect();
        projects.sort();
        projects.dedup();
        Ok(Some((pin, projects)))
    }

    async fn get(&self, id: &str) -> anyhow::Result<Option<Subscription>> {
        let row = sqlx::query_as::<_, SubRow>(
            "SELECT id, principal, delivery, name, args_hash, args, cursor, created_us, expires_us, state \
             FROM event_subscriptions WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(row_to_sub))
    }

    async fn list_active(&self) -> anyhow::Result<Vec<Subscription>> {
        let rows = sqlx::query_as::<_, SubRow>(
            "SELECT id, principal, delivery, name, args_hash, args, cursor, created_us, expires_us, state \
             FROM event_subscriptions WHERE state = 'active' ORDER BY id",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(row_to_sub).collect())
    }

    async fn dispatcher_cursor(&self) -> anyhow::Result<Option<u64>> {
        let rowid: Option<i64> =
            sqlx::query_scalar("SELECT seq FROM event_dispatcher_cursor WHERE id = 'events'")
                .fetch_optional(&self.pool)
                .await?;
        Ok(rowid.map(|v| v.max(0) as u64))
    }

    async fn mark_delivered(&self, id: &str, seq: u64) -> anyhow::Result<()> {
        sqlx::query("UPDATE event_subscriptions SET cursor = MAX(cursor, ?1) WHERE id = ?2")
            .bind(i64::try_from(seq).unwrap_or(i64::MAX))
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn set_dispatcher_cursor(&self, rowid: u64) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO event_dispatcher_cursor (id, seq) VALUES ('events', ?1) \
             ON CONFLICT(id) DO UPDATE SET seq = excluded.seq",
        )
        .bind(i64::try_from(rowid).unwrap_or(i64::MAX))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn append(&self, id: &str, payload: &Value, now_us: i64) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        if let Some(event_id) = payload
            .get("event_id")
            .and_then(serde_json::Value::as_str)
            .filter(|value| !value.is_empty())
        {
            let claimed = sqlx::query(
                "INSERT OR IGNORE INTO event_delivery_keys (subscription_id, event_id) VALUES (?, ?)",
            )
            .bind(id)
            .bind(event_id)
            .execute(&mut *tx)
            .await?
            .rows_affected();
            if claimed == 0 {
                tx.commit().await?;
                return Ok(());
            }
        }
        sqlx::query(
            "INSERT INTO event_deliveries (subscription_id, payload, created_us) VALUES (?, ?, ?)",
        )
        .bind(id)
        .bind(serde_json::to_string(payload)?)
        .bind(now_us)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        APPENDED.send_modify(|n| *n = n.wrapping_add(1));
        Ok(())
    }

    async fn poll(&self, id: &str, after: u64, limit: u32) -> anyhow::Result<Page> {
        // bd-sptj4 gap contract: if the cursor fell off the pruned end, report
        // truncated and hand back a fresh servable cursor instead of lying.
        let oldest: Option<i64> =
            sqlx::query_scalar("SELECT MIN(seq) FROM event_deliveries WHERE subscription_id = ?")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
        let (truncated, start) = gap_floor(after, oldest);
        let rows = sqlx::query_as::<_, (i64, String, i64)>(
            "SELECT seq, payload, created_us FROM event_deliveries \
             WHERE subscription_id = ? AND seq > ? ORDER BY seq ASC LIMIT ?",
        )
        .bind(id)
        .bind(start)
        .bind(limit as i64 + 1)
        .fetch_all(&self.pool)
        .await?;
        let has_more = rows.len() > limit as usize;
        let rows: Vec<_> = rows.into_iter().take(limit as usize).collect();
        let cursor = rows.last().map(|(seq, _, _)| *seq as u64).unwrap_or(after);
        let events = rows
            .into_iter()
            .map(|(seq, payload, created_us)| Delivery {
                seq: seq as u64,
                payload,
                created_us,
            })
            .collect();
        Ok(Page {
            events,
            cursor,
            has_more,
            truncated,
        })
    }

    async fn head(&self, id: &str) -> anyhow::Result<u64> {
        let max: Option<i64> =
            sqlx::query_scalar("SELECT MAX(seq) FROM event_deliveries WHERE subscription_id = ?")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
        Ok(max.unwrap_or(0).max(0) as u64)
    }

    async fn unsubscribe(&self, id: &str, principal: &str) -> anyhow::Result<bool> {
        let Some(row) = self.get(id).await? else {
            return Ok(true); // idempotent on unknown id
        };
        if row.principal != principal {
            return Ok(false); // another principal's id is denied
        }
        sqlx::query("UPDATE event_subscriptions SET state = 'terminated' WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(true)
    }

    async fn terminate(&self, id: &str) -> anyhow::Result<()> {
        sqlx::query("UPDATE event_subscriptions SET state = 'terminated' WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn prune_deliveries(&self, now_us: i64) -> anyhow::Result<()> {
        let cutoff = now_us.saturating_sub(DELIVERY_TTL_US);
        let ids: Vec<String> = sqlx::query_scalar("SELECT id FROM event_subscriptions")
            .fetch_all(&self.pool)
            .await?;
        for id in ids {
            let victims: Vec<(i64, Option<String>)> = sqlx::query_as(
                "SELECT seq, json_extract(payload, '$.event_id') FROM event_deliveries \
                 WHERE subscription_id = ?1 AND (created_us < ?2 OR seq NOT IN ( \
                     SELECT seq FROM event_deliveries WHERE subscription_id = ?1 \
                     ORDER BY seq DESC LIMIT ?3))",
            )
            .bind(&id)
            .bind(cutoff)
            .bind(MAX_DELIVERIES_PER_SUB)
            .fetch_all(&self.pool)
            .await?;
            if victims.is_empty() {
                continue;
            }
            let mut tx = self.pool.begin().await?;
            for (seq, event_id) in victims {
                if let Some(event_id) = event_id {
                    sqlx::query(
                        "DELETE FROM event_delivery_keys WHERE subscription_id = ?1 AND event_id = ?2",
                    )
                    .bind(&id)
                    .bind(event_id)
                    .execute(&mut *tx)
                    .await?;
                }
                sqlx::query("DELETE FROM event_deliveries WHERE seq = ?1")
                    .bind(seq)
                    .execute(&mut *tx)
                    .await?;
            }
            tx.commit().await?;
        }
        Ok(())
    }

    async fn sweep(&self, now_us: i64) -> anyhow::Result<usize> {
        self.prune_deliveries(now_us).await?;
        let out = sqlx::query(
            "UPDATE event_subscriptions SET state = 'terminated' \
             WHERE state = 'active' AND expires_us IS NOT NULL AND expires_us <= ?",
        )
        .bind(now_us)
        .execute(&self.pool)
        .await?;
        Ok(out.rows_affected() as usize)
    }
}
