// governed-by: ADR-0033

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

/// Default child-process budget (overridable per call, capped).
pub const JUDGMENT_DEFAULT_TIMEOUT_SECS: u64 = 30;
/// Hard cap on child timeout (a judgment is interactive-scale, not batch).
pub const JUDGMENT_MAX_TIMEOUT_SECS: u64 = 300;
/// State-JSON cap: flywheel slices state itself, but the argv must stay sane.
pub const JUDGMENT_MAX_STATE_BYTES: usize = 65_536;

/// argv for `flywheel judgment-ask` (no shell — passed to Command directly).
pub fn judgment_argv(
    effect_key: &str,
    pack_id: &str,
    state_json: &str,
    transport: &str,
) -> Vec<String> {
    vec![
        "judgment-ask".to_string(),
        "--effect-key".to_string(),
        effect_key.to_string(),
        "--pack-id".to_string(),
        pack_id.to_string(),
        "--state-json".to_string(),
        state_json.to_string(),
        "--transport".to_string(),
        transport.to_string(),
    ]
}

/// One journaled judgment (mirrors flywheel `JudgmentEffect` + answers).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JudgmentEffectRecord {
    pub effect_key: String,
    pub pack_id: String,
    pub pack_version: u32,
    pub model_id: String,
    pub confidence: f64,
    pub usage: String,
    pub fallback_flag: bool,
    pub escalated: bool,
    pub note: String,
    pub answers: serde_json::Value,
    /// Stable content hash of the judged state (ADR-0035 Spec 3: journal
    /// rows gain pack_version + state_hash). Defaulted so pre-bd-8yj0 rows
    /// parse; the TEXT effect_json column carries it, no migration needed.
    #[serde(default)]
    pub state_hash: String,
}

/// Outcome of `ask_judgment`: the record + whether it was replayed.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgmentOutcome {
    pub record: JudgmentEffectRecord,
    pub replayed: bool,
}

/// Validate raw `judgment-ask` stdout into a record. Loud on: bad JSON,
/// echoed-key/pack mismatch, missing fields. Non-finite confidence coerces
/// to 0.0 with a note suffix (flywheel `fin` parity).
pub fn parse_judgment_stdout(
    expected_effect_key: &str,
    expected_pack_id: &str,
    stdout: &str,
) -> anyhow::Result<JudgmentEffectRecord> {
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).map_err(|e| {
        anyhow::anyhow!(
            "judgment-ask returned bad JSON ({e}); stdout tail: {}",
            stdout_tail(stdout)
        )
    })?;
    record_from_value(expected_effect_key, expected_pack_id, &v)
}

/// Validate an already-parsed `judgment-ask` object (split for testability:
/// JSON text cannot spell non-finite floats, but a hostile transport could).
pub fn record_from_value(
    expected_effect_key: &str,
    expected_pack_id: &str,
    v: &serde_json::Value,
) -> anyhow::Result<JudgmentEffectRecord> {
    let obj = v
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("judgment-ask output must be one JSON object"))?;
    let str_field = |name: &str| {
        obj.get(name)
            .and_then(|x| x.as_str())
            .ok_or_else(|| anyhow::anyhow!("judgment-ask output missing string field `{name}`"))
            .map(str::to_string)
    };
    let effect_key = str_field("effect_key")?;
    if effect_key != expected_effect_key {
        anyhow::bail!(
            "judgment-ask echoed effect_key `{effect_key}` for request `{expected_effect_key}` \
             (corr authority — never accept a mismatched answer)"
        );
    }
    let pack_id = str_field("pack_id")?;
    if pack_id != expected_pack_id {
        anyhow::bail!(
            "judgment-ask echoed pack_id `{pack_id}` for request `{expected_pack_id}` \
             (never accept a mismatched answer)"
        );
    }
    let pack_version = obj
        .get("pack_version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|x| u32::try_from(x).ok())
        .ok_or_else(|| anyhow::anyhow!("judgment-ask output missing u32 field `pack_version`"))?;
    let confidence = obj
        .get("confidence")
        .and_then(serde_json::Value::as_f64)
        .ok_or_else(|| anyhow::anyhow!("judgment-ask output missing number field `confidence`"))?;
    let note = str_field("note").unwrap_or_default();
    let answers = obj
        .get("answers")
        .cloned()
        .ok_or_else(|| anyhow::anyhow!("judgment-ask output missing object field `answers`"))?;
    if !answers.is_object() {
        anyhow::bail!("judgment-ask `answers` must be an object");
    }
    Ok(JudgmentEffectRecord {
        effect_key,
        pack_id,
        pack_version,
        model_id: str_field("model_id")?,
        confidence,
        usage: str_field("usage").unwrap_or_default(),
        fallback_flag: obj
            .get("fallback_flag")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        escalated: obj
            .get("escalated")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        note,
        answers,
        state_hash: String::new(),
    })
}

