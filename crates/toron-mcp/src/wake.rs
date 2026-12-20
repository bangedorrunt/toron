// governed-by: ADR-0049
//! toron serve's wake host (ADR-0049): which seats have an adapter on the
//! events stream, the decider tick over every seat bound to a pane, and the
//! fallback orders the flywheel daemon carries out over `/v1/wake`.
//!
//! The rule is [`toron_core::fallback::decide`]; this file only gathers its
//! inputs and keeps the orders. Orders live in memory: after a restart the
//! next tick re-derives them from the store, and the grace window (counted
//! from the serve's start) keeps that from typing into every pane.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use toron_core::fallback::{Decision, RETRY_MS, SeatInput, decide};
use toron_core::mailbox::Mailbox;

/// How often the decider looks at every seat.
pub const TICK_MS: u64 = 5_000;

/// How often the serve posts `ack-sla-expired` for overdue ack-required
/// mail. The post is mail, so the decider rings it like any other.
pub const ACK_SLA_EVERY_MS: u64 = 60_000;

/// A seat: (canonical project, pin).
type SeatKey = (String, String);

/// One note for one seat, as flywheel sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub id: u64,
    pub project: String,
    pub pin: String,
    pub count: u64,
    /// The note to type.
    pub note: String,
    /// The pane the seat is bound to: the one place the note may go.
    /// flywheel types nowhere else, so a pin that another project also uses
    /// can never draw the note into the wrong pane.
    pub pane: String,
    /// Not offered again before this time (after a `deferred` report).
    #[serde(skip)]
    retry_at_ms: u64,
    /// The seat's window before [`Wake::check`] claimed it, put back by a
    /// `deferred` report. `None` while unclaimed.
    #[serde(skip)]
    claimed_over: Option<Option<u64>>,
}

#[derive(Default)]
struct Presence {
    live: u32,
    gone_since_ms: u64,
}

#[derive(Default)]
struct Inner {
    presence: HashMap<SeatKey, Presence>,
    orders: BTreeMap<SeatKey, Order>,
    last_order_ms: HashMap<SeatKey, u64>,
    next_id: u64,
}

/// The serve's wake host.
pub struct Wake {
    mailbox: Mailbox,
    started_ms: u64,
    inner: Mutex<Inner>,
    changed: tokio::sync::watch::Sender<u64>,
}

/// Held for as long as a seat's adapter keeps its events stream open.
pub struct SeatGuard {
    wake: Arc<Wake>,
    key: SeatKey,
}

impl Drop for SeatGuard {
    fn drop(&mut self) {
        let now = self.wake.now_ms();
        let mut inner = self.wake.lock();
        let p = inner.presence.entry(self.key.clone()).or_default();
        p.live = p.live.saturating_sub(1);
        if p.live == 0 {
            p.gone_since_ms = now;
        }
    }
}

