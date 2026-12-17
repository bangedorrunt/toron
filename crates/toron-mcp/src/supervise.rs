// governed-by: ADR-0049
//! toron serve's crew supervision (architecture proposal step 4b). Every
//! [`SUPERVISE_EVERY_MS`] it looks over each project with a bound seat and
//! posts, once per episode, the notes [`toron_core::supervise`] decides:
//! blocked seats, overlapping exclusive leases, unanswered release requests
//! and forks. Notes are operator mail, so the wake decider rings them like any
//! other.
//!
//! Episodes live in memory; a note for a fork or a release request is also
//! skipped when the store already holds it, so a serve restart does not post
//! it twice.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use toron_core::mailbox::Mailbox;
use toron_core::mailbox::messaging::SendMessage;
use toron_core::mailbox::reservations::REQUEST_RELEASE_TIER_WINDOW_SECS;
use toron_core::pane_types::AgentStatus;
use toron_core::supervise::{self, BLOCKED_AFTER_MS, Episodes, Note};

/// How often the serve looks over its crews.
pub const SUPERVISE_EVERY_MS: u64 = 30_000;

/// How far back a fork or a release request is still worth a note.
const LOOKBACK_US: i64 = 24 * 60 * 60 * 1_000_000;

/// A note, its project and, for notes drawn from mail, when the mail was
/// sent.
type Candidate = (String, Note, Option<i64>);

/// The serve's crew supervisor.
pub struct Supervise {
    mailbox: Mailbox,
    episodes: Mutex<Episodes>,
    blocked_since_ms: Mutex<HashMap<(String, String), u64>>,
}

impl Supervise {
    #[must_use]
    pub fn new(mailbox: Mailbox) -> Arc<Self> {
        Arc::new(Self {
            mailbox,
            episodes: Mutex::default(),
            blocked_since_ms: Mutex::default(),
        })
    }

    /// One pass over every project with a bound seat. Returns the notes posted.
    pub async fn tick(&self) -> anyhow::Result<Vec<Note>> {
        let Some(pool) = self.mailbox.index_pool() else {
            return Ok(Vec::new());
        };
        let now_us = self.mailbox.now_us();
        let seats: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT project_slug, pin, pane_id FROM agent_bindings WHERE pane_id != '' \
             ORDER BY project_slug, pin",
        )
        .fetch_all(pool)
        .await?;
        let blocked = self.blocked_seats(&seats, now_us);
        let mut projects: Vec<&str> = seats.iter().map(|(p, _, _)| p.as_str()).collect();
        projects.dedup();

        let mut candidates: Vec<Candidate> = Vec::new();
        for project in projects {
            let leases = self.mailbox.active_reservations(project).await?;
            candidates.extend(
                supervise::conflicts(&leases, now_us)
                    .into_iter()
                    .map(|n| (project.to_owned(), n, None)),
            );
            let Some(captain) = self.mailbox.captain_pin(project).await else {
                continue;
            };
            for (p, pin, ms) in &blocked {
                if p == project && *pin != captain {
                    candidates.push((
                        project.to_owned(),
                        supervise::blocked(&captain, pin, *ms),
                        None,
                    ));
                }
            }
            candidates.extend(self.release_ladder(project, &captain, now_us).await?);
            candidates.extend(self.forks(project, &captain, now_us).await?);
        }

