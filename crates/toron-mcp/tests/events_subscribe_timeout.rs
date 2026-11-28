// A held writer must fail an events/stream subscribe with a typed timeout,
// never leave the client waiting on an open stream.

use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use toron_core::events::store::{SqliteSubscriptionStore, SubscribeSpec, SubscriptionStore};
use toron_mcp::events_stream::{
    SUBSCRIBE_UPSERT_TIMEOUT, SubscribeUpsertError, upsert_subscription,
};

#[tokio::test]
async fn a_held_writer_fails_the_subscribe_after_the_bounded_wait() {
    let path = std::env::temp_dir().join(format!(
        "toron-subscribe-timeout-{}.sqlite",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let name = path.to_str().unwrap();
    let pool = toron_core::index::schema::connect(name).await.unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();

    let other = toron_core::index::schema::connect(name).await.unwrap();
    let mut conn = other.acquire().await.unwrap();
    sqlx::query("BEGIN IMMEDIATE")
        .execute(&mut *conn)
        .await
        .unwrap();
    sqlx::query("UPDATE event_subscriptions SET state = state WHERE 1 = 0")
        .execute(&mut *conn)
        .await
        .unwrap();
    let held = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(9)).await;
        sqlx::query("COMMIT").execute(&mut *conn).await.unwrap();
    });

    let store: Arc<dyn SubscriptionStore> = Arc::new(SqliteSubscriptionStore::new(pool.clone()));
    let spec = SubscribeSpec {
        principal: "AmberProbe".into(),
        is_pin: true,
        delivery: "push".into(),
        name: "mail.addressed".into(),
        args: json!({"project": "flywheel"}),
        ttl_us: None,
        now_us: 1_000_000,
    };
    let started = tokio::time::Instant::now();
    let result = upsert_subscription(store.as_ref(), &spec).await;
    let elapsed = started.elapsed();

    assert_eq!(result.unwrap_err(), SubscribeUpsertError::Timeout);
    assert!(
        elapsed >= SUBSCRIBE_UPSERT_TIMEOUT && elapsed < Duration::from_secs(7),
        "the subscribe must fail near {SUBSCRIBE_UPSERT_TIMEOUT:?}, not hang: {elapsed:?}"
    );
    held.abort();
}
