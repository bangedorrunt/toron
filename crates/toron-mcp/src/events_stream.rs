// governed-by: ADR-0039
#![forbid(unsafe_code)]

//! ADR-0039 D7 (bd-o4bgx): `events/stream` is a SEP-3415 JSON-RPC method. The
//! axum layer in front of rmcp answers the POST with text/event-stream:
//! notifications/events/* routed by `_meta.subscriptionId`, then the JSON-RPC
//! result echoing the request id. Shares the poll cursor and bounded table.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{
    IntoResponse, Response,
    sse::{Event, Sse},
};
use futures_util::stream::Stream;
use serde_json::{Value, json};
use toron_core::events::principal::TokenStore;
use toron_core::events::store::SubscriptionStore;
use toron_core::events::stream::{StreamModel, StreamMsg, StreamState, journal_then_run};

pub const SUBSCRIPTION_META_KEY: &str = "io.modelcontextprotocol/subscriptionId";
/// A blocked writer must fail the subscribe, not hold the stream open.
pub const SUBSCRIBE_UPSERT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq, Eq)]
pub enum SubscribeUpsertError {
    Store(String),
    Timeout,
}

pub async fn upsert_subscription(
    store: &dyn SubscriptionStore,
    spec: &toron_core::events::store::SubscribeSpec,
) -> Result<toron_core::events::store::Subscription, SubscribeUpsertError> {
    match tokio::time::timeout(SUBSCRIBE_UPSERT_TIMEOUT, store.upsert_by_key(spec)).await {
        Ok(Ok(sub)) => Ok(sub),
        Ok(Err(e)) => Err(SubscribeUpsertError::Store(format!("{e}"))),
        Err(_) => Err(SubscribeUpsertError::Timeout),
    }
}
/// Shared with the /mcp router's DefaultBodyLimit: one limit for the layer and
/// for rmcp, so the layer never rejects a request rmcp would have accepted.
pub const MCP_BODY_LIMIT: usize = 2 * 1024 * 1024;

const HEARTBEAT_MS: u64 = 5000;

#[derive(Clone)]
pub struct StreamDeps {
    pub store: Arc<dyn SubscriptionStore>,
    pub tokens: Arc<dyn TokenStore>,
    /// Seat presence for the wake decider (ADR-0049); `None` where no
    /// decider runs (tests of the stream alone).
    pub wake: Option<Arc<crate::wake::Wake>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StreamCorrelation {
    StoreId,
    RequestId,
}

fn jsonrpc_error_response(id: &Value, err: &rmcp::ErrorData) -> Response {
    let mut error = json!({
        "code": err.code.0,
        "message": err.message,
    });
    if let Some(data) = &err.data {
        error["data"] = data.clone();
    }
    (
        StatusCode::OK,
        axum::Json(json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": error,
        })),
    )
        .into_response()
}

struct StreamHost {
    store: Arc<dyn SubscriptionStore>,
    id: String,
    correlation: StreamCorrelation,
    cursor: u64,
    model: StreamModel,
    pending: VecDeque<Event>,
    last_heartbeat_ms: u64,
    active_sent: bool,
    done: bool,
    result_id: Value,
    /// Granted heartbeat interval, suggested by the client in heartbeatMs.
    heartbeat_ms: u64,
    /// Changes whenever any subscription gets a delivery.
    appended: tokio::sync::watch::Receiver<u64>,
    /// The seat's presence, held while this stream is open.
    _seat: Option<crate::wake::SeatGuard>,
    /// Cursors queued for the client, each with the flush count when queued.
    unacked: VecDeque<(u64, u64)>,
    /// Flushes this stream outlived: hyper flushes what it took while the
    /// stream waits, and drops the stream when a write fails.
    flushes: u64,
    /// Something was handed to hyper since the last wait.
    yielded: bool,
    /// When the last counted flush happened. Flushes count at most once a
    /// second, so a peer's reset (one round trip) lands between two of them.
    flushed_ms: u64,
}

