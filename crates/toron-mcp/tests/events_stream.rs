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
            },
            toron_mcp::events_stream::stream_intercept,
        ));
    (app, token, store)
}

async fn post_stream(app: axum::Router, body: &Value, token: Option<&str>) -> String {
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
    loop {
        match tokio::time::timeout(Duration::from_millis(300), reader.read(&mut buf)).await {
            Ok(Ok(0)) | Err(_) => break,
            Ok(Ok(n)) => out.push_str(&String::from_utf8_lossy(&buf[..n])),
            Ok(Err(_)) => break,
        }
    }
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
    let out = post_stream(app, &body, Some(&token)).await;
    assert!(out.contains("text/event-stream"), "{out}");
    assert!(out.contains("notifications/events/active"), "{out}");
    assert!(out.contains("notifications/events/event"), "{out}");
    assert!(
        out.contains(toron_mcp::events_stream::SUBSCRIPTION_META_KEY),
        "routed by _meta: {out}"
    );
    assert!(out.contains("bus-e1"), "unique bus event id: {out}");
    assert!(
        out.contains("bus-e1") || out.contains("notifications/events/event"),
        "{out}"
    );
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
    assert!(out.contains("401"), "{out}");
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

    let out_a = post_stream(app, &body, Some(&token_a)).await;
    assert!(
        out_a.contains("text/event-stream"),
        "pin A succeeds: {out_a}"
    );
    assert!(
        out_a.contains("pin-a-secret"),
        "pin A receives event: {out_a}"
    );
}
