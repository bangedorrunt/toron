// governed-by: ADR-0049

//! Architecture proposal step 4b: toron serve supervises its crews. A seat
//! stuck in a blocked prompt, a release request nobody answered and a fork
//! each reach the captain once per episode; a question for the human reaches
//! the captain at send time.

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use toron_core::mailbox::Mailbox;
use toron_core::mailbox::messaging::SendMessage;
use toron_core::mailbox::reservations::{
    REQUEST_RELEASE_TIER_WINDOW_SECS, ReleaseAsk, RequestRelease,
};
use toron_core::pane_types::{AgentInfo, PaneInfo};
use toron_core::plane_port::PanePlane;
use toron_core::supervise::{BLOCKED_AFTER_MS, Kind};
use toron_mcp::supervise::Supervise;

static N: AtomicU64 = AtomicU64::new(0);
const P: &str = "supproj";

struct TestClock(AtomicI64);

impl toron_core::index::writer::Clock for TestClock {
    fn now_us(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// A plane whose one pane (`pane-bo`) shows `blocked`.
struct BlockedPlane;

impl PanePlane for BlockedPlane {
    fn pane_list(&self) -> anyhow::Result<Vec<PaneInfo>> {
        Ok(Vec::new())
    }

    fn agent_list(&self) -> anyhow::Result<Vec<AgentInfo>> {
        Ok(vec![serde_json::from_value(serde_json::json!({
            "agent": "claude", "agent_status": "blocked", "cwd": null,
            "display_agent": null, "focused": false, "foreground_cwd": null,
            "name": "Bo", "pane_id": "pane-bo", "revision": 1, "tab_id": "t",
            "terminal_id": "x", "terminal_title": null, "workspace_id": "w"
        }))?])
    }
}

async fn crew() -> (Mailbox, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "toron-supervise-{}-{}",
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
    let (_router, mailbox) = toron_mcp::isolated_serve(dir.clone(), key_path, "test-pass")
        .await
        .unwrap();
    for agent in ["Captain", "Ada", "Bo"] {
        mailbox
            .register_agent(P, &toron_core::nostr::identity::AgentProfile::new(agent))
            .await
            .unwrap();
    }
    mailbox.set_captain_alias(P, "Captain").await.unwrap();
    let pool = mailbox.index_pool().unwrap();
    for (pin, pane) in [("Ada", "pane-ada"), ("Bo", "pane-bo")] {
        sqlx::query(
            "INSERT INTO agent_bindings (project_slug, pin, pane_id, name, harness, \
             binding_location, incarnation, skills_injected, updated_ts_us) \
             VALUES (?1, ?2, ?3, ?2, 'claude', 'rex', 1, 0, 0)",
        )
        .bind(P)
        .bind(pin)
        .bind(pane)
        .execute(pool)
        .await
        .unwrap();
    }
    (mailbox, dir)
}

async fn send(mailbox: &Mailbox, from: &str, to: &str, subject: &str, body: &str) {
    mailbox
        .send_message(&SendMessage {
            project_slug: P.into(),
            sender_name: from.into(),
            to: vec![to.into()],
            subject: subject.into(),
            body_md: body.into(),
            ..Default::default()
        })
        .await
        .unwrap();
}

/// Wait until the store's message projection holds a row like `subject`.
async fn landed(mailbox: &Mailbox, subject: &str) {
    for _ in 0..200 {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM messages WHERE subject LIKE ?1")
            .bind(subject)
            .fetch_one(mailbox.index_pool().unwrap())
            .await
            .unwrap();
        if n > 0 {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("no message like {subject:?} reached the store");
}

#[tokio::test]
async fn a_blocked_seat_reaches_the_captain_once_per_episode() {
    let (mailbox, dir) = crew().await;
    let clock = Arc::new(TestClock(AtomicI64::new(mailbox.now_us())));
    let sup = Supervise::new(
        mailbox
            .clone()
            .with_clock(clock.clone())
            .with_plane(Arc::new(BlockedPlane)),
    );

    assert!(sup.tick().await.unwrap().is_empty(), "just blocked");
    clock.0.fetch_add(
        i64::try_from(BLOCKED_AFTER_MS).unwrap() * 1000,
        Ordering::SeqCst,
    );
    let notes = sup.tick().await.unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(
        (notes[0].kind, notes[0].to.as_str()),
        (Kind::Blocked, "Captain")
    );
    assert!(notes[0].subject.contains("Bo"), "{notes:?}");
    assert!(
        sup.tick().await.unwrap().is_empty(),
        "same episode, no second note"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_unanswered_release_request_reaches_the_captain_after_the_window() {
    let (mailbox, dir) = crew().await;
    let granted = mailbox
        .file_reservation_paths(P, "Bo", &["src/a.rs".into()], Some(3600), true, None)
        .await
        .unwrap();
    mailbox
        .request_release(&RequestRelease {
            project_slug: P.into(),
            sender_name: "Ada".into(),
            target_agent: "Bo".into(),
            reservation_id: granted.granted[0].id.clone(),
            ask: ReleaseAsk::Release,
            note: None,
        })
        .await
        .unwrap();
    landed(&mailbox, "[request-release] %").await;
    let clock = Arc::new(TestClock(AtomicI64::new(mailbox.now_us())));
    let sup = Supervise::new(mailbox.clone().with_clock(clock.clone()));

    assert!(
        sup.tick().await.unwrap().is_empty(),
        "inside the tier window"
    );
    let window_us = i64::try_from(REQUEST_RELEASE_TIER_WINDOW_SECS).unwrap() * 1_000_000;
    clock.0.fetch_add(window_us + 1_000_000, Ordering::SeqCst);
    let notes = sup.tick().await.unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(notes[0].kind, Kind::ReleaseLadder);
    assert!(
        notes[0].body.contains("Ada asked Bo to release src/a.rs"),
        "{notes:?}"
    );
    assert!(sup.tick().await.unwrap().is_empty(), "noted once");

    // A restarted serve finds the note already posted.
    landed(&mailbox, "[observe] reservation-ladder %").await;
    let again = Supervise::new(mailbox.clone().with_clock(clock.clone()));
    assert!(
        again.tick().await.unwrap().is_empty(),
        "no second note after a restart"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn an_answered_release_request_is_not_escalated() {
    let (mailbox, dir) = crew().await;
    send(
        &mailbox,
        "Ada",
        "Bo",
        "[request-release] src/b.rs",
        "please",
    )
    .await;
    send(
        &mailbox,
        "Bo",
        "Ada",
        "[request-release-response] agreed",
        "yours",
    )
    .await;
    landed(&mailbox, "[request-release-response]%").await;
    let clock = Arc::new(TestClock(AtomicI64::new(mailbox.now_us())));
    clock.0.fetch_add(
        i64::try_from(REQUEST_RELEASE_TIER_WINDOW_SECS).unwrap() * 2_000_000,
        Ordering::SeqCst,
    );
    let sup = Supervise::new(mailbox.clone().with_clock(clock));
    assert!(sup.tick().await.unwrap().is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_fork_reaches_the_captain_once() {
    let (mailbox, dir) = crew().await;
    send(
        &mailbox,
        "Ada",
        "Bo",
        "[fork] bd-7: fix the flake or hand it over?",
        "context",
    )
    .await;
    landed(&mailbox, "[fork] %").await;
    let sup = Supervise::new(mailbox.clone());
    let notes = sup.tick().await.unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert_eq!(
        (notes[0].kind, notes[0].to.as_str()),
        (Kind::Fork, "Captain")
    );
    assert!(
        notes[0].body.starts_with("fix the flake or hand it over?"),
        "{notes:?}"
    );
    assert!(sup.tick().await.unwrap().is_empty(), "noted once");
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn a_question_for_the_human_reaches_the_captain() {
    let (mailbox, dir) = crew().await;
    mailbox
        .send_message(&SendMessage {
            project_slug: P.into(),
            sender_name: "Ada".into(),
            to: vec!["Bo".into()],
            subject: "ship it?".into(),
            body_md: "may I merge the fix?".into(),
            extra_tags: vec![
                toron_core::nostr::Tag::parse(["corr", "q-1"]).unwrap(),
                toron_core::nostr::Tag::parse(["audience", "human"]).unwrap(),
            ],
            ..Default::default()
        })
        .await
        .unwrap();
    landed(&mailbox, "[human] question q-1").await;
    let to: String =
        sqlx::query_scalar("SELECT to_list FROM messages WHERE subject = '[human] question q-1'")
            .fetch_one(mailbox.index_pool().unwrap())
            .await
            .unwrap();
    let captain = mailbox.comms_npub(P, "Captain").await.unwrap();
    assert_eq!(to, format!(r#"["{captain}"]"#));
    let _ = std::fs::remove_dir_all(dir);
}
