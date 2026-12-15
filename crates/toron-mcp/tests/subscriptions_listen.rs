// governed-by: ADR-0039

//! bd-owaw5: 2026-07-28 `subscriptions/listen` is answered with SSE: an
//! immediate `notifications/subscriptions/acknowledged` carrying the request
//! id, then a long-lived stream (heartbeats, tool-list changes only).
//! A fast-ending stream makes pi reopen in a loop; an ack without the flag
//! makes pi close and go deaf. Spare port, throwaway sqlite, no live daemon.

use std::time::Duration;

use axum::response::IntoResponse;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};

async fn app() -> axum::Router {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("toron-listen-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("events.sqlite");
    let pool = toron_core::index::schema::connect(db.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = std::sync::Arc::new(toron_core::events::store::SqliteSubscriptionStore::new(
        pool,
    ));
    let tokens: std::sync::Arc<dyn toron_core::events::principal::TokenStore> = std::sync::Arc::new(
        toron_core::events::principal::FileTokenStore::at(dir.join("tokens.json")),
    );
    axum::Router::new()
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
        ))
}

async fn post_listen(app: axum::Router, body: &Value, millis: u64) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    let mut req = "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\n".to_string();
    req.push_str(&format!(
        "Content-Length: {}\r\n\r\n{}\r\n",
        body.to_string().len(),
        body
    ));
    stream.write_all(req.as_bytes()).await.unwrap();

    let mut reader = BufReader::new(stream);
    let mut out = String::new();
    let mut buf = [0u8; 4096];
    let _ = tokio::time::timeout(Duration::from_millis(millis), async {
        loop {
            match tokio::time::timeout(Duration::from_millis(500), reader.read(&mut buf)).await {
                Ok(Ok(0)) => break,
                Ok(Ok(n)) => out.push_str(&String::from_utf8_lossy(&buf[..n])),
                Ok(Err(_)) => break,
                // Quiet stream: keep waiting for the outer deadline. An
                // early server close shows as Ok(0) above, not a timeout.
                Err(_) => continue,
            }
        }
    })
    .await;
    server.abort();
    out
}

fn sse_data_bodies(out: &str) -> Vec<Value> {
    out.lines()
        .filter_map(|l| l.strip_prefix("data: "))
        .filter_map(|d| serde_json::from_str(d).ok())
        .collect()
}

/// The pi flow: listen with {toolsListChanged:true} → immediate ack naming
/// the request id → stream stays open (heartbeat, no terminal result).
#[tokio::test]
async fn subscriptions_listen_acks_and_holds_open() {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 7,
        "method": "subscriptions/listen",
        "params": {"notifications": {"toolsListChanged": true}},
    });
    // Ack is immediate; the 5s heartbeat needs a longer window to observe.
    let out = post_listen(app().await, &body, 6500).await;
    let bodies = sse_data_bodies(&out);
    assert!(!bodies.is_empty(), "no SSE data events: {out:?}");
    let ack = &bodies[0];
    assert_eq!(
        ack.get("method").and_then(Value::as_str),
        Some("notifications/subscriptions/acknowledged"),
        "first event acks the subscription: {ack:?}"
    );
    assert_eq!(
        ack.pointer("/params/_meta/io.modelcontextprotocol~1subscriptionId"),
        Some(&json!(7)),
        "ack names the request id: {ack:?}"
    );
    assert_eq!(
        ack.pointer("/params/notifications/toolsListChanged"),
        Some(&json!(true)),
        "ack echoes the requested flag: {ack:?}"
    );
    assert!(
        bodies
            .iter()
            .any(|b| b.get("method").and_then(Value::as_str)
                == Some("notifications/subscriptions/heartbeat")),
        "stream stays alive with heartbeats: {out:?}"
    );
    assert!(
        !bodies.iter().any(|b| b.get("result").is_some()),
        "no terminal result while the subscription is open: {out:?}"
    );
    assert!(!out.contains("\"error\""), "no JSON-RPC error: {out:?}");
}

/// The ack echoes pi's filter shape: requested booleans survive, unknown
/// keys are dropped, non-string resourceSubscriptions are dropped.
#[tokio::test]
async fn subscriptions_listen_echoes_filter() {
    let body = json!({
        "jsonrpc": "2.0",
        "id": "x",
        "method": "subscriptions/listen",
        "params": {"notifications": {
            "promptsListChanged": true,
            "toolsListChanged": false,
            "bogus": 1,
            "resourceSubscriptions": ["/ok", 42],
        }},
    });
    let out = post_listen(app().await, &body, 1500).await;
    let bodies = sse_data_bodies(&out);
    assert!(!bodies.is_empty(), "no SSE data events: {out:?}");
    let ack = &bodies[0];
    assert_eq!(
        ack.pointer("/params/_meta/io.modelcontextprotocol~1subscriptionId"),
        Some(&json!("x")),
        "string ids echo verbatim: {ack:?}"
    );
    let n = ack.pointer("/params/notifications").expect("filter echo");
    assert_eq!(n.get("promptsListChanged"), Some(&json!(true)));
    assert_eq!(n.get("toolsListChanged"), Some(&json!(false)));
    assert!(n.get("bogus").is_none(), "unknown keys dropped: {n:?}");
    assert!(
        n.get("resourceSubscriptions").is_none(),
        "non-string uris drop the list: {n:?}"
    );
}
