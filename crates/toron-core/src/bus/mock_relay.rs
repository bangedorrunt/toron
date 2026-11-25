// governed-by: ADR-0003
#![forbid(unsafe_code)]

//! Minimal in-process NIP-01 relay used ONLY by tests (`#[cfg(test)]`).
//!
//! Speaks the real WS frame protocol over `tokio-tungstenite`: accepts a
//! connection, handles `EVENT` (verify + store + reply `OK`), `REQ` (replay
//! matching stored events, send `EOSE`, then forward live events to ALL
//! connections' matching subscriptions via a shared broadcast). Enough to
//! integration-test `RelayBus` end-to-end without external network.

#![cfg(test)]

use std::borrow::Cow;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::Message as WsMessage;

use futures_util::{SinkExt, StreamExt};

use crate::nostr::{Event, Filter, MatchEventOptions, SubscriptionId};
use ::nostr::message::client::ClientMessage;
use ::nostr::message::relay::RelayMessage;

/// In-memory relay state shared across connections.
#[derive(Default)]
struct RelayState {
    events: Vec<Event>,
    close_fired: AtomicBool,
}

/// Deterministic frame faults for simulation tests. `none()` keeps the
/// relay's normal behaviour.
#[derive(Debug, Clone)]
pub struct FaultPlan {
    pub seed: u64,
    pub drop_pct: u8,
    pub dup_pct: u8,
    pub reorder_window: usize,
    pub eose_delay_ms: u64,
    pub close_after: Option<usize>,
}

impl FaultPlan {
    pub fn none() -> Self {
        Self {
            seed: 0,
            drop_pct: 0,
            dup_pct: 0,
            reorder_window: 0,
            eose_delay_ms: 0,
            close_after: None,
        }
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

type WsSink = futures_util::stream::SplitSink<WebSocketStream<TcpStream>, WsMessage>;

struct FaultSink {
    plan: FaultPlan,
    rng: u64,
    sent: usize,
    pending: Vec<WsMessage>,
}

impl FaultSink {
    fn new(plan: FaultPlan) -> Self {
        Self {
            rng: plan.seed,
            plan,
            sent: 0,
            pending: Vec::new(),
        }
    }

    fn closed(&self) -> bool {
        self.plan.close_after.is_some_and(|n| self.sent >= n)
    }

    async fn flush(&mut self, sink: &mut WsSink) -> anyhow::Result<()> {
        let pending = std::mem::take(&mut self.pending);
        for msg in pending.into_iter().rev() {
            sink.send(msg).await?;
            self.sent += 1;
        }
        Ok(())
    }

    async fn frame(&mut self, sink: &mut WsSink, msg: WsMessage) -> anyhow::Result<()> {
        if self.plan.drop_pct > 0 && splitmix64(&mut self.rng) % 100 < u64::from(self.plan.drop_pct)
        {
            return Ok(());
        }
        let dup =
            self.plan.dup_pct > 0 && splitmix64(&mut self.rng) % 100 < u64::from(self.plan.dup_pct);
        if self.plan.reorder_window == 0 {
            sink.send(msg.clone()).await?;
            self.sent += 1;
            if dup {
                sink.send(msg).await?;
                self.sent += 1;
            }
            return Ok(());
        }
        self.pending.push(msg.clone());
        if dup {
            self.pending.push(msg);
        }
        if self.pending.len() >= self.plan.reorder_window {
            self.flush(sink).await?;
        }
        Ok(())
    }

    async fn eose(&mut self, sink: &mut WsSink, sub_id: SubscriptionId) -> anyhow::Result<()> {
        self.flush(sink).await?;
        if self.plan.eose_delay_ms > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(self.plan.eose_delay_ms)).await;
        }
        let msg = RelayMessage::eose(sub_id);
        sink.send(WsMessage::Text(msg.as_json())).await?;
        self.sent += 1;
        Ok(())
    }
}

/// A mock relay listening on a random loopback port.
pub struct MockRelay {
    state: Arc<Mutex<RelayState>>,
    url: String,
    handle: tokio::task::JoinHandle<()>,
}

impl MockRelay {
    /// Start the relay; returns a handle bound to `127.0.0.1:<random>`.
    pub async fn start() -> Self {
        Self::start_with_fault(FaultPlan::none()).await
    }

