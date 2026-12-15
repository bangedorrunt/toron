// governed-by: ADR-0039
#![forbid(unsafe_code)]

//! MCP Events U1 protocol surface (ADR-0039 D1/D2).
//!
//! These are JSON-RPC methods, NOT tools: the 41-tool surface stays frozen.
//! A handler error is an in-band JSON-RPC error, never an HTTP 401.

use rmcp::ErrorData;
use rmcp::model::{CustomResult, ErrorCode};
use serde_json::{Value, json};
use toron_core::events::catalogue;
use toron_core::events::principal::{EventsVerb, Principal, authorize as d6_authorize};

/// The capability key advertised under `capabilities.extensions`.
pub const EVENTS_EXTENSION: &str = "io.modelcontextprotocol/events";

/// SEP-3415 Final named error codes (bd-6zo01 G9). General-purpose codes with
/// typed `data`, not per-condition numbers.
pub const NOT_FOUND: ErrorCode = ErrorCode(-32023);
pub const FORBIDDEN: ErrorCode = ErrorCode(-32024);
pub const RESOURCE_EXHAUSTED: ErrorCode = ErrorCode(-32025);
pub const UNSUPPORTED: ErrorCode = ErrorCode(-32026);
pub const CALLBACK_ENDPOINT_ERROR: ErrorCode = ErrorCode(-32027);

pub mod routing;
pub mod signal_http;

/// SEP-3415 Final G10: a client that declares extensions must include ours.
/// Absent `_meta` is tolerated (older/our direct clients); a present but empty
/// or wrong extension set is refused with -32601.
pub fn client_declares(params: Option<&Value>, extension: &str) -> bool {
    let Some(p) = params else { return true };
    let Some(meta) = p.get("_meta") else {
        return true;
    };
    let Some(caps) = meta.get("io.modelcontextprotocol/clientCapabilities") else {
        return true;
    };
    let Some(ext) = caps.get("extensions") else {
        return true;
    };
    ext.get(extension).is_some()
}

pub mod webhook_delivery;

/// Ownership check for subscription reads (ADR-0039 D6): Operator may inspect
/// any subscription; a Pin principal may read only its own subscriptions.
pub fn principal_owns(principal: &Principal, owner: &str) -> bool {
    matches!(principal, Principal::Operator) || principal.name() == owner
}

