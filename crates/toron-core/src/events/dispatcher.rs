// governed-by: ADR-0039
#![forbid(unsafe_code)]

//! U3 producer: ONE trusted bus subscription classified for every active
//! subscription, plus the 60s sweep tick (ADR-0039 D3, bd-kz33f). No second
//! bus and no SQLite polling: facts arrive on the bus we already own.

use std::sync::Arc;
use std::time::Duration;

use crate::index::writer::{Clock, SystemClock};
use crate::nostr::{Event, Filter};
use serde_json::json;

use std::sync::atomic::{AtomicU64, Ordering};

use super::catalogue::{EventName, Fact, classify};
use super::kernel::{KernelMsg, SubscriptionModel, journal_then_run};
use super::store::{Subscription, SubscriptionStore};
use crate::bus::{Bus, SubscriptionEvent};

static GAP_SEQ: AtomicU64 = AtomicU64::new(0);

/// One pure append command planned by [`plan_dispatch`] or [`plan_gap`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DispatchCmd {
    pub subscription_id: String,
    pub hint: serde_json::Value,
    pub now_us: i64,
}

/// Pure pubkey-resolution step: apply an optional `(pin, projects)` lookup
/// from the agent roster onto a [`Fact`]. Gift-wrap kind-1059 carries a hex `p`
/// pubkey and no `t` project tag, so resolving it here lets [`classify`] and
/// project filtering stay pure over pin/project names.
#[must_use]
pub fn resolve_fact_with(mut fact: Fact, resolved: Option<(String, Vec<String>)>) -> Fact {
    if let Some((pin, projects)) = resolved {
        fact.subject_pin = Some(pin);
        if fact.project.as_deref().is_none_or(str::is_empty) {
            if projects.len() == 1 {
                fact.project = Some(projects[0].clone());
            }
            fact.candidate_projects = projects;
        }
    }
    fact
}

fn fact_matches_project(fact: &Fact, sub_project: &str) -> bool {
    if let Some(proj) = fact.project.as_deref().filter(|s| !s.is_empty()) {
        return proj == sub_project;
    }
    fact.candidate_projects.iter().any(|p| p == sub_project)
}

/// Pure subscription match: own-pin `classify`, exact event name, optional
/// `arguments.project`, and optional `arguments.importance` / `importance_not`
/// on `mail.addressed`. Missing importance counts as `normal` for both.
#[must_use]
pub fn match_subscription(fact: &Fact, sub: &Subscription) -> Option<EventName> {
    let subscriber = if sub.principal == "operator" {
        fact.subject_pin.clone().unwrap_or_default()
    } else {
        sub.principal.clone()
    };
    let name = classify(fact, &subscriber)?;
    if name.as_str() != sub.name {
        return None;
    }
    if let Some(sub_project) = sub
        .args
        .get("project")
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        && !fact_matches_project(fact, sub_project)
    {
        return None;
    }
    if name == EventName::MailAddressed {
        let actual_imp = fact.importance.as_deref().unwrap_or("normal");
        if let Some(wanted_imp) = sub
            .args
            .get("importance")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            && actual_imp != wanted_imp
        {
            return None;
        }
        if let Some(wanted_not) = sub
            .args
            .get("importance_not")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            && actual_imp == wanted_not
        {
            return None;
        }
    }
    Some(name)
}

/// Pure dispatch plan: map one resolved [`Fact`] across active subscriptions
/// into hint append commands. No I/O, clock or SQLite reads here.
#[must_use]
pub fn plan_dispatch(fact: &Fact, subs: &[Subscription], now_us: i64) -> Vec<DispatchCmd> {
    let mut cmds = Vec::new();
    for sub in subs {
        if let Some(name) = match_subscription(fact, sub) {
            let sub_project = sub
                .args
                .get("project")
                .and_then(serde_json::Value::as_str)
                .filter(|s| !s.is_empty());
            let project = fact
                .project
                .as_deref()
                .filter(|s| !s.is_empty())
                .or(sub_project)
                .unwrap_or("");
            let mut hint = json!({
                "event_id": fact.id,
                "name": name.as_str(),
                "project": project,
                "recipient_pin": fact.subject_pin,
                "correlation_id": null,
                "timestamp": now_us,
            });
            if name != EventName::MailAddressed {
                hint["sender_pin"] = json!(fact.subject_pin);
            }
            // bd-cdite: forward the typed urgency so occurrence.rs can carry it
            // into data.importance for the bridges. Absent = normal.
            if let Some(importance) = &fact.importance {
                hint["importance"] = json!(importance);
            }
            if let Some(mail_id) = &fact.mail_id {
                hint["mail_id"] = json!(mail_id);
            }
            cmds.push(DispatchCmd {
                subscription_id: sub.id.clone(),
                hint,
                now_us,
            });
        }
    }
    cmds
}