/// One question in a pack. IDs are for code; full meaning stays inline here.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PackQuestion {
    Choice { id: String, options: Vec<String> },
    Score { id: String, min: f64, max: f64 },
    Noul { id: String },
}

/// A versioned question pack.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pack {
    pub id: &'static str,
    pub version: u32,
    pub questions: Vec<PackQuestion>,
}

fn choice(id: &str, options: &[&str]) -> PackQuestion {
    PackQuestion::Choice {
        id: id.to_string(),
        options: options.iter().map(|s| (*s).to_string()).collect(),
    }
}

fn score(id: &str, min: f64, max: f64) -> PackQuestion {
    PackQuestion::Score {
        id: id.to_string(),
        min,
        max,
    }
}

fn noul(id: &str) -> PackQuestion {
    PackQuestion::Noul { id: id.to_string() }
}

/// The five Spec-3 packs. Pure constructor, no globals.
pub fn pack_registry() -> Vec<Pack> {
    vec![
        Pack {
            id: "route-triage",
            version: 1,
            questions: vec![
                choice(
                    "primitive",
                    &["loop-work", "steer", "compose", "audit", "open", "none"],
                ),
                noul("risk_destructive"),
                noul("risk_security"),
            ],
        },
        Pack {
            id: "wake-priority",
            version: 1,
            questions: vec![
                score("urgency", 0.0, 1.0),
                score("actionability", 0.0, 1.0),
                noul("interrupt"),
            ],
        },
        Pack {
            id: "dispatchable",
            version: 1,
            questions: vec![noul("sufficient")],
        },
        Pack {
            id: "verify-citation",
            version: 1,
            questions: vec![choice(
                "support",
                &["supports", "contradicts", "insufficient"],
            )],
        },
        Pack {
            id: "hazard-guardrail",
            version: 1,
            questions: vec![noul("hazard"), score("severity", 0.0, 1.0)],
        },
    ]
}

/// Resolve a pack by id. `None` is unknown — the caller errors loud.
pub fn find_pack(pack_id: &str) -> Option<Pack> {
    pack_registry().into_iter().find(|p| p.id == pack_id)
}

fn sorted_value(v: &serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let mut out = serde_json::Map::with_capacity(m.len());
            for k in keys {
                out.insert(k.clone(), sorted_value(&m[k]));
            }
            serde_json::Value::Object(out)
        }
        serde_json::Value::Array(a) => {
            serde_json::Value::Array(a.iter().map(sorted_value).collect())
        }
        _ => v.clone(),
    }
}