/// Map a request to the D6 verb it asks for. Scope comes from the SEP-3415
/// `arguments` object, not ad-hoc flags: a pin naming another pin or project
/// in its arguments asks for cross-scope, which is operator-only.
fn request_verb(method: &str, params: Option<&Value>, principal: &Principal) -> EventsVerb {
    let args = params.and_then(|p| p.get("arguments"));
    if let Principal::Pin { pin, project } = principal {
        let other_pin = args
            .and_then(|a| a.get("pin"))
            .and_then(Value::as_str)
            .is_some_and(|p| p != pin);
        let other_project = args
            .and_then(|a| a.get("project"))
            .and_then(Value::as_str)
            .is_some_and(|p| p != project);
        if other_pin || other_project {
            return EventsVerb::CrossScope;
        }
    }
    if args
        .and_then(|a| a.get("full_payload"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return EventsVerb::FullPayload;
    }
    match method {
        "events/list" => EventsVerb::List,
        "events/subscribe"
            if args
                .and_then(|a| a.get("webhook"))
                .and_then(Value::as_bool)
                .unwrap_or(false) =>
        {
            EventsVerb::SubscribeWebhook
        }
        "events/subscribe" | "events/poll" | "events/stream" | "events/unsubscribe" => {
            EventsVerb::SubscribePoll
        }
        _ => EventsVerb::List,
    }
}

pub(crate) fn authorize_verb(
    method: &str,
    params: Option<&Value>,
    principal: &Principal,
) -> Result<(), ErrorData> {
    if !d6_authorize(principal, request_verb(method, params, principal)) {
        return Err(ErrorData::new(
            FORBIDDEN,
            "operator principal required by the D6 matrix",
            Some(json!({"reason": "access_denied"})),
        ));
    }
    Ok(())
}

pub(crate) fn build_subscribe_spec(
    principal: &Principal,
    delivery: &str,
    name: &str,
    params: Option<&Value>,
    now_us: i64,
) -> toron_core::events::store::SubscribeSpec {
    let mut args = params
        .and_then(|p| p.get("arguments"))
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    if let Principal::Pin { project, .. } = principal
        && args
            .get("project")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
        && let Some(obj) = args.as_object_mut()
    {
        obj.insert("project".to_string(), json!(project));
    }
    let ttl_us = params
        .and_then(|p| p.get("ttlMs"))
        .and_then(Value::as_i64)
        .map(|ms| ms.saturating_mul(1000))
        .or_else(|| args.get("ttl_us").and_then(Value::as_i64))
        .or_else(|| {
            args.get("ttlMs")
                .and_then(Value::as_i64)
                .map(|ms| ms.saturating_mul(1000))
        });
    toron_core::events::store::SubscribeSpec {
        principal: principal.name().to_string(),
        is_pin: matches!(principal, Principal::Pin { .. }),
        delivery: delivery.to_string(),
        name: name.to_string(),
        args,
        ttl_us,
        now_us,
    }
}

/// U3 durable path. The U1 router above stays pure; subscription methods get
/// an injected store and clock so their decisions are testable without a
/// daemon. A missing store means the method is unavailable in this host.
pub async fn route_events(
    method: &str,
    params: Option<&Value>,
    principal: &Principal,
    store: Option<&dyn toron_core::events::store::SubscriptionStore>,
    now_us: i64,
) -> Option<Result<CustomResult, ErrorData>> {
    if !method.starts_with("events/") {
        return None;
    }
    if let Err(err) = authorize_verb(method, params, principal) {
        return Some(Err(err));
    }
    match method {
        "events/list" => {
            return Some(Ok(CustomResult(json!({
                "resultType": "complete",
                "events": catalogue::catalogue(),
            }))));
        }
        "events/stream" => {
            return Some(Err(ErrorData::new(
                ErrorCode::METHOD_NOT_FOUND,
                "events/stream is not available in this host",
                None,
            )));
        }
        "events/subscribe" | "events/poll" | "events/unsubscribe" => {}
        other => {
            return Some(Err(ErrorData::new(
                ErrorCode::METHOD_NOT_FOUND,
                format!("unknown method {other}"),
                None,
            )));
        }
    }
    // A known verb with an unknown event name is an in-band error, before any
    // store is consulted (bd-w32ho). Arguments are validated here too, so a
    // schema mismatch never touches the store.
    if method == "events/subscribe"
        && let Err(err) = valid_name(params)
    {
        return Some(Err(err));
    }
    let Some(store) = store else {
        return Some(Err(ErrorData::new(
            ErrorCode::INTERNAL_ERROR,
            "events: no subscription store in this host",
            None,
        )));
    };
    let id_param = |key: &str| {
        params
            .and_then(|p| p.get(key))
            .and_then(Value::as_str)
            .unwrap_or("")
    };
    let result = match method {
        "events/subscribe" => {
            let name = match valid_name(params) {
                Ok(n) => n,
                Err(e) => return Some(Err(e)),
            };
            let delivery_obj = params.and_then(|p| p.get("delivery"));
            let mode = delivery_obj
                .and_then(|d| d.get("mode"))
                .and_then(Value::as_str)
                .unwrap_or("poll");
            let spec = build_subscribe_spec(principal, mode, name, params, now_us);
            if let Err(e) = valid_arguments(name, &spec.args) {
                return Some(Err(e));
            }
            let args = &spec.args;
            // SEP-3415 Final G5: webhook secret is CLIENT-supplied and never
            // minted here; validate whsec_ + 24-64 decoded bytes, then verify
            // the endpoint before the subscription activates.
            let mut webhook: Option<(String, String)> = None;
            if mode == "webhook" {
                let d = match delivery_obj {
                    Some(d) => d,
                    None => {
                        return Some(Err(ErrorData::new(
                            ErrorCode::INVALID_PARAMS,
                            "webhook delivery requires params.delivery",
                            None,
                        )));
                    }
                };
                let url = match d.get("url").and_then(Value::as_str) {
                    Some(u) => u,
                    None => {
                        return Some(Err(ErrorData::new(
                            ErrorCode::INVALID_PARAMS,
                            "delivery.url is required",
                            None,
                        )));
                    }
                };
                let policy = toron_core::bus::egress::EgressPolicy::default();
                if let Err(e) = toron_core::bus::egress::validate_target(url, &policy) {
                    return Some(Err(ErrorData::new(
                        ErrorCode::INVALID_PARAMS,
                        format!("webhook URL refused: {e}"),
                        None,
                    )));
                }
                let secret_str = match d.get("secret").and_then(Value::as_str) {
                    Some(s) => s,
                    None => {
                        return Some(Err(ErrorData::new(
                            ErrorCode::INVALID_PARAMS,
                            "delivery.secret is required",
                            None,
                        )));
                    }
                };
                let secret =
                    match toron_core::events::webhook::Secret::from_client_whsec(secret_str) {
                        Ok(s) => s,
                        Err(e) => {
                            return Some(Err(ErrorData::new(
                                ErrorCode::INVALID_PARAMS,
                                format!("invalid delivery.secret: {e}"),
                                None,
                            )));
                        }
                    };
                let egress = match webhook_delivery::UreqEgress::new(policy.clone()) {
                    Ok(e) => e,
                    Err(e) => return Some(Err(ErrorData::new(ErrorCode::INTERNAL_ERROR, e, None))),
                };
                let challenge = format!("challenge_{}", now_us);
                // Deterministic sub id: stable across restarts and refreshes,
                // and the X-MCP-Subscription-Id on the verification POST.
                let sub_id = {
                    let canonical = toron_core::events::store::canonical_json(args);
                    let digest = <sha2::Sha256 as sha2::Digest>::digest(
                        format!("{}:{}:{}:{}", principal.name(), url, name, canonical).as_bytes(),
                    );
                    hex::encode(digest)[..16].to_string()
                };
                match webhook_delivery::verify_endpoint_cached(
                    &egress,
                    &policy,
                    url,
                    &secret,
                    &challenge,
                    &sub_id,
                    principal.name(),
                    now_us,
                )
                .await
                {
                    Ok(true) => {}
                    Ok(false) => {
                        return Some(Err(ErrorData::new(
                            CALLBACK_ENDPOINT_ERROR,
                            "callback endpoint verification failed",
                            Some(json!({"reason": "challenge_failed"})),
                        )));
                    }
                    Err(e) => {
                        return Some(Err(ErrorData::new(
                            CALLBACK_ENDPOINT_ERROR,
                            "callback endpoint unreachable",
                            Some(json!({"reason": "connection_refused", "detail": e})),
                        )));
                    }
                }
                webhook = Some((url.to_string(), secret_str.to_string()));
            }
            match store.subscribe(&spec).await {
                Ok(sub) => {
                    if let Some((url, secret)) = webhook {
                        // Persist the spec for the daemon's delivery half; the
                        // secret is client-supplied and never echoed back.
                        let spec_path = toron_core::config::state_dir().join("webhook-specs.jsonl");
                        use std::io::Write as _;
                        #[cfg(unix)]
                        use std::os::unix::fs::OpenOptionsExt as _;
                        let mut opts = std::fs::OpenOptions::new();
                        opts.create(true).append(true);
                        #[cfg(unix)]
                        opts.mode(0o600);
                        if let Ok(mut f) = opts.open(spec_path) {
                            let _ = writeln!(
                                f,
                                "{}",
                                json!({
                                    "id": sub.id, "url": url, "secret": secret,
                                })
                            );
                        }
                    }
                    let mut out = json!({
                        "resultType": "complete",
                        "id": sub.id,
                        "refreshBefore": sub.expires_us.map(|us|
                            json!(toron_core::events::occurrence::iso8601(us))
                        ).unwrap_or(Value::Null),
                        "cursor": sub.cursor.to_string(),
                        "truncated": false,
                    });
                    if mode == "webhook" {
                        out["deliveryStatus"] = json!({
                            "active": true, "lastError": Value::Null,
                        });
                    }
                    Ok(CustomResult(out))
                }
                Err(e) => Err(ErrorData::new(
                    ErrorCode::INVALID_PARAMS,
                    e.to_string(),
                    None,
                )),
            }
        }
        "events/poll" => {
            let id = id_param("subscriptionId");
            let gap_response = |cursor: &str| {
                CustomResult(json!({
                    "resultType": "complete",
                    "events": [], "cursor": cursor,
                    "nextPollMs": 5000, "hasMore": false, "truncated": true,
                }))
            };
            let sub = if !id.is_empty() {
                match store.get(id).await {
                    Ok(Some(sub)) if !principal_owns(principal, &sub.principal) => {
                        return Some(Err(ErrorData::new(
                            NOT_FOUND,
                            "unknown subscription",
                            Some(json!({"kind": "subscription"})),
                        )));
                    }
                    Ok(Some(sub)) => sub,
                    Ok(None) => {
                        return Some(Err(ErrorData::new(
                            NOT_FOUND,
                            "unknown subscription",
                            Some(json!({"kind": "subscription"})),
                        )));
                    }
                    Err(e) => {
                        tracing::warn!("events poll store error (gap): {e}");
                        return Some(Ok(gap_response("0")));
                    }
                }
            } else {
                let name = match valid_name(params) {
                    Ok(n) => n,
                    Err(e) => return Some(Err(e)),
                };
                let spec = build_subscribe_spec(principal, "poll", name, params, now_us);
                if let Err(e) = valid_arguments(name, &spec.args) {
                    return Some(Err(e));
                }
                match store.upsert_by_key(&spec).await {
                    Ok(sub) => sub,
                    Err(e) => {
                        tracing::warn!("events poll upsert error (gap): {e}");
                        return Some(Ok(gap_response("0")));
                    }
                }
            };
            if sub.state == "terminated" {
                Ok(CustomResult(json!({
                    "resultType": "complete",
                    "events": [], "cursor": sub.cursor.to_string(), "nextPollMs": 0,
                    "hasMore": false, "truncated": false, "terminated": true,
                })))
            } else {
                let cursor_param = params.as_ref().and_then(|p| p.get("cursor"));
                // bd-wr4iu: an explicit null cursor means "start from now"
                // (SEP-3415): poll from the current head so no historical
                // events replay. A fresh cursor rides the result below.
                // Absent or unparseable cursors keep the legacy fallback.
                let after = match cursor_param {
                    Some(Value::Null) => store.head(&sub.id).await.unwrap_or(sub.cursor),
                    Some(v) => v
                        .as_str()
                        .and_then(|c| c.parse::<u64>().ok())
                        .unwrap_or(sub.cursor),
                    None => sub.cursor,
                };
                // G3: maxAgeMs is a replay floor; ignored on a null cursor.
                let max_age_us = if cursor_param.is_some_and(|v| !v.is_null()) {
                    params
                        .as_ref()
                        .and_then(|p| p.get("maxAgeMs"))
                        .and_then(Value::as_u64)
                        .map(|ms| now_us.saturating_sub((ms as i64).saturating_mul(1000)))
                } else {
                    None
                };
                let limit = params
                    .as_ref()
                    .and_then(|p| p.get("maxEvents"))
                    .and_then(Value::as_u64)
                    .map(|n| n.clamp(1, 1000) as u32)
                    .unwrap_or(32);
                match store.poll(&sub.id, after, limit).await {
                    Ok(page) => {
                        for d in page.events.iter().filter(|d| {
                            !toron_core::events::occurrence::is_gap_hint(&d.payload)
                                && max_age_us.is_none_or(|floor| d.created_us >= floor)
                        }) {
                            crate::events_stream::measure_delivery(
                                toron_core::wake_measure::EVENTS_POLL,
                                &sub.principal,
                                &d.payload,
                                &d.seq.to_string(),
                            );
                        }
                        let has_gap = page
                            .events
                            .iter()
                            .any(|d| toron_core::events::occurrence::is_gap_hint(&d.payload));
                        Ok(CustomResult(json!({
                            "resultType": "complete",
                            "events": page.events.iter()
                                .filter(|d| !toron_core::events::occurrence::is_gap_hint(&d.payload))
                                .filter(|d| max_age_us.is_none_or(|floor| d.created_us >= floor))
                                .map(|d| {
                                    toron_core::events::occurrence::occurrence(
                                        &d.payload, d.seq, now_us,
                                    )
                                }).collect::<Vec<_>>(),
                            "cursor": page.cursor.to_string(),
                            "nextPollMs": 5000,
                            "hasMore": page.has_more,
                            "truncated": page.truncated || has_gap,
                        })))
                    }
                    // Same gap contract as the stream: a store failure is a
                    // gap with a fresh servable cursor, never a silent loss.
                    Err(e) => {
                        tracing::warn!("events poll store error (gap): {e}");
                        Ok(gap_response(&after.to_string()))
                    }
                }
            }
        }
        "events/unsubscribe" => {
            let id = id_param("subscriptionId");
            match store.unsubscribe(id, principal.name()).await {
                Ok(true) => Ok(CustomResult(json!({
                    "resultType": "complete", "id": id, "terminated": true,
                }))),
                Ok(false) => Err(ErrorData::new(
                    FORBIDDEN,
                    "not your subscription",
                    Some(json!({"reason": "access_denied"})),
                )),
                Err(e) => Err(ErrorData::new(
                    ErrorCode::INTERNAL_ERROR,
                    e.to_string(),
                    None,
                )),
            }
        }
        _ => unreachable!(),
    };
    Some(result)
}

/// SEP-3415 uses `name` (plus `arguments`), not `event`. An unknown or removed
/// event name is `-32023 NotFound` with `data.kind == "event"` (bd-keokq; the
/// removal row needs the kind to tell a renamed type from a typo).
pub(crate) fn valid_name(params: Option<&Value>) -> Result<&str, ErrorData> {
    let name = params
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if catalogue::catalogue().iter().all(|row| row.name != name) {
        return Err(ErrorData::new(
            NOT_FOUND,
            format!("unknown event name {name:?}"),
            Some(json!({"kind": "event"})),
        ));
    }
    Ok(name)
}

/// Validate subscription `arguments` against the event's `inputSchema`
/// (bd-keokq). Runs before any store touch, so a mismatch is in-band
/// `-32602` with no side effects. Callers pass the *effective* arguments
/// (after the pin-project default is filled in), so a defaulted project
/// is not a mismatch.
pub(crate) fn valid_arguments(name: &str, args: &Value) -> Result<(), ErrorData> {
    toron_core::events::catalogue::validate_arguments(name, args)
        .map_err(|e| ErrorData::new(ErrorCode::INVALID_PARAMS, e, None))
}

/// bd-6bgrd U2: the ONE authorization seam for `events/*`. U1 has no tokens;
/// U2 replaces this body with its principal resolver from the Authorization
/// header value. No other events handler reads auth.
/// Resolve one bearer token to a principal (ADR-0039 D6, bd-6bgrd). A missing,
/// unknown, revoked or expired token is an in-band JSON-RPC error — never an
/// HTTP 401 — so events methods keep the rmcp error contract.
pub fn authorize(authorization: Option<&str>) -> Result<Principal, ErrorData> {
    let store = toron_core::events::principal::FileTokenStore::at_root(
        &toron_core::config::ToronPaths::resolve().root,
    );
    let now_us = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as i64)
        .unwrap_or(0);
    authorize_with_store(authorization, now_us, &store)
}