/// Pure gap plan: emit one gap hint per active subscription.
#[must_use]
pub fn plan_gap(subs: &[Subscription], event_id: &str, now_us: i64) -> Vec<DispatchCmd> {
    subs.iter()
        .map(|sub| {
            let project = sub
                .args
                .get("project")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            DispatchCmd {
                subscription_id: sub.id.clone(),
                hint: json!({
                    "event_id": event_id,
                    "name": "gap",
                    "project": project,
                    "sender_pin": sub.principal,
                    "timestamp": now_us,
                }),
                now_us,
            }
        })
        .collect()
}

/// One gap hint per active subscription when facts were shed or a store error
/// dropped a dispatch. Never silently lose facts (ADR-0039 D5, bd-sptj4).
pub async fn append_gap(store: &dyn SubscriptionStore, now_us: i64) {
    let Ok(subs) = store.list_active().await else {
        return;
    };
    let event_id = format!("gap:{}:{}", now_us, GAP_SEQ.fetch_add(1, Ordering::Relaxed));
    for cmd in plan_gap(&subs, &event_id, now_us) {
        let _ = store
            .append(&cmd.subscription_id, &cmd.hint, cmd.now_us)
            .await;
    }
}

/// Expiry through the pure kernel: tick each subscription, journal Terminate,
/// then execute it against the store (effect law). The clock is read once by
/// the caller and passed in.
pub async fn sweep_expired(store: &dyn SubscriptionStore, now_us: i64) -> anyhow::Result<usize> {
    let mut terminated = 0;
    for sub in store.list_active().await? {
        let model = SubscriptionModel {
            id: sub.id.clone(),
            expires_us: sub.expires_us,
            state: sub.state.clone(),
        };
        let next = journal_then_run(&model, &KernelMsg::Clock { now_us }, |effect| {
            tracing::info!("events effect journal sub={} {effect:?}", model.id);
        });
        if next.state == "terminated" && model.state != "terminated" {
            store.terminate(&sub.id).await?;
            terminated += 1;
        }
    }
    store.prune_deliveries(now_us).await?;
    Ok(terminated)
}

/// Read the fact a catalogue classifier needs from a bus event. `p` carries
/// the subject pin (an npub in production; the classifier compares it to the
/// subscriber's configured pin), `toron-kind` the semantic sub-kind.
pub fn fact_from_event(event: &Event) -> Fact {
    let tag = |name: &str| {
        event.tags.iter().find_map(|t| {
            let parts = t.as_slice();
            if parts.first().map(String::as_str) == Some(name) && parts.len() >= 2 {
                Some(parts[1].clone())
            } else {
                None
            }
        })
    };
    Fact {
        id: event.id.to_hex(),
        kind: event.kind.as_u16(),
        toron_kind: tag("toron-kind"),
        subject_pin: tag("p"),
        project: tag("t"),
        candidate_projects: Vec::new(),
        role_change: tag("role").is_some(),
        policy_change: tag("policy").is_some(),
        importance: tag("importance"),
        mail_id: tag("mid"),
    }
}

/// Resolve a Nostr pubkey in `fact.subject_pin` to `(pin, project)` via the
/// store's agent roster. Non-pubkey strings pass through unchanged.
pub async fn resolve_fact(fact: Fact, store: &dyn SubscriptionStore) -> anyhow::Result<Fact> {
    let resolved = match fact
        .subject_pin
        .as_deref()
        .and_then(|raw| crate::nostr::PublicKey::parse(raw).ok())
    {
        Some(pk) => store.resolve_pubkey(&pk.to_hex()).await?,
        None => None,
    };
    Ok(resolve_fact_with(fact, resolved))
}

/// Classify one fact for every active subscription and append hint-only rows.
/// Thin host around [`resolve_fact`] + [`plan_dispatch`].
pub async fn dispatch_fact(
    fact: &Fact,
    store: &dyn SubscriptionStore,
    now_us: i64,
) -> anyhow::Result<usize> {
    let resolved = resolve_fact(fact.clone(), store).await?;
    let subs = store.list_active().await?;
    let cmds = plan_dispatch(&resolved, &subs, now_us);
    let mut delivered = 0;
    for cmd in cmds {
        store
            .append(&cmd.subscription_id, &cmd.hint, cmd.now_us)
            .await?;
        delivered += 1;
    }
    Ok(delivered)
}

pub struct EventDispatcher {
    bus: Arc<dyn Bus>,
    store: Arc<dyn SubscriptionStore>,
    clock: Arc<dyn Clock>,
    tail_pool: Option<sqlx::SqlitePool>,
}