/// Stable content hash of the judged state (FNV-1a over canonical JSON with
/// sorted object keys). Journal discrimination + replay identity; not a secret.
pub fn state_hash(state: &serde_json::Value) -> String {
    let canon = serde_json::to_string(&sorted_value(state)).unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in canon.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Scripted hermetic answer for a known pack (offline transport). Fixed per
/// pack, so unit tests are deterministic; the state hash is still recorded
/// for journal discrimination. Noul-near-0.5 seeds escalate per the
/// confidence discipline (code routes those to human review).
pub fn offline_answer(
    effect_key: &str,
    pack: &Pack,
    state: &serde_json::Value,
) -> JudgmentEffectRecord {
    let (answers, confidence, escalated) = match pack.id {
        "route-triage" => (
            serde_json::json!({
                "primitive": "open",
                "risk_destructive": 0.1,
                "risk_security": 0.1
            }),
            0.6,
            false,
        ),
        "wake-priority" => (
            serde_json::json!({
                "urgency": 0.5,
                "actionability": 0.5,
                "interrupt": 0.5
            }),
            0.5,
            true,
        ),
        "dispatchable" => (serde_json::json!({"sufficient": 0.5}), 0.5, true),
        "verify-citation" => (serde_json::json!({"support": "insufficient"}), 0.5, true),
        "hazard-guardrail" => (
            serde_json::json!({"hazard": 0.1, "severity": 0.2}),
            0.9,
            false,
        ),
        _ => (serde_json::json!({}), 0.0, true),
    };
    JudgmentEffectRecord {
        effect_key: effect_key.to_string(),
        pack_id: pack.id.to_string(),
        pack_version: pack.version,
        model_id: "offline-seed".to_string(),
        confidence,
        usage: "0+0".to_string(),
        fallback_flag: false,
        escalated,
        note: "offline seed (hermetic, no subprocess)".to_string(),
        answers,
        state_hash: state_hash(state),
    }
}

/// Wake routing verdict for tick-side call sites (Spec 3.5 composite).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeGate {
    Inject,
    Digest,
    Queue,
}

/// Code-owned composite: 0.5*urgency + 0.3*actionability + 0.2*interrupt.
/// Thresholds are tuned on project data; changing them never re-runs inference.
pub fn decide_wake_gate(urgency: f64, actionability: f64, interrupt: f64) -> WakeGate {
    let s = 0.5_f64.mul_add(urgency, 0.3_f64.mul_add(actionability, 0.2 * interrupt));
    if s >= 0.65 {
        WakeGate::Inject
    } else if s >= 0.35 {
        WakeGate::Queue
    } else {
        WakeGate::Digest
    }
}

/// Route-triage verdict for tick-side call sites.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteDecision {
    pub primitive: String,
    pub needs_human: bool,
}

/// High per-risk Noul routes to human; never auto-acts through risk.
pub fn route_triage_decision(
    primitive: &str,
    risk_destructive: f64,
    risk_security: f64,
) -> RouteDecision {
    RouteDecision {
        primitive: primitive.to_string(),
        needs_human: risk_destructive >= 0.7 || risk_security >= 0.7,
    }
}

/// Validate call args before spawning: non-empty keys, bounded state/transport/timeout.
pub fn check_judgment_args(
    effect_key: &str,
    pack_id: &str,
    state: &serde_json::Value,
    transport: &str,
    timeout_secs: Option<u64>,
) -> anyhow::Result<(String, u64)> {
    if effect_key.is_empty() {
        anyhow::bail!("ask_judgment needs a non-empty effect_key (idempotency key)");
    }
    if pack_id.is_empty() {
        anyhow::bail!("ask_judgment needs a non-empty pack_id (flywheel resolves the pack)");
    }
    if !matches!(transport, "offline" | "system-one") {
        anyhow::bail!("ask_judgment transport must be offline|system-one, got `{transport}`");
    }
    let state_json = serde_json::to_string(state)?;
    if state_json.len() > JUDGMENT_MAX_STATE_BYTES {
        anyhow::bail!(
            "ask_judgment state is {} bytes over the {}-byte cap — shrink state (flywheel slices it too)",
            state_json.len(),
            JUDGMENT_MAX_STATE_BYTES
        );
    }
    let timeout = timeout_secs.unwrap_or(JUDGMENT_DEFAULT_TIMEOUT_SECS);
    if timeout == 0 || timeout > JUDGMENT_MAX_TIMEOUT_SECS {
        anyhow::bail!(
            "ask_judgment timeout_seconds must be 1..={JUDGMENT_MAX_TIMEOUT_SECS} (got {timeout})"
        );
    }
    Ok((state_json, timeout))
}

pub(super) fn stdout_tail(s: &str) -> String {
    const N: usize = 300;
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= N {
        return s.to_string();
    }
    format!("…{}", chars[chars.len() - N..].iter().collect::<String>())
}

/// Typed judgment failures. Version/state drift on replay is a loud
/// mismatch, never a silent first-row accept (bd-fbgi).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JudgeError {
    /// Stored row names another pack version than the asking call.
    VersionMismatch {
        effect_key: String,
        stored: u32,
        asked: u32,
    },
    /// Stored row judged different state than the asking call.
    StalePack {
        effect_key: String,
        stored_hash: String,
        asked_hash: String,
    },
    /// No local pack and no way to resolve one.
    UnknownPack(String),
}

