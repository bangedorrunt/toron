// governed-by: ADR-0033
//! Judgment bridge (bd-ncpt): ask flywheel's judgment math as a child process,
//! journal the typed `JudgmentEffect`, return answers + effect.
//!
//! Boundary discipline: toron never duplicates flywheel's validation math —
//! it shells out to `flywheel judgment-ask` (contract posted to crew A in
//! test-channel), validates the echoed `effect_key`/`pack_id` (corr authority:
//! a mismatched echo is a loud error, never an accepted answer), coerces
//! non-finite confidence to 0 (mirroring flywheel `fin`), and journals one
//! row per `effect_key` (idempotent replay: a recorded key returns the stored
//! row without re-invoking). No index pool → loud error, never silent.

use std::path::PathBuf;
use std::sync::Arc;

mod fold;

pub use fold::{
    CLAIM_MODEL_ID, Effect, FakeJudge, FakeStep, JUDGMENT_CLAIM_STALE_SECS,
    JUDGMENT_DEFAULT_TIMEOUT_SECS, JUDGMENT_MAX_STATE_BYTES, JUDGMENT_MAX_TIMEOUT_SECS,
    JudgeEffect, JudgeError, JudgeModel, JudgeMsg, JudgeRoute, JudgmentEffectRecord,
    JudgmentOutcome, Pack, PackQuestion, RouteDecision, WakeGate, WakeScores, check_judgment_args,
    decide_wake_gate, find_pack, is_claim_record, judgment_argv, machine_config, offline_answer,
    pack_registry, parse_judgment_stdout, record_from_value, replay_check, route_outcome,
    route_triage_decision, state_hash, tick,
};

