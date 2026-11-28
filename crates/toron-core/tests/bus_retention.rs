// bd-apmcl: the retention pass must use the partial expiry index and never
// hold the SQLite writer for a whole 20k-row delete.

use toron_core::bus::event_store::BusEventStore;

async fn count(pool: &sqlx::SqlitePool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[tokio::test]
async fn retention_uses_the_partial_index_and_deletes_in_bounded_batches() {
    let path =
        std::env::temp_dir().join(format!("toron-bus-retention-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = BusEventStore::new(pool.clone()).await.unwrap();

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let mut rows: Vec<(String, String, i64, i64, String, i64)> = Vec::new();
    for i in 0..1200 {
        let id = format!("{:064x}", i + 1);
        rows.push((
            id.clone(),
            format!("{{\"id\":\"{id}\"}}"),
            now - 100,
            20001,
            "00".repeat(32),
            now - 10,
        ));
    }
    for i in 0..100 {
        let id = format!("{:064x}", i + 10000);
        rows.push((
            id.clone(),
            format!("{{\"id\":\"{id}\"}}"),
            now,
            20001,
            "00".repeat(32),
            now + 3600,
        ));
    }
    for row in &rows {
        sqlx::query(
            "INSERT INTO bus_events (event_id, raw_json, created_at, kind, author, expires_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )
        .bind(&row.0)
        .bind(&row.1)
        .bind(row.2)
        .bind(row.3)
        .bind(&row.4)
        .bind(row.5)
        .execute(&pool)
        .await
        .unwrap();
    }

    let plan: Vec<(i64, i64, i64, String)> = sqlx::query_as(
        "EXPLAIN QUERY PLAN SELECT rowid FROM bus_events \
         WHERE expires_at IS NOT NULL AND expires_at <= ?1 LIMIT ?2",
    )
    .bind(now)
    .bind(BusEventStore::RETENTION_BATCH_SIZE as i64)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert!(
        plan.iter()
            .any(|(_, _, _, detail)| detail.contains("bus_events_expiry")),
        "the retention scan must use the partial index: {plan:?}"
    );

    let batches = store.prune_expired().await.unwrap();
    assert_eq!(
        batches, 3,
        "1200 expired rows / 500 per batch = 3 short batches"
    );
    let expired: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM bus_events WHERE expires_at IS NOT NULL AND expires_at <= ?1",
    )
    .bind(now)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(expired, 0, "all expired rows are gone");
    assert_eq!(count(&pool, "SELECT COUNT(*) FROM bus_events").await, 100);
}