    /// Start the relay with a deterministic fault plan applied to its frames.
    pub async fn start_with_fault(plan: FaultPlan) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let url = format!("ws://{addr}");
        let state: Arc<Mutex<RelayState>> = Arc::new(Mutex::new(RelayState::default()));
        let (live_tx, _) = tokio::sync::broadcast::channel(256);

        let handle = tokio::spawn({
            let state = state.clone();
            async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let state = state.clone();
                    let live_tx = live_tx.clone();
                    let plan = plan.clone();
                    tokio::spawn(async move {
                        if let Err(e) = handle_conn(stream, state, live_tx, plan).await {
                            eprintln!("mock relay conn error: {e}");
                        }
                    });
                }
            }
        });

        Self { state, url, handle }
    }

    /// The relay's WS URL.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Number of stored events (diagnostics).
    pub fn stored_count(&self) -> usize {
        self.state.lock().events.len()
    }

    /// Stop the relay task.
    pub fn shutdown(self) {
        self.handle.abort();
    }
}

async fn handle_conn(
    stream: TcpStream,
    state: Arc<Mutex<RelayState>>,
    live_tx: tokio::sync::broadcast::Sender<Event>,
    plan: FaultPlan,
) -> anyhow::Result<()> {
    let ws: WebSocketStream<TcpStream> = tokio_tungstenite::accept_async(stream).await?;
    let (mut sink, mut stream) = ws.split();
    let mut fault = FaultSink::new(plan);
    let mut local_subs: Vec<(SubscriptionId, Filter)> = Vec::new();
    let mut live_rx = live_tx.subscribe();

    'conn: loop {
        tokio::select! {
            msg = stream.next() => {
                let Some(msg) = msg else { break };
                let msg = msg?;
                let WsMessage::Text(text) = msg else { continue };
                let parsed: ClientMessage = match ClientMessage::from_json(&text) {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                match parsed {
                    ClientMessage::Event(event) => {
                        let event: Event = event.into_owned();
                        let accepted = {
                            let mut st = state.lock();
                            if event.verify().is_err() || st.events.iter().any(|e| e.id == event.id) {
                                false
                            } else {
                                st.events.push(event.clone());
                                true
                            }
                        };
                        let ok = RelayMessage::ok(
                            event.id,
                            accepted,
                            if accepted { "stored" } else { "duplicate" },
                        );
                        sink.send(WsMessage::Text(ok.as_json())).await?;
                        if accepted {
                            let _ = live_tx.send(event);
                        }
                    }
                    ClientMessage::Req { subscription_id, filters } => {
                        if fault.plan.close_after.is_some()
                            && !state.lock().close_fired.swap(true, Ordering::SeqCst)
                        {
                            // This subscription owns the one socket close.
                        } else {
                            fault.plan.close_after = None;
                        }
                        let sub_id = subscription_id.into_owned();
                        let filter = filters
                            .into_iter()
                            .next()
                            .map(Cow::into_owned)
                            .unwrap_or_default();
                        let stored: Vec<Event> = state.lock().events.clone();
                        for ev in stored {
                            if filter.match_event(&ev, MatchEventOptions::default()) {
                                let msg = RelayMessage::event(sub_id.clone(), ev);
                                fault.frame(&mut sink, WsMessage::Text(msg.as_json())).await?;
                                if fault.closed() {
                                    break 'conn;
                                }
                            }
                        }
                        if fault.closed() {
                            break 'conn;
                        }
                        fault.eose(&mut sink, sub_id.clone()).await?;
                        if fault.closed() {
                            break 'conn;
                        }
                        local_subs.push((sub_id, filter));
                    }
                    ClientMessage::Close(subscription_id) => {
                        let sub_id = subscription_id.into_owned();
                        local_subs.retain(|(id, _)| id != &sub_id);
                    }
                    _ => {}
                }
            }
            live = live_rx.recv() => {
                match live {
                    Ok(event) => {
                        let subs = local_subs.clone();
                        for (sub_id, filter) in subs {
                            if filter.match_event(&event, MatchEventOptions::default()) {
                                let msg = RelayMessage::event(sub_id.clone(), event.clone());
                                fault.frame(&mut sink, WsMessage::Text(msg.as_json())).await?;
                                fault.flush(&mut sink).await?;
                                if fault.closed() {
                                    let close = RelayMessage::closed(
                                        sub_id.clone(),
                                        "rate-limited: relay close simulation",
                                    );
                                    let _ = sink.send(WsMessage::Text(close.as_json())).await;
                                    break 'conn;
                                }
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
        }
    }
    Ok(())
}