impl StreamHost {
    fn now_ms() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }

    fn notification(&self, method: &str, params: Value) -> Event {
        let body = json!({
            "jsonrpc": "2.0",
            "method": method,
            "params": params,
        });
        Event::default().event("message").data(body.to_string())
    }

    fn meta(&self) -> Value {
        let key = match self.correlation {
            StreamCorrelation::StoreId => json!(self.id),
            StreamCorrelation::RequestId => self.result_id.clone(),
        };
        json!({"_meta": {SUBSCRIPTION_META_KEY: key}})
    }

    async fn step(&mut self) {
        let now_ms = Self::now_ms();
        let now_us = now_ms as i64 * 1000;
        let next = journal_then_run(
            &self.model.clone(),
            &StreamMsg::Clock { now_us },
            |effect| {
                tracing::info!("events stream effect journal sub={} {effect:?}", self.id);
            },
        );
        self.model = next;
        if self.model.state == StreamState::Terminated {
            self.terminate();
            return;
        }
        let sub = match self.store.get(&self.id).await {
            Ok(Some(sub)) => sub,
            Ok(None) => {
                self.terminate();
                return;
            }
            Err(e) => {
                self.gap(e);
                return;
            }
        };
        self.model.expires_us = sub.expires_us;
        if sub.state == "terminated" {
            self.terminate();
            return;
        }
        if now_ms >= self.last_heartbeat_ms + self.heartbeat_ms {
            let next = journal_then_run(
                &self.model.clone(),
                &StreamMsg::Heartbeat { now_us },
                |_| {},
            );
            self.model = next;
            self.last_heartbeat_ms = now_ms;
            let mut params = self.meta();
            params["cursor"] = json!(self.cursor.to_string());
            self.pending
                .push_back(self.notification("notifications/events/heartbeat", params));
        }
        let from = self.cursor;
        match self.store.poll(&self.id, self.cursor, 32).await {
            Err(e) => self.gap(e),
            Ok(page) => {
                let mut truncated = page.truncated;
                for delivery in page.events {
                    if toron_core::events::occurrence::is_gap_hint(&delivery.payload) {
                        self.cursor = delivery.seq;
                        truncated = true;
                        continue;
                    }
                    let event_id = delivery.seq.to_string();
                    let next = journal_then_run(
                        &self.model.clone(),
                        &StreamMsg::Fact {
                            event_id: event_id.clone(),
                            payload: delivery.payload.clone(),
                        },
                        |_| {},
                    );
                    self.model = next;
                    self.cursor = delivery.seq;
                    // bd-6zo01 G1: the occurrence's fields are the params
                    // themselves, not nested under "event" (SEP-3415 Final).
                    let occ = toron_core::events::occurrence::occurrence(
                        &delivery.payload,
                        delivery.seq,
                        now_us,
                    );
                    let mut params = self.meta();
                    if let Some(obj) = occ.as_object() {
                        for (k, v) in obj {
                            params[k.clone()] = v.clone();
                        }
                    }
                    self.pending
                        .push_back(self.notification("notifications/events/event", params));
                    measure_delivery(
                        toron_core::wake_measure::EVENTS_STREAM,
                        &sub.principal,
                        &delivery.payload,
                        &event_id,
                    );
                }
                if truncated {
                    // G4: a gap is a fresh active with truncated:true, never a
                    // spec-compliant active notification.
                    let mut params = self.meta();
                    params["cursor"] = json!(page.cursor.to_string());
                    params["truncated"] = json!(true);
                    params["heartbeatMs"] = json!(self.heartbeat_ms);
                    self.pending
                        .push_back(self.notification("notifications/events/active", params));
                    self.cursor = page.cursor;
                }
                if self.cursor > from {
                    self.unacked.push_back((self.cursor, self.flushes));
                }
            }
        }
    }

    /// Record how far the client got, for a reconnect that carries no
    /// cursor. A write to a peer that already hung up still lands in the
    /// kernel; only the write after it fails. So a cursor counts as delivered
    /// once the stream has outlived two counted flushes after its events, a
    /// second or more apart: the first carried them, the second proves the
    /// peer was still there. Anything
    /// later comes again on reconnect, and the adapter drops what it has seen.
    async fn commit(&mut self) {
        let mut upto = None;
        while let Some(&(cursor, at)) = self.unacked.front() {
            if self.flushes < at + 2 {
                break;
            }
            upto = Some(cursor);
            self.unacked.pop_front();
        }
        if let Some(cursor) = upto
            && let Err(e) = self.store.mark_delivered(&self.id, cursor).await
        {
            tracing::warn!("events stream could not record its cursor: {e}");
        }
    }

    fn gap(&mut self, error: anyhow::Error) {
        // G4: transient per-occurrence failures are a spec
        // notifications/events/error; the stream stays open.
        tracing::warn!("events stream store error: {error}");
        let mut params = self.meta();
        params["error"] = json!({
            "code": -32603,
            "message": "UpstreamError",
            "data": {"reason": "store_unavailable"},
        });
        self.pending
            .push_back(self.notification("notifications/events/error", params));
    }

    fn terminate(&mut self) {
        let mut params = self.meta();
        params["error"] = json!({
            "code": crate::events::NOT_FOUND.0,
            "message": "subscription terminated",
        });
        self.pending
            .push_back(self.notification("notifications/events/terminated", params));
        let result = json!({
            "jsonrpc": "2.0",
            "id": self.result_id,
            "result": {"resultType": "complete", "_meta": {
                SUBSCRIPTION_META_KEY: self.result_id,
            }},
        });
        self.pending
            .push_back(Event::default().event("message").data(result.to_string()));
        self.done = true;
    }
}