impl Wake {
    #[must_use]
    pub fn new(mailbox: Mailbox) -> Arc<Self> {
        let started_ms = now_ms_of(&mailbox);
        Arc::new(Self {
            mailbox,
            started_ms,
            inner: Mutex::new(Inner::default()),
            changed: tokio::sync::watch::channel(0).0,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn now_ms(&self) -> u64 {
        now_ms_of(&self.mailbox)
    }

    async fn key(&self, project: &str, pin: &str) -> SeatKey {
        (
            self.mailbox.canonical_project(project).await,
            pin.to_owned(),
        )
    }

    /// A seat's adapter opened its events stream.
    pub async fn connect(self: &Arc<Self>, project: &str, pin: &str) -> SeatGuard {
        let key = self.key(project, pin).await;
        self.lock().presence.entry(key.clone()).or_default().live += 1;
        SeatGuard {
            wake: Arc::clone(self),
            key,
        }
    }

    fn adapter_gone_since(&self, inner: &Inner, key: &SeatKey) -> Option<u64> {
        match inner.presence.get(key) {
            Some(p) if p.live > 0 => None,
            Some(p) => Some(p.gone_since_ms.max(self.started_ms)),
            None => Some(self.started_ms),
        }
    }

    /// Every seat bound to a pane, with its reader and what waits for it.
    async fn seat_input(
        &self,
        project: &str,
        pin: &str,
    ) -> anyhow::Result<(SeatKey, u64, Option<u64>)> {
        let store = self.mailbox.inbox_store()?;
        let reader = self.mailbox.comms_npub(project, pin).await?;
        let cursor = store.cursor(&reader, &reader).await?;
        let (pending, oldest_us) = store.pending(&reader, cursor).await?;
        let oldest_ms = oldest_us.and_then(|us| u64::try_from(us / 1000).ok());
        Ok((self.key(project, pin).await, pending, oldest_ms))
    }

    fn decide_for(
        &self,
        inner: &Inner,
        key: &SeatKey,
        pending: u64,
        oldest: Option<u64>,
        now_ms: u64,
    ) -> Decision {
        decide(&SeatInput {
            pending,
            oldest_unread_ms: oldest,
            adapter_gone_since_ms: self.adapter_gone_since(inner, key),
            last_order_ms: inner.last_order_ms.get(key).copied(),
            now_ms,
        })
    }

    fn apply(
        &self,
        inner: &mut Inner,
        key: SeatKey,
        pane: &str,
        decision: Decision,
        now_ms: u64,
    ) -> bool {
        match decision {
            Decision::Nothing | Decision::Covered => inner.orders.remove(&key).is_some(),
            Decision::Hold { .. } => false,
            Decision::Order { count } => {
                if let Some(order) = inner.orders.get_mut(&key) {
                    // A claimed order whose window ran out with no report:
                    // the flywheel that claimed it died before saying what
                    // happened. Offer it again, now that a note is allowed.
                    let reopened = order.claimed_over.take().is_some();
                    if reopened {
                        order.retry_at_ms = 0;
                    }
                    let changed = reopened || order.count != count || order.pane != pane;
                    order.count = count;
                    order.pane = pane.to_owned();
                    order.note = toron_core::fallback::note(count);
                    return changed;
                }
                inner.next_id += 1;
                let order = Order {
                    id: inner.next_id,
                    project: key.0.clone(),
                    pin: key.1.clone(),
                    count,
                    note: toron_core::fallback::note(count),
                    pane: pane.to_owned(),
                    retry_at_ms: 0,
                    claimed_over: None,
                };
                inner.last_order_ms.insert(key.clone(), now_ms);
                inner.orders.insert(key, order);
                true
            }
        }
    }

    /// One pass of the decider over every seat bound to a pane.
    pub async fn tick(&self) -> anyhow::Result<()> {
        let Some(pool) = self.mailbox.index_pool() else {
            return Ok(());
        };
        let seats: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT project_slug, pin, pane_id FROM agent_bindings WHERE pane_id != '' ORDER BY project_slug, pin",
        )
        .fetch_all(pool)
        .await?;
        let mut inputs = Vec::with_capacity(seats.len());
        for (project, pin, pane) in &seats {
            match self.seat_input(project, pin).await {
                Ok((key, pending, oldest)) => inputs.push((key, pending, oldest, pane.clone())),
                Err(e) => tracing::debug!("wake: no inbox for {pin} in {project}: {e:#}"),
            }
        }
        let now = self.now_ms();
        let mut changed = false;
        {
            let mut inner = self.lock();
            let bound: std::collections::HashSet<&SeatKey> =
                inputs.iter().map(|(k, _, _, _)| k).collect();
            let before = inner.orders.len();
            inner.orders.retain(|k, _| bound.contains(k));
            changed |= inner.orders.len() != before;
            for (key, pending, oldest, pane) in &inputs {
                let decision = self.decide_for(&inner, key, *pending, *oldest, now);
                changed |= self.apply(&mut inner, key.clone(), pane, decision, now);
            }
        }
        if changed {
            self.changed.send_modify(|n| *n = n.wrapping_add(1));
        }
        Ok(())
    }

    /// Orders ready to carry out now.
    #[must_use]
    pub fn open_orders(&self) -> Vec<Order> {
        let now = self.now_ms();
        self.lock()
            .orders
            .values()
            .filter(|o| o.retry_at_ms <= now && o.claimed_over.is_none())
            .cloned()
            .collect()
    }

    /// Open orders; with none, wait up to `wait_ms` for one.
    pub async fn wait_orders(&self, wait_ms: u64) -> Vec<Order> {
        let mut rx = self.changed.subscribe();
        let deadline = tokio::time::Instant::now() + Duration::from_millis(wait_ms);
        loop {
            let orders = self.open_orders();
            if !orders.is_empty() {
                return orders;
            }
            let retry_in = self
                .lock()
                .orders
                .values()
                .filter(|o| o.claimed_over.is_none())
                .map(|o| o.retry_at_ms.saturating_sub(self.now_ms()))
                .min();
            let until = retry_in.map_or(deadline, |ms| {
                deadline.min(tokio::time::Instant::now() + Duration::from_millis(ms.max(1)))
            });
            if tokio::time::timeout_at(until, rx.changed()).await.is_err()
                && tokio::time::Instant::now() >= deadline
            {
                return self.open_orders();
            }
        }
    }

    fn by_id(inner: &Inner, id: u64) -> Option<SeatKey> {
        inner
            .orders
            .iter()
            .find(|(_, o)| o.id == id)
            .map(|(k, _)| k.clone())
    }

    /// Just before typing: does the order still stand? Re-reads the store,
    /// so work picked up since the last tick cancels it. A standing order is
    /// claimed: the seat's window starts now, before anything is typed, so a
    /// flywheel that types and then dies before its report never causes a
    /// second note in the window. A `deferred` report gives the window back.
    pub async fn check(&self, id: u64) -> Option<Order> {
        let key = Self::by_id(&self.lock(), id)?;
        if self.lock().orders.get(&key)?.claimed_over.is_some() {
            // Already claimed: a second carrier, or a retry of a carry-out
            // that may already have typed. Never a second note.
            return None;
        }
        let (_, pending, oldest) = self.seat_input(&key.0, &key.1).await.ok()?;
        let now = self.now_ms();
        let mut inner = self.lock();
        let decision = self.decide_for(&inner, &key, pending, oldest, now);
        let stands =
            matches!(decision, Decision::Order { .. } | Decision::Hold { .. }) && pending > 0;
        if !stands {
            inner.orders.remove(&key);
            return None;
        }
        let previous = inner.last_order_ms.get(&key).copied();
        let order = inner.orders.get_mut(&key)?;
        order.count = pending;
        order.note = toron_core::fallback::note(pending);
        if order.claimed_over.is_none() {
            order.claimed_over = Some(previous);
        }
        let order = order.clone();
        inner.last_order_ms.insert(key, now);
        Some(order)
    }

    /// flywheel typed the note (`delivered`) or the pane refused it
    /// (`deferred`). `false` when no such order is open.
    pub fn report(&self, id: u64, delivered: bool) -> bool {
        let now = self.now_ms();
        let mut inner = self.lock();
        let Some(key) = Self::by_id(&inner, id) else {
            return false;
        };
        if delivered {
            inner.orders.remove(&key);
            inner.last_order_ms.insert(key, now);
        } else if let Some(order) = inner.orders.get_mut(&key) {
            order.retry_at_ms = now + RETRY_MS;
            match order.claimed_over.take() {
                Some(Some(before)) => {
                    inner.last_order_ms.insert(key, before);
                }
                Some(None) => {
                    inner.last_order_ms.remove(&key);
                }
                None => {}
            }
        }
        true
    }

    /// Post `ack-sla-expired` for every project with a bound seat. Ack
    /// deadlines are a serve event like any other mail (ADR-0049 step 4b);
    /// nothing outside the serve has to poll for them.
    pub async fn ack_sla(&self) -> anyhow::Result<usize> {
        let Some(pool) = self.mailbox.index_pool() else {
            return Ok(0);
        };
        let projects: Vec<(String,)> =
            sqlx::query_as("SELECT DISTINCT project_slug FROM agent_bindings WHERE pane_id != ''")
                .fetch_all(pool)
                .await?;
        let mut posted = 0;
        for (project,) in projects {
            posted += self
                .mailbox
                .check_ack_sla_expired(&project, None)
                .await?
                .len();
        }
        Ok(posted)
    }

    /// Run the decider every [`TICK_MS`] and the ack-SLA scan every
    /// [`ACK_SLA_EVERY_MS`] for the life of the serve.
    pub fn spawn_ticks(self: &Arc<Self>) -> tokio::task::JoinHandle<()> {
        let wake = Arc::clone(self);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_millis(TICK_MS));
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let mut last_sla_ms = 0;
            loop {
                every.tick().await;
                let now = wake.now_ms();
                if now.saturating_sub(last_sla_ms) >= ACK_SLA_EVERY_MS {
                    last_sla_ms = now;
                    if let Err(e) = wake.ack_sla().await {
                        tracing::warn!("ack-sla scan failed: {e:#}");
                    }
                }
                if let Err(e) = wake.tick().await {
                    tracing::warn!("wake decider tick failed: {e:#}");
                }
            }
        })
    }
}