/// Head of the durable bus, used once when no cursor was ever saved so an
/// upgrade never replays the whole archive into live subscriptions.
async fn bus_head(pool: &sqlx::SqlitePool) -> anyhow::Result<i64> {
    let rowid: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(rowid), 0) FROM bus_events")
        .fetch_one(pool)
        .await?;
    Ok(rowid)
}

impl EventDispatcher {
    pub fn new(bus: Arc<dyn Bus>, store: Arc<dyn SubscriptionStore>) -> Self {
        Self {
            bus,
            store,
            clock: Arc::new(SystemClock),
            tail_pool: None,
        }
    }

    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    #[must_use]
    pub fn with_tail(mut self, pool: sqlx::SqlitePool) -> Self {
        self.tail_pool = Some(pool);
        self
    }

    async fn resume_cursor(self: &Arc<Self>, pool: &sqlx::SqlitePool) -> Option<i64> {
        match self.store.dispatcher_cursor().await {
            Ok(Some(seq)) => Some(seq as i64),
            Ok(None) => match bus_head(pool).await {
                Ok(head) => {
                    if let Err(e) = self.store.set_dispatcher_cursor(head as u64).await {
                        tracing::warn!("events dispatcher cursor init failed: {e}");
                        return None;
                    }
                    Some(head)
                }
                Err(e) => {
                    tracing::warn!("events dispatcher head read failed: {e}");
                    None
                }
            },
            Err(e) => {
                tracing::warn!("events dispatcher cursor read failed: {e}");
                None
            }
        }
    }

    async fn tail_once(
        self: &Arc<Self>,
        pool: &sqlx::SqlitePool,
        cursor: i64,
        stuck: &mut Option<i64>,
    ) -> i64 {
        let rows: Vec<(i64, String)> = match sqlx::query_as(
            "SELECT rowid, raw_json FROM bus_events WHERE rowid > ?1 ORDER BY rowid ASC LIMIT 256",
        )
        .bind(cursor)
        .fetch_all(pool)
        .await
        {
            Ok(rows) => rows,
            Err(e) => {
                tracing::warn!("events dispatcher tail read failed: {e}");
                return cursor;
            }
        };
        let mut next = cursor;
        for (rowid, raw) in rows {
            let event = match serde_json::from_str::<Event>(&raw) {
                Ok(event) => event,
                Err(e) => {
                    tracing::warn!(rowid, "events dispatcher skipped unparseable row: {e}");
                    next = rowid;
                    continue;
                }
            };
            let now = self.clock.now_us();
            let fact = fact_from_event(&event);
            if let Err(e) = dispatch_fact(&fact, self.store.as_ref(), now).await {
                tracing::warn!("events dispatcher tail: {e}");
                if *stuck != Some(rowid) {
                    append_gap(self.store.as_ref(), now).await;
                    *stuck = Some(rowid);
                }
                break;
            }
            *stuck = None;
            next = rowid;
        }
        if next != cursor
            && let Err(e) = self.store.set_dispatcher_cursor(next as u64).await
        {
            tracing::warn!("events dispatcher cursor write failed: {e}");
        }
        next
    }

    /// Hold one trusted subscription for the whole daemon. Its JoinHandle is
    /// aborted when the returned handle drops (serve shutdown).
    pub async fn start(self: Arc<Self>) -> anyhow::Result<DispatcherHandle> {
        // limit(0): replay no stored history on startup (and never use `since`,
        // because NIP-17 gift wraps randomize `created_at` up to 2 days back).
        let mut sub = self.bus.subscribe_trusted(Filter::new().limit(0)).await?;
        append_gap(self.store.as_ref(), self.clock.now_us()).await;
        let mut sweep = tokio::time::interval(Duration::from_secs(60));
        sweep.tick().await;
        let tail_pool = self.tail_pool.clone();
        let mut cursor: Option<i64> = match &tail_pool {
            Some(pool) => self.resume_cursor(pool).await,
            None => Some(0),
        };
        let mut tail = tokio::time::interval(Duration::from_millis(250));
        tail.tick().await;
        let task = tokio::spawn(async move {
            let mut seen_lag = 0u64;
            let mut backoff = Duration::from_millis(200);
            let mut stuck: Option<i64> = None;
            loop {
                loop {
                    let lag = sub.lag_count();
                    if lag > seen_lag {
                        append_gap(self.store.as_ref(), self.clock.now_us()).await;
                        seen_lag = lag;
                    }
                    tokio::select! {
                        item = sub.next() => match item {
                            Some(SubscriptionEvent::Event(event)) => {
                                let now = self.clock.now_us();
                                let fact = fact_from_event(&event);
                                if let Err(e) = dispatch_fact(&fact, self.store.as_ref(), now).await {
                                    tracing::warn!("events dispatcher: {e}");
                                    append_gap(self.store.as_ref(), now).await;
                                }
                            }
                            Some(SubscriptionEvent::Eose) => {}
                            Some(SubscriptionEvent::Closed(_)) | None => break,
                        },
                        _ = sweep.tick() => {
                            let now = self.clock.now_us();
                            if let Err(e) = sweep_expired(self.store.as_ref(), now).await {
                                tracing::warn!("events sweep: {e}");
                            }
                        }
                        _ = tail.tick(), if tail_pool.is_some() => {
                            if let Some(pool) = &tail_pool {
                                if cursor.is_none() {
                                    cursor = self.resume_cursor(pool).await;
                                }
                                if let Some(current) = cursor {
                                    cursor = Some(self.tail_once(pool, current, &mut stuck).await);
                                }
                            }
                        }
                    }
                }
                // The replay may not cover the hole: record one gap.
                append_gap(self.store.as_ref(), self.clock.now_us()).await;
                tokio::time::sleep(backoff).await;
                backoff = (backoff * 2).min(Duration::from_secs(30));
                match self.bus.subscribe_trusted(Filter::new().limit(0)).await {
                    Ok(next) => {
                        sub = next;
                        seen_lag = sub.lag_count();
                        tracing::info!("events dispatcher resubscribed");
                    }
                    Err(e) => tracing::warn!("events dispatcher resubscribe failed: {e}"),
                }
            }
        });
        Ok(DispatcherHandle(task))
    }
}