/// Front-door layer on `/mcp`: a POST whose JSON-RPC method is `events/stream`
/// is answered with SSE; every other request passes through to rmcp unchanged.
/// Step 4a: count an occurrence sent to a subscribed seat as the adapters'
/// delivery path. The seat is the mail's recipient pin when the occurrence
/// names one, else the subscription's principal.
pub(crate) fn measure_delivery(path: &str, principal: &str, payload: &str, seq: &str) {
    let (seat, corr, project, event_at_ms) = delivery_fields(principal, payload, seq);
    toron_core::wake_measure::record(&toron_core::wake_measure::Ring {
        path,
        seat: &seat,
        corr: &corr,
        project: project.as_deref(),
        route: None,
        event_at_ms,
    });
}

/// Pure: (seat, corr, project, event time in ms) of one occurrence.
fn delivery_fields(
    principal: &str,
    payload: &str,
    seq: &str,
) -> (String, String, Option<String>, Option<u64>) {
    let hint: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
    let text = |k: &str| {
        hint.get(k)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
    };
    let seat = text("recipient_pin").unwrap_or_else(|| principal.to_string());
    let corr = text("mail_id")
        .or_else(|| text("event_id"))
        .unwrap_or_else(|| seq.to_string());
    let event_at_ms = hint
        .get("timestamp")
        .and_then(Value::as_i64)
        .and_then(|us| u64::try_from(us / 1000).ok());
    (seat, corr, text("project"), event_at_ms)
}

