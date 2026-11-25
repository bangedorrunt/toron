// governed-by: ADR-0003
#![forbid(unsafe_code)]

//! Build-slots cluster (bd-led.5.9): acquire_build_slot, renew_build_slot,
//! release_build_slot — the tool layer over oc-b's `index::slots` core.
//!
//! Wire (ADR-0003): kind-30032 addressable; `d`=`project:slot`; NIP-40
//! `expiration`=TTL; dual-emit scoping (`#t` + NIP-32 — kind-30032 is not
//! metadata-hiding). The functional core (conflict rules, TTL expiry,
//! release/revoke transitions) lives in `index::slots`; this module resolves
//! agent keys, publishes the signed events, and mirrors into the projection.

use crate::nostr::{Tag, Timestamp};

use crate::bus::scoping::with_project_scoping;
use crate::index::slots;
use crate::mailbox::Mailbox;
use crate::nostr::event::build_event;
use crate::nostr::kinds::{BUILD_SLOT, toron_kind};

/// Acquire result (parity shape).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AcquireBuildSlotResult {
    pub granted: Vec<slots::GrantedSlot>,
    pub conflicts: Vec<slots::SlotConflict>,
}

impl Mailbox {
    /// `acquire_build_slot`: acquire an advisory slot lease, optionally
    /// exclusive. G3 decide-first: the projection decides atomically via
    /// `try_acquire` BEFORE anything is published, so a loser never leaves
    /// an orphan lease event on the bus. A publish failure after a win is
    /// compensated (projection released) — never a phantom grant, never a
    /// phantom event. Exclusive serializes (conflicts with any holder);
    /// shared conflicts only with an exclusive holder. Own lease never
    /// conflicts.
    pub async fn acquire_build_slot(
        &self,
        project_slug: &str,
        agent_name: &str,
        slot: &str,
        ttl_secs: Option<u64>,
        exclusive: bool,
    ) -> anyhow::Result<AcquireBuildSlotResult> {
        let agent_keys = self.agent_keys_for(project_slug, agent_name)?;
        let npub = agent_keys.public_key().to_hex();

        let pool = self.index_pool_required()?;

        let d = format!("{project_slug}:{slot}");
        let now_us = self.now_us();
        let created = crate::index::writer::timestamp_from_us(now_us);
        let ttl_secs = ttl_secs.unwrap_or(crate::bus::DEFAULT_ENVELOPE_TTL_SECS);
        let expires = created.as_secs() + ttl_secs;
        let base = vec![
            Tag::parse(["d", &d]).expect("d"),
            Tag::expiration(Timestamp::from(expires)),
        ];
        let tags = with_project_scoping(toron_kind(BUILD_SLOT), base, Some(project_slug));
        let event = build_event(
            &agent_keys,
            toron_kind(BUILD_SLOT),
            format!(r#"{{"exclusive":{exclusive}}}"#),
            tags,
            created,
        )?;

        let decision = slots::try_acquire(
            pool,
            &slots::SlotLease {
                project_slug: project_slug.to_string(),
                slot: slot.to_string(),
                agent_name: agent_name.to_string(),
                agent_pubkey: npub,
                exclusive,
                event_id: event.id.to_hex(),
                expires_ts_us: Some(expires as i64 * 1_000_000),
            },
            now_us,
        )
        .await?;
        if !decision.conflicts.is_empty() {
            return Ok(AcquireBuildSlotResult {
                granted: Vec::new(),
                conflicts: vec![slots::SlotConflict {
                    slot: slot.to_string(),
                    holders: decision.conflicts[0].holders.clone(),
                }],
            });
        }

        let ok = self.bus.publish(event.clone()).await?;
        if !ok.stored {
            let _ =
                slots::release_slot(pool, project_slug, slot, &agent_keys.public_key().to_hex())
                    .await;
            anyhow::bail!("build-slot event rejected by bus");
        }

        let extend = ttl_secs.min(3600);
        if let Err(e) = self
            .renew_file_reservations(project_slug, agent_name, &[], extend)
            .await
        {
            eprintln!("toron: warn: slot acquire could not renew file reservations: {e:#}");
        }

        Ok(AcquireBuildSlotResult {
            granted: vec![slots::GrantedSlot {
                slot: slot.to_string(),
                exclusive,
                expires_ts_us: Some(expires as i64 * 1_000_000),
            }],
            conflicts: Vec::new(),
        })
    }

    /// `renew_build_slot`: extend an active lease's TTL. No-op if missing.
    pub async fn renew_build_slot(
        &self,
        project_slug: &str,
        agent_name: &str,
        slot: &str,
        extend_secs: u64,
    ) -> anyhow::Result<Option<slots::BuildSlot>> {
        let agent_keys = self.agent_keys_for(project_slug, agent_name)?;
        let npub = agent_keys.public_key().to_hex();
        let pool = self.index_pool_required()?;

        // (parity bug bd-XXX: reported under-extension to ~10s).
        let now_us = self.now_us();
        let existing = active_slot(pool, project_slug, slot, &npub, now_us).await;
        let base_abs_us = existing
            .as_ref()
            .and_then(|s| s.expires_ts_us)
            .unwrap_or(now_us);
        let exclusive = existing.as_ref().is_none_or(|s| s.exclusive);
        let new_expiry = base_abs_us.saturating_add(extend_secs as i64 * 1_000_000);
        let renewed = slots::renew_slot(pool, project_slug, slot, &npub, new_expiry).await?;
        if !renewed {
            return Ok(None);
        }

        let d = format!("{project_slug}:{slot}");
        let created = crate::index::writer::timestamp_from_us(now_us);
        let expires_secs = (new_expiry / 1_000_000) as u64;
        let base = vec![
            Tag::parse(["d", &d]).expect("d"),
            Tag::expiration(Timestamp::from(expires_secs)),
        ];
        let tags = with_project_scoping(toron_kind(BUILD_SLOT), base, Some(project_slug));
        let event = build_event(
            &agent_keys,
            toron_kind(BUILD_SLOT),
            serde_json::json!({ "exclusive": exclusive }).to_string(),
            tags,
            created,
        )?;
        self.bus.publish(event.clone()).await?;

        Ok(active_slot(pool, project_slug, slot, &npub, now_us).await)
    }

    /// `release_build_slot`: mark an active lease released (non-destructive).
    pub async fn release_build_slot(
        &self,
        project_slug: &str,
        agent_name: &str,
        slot: &str,
    ) -> anyhow::Result<bool> {
        let agent_keys = self.agent_keys_for(project_slug, agent_name)?;
        let npub = agent_keys.public_key().to_hex();
        let pool = self.index_pool_required()?;

        let released = slots::release_slot(pool, project_slug, slot, &npub).await?;
        if released {
            let d = format!("{project_slug}:{slot}");
            let base = vec![
                Tag::parse(["d", &d]).expect("d"),
                Tag::parse(["status", "released"]).expect("status"),
            ];
            let tags = with_project_scoping(toron_kind(BUILD_SLOT), base, Some(project_slug));
            let event = build_event(
                &agent_keys,
                toron_kind(BUILD_SLOT),
                r#"{"status":"released"}"#,
                tags,
                self.now_timestamp(),
            )?;
            self.bus.publish(event.clone()).await?;
        }
        Ok(released)
    }
}

/// Fetch the caller's own active slot from the projection. Shared slots have
/// one row per holder, so renewing must never pick a peer's expiry.
async fn active_slot(
    pool: &sqlx::SqlitePool,
    project_slug: &str,
    slot: &str,
    agent_pubkey: &str,
    now_us: i64,
) -> Option<slots::BuildSlot> {
    slots::active_slots(pool, project_slug, now_us)
        .await
        .ok()?
        .into_iter()
        .find(|s| s.slot == slot && s.agent_pubkey == agent_pubkey)
}

#[cfg(test)]
mod tests {
    use crate::bus::in_process::{InProcessBus, InProcessBusConfig};
    use crate::index::schema;
    use crate::mailbox::Mailbox;
    use std::sync::Arc;

