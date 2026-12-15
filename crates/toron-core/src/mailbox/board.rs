// governed-by: ADR-0003, ADR-0020
//! `#seq` board/channel facade over Toron's existing bus + SQLite identity
//! store (`D4/R2`). Room-class traffic posts plaintext signed `kind 9` events
//! directly to the bus (zero NIP-17 gift-wrap), while secret-class bodies are
//! refused so callers route them through sealed NIP-17 (`toron mail send`).

use std::time::Duration;

use ::nostr::prelude::Tag;
use serde::{Deserialize, Serialize};

use crate::nostr::event::build_event;
use crate::nostr::kinds::toron_kind;

use super::Mailbox;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BoardRefusal {
    #[error(
        "secret-class traffic ({reason}) is refused on board_post; use sealed NIP-17 mail (`toron mail send`)"
    )]
    SecretClassRequiresSealedMail { reason: &'static str },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardMessage {
    pub seq: u64,
    pub event_id: String,
    pub project: String,
    pub channel: String,
    pub author: String,
    pub body: String,
    pub mentions: Vec<String>,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardReadResult {
    pub project: String,
    pub channel: String,
    pub head_seq: u64,
    pub messages: Vec<BoardMessage>,
}

/// Refuse secret/private/BCC-class traffic on the plaintext `#seq` board.
pub fn classify_board_body(body: &str, sensitivity: Option<&str>) -> Result<(), BoardRefusal> {
    if let Some(level) = sensitivity {
        let lower = level.trim().to_ascii_lowercase();
        if matches!(lower.as_str(), "secret" | "private" | "bcc") {
            return Err(BoardRefusal::SecretClassRequiresSealedMail {
                reason: "sensitivity label",
            });
        }
    }
    const SECRET_MARKERS: &[&str] = &["nsec1", "-----BEGIN ", "Bearer exp_", "sk-ant-", "sk-live-"];
    if SECRET_MARKERS.iter().any(|m| body.contains(m)) {
        return Err(BoardRefusal::SecretClassRequiresSealedMail {
            reason: "secret material in body",
        });
    }
    Ok(())
}

/// The inbox_log stream one `#seq` board channel reads.
pub fn board_stream(project: &str, channel: &str) -> String {
    format!("board:{project}/{channel}")
}

impl Mailbox {
    /// Post a room-class message to the `#seq` board stream, no gift-wrap.
    pub async fn board_post(
        &self,
        project: &str,
        channel: &str,
        author: &str,
        body: &str,
        mentions: &[String],
        sensitivity: Option<&str>,
    ) -> anyhow::Result<BoardMessage> {
        classify_board_body(body, sensitivity)?;
        let canonical = self.canonical_project(project).await;
        let author_keys = self.agent_keys_for_resolved(&canonical, author).await?;
        let mut tags = vec![
            Tag::parse(["t", &canonical]).expect("t tag"),
            Tag::parse(["h", channel]).expect("h tag"),
            Tag::parse(["toron-kind", "board-post"]).expect("toron-kind"),
            Tag::parse(["from", author]).expect("from tag"),
        ];
        for mention in mentions {
            tags.push(Tag::parse(["mention", mention]).expect("mention tag"));
            if let Ok(keys) = self.agent_keys_for_resolved(&canonical, mention).await {
                tags.push(Tag::parse(["p", &keys.public_key().to_hex()]).expect("p tag"));
            }
        }
        let ev = build_event(
            &author_keys,
            toron_kind(9),
            body.to_string(),
            tags,
            self.now_timestamp(),
        )
        .map_err(|e| anyhow::anyhow!("build board_post event: {e}"))?;
        let message = BoardMessage {
            seq: 0,
            event_id: ev.id.to_hex(),
            project: canonical,
            channel: channel.to_string(),
            author: author.to_string(),
            body: body.to_string(),
            mentions: mentions.to_vec(),
            created_at: ev.created_at.as_secs() as i64,
        };
        self.append_board_message(message).await
    }

    /// Append one board row. The store assigns the number inside the same
    /// BEGIN IMMEDIATE transaction as the append, so concurrent posters
    /// serialize and each takes the next stored number.
    async fn append_board_message(
        &self,
        mut message: BoardMessage,
    ) -> anyhow::Result<BoardMessage> {
        let stream = board_stream(&message.project, &message.channel);
        let store = self.inbox_store()?;
        let payload = serde_json::to_value(&message)?;
        let (_, number) = store.append_numbered(&stream, &payload).await?;
        message.seq = number;
        Ok(message)
    }

    /// Read `(project, channel)` board messages after `since_seq`.
    pub async fn board_read(
        &self,
        project: &str,
        channel: &str,
        since_seq: u64,
        limit: usize,
    ) -> anyhow::Result<BoardReadResult> {
        let canonical = self.canonical_project(project).await;
        let stream = board_stream(&canonical, channel);
        let store = self.inbox_store()?;
        let rows = store.read_stream(&stream, None).await?;
        let all: Vec<BoardMessage> = rows
            .iter()
            .map(|(_, payload)| serde_json::from_str::<BoardMessage>(payload))
            .collect::<Result<_, _>>()?;
        let head_seq = all.last().map_or(0, |m| m.seq);
        let messages = all
            .into_iter()
            .filter(|m| m.seq > since_seq)
            .take(limit)
            .collect();
        Ok(BoardReadResult {
            project: canonical,
            channel: channel.to_string(),
            head_seq,
            messages,
        })
    }

    /// Wait up to `timeout_ms` for `#seq > since_seq` on `(project, channel)`.
    pub async fn board_wait(
        &self,
        project: &str,
        channel: &str,
        since_seq: u64,
        mentions_only: bool,
        recipient: Option<&str>,
        timeout_ms: u64,
    ) -> anyhow::Result<BoardReadResult> {
        let canonical = self.canonical_project(project).await;
        let filter_mentions = |mut res: BoardReadResult| -> BoardReadResult {
            if mentions_only && let Some(pin) = recipient {
                res.messages.retain(|m| m.mentions.iter().any(|x| x == pin));
            }
            res
        };

        let initial = filter_mentions(
            self.board_read(&canonical, channel, since_seq, usize::MAX)
                .await?,
        );
        if !initial.messages.is_empty() || timeout_ms == 0 {
            return Ok(initial);
        }

        let deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms.min(60_000));
        loop {
            tokio::time::sleep(Duration::from_millis(25)).await;
            let read = filter_mentions(
                self.board_read(&canonical, channel, since_seq, usize::MAX)
                    .await?,
            );
            if !read.messages.is_empty() || tokio::time::Instant::now() >= deadline {
                return Ok(read);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::in_process::{InProcessBus, InProcessBusConfig};
    use crate::bus::{Filter, SubscriptionEvent};
    use crate::index::schema;
    use ::nostr::prelude::Kind;
    use std::sync::Arc;
    use tempfile::TempDir;

    async fn test_mailbox(dir: &TempDir) -> Mailbox {
        let db_path = dir.path().join("test.sqlite");
        let pool = schema::connect(db_path.to_str().unwrap())
            .await
            .expect("connect");
        schema::migrate(&pool).await.expect("migrate");
        let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
            .await
            .expect("bus");
        let mb = Mailbox::new(
            Arc::new(bus),
            dir.path().to_path_buf(),
            Some(crate::keys::generate()),
        )
        .with_index_pool(pool);
        mb.create_agent_identity(
            "proj",
            &crate::nostr::identity::AgentProfile::new("AmberFalcon"),
        )
        .await
        .expect("create AmberFalcon");
        mb.create_agent_identity(
            "proj",
            &crate::nostr::identity::AgentProfile::new("DustyHollow"),
        )
        .await
        .expect("create DustyHollow");
        mb
    }

    #[test]
    fn board_post_refuses_secret_class_and_routes_to_sealed_mail() {
        assert_eq!(
            classify_board_body("normal room update", Some("secret")),
            Err(BoardRefusal::SecretClassRequiresSealedMail {
                reason: "sensitivity label"
            })
        );
        assert_eq!(
            classify_board_body("here is nsec1abc123", None),
            Err(BoardRefusal::SecretClassRequiresSealedMail {
                reason: "secret material in body"
            })
        );
        assert!(classify_board_body("ready for review", None).is_ok());
    }

    #[tokio::test]
    async fn board_post_and_read_assign_monotonic_seq_without_gift_wrap() {
        let dir = TempDir::new().unwrap();
        let mb = test_mailbox(&dir).await;
        let m1 = mb
            .board_post("proj", "main", "AmberFalcon", "first", &[], None)
            .await
            .unwrap();
        let m2 = mb
            .board_post(
                "proj",
                "main",
                "DustyHollow",
                "second",
                &["AmberFalcon".into()],
                None,
            )
            .await
            .unwrap();
        let m3 = mb
            .board_post("proj", "main", "AmberFalcon", "third", &[], None)
            .await
            .unwrap();
        let mut seqs = vec![m1.seq, m2.seq, m3.seq];
        for i in 4..=10 {
            let m = mb
                .board_post(
                    "proj",
                    "main",
                    "AmberFalcon",
                    &format!("msg-{i}"),
                    &[],
                    None,
                )
                .await
                .unwrap();
            seqs.push(m.seq);
        }
        assert_eq!(seqs, (1..=10).collect::<Vec<_>>());

        let tail = mb.board_read("proj", "main", 8, 10).await.unwrap();
        assert_eq!(tail.head_seq, 10);
        assert_eq!(tail.messages.len(), 2);
        assert_eq!(tail.messages[0].seq, 9);
        assert_eq!(tail.messages[1].seq, 10);

        let wraps = crate::mailbox::collect_replay(&*mb.bus, Filter::new().kinds([Kind::GiftWrap]))
            .await
            .unwrap();
        assert!(wraps.is_empty(), "board_post must not emit kind-1059 wraps");
    }

    #[tokio::test]
    async fn board_wait_returns_immediately_when_unread_exists_and_times_out_bounded() {
        let dir = TempDir::new().unwrap();
        let mb = test_mailbox(&dir).await;
        mb.board_post(
            "proj",
            "main",
            "DustyHollow",
            "ping @AmberFalcon",
            &["AmberFalcon".into()],
            None,
        )
        .await
        .unwrap();
        let hit = mb
            .board_wait("proj", "main", 0, true, Some("AmberFalcon"), 50)
            .await
            .unwrap();
        assert_eq!(hit.messages.len(), 1);
        assert_eq!(hit.messages[0].seq, 1);

        let empty = mb
            .board_wait("proj", "main", 1, false, None, 20)
            .await
            .unwrap();
        assert!(empty.messages.is_empty());
    }

    #[tokio::test]
    async fn two_concurrent_posts_get_distinct_stored_numbers() {
        let dir = TempDir::new().unwrap();
        let mb = test_mailbox(&dir).await;
        let (a, b) = tokio::join!(
            mb.board_post("proj", "main", "AmberFalcon", "first", &[], None),
            mb.board_post("proj", "main", "DustyHollow", "second", &[], None),
        );
        let (a, b) = (a.unwrap(), b.unwrap());
        let mut nums = [a.seq, b.seq];
        nums.sort();
        assert_eq!(nums, [1, 2], "two concurrent posts take two numbers");
        let store = mb.inbox_store().expect("store");
        let rows = store
            .read_stream(&board_stream("proj", "main"), None)
            .await
            .expect("stream");
        let stored: Vec<u64> = rows
            .iter()
            .map(|(_, payload)| {
                serde_json::from_str::<BoardMessage>(payload)
                    .expect("board row")
                    .seq
            })
            .collect();
        assert_eq!(stored, vec![1, 2], "the numbers are stored in the rows");
    }

    #[tokio::test]
    async fn evicting_kind9_events_changes_no_board_number() {
        let dir = TempDir::new().unwrap();
        let mb = test_mailbox(&dir).await;
        let first = mb
            .board_post("proj", "main", "AmberFalcon", "first", &[], None)
            .await
            .unwrap();
        let second = mb
            .board_post("proj", "main", "DustyHollow", "second", &[], None)
            .await
            .unwrap();
        assert_eq!((first.seq, second.seq), (1, 2));
        // The bus cap evicts kind-9 first; the board lives in the log.
        let pool = mb.index_pool().expect("pool").clone();
        sqlx::query("DELETE FROM bus_events")
            .execute(&pool)
            .await
            .expect("evict the bus");
        let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
            .await
            .expect("fresh bus");
        let fresh =
            Mailbox::new(Arc::new(bus), dir.path().to_path_buf(), None).with_index_pool(pool);
        let read = fresh.board_read("proj", "main", 0, 10).await.unwrap();
        assert_eq!(read.head_seq, 2);
        assert_eq!(
            read.messages.iter().map(|m| m.seq).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(read.messages[0].event_id, first.event_id);
        assert_eq!(read.messages[1].event_id, second.event_id);
    }

    #[tokio::test]
    async fn board_wait_returns_on_append_without_a_bus_event() {
        let dir = TempDir::new().unwrap();
        let mb = test_mailbox(&dir).await;
        let waiter = {
            let m = mb.clone();
            tokio::spawn(async move { m.board_wait("proj", "main", 0, false, None, 1000).await })
        };
        mb.board_post("proj", "main", "AmberFalcon", "append", &[], None)
            .await
            .unwrap();
        let got = waiter.await.expect("join").expect("wait");
        assert_eq!(got.messages.len(), 1);
        assert_eq!(got.messages[0].seq, 1);
        let mut sub = mb
            .bus()
            .subscribe_trusted(Filter::new().kinds([toron_kind(9)]))
            .await
            .unwrap();
        let mut events = Vec::new();
        while let Some(SubscriptionEvent::Event(ev)) = sub.next().await {
            events.push(ev);
        }
        assert!(
            events.iter().all(|ev| {
                ev.tags.iter().all(|t| {
                    t.as_slice().first().map(String::as_str) != Some("toron-kind")
                        || t.as_slice().get(1).map(String::as_str) != Some("board-post")
                })
            }),
            "a board post is not a kind-9 bus event"
        );
    }

    /// bd-board-post-race-61qr9: sixteen posters race for the stream number.
    /// Every post must land with a distinct number 1..=16 and no conflict.
    #[tokio::test(flavor = "multi_thread", worker_threads = 8)]
    async fn sixteen_concurrent_posts_take_numbers_one_to_sixteen() {
        let dir = TempDir::new().unwrap();
        let mb = test_mailbox(&dir).await;
        let mut tasks = Vec::new();
        for i in 0..16 {
            let m = mb.clone();
            tasks.push(tokio::spawn(async move {
                m.board_post(
                    "proj",
                    "main",
                    "AmberFalcon",
                    &format!("msg-{i}"),
                    &[],
                    None,
                )
                .await
            }));
        }
        let mut nums = Vec::new();
        for task in tasks {
            nums.push(task.await.expect("join").expect("board post").seq);
        }
        nums.sort_unstable();
        assert_eq!(nums, (1..=16).collect::<Vec<_>>());
        let read = mb.board_read("proj", "main", 0, 100).await.unwrap();
        assert_eq!(read.head_seq, 16);
        assert_eq!(read.messages.len(), 16);
    }
}