/// The same decision over an injected store and clock, so the router can be
/// tested without touching the operator's durable root.
pub fn authorize_with_store(
    authorization: Option<&str>,
    now_us: i64,
    store: &dyn toron_core::events::principal::TokenStore,
) -> Result<Principal, ErrorData> {
    use toron_core::events::principal::resolve;

    resolve(authorization, now_us, store).ok_or_else(|| {
        ErrorData::new(
            ErrorCode::INVALID_PARAMS,
            "unauthorized: a valid bearer token is required for events/*",
            None,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn unknown_event_name_is_in_band_not_found() {
        let params = json!({"name": "not.an.event"});
        let err = route_events(
            "events/subscribe",
            Some(&params),
            &Principal::Operator,
            None,
            0,
        )
        .await
        .expect("routed")
        .expect_err("unknown name");
        assert_eq!(err.code, NOT_FOUND);
        assert_eq!(err.code.0, -32023);
        assert!(err.message.contains("unknown event name"), "{err:?}");
    }

    #[tokio::test]
    async fn known_names_on_unimplemented_methods_are_errors_never_ok() {
        let params = json!({"name": "mail.addressed", "arguments": {}});
        for method in ["events/subscribe", "events/poll", "events/stream"] {
            let out = route_events(method, Some(&params), &Principal::Operator, None, 0)
                .await
                .expect("routed");
            assert!(out.is_err(), "{method} must not fake success");
        }
    }

    #[tokio::test]
    async fn only_events_methods_route_here() {
        assert!(
            route_events("tools/list", None, &Principal::Operator, None, 0)
                .await
                .is_none()
        );
        assert!(
            route_events("events/nope", None, &Principal::Operator, None, 0)
                .await
                .is_some()
        );
        assert!(
            route_events("events/list", None, &Principal::Operator, None, 0)
                .await
                .is_some()
        );
    }

    #[test]
    fn authorization_seam_resolves_a_principal() {
        // U1 was token-less; U2+ resolve the bearer to a Principal. A missing
        // or unknown token is refused in-band, and a valid one is accepted.
        assert!(authorize(None).is_err());
        assert!(authorize(Some("Bearer unknown")).is_err());
    }

    #[tokio::test]
    async fn pin_subscribe_defaults_missing_project_to_token_project() {
        use std::sync::Mutex;
        use toron_core::events::store::{Page, SubscribeSpec, Subscription, SubscriptionStore};

        #[derive(Default)]
        struct CaptureStore(Mutex<Vec<SubscribeSpec>>);
        #[async_trait::async_trait]
        impl SubscriptionStore for CaptureStore {
            async fn dispatcher_cursor(&self) -> anyhow::Result<Option<u64>> {
                Ok(None)
            }
            async fn set_dispatcher_cursor(&self, _rowid: u64) -> anyhow::Result<()> {
                Ok(())
            }
            async fn subscribe(&self, spec: &SubscribeSpec) -> anyhow::Result<Subscription> {
                self.0.lock().unwrap().push(spec.clone());
                Ok(Subscription {
                    id: "sub-1".into(),
                    principal: spec.principal.clone(),
                    delivery: spec.delivery.clone(),
                    name: spec.name.clone(),
                    args_hash: String::new(),
                    args: spec.args.clone(),
                    cursor: 0,
                    created_us: spec.now_us,
                    expires_us: spec.ttl_us.map(|t| spec.now_us + t),
                    state: "active".into(),
                })
            }
            async fn get(&self, _id: &str) -> anyhow::Result<Option<Subscription>> {
                Ok(None)
            }
            async fn list_active(&self) -> anyhow::Result<Vec<Subscription>> {
                Ok(vec![])
            }
            async fn append(&self, _id: &str, _p: &Value, _now: i64) -> anyhow::Result<()> {
                Ok(())
            }
            async fn head(&self, _id: &str) -> anyhow::Result<u64> {
                Ok(0)
            }
            async fn poll(&self, _id: &str, _after: u64, _limit: u32) -> anyhow::Result<Page> {
                unreachable!()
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

        let store = CaptureStore::default();
        let pin = Principal::Pin {
            pin: "VioletPike".into(),
            project: "flywheel".into(),
        };
        let params = json!({
            "name": "mail.addressed",
            "arguments": {"ttl_us": 60_000_000},
        });
        route_events("events/subscribe", Some(&params), &pin, Some(&store), 1000)
            .await
            .expect("routed")
            .expect("subscribed");
        let captured = store.0.lock().unwrap();
        assert_eq!(captured[0].args["project"], "flywheel");
    }
}