/// Resolve the flywheel binary: `$FLYWHEEL_BIN`, else `flywheel` on PATH.
pub fn flywheel_bin() -> PathBuf {
    std::env::var("FLYWHEEL_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("flywheel"))
}

/// Insert-or-keep one judgment row (effect_key PK: races keep the first row).
pub async fn journal_insert(
    pool: &sqlx::SqlitePool,
    project: &str,
    record: &JudgmentEffectRecord,
    now_us: i64,
) -> anyhow::Result<()> {
    let answers_json = serde_json::to_string(&record.answers)?;
    let effect_json = serde_json::to_string(record)?;
    sqlx::query(
        "INSERT OR IGNORE INTO judgment_effects \
         (effect_key, project, pack_id, pack_version, model_id, confidence, \
          escalated, fallback_flag, answers_json, effect_json, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )
    .bind(&record.effect_key)
    .bind(project)
    .bind(&record.pack_id)
    .bind(i64::from(record.pack_version))
    .bind(&record.model_id)
    .bind(record.confidence)
    .bind(i64::from(record.escalated))
    .bind(i64::from(record.fallback_flag))
    .bind(answers_json)
    .bind(effect_json)
    .bind(now_us)
    .execute(pool)
    .await?;
    Ok(())
}

/// Read-your-write: the stored row for an effect_key, if any.
pub async fn journal_get(
    pool: &sqlx::SqlitePool,
    effect_key: &str,
) -> anyhow::Result<Option<JudgmentEffectRecord>> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT effect_json FROM judgment_effects WHERE effect_key = ?1")
            .bind(effect_key)
            .fetch_optional(pool)
            .await?;
    row.map(|(s,)| {
        serde_json::from_str(&s)
            .map_err(|e| anyhow::anyhow!("stored judgment row for `{effect_key}` is corrupt ({e})"))
    })
    .transpose()
}

impl super::Mailbox {
    /// Host-owned judgment kernel model (bd-uhkr): every clone shares one
    /// instance, so duplicate keys dedupe across callers (never per-call new).
    pub const fn judge_model(&self) -> &Arc<parking_lot::Mutex<JudgeModel>> {
        &self.judge_model
    }

    /// `ask_judgment`: idempotent replay → claim → child `flywheel judgment-ask` under
    /// a timeout → validate → journal → return. Loud typed errors at every
    /// stage (binary missing, timeout, non-zero, bad JSON, key mismatch).
    pub async fn ask_judgment(
        &self,
        project_slug: &str,
        effect_key: &str,
        pack_id: &str,
        state: &serde_json::Value,
        transport: &str,
        timeout_secs: Option<u64>,
    ) -> anyhow::Result<JudgmentOutcome> {
        let (state_json, timeout) =
            check_judgment_args(effect_key, pack_id, state, transport, timeout_secs)?;
        let pool = self.index_pool.as_ref().ok_or_else(|| {
            anyhow::anyhow!(
                "ask_judgment journal unavailable (no index open) — \
                 refusing rather than returning an unjournaled answer"
            )
        })?;
        let expected_version = find_pack(pack_id).map(|p| p.version);
        let expected_hash = state_hash(state);
        if let Some(record) =
            journal_get_final_for(pool, effect_key, expected_version, &expected_hash).await?
        {
            return Ok(JudgmentOutcome {
                record,
                replayed: true,
            });
        }
        if !claim_judgment(
            pool,
            project_slug,
            effect_key,
            pack_id,
            expected_version,
            self.now_us(),
        )
        .await?
        {
            if let Some(record) =
                journal_get_final_for(pool, effect_key, expected_version, &expected_hash).await?
            {
                return Ok(JudgmentOutcome {
                    record,
                    replayed: true,
                });
            }
            anyhow::bail!(
                "ask_judgment `{effect_key}` inflight under another caller (claim-before-invoke dedup) — retry after it settles, never spawn twice"
            );
        }
        if transport == "offline"
            && let Some(pack) = find_pack(pack_id)
        {
            let record = offline_answer(effect_key, &pack, state);
            if !journal_settle(pool, project_slug, &record, self.now_us()).await? {
                let record =
                    journal_get_final_for(pool, effect_key, expected_version, &expected_hash)
                        .await?
                        .unwrap_or(record);
                return Ok(JudgmentOutcome {
                    record,
                    replayed: true,
                });
            }
            return Ok(JudgmentOutcome {
                record,
                replayed: false,
            });
        }
        let bin = flywheel_bin();
        let argv = judgment_argv(effect_key, pack_id, &state_json, transport);
        let mut cmd = tokio::process::Command::new(&bin);
        cmd.kill_on_drop(true);
        let child = cmd
            .args(&argv)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| {
                anyhow::anyhow!(
                    "ask_judgment cannot run `{}` ({e}): install flywheel \
                     (mbx +nightly-aarch64-apple-darwin install --path . --force) \
                     or set FLYWHEEL_BIN",
                    bin.display()
                )
            })?;
        let out = tokio::time::timeout(
            std::time::Duration::from_secs(timeout),
            child.wait_with_output(),
        )
        .await
        .map_err(|_| {
            anyhow::anyhow!(
                "ask_judgment timed out after {timeout}s (effect_key `{effect_key}`, child killed): \
                 raise timeout_seconds (max {JUDGMENT_MAX_TIMEOUT_SECS}) or shrink state"
            )
        })?
        .map_err(|e| anyhow::anyhow!("ask_judgment child I/O failed ({e})"))?;
        if !out.status.success() {
            anyhow::bail!(
                "ask_judgment child exited {}: {}",
                out.status,
                fold::stdout_tail(&String::from_utf8_lossy(&out.stderr))
            );
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut record = parse_judgment_stdout(effect_key, pack_id, &stdout)?;
        record.state_hash = state_hash(state);
        if !journal_settle(pool, project_slug, &record, self.now_us()).await? {
            let record = journal_get_final_for(pool, effect_key, expected_version, &expected_hash)
                .await?
                .unwrap_or(record);
            return Ok(JudgmentOutcome {
                record,
                replayed: true,
            });
        }
        Ok(JudgmentOutcome {
            record,
            replayed: false,
        })
    }

    /// Production seam (bd-sd9j): tick → journal → interpret → route for
    /// wake priority. Builds the deferred `Effect::Judge`, runs it through
    /// `ask_judgment` (journal-before-ask inside), then applies code-owned
    /// confidence routing plus the wake-gate composite. Returns the gate,
    /// the route, and the journaled outcome (proof).
    pub async fn judge_wake_priority(
        &self,
        project_slug: &str,
        effect_key: &str,
        scores: WakeScores,
        transport: &str,
        timeout_secs: Option<u64>,
    ) -> anyhow::Result<(WakeGate, JudgeRoute, JudgmentOutcome)> {
        let state = serde_json::json!({
            "urgency": scores.urgency,
            "actionability": scores.actionability,
            "interrupt": scores.interrupt,
        });
        let effect = JudgeEffect::request(
            effect_key,
            "wake-priority",
            &state,
            transport,
            timeout_secs.unwrap_or(JUDGMENT_DEFAULT_TIMEOUT_SECS),
        );
        let emitted: Option<JudgeEffect> = {
            let mut guard = self.judge_model.lock();
            let (next, effects) = tick(&guard, &JudgeMsg::Request { effect });
            *guard = next;
            drop(guard);
            effects.into_iter().next().map(|fx| {
                let Effect::Judge(effect) = fx;
                effect
            })
        };
        let Some(effect) = emitted else {
            let pool = self.index_pool.as_ref().ok_or_else(|| {
                anyhow::anyhow!("judge_wake_priority journal unavailable (no index open)")
            })?;
            let expected_version = find_pack("wake-priority").map(|p| p.version);
            let expected_hash = state_hash(&state);
            if let Some(record) =
                journal_get_final_for(pool, effect_key, expected_version, &expected_hash).await?
            {
                let answers = &record.answers;
                let num = |name: &str| {
                    answers
                        .get(name)
                        .and_then(serde_json::Value::as_f64)
                        .ok_or_else(|| {
                            anyhow::anyhow!("wake-priority answer missing number `{name}`")
                        })
                };
                let gate =
                    decide_wake_gate(num("urgency")?, num("actionability")?, num("interrupt")?);
                let route = route_outcome(&record);
                return Ok((
                    gate,
                    route,
                    JudgmentOutcome {
                        record,
                        replayed: true,
                    },
                ));
            }
            anyhow::bail!(
                "judge_wake_priority `{effect_key}` inflight under another caller (host-model dedup) — retry after it settles, never spawn twice"
            );
        };
        let outcome = self
            .ask_judgment(
                project_slug,
                &effect.effect_key,
                &effect.pack_id,
                &effect.state,
                &effect.transport,
                Some(effect.timeout_secs),
            )
            .await;
        self.judge_model.lock().inflight.remove(effect_key);
        let outcome = outcome?;
        let answers = &outcome.record.answers;
        let num = |name: &str| {
            answers
                .get(name)
                .and_then(serde_json::Value::as_f64)
                .ok_or_else(|| anyhow::anyhow!("wake-priority answer missing number `{name}`"))
        };
        let gate = decide_wake_gate(num("urgency")?, num("actionability")?, num("interrupt")?);
        let route = route_outcome(&outcome.record);
        Ok((gate, route, outcome))
    }
}

/// Journal read with identity: `None` (no row) or the checked row.
pub async fn journal_get_for(
    pool: &sqlx::SqlitePool,
    effect_key: &str,
    expected_version: Option<u32>,
    expected_hash: &str,
) -> anyhow::Result<Option<JudgmentEffectRecord>> {
    let Some(record) = journal_get(pool, effect_key).await? else {
        return Ok(None);
    };
    replay_check(&record, expected_version, expected_hash).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Some(record))
}

