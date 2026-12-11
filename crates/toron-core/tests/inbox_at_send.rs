//! bd-mail-log-at-send-i6reu (R1): send writes the local recipient's inbox
//! log before publishing, keyed by the rumor id; the backfill counter stays
//! zero for mail that never needed a copy-on-read.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use toron_core::bus::Bus;
use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
use toron_core::inbox::{INBOX_STREAM, InboxStore};
use toron_core::index::schema;
use toron_core::mailbox::{Mailbox, SendMessage};
use toron_core::nostr::identity::AgentProfile;
use toron_core::nostr::{Event, Filter, Kind, Tag, Timestamp};

const PASSPHRASE: &str = "inbox-at-send-pass";

struct FlakyBus {
    inner: InProcessBus,
    fail: AtomicBool,
    stored: AtomicUsize,
}

#[async_trait::async_trait]
impl Bus for FlakyBus {
    async fn publish(
        &self,
        event: Event,
    ) -> Result<toron_core::bus::PublishOk, toron_core::bus::BusError> {
        if self.fail.load(Ordering::SeqCst) {
            return Err(toron_core::bus::BusError::Transport(
                "injected publish failure".into(),
            ));
        }
        let is_wrap = event.kind == Kind::GiftWrap;
        let ok = self.inner.publish(event).await?;
        if ok.stored && is_wrap {
            self.stored.fetch_add(1, Ordering::SeqCst);
        }
        Ok(ok)
    }

    async fn subscribe(
        &self,
        filter: Filter,
    ) -> Result<toron_core::bus::Subscription, toron_core::bus::BusError> {
        self.inner.subscribe(filter).await
    }

    async fn subscribe_trusted(
        &self,
        filter: Filter,
    ) -> Result<toron_core::bus::Subscription, toron_core::bus::BusError> {
        self.inner.subscribe_trusted(filter).await
    }

    async fn health(&self) -> Result<toron_core::bus::Health, toron_core::bus::BusError> {
        self.inner.health().await
    }
}