impl std::fmt::Display for JudgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VersionMismatch {
                effect_key,
                stored,
                asked,
            } => write!(
                f,
                "judgment replay version_mismatch for `{effect_key}`: stored pack v{stored}, asked v{asked} — re-ask under a fresh effect_key, never replay across versions"
            ),
            Self::StalePack {
                effect_key,
                stored_hash,
                asked_hash,
            } => write!(
                f,
                "judgment replay stale_pack for `{effect_key}`: stored state {stored_hash}, asked {asked_hash} — the world moved; re-ask, never replay stale judgment"
            ),
            Self::UnknownPack(pack) => write!(
                f,
                "judgment pack `{pack}` is not in the local registry and no resolver was supplied"
            ),
        }
    }
}

impl std::error::Error for JudgeError {}

/// Deferred judgment: data only, no I/O. Built by `tick`, run once by the
/// interpreter (`interpret_judge` / `Mailbox::ask_judgment`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JudgeEffect {
    pub effect_key: String,
    pub pack_id: String,
    /// Registry version at construction; `None` when the pack is resolved
    /// downstream (version check then defers to the child, hash still binds).
    pub pack_version: Option<u32>,
    pub state: serde_json::Value,
    pub state_hash: String,
    pub transport: String,
    pub timeout_secs: u64,
}

impl JudgeEffect {
    /// Construct + hash in one step: callers never hand-assemble the fields.
    pub fn request(
        effect_key: &str,
        pack_id: &str,
        state: &serde_json::Value,
        transport: &str,
        timeout_secs: u64,
    ) -> Self {
        Self {
            effect_key: effect_key.to_string(),
            pack_id: pack_id.to_string(),
            pack_version: find_pack(pack_id).map(|p| p.version),
            state: state.clone(),
            state_hash: state_hash(state),
            transport: transport.to_string(),
            timeout_secs,
        }
    }
}

/// Closed interpreter effects. One Judge variant with one interpreter;
/// adding a variant without an interpreter arm is a compile error at the
/// match in `interpret_effect`.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Judge(JudgeEffect),
}

/// Judgment kernel model: in-flight keys only. Clone-and-return keeps
/// `tick` pure.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JudgeModel {
    pub inflight: BTreeMap<String, u64>,
}

impl JudgeModel {
    pub fn new() -> Self {
        Self::default()
    }
}

/// All kernel state changes enter as messages.
#[derive(Debug, Clone, PartialEq)]
pub enum JudgeMsg {
    /// Ask for judgment (idempotent per key: a duplicate emits nothing).
    Request { effect: JudgeEffect },
    /// The interpreter's answer landed; drop the in-flight key.
    Settled {
        effect_key: String,
        record: JudgmentEffectRecord,
    },
}

/// Pure decision: `(Model, Msg) -> (Model, Effects)`.
pub fn tick(model: &JudgeModel, msg: &JudgeMsg) -> (JudgeModel, Vec<Effect>) {
    let mut next = model.clone();
    match msg {
        JudgeMsg::Request { effect } => {
            if next.inflight.contains_key(&effect.effect_key) {
                return (next, Vec::new());
            }
            next.inflight.insert(effect.effect_key.clone(), 1);
            (next, vec![Effect::Judge(effect.clone())])
        }
        JudgeMsg::Settled { effect_key, .. } => {
            next.inflight.remove(effect_key);
            (next, Vec::new())
        }
    }
}

/// Machine config JSON for the visualizer (dispatch_core pattern).
pub fn machine_config() -> serde_json::Value {
    serde_json::json!({
        "machine": "judge_kernel",
        "states": ["idle", "inflight"],
        "transitions": [
            {"on": "Request", "guard": "key_not_inflight", "effects": ["Judge"]},
            {"on": "Settled", "guard": null, "effects": []},
        ],
        "guards": ["key_not_inflight"],
    })
}

/// Confidence routing (code-owned thresholds; changing them never re-runs
/// inference). Escalated answers and sub-threshold confidence route to a
/// human; everything else may act.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgeRoute {
    Act,
    EscalateHuman,
}

