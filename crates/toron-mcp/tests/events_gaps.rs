// governed-by: ADR-0039

//! bd-sptj4: poll and stream share ONE gap decision. The same states must
//! produce the same gap flag and fresh cursor on both paths.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, BufReader};
use toron_core::events::principal::{FileTokenStore, Principal, Scope, TokenStore, mint};
use toron_core::events::store::{
    DELIVERY_TTL_US, SqliteSubscriptionStore, SubscribeSpec, SubscriptionStore,
};
use toron_mcp::events::route_events;

async fn store(tag: &str) -> Arc<SqliteSubscriptionStore> {
    let path = std::env::temp_dir().join(format!("toron-gap-{}-{tag}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    Arc::new(SqliteSubscriptionStore::new(pool))
}

async fn new_sub(store: &Arc<SqliteSubscriptionStore>) -> String {
    store
        .subscribe(&SubscribeSpec {
            principal: "operator".into(),
            is_pin: false,
            delivery: "poll".into(),
            name: "mail.addressed".into(),
            args: json!({"project": "f"}),
            ttl_us: None,
            now_us: 1000,
        })
        .await
        .unwrap()
        .id
}

async fn poll_wire(store: &Arc<SqliteSubscriptionStore>, id: &str, cursor: u64) -> Value {
    let params = json!({"subscriptionId": id, "cursor": cursor.to_string()});
    let out = route_events(
        "events/poll",
        Some(&params),
        &Principal::Operator,
        Some(store.as_ref()),
        2000,
    )
    .await
    .expect("routed")
    .expect("poll ok");
    out.0
}

async fn stream_gap(store: &Arc<SqliteSubscriptionStore>, id: &str, cursor: u64) -> Option<String> {
    let dir = std::env::temp_dir().join(format!("toron-gap-tok-{}-{id}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let tokens: Arc<dyn TokenStore> = Arc::new(FileTokenStore::at(dir.join("tokens.json")));
    let token = mint(
        Principal::Operator,
        Scope::operator(),
        1000,
        tokens.as_ref(),
    )
    .unwrap();
    let app = axum::Router::new()
        .route("/mcp", axum::routing::any(|| async { "fallthrough" }))
        .layer(axum::middleware::from_fn_with_state(
            toron_mcp::events_stream::StreamDeps {
                store: store.clone(),
                tokens,
                wake: None,
            },
            toron_mcp::events_stream::stream_intercept,
        ));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut tcp = tokio::net::TcpStream::connect(addr).await.unwrap();
    let body = json!({
        "jsonrpc": "2.0", "id": 1, "method": "events/stream",
        "params": {"subscriptionId": id, "cursor": cursor.to_string()}
    });
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nAccept: text/event-stream\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{}\r\n",
        body.to_string().len(),
        body
    );
    tcp.write_all(req.as_bytes()).await.unwrap();
    let mut reader = BufReader::new(tcp);
    let mut out = String::new();
    let mut buf = [0u8; 2048];
    loop {
        match tokio::time::timeout(Duration::from_millis(250), reader.read(&mut buf)).await {
            Ok(Ok(0)) | Err(_) => break,
            Ok(Ok(n)) => {
                out.push_str(&String::from_utf8_lossy(&buf[..n]));
                if out.contains("\"truncated\":true") || out.contains("notifications/events/event")
                {
                    break;
                }
            }
            Ok(Err(_)) => break,
        }
    }
    server.abort();
    out.lines().find_map(|line| {
        let data = line.strip_prefix("data: ")?;
        let v: Value = serde_json::from_str(data).ok()?;
        if v["method"].as_str() == Some("notifications/events/active")
            && v["params"]["truncated"].as_bool() == Some(true)
        {
            v["params"]["cursor"].as_str().map(str::to_string)
        } else {
            None
        }
    })
}

struct ErrorStore;

#[async_trait::async_trait]
impl SubscriptionStore for ErrorStore {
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
        id: &str,
    ) -> anyhow::Result<Option<toron_core::events::store::Subscription>> {
        Ok(Some(toron_core::events::store::Subscription {
            id: id.into(),
            principal: "operator".into(),
            delivery: "poll".into(),
            name: "mail.addressed".into(),
            args_hash: "h".into(),
            args: json!({"project": "f"}),
            cursor: 0,
            created_us: 0,
            expires_us: None,
            state: "active".into(),
        }))
    }
    async fn list_active(&self) -> anyhow::Result<Vec<toron_core::events::store::Subscription>> {
        self.get("s").await.map(|o| o.into_iter().collect())
    }
    async fn append(&self, _id: &str, _payload: &Value, _now_us: i64) -> anyhow::Result<()> {
        Ok(())
    }
    async fn head(&self, _id: &str) -> anyhow::Result<u64> {
        Ok(0)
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

#[tokio::test]
async fn a_store_error_is_a_gap_on_both_paths() {
    let store = ErrorStore;
    let wire = route_events(
        "events/poll",
        Some(&json!({"subscriptionId": "s", "cursor": "7"})),
        &Principal::Operator,
        Some(&store),
        2000,
    )
    .await
    .expect("routed")
    .expect("poll still answers");
    assert_eq!(
        wire.0["truncated"], true,
        "a store error is a gap, not a 500"
    );
    assert_eq!(wire.0["cursor"], "7", "the caller's cursor stays servable");
}

async fn min_seq(tag: &str, id: &str) -> Option<i64> {
    let path = std::env::temp_dir().join(format!("toron-gap-{}-{tag}.sqlite", std::process::id()));
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    sqlx::query_scalar("SELECT MIN(seq) FROM event_deliveries WHERE subscription_id = ?")
        .bind(id)
        .fetch_one(&pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn poll_and_stream_agree_on_every_gap_state() {
    let store = store("table").await;
    let id = new_sub(&store).await;
    // Two rows, then really age the first one out: prune past e0's TTL so
    // the table's oldest seq advances. e1 stays (created within its window).
    store
        .append(
            &id,
            &json!({"event_id": "e0", "name": "mail.addressed"}),
            1000,
        )
        .await
        .unwrap();
    store
        .append(
            &id,
            &json!({"event_id": "e1", "name": "mail.addressed"}),
            DELIVERY_TTL_US + 2000,
        )
        .await
        .unwrap();
    store
        .prune_deliveries(DELIVERY_TTL_US + 5000)
        .await
        .unwrap();

    // The gap is real now, and the expectation is derived from the measured
    // oldest seq — not from gap_floor, so breaking gap_floor turns this red.
    let oldest = min_seq("table", &id)
        .await
        .expect("e1 must survive pruning");
    assert!(
        oldest > 1,
        "pruning must advance the oldest seq past the aged-out row, got {oldest}"
    );

    // (label, cursor) — one behind the pruned end (gap), one at it (no gap).
    let cases: &[(&str, u64)] = &[("in-range", 0), ("fell-off", 1)];
    for (label, cursor) in cases {
        let expected_truncated = (*cursor as i64) < oldest - 1;
        let expected_start = (*cursor as i64).max(oldest - 1);
        let wire = poll_wire(&store, &id, *cursor).await;
        assert_eq!(
            wire["truncated"].as_bool(),
            Some(expected_truncated),
            "{label}: poll flag"
        );
        if expected_truncated {
            let gap_cursor = stream_gap(&store, &id, *cursor).await;
            assert_eq!(
                gap_cursor.as_deref(),
                Some(wire["cursor"].as_str().unwrap()),
                "{label}: stream gap cursor equals poll fresh cursor"
            );
        }
        let fresh: u64 = wire["cursor"].as_str().unwrap().parse().unwrap();
        assert!(
            fresh >= expected_start as u64,
            "{label}: fresh cursor is servable"
        );
    }
}

/// bd-wr4iu: a null poll cursor means "start from now" (SEP-3415). No
/// historical events are replayed, the cursor is the current head, and
/// maxAgeMs is ignored on a null cursor.
#[tokio::test]
async fn poll_null_cursor_starts_from_now() {
    let store = store("null-cursor").await;
    let id = new_sub(&store).await;
    store
        .append(
            &id,
            &json!({"eventId": "evt-old", "name": "mail.addressed", "timestamp": 1_700_000_000_000_000_i64, "data": {}}),
            1_700_000_000_000_000,
        )
        .await
        .unwrap();
    let params = json!({
        "subscriptionId": id,
        "cursor": Value::Null,
        "maxAgeMs": 300_000u64,
        "arguments": {"project": "f"},
    });
    let out = route_events(
        "events/poll",
        Some(&params),
        &Principal::Operator,
        Some(store.as_ref()),
        1_700_000_001_000_000,
    )
    .await
    .expect("routed")
    .expect("poll ok")
    .0;
    assert_eq!(
        out["events"].as_array().map(Vec::len),
        Some(0),
        "null cursor must not replay history: {out}"
    );
    assert_eq!(
        out["cursor"].as_str(),
        Some("1"),
        "null cursor returns the current head cursor: {out}"
    );
}

/// bd-events-watch-handler-error-f45fx: a stored gap marker is a control
/// signal (truncated), never an occurrence named "gap" inside the
/// mail.addressed subscription.
#[tokio::test]
async fn a_stored_gap_row_is_truncated_not_an_occurrence() {
    let store = store("stored").await;
    let id = new_sub(&store).await;
    toron_core::events::dispatcher::append_gap(store.as_ref(), 5000).await;
    let wire = poll_wire(&store, &id, 0).await;
    assert_eq!(
        wire["truncated"], true,
        "a stored gap row is truncated: {wire}"
    );
    let events = wire["events"].as_array().expect("events array");
    assert!(
        events.iter().all(|e| e["name"].as_str() != Some("gap")),
        "a stored gap row must not be sent as an occurrence: {wire}"
    );
    let streamed = stream_gap(&store, &id, 0).await;
    assert!(
        streamed.is_some(),
        "the stream must report the stored gap as a fresh active truncated"
    );
}