pub async fn stream_intercept(
    State(state): State<StreamDeps>,
    request: Request,
    next: Next,
) -> Response {
    if request.method() != Method::POST {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let bytes = match to_bytes(body, MCP_BODY_LIMIT).await {
        Ok(bytes) => bytes,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };
    let request_value: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => {
            return next
                .run(Request::from_parts(parts, axum::body::Body::from(bytes)))
                .await;
        }
    };
    if request_value["method"].as_str() == Some("server/discover") {
        // bd-958by: pi's auto probe sends server/discover with no _meta. rmcp
        // requires metadata on every discover request, so answer it here with
        // the same version list the server advertises.
        let server = crate::server::ToronServer::new();
        let config = <crate::server::ToronServer as rmcp::ServerHandler>::get_info(&server);
        let result = rmcp::model::DiscoverResult::from_server_info(
            crate::server::SUPPORTED_PROTOCOL_VERSIONS.to_vec(),
            config,
        );
        let result = serde_json::to_value(result).unwrap_or_default();
        return (
            StatusCode::OK,
            axum::Json(json!({
                "jsonrpc": "2.0",
                "id": request_value["id"].clone(),
                "result": result,
            })),
        )
            .into_response();
    }
    if request_value["method"].as_str() == Some("subscriptions/listen") {
        return listen_response(&request_value).await;
    }
    if request_value["method"].as_str() != Some("events/stream") {
        return next
            .run(Request::from_parts(parts, axum::body::Body::from(bytes)))
            .await;
    }
    let result_id = request_value["id"].clone();
    let now_us = StreamHost::now_ms() as i64 * 1000;
    let authorization = parts
        .headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());
    let principal =
        match crate::events::authorize_with_store(authorization, now_us, state.tokens.as_ref()) {
            Ok(p) => p,
            Err(err) => return jsonrpc_error_response(&result_id, &err),
        };
    let params = &request_value["params"];
    let params_opt = (!params.is_null()).then_some(params);
    if !crate::events::client_declares(params_opt, crate::events::EVENTS_EXTENSION) {
        let err = rmcp::ErrorData::new(
            rmcp::model::ErrorCode::METHOD_NOT_FOUND,
            "events/stream",
            None,
        );
        return jsonrpc_error_response(&result_id, &err);
    }
    if let Err(err) = crate::events::authorize_verb("events/stream", params_opt, &principal) {
        return jsonrpc_error_response(&result_id, &err);
    }
    let subscription_id = params["subscriptionId"].as_str().unwrap_or("");
    let (sub, correlation) = if !subscription_id.is_empty() {
        match state.store.get(subscription_id).await {
            Ok(Some(sub)) if crate::events::principal_owns(&principal, &sub.principal) => {
                (sub, StreamCorrelation::StoreId)
            }
            Ok(Some(_)) | Ok(None) => return StatusCode::NOT_FOUND.into_response(),
            Err(e) => {
                tracing::warn!("events/stream store lookup failed: {e}");
                let err = rmcp::ErrorData::new(
                    rmcp::model::ErrorCode::INTERNAL_ERROR,
                    "subscription store unavailable",
                    None,
                );
                return jsonrpc_error_response(&result_id, &err);
            }
        }
    } else {
        let name = match crate::events::valid_name(params_opt) {
            Ok(n) => n,
            Err(err) => return jsonrpc_error_response(&result_id, &err),
        };
        let spec =
            crate::events::build_subscribe_spec(&principal, "push", name, params_opt, now_us);
        if let Err(err) = crate::events::valid_arguments(name, &spec.args) {
            return jsonrpc_error_response(&result_id, &err);
        }
        match upsert_subscription(state.store.as_ref(), &spec).await {
            Ok(sub) => (sub, StreamCorrelation::RequestId),
            Err(SubscribeUpsertError::Timeout) => {
                let err = rmcp::ErrorData::new(
                    crate::events::RESOURCE_EXHAUSTED,
                    "subscription upsert timed out",
                    Some(
                        json!({"reason": "writer_busy", "timeoutMs": SUBSCRIBE_UPSERT_TIMEOUT.as_millis()}),
                    ),
                );
                return jsonrpc_error_response(&result_id, &err);
            }
            Err(SubscribeUpsertError::Store(e)) => {
                tracing::warn!("events/stream upsert failed: {e}");
                let err = rmcp::ErrorData::new(
                    rmcp::model::ErrorCode::INTERNAL_ERROR,
                    format!("subscription upsert failed: {e}"),
                    None,
                );
                return jsonrpc_error_response(&result_id, &err);
            }
        }
    };
    let last_event_id = parts
        .headers
        .get("last-event-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    let cursor = last_event_id
        .or_else(|| {
            params["cursor"]
                .as_str()
                .and_then(|v| v.parse::<u64>().ok())
        })
        .or_else(|| params["cursor"].as_u64())
        .unwrap_or(sub.cursor);
    let heartbeat_ms = params["heartbeatMs"]
        .as_u64()
        .map(|v| v.clamp(1000, 60_000))
        .unwrap_or(HEARTBEAT_MS);
    // ADR-0049: a seat's adapter that can push counts as present; one that
    // says it cannot (`"push": false`) leaves the seat to the typed note.
    let seat = match (&principal, &state.wake) {
        (toron_core::events::principal::Principal::Pin { pin, project }, Some(wake))
            if params["push"].as_bool() != Some(false) =>
        {
            Some(wake.connect(project, pin).await)
        }
        _ => None,
    };
    stream_sse_with_correlation(
        state,
        sub.id,
        correlation,
        cursor,
        result_id,
        heartbeat_ms,
        seat,
    )
    .into_response()
}