        let mut meta: HashMap<(String, String), (String, Option<i64>)> = HashMap::new();
        let mut notes = Vec::with_capacity(candidates.len());
        for (project, note, at) in candidates {
            meta.insert((note.to.clone(), note.subject.clone()), (project, at));
            notes.push(note);
        }
        let fresh = self
            .episodes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .fresh(notes);
        let mut posted = Vec::new();
        for note in fresh {
            let Some((project, since)) = meta.get(&(note.to.clone(), note.subject.clone())) else {
                continue;
            };
            if let Some(since) = since
                && self.already_posted(project, &note, *since).await?
            {
                continue;
            }
            let send = SendMessage {
                project_slug: project.clone(),
                to: vec![note.to.clone()],
                subject: note.subject.clone(),
                body_md: note.body.clone(),
                importance: Some("high".into()),
                overseer: true,
                ..Default::default()
            };
            match self.mailbox.send_message(&send).await {
                Ok(_) => posted.push(note),
                Err(e) => tracing::warn!("supervise: note to {} not sent: {e:#}", note.to),
            }
        }
        Ok(posted)
    }

    /// Seats whose pane has sat in `blocked` for at least
    /// [`BLOCKED_AFTER_MS`], with how long.
    fn blocked_seats(
        &self,
        seats: &[(String, String, String)],
        now_us: i64,
    ) -> Vec<(String, String, u64)> {
        let now_ms = u64::try_from(now_us / 1000).unwrap_or(0);
        let agents = match self.mailbox.plane().map(|p| p.agent_list()) {
            Some(Ok(agents)) => agents,
            Some(Err(e)) => {
                tracing::debug!("supervise: no agent list from the plane: {e:#}");
                return Vec::new();
            }
            None => return Vec::new(),
        };
        let mut since = self
            .blocked_since_ms
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut out = Vec::new();
        let mut live = HashMap::new();
        for (project, pin, pane) in seats {
            let is_blocked = agents
                .iter()
                .any(|a| a.pane_id == *pane && a.agent_status == AgentStatus::Blocked);
            if !is_blocked {
                continue;
            }
            let key = (project.clone(), pin.clone());
            let first = since.get(&key).copied().unwrap_or(now_ms);
            live.insert(key, first);
            let for_ms = now_ms.saturating_sub(first);
            if for_ms >= BLOCKED_AFTER_MS {
                out.push((project.clone(), pin.clone(), for_ms));
            }
        }
        *since = live;
        out
    }

    /// Release requests older than the tier window that the holder has not
    /// answered.
    async fn release_ladder(
        &self,
        project: &str,
        captain: &str,
        now_us: i64,
    ) -> anyhow::Result<Vec<Candidate>> {
        let Some(pool) = self.mailbox.index_pool() else {
            return Ok(Vec::new());
        };
        let window_us =
            i64::try_from(REQUEST_RELEASE_TIER_WINDOW_SECS).unwrap_or(i64::MAX) * 1_000_000;
        let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
            "SELECT r.sender, \
               COALESCE((SELECT a.name FROM agents a WHERE a.project_slug = r.project_slug \
                   AND r.to_list LIKE '%\"' || a.pubkey || '\"%' LIMIT 1), '?'), \
               r.subject, r.created_ts_us FROM messages r \
             WHERE r.project_slug = ?1 AND r.subject LIKE '[request-release] %' \
               AND r.created_ts_us BETWEEN ?2 AND ?3 \
               AND NOT EXISTS (SELECT 1 FROM messages s WHERE s.project_slug = r.project_slug \
                   AND s.subject LIKE '[request-release-response]%' \
                   AND s.created_ts_us > r.created_ts_us \
                   AND s.to_list LIKE '%\"' || r.sender_pubkey || '\"%') \
             ORDER BY r.created_ts_us",
        )
        .bind(project)
        .bind(now_us - LOOKBACK_US)
        .bind(now_us - window_us)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(requester, holder, subject, at)| {
                let path = supervise::release_subject(&subject)?;
                let age = u64::try_from((now_us - at) / 1_000_000).unwrap_or(0);
                let note = supervise::release_ladder(captain, path, &requester, &holder, age);
                Some((project.to_owned(), note, Some(at)))
            })
            .collect())
    }

    /// Mail that marks a fork, from the last day.
    async fn forks(
        &self,
        project: &str,
        captain: &str,
        now_us: i64,
    ) -> anyhow::Result<Vec<Candidate>> {
        let Some(pool) = self.mailbox.index_pool() else {
            return Ok(Vec::new());
        };
        let rows: Vec<(String, i64)> = sqlx::query_as(
            "SELECT subject, created_ts_us FROM messages \
             WHERE project_slug = ?1 AND subject LIKE '[fork] %' AND created_ts_us >= ?2 \
             ORDER BY created_ts_us",
        )
        .bind(project)
        .bind(now_us - LOOKBACK_US)
        .fetch_all(pool)
        .await?;
        Ok(rows
            .into_iter()
            .filter_map(|(subject, at)| {
                let (bead, question) = supervise::fork_subject(&subject)?;
                Some((
                    project.to_owned(),
                    supervise::fork(captain, bead, question),
                    Some(at),
                ))
            })
            .collect())
    }

    /// The store already holds this note, sent since `since_us`.
    async fn already_posted(
        &self,
        project: &str,
        note: &Note,
        since_us: i64,
    ) -> anyhow::Result<bool> {
        let Some(pool) = self.mailbox.index_pool() else {
            return Ok(false);
        };
        let reader = self.mailbox.comms_npub(project, &note.to).await?;
        let hit: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM messages WHERE project_slug = ?1 AND subject = ?2 \
               AND to_list LIKE ?3 AND created_ts_us >= ?4 LIMIT 1",
        )
        .bind(project)
        .bind(&note.subject)
        .bind(format!("%\"{reader}\"%"))
        .bind(since_us)
        .fetch_optional(pool)
        .await?;
        Ok(hit.is_some())
    }

    /// Look over the crews every [`SUPERVISE_EVERY_MS`] for the life of the
    /// serve.
    pub fn spawn_ticks(self: &Arc<Self>) -> tokio::task::JoinHandle<()> {
        let me = Arc::clone(self);
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_millis(SUPERVISE_EVERY_MS));
            every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                every.tick().await;
                if let Err(e) = me.tick().await {
                    tracing::warn!("supervise tick failed: {e:#}");
                }
            }
        })
    }
}