/// Insert a Prepared claim (INSERT OR IGNORE: the first claimant wins).
/// Returns true when this caller owns the claim (may spawn), false when a
/// row already exists (another caller owns — never spawn).
pub async fn claim_judgment(
    pool: &sqlx::SqlitePool,
    project: &str,
    effect_key: &str,
    pack_id: &str,
    pack_version: Option<u32>,
    now_us: i64,
) -> anyhow::Result<bool> {
    // A caller that crashed mid-ask leaves `__claim__` behind forever; reap
    // only claims past the longest legal invocation, then let INSERT OR
    // IGNORE decide the fresh race (a live ask keeps its own claim).
    let stale_micros = i64::try_from(JUDGMENT_CLAIM_STALE_SECS)
        .unwrap_or(i64::MAX)
        .saturating_mul(1_000_000);
    reconcile_judgment_claims(pool, stale_micros, now_us).await?;
    let claim = JudgmentEffectRecord {
        effect_key: effect_key.to_string(),
        pack_id: pack_id.to_string(),
        pack_version: pack_version.unwrap_or(0),
        model_id: CLAIM_MODEL_ID.to_string(),
        confidence: 0.0,
        usage: String::new(),
        fallback_flag: false,
        escalated: false,
        note: "claim (bd-uhkr, unsettled)".to_string(),
        answers: serde_json::json!({}),
        state_hash: String::new(),
    };
    let answers_json = serde_json::to_string(&claim.answers)?;
    let effect_json = serde_json::to_string(&claim)?;
    let res = sqlx::query(
        "INSERT OR IGNORE INTO judgment_effects \
         (effect_key, project, pack_id, pack_version, model_id, confidence, \
          escalated, fallback_flag, answers_json, effect_json, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )
    .bind(&claim.effect_key)
    .bind(project)
    .bind(&claim.pack_id)
    .bind(i64::from(claim.pack_version))
    .bind(&claim.model_id)
    .bind(claim.confidence)
    .bind(0_i64)
    .bind(0_i64)
    .bind(answers_json)
    .bind(effect_json)
    .bind(now_us)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() == 1)
}