/// Build the SSE response for an authorized `events/stream` JSON-RPC request.
pub fn stream_sse(
    state: StreamDeps,
    subscription_id: String,
    cursor: u64,
    result_id: Value,
    heartbeat_ms: u64,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    stream_sse_with_correlation(
        state,
        subscription_id,
        StreamCorrelation::StoreId,
        cursor,
        result_id,
        heartbeat_ms,
        None,
    )
}

fn stream_sse_with_correlation(
    state: StreamDeps,
    subscription_id: String,
    correlation: StreamCorrelation,
    cursor: u64,
    result_id: Value,
    heartbeat_ms: u64,
    seat: Option<crate::wake::SeatGuard>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let mut appended = toron_core::events::store::appended();
    // Read the backlog at once: deliveries stored before this stream opened.
    appended.mark_changed();
    let host = StreamHost {
        store: state.store,
        id: subscription_id,
        correlation,
        cursor,
        model: StreamModel::new(None),
        pending: VecDeque::new(),
        last_heartbeat_ms: StreamHost::now_ms(),
        active_sent: false,
        done: false,
        result_id,
        heartbeat_ms,
        appended,
        _seat: seat,
        unacked: VecDeque::new(),
        flushes: 0,
        yielded: false,
        flushed_ms: 0,
    };
    let stream = futures_util::stream::unfold(host, |mut host| async move {
        loop {
            if let Some(event) = host.pending.pop_front() {
                host.yielded = true;
                return Some((Ok(event), host));
            }
            if host.done {
                return None;
            }
            if !host.active_sent {
                host.active_sent = true;
                let mut params = host.meta();
                params["cursor"] = json!(host.cursor.to_string());
                params["truncated"] = json!(false);
                params["heartbeatMs"] = json!(host.heartbeat_ms);
                host.pending
                    .push_back(host.notification("notifications/events/active", params));
                continue;
            }
            // Push, not poll (ADR-0049): wake on a stored delivery, or when
            // the next heartbeat is due.
            let due = (host.last_heartbeat_ms + host.heartbeat_ms)
                .saturating_sub(StreamHost::now_ms())
                .max(1);
            let flushing = std::mem::take(&mut host.yielded);
            let _ = tokio::time::timeout(Duration::from_millis(due), host.appended.changed()).await;
            let now_ms = StreamHost::now_ms();
            if flushing && now_ms >= host.flushed_ms + 1000 {
                host.flushes += 1;
                host.flushed_ms = now_ms;
                host.commit().await;
            }
            host.step().await;
        }
    });
    Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keepalive"),
    )
}

/// 2026-07-28 `subscriptions/listen` (bd-owaw5). pi opens this after
/// `server/discover` and follows tool list changes on it, reopening when
/// the stream ends — so the ack must be immediate and the stream
/// long-lived. An ack without the requested flag makes pi close and go
/// deaf; a fast-ending stream makes pi reopen in a loop.
///
/// The ack echoes the filter the way pi's own reader does (the three
/// boolean flags plus string-only `resourceSubscriptions`; unknown keys
/// are dropped) with the request id as the subscription id. Heartbeats
/// ride `notifications/subscriptions/heartbeat`; a real tool-catalog
/// digest check on every heartbeat emits `notifications/tools/list_changed`
/// when the frozen catalog changes. No bearer gate: it exposes nothing
/// beyond `tools/list`, which pi calls unauthenticated.
async fn listen_response(request: &Value) -> Response {
    let id = request["id"].clone();
    let filter = listen_filter(request.get("params"));
    let ack = json!({
        "jsonrpc": "2.0",
        "method": "notifications/subscriptions/acknowledged",
        "params": {
            "notifications": filter,
            "_meta": { SUBSCRIPTION_META_KEY: id },
        },
    });
    Sse::new(listen_stream(ack))
        .keep_alive(
            axum::response::sse::KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("keepalive"),
        )
        .into_response()
}