pub struct DispatcherHandle(tokio::task::JoinHandle<()>);
impl Drop for DispatcherHandle {
    fn drop(&mut self) {
        self.0.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::super::store::{Page, SubscribeSpec, Subscription};
    use super::*;
    use async_trait::async_trait;
    use serde_json::Value;
    use std::sync::Mutex;

    struct CountingStore {
        appends: Mutex<usize>,
        payloads: Mutex<Vec<String>>,
    }
    #[async_trait]
    impl SubscriptionStore for CountingStore {
        async fn subscribe(&self, _spec: &SubscribeSpec) -> anyhow::Result<Subscription> {
            unreachable!()
        }
        async fn get(&self, _id: &str) -> anyhow::Result<Option<Subscription>> {
            Ok(None)
        }
        async fn list_active(&self) -> anyhow::Result<Vec<Subscription>> {
            Ok(vec![Subscription {
                id: "s".into(),
                principal: "AmberProbe".into(),
                delivery: "poll".into(),
                name: "mail.addressed".into(),
                args_hash: "h".into(),
                args: json!({}),
                cursor: 0,
                created_us: 0,
                expires_us: None,
                state: "active".into(),
            }])
        }
        async fn dispatcher_cursor(&self) -> anyhow::Result<Option<u64>> {
            Ok(None)
        }
        async fn set_dispatcher_cursor(&self, _rowid: u64) -> anyhow::Result<()> {
            Ok(())
        }
        async fn append(&self, _id: &str, _payload: &Value, _now_us: i64) -> anyhow::Result<()> {
            *self.appends.lock().unwrap() += 1;
            self.payloads.lock().unwrap().push(_payload.to_string());
            Ok(())
        }
        async fn head(&self, _id: &str) -> anyhow::Result<u64> {
            Ok(0)
        }
        async fn poll(&self, _id: &str, _after: u64, _limit: u32) -> anyhow::Result<Page> {
            Ok(Page {
                events: vec![],
                cursor: 0,
                has_more: false,
                truncated: false,
            })
        }
        async fn unsubscribe(&self, _id: &str, _principal: &str) -> anyhow::Result<bool> {
            Ok(true)
        }
        async fn terminate(&self, _id: &str) -> anyhow::Result<()> {
            Ok(())
        }
        async fn prune_deliveries(&self, _now_us: i64) -> anyhow::Result<()> {
            Ok(())
        }
        async fn sweep(&self, _now_us: i64) -> anyhow::Result<usize> {
            Ok(0)
        }
    }

    /// bd-cdite: an urgent mail's typed importance reaches the hint row; absent
    /// importance stays absent (normal). This is the producer half of the chain.
    #[tokio::test]
    async fn a_fact_carries_its_typed_importance_into_the_hint() {
        let store = CountingStore {
            appends: Mutex::new(0),
            payloads: Mutex::new(Vec::new()),
        };
        let urgent = Fact {
            id: "e-urgent".into(),
            kind: 1059,
            subject_pin: Some("AmberProbe".into()),
            importance: Some("urgent".into()),
            ..Fact::default()
        };
        dispatch_fact(&urgent, &store, 1000)
            .await
            .expect("dispatch urgent");
        {
            let rows = store.payloads.lock().unwrap();
            let hint: Value = serde_json::from_str(&rows[0]).expect("hint json");
            assert_eq!(hint["importance"], "urgent", "typed urgency on the hint");
        }

        let store = CountingStore {
            appends: Mutex::new(0),
            payloads: Mutex::new(Vec::new()),
        };
        let normal = Fact {
            id: "e-normal".into(),
            kind: 1059,
            subject_pin: Some("AmberProbe".into()),
            ..Fact::default()
        };
        dispatch_fact(&normal, &store, 1000)
            .await
            .expect("dispatch normal");
        let rows = store.payloads.lock().unwrap();
        let hint: Value = serde_json::from_str(&rows[0]).expect("hint json");
        assert!(
            hint.get("importance").is_none(),
            "normal mail has no urgency bit"
        );
    }

    #[tokio::test]
    async fn a_lost_fact_appends_one_gap_per_active_subscription() {
        let store = CountingStore {
            appends: Mutex::new(0),
            payloads: Mutex::new(Vec::new()),
        };
        append_gap(&store, 1000).await;
        assert_eq!(*store.appends.lock().unwrap(), 1);
    }

    // A bus whose first trusted subscription closes immediately and whose
    // second one accepts a published fact later. Proves delivery survives a
    // closed stream instead of dying until daemon restart.
    struct ClosingBus {
        calls: AtomicU64,
        txs: Mutex<Vec<tokio::sync::mpsc::Sender<SubscriptionEvent>>>,
    }

    #[async_trait]
    impl crate::bus::Bus for ClosingBus {
        async fn publish(
            &self,
            _event: Event,
        ) -> Result<crate::bus::PublishOk, crate::bus::BusError> {
            unreachable!()
        }
        async fn subscribe(
            &self,
            filter: Filter,
        ) -> Result<crate::bus::Subscription, crate::bus::BusError> {
            self.subscribe_trusted(filter).await
        }
        async fn subscribe_trusted(
            &self,
            _filter: Filter,
        ) -> Result<crate::bus::Subscription, crate::bus::BusError> {
            let n = self.calls.fetch_add(1, Ordering::Relaxed);
            let (tx, rx) = tokio::sync::mpsc::channel(8);
            if n == 0 {
                tx.send(SubscriptionEvent::Closed("shed".into()))
                    .await
                    .unwrap();
            }
            self.txs.lock().unwrap().push(tx);
            Ok(crate::bus::Subscription::new(
                crate::bus::SubscriptionId::new(format!("fake-{n}")),
                rx,
            ))
        }
        async fn health(&self) -> Result<crate::bus::Health, crate::bus::BusError> {
            Ok(crate::bus::Health {
                ok: true,
                message: String::new(),
            })
        }
    }

    #[tokio::test]
    async fn a_lagging_subscription_exposes_its_drops() {
        use crate::bus::Bus;
        use crate::bus::in_process::{AuthPolicy, InProcessBus, InProcessBusConfig};

        let path =
            std::env::temp_dir().join(format!("toron-disp-lag-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let pool = crate::index::schema::connect(path.to_str().unwrap())
            .await
            .unwrap();
        crate::index::schema::migrate(&pool).await.unwrap();
        let bus = InProcessBus::open(
            pool,
            InProcessBusConfig {
                auth: AuthPolicy::AcceptAll,
                allowlist: Vec::new(),
                channel_capacity: 1,
                detailed_stage_logging: false,
            },
        )
        .await
        .unwrap();
        let sub = bus
            .subscribe_trusted(Filter::new().since(crate::nostr::Timestamp::now()))
            .await
            .unwrap();
        let keys = crate::nostr::Keys::generate();
        for i in 0..8 {
            let ev = crate::nostr::event::build_event(
                &keys,
                crate::nostr::kinds::toron_kind(crate::nostr::kinds::CHANNEL_MESSAGE),
                format!("flood-{i}"),
                vec![crate::nostr::Tag::parse(["p", "P"]).unwrap()],
                crate::nostr::Timestamp::now(),
            )
            .unwrap();
            bus.publish(ev).await.unwrap();
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(
            sub.lag_count() > 0,
            "publisher-side lag is observable on the stream"
        );
    }

    #[tokio::test]
    async fn a_since_filter_does_not_replay_stored_history() {
        use crate::bus::Bus;
        use crate::bus::in_process::{AuthPolicy, InProcessBus, InProcessBusConfig};

        let path =
            std::env::temp_dir().join(format!("toron-disp-replay-{}.sqlite", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let pool = crate::index::schema::connect(path.to_str().unwrap())
            .await
            .unwrap();
        crate::index::schema::migrate(&pool).await.unwrap();
        let bus = InProcessBus::open(
            pool,
            InProcessBusConfig {
                auth: AuthPolicy::AcceptAll,
                allowlist: Vec::new(),
                channel_capacity: 64,
                detailed_stage_logging: false,
            },
        )
        .await
        .unwrap();
        let keys = crate::nostr::Keys::generate();
        let old = crate::nostr::event::build_event(
            &keys,
            crate::nostr::kinds::toron_kind(crate::nostr::kinds::CHANNEL_MESSAGE),
            "old",
            vec![crate::nostr::Tag::parse(["p", "P"]).unwrap()],
            crate::nostr::Timestamp::from_secs(1),
        )
        .unwrap();
        bus.publish(old).await.unwrap();
        // Fresh dispatcher: since = now, so the old fact is not replayed.
        let mut sub = bus
            .subscribe_trusted(Filter::new().since(crate::nostr::Timestamp::now()))
            .await
            .unwrap();
        let mut replayed = 0;
        while let Ok(Some(item)) =
            tokio::time::timeout(std::time::Duration::from_millis(50), sub.next()).await
        {
            if matches!(item, SubscriptionEvent::Event(_)) {
                replayed += 1;
            }
        }
        assert_eq!(replayed, 0, "restart must not re-dispatch stored history");
    }

    #[tokio::test]
    async fn a_closed_stream_resubscribes_and_later_facts_still_arrive() {
        let bus = Arc::new(ClosingBus {
            calls: AtomicU64::new(0),
            txs: Mutex::new(Vec::new()),
        });
        let store = Arc::new(CountingStore {
            appends: Mutex::new(0),
            payloads: Mutex::new(Vec::new()),
        });
        let dispatcher = Arc::new(EventDispatcher::new(bus.clone(), store.clone()));
        let _handle = dispatcher.start().await.expect("start");

        // Wait for the resubscribe, then deliver a fact on the second stream.
        for _ in 0..40 {
            if bus.calls.load(Ordering::Relaxed) >= 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(
            bus.calls.load(Ordering::Relaxed) >= 2,
            "dispatcher resubscribed"
        );
        let keys = crate::nostr::Keys::generate();
        let event = crate::nostr::event::build_event(
            &keys,
            crate::nostr::kinds::toron_kind(crate::nostr::kinds::CHANNEL_MESSAGE),
            "later",
            vec![crate::nostr::Tag::parse(["p", "AmberProbe"]).unwrap()],
            crate::nostr::Timestamp::now(),
        )
        .unwrap();
        let tx = bus.txs.lock().unwrap()[1].clone();
        tx.send(SubscriptionEvent::Event(event)).await.unwrap();
        let mut ok = false;
        for _ in 0..40 {
            if store
                .payloads
                .lock()
                .unwrap()
                .iter()
                .any(|p| p.contains("mail.addressed"))
            {
                ok = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(ok, "the later fact arrived after resubscribe");
    }

    #[test]
    fn resolve_fact_with_sets_pin_and_missing_project_only() {
        let wrap_fact = Fact {
            id: "w1".into(),
            kind: 1059,
            subject_pin: Some("deadbeef".into()),
            project: None,
            ..Fact::default()
        };
        let resolved = resolve_fact_with(wrap_fact, Some(("PinA".into(), vec!["flywheel".into()])));
        assert_eq!(resolved.subject_pin.as_deref(), Some("PinA"));
        assert_eq!(resolved.project.as_deref(), Some("flywheel"));

        let tagged_fact = Fact {
            id: "w2".into(),
            kind: 9,
            subject_pin: Some("deadbeef".into()),
            project: Some("toron".into()),
            ..Fact::default()
        };
        let kept = resolve_fact_with(tagged_fact, Some(("PinA".into(), vec!["flywheel".into()])));
        assert_eq!(kept.subject_pin.as_deref(), Some("PinA"));
        assert_eq!(kept.project.as_deref(), Some("toron"));
    }

    #[test]
    fn plan_dispatch_filters_by_event_name_project_and_importance() {
        let sub = |id: &str, principal: &str, name: &str, args: serde_json::Value| Subscription {
            id: id.into(),
            principal: principal.into(),
            delivery: "poll".into(),
            name: name.into(),
            args_hash: String::new(),
            args,
            cursor: 0,
            created_us: 0,
            expires_us: None,
            state: "active".into(),
        };
        let subs = vec![
            sub(
                "s-mail-fly",
                "PinA",
                "mail.addressed",
                json!({"project": "flywheel"}),
            ),
            sub(
                "s-urgent-fly",
                "PinA",
                "mail.addressed",
                json!({"project": "flywheel", "importance": "urgent"}),
            ),
            sub(
                "s-res-fly",
                "PinA",
                "reservation.conflict",
                json!({"project": "flywheel"}),
            ),
            sub(
                "s-mail-tor",
                "PinA",
                "mail.addressed",
                json!({"project": "toron"}),
            ),
            sub("s-op-all", "operator", "mail.addressed", json!({})),
        ];

        let normal_fly = Fact {
            id: "m1".into(),
            kind: 1059,
            subject_pin: Some("PinA".into()),
            project: Some("flywheel".into()),
            ..Fact::default()
        };
        let ids: Vec<_> = plan_dispatch(&normal_fly, &subs, 42)
            .into_iter()
            .map(|c| c.subscription_id)
            .collect();
        assert_eq!(ids, vec!["s-mail-fly", "s-op-all"]);

        let urgent_fly = Fact {
            id: "m2".into(),
            kind: 1059,
            subject_pin: Some("PinA".into()),
            project: Some("flywheel".into()),
            importance: Some("urgent".into()),
            ..Fact::default()
        };
        let ids: Vec<_> = plan_dispatch(&urgent_fly, &subs, 43)
            .into_iter()
            .map(|c| c.subscription_id)
            .collect();
        assert_eq!(ids, vec!["s-mail-fly", "s-urgent-fly", "s-op-all"]);

        let conflict_fly = Fact {
            id: "c1".into(),
            kind: 9,
            toron_kind: Some("request-release".into()),
            subject_pin: Some("PinA".into()),
            project: Some("flywheel".into()),
            ..Fact::default()
        };
        let ids: Vec<_> = plan_dispatch(&conflict_fly, &subs, 44)
            .into_iter()
            .map(|c| c.subscription_id)
            .collect();
        assert_eq!(ids, vec!["s-res-fly"]);
    }

    #[test]
    fn importance_and_importance_not_partition_every_mail_value() {
        let sub = |id: &str, args: serde_json::Value| Subscription {
            id: id.into(),
            principal: "PinA".into(),
            delivery: "poll".into(),
            name: "mail.addressed".into(),
            args_hash: String::new(),
            args,
            cursor: 0,
            created_us: 0,
            expires_us: None,
            state: "active".into(),
        };
        for wanted in ["urgent", "normal"] {
            let equal = sub(
                &format!("equal-{wanted}"),
                json!({"project": "flywheel", "importance": wanted}),
            );
            let not_equal = sub(
                &format!("not-equal-{wanted}"),
                json!({"project": "flywheel", "importance_not": wanted}),
            );
            for actual in [
                None,
                Some("normal"),
                Some("urgent"),
                Some("high"),
                Some("low"),
                Some(""),
                Some("free text"),
            ] {
                let fact = Fact {
                    id: "m".into(),
                    kind: 1059,
                    subject_pin: Some("PinA".into()),
                    project: Some("flywheel".into()),
                    importance: actual.map(str::to_string),
                    ..Fact::default()
                };
                let yes_equal = match_subscription(&fact, &equal).is_some();
                let yes_not = match_subscription(&fact, &not_equal).is_some();
                assert!(
                    yes_equal ^ yes_not,
                    "actual {actual:?}, wanted {wanted}: importance={yes_equal} importance_not={yes_not}"
                );
                assert_eq!(
                    yes_equal,
                    actual.unwrap_or("normal") == wanted,
                    "actual {actual:?}, wanted {wanted}"
                );
            }
        }
    }

    #[test]
    fn importance_not_on_non_mail_events_is_ignored_like_importance() {
        let sub = Subscription {
            id: "res".into(),
            principal: "PinA".into(),
            delivery: "poll".into(),
            name: "reservation.conflict".into(),
            args_hash: String::new(),
            args: json!({"project": "flywheel", "importance_not": "urgent"}),
            cursor: 0,
            created_us: 0,
            expires_us: None,
            state: "active".into(),
        };
        let fact = Fact {
            id: "c".into(),
            kind: 9,
            toron_kind: Some("request-release".into()),
            subject_pin: Some("PinA".into()),
            project: Some("flywheel".into()),
            importance: Some("urgent".into()),
            ..Fact::default()
        };
        assert_eq!(
            match_subscription(&fact, &sub),
            Some(EventName::ReservationConflict)
        );
    }

    #[test]
    fn plan_dispatch_omits_sender_pin_on_mail_addressed_and_keeps_recipient_pin() {
        let sub = Subscription {
            id: "s-mail".into(),
            principal: "PinA".into(),
            delivery: "poll".into(),
            name: "mail.addressed".into(),
            args_hash: String::new(),
            args: json!({"project": "flywheel"}),
            cursor: 0,
            created_us: 0,
            expires_us: None,
            state: "active".into(),
        };
        let fact = Fact {
            id: "m-sealed".into(),
            kind: 1059,
            subject_pin: Some("PinA".into()),
            project: Some("flywheel".into()),
            ..Fact::default()
        };
        let cmds = plan_dispatch(&fact, &[sub], 99);
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].hint["recipient_pin"], "PinA");
        assert!(
            cmds[0].hint.get("sender_pin").is_none(),
            "sealed mail hint must not invent a wrong sender_pin from recipient"
        );
    }

    struct FailingPubkeyStore {
        payloads: Mutex<Vec<String>>,
    }

    #[async_trait]
    impl SubscriptionStore for FailingPubkeyStore {
        async fn subscribe(&self, _spec: &SubscribeSpec) -> anyhow::Result<Subscription> {
            unreachable!()
        }
        async fn get(&self, _id: &str) -> anyhow::Result<Option<Subscription>> {
            Ok(None)
        }
        async fn list_active(&self) -> anyhow::Result<Vec<Subscription>> {
            Ok(vec![Subscription {
                id: "s-err".into(),
                principal: "AmberProbe".into(),
                delivery: "poll".into(),
                name: "mail.addressed".into(),
                args_hash: "h".into(),
                args: json!({}),
                cursor: 0,
                created_us: 0,
                expires_us: None,
                state: "active".into(),
            }])
        }
        async fn dispatcher_cursor(&self) -> anyhow::Result<Option<u64>> {
            Ok(None)
        }
        async fn set_dispatcher_cursor(&self, _rowid: u64) -> anyhow::Result<()> {
            Ok(())
        }
        async fn append(&self, _id: &str, payload: &Value, _now_us: i64) -> anyhow::Result<()> {
            self.payloads.lock().unwrap().push(payload.to_string());
            Ok(())
        }
        async fn head(&self, _id: &str) -> anyhow::Result<u64> {
            Ok(0)
        }
        async fn poll(&self, _id: &str, _after: u64, _limit: u32) -> anyhow::Result<Page> {
            Ok(Page {
                events: vec![],
                cursor: 0,
                has_more: false,
                truncated: false,
            })
        }
        async fn unsubscribe(&self, _id: &str, _principal: &str) -> anyhow::Result<bool> {
            Ok(true)
        }
        async fn terminate(&self, _id: &str) -> anyhow::Result<()> {
            Ok(())
        }
        async fn prune_deliveries(&self, _now_us: i64) -> anyhow::Result<()> {
            Ok(())
        }
        async fn sweep(&self, _now_us: i64) -> anyhow::Result<usize> {
            Ok(0)
        }
        async fn resolve_pubkey(
            &self,
            _pubkey: &str,
        ) -> anyhow::Result<Option<(String, Vec<String>)>> {
            anyhow::bail!("simulated pubkey store failure")
        }
    }

    #[tokio::test]
    async fn resolve_pubkey_error_appends_gap_instead_of_dropping_mail() {
        let bus = Arc::new(ClosingBus {
            calls: AtomicU64::new(0),
            txs: Mutex::new(Vec::new()),
        });
        let store = Arc::new(FailingPubkeyStore {
            payloads: Mutex::new(Vec::new()),
        });
        let dispatcher = Arc::new(EventDispatcher::new(bus.clone(), store.clone()));
        let _handle = dispatcher.start().await.expect("start");
        for _ in 0..40 {
            if bus.calls.load(Ordering::Relaxed) >= 2 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        let sender = crate::nostr::Keys::generate();
        let tx = bus.txs.lock().unwrap()[1].clone();
        // Synchronize on one delivered non-pubkey mail before measuring the
        // gap delta so startup/resubscribe gaps are already settled.
        let canary = crate::nostr::event::build_event(
            &sender,
            crate::nostr::kinds::toron_kind(crate::nostr::kinds::CHANNEL_MESSAGE),
            "canary",
            vec![crate::nostr::Tag::parse(["p", "AmberProbe"]).unwrap()],
            crate::nostr::Timestamp::now(),
        )
        .unwrap();
        tx.send(SubscriptionEvent::Event(canary)).await.unwrap();
        for _ in 0..40 {
            if store
                .payloads
                .lock()
                .unwrap()
                .iter()
                .any(|p| p.contains("mail.addressed"))
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        let gap_count = || {
            store
                .payloads
                .lock()
                .unwrap()
                .iter()
                .filter(|p| p.contains("\"name\":\"gap\""))
                .count()
        };
        let gaps_before = gap_count();
        let recipient = crate::nostr::Keys::generate();
        let rumor = crate::nostr::gift_wrap::build_rumor(
            sender.public_key(),
            crate::nostr::Timestamp::now(),
            crate::nostr::Kind::PrivateDirectMessage,
            vec![],
            "sealed",
        );
        let wrap = crate::nostr::gift_wrap::gift_wrap_with_urgency(
            &sender,
            &recipient.public_key(),
            rumor,
            false,
        )
        .unwrap();
        tx.send(SubscriptionEvent::Event(wrap)).await.unwrap();
        let mut gaps_after = gaps_before;
        for _ in 0..40 {
            let count = gap_count();
            if count > gaps_before {
                gaps_after = count;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        assert!(
            gaps_after > gaps_before,
            "resolve_pubkey store failure must append a gap rather than dropping the mail silently (before={gaps_before}, after={gaps_after})"
        );
    }
}
