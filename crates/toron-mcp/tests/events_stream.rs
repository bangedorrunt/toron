// governed-by: ADR-0039

//! bd-o4bgx D7: events/stream is a JSON-RPC POST to /mcp answered with SSE.
//! Spare port, throwaway token + sqlite, no live daemon.

use std::sync::Arc;
use std::time::Duration;

use axum::response::IntoResponse;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use toron_core::events::principal::{FileTokenStore, Principal, Scope, TokenStore, mint};
use toron_core::events::store::{SqliteSubscriptionStore, SubscribeSpec, SubscriptionStore};

async fn setup(tag: &str) -> (axum::Router, String, Arc<SqliteSubscriptionStore>) {
    let dir = std::env::temp_dir().join(format!("toron-sse-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("events.sqlite");
    let pool = toron_core::index::schema::connect(db.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = Arc::new(SqliteSubscriptionStore::new(pool));
    let tokens: Arc<dyn TokenStore> = Arc::new(FileTokenStore::at(dir.join("tokens.json")));
    let token = mint(
        Principal::Operator,
        Scope::operator(),
        1000,
        tokens.as_ref(),
    )
    .unwrap();

    let app = axum::Router::new()
        .route(
            "/mcp",
            axum::routing::any(|| async { "fallthrough".into_response() }),
        )
        .layer(axum::middleware::from_fn_with_state(
            toron_mcp::events_stream::StreamDeps {
                store: store.clone(),
                tokens,
                wake: None,
            },
            toron_mcp::events_stream::stream_intercept,
        ));
    (app, token, store)
}

async fn post_stream(app: axum::Router, body: &Value, token: Option<&str>) -> String {
    post_stream_until(app, body, token, None).await
}

/// Post and read the SSE reply. With `until`, keep reading (up to 10 s)
/// until that text shows, so a slow runner can't cut the stream before the
/// event arrives; without it, stop after 300 ms of silence.
async fn post_stream_until(
    app: axum::Router,
    body: &Value,
    token: Option<&str>,
    until: Option<&str>,
) -> String {
    post_stream_until_n(app, body, token, until, 1).await
}

/// As `post_stream_until`, but keep reading until `until` shows `times` times.
async fn post_stream_until_n(
    app: axum::Router,
    body: &Value,
    token: Option<&str>,
    until: Option<&str>,
    times: usize,
) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut req = "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\n".to_string();
    if let Some(t) = token {
        req.push_str(&format!("Authorization: Bearer {t}\r\n"));
    }
    req.push_str(&format!(
        "Content-Length: {}\r\n\r\n{}\r\n",
        body.to_string().len(),
        body
    ));
    stream.write_all(req.as_bytes()).await.unwrap();

    let mut reader = BufReader::new(stream);
    let mut out = String::new();
    let mut buf = [0u8; 2048];
    let (total, idle) = match until {
        Some(_) => (Duration::from_secs(10), Duration::from_secs(10)),
        None => (Duration::from_millis(1200), Duration::from_millis(300)),
    };
    let _ = tokio::time::timeout(total, async {
        loop {
            if until.is_some_and(|needle| out.matches(needle).count() >= times) {
                break;
            }
            match tokio::time::timeout(idle, reader.read(&mut buf)).await {
                Ok(Ok(0)) | Err(_) => break,
                Ok(Ok(n)) => out.push_str(&String::from_utf8_lossy(&buf[..n])),
                Ok(Err(_)) => break,
            }
        }
    })
    .await;
    server.abort();
    out
}

async fn subscribe(store: &Arc<SqliteSubscriptionStore>, project: &str) -> String {
    let spec = SubscribeSpec {
        principal: "operator".into(),
        is_pin: false,
        delivery: "poll".into(),
        name: "mail.addressed".into(),
        args: json!({"project": project}),
        ttl_us: None,
        now_us: 1000,
    };
    store.subscribe(&spec).await.unwrap().id
}

/// A stream records how far it delivered, so a reconnect with no resume
/// point gets only what is new instead of every retained wake again.
#[tokio::test]
async fn a_reconnect_without_a_cursor_does_not_replay_delivered_events() {
    let (app, token, store) = setup("reconnect").await;
    let id = subscribe(&store, "flywheel").await;
    store
        .append(
            &id,
            &json!({"event_id": "bus-old", "name": "mail.addressed"}),
            1001,
        )
        .await
        .unwrap();
    let body = json!({
        "jsonrpc": "2.0", "id": 7, "method": "events/stream",
        "params": {"subscriptionId": id, "heartbeatMs": 1000}
    });
    // The stream records its cursor only once it has outlived two flushes
    // after the event, so stay connected for a few heartbeats.
    let first = post_stream_until_n(
        app.clone(),
        &body,
        Some(&token),
        Some("events/heartbeat"),
        4,
    )
    .await;
    assert!(
        first.contains("bus-old"),
        "first open delivers the pending event: {first}"
    );

    store
        .append(
            &id,
            &json!({"event_id": "bus-new", "name": "mail.addressed"}),
            1002,
        )
        .await
        .unwrap();
    let again = post_stream_until(app, &body, Some(&token), Some("bus-new")).await;
    assert!(
        again.contains("bus-new"),
        "the reconnect gets the new event: {again}"
    );
    assert!(
        !again.contains("bus-old"),
        "the reconnect does not replay: {again}"
    );
}

/// A client that hung up must not have its events recorded as delivered by
/// a stream still running on the server: the next open without a cursor
/// gets them.
#[tokio::test]
async fn events_pushed_after_the_client_left_are_not_lost() {
    let (app, token, store) = setup("orphan").await;
    let id = subscribe(&store, "flywheel").await;
    store
        .append(
            &id,
            &json!({"event_id": "bus-old", "name": "mail.addressed"}),
            1001,
        )
        .await
        .unwrap();
    let body = json!({
        "jsonrpc": "2.0", "id": 7, "method": "events/stream",
        "params": {"subscriptionId": id, "heartbeatMs": 1000}
    });
    let first = post_stream_until(app.clone(), &body, Some(&token), Some("bus-old")).await;
    assert!(first.contains("bus-old"), "{first}");

    store
        .append(
            &id,
            &json!({"event_id": "bus-new", "name": "mail.addressed"}),
            1002,
        )
        .await
        .unwrap();
    // Give the orphaned stream time to push bus-new into the dead socket.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let again = post_stream_until(app, &body, Some(&token), Some("bus-new")).await;
    assert!(
        again.contains("bus-new"),
        "the event pushed to the dead client is still delivered: {again}"
    );
}

#[tokio::test]
async fn a_sep_post_streams_active_then_an_event_with_the_request_id() {
    let (app, token, store) = setup("event").await;
    let id = subscribe(&store, "flywheel").await;
    store
        .append(
            &id,
            &json!({"event_id": "bus-e1", "name": "mail.addressed", "project": "flywheel"}),
            1001,
        )
        .await
        .unwrap();
    let body = json!({
        "jsonrpc": "2.0", "id": 42, "method": "events/stream",
        "params": {"subscriptionId": id}
    });
    let out = post_stream_until(app, &body, Some(&token), Some("bus-e1")).await;
    assert!(out.contains("text/event-stream"), "{out}");
    assert!(out.contains("notifications/events/active"), "{out}");
    assert!(out.contains("notifications/events/event"), "{out}");
    assert!(
        out.contains(toron_mcp::events_stream::SUBSCRIPTION_META_KEY),
        "routed by _meta: {out}"
    );
    assert!(out.contains("bus-e1"), "unique bus event id: {out}");
}

#[tokio::test]
async fn last_event_id_resumes_without_redelivery() {
    let (app, token, store) = setup("resume").await;
    let id = subscribe(&store, "f").await;
    store
        .append(
            &id,
            &json!({"event_id": "e1", "name": "mail.addressed"}),
            1001,
        )
        .await
        .unwrap();
    let cursor = store.poll(&id, 0, 32).await.unwrap().cursor;
    let body = json!({
        "jsonrpc": "2.0", "id": 7, "method": "events/stream",
        "params": {"subscriptionId": id, "cursor": cursor}
    });
    let out = post_stream(app, &body, Some(&token)).await;
    assert!(
        !out.contains("notifications/events/event"),
        "no duplicate: {out}"
    );
    assert!(out.contains("notifications/events/active"), "{out}");
}

#[tokio::test]
async fn an_expired_subscription_terminates() {
    let (app, token, store) = setup("expiry").await;
    let id = subscribe(&store, "f").await;
    store.terminate(&id).await.unwrap();
    let body = json!({
        "jsonrpc": "2.0", "id": 9, "method": "events/stream",
        "params": {"subscriptionId": id}
    });
    let out = post_stream(app, &body, Some(&token)).await;
    assert!(out.contains("notifications/events/terminated"), "{out}");
    assert!(out.contains("\"id\":9"), "{out}");
}

#[tokio::test]
async fn a_missing_bearer_token_is_refused() {
    let (app, _token, store) = setup("auth").await;
    let id = subscribe(&store, "f").await;
    let body = json!({
        "jsonrpc": "2.0", "id": 1, "method": "events/stream",
        "params": {"subscriptionId": id}
    });
    let out = post_stream(app, &body, None).await;
    assert!(
        out.starts_with("HTTP/1.1 200 "),
        "bad/missing token must return in-band JSON-RPC error, not HTTP 401: {out}"
    );
    assert!(!out.contains("401"), "never HTTP 401: {out}");
    assert!(
        out.contains("-32602") && out.contains("unauthorized"),
        "expected JSON-RPC -32602 unauthorized: {out}"
    );
}

#[tokio::test]
async fn a_large_non_stream_request_still_falls_through() {
    let (app, token, _store) = setup("large").await;
    // 1.5 MiB is under the shared 2 MiB limit: the layer must not 400 it.
    let big = "x".repeat(1_500_000);
    let body = json!({
        "jsonrpc": "2.0", "id": 5, "method": "ping",
        "params": {"blob": big}
    });
    let out = post_stream(app, &body, Some(&token)).await;
    assert!(
        !out.contains("400"),
        "a valid large tool call must not be rejected: {out}"
    );
    assert!(
        out.contains("fallthrough"),
        "it must reach the downstream handler: {out}"
    );
}

#[tokio::test]
async fn other_methods_fall_through_to_rmcp() {
    let (app, token, _store) = setup("fallthrough").await;
    let body = json!({"jsonrpc": "2.0", "id": 3, "method": "ping"});
    let out = post_stream(app, &body, Some(&token)).await;
    assert!(
        out.contains("fallthrough"),
        "a non-stream method must not be hijacked: {out}"
    );
}

#[tokio::test]
async fn pin_b_cannot_stream_pin_a_subscription_by_id() {
    let dir = std::env::temp_dir().join(format!("toron-sse-owner-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("events.sqlite");
    let pool = toron_core::index::schema::connect(db.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = Arc::new(SqliteSubscriptionStore::new(pool));
    let tokens: Arc<dyn TokenStore> = Arc::new(FileTokenStore::at(dir.join("tokens.json")));
    let token_a = mint(
        Principal::Pin {
            pin: "PinA".into(),
            project: "flywheel".into(),
        },
        Scope::for_pin("PinA", "flywheel"),
        1000,
        tokens.as_ref(),
    )
    .unwrap();
    let token_b = mint(
        Principal::Pin {
            pin: "PinB".into(),
            project: "flywheel".into(),
        },
        Scope::for_pin("PinB", "flywheel"),
        1000,
        tokens.as_ref(),
    )
    .unwrap();
    let sub_a = store
        .subscribe(&SubscribeSpec {
            principal: "PinA".into(),
            is_pin: true,
            delivery: "poll".into(),
            name: "mail.addressed".into(),
            args: json!({"project": "flywheel"}),
            ttl_us: Some(60_000_000),
            now_us: 1000,
        })
        .await
        .unwrap();
    store
        .append(
            &sub_a.id,
            &json!({"event_id": "pin-a-secret", "name": "mail.addressed", "project": "flywheel"}),
            1001,
        )
        .await
        .unwrap();

    let app = axum::Router::new()
        .route(
            "/mcp",
            axum::routing::any(|| async { "fallthrough".into_response() }),
        )
        .layer(axum::middleware::from_fn_with_state(
            toron_mcp::events_stream::StreamDeps {
                store: store.clone(),
                tokens,
                wake: None,
            },
            toron_mcp::events_stream::stream_intercept,
        ));
    let body = json!({
        "jsonrpc": "2.0", "id": 11, "method": "events/stream",
        "params": {"subscriptionId": sub_a.id}
    });

    let out_b = post_stream(app.clone(), &body, Some(&token_b)).await;
    assert!(
        out_b.starts_with("HTTP/1.1 403 ") || out_b.starts_with("HTTP/1.1 404 "),
        "pin B must be rejected with 403/404: {out_b}"
    );
    assert!(
        !out_b.contains("pin-a-secret"),
        "pin B must never receive pin A events: {out_b}"
    );

    let out_a = post_stream_until(app, &body, Some(&token_a), Some("pin-a-secret")).await;
    assert!(
        out_a.contains("text/event-stream"),
        "pin A succeeds: {out_a}"
    );
    assert!(
        out_a.contains("pin-a-secret"),
        "pin A receives event: {out_a}"
    );
}

#[tokio::test]
async fn foreign_and_unknown_subscription_ids_return_identical_not_found() {
    let dir = std::env::temp_dir().join(format!("toron-sse-anon-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("events.sqlite");
    let pool = toron_core::index::schema::connect(db.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = Arc::new(SqliteSubscriptionStore::new(pool));
    let tokens: Arc<dyn TokenStore> = Arc::new(FileTokenStore::at(dir.join("tokens.json")));
    let token_b = mint(
        Principal::Pin {
            pin: "PinB".into(),
            project: "flywheel".into(),
        },
        Scope::for_pin("PinB", "flywheel"),
        1000,
        tokens.as_ref(),
    )
    .unwrap();
    let sub_a = store
        .subscribe(&SubscribeSpec {
            principal: "PinA".into(),
            is_pin: true,
            delivery: "poll".into(),
            name: "mail.addressed".into(),
            args: json!({"project": "flywheel"}),
            ttl_us: Some(60_000_000),
            now_us: 1000,
        })
        .await
        .unwrap();

    let app = axum::Router::new()
        .route(
            "/mcp",
            axum::routing::any(|| async { "fallthrough".into_response() }),
        )
        .layer(axum::middleware::from_fn_with_state(
            toron_mcp::events_stream::StreamDeps {
                store,
                tokens,
                wake: None,
            },
            toron_mcp::events_stream::stream_intercept,
        ));
    let foreign_body = json!({
        "jsonrpc": "2.0", "id": 12, "method": "events/stream",
        "params": {"subscriptionId": sub_a.id}
    });
    let unknown_body = json!({
        "jsonrpc": "2.0", "id": 12, "method": "events/stream",
        "params": {"subscriptionId": "0000000000000000"}
    });
    let out_foreign = post_stream(app.clone(), &foreign_body, Some(&token_b)).await;
    let out_unknown = post_stream(app, &unknown_body, Some(&token_b)).await;
    assert!(
        out_foreign.starts_with("HTTP/1.1 404 "),
        "foreign subscription must return 404: {out_foreign}"
    );
    assert_eq!(
        out_foreign.lines().next(),
        out_unknown.lines().next(),
        "foreign and unknown subscription must return identical status"
    );
    let body_of = |s: &str| s.split_once("\r\n\r\n").map(|(_, b)| b.to_string());
    assert_eq!(
        body_of(&out_foreign),
        body_of(&out_unknown),
        "foreign and unknown subscription must return identical body"
    );
}

#[tokio::test]
async fn store_error_on_stream_get_fails_closed() {
    struct FailingGetStore;
    #[async_trait::async_trait]
    impl SubscriptionStore for FailingGetStore {
        async fn dispatcher_cursor(&self) -> anyhow::Result<Option<u64>> {
            Ok(None)
        }
        async fn set_dispatcher_cursor(&self, _rowid: u64) -> anyhow::Result<()> {
            Ok(())
        }
        async fn subscribe(
            &self,
            _spec: &SubscribeSpec,
        ) -> anyhow::Result<toron_core::events::store::Subscription> {
            anyhow::bail!("store down")
        }
        async fn get(
            &self,
            _id: &str,
        ) -> anyhow::Result<Option<toron_core::events::store::Subscription>> {
            anyhow::bail!("store down")
        }
        async fn list_active(
            &self,
        ) -> anyhow::Result<Vec<toron_core::events::store::Subscription>> {
            anyhow::bail!("store down")
        }
        async fn append(&self, _id: &str, _p: &Value, _now: i64) -> anyhow::Result<()> {
            anyhow::bail!("store down")
        }
        async fn head(&self, _id: &str) -> anyhow::Result<u64> {
            anyhow::bail!("store down")
        }
        async fn poll(
            &self,
            _id: &str,
            _after: u64,
            _limit: u32,
        ) -> anyhow::Result<toron_core::events::store::Page> {
            anyhow::bail!("store down")
        }
        async fn unsubscribe(&self, _id: &str, _principal: &str) -> anyhow::Result<bool> {
            anyhow::bail!("store down")
        }
        async fn terminate(&self, _id: &str) -> anyhow::Result<()> {
            anyhow::bail!("store down")
        }
        async fn prune_deliveries(&self, _now_us: i64) -> anyhow::Result<()> {
            anyhow::bail!("store down")
        }
        async fn sweep(&self, _now_us: i64) -> anyhow::Result<usize> {
            anyhow::bail!("store down")
        }
    }

    let dir = std::env::temp_dir().join(format!("toron-sse-err-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let tokens: Arc<dyn TokenStore> = Arc::new(FileTokenStore::at(dir.join("tokens.json")));
    let token_b = mint(
        Principal::Pin {
            pin: "PinB".into(),
            project: "flywheel".into(),
        },
        Scope::for_pin("PinB", "flywheel"),
        1000,
        tokens.as_ref(),
    )
    .unwrap();
    let app = axum::Router::new()
        .route(
            "/mcp",
            axum::routing::any(|| async { "fallthrough".into_response() }),
        )
        .layer(axum::middleware::from_fn_with_state(
            toron_mcp::events_stream::StreamDeps {
                store: Arc::new(FailingGetStore),
                tokens,
                wake: None,
            },
            toron_mcp::events_stream::stream_intercept,
        ));
    let body = json!({
        "jsonrpc": "2.0", "id": 13, "method": "events/stream",
        "params": {"subscriptionId": "any-id"}
    });
    let out = post_stream(app, &body, Some(&token_b)).await;
    assert!(
        !out.contains("text/event-stream") && !out.contains("notifications/events/active"),
        "store error on get must fail closed without opening an SSE stream: {out}"
    );
}

#[tokio::test]
async fn name_and_arguments_stream_auto_upserts_and_routes_by_request_id() {
    let dir = std::env::temp_dir().join(format!("toron-sse-name-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("events.sqlite");
    let pool = toron_core::index::schema::connect(db.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = Arc::new(SqliteSubscriptionStore::new(pool));
    let tokens: Arc<dyn TokenStore> = Arc::new(FileTokenStore::at(dir.join("tokens.json")));
    let token_a = mint(
        Principal::Pin {
            pin: "PinA".into(),
            project: "flywheel".into(),
        },
        Scope::for_pin("PinA", "flywheel"),
        1000,
        tokens.as_ref(),
    )
    .unwrap();

    let app = axum::Router::new()
        .route(
            "/mcp",
            axum::routing::any(|| async { "fallthrough".into_response() }),
        )
        .layer(axum::middleware::from_fn_with_state(
            toron_mcp::events_stream::StreamDeps {
                store: store.clone(),
                tokens,
                wake: None,
            },
            toron_mcp::events_stream::stream_intercept,
        ));
    let body = json!({
        "jsonrpc": "2.0",
        "id": "agy-events:req-42",
        "method": "events/stream",
        "params": {
            "name": "mail.addressed",
            "arguments": {"project": "flywheel"},
            "cursor": null,
            "heartbeatMs": 1000
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nAuthorization: Bearer {token_a}\r\nContent-Length: {}\r\n\r\n{}\r\n",
        body.to_string().len(),
        body
    );
    stream.write_all(req.as_bytes()).await.unwrap();

    let mut reader = BufReader::new(stream);
    let mut out = String::new();
    let mut buf = [0u8; 2048];
    let mut appended = false;
    let deadline = tokio::time::Instant::now() + Duration::from_millis(2500);
    while tokio::time::Instant::now() < deadline {
        match tokio::time::timeout(Duration::from_millis(300), reader.read(&mut buf)).await {
            Ok(Ok(0)) => break,
            Ok(Ok(n)) => {
                out.push_str(&String::from_utf8_lossy(&buf[..n]));
                if !appended && out.contains("notifications/events/active") {
                    appended = true;
                    let subs = store.list_active().await.unwrap();
                    assert_eq!(subs.len(), 1, "auto-upserted one subscription");
                    assert_eq!(subs[0].principal, "PinA");
                    store
                        .append(
                            &subs[0].id,
                            &json!({"event_id": "stock-e1", "name": "mail.addressed", "project": "flywheel"}),
                            1001,
                        )
                        .await
                        .unwrap();
                }
                if out.contains("stock-e1") && out.contains("notifications/events/heartbeat") {
                    break;
                }
            }
            Ok(Err(_)) | Err(_) => {}
        }
    }
    server.abort();

    let frames: Vec<Value> = out
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .filter_map(|data| serde_json::from_str::<Value>(data).ok())
        .collect();
    let active = frames
        .iter()
        .find(|f| f["method"] == "notifications/events/active")
        .expect("active frame");
    assert_eq!(
        active["params"]["_meta"][toron_mcp::events_stream::SUBSCRIPTION_META_KEY],
        "agy-events:req-42"
    );
    let ev = frames
        .iter()
        .find(|f| f["method"] == "notifications/events/event")
        .expect("event frame");
    assert_eq!(
        ev["params"]["_meta"][toron_mcp::events_stream::SUBSCRIPTION_META_KEY],
        "agy-events:req-42"
    );
    assert_eq!(ev["params"]["eventId"], "stock-e1");
    let hb = frames
        .iter()
        .find(|f| f["method"] == "notifications/events/heartbeat")
        .expect("heartbeat frame");
    assert_eq!(
        hb["params"]["_meta"][toron_mcp::events_stream::SUBSCRIPTION_META_KEY],
        "agy-events:req-42"
    );
    assert!(
        hb["params"]["cursor"].is_string(),
        "heartbeat carries cursor: {hb}"
    );
    assert!(
        hb["params"].get("now").is_none(),
        "heartbeat must not carry now: {hb}"
    );
}

#[tokio::test]
async fn terminated_notification_carries_error_code_and_message() {
    let (app, token, store) = setup("term-err").await;
    let id = subscribe(&store, "f").await;
    store.terminate(&id).await.unwrap();
    let body = json!({
        "jsonrpc": "2.0", "id": 99, "method": "events/stream",
        "params": {"subscriptionId": id}
    });
    let out = post_stream(app, &body, Some(&token)).await;
    let frames: Vec<Value> = out
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .filter_map(|data| serde_json::from_str::<Value>(data).ok())
        .collect();
    let term = frames
        .iter()
        .find(|f| f["method"] == "notifications/events/terminated")
        .expect("terminated frame");
    assert!(
        term["params"]["error"]["code"].is_i64(),
        "terminated needs error.code: {term}"
    );
    assert!(
        term["params"]["error"]["message"]
            .as_str()
            .is_some_and(|s| !s.is_empty()),
        "terminated needs error.message: {term}"
    );
}