/// Echo pi's subscription filter the way pi's own reader does.
fn listen_filter(params: Option<&Value>) -> Value {
    let mut out = serde_json::Map::new();
    for key in [
        "toolsListChanged",
        "promptsListChanged",
        "resourcesListChanged",
    ] {
        if let Some(b @ Value::Bool(_)) = params
            .and_then(|p| p.get("notifications"))
            .and_then(|n| n.get(key))
        {
            out.insert(key.to_string(), b.clone());
        }
    }
    if let Some(uris) = params
        .and_then(|p| p.get("notifications"))
        .and_then(|n| n.get("resourceSubscriptions"))
        .and_then(Value::as_array)
        && uris.iter().all(|u| u.is_string())
    {
        out.insert(
            "resourceSubscriptions".to_string(),
            Value::Array(uris.clone()),
        );
    }
    Value::Object(out)
}

/// Digest of the advertised tool list: names only, so a description edit
/// that changes no list entry does not ring subscribers.
fn tool_list_digest() -> Option<String> {
    let catalog = crate::catalog::tool_catalog().ok()?;
    let mut names: Vec<&str> = catalog
        .iter()
        .filter_map(|t| t.get("name")?.as_str())
        .collect();
    names.sort_unstable();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    names.hash(&mut h);
    Some(format!("{:016x}", h.finish()))
}

struct ListenHost {
    ack: Option<Event>,
    baseline: Option<String>,
    last_beat_ms: u64,
    subscription_id: Value,
}

fn listen_stream(ack: Value) -> impl Stream<Item = Result<Event, Infallible>> {
    let host = ListenHost {
        ack: Some(Event::default().event("message").data(ack.to_string())),
        baseline: tool_list_digest(),
        last_beat_ms: StreamHost::now_ms(),
        subscription_id: ack
            .get("params")
            .and_then(|p| p.get("_meta"))
            .and_then(|m| m.get(SUBSCRIPTION_META_KEY))
            .cloned()
            .unwrap_or(Value::Null),
    };
    futures_util::stream::unfold(host, |mut host| async move {
        loop {
            if let Some(ack) = host.ack.take() {
                return Some((Ok(ack), host));
            }
            let due = (host.last_beat_ms + HEARTBEAT_MS).saturating_sub(StreamHost::now_ms());
            tokio::time::sleep(Duration::from_millis(due.max(1))).await;
            if StreamHost::now_ms() < host.last_beat_ms + HEARTBEAT_MS {
                continue;
            }
            host.last_beat_ms = StreamHost::now_ms();
            let mut params = json!({
                "_meta": { SUBSCRIPTION_META_KEY: host.subscription_id.clone() },
            });
            let changed = match (tool_list_digest(), &host.baseline) {
                (Some(now), Some(before)) if now != *before => {
                    host.baseline = Some(now);
                    true
                }
                _ => false,
            };
            if changed {
                return Some((
                    Ok(Event::default().event("message").data(
                        json!({
                            "jsonrpc": "2.0",
                            "method": "notifications/tools/list_changed",
                            "params": params,
                        })
                        .to_string(),
                    )),
                    host,
                ));
            }
            params["heartbeatMs"] = json!(HEARTBEAT_MS);
            return Some((
                Ok(Event::default().event("message").data(
                    json!({
                        "jsonrpc": "2.0",
                        "method": "notifications/subscriptions/heartbeat",
                        "params": params,
                    })
                    .to_string(),
                )),
                host,
            ));
        }
    })
}

#[cfg(test)]
mod measure_tests {
    #[test]
    fn a_mail_occurrence_names_its_recipient_and_mail() {
        let payload = r#"{"name":"mail.addressed","recipient_pin":"BoldCliff","mail_id":"m-9","project":"p","timestamp":1765000000123456}"#;
        let (seat, corr, project, at) = super::delivery_fields("principal-x", payload, "7");
        assert_eq!(seat, "BoldCliff");
        assert_eq!(corr, "m-9");
        assert_eq!(project.as_deref(), Some("p"));
        assert_eq!(at, Some(1_765_000_000_123));
        let (seat, corr, _, at) = super::delivery_fields("principal-x", "{}", "7");
        assert_eq!(
            (seat.as_str(), corr.as_str(), at),
            ("principal-x", "7", None)
        );
    }
}