/// Noul-near-0.5 seeds escalate at the source, so 0.55 also catches bare
/// low-confidence answers without a flag.
pub fn route_outcome(record: &JudgmentEffectRecord) -> JudgeRoute {
    if record.escalated || record.confidence < 0.55 {
        JudgeRoute::EscalateHuman
    } else {
        JudgeRoute::Act
    }
}

/// Discriminating replay: a stored row replays ONLY on full identity
/// (effect_key + pack_version + state_hash). Drift is a loud typed error
/// (bd-fbgi), never a silent first-row accept. Rows journaled before
/// state hashes existed carry an empty hash: the hash check is skipped
/// for those (documented legacy), the version check still binds.
pub fn replay_check(
    stored: &JudgmentEffectRecord,
    expected_version: Option<u32>,
    expected_hash: &str,
) -> Result<(), JudgeError> {
    if let Some(asked) = expected_version
        && stored.pack_version != asked
    {
        return Err(JudgeError::VersionMismatch {
            effect_key: stored.effect_key.clone(),
            stored: stored.pack_version,
            asked,
        });
    }
    if !stored.state_hash.is_empty() && stored.state_hash != expected_hash {
        return Err(JudgeError::StalePack {
            effect_key: stored.effect_key.clone(),
            stored_hash: stored.state_hash.clone(),
            asked_hash: expected_hash.to_string(),
        });
    }
    Ok(())
}

/// Placeholder model id marking an unsettled claim (never a final answer).
pub const CLAIM_MODEL_ID: &str = "__claim__";

/// A claim older than this is presumed crashed, not in flight: it is well
/// past the longest legal invocation, so reaping it cannot race a live ask.
pub const JUDGMENT_CLAIM_STALE_SECS: u64 = 600;

/// True when the row is an unsettled claim, not a judged answer.
pub fn is_claim_record(record: &JudgmentEffectRecord) -> bool {
    record.model_id == CLAIM_MODEL_ID
}

/// Wake-priority input scores (travel together; one struct, not three args).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WakeScores {
    pub urgency: f64,
    pub actionability: f64,
    pub interrupt: f64,
}

/// Scripted substitute for the interpreter (tests + dry runs): per-key
/// answer/fail/hang scripts with millisecond runtimes — no subprocess,
/// no sleeps. A drained script replays its last answer (stable under
/// retry); unknown keys escalate loudly.
#[derive(Debug, Clone, PartialEq)]
pub enum FakeStep {
    Answer(JudgmentEffectRecord),
    Fail(String),
    Hang,
}

#[derive(Debug, Default)]
pub struct FakeJudge {
    script: BTreeMap<String, VecDeque<FakeStep>>,
    pub calls: u64,
}

impl FakeJudge {
    pub fn new() -> Self {
        Self::default()
    }

    /// Script one key: fail-twice-then-succeed is
    /// `[Fail, Fail, Answer]`; hang is `[Hang]`; storm is N `Answer`s.
    pub fn script(&mut self, effect_key: &str, steps: Vec<FakeStep>) {
        self.script.insert(effect_key.to_string(), steps.into());
    }