async fn flaky_mailbox(tag: &str) -> (Mailbox, Arc<FlakyBus>, InboxStore) {
    let db = std::env::temp_dir().join(format!(
        "toron-inbox-at-send-{tag}-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let pool = schema::connect(db.to_str().expect("utf8 path"))
        .await
        .expect("connect");
    schema::migrate(&pool).await.expect("migrate");
    let inner = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
        .await
        .expect("bus");
    let bus = Arc::new(FlakyBus {
        inner,
        fail: AtomicBool::new(false),
        stored: AtomicUsize::new(0),
    });
    let data_dir = std::env::temp_dir().join(format!(
        "toron-inbox-at-send-data-{tag}-{}",
        uuid::Uuid::new_v4()
    ));
    let mailbox = Mailbox::new(bus.clone(), data_dir, Some(toron_core::keys::generate()))
        .with_agent_passphrase(PASSPHRASE)
        .with_index_pool(pool);
    let store = mailbox.inbox_store().expect("store");
    (mailbox, bus, store)
}

fn profile(name: &str) -> AgentProfile {
    AgentProfile {
        name: name.into(),
        program: Some("opencode".into()),
        model: None,
        persona: None,
        task_description: None,
    }
}

async fn register(mailbox: &Mailbox, project: &str, name: &str) -> (String, String) {
    let agent = mailbox
        .register_agent(project, &profile(name))
        .await
        .expect("register agent");
    (agent.key_path.clone(), agent.npub.clone())
}

fn send_args(project: &str, sender: &str, to: &[&str]) -> SendMessage {
    SendMessage {
        project_slug: project.into(),
        sender_name: sender.into(),
        to: to.iter().map(ToString::to_string).collect(),
        subject: "R1".into(),
        body_md: "the log is written at send".into(),
        ..Default::default()
    }
}

async fn log_rows(store: &InboxStore, recipient: &str) -> usize {
    store
        .read_stream(INBOX_STREAM, None)
        .await
        .expect("read log")
        .into_iter()
        .filter(|(_, payload)| payload.contains(recipient))
        .count()
}

#[tokio::test]
async fn inbox_at_send_writes_the_local_row_before_a_failed_publish() {
    let (mailbox, bus, store) = flaky_mailbox("before-publish").await;
    mailbox.ensure_project("demo").await.expect("ensure");
    register(&mailbox, "demo", "GreenCastle").await;
    let (_key, npub) = register(&mailbox, "demo", "BlueLake").await;
    bus.fail.store(true, Ordering::SeqCst);
    let res = mailbox
        .send_message(&send_args("demo", "GreenCastle", &["BlueLake"]))
        .await
        .expect("a publish failure is reported, not a send error");
    assert!(res.deliveries.is_empty(), "the publish failed");
    assert_eq!(
        log_rows(&store, &npub).await,
        1,
        "the local row landed before the publish"
    );
}

#[tokio::test]
async fn inbox_at_send_retry_after_append_appends_nothing_and_publishes_once() {
    let (mailbox, bus, store) = flaky_mailbox("retry").await;
    mailbox.ensure_project("demo").await.expect("ensure");
    register(&mailbox, "demo", "GreenCastle").await;
    let (_key, npub) = register(&mailbox, "demo", "BlueLake").await;
    let mut args = send_args("demo", "GreenCastle", &["BlueLake"]);
    args.extra_tags = vec![Tag::parse(["corr", "r1-retry"]).expect("corr")];
    bus.fail.store(true, Ordering::SeqCst);
    mailbox.send_message(&args).await.expect("first send");
    assert_eq!(log_rows(&store, &npub).await, 1, "appended before publish");
    bus.fail.store(false, Ordering::SeqCst);
    let retry = mailbox.send_message(&args).await.expect("retry send");
    assert_eq!(
        log_rows(&store, &npub).await,
        1,
        "the retry appended nothing"
    );
    assert_eq!(
        retry.deliveries.len(),
        1,
        "the retry published the mail once"
    );
}

#[tokio::test]
async fn inbox_at_send_remote_recipient_gets_no_local_row() {
    let (mailbox, _bus, store) = flaky_mailbox("remote").await;
    mailbox.ensure_project("demo").await.expect("ensure");
    register(&mailbox, "demo", "GreenCastle").await;
    let (key_path, npub) = register(&mailbox, "demo", "AmberCove").await;
    std::fs::remove_file(key_path).expect("drop the local key");
    mailbox
        .send_message(&send_args("demo", "GreenCastle", &["AmberCove"]))
        .await
        .expect("remote send");
    assert_eq!(
        log_rows(&store, &npub).await,
        0,
        "a remote recipient has no local row"
    );
}

#[tokio::test]
async fn inbox_at_send_backfill_counter_stays_zero_for_new_mail() {
    let (mailbox, _bus, store) = flaky_mailbox("backfill").await;
    mailbox.ensure_project("demo").await.expect("ensure");
    register(&mailbox, "demo", "GreenCastle").await;
    let (_key, npub) = register(&mailbox, "demo", "BlueLake").await;
    mailbox
        .send_message(&send_args("demo", "GreenCastle", &["BlueLake"]))
        .await
        .expect("send");
    assert_eq!(
        store.backfill_rows().await.expect("counter"),
        0,
        "mail sent at send-time is not a backfill"
    );

    let sender_keys = toron_core::keys::generate();
    let reader = toron_core::nostr::PublicKey::from_hex(&npub).expect("reader npub");
    let rumor = toron_core::nostr::gift_wrap::build_rumor(
        sender_keys.public_key(),
        Timestamp::now(),
        Kind::PrivateDirectMessage,
        vec![Tag::parse(["p", &npub]).expect("p")],
        "old bus-only mail",
    );
    let wrap = toron_core::nostr::gift_wrap::gift_wrap(&sender_keys, &reader, rumor).expect("wrap");
    assert!(mailbox.bus().publish(wrap).await.expect("publish").stored);
    let added = mailbox
        .ingest_delivered_mail("demo", "BlueLake", &store)
        .await
        .expect("ingest");
    assert_eq!(added, 1, "only the old mail is copied");
    assert_eq!(
        store.backfill_rows().await.expect("counter"),
        1,
        "the backfill counter rises for old mail"
    );
}