fn now_ms_of(mailbox: &Mailbox) -> u64 {
    u64::try_from(mailbox.now_us() / 1000).unwrap_or(0)
}

/// One `/v1/wake` call (operator only: the flywheel daemon).
#[derive(Deserialize)]
#[serde(tag = "verb", rename_all = "snake_case")]
pub enum WakeVerb {
    /// Open orders; with `wait_ms`, wait that long for one.
    Orders {
        #[serde(default)]
        wait_ms: u64,
    },
    /// Does order `id` still stand?
    Check { id: u64 },
    /// What became of order `id`.
    Report { id: u64, outcome: Outcome },
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Delivered,
    Deferred,
}

pub async fn v1_wake_handler(
    axum::extract::State(wake): axum::extract::State<Arc<Wake>>,
    axum::Json(verb): axum::Json<WakeVerb>,
) -> axum::Json<Value> {
    axum::Json(match verb {
        WakeVerb::Orders { wait_ms } => {
            json!({ "orders": wake.wait_orders(wait_ms.min(55_000)).await })
        }
        WakeVerb::Check { id } => json!({ "order": wake.check(id).await }),
        WakeVerb::Report { id, outcome } => {
            json!({ "ok": wake.report(id, outcome == Outcome::Delivered) })
        }
    })
}