    /// Run one deferred effect (sync, ms-scale). Hang surfaces as the
    /// same timeout shape the live interpreter reports.
    pub fn answer(&mut self, effect: &JudgeEffect) -> anyhow::Result<JudgmentOutcome> {
        self.calls += 1;
        let queue = self.script.get_mut(&effect.effect_key).ok_or_else(|| {
            anyhow::anyhow!(
                "fake judge has no script for `{}` — script every key under test",
                effect.effect_key
            )
        })?;
        let step = if queue.len() > 1 {
            queue.pop_front().expect("len checked")
        } else {
            queue.front().cloned().expect("script never empty")
        };
        match step {
            FakeStep::Answer(record) => Ok(JudgmentOutcome {
                record,
                replayed: false,
            }),
            FakeStep::Fail(reason) => anyhow::bail!("fake judge failure: {reason}"),
            FakeStep::Hang => anyhow::bail!(
                "fake judge hang on `{}` (timeout shape, no sleep taken)",
                effect.effect_key
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BANNED: &[&str] = &[
        "sqlx",
        "tokio::",
        "std::env",
        "std::fs",
        "SystemTime",
        "Instant",
        "Utc::now",
        "Timestamp::now",
    ];

    fn banned_in(src: &str) -> Vec<&'static str> {
        let body = src.split("#[cfg(test)]").next().unwrap_or(src);
        BANNED
            .iter()
            .copied()
            .filter(|needle| {
                body.lines().any(|line| {
                    let trimmed = line.trim();
                    !trimmed.starts_with("//") && trimmed.contains(needle)
                })
            })
            .collect()
    }

    #[test]
    fn fold_source_has_no_runtime_imports() {
        let hits = banned_in(include_str!("fold.rs"));
        assert!(hits.is_empty(), "fold.rs names runtime: {hits:?}");
    }

    #[test]
    fn fold_fence_detects_offender_but_accepts_clean_source() {
        let offender = "use sqlx::SqlitePool;\nfn f() { let _ = SystemTime::now(); }\n";
        assert_eq!(banned_in(offender), vec!["sqlx", "SystemTime"]);
        let clean = "use std::collections::BTreeMap;\nfn f() -> usize { BTreeMap::new().len() }\n";
        assert!(banned_in(clean).is_empty());
    }

    fn sample_out(key: &str, pack: &str) -> String {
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

    #[test]
    fn test_stdout_tail_multibyte_safe_bd_7qcw() {
        let s = "é".repeat(400);
        let tail = stdout_tail(&s);
        assert!(tail.starts_with('…'), "truncated marker");
        assert_eq!(tail.chars().count(), 301, "300 chars + marker");
        assert!(tail.ends_with('é'), "char intact");
        assert_eq!(stdout_tail("short"), "short");
    }

    #[test]
    fn test_argv_shape_bd_ncpt() {
        let argv = judgment_argv("k1", "p1", "{\"a\":1}", "offline");
        assert_eq!(
            argv,
            vec![
                "judgment-ask",
                "--effect-key",
                "k1",
                "--pack-id",
                "p1",
                "--state-json",
                "{\"a\":1}",
                "--transport",
                "offline",
            ]
        );
    }

    #[test]
    fn test_parse_ok_bd_ncpt() {
        let r = parse_judgment_stdout("k", "p", &sample_out("k", "p")).expect("parse");
        assert_eq!(r.effect_key, "k");
        assert_eq!(r.pack_version, 2);
        assert!((r.confidence - 0.8).abs() < 1e-9);
    }

    #[test]
    fn test_parse_key_mismatch_loud_bd_ncpt() {
        let e = parse_judgment_stdout("k", "p", &sample_out("OTHER", "p")).unwrap_err();
        assert!(e.to_string().contains("OTHER"), "names the echo: {e}");
    }

    #[test]
    fn test_parse_pack_mismatch_loud_bd_ncpt() {
        let e = parse_judgment_stdout("k", "p", &sample_out("k", "OTHER")).unwrap_err();
        assert!(e.to_string().contains("OTHER"), "names the echo: {e}");
    }

    #[test]
    fn test_parse_bad_json_loud_bd_ncpt() {
        let e = parse_judgment_stdout("k", "p", "not json{{").unwrap_err();
        assert!(e.to_string().contains("bad JSON"), "{e}");
    }

    #[test]
    fn test_parse_confidence_passthrough_bd_ncpt() {
        let r = parse_judgment_stdout("k", "p", &sample_out("k", "p")).expect("parse");
        assert!((r.confidence - 0.8).abs() < 1e-9);
        assert_eq!(r.note, "ok");
    }

    #[test]
    fn test_args_reject_empty_keys_bd_ncpt() {
        assert!(check_judgment_args("", "p", &serde_json::json!({}), "offline", None).is_err());
        assert!(check_judgment_args("k", "", &serde_json::json!({}), "offline", None).is_err());
        assert!(check_judgment_args("k", "p", &serde_json::json!({}), "bogus", None).is_err());
        assert!(check_judgment_args("k", "p", &serde_json::json!({}), "offline", Some(0)).is_err());
        let (sj, t) = check_judgment_args("k", "p", &serde_json::json!({"a": 1}), "offline", None)
            .expect("ok");
        assert_eq!(t, JUDGMENT_DEFAULT_TIMEOUT_SECS);
        assert_eq!(sj, "{\"a\":1}");
    }

    #[test]
    fn test_args_reject_oversize_state_bd_ncpt() {
        let big = serde_json::json!({"blob": "x".repeat(JUDGMENT_MAX_STATE_BYTES)});
        let e = check_judgment_args("k", "p", &big, "offline", None).unwrap_err();
        assert!(e.to_string().contains("cap"), "{e}");
    }

    #[test]
    fn test_pack_registry_has_five_packs_bd_8yj0() {
        let packs = pack_registry();
        let ids: Vec<&str> = packs.iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            vec![
                "route-triage",
                "wake-priority",
                "dispatchable",
                "verify-citation",
                "hazard-guardrail"
            ]
        );
        for p in &packs {
            assert!(p.version >= 1, "{} unversioned", p.id);
            assert!(!p.questions.is_empty(), "{} questionless", p.id);
        }
    }

    #[test]
    fn test_find_pack_unknown_is_none_bd_8yj0() {
        assert!(find_pack("nope").is_none());
        assert!(find_pack("route-triage").is_some());
    }

    #[test]
    fn test_offline_seed_deterministic_bd_8yj0() {
        let s = serde_json::json!({"goal": "x"});
        let pack = find_pack("wake-priority").expect("seeded");
        let a = offline_answer("k", &pack, &s);
        let b = offline_answer("k", &pack, &s);
        assert_eq!(a, b);
        assert_eq!(a.effect_key, "k");
        assert_eq!(a.pack_version, pack.version);
        assert!(!a.state_hash.is_empty(), "seed carries state hash");
    }

    #[test]
    fn test_state_hash_stable_and_order_insensitive_bd_8yj0() {
        let a = serde_json::json!({"x": 1, "y": {"b": 2, "a": 1}});
        let b = serde_json::json!({"y": {"a": 1, "b": 2}, "x": 1});
        assert_eq!(state_hash(&a), state_hash(&b));
        assert_ne!(
            state_hash(&a),
            state_hash(&serde_json::json!({"x": 2})),
            "content change moves the hash"
        );
    }

    #[test]
    fn test_wake_gate_thresholds_bd_8yj0() {
        assert_eq!(decide_wake_gate(0.9, 0.9, 0.9), WakeGate::Inject);
        assert_eq!(decide_wake_gate(0.5, 0.5, 0.5), WakeGate::Queue);
        assert_eq!(decide_wake_gate(0.1, 0.1, 0.1), WakeGate::Digest);
    }

    #[test]
    fn test_route_triage_high_risk_needs_human_bd_8yj0() {
        let d = route_triage_decision("steer", 0.9, 0.1);
        assert!(d.needs_human, "destructive risk routes to human");
        let calm = route_triage_decision("steer", 0.1, 0.1);
        assert_eq!(calm.primitive, "steer");
        assert!(!calm.needs_human);
    }

    #[test]
    fn test_old_row_without_state_hash_still_parses_bd_8yj0() {
        let full = serde_json::to_value(
            parse_judgment_stdout("k", "p", &sample_out("k", "p")).expect("parse"),
        )
        .expect("to value");
        let mut obj = full.as_object().expect("object").clone();
        obj.remove("state_hash");
        let r: JudgmentEffectRecord =
            serde_json::from_value(serde_json::Value::Object(obj)).expect("old row parses");
        assert_eq!(r.state_hash, "");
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

    #[test]
    fn test_tick_request_emits_one_judge_and_dedupes() {
        let (m1, fx1) = tick(
            &JudgeModel::new(),
            &JudgeMsg::Request {
                effect: judge_effect("k"),
            },
        );
        assert_eq!(fx1.len(), 1);
        assert!(matches!(fx1[0], Effect::Judge(_)));
        let (_, fx2) = tick(
            &m1,
            &JudgeMsg::Request {
                effect: judge_effect("k"),
            },
        );
        assert!(fx2.is_empty());
        let record = offline_answer(
            "k",
            &find_pack("wake-priority").unwrap(),
            &serde_json::json!({}),
        );
        let (m3, _) = tick(
            &m1,
            &JudgeMsg::Settled {
                effect_key: "k".to_string(),
                record,
            },
        );
        let (_, fx4) = tick(
            &m3,
            &JudgeMsg::Request {
                effect: judge_effect("k"),
            },
        );
        assert_eq!(fx4.len(), 1);
    }

    #[test]
    fn test_tick_deterministic_bd_sd9j() {
        let log = vec![
            JudgeMsg::Request {
                effect: judge_effect("a"),
            },
            JudgeMsg::Request {
                effect: judge_effect("a"),
            },
            JudgeMsg::Request {
                effect: judge_effect("b"),
            },
        ];
        let replay = |log: &[JudgeMsg]| {
            let mut model = JudgeModel::new();
            let mut all = Vec::new();
            for msg in log {
                let (next, fx) = tick(&model, msg);
                model = next;
                all.extend(fx);
            }
            (model, all)
        };
        let (ma, fa) = replay(&log);
        let (mb, fb) = replay(&log);
        assert_eq!(format!("{fa:?}"), format!("{fb:?}"));
        assert_eq!(ma, mb);
        assert_eq!(fa.len(), 2, "two distinct keys, one dup suppressed");
    }

    #[test]
    fn test_replay_check_binds_version_and_hash_bd_fbgi() {
        let pack = find_pack("wake-priority").unwrap();
        let state = serde_json::json!({"urgency": 0.9});
        let record = offline_answer("k", &pack, &state);
        replay_check(&record, Some(pack.version), &state_hash(&state)).expect("match replays");
        let err = replay_check(&record, Some(pack.version + 1), &state_hash(&state)).unwrap_err();
        assert!(matches!(err, JudgeError::VersionMismatch { .. }), "{err}");
        assert!(err.to_string().contains("version_mismatch"));
        let err = replay_check(&record, Some(pack.version), "deadbeef").unwrap_err();
        assert!(matches!(err, JudgeError::StalePack { .. }), "{err}");
        assert!(err.to_string().contains("stale_pack"));
        let mut legacy = record;
        legacy.state_hash = String::new();
        replay_check(&legacy, Some(pack.version), "anything").expect("legacy hash skipped");
        assert!(replay_check(&legacy, Some(pack.version + 1), "anything").is_err());
    }

    #[test]
    fn test_route_outcome_thresholds_bd_sd9j() {
        let pack = find_pack("hazard-guardrail").unwrap();
        let calm = offline_answer("c", &pack, &serde_json::json!({}));
        assert_eq!(route_outcome(&calm), JudgeRoute::Act);
        let mut hot = calm.clone();
        hot.escalated = true;
        assert_eq!(route_outcome(&hot), JudgeRoute::EscalateHuman);
        let mut low = calm;
        low.escalated = false;
        low.confidence = 0.1;
        assert_eq!(route_outcome(&low), JudgeRoute::EscalateHuman);
    }

    #[test]
    fn test_machine_config_serializes_bd_sd9j() {
        let cfg = machine_config();
        assert_eq!(cfg["machine"], "judge_kernel");
    }

    #[test]
    fn test_fake_judge_fail_twice_then_succeed() {
        let pack = find_pack("dispatchable").unwrap();
        let state = serde_json::json!({});
        let answer = offline_answer("k", &pack, &state);
        let mut fake = FakeJudge::new();
        fake.script(
            "k",
            vec![
                FakeStep::Fail("boom-1".to_string()),
                FakeStep::Fail("boom-2".to_string()),
                FakeStep::Answer(answer.clone()),
            ],
        );
        let effect = judge_effect("k");
        assert!(fake.answer(&effect).is_err());
        assert!(fake.answer(&effect).is_err());
        let out = fake.answer(&effect).expect("third succeeds");
        assert_eq!(out.record, answer);
        assert_eq!(fake.calls, 3);
    }

    #[test]
    fn test_fake_judge_hang_is_timeout_shape() {
        let mut fake = FakeJudge::new();
        fake.script("h", vec![FakeStep::Hang]);
        let err = fake.answer(&judge_effect("h")).unwrap_err();
        assert!(err.to_string().contains("hang"), "{err}");
    }

    #[test]
    fn test_fake_judge_unknown_key_escalates_loudly() {
        let mut fake = FakeJudge::new();
        assert!(fake.answer(&judge_effect("ghost")).is_err());
    }
}