/// Journal read that skips unsettled claims: `None` on no row OR claim row,
/// the checked final row otherwise (drift still loud).
pub async fn journal_get_final_for(
    pool: &sqlx::SqlitePool,
    effect_key: &str,
    expected_version: Option<u32>,
    expected_hash: &str,
) -> anyhow::Result<Option<JudgmentEffectRecord>> {
    let Some(record) = journal_get(pool, effect_key).await? else {
        return Ok(None);
    };
    if is_claim_record(&record) {
        return Ok(None);
    }
    replay_check(&record, expected_version, expected_hash).map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(Some(record))
}

/// Settle a claim into the final answer (one UPDATE guarded on the claim
/// marker: a settled-by-other row is never overwritten). Returns true when
/// this caller settled, false when another caller already did.
pub async fn journal_settle(
    pool: &sqlx::SqlitePool,
    project: &str,
    record: &JudgmentEffectRecord,
    now_us: i64,
) -> anyhow::Result<bool> {
    let answers_json = serde_json::to_string(&record.answers)?;
    let effect_json = serde_json::to_string(record)?;
    let res = sqlx::query(
        "UPDATE judgment_effects SET project = ?2, pack_id = ?3, pack_version = ?4, \
          model_id = ?5, confidence = ?6, escalated = ?7, fallback_flag = ?8, \
          answers_json = ?9, effect_json = ?10, created_at = ?11 \
         WHERE effect_key = ?1 AND model_id = '__claim__'",
    )
    .bind(&record.effect_key)
    .bind(project)
    .bind(&record.pack_id)
    .bind(i64::from(record.pack_version))
    .bind(&record.model_id)
    .bind(record.confidence)
    .bind(i64::from(record.escalated))
    .bind(i64::from(record.fallback_flag))
    .bind(answers_json)
    .bind(effect_json)
    .bind(now_us)
    .execute(pool)
    .await?;
    Ok(res.rows_affected() == 1)
}

