// governed-by: ADR-0039

//! bd-kz33f U3 integration: an addressed mail on an in-process bus becomes
//! one hint-only mail.addressed row on poll, via one trusted dispatcher.

use std::sync::Arc;

use serde_json::json;
use toron_core::bus::Bus;
use toron_core::bus::in_process::{AuthPolicy, InProcessBus, InProcessBusConfig};
use toron_core::events::dispatcher::EventDispatcher;
use toron_core::events::store::{SqliteSubscriptionStore, SubscribeSpec, SubscriptionStore};
use toron_core::nostr::event::build_event;
use toron_core::nostr::kinds::CHANNEL_MESSAGE;
use toron_core::nostr::{Keys, Tag};

fn sub_spec(
    principal: &str,
    is_pin: bool,
    name: &str,
    args: &serde_json::Value,
    ttl: Option<i64>,
    now: i64,
) -> SubscribeSpec {
    SubscribeSpec {
        principal: principal.into(),
        is_pin,
        delivery: "poll".into(),
        name: name.into(),
        args: args.clone(),
        ttl_us: ttl,
        now_us: now,
    }
}

fn now_us() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as i64)
        .unwrap_or(0)
}

#[tokio::test]
async fn expiry_is_executed_through_the_kernel() {
    use toron_core::events::dispatcher::sweep_expired;

    let path =
        std::env::temp_dir().join(format!("toron-events-kernel-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = SqliteSubscriptionStore::new(pool);
    let sub = store
        .subscribe(&sub_spec(
            "P",
            true,
            "mail.addressed",
            &json!({"project": "f"}),
            Some(100),
            1000,
        ))
        .await
        .unwrap();

    assert_eq!(
        sweep_expired(&store, 1099).await.unwrap(),
        0,
        "not yet expired"
    );
    assert_eq!(
        sweep_expired(&store, 1100).await.unwrap(),
        1,
        "kernel Terminate at expiry"
    );
    let row = store.get(&sub.id).await.unwrap().unwrap();
    assert_eq!(row.state, "terminated");
    assert_eq!(
        sweep_expired(&store, 1101).await.unwrap(),
        0,
        "Terminate fires once"
    );
}

#[tokio::test]
async fn addressed_mail_on_bus_becomes_one_hint_on_poll() {
    let path = std::env::temp_dir().join(format!(
        "toron-events-dispatch-{}.sqlite",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let bus: Arc<dyn Bus> = Arc::new(
        InProcessBus::open(
            pool.clone(),
            InProcessBusConfig {
                auth: AuthPolicy::AcceptAll,
                allowlist: Vec::new(),
                channel_capacity: 128,
                detailed_stage_logging: false,
            },
        )
        .await
        .unwrap(),
    );
    let store: Arc<dyn SubscriptionStore> = Arc::new(SqliteSubscriptionStore::new(pool.clone()));

    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();

    let dispatcher = Arc::new(EventDispatcher::new(bus.clone(), store.clone()));
    let _handle = dispatcher.start().await.expect("dispatcher starts");

    // Two addressed mails for AmberProbe (kind 9 + p tag), plus one to
    // somebody else — only the two own-pin mails may land.
    let keys = Keys::generate();
    for (i, pin) in ["AmberProbe", "AmberProbe", "OtherPin"]
        .into_iter()
        .enumerate()
    {
        let event = build_event(
            &keys,
            toron_core::nostr::kinds::toron_kind(CHANNEL_MESSAGE),
            format!("mail-{i}"),
            vec![
                Tag::parse(["p", pin]).unwrap(),
                Tag::parse(["t", "flywheel"]).unwrap(),
            ],
            toron_core::nostr::Timestamp::now(),
        )
        .unwrap();
        bus.publish(event).await.expect("publish");
    }

    // Bounded wait for the dispatcher to emit the startup gap and classify both mails.
    let mut page = None;
    for _ in 0..20 {
        let p = store.poll(&sub.id, 0, 10).await.unwrap();
        if p.events.len() >= 3 {
            page = Some(p);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let page = page.expect("startup gap plus two hints delivered");
    assert_eq!(
        page.events.len(),
        3,
        "startup gap + two addressed mails -> three rows"
    );
    let gap_row: serde_json::Value = serde_json::from_str(&page.events[0].payload).unwrap();
    let first: serde_json::Value = serde_json::from_str(&page.events[1].payload).unwrap();
    let second: serde_json::Value = serde_json::from_str(&page.events[2].payload).unwrap();
    assert_eq!(
        gap_row["name"], "gap",
        "pre-existing subscription receives startup gap first"
    );
    assert_eq!(first["name"], "mail.addressed");
    assert_eq!(second["name"], "mail.addressed");
    assert_ne!(
        first["event_id"], second["event_id"],
        "the bus event's unique id (D8 dedupe)"
    );
    assert_eq!(
        first["project"], "flywheel",
        "the mail's project, not its subject pin"
    );
    assert!(first.get("body").is_none(), "hint-only payload (R5)");
}

#[tokio::test]
async fn gift_wrap_kind_1059_resolves_pin_and_project_and_filters_subscriptions() {
    use toron_core::nostr::Kind;
    use toron_core::nostr::gift_wrap::{build_rumor, gift_wrap_with_urgency};

    let path =
        std::env::temp_dir().join(format!("toron-events-1059-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();

    let sender = Keys::generate();
    let recipient_fly = Keys::generate();
    let other_tor = Keys::generate();
    sqlx::query(
        "INSERT INTO agents (project_slug, name, pubkey, created_ts_us) VALUES \
         ('flywheel', 'AmberProbe', ?1, 10), ('toron', 'OtherPin', ?2, 10)",
    )
    .bind(recipient_fly.public_key().to_hex())
    .bind(other_tor.public_key().to_hex())
    .execute(&pool)
    .await
    .unwrap();

    let bus: Arc<dyn Bus> = Arc::new(
        InProcessBus::open(
            pool.clone(),
            InProcessBusConfig {
                auth: AuthPolicy::AcceptAll,
                allowlist: Vec::new(),
                channel_capacity: 128,
                detailed_stage_logging: false,
            },
        )
        .await
        .unwrap(),
    );
    let store: Arc<dyn SubscriptionStore> = Arc::new(SqliteSubscriptionStore::new(pool.clone()));

    let dispatcher = Arc::new(EventDispatcher::new(bus.clone(), store.clone()));
    let _handle = dispatcher.start().await.expect("dispatcher starts");

    let sub_all = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();
    let sub_urgent = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel", "importance": "urgent"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();
    let sub_conflict = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "reservation.conflict",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();
    let sub_wrong_project = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "toron"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();

    let rumor = || {
        build_rumor(
            sender.public_key(),
            toron_core::nostr::Timestamp::now(),
            Kind::PrivateDirectMessage,
            vec![],
            "sealed",
        )
    };
    let wrap_fly_normal =
        gift_wrap_with_urgency(&sender, &recipient_fly.public_key(), rumor(), false).unwrap();
    let wrap_fly_urgent =
        gift_wrap_with_urgency(&sender, &recipient_fly.public_key(), rumor(), true).unwrap();
    let wrap_other_tor =
        gift_wrap_with_urgency(&sender, &other_tor.public_key(), rumor(), true).unwrap();

    for ev in [wrap_fly_normal, wrap_fly_urgent, wrap_other_tor] {
        bus.publish(ev).await.expect("publish");
    }

    let mut page_all = None;
    for _ in 0..30 {
        let p = store.poll(&sub_all.id, 0, 10).await.unwrap();
        if p.events.len() >= 2 {
            page_all = Some(p);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let page_all = page_all.expect("two flywheel mails delivered to unfiltered sub");
    assert_eq!(
        page_all.events.len(),
        2,
        "toron mail and startup gap must not hit post-start flywheel sub"
    );
    assert!(
        page_all
            .events
            .iter()
            .all(|d| !d.payload.contains("\"gap\"")),
        "subscription created after dispatcher.start() gets no startup gap"
    );
    let first: serde_json::Value = serde_json::from_str(&page_all.events[0].payload).unwrap();
    assert_eq!(first["project"], "flywheel");
    assert_eq!(first["recipient_pin"], "AmberProbe");
    assert!(first.get("sender_pin").is_none());

    let page_urgent = store.poll(&sub_urgent.id, 0, 10).await.unwrap();
    assert_eq!(
        page_urgent.events.len(),
        1,
        "only the urgent flywheel mail matches"
    );
    let urgent_hint: serde_json::Value =
        serde_json::from_str(&page_urgent.events[0].payload).unwrap();
    assert_eq!(urgent_hint["importance"], "urgent");

    let page_conflict = store.poll(&sub_conflict.id, 0, 10).await.unwrap();
    assert_eq!(
        page_conflict.events.len(),
        0,
        "mail.addressed must not match reservation.conflict"
    );

    let page_wrong_project = store.poll(&sub_wrong_project.id, 0, 10).await.unwrap();
    assert_eq!(
        page_wrong_project.events.len(),
        0,
        "flywheel mail must not match toron sub"
    );
}

// bd-dgq1a: the dispatcher must source facts from the durable store (which
// every writer reaches), not only from its own in-process bus fanout.

fn bus_cfg() -> InProcessBusConfig {
    InProcessBusConfig {
        auth: AuthPolicy::AcceptAll,
        allowlist: Vec::new(),
        channel_capacity: 128,
        detailed_stage_logging: false,
    }
}

async fn two_handle_store(
    path: &std::path::Path,
) -> (
    Arc<dyn Bus>,
    Arc<dyn Bus>,
    Arc<dyn SubscriptionStore>,
    sqlx::SqlitePool,
) {
    let _ = std::fs::remove_file(path);
    let name = path.to_str().unwrap();
    let pool_a = toron_core::index::schema::connect(name).await.unwrap();
    toron_core::index::schema::migrate(&pool_a).await.unwrap();
    let bus_a: Arc<dyn Bus> =
        Arc::new(InProcessBus::open(pool_a.clone(), bus_cfg()).await.unwrap());
    let pool_b = toron_core::index::schema::connect(name).await.unwrap();
    let bus_b: Arc<dyn Bus> = Arc::new(InProcessBus::open(pool_b, bus_cfg()).await.unwrap());
    let store: Arc<dyn SubscriptionStore> = Arc::new(SqliteSubscriptionStore::new(pool_a.clone()));
    (bus_a, bus_b, store, pool_a)
}

fn addressed_mail(
    keys: &Keys,
    pin: &str,
    project: &str,
    content: &str,
) -> toron_core::nostr::Event {
    build_event(
        keys,
        toron_core::nostr::kinds::toron_kind(CHANNEL_MESSAGE),
        content,
        vec![
            Tag::parse(["p", pin]).unwrap(),
            Tag::parse(["t", project]).unwrap(),
        ],
        toron_core::nostr::Timestamp::now(),
    )
    .unwrap()
}

async fn mail_hints(store: &Arc<dyn SubscriptionStore>, id: &str) -> Vec<serde_json::Value> {
    store
        .poll(id, 0, 50)
        .await
        .unwrap()
        .events
        .into_iter()
        .filter_map(|d| serde_json::from_str::<serde_json::Value>(&d.payload).ok())
        .filter(|v| v["name"] == "mail.addressed")
        .collect()
}

async fn wait_mail_hints(
    store: &Arc<dyn SubscriptionStore>,
    id: &str,
    want: usize,
) -> Vec<serde_json::Value> {
    for _ in 0..40 {
        let rows = mail_hints(store, id).await;
        if rows.len() >= want {
            return rows;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    mail_hints(store, id).await
}

#[tokio::test]
async fn a_second_bus_handle_on_the_same_store_wakes_the_dispatcher() {
    let path =
        std::env::temp_dir().join(format!("toron-events-xtail-{}.sqlite", std::process::id()));
    let (bus, writer, store, pool) = two_handle_store(&path).await;
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();
    let dispatcher = Arc::new(EventDispatcher::new(bus.clone(), store.clone()).with_tail(pool));
    let _handle = dispatcher.start().await.expect("dispatcher starts");

    // Different bus handle, same durable store: the fanout never reaches the
    // dispatcher's subscription, but the stored arrival must.
    writer
        .publish(addressed_mail(
            &Keys::generate(),
            "AmberProbe",
            "flywheel",
            "from-a-second-handle",
        ))
        .await
        .expect("publish on second handle");

    let rows = wait_mail_hints(&store, &sub.id, 1).await;
    assert_eq!(
        rows.len(),
        1,
        "a cross-process mail must become one mail.addressed hint"
    );
}

#[tokio::test]
async fn the_same_event_on_both_paths_delivers_once() {
    use toron_core::events::catalogue::Fact;
    use toron_core::events::dispatcher::dispatch_fact;

    let path =
        std::env::temp_dir().join(format!("toron-events-dedupe-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store: Arc<dyn SubscriptionStore> = Arc::new(SqliteSubscriptionStore::new(pool));
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();

    let fact = Fact {
        id: "evt-both-paths".into(),
        kind: 9,
        subject_pin: Some("AmberProbe".into()),
        project: Some("flywheel".into()),
        ..Fact::default()
    };
    dispatch_fact(&fact, store.as_ref(), now_us())
        .await
        .unwrap();
    dispatch_fact(&fact, store.as_ref(), now_us())
        .await
        .unwrap();

    let rows = mail_hints(&store, &sub.id).await;
    assert_eq!(
        rows.len(),
        1,
        "one hint per (subscription, event) even when both paths fire"
    );
}

#[tokio::test]
async fn a_restart_resumes_from_the_cursor_without_replaying() {
    let path =
        std::env::temp_dir().join(format!("toron-events-resume-{}.sqlite", std::process::id()));
    let (bus, writer, store, pool) = two_handle_store(&path).await;
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();
    let keys = Keys::generate();

    let dispatcher =
        Arc::new(EventDispatcher::new(bus.clone(), store.clone()).with_tail(pool.clone()));
    let handle = dispatcher.start().await.expect("dispatcher starts");
    writer
        .publish(addressed_mail(
            &keys,
            "AmberProbe",
            "flywheel",
            "before-restart",
        ))
        .await
        .unwrap();
    let first = wait_mail_hints(&store, &sub.id, 1).await;
    assert_eq!(first.len(), 1, "first mail delivered before restart");
    drop(handle);

    let restarted = Arc::new(EventDispatcher::new(bus.clone(), store.clone()).with_tail(pool));
    let _handle = restarted.start().await.expect("dispatcher restarts");
    writer
        .publish(addressed_mail(
            &keys,
            "AmberProbe",
            "flywheel",
            "after-restart",
        ))
        .await
        .unwrap();
    let both = wait_mail_hints(&store, &sub.id, 2).await;
    assert_eq!(
        both.len(),
        2,
        "restart delivers only the new mail, never replays the first"
    );
    let ids: Vec<_> = both
        .iter()
        .map(|v| v["event_id"].as_str().unwrap_or_default())
        .collect();
    assert_ne!(ids[0], ids[1], "two distinct events");
}

#[tokio::test]
async fn a_first_start_begins_at_the_bus_head_without_replaying_old_mail() {
    let path =
        std::env::temp_dir().join(format!("toron-events-head-{}.sqlite", std::process::id()));
    let (bus, writer, store, pool) = two_handle_store(&path).await;
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();

    let old = addressed_mail(&Keys::generate(), "AmberProbe", "flywheel", "old");
    let old_id = old.id.to_hex();
    writer.publish(old).await.expect("old mail before start");

    let dispatcher = Arc::new(EventDispatcher::new(bus.clone(), store.clone()).with_tail(pool));
    let _handle = dispatcher.start().await.expect("dispatcher starts");

    let new = addressed_mail(&Keys::generate(), "AmberProbe", "flywheel", "new");
    let new_id = new.id.to_hex();
    writer.publish(new).await.expect("new mail after start");

    let _ = wait_mail_hints(&store, &sub.id, 1).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let rows = mail_hints(&store, &sub.id).await;
    assert_eq!(rows.len(), 1, "an upgrade must not replay the old archive");
    assert_eq!(rows[0]["event_id"], new_id, "only the new mail landed");
    assert_ne!(
        rows[0]["event_id"], old_id,
        "the old mail was not redelivered"
    );
}

#[tokio::test]
async fn embedded_and_rpc_mail_each_produce_one_frame() {
    let path = std::env::temp_dir().join(format!(
        "toron-events-two-paths-{}.sqlite",
        std::process::id()
    ));
    let (bus, writer, store, pool) = two_handle_store(&path).await;
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();
    let dispatcher = Arc::new(EventDispatcher::new(bus.clone(), store.clone()).with_tail(pool));
    let _handle = dispatcher.start().await.expect("dispatcher starts");

    let keys = Keys::generate();
    let embedded = addressed_mail(&keys, "AmberProbe", "flywheel", "embedded");
    let embedded_id = embedded.id.to_hex();
    writer.publish(embedded).await.expect("embedded writer");
    let rpc = addressed_mail(&keys, "AmberProbe", "flywheel", "rpc");
    let rpc_id = rpc.id.to_hex();
    bus.publish(rpc).await.expect("rpc writer");

    let rows = wait_mail_hints(&store, &sub.id, 2).await;
    assert_eq!(rows.len(), 2, "one frame per mail from each publish path");
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    let rows = mail_hints(&store, &sub.id).await;
    assert_eq!(rows.len(), 2, "neither path doubled a frame");
    let ids: Vec<_> = rows
        .iter()
        .map(|v| v["event_id"].as_str().unwrap_or_default())
        .collect();
    assert!(ids.contains(&embedded_id.as_str()));
    assert!(ids.contains(&rpc_id.as_str()));
}

#[tokio::test]
async fn a_failed_delivery_insert_does_not_keep_its_key() {
    use toron_core::events::catalogue::Fact;
    use toron_core::events::dispatcher::dispatch_fact;

    let path = std::env::temp_dir().join(format!("toron-events-tx-{}.sqlite", std::process::id()));
    let (_, _, store, pool) = two_handle_store(&path).await;
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();

    sqlx::query(
        "CREATE TRIGGER deny_delivery BEFORE INSERT ON event_deliveries \
         BEGIN SELECT RAISE(ABORT, 'deny'); END",
    )
    .execute(&pool)
    .await
    .unwrap();
    let fact = Fact {
        id: "evt-tx".into(),
        kind: 9,
        subject_pin: Some("AmberProbe".into()),
        project: Some("flywheel".into()),
        ..Fact::default()
    };
    assert!(
        dispatch_fact(&fact, store.as_ref(), now_us())
            .await
            .is_err(),
        "the delivery insert must fail"
    );
    let kept: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM event_delivery_keys WHERE subscription_id = ?1 AND event_id = 'evt-tx'",
    )
    .bind(&sub.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        kept, 0,
        "a rolled-back claim must not survive the failed insert"
    );

    sqlx::query("DROP TRIGGER deny_delivery")
        .execute(&pool)
        .await
        .unwrap();
    dispatch_fact(&fact, store.as_ref(), now_us())
        .await
        .unwrap();
    assert_eq!(
        mail_hints(&store, &sub.id).await.len(),
        1,
        "the same event can be claimed after the rollback"
    );
}

#[tokio::test]
async fn a_cursor_read_error_does_not_jump_the_cursor() {
    let path = std::env::temp_dir().join(format!(
        "toron-events-cursor-err-{}.sqlite",
        std::process::id()
    ));
    let (bus, writer, store, pool) = two_handle_store(&path).await;
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();

    writer
        .publish(addressed_mail(
            &Keys::generate(),
            "AmberProbe",
            "flywheel",
            "old",
        ))
        .await
        .unwrap();
    sqlx::query("DROP TABLE event_dispatcher_cursor")
        .execute(&pool)
        .await
        .unwrap();
    let dispatcher = Arc::new(EventDispatcher::new(bus, store.clone()).with_tail(pool));
    let _handle = dispatcher.start().await.expect("dispatcher starts");
    writer
        .publish(addressed_mail(
            &Keys::generate(),
            "AmberProbe",
            "flywheel",
            "new",
        ))
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(
        mail_hints(&store, &sub.id).await.len(),
        0,
        "a cursor read error must retry, never flood from zero or jump to head"
    );
}

#[tokio::test]
async fn append_keeps_rows_until_the_sweep_bounds_both_tables() {
    use toron_core::events::catalogue::Fact;
    use toron_core::events::dispatcher::dispatch_fact;

    let path =
        std::env::temp_dir().join(format!("toron-events-prune-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store: Arc<dyn SubscriptionStore> = Arc::new(SqliteSubscriptionStore::new(pool.clone()));
    let sub = store
        .subscribe(&sub_spec(
            "AmberProbe",
            true,
            "mail.addressed",
            &json!({"project": "flywheel"}),
            Some(3_600_000_000),
            now_us(),
        ))
        .await
        .unwrap();

    for i in 0..1100 {
        let fact = Fact {
            id: format!("evt-prune-{i}"),
            kind: 9,
            subject_pin: Some("AmberProbe".into()),
            project: Some("flywheel".into()),
            ..Fact::default()
        };
        dispatch_fact(&fact, store.as_ref(), now_us())
            .await
            .unwrap();
    }
    async fn count(pool: &sqlx::SqlitePool, table: &str) -> i64 {
        sqlx::query_scalar(format!("SELECT COUNT(*) FROM {table}").as_str())
            .fetch_one(pool)
            .await
            .unwrap()
    }
    assert_eq!(
        count(&pool, "event_deliveries").await,
        1100,
        "append must not prune"
    );
    assert_eq!(
        count(&pool, "event_delivery_keys").await,
        1100,
        "every delivery claimed a key"
    );

    store.prune_deliveries(now_us()).await.unwrap();
    let left = count(&pool, "event_deliveries").await;
    assert!(left <= 1000, "the sweep bounds deliveries: {left}");
    assert_eq!(
        count(&pool, "event_delivery_keys").await,
        left,
        "deleted deliveries release their keys"
    );
    assert!(
        !mail_hints(&store, &sub.id).await.is_empty(),
        "poll still serves rows after the sweep"
    );
}
