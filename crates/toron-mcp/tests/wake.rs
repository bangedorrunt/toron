// governed-by: ADR-0049

//! ADR-0049: toron serve is the one wake decider. A seat with an adapter on
//! the events stream is left to it; a seat without one gets one note order
//! after the grace window; the order lives until flywheel reports it, and
//! picking the work up cancels it. `/v1/wake` is the operator's alone.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use toron_core::events::principal::{FileTokenStore, Principal, Scope};
use toron_core::fallback::{GRACE_MS, RETRY_MS, WINDOW_MS};
use toron_mcp::wake::Wake;
use tower::ServiceExt;

static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

struct TestClock(AtomicI64);

impl toron_core::index::writer::Clock for TestClock {
    fn now_us(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

impl TestClock {
    fn advance_ms(&self, ms: u64) {
        self.0.fetch_add(ms as i64 * 1000, Ordering::SeqCst);
    }
}

async fn serve() -> (
    axum::Router,
    toron_core::mailbox::Mailbox,
    std::path::PathBuf,
) {
    let dir = std::env::temp_dir().join(format!(
        "toron-wake-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let keys = toron_core::keys::generate();
    let key_path = dir.join("op.ncryptsec");
    toron_core::keys::write_encrypted_key(
        &key_path,
        &keys,
        "test-pass",
        toron_core::keys::TEST_LOG_N,
    )
    .unwrap();
    let (router, mailbox) = toron_mcp::isolated_serve(dir.clone(), key_path, "test-pass")
        .await
        .unwrap();
    (router, mailbox, dir)
}

async fn post(
    router: &axum::Router,
    uri: &str,
    bearer: Option<&str>,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let mut req = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "localhost");
    if let Some(token) = bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let resp = router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

async fn bind_and_mail(
    router: &axum::Router,
    mailbox: &toron_core::mailbox::Mailbox,
    project: &str,
    pin: &str,
) {
    for agent in ["Captain", pin] {
        mailbox
            .register_agent(
                project,
                &toron_core::nostr::identity::AgentProfile::new(agent),
            )
            .await
            .unwrap();
    }
    let binding = serde_json::json!({
        "project_slug": project, "pin": pin, "pane_id": "pane-1", "name": pin,
        "profile": null, "harness": "claude", "model": null, "model_pin": null,
        "skills_digest": null, "binding_location": "rex", "harness_session": null,
        "incarnation": 1, "skills_injected": false, "updated_ts_us": 0
    });
    let (status, v) = post(
        router,
        "/v1/admin",
        None,
        serde_json::json!({"verb": "bind_agents", "project": project, "bindings": [binding]}),
    )
    .await;
    assert_eq!(status, 200, "{v}");
    let (status, v) = post(
        router,
        "/v1/admin",
        None,
        serde_json::json!({
            "verb": "send", "project": project, "sender": "Captain", "to": [pin],
            "subject": "work", "body": "please look"
        }),
    )
    .await;
    assert_eq!(status, 200, "{v}");
}

#[tokio::test]
async fn a_seat_without_an_adapter_gets_one_note_after_the_grace_window() {
    let (router, mailbox, dir) = serve().await;
    bind_and_mail(&router, &mailbox, "wakeproj", "Bea").await;
    let clock = Arc::new(TestClock(AtomicI64::new(mailbox.now_us())));
    let wake = Wake::new(mailbox.clone().with_clock(clock.clone()));

    wake.tick().await.unwrap();
    assert!(wake.open_orders().is_empty(), "inside the grace window");

    clock.advance_ms(GRACE_MS);
    wake.tick().await.unwrap();
    let orders = wake.open_orders();
    assert_eq!(orders.len(), 1, "{orders:?}");
    let order = &orders[0];
    assert_eq!(order.pin, "Bea");
    assert_eq!(order.count, 1);
    assert_eq!(
        order.note,
        "[wake from toron] when you are free, call the toron next tool or run toron next (1 new)"
    );
    assert!(wake.check(order.id).await.is_some(), "still stands");

    // The pane refused: offered again after the retry delay.
    assert!(wake.report(order.id, false));
    assert!(wake.open_orders().is_empty());
    clock.advance_ms(RETRY_MS);
    assert_eq!(wake.open_orders().len(), 1);

    // Typed: no new order inside the window, however many ticks.
    assert!(wake.report(order.id, true));
    wake.tick().await.unwrap();
    assert!(wake.open_orders().is_empty());
    clock.advance_ms(WINDOW_MS);
    wake.tick().await.unwrap();
    assert_eq!(
        wake.open_orders().len(),
        1,
        "the window passed, still unread"
    );

    // Bea picks the work up: the order is gone.
    let (status, v) = post(
        &router,
        "/v1/next",
        None,
        serde_json::json!({"project": "wakeproj", "who": "Bea"}),
    )
    .await;
    assert_eq!(status, 200, "{v}");
    let id = wake.open_orders()[0].id;
    assert!(wake.check(id).await.is_none(), "picked up");
    wake.tick().await.unwrap();
    assert!(wake.open_orders().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// At most one note per window, even when flywheel types and dies before
/// it reports: `check` claims the window before anything is typed. A claim
/// that is never reported is offered again only once the window has passed,
/// so the wake is late, never lost and never doubled. Mutation: drop the
/// claim in `check` and the second `check` stands.
#[tokio::test]
async fn a_claimed_order_is_never_carried_out_twice() {
    let (router, mailbox, dir) = serve().await;
    bind_and_mail(&router, &mailbox, "wakeproj5", "Eli").await;
    let clock = Arc::new(TestClock(AtomicI64::new(mailbox.now_us())));
    let wake = Wake::new(mailbox.clone().with_clock(clock.clone()));

    clock.advance_ms(GRACE_MS);
    wake.tick().await.unwrap();
    let order = wake.open_orders().pop().expect("an order");
    assert_eq!(order.pane, "pane-1", "the note goes to the bound pane only");
    assert!(wake.check(order.id).await.is_some(), "claimed for typing");

    // flywheel typed and died before its report; a restarted carrier asks again.
    assert!(
        wake.check(order.id).await.is_none(),
        "a claim is carried out once"
    );
    assert!(
        wake.open_orders().is_empty(),
        "a claimed order is not offered"
    );
    clock.advance_ms(RETRY_MS);
    wake.tick().await.unwrap();
    assert!(wake.open_orders().is_empty(), "still inside the window");

    // The window passes with the mail still unread: one more note, not lost.
    clock.advance_ms(WINDOW_MS);
    wake.tick().await.unwrap();
    let again = wake
        .open_orders()
        .pop()
        .expect("offered again after the window");
    assert_eq!(again.id, order.id);
    assert!(wake.check(again.id).await.is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_connected_adapter_covers_the_seat_until_it_drops() {
    let (router, mailbox, dir) = serve().await;
    bind_and_mail(&router, &mailbox, "wakeproj2", "Cyd").await;
    let clock = Arc::new(TestClock(AtomicI64::new(mailbox.now_us())));
    let wake = Wake::new(mailbox.clone().with_clock(clock.clone()));

    let adapter = wake.connect("wakeproj2", "Cyd").await;
    clock.advance_ms(GRACE_MS * 3);
    wake.tick().await.unwrap();
    assert!(wake.open_orders().is_empty(), "the adapter has it");

    drop(adapter);
    clock.advance_ms(GRACE_MS - 1);
    wake.tick().await.unwrap();
    assert!(wake.open_orders().is_empty(), "a reconnect may still come");
    clock.advance_ms(1);
    wake.tick().await.unwrap();
    assert_eq!(wake.open_orders().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn only_the_operator_reads_and_answers_orders() {
    let (router, _mailbox, dir) = serve().await;
    let store = FileTokenStore::at_root(&toron_core::config::ToronPaths::resolve().root);
    let token = toron_core::events::principal::mint(
        Principal::Pin {
            pin: "Dee".into(),
            project: "wakeproj3".into(),
        },
        Scope::for_pin("Dee", "wakeproj3"),
        1000,
        &store,
    )
    .unwrap();
    let orders = serde_json::json!({"verb": "orders"});
    let (status, _) = post(&router, "/v1/wake", Some(&token), orders.clone()).await;
    assert_eq!(status, 403);
    let (status, v) = post(&router, "/v1/wake", None, orders).await;
    assert_eq!(status, 200, "{v}");
    assert!(v["orders"].is_array(), "{v}");
    let (status, v) = post(
        &router,
        "/v1/wake",
        None,
        serde_json::json!({"verb": "report", "id": 999, "outcome": "delivered"}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(v["ok"], false);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_serve_posts_overdue_acks_itself() {
    let (router, mailbox, dir) = serve().await;
    bind_and_mail(&router, &mailbox, "wakeproj3", "Dee").await;
    let (status, v) = post(
        &router,
        "/v1/admin",
        None,
        serde_json::json!({
            "verb": "send", "project": "wakeproj3", "sender": "Captain", "to": ["Dee"],
            "subject": "need an answer", "body": "ack please",
            "importance": "high", "ack_required": true
        }),
    )
    .await;
    assert_eq!(status, 200, "{v}");
    // The send returns before the index has the row; under a loaded test
    // run the scan below could miss it. Wait for the row, not for time.
    let pool = mailbox.index_pool().expect("index").clone();
    for _ in 0..500 {
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages WHERE ack_required = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
        if rows == 1 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    let clock = Arc::new(TestClock(AtomicI64::new(mailbox.now_us())));
    let wake = Wake::new(mailbox.clone().with_clock(clock.clone()));

    assert_eq!(wake.ack_sla().await.unwrap(), 0, "inside the SLA");
    clock.advance_ms(
        u64::try_from(toron_core::mailbox::messaging::ACK_SLA_DEFAULT_SECS).unwrap() * 1000 + 1000,
    );
    assert_eq!(
        wake.ack_sla().await.unwrap(),
        1,
        "past the SLA, posted once"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