/// Crash-resume: reap unsettled claims older than `older_than_micros`
/// (age 0 reaps all). Returns the reaped count — the keys are claimable
/// again, and no silent pay ever existed for them.
pub async fn reconcile_judgment_claims(
    pool: &sqlx::SqlitePool,
    older_than_micros: i64,
    now_us: i64,
) -> anyhow::Result<u64> {
    let cutoff = now_us.saturating_sub(older_than_micros.max(0));
    let res = sqlx::query(
        "DELETE FROM judgment_effects WHERE model_id = '__claim__' AND created_at <= ?1",
    )
    .bind(cutoff)
    .execute(pool)
    .await?;
    Ok(res.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_now_us() -> i64 {
        crate::index::writer::Clock::now_us(&crate::index::writer::SystemClock)
    }

    fn judge_effect(key: &str) -> JudgeEffect {
        JudgeEffect::request(
            key,
            "wake-priority",
            &serde_json::json!({"urgency": 0.9}),
            "offline",
            5,
        )
    }

    #[tokio::test]
    async fn test_judge_wake_priority_seam_offline_bd_sd9j() {
        use std::sync::Arc;
        let tag = format!("seam-{}", uuid::Uuid::new_v4());
        let db_path = std::env::temp_dir().join(format!("toron-judge-{tag}.sqlite"));
        let pool = crate::index::schema::connect(db_path.to_str().unwrap())
            .await
            .expect("connect");
        crate::index::schema::migrate(&pool).await.expect("migrate");
        let bus = crate::bus::in_process::InProcessBus::open(
            pool.clone(),
            crate::bus::in_process::InProcessBusConfig::default(),
        )
        .await
        .expect("bus");
        let data_dir = std::env::temp_dir().join(format!("toron-judge-data-{tag}"));
        let mailbox = super::super::Mailbox::new(
            Arc::new(bus),
            data_dir.clone(),
            Some(crate::keys::generate()),
        )
        .with_index_pool(pool);
        let scores = WakeScores {
            urgency: 0.9,
            actionability: 0.9,
            interrupt: 0.9,
        };
        let (gate, route, outcome) = mailbox
            .judge_wake_priority("toron", "seam-k1", scores, "offline", Some(10))
            .await
            .expect("seam answers");
        assert_eq!(gate, WakeGate::Queue);
        assert_eq!(route, JudgeRoute::EscalateHuman);
        assert!(!outcome.replayed);
        assert_eq!(outcome.record.effect_key, "seam-k1");
        let (gate2, route2, outcome2) = mailbox
            .judge_wake_priority("toron", "seam-k1", scores, "offline", Some(10))
            .await
            .expect("replay answers");
        assert!(outcome2.replayed);
        assert_eq!((gate2, route2), (gate, route));
        let _ = std::fs::remove_file(&db_path);
        let _ = std::fs::remove_dir_all(&data_dir);
    }

    #[tokio::test]
    async fn test_journal_get_for_discriminates_bd_fbgi() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:")
            .await
            .expect("mem pool");
        crate::index::schema::MIGRATOR
            .run(&pool)
            .await
            .expect("migrate");
        let pack = find_pack("wake-priority").unwrap();
        let state = serde_json::json!({"urgency": 0.9});
        let record = offline_answer("k", &pack, &state);
        journal_insert(&pool, "toron", &record, test_now_us())
            .await
            .expect("insert");
        let hit = journal_get_for(&pool, "k", Some(pack.version), &state_hash(&state))
            .await
            .expect("get")
            .expect("row");
        assert_eq!(hit, record);
        assert!(
            journal_get_for(&pool, "k", Some(pack.version + 1), &state_hash(&state))
                .await
                .is_err()
        );
        assert!(
            journal_get_for(&pool, "k", Some(pack.version), "other")
                .await
                .is_err()
        );
        assert!(
            journal_get_for(&pool, "nope", Some(1), "x")
                .await
                .expect("get")
                .is_none()
        );
    }

    #[tokio::test]
    async fn test_journal_roundtrip_bd_ncpt() {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:")
            .await
            .expect("mem pool");
        crate::index::schema::MIGRATOR
            .run(&pool)
            .await
            .expect("migrate");
        assert!(
            journal_get(&pool, "nope").await.expect("get").is_none(),
            "empty first"
        );
        let r = parse_judgment_stdout("k", "p", &test_sample_out("k", "p")).expect("parse");
        journal_insert(&pool, "toron", &r, test_now_us())
            .await
            .expect("insert");
        journal_insert(&pool, "toron", &r, test_now_us())
            .await
            .expect("re-insert keeps first");
        let back = journal_get(&pool, "k").await.expect("get").expect("row");
        assert_eq!(back, r);
    }

    fn test_sample_out(key: &str, pack: &str) -> String {
        serde_json::json!({
            "effect_key": key,
            "pack_id": pack,
            "pack_version": 2,
            "model_id": "test-model",
            "confidence": 0.8,
            "usage": "1+1",
            "fallback_flag": false,
            "escalated": false,
            "note": "ok",
            "answers": {"model_id": "m", "pack_id": pack, "pack_version": 2,
                        "by_question": {}, "usage": "1+1"}
        })
        .to_string()
    }

    async fn uhkr_pool() -> sqlx::SqlitePool {
        let pool = sqlx::SqlitePool::connect("sqlite::memory:")
            .await
            .expect("mem pool");
        crate::index::schema::MIGRATOR
            .run(&pool)
            .await
            .expect("migrate");
        pool
    }

    async fn uhkr_mailbox(pool: sqlx::SqlitePool) -> super::super::Mailbox {
        use std::sync::Arc;
        let tag = format!("uhkr-{}", uuid::Uuid::new_v4());
        let bus = crate::bus::in_process::InProcessBus::open(
            pool.clone(),
            crate::bus::in_process::InProcessBusConfig::default(),
        )
        .await
        .expect("bus");
        let data_dir = std::env::temp_dir().join(format!("toron-uhkr-data-{tag}"));
        super::super::Mailbox::new(Arc::new(bus), data_dir, Some(crate::keys::generate()))
            .with_index_pool(pool)
    }

    #[tokio::test]
    async fn test_second_caller_never_spawns_bd_uhkr() {
        let pool = uhkr_pool().await;
        let pack = find_pack("wake-priority").unwrap();
        let state = serde_json::json!({"urgency": 0.9});
        assert!(
            claim_judgment(
                &pool,
                "toron",
                "k-dup",
                "wake-priority",
                Some(pack.version),
                test_now_us()
            )
            .await
            .expect("claim"),
            "first claim owns"
        );
        let mailbox = uhkr_mailbox(pool).await;
        let err = mailbox
            .ask_judgment(
                "toron",
                "k-dup",
                "wake-priority",
                &state,
                "system-one",
                Some(5),
            )
            .await
            .unwrap_err();
        assert!(
            err.to_string().contains("inflight"),
            "no second spawn: {err}"
        );
    }

    #[tokio::test]
    async fn test_crash_leaves_claim_reconcile_clears_bd_uhkr() {
        let pool = uhkr_pool().await;
        let pack = find_pack("wake-priority").unwrap();
        let state = serde_json::json!({"urgency": 0.9});
        let hash = state_hash(&state);
        assert!(
            claim_judgment(
                &pool,
                "toron",
                "k-crash",
                "wake-priority",
                Some(pack.version),
                test_now_us()
            )
            .await
            .expect("claim")
        );
        assert!(
            journal_get_final_for(&pool, "k-crash", Some(pack.version), &hash)
                .await
                .expect("get")
                .is_none(),
            "crash leaves claim, never a final row"
        );
        assert_eq!(
            reconcile_judgment_claims(&pool, 0, test_now_us())
                .await
                .expect("reconcile"),
            1
        );
        assert!(
            claim_judgment(
                &pool,
                "toron",
                "k-crash",
                "wake-priority",
                Some(pack.version),
                test_now_us()
            )
            .await
            .expect("reclaim"),
            "key reclaimable after reconcile"
        );
    }

    #[tokio::test]
    async fn a_stale_claim_is_reaped_by_the_next_claim() {
        let pool = uhkr_pool().await;
        let pack = find_pack("wake-priority").unwrap();
        assert!(
            claim_judgment(
                &pool,
                "toron",
                "k-stale",
                "wake-priority",
                Some(pack.version),
                test_now_us()
            )
            .await
            .expect("claim")
        );
        sqlx::query(
            "UPDATE judgment_effects SET created_at = 0 \
             WHERE effect_key = 'k-stale' AND model_id = '__claim__'",
        )
        .execute(&pool)
        .await
        .expect("age the claim");
        assert!(
            claim_judgment(
                &pool,
                "toron",
                "k-stale",
                "wake-priority",
                Some(pack.version),
                test_now_us()
            )
            .await
            .expect("reclaim"),
            "a claim past the longest invocation must not block a retry forever"
        );
    }

    #[tokio::test]
    async fn test_host_model_shared_and_dedupes_bd_uhkr() {
        use std::sync::Arc;
        let pool = uhkr_pool().await;
        let m1 = uhkr_mailbox(pool).await;
        let m2 = m1.clone();
        assert!(
            Arc::ptr_eq(m1.judge_model(), m2.judge_model()),
            "one host model"
        );
        let fx = {
            let model = m1.judge_model();
            let mut guard = model.lock();
            let (next, fx1) = tick(
                &guard,
                &JudgeMsg::Request {
                    effect: judge_effect("k-host"),
                },
            );
            *guard = next;
            let (_, fx2) = tick(
                &guard,
                &JudgeMsg::Request {
                    effect: judge_effect("k-host"),
                },
            );
            assert!(fx2.is_empty(), "duplicate dedupes on the host model");
            drop(guard);
            fx1
        };
        assert_eq!(fx.len(), 1);
    }

    #[tokio::test]
    async fn test_success_settles_claim_no_leftovers_bd_pgvf() {
        let pool = uhkr_pool().await;
        let mailbox = uhkr_mailbox(pool.clone()).await;
        let state = serde_json::json!({"urgency": 0.9});
        let out = mailbox
            .ask_judgment(
                "toron",
                "k-settle",
                "wake-priority",
                &state,
                "offline",
                Some(5),
            )
            .await
            .expect("ask settles");
        assert!(!out.replayed);
        let (rows,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM judgment_effects")
            .fetch_one(&pool)
            .await
            .expect("count");
        assert_eq!(rows, 1, "one journal row, never two");
        let (claims,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM judgment_effects WHERE model_id = '__claim__'")
                .fetch_one(&pool)
                .await
                .expect("count claims");
        assert_eq!(claims, 0, "no unsettled claim survives success");
        let replay = mailbox
            .ask_judgment(
                "toron",
                "k-settle",
                "wake-priority",
                &state,
                "offline",
                Some(5),
            )
            .await
            .expect("replay");
        assert!(replay.replayed);
        assert_eq!(replay.record, out.record);
    }

    #[tokio::test]
    async fn journal_stamps_injected_host_clock_bd_gdg2_5() {
        const AT_US: i64 = 1_700_000_000_500_000;
        let pool = uhkr_pool().await;
        let clock = Arc::new(crate::index::writer::FakeClock::new(AT_US));
        let tag = format!("judge-clock-{}", uuid::Uuid::new_v4());
        let bus = crate::bus::in_process::InProcessBus::open(
            pool.clone(),
            crate::bus::in_process::InProcessBusConfig::default(),
        )
        .await
        .expect("bus");
        let data_dir = std::env::temp_dir().join(tag);
        let mailbox = super::super::Mailbox::new(
            Arc::new(bus),
            data_dir.clone(),
            Some(crate::keys::generate()),
        )
        .with_clock(clock)
        .with_index_pool(pool.clone());
        mailbox
            .ask_judgment(
                "toron",
                "k-clock",
                "wake-priority",
                &serde_json::json!({}),
                "offline",
                Some(10),
            )
            .await
            .expect("ask");
        let (stamp,): (i64,) =
            sqlx::query_as("SELECT created_at FROM judgment_effects WHERE effect_key = ?1")
                .bind("k-clock")
                .fetch_one(&pool)
                .await
                .expect("row");
        assert_eq!(stamp, AT_US);
        let _ = std::fs::remove_dir_all(&data_dir);
    }
}
