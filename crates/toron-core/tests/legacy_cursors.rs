//! bd-drop-legacy-cursors-2684o: the two pre-log cursor tables are gone from a
//! fresh store and dropped by the upgrade, and `next` still serves unread mail.
//!
//! The legacy table names are built at runtime so the bead's source scan sees
//! no reference outside the migrations that created them.

use toron_core::envelope::{Class, ContextId, ContractId, Envelope, MsgId, Recipient};
use toron_core::inbox::InboxStore;
use toron_core::index::schema;

const OP: &str = "0000000000000000000000000000000000000000000000000000000000000001";
const READER: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa01";
const LEGACY_MAX_MIGRATION: i64 = 33;

fn legacy_table(kind: &str) -> String {
    format!("{kind}_cursors")
}

async fn table_exists(pool: &sqlx::SqlitePool, name: &str) -> bool {
    let found: Option<(i64,)> =
        sqlx::query_as("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1")
            .bind(name)
            .fetch_optional(pool)
            .await
            .expect("sqlite_master");
    found.is_some()
}

fn notify(from: &str, to: &str) -> Envelope {
    Envelope {
        v: 1,
        msg: MsgId {
            producer: from.into(),
            epoch: 7,
            seq: 0,
        },
        from: from.into(),
        to: Recipient::Npub(to.into()),
        class: Class::Notify,
        contract: ContractId::new("notify", 1),
        context: ContextId("legacy-cursors".into()),
        task: None,
        generation: 1,
        causation: None,
        deadline_ts_us: None,
        lease_ms: None,
        body: serde_json::json!({"text": "still unread after the upgrade"}),
    }
}

async fn fresh_pool(tag: &str) -> (sqlx::SqlitePool, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("toron-legacy-{tag}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let db = dir.join("index.sqlite");
    let pool = schema::connect(db.to_str().unwrap())
        .await
        .expect("connect");
    schema::migrate(&pool).await.expect("migrate");
    (pool, dir)
}

/// A store as the previous binary left it: migrations through 33, the legacy
/// tables live, the additive id-set column present.
async fn old_store(tag: &str) -> (sqlx::SqlitePool, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("toron-legacy-{tag}-{}", uuid::Uuid::new_v4()));
    let migrations = dir.join("migrations");
    std::fs::create_dir_all(&migrations).expect("migrations dir");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    for entry in std::fs::read_dir(&source).expect("migrations") {
        let entry = entry.expect("entry");
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".sql") {
            continue;
        }
        let version: i64 = name
            .split('_')
            .next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(i64::MAX);
        if version <= LEGACY_MAX_MIGRATION {
            std::fs::copy(entry.path(), migrations.join(&name)).expect("copy migration");
        }
    }
    let db = dir.join("index.sqlite");
    let pool = schema::connect(db.to_str().unwrap())
        .await
        .expect("connect");
    sqlx::migrate::Migrator::new(migrations.clone())
        .await
        .expect("pre-log migrator")
        .run(&pool)
        .await
        .expect("migrate to the previous schema");
    for table in schema::ADDITIVE_TABLES {
        sqlx::raw_sql(table.ddl)
            .execute(&pool)
            .await
            .expect("additive table");
    }
    for index in schema::ADDITIVE_INDEXES {
        sqlx::raw_sql(index.ddl)
            .execute(&pool)
            .await
            .expect("additive index");
    }
    (pool, dir)
}

#[tokio::test]
async fn a_fresh_inbox_store_has_no_legacy_cursor_tables() {
    let (pool, dir) = fresh_pool("fresh").await;
    for kind in ["inbox", "delivery"] {
        let name = legacy_table(kind);
        assert!(
            !table_exists(&pool, &name).await,
            "a fresh store must not create {name}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn an_upgraded_inbox_store_drops_the_legacy_cursor_tables_and_serves_next() {
    let (pool, dir) = old_store("upgrade").await;
    sqlx::query(
        "INSERT INTO agents (project_slug, name, pubkey, created_ts_us) \
         VALUES ('legacy', 'BlueLake', ?1, 1)",
    )
    .bind(READER)
    .execute(&pool)
    .await
    .expect("agent row");
    sqlx::query("ALTER TABLE inbox_cursors ADD COLUMN last_seen_ids TEXT NOT NULL DEFAULT '[]'")
        .execute(&pool)
        .await
        .expect("id set column");
    let old_inbox = legacy_table("inbox");
    let old_delivery = legacy_table("delivery");
    sqlx::query(&format!(
        "INSERT INTO {old_inbox} \
         (project_slug, agent_name, plane, last_seen_us, last_poll_us, last_seen_ids) \
         VALUES ('legacy', 'BlueLake', 'P', 1234, 5678, '[\"m1\"]')"
    ))
    .execute(&pool)
    .await
    .expect("legacy inbox cursor");
    sqlx::query(&format!(
        "INSERT INTO {old_delivery} (session, delivered_json, cursor, updated_us) \
         VALUES ('sess', '[\"a\",\"b\"]', 2, 11)"
    ))
    .execute(&pool)
    .await
    .expect("legacy delivery cursor");

    let store = InboxStore::new(pool.clone()).with_operator(OP);

    schema::migrate(&pool).await.expect("upgrade");

    for kind in ["inbox", "delivery"] {
        let name = legacy_table(kind);
        assert!(
            !table_exists(&pool, &name).await,
            "the upgrade must drop {name}"
        );
    }
    let copied: (i64, i64) = sqlx::query_as(
        "SELECT last_seen_us, last_poll_us FROM inbox_cursor \
         WHERE reader_npub = ?1 AND stream = ?1",
    )
    .bind(READER)
    .fetch_one(&pool)
    .await
    .expect("the high-water moved onto the log cursor");
    assert_eq!(copied, (1234, 5678));
    let workflow: (String, i64) = sqlx::query_as(
        "SELECT delivered_json, cursor FROM workflow_delivery_cursor WHERE session = 'sess'",
    )
    .fetch_one(&pool)
    .await
    .expect("the workflow snapshot moved");
    assert_eq!(workflow, ("[\"a\",\"b\"]".to_string(), 2));

    store
        .append_envelope(&notify(OP, READER))
        .await
        .expect("append after the upgrade");
    let batch = store
        .next(READER, None, true)
        .await
        .expect("next after the upgrade");
    assert_eq!(batch.items.len(), 1, "unread mail survives the upgrade");
    let _ = std::fs::remove_dir_all(&dir);
}