    const PASSPHRASE: &str = "slots-test-pass";

    async fn test_mailbox(tag: &str) -> (Mailbox, std::path::PathBuf, std::path::PathBuf) {
        let db_path = std::env::temp_dir().join(format!(
            "toron-slots-mb-{tag}-{}.sqlite",
            uuid::Uuid::new_v4()
        ));
        let pool = schema::connect(db_path.to_str().unwrap())
            .await
            .expect("connect");
        schema::migrate(&pool).await.expect("migrate");
        let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
            .await
            .expect("bus");
        let data_dir = std::env::temp_dir().join(format!(
            "toron-slots-mb-data-{tag}-{}",
            uuid::Uuid::new_v4()
        ));
        let operator = crate::keys::generate();
        let mailbox = Mailbox::new(Arc::new(bus), data_dir.clone(), Some(operator))
            .with_agent_passphrase(PASSPHRASE)
            .with_index_pool(pool);
        (mailbox, db_path, data_dir)
    }

    async fn register(mailbox: &Mailbox, name: &str) {
        mailbox
            .register_agent("demo", &crate::nostr::identity::AgentProfile::new(name))
            .await
            .expect("register");
    }

    #[tokio::test]
    async fn exclusive_acquire_serializes_and_conflicts() {
        let (mailbox, db_path, data_dir) = test_mailbox("excl").await;
        register(&mailbox, "BlueLake").await;
        register(&mailbox, "RoseDune").await;

        let a = mailbox
            .acquire_build_slot("demo", "BlueLake", "ci", Some(3600), true)
            .await
            .expect("acquire a");
        assert_eq!(a.granted.len(), 1);
        assert_eq!(a.granted[0].slot, "ci");
        assert!(a.conflicts.is_empty());

        let b = mailbox
            .acquire_build_slot("demo", "RoseDune", "ci", Some(3600), true)
            .await
            .expect("acquire b");
        assert!(b.granted.is_empty());
        assert_eq!(b.conflicts.len(), 1);
        assert_eq!(b.conflicts[0].slot, "ci");
        assert!(!b.conflicts[0].holders.is_empty(), "holder identified");

        let a2 = mailbox
            .acquire_build_slot("demo", "BlueLake", "ci", Some(3600), true)
            .await
            .expect("re-acquire a");
        assert_eq!(a2.granted.len(), 1, "own lease never conflicts");

        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    /// bd-2dox: a build-slot acquire renews the holder's active file
    /// reservations — a 4+ min cargo run outlives a short reservation TTL,
    /// and the strict pre-commit guard then no longer sees the files as
    /// own-covered when the commit lands after the build.
    #[tokio::test]
    async fn slot_acquire_renews_holders_file_reservations() {
        let (mailbox, db_path, data_dir) = test_mailbox("renewres").await;
        register(&mailbox, "BlueLake").await;

        let held = mailbox
            .file_reservation_paths(
                "demo",
                "BlueLake",
                &["src/**".to_string()],
                Some(60),
                true,
                None,
            )
            .await
            .expect("reserve");
        assert_eq!(held.granted.len(), 1);
        let before = held.granted[0].expires_ts_us.expect("expiry");

        let slot = mailbox
            .acquire_build_slot("demo", "BlueLake", "cargo", Some(3600), true)
            .await
            .expect("acquire slot");
        assert_eq!(slot.granted.len(), 1, "slot granted");

        let after = mailbox
            .active_reservations_all_aliases("demo")
            .await
            .expect("active")
            .into_iter()
            .find(|r| r.path_pattern == "src/**")
            .expect("lease still active");
        let after_exp = after.expires_ts_us.expect("extended expiry");
        assert!(
            after_exp > before + 300_000_000,
            "reservation renewed by the slot acquire: before={before} after={after_exp}"
        );

        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    #[tokio::test]
    async fn renew_and_release_lifecycle() {
        let (mailbox, db_path, data_dir) = test_mailbox("lifecycle").await;
        register(&mailbox, "BlueLake").await;

        mailbox
            .acquire_build_slot("demo", "BlueLake", "ci", Some(3600), true)
            .await
            .expect("acquire");

        let renewed = mailbox
            .renew_build_slot("demo", "BlueLake", "ci", 7200)
            .await
            .expect("renew");
        assert!(renewed.is_some(), "renew extends active lease");

        let released = mailbox
            .release_build_slot("demo", "BlueLake", "ci")
            .await
            .expect("release");
        assert!(released, "release marks lease released");

        register(&mailbox, "RoseDune").await;
        let b = mailbox
            .acquire_build_slot("demo", "RoseDune", "ci", Some(3600), true)
            .await
            .expect("acquire after release");
        assert_eq!(b.granted.len(), 1, "freed slot acquirable");

        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    #[tokio::test]
    async fn renew_extends_from_absolute_expiry_not_now() {
        // Regression pin (parity bug bd-XXX): renewal must extend the OLD
        let (mailbox, db_path, data_dir) = test_mailbox("renew-abs").await;
        register(&mailbox, "BlueLake").await;

        let acq = mailbox
            .acquire_build_slot("demo", "BlueLake", "ci", Some(3600), true)
            .await
            .expect("acquire");
        let old_expiry_us = acq.granted[0]
            .expires_ts_us
            .expect("acquired lease has expiry");

        let renewed = mailbox
            .renew_build_slot("demo", "BlueLake", "ci", 7200)
            .await
            .expect("renew");
        let renewed = renewed.expect("renew extends active lease");
        let expected_us = old_expiry_us + 7_200_000_000;
        assert_eq!(
            renewed.expires_ts_us,
            Some(expected_us),
            "renewed expiry must be OLD absolute expiry + extend, not now+extend (bd-XXX regression); old={old_expiry_us} got={:?}",
            renewed.expires_ts_us,
        );

        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    /// bd-build-slots-shared: shared holders coexist as separate rows, and a
    /// renewal stays shared — it extends the caller's own expiry and never
    /// publishes the old hardcoded `exclusive:true`.
    #[tokio::test]
    async fn shared_holders_coexist_and_renewal_stays_shared() {
        let (mailbox, db_path, data_dir) = test_mailbox("shared-renew").await;
        register(&mailbox, "BlueLake").await;
        register(&mailbox, "RoseDune").await;

        let a = mailbox
            .acquire_build_slot("demo", "BlueLake", "sh", Some(3600), false)
            .await
            .expect("acquire a");
        assert_eq!(a.granted.len(), 1);
        let b = mailbox
            .acquire_build_slot("demo", "RoseDune", "sh", Some(3600), false)
            .await
            .expect("acquire b");
        assert_eq!(b.granted.len(), 1, "shared coexists");
        assert!(b.conflicts.is_empty(), "shared never conflicts: {b:?}");

        let pool = mailbox.index_pool().expect("pool").clone();
        let holders: Vec<String> = sqlx::query_scalar(
            "SELECT agent_name FROM build_slots \
             WHERE project_slug = 'demo' AND slot = 'sh' AND status = 'active' \
             ORDER BY agent_name",
        )
        .fetch_all(&pool)
        .await
        .expect("holders");
        assert_eq!(
            holders,
            vec!["BlueLake".to_string(), "RoseDune".to_string()],
            "both shared holders keep a row"
        );

        // Give the peer a deliberately different expiry: renewing RoseDune
        // must extend HER row, not the first active row for the slot.
        sqlx::query(
            "UPDATE build_slots SET expires_ts_us = 1 \
             WHERE project_slug = 'demo' AND slot = 'sh' AND agent_name = 'BlueLake'",
        )
        .execute(&pool)
        .await
        .expect("peer expiry");
        let rose_before: i64 = sqlx::query_scalar(
            "SELECT expires_ts_us FROM build_slots \
             WHERE project_slug = 'demo' AND slot = 'sh' AND agent_name = 'RoseDune'",
        )
        .fetch_one(&pool)
        .await
        .expect("rose expiry");

        let renewed = mailbox
            .renew_build_slot("demo", "RoseDune", "sh", 60)
            .await
            .expect("renew")
            .expect("active shared lease renews");
        assert!(!renewed.exclusive, "renewal stays shared");
        assert_eq!(
            renewed.expires_ts_us,
            Some(rose_before + 60_000_000),
            "renewal extends the caller's own row"
        );

        let exclusive_true: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM bus_events \
             WHERE kind = 30032 AND raw_json LIKE '%\"exclusive\":true%'",
        )
        .fetch_one(&pool)
        .await
        .expect("event scan");
        assert_eq!(exclusive_true, 0, "a shared slot never publishes exclusive");
        let published: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM bus_events WHERE kind = 30032")
                .fetch_one(&pool)
                .await
                .expect("event count");
        assert!(
            published >= 2,
            "each holder's latest addressable slot event is stored: {published}"
        );

        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    #[tokio::test]
    async fn renew_missing_slot_is_noop() {
        let (mailbox, db_path, data_dir) = test_mailbox("noop").await;
        register(&mailbox, "BlueLake").await;
        let renewed = mailbox
            .renew_build_slot("demo", "BlueLake", "nonexistent", 7200)
            .await
            .expect("renew missing");
        assert!(renewed.is_none(), "renew missing slot is a no-op");
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }
}
