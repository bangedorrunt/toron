// governed-by: ADR-0039
//! bd-6zo01 G1/G2: the one boundary converter from toron's internal hint to
//! the SEP-3415 Final `EventOccurrence`: `{eventId, name, timestamp, data,
//! cursor?, _meta?}`. Draft names (`event_id`, numeric `timestamp`, flat hint
//! fields) never cross the wire. Pure: a wrong mapping is a failed unit test.

use serde_json::{Value, json};

/// Microseconds since epoch to an ISO-8601 string (Final requires a string).
pub fn iso8601(us: i64) -> String {
    chrono::DateTime::from_timestamp_micros(us)
        .map(|dt| dt.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_else(|| "1970-01-01T00:00:00.000Z".to_string())
}

fn string(v: Option<&Value>) -> Option<String> {
    v.and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// A stored dispatcher gap marker (`plan_gap`), never an occurrence of the
/// subscribed event. The marker is durable (ADR-0039 D5); the stream/poll
/// boundaries turn it into `truncated:true` and move the cursor past it.
pub fn is_gap_hint(payload: &str) -> bool {
    serde_json::from_str::<Value>(payload)
        .ok()
        .and_then(|value| {
            value
                .get("name")
                .and_then(Value::as_str)
                .map(|name| name == "gap")
        })
        .unwrap_or(false)
}

/// Convert one stored hint into a Final occurrence. `seq` is the delivery's
/// position and supplies both the dedup id fallback and the safe cursor.
pub fn occurrence(payload: &str, seq: u64, now_us: i64) -> Value {
    let hint: Value = serde_json::from_str(payload).unwrap_or(Value::Null);
    let event_id = string(hint.get("event_id"))
        .or_else(|| string(hint.get("eventId")))
        .unwrap_or_else(|| format!("seq-{seq}"));
    let name = string(hint.get("name")).unwrap_or_else(|| "unknown".to_string());
    let ts_us = hint
        .get("timestamp")
        .and_then(Value::as_i64)
        .unwrap_or(now_us);
    let mut data = json!({});
    if let Some(v) = string(hint.get("project")) {
        data["project"] = json!(v);
    }
    if let Some(v) = string(hint.get("sender_pin")) {
        data["senderPin"] = json!(v);
    }
    if let Some(v) = string(hint.get("correlation_id")) {
        data["correlationId"] = json!(v);
    }
    // bd-gu288: mail importance is a typed field, never parsed from body text.
    // Forward it only when the producer supplied it on a mail occurrence.
    if name == "mail.addressed" {
        if let Some(v) = string(hint.get("importance")) {
            data["importance"] = json!(v);
        }
        if let Some(v) = string(hint.get("mail_id")) {
            data["mailId"] = json!(v);
        }
        let pin = string(hint.get("recipient_pin")).or_else(|| string(hint.get("sender_pin")));
        // ADR-0050: the toron `next` tool first; the CLI line stays as the
        // shell fallback (and keeps `--as <pin>`, which adapters read).
        let project = string(hint.get("project"));
        let cli = match (&project, &pin) {
            (Some(project), Some(pin)) => format!("toron next --project {project} --as {pin}"),
            (Some(project), None) => format!("toron next --project {project}"),
            (None, Some(pin)) => format!("toron next --as {pin}"),
            (None, None) => "toron next".to_string(),
        };
        let mut args = serde_json::Map::new();
        if let Some(project) = project {
            args.insert("project".into(), json!(project));
        }
        if let Some(pin) = pin {
            args.insert("who".into(), json!(pin));
        }
        data["action"] = json!(format!("call the toron `next` tool; no MCP: {cli}"));
        data["tool"] = json!({ "name": "next", "arguments": args });
    }
    json!({
        "eventId": event_id,
        "name": name,
        "timestamp": iso8601(ts_us),
        "data": data,
        "cursor": seq.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_becomes_a_final_occurrence_with_no_draft_keys() {
        let hint = json!({
            "event_id": "evt-7", "name": "mail.addressed",
            "project": "flywheel", "sender_pin": "BoldCliff",
            "correlation_id": "c-9", "timestamp": 1_700_000_000_000_000i64,
        })
        .to_string();
        let occ = occurrence(&hint, 42, 0);
        assert_eq!(occ["eventId"], "evt-7");
        assert_eq!(occ["name"], "mail.addressed");
        assert_eq!(occ["timestamp"], "2023-11-14T22:13:20.000Z");
        assert_eq!(occ["data"]["project"], "flywheel");
        assert_eq!(occ["data"]["senderPin"], "BoldCliff");
        assert_eq!(occ["data"]["correlationId"], "c-9");
        assert_eq!(occ["cursor"], "42");
        let s = occ.to_string();
        assert!(!s.contains("event_id") && !s.contains("sender_pin"));
        assert!(!s.contains("correlation_id") && !s.contains("\"timestamp\":17"));
    }

    #[test]
    fn mail_id_is_carried_when_present() {
        let with_mid = json!({
            "event_id": "evt-m", "name": "mail.addressed",
            "project": "flywheel", "recipient_pin": "VioletPike",
            "mail_id": "mid-42", "timestamp": 0,
        })
        .to_string();
        let occ = occurrence(&with_mid, 4, 0);
        assert_eq!(occ["data"]["mailId"], json!("mid-42"));
        let without = json!({
            "event_id": "evt-n", "name": "mail.addressed", "timestamp": 0,
        })
        .to_string();
        let occ = occurrence(&without, 2, 0);
        assert!(occ["data"].get("mailId").is_none(), "{occ}");
    }

    #[test]
    fn mail_importance_is_carried_when_present_only() {
        let urgent = json!({
            "event_id": "evt-u", "name": "mail.addressed", "importance": "urgent",
            "sender_pin": "BoldCliff", "timestamp": 0,
        })
        .to_string();
        let urgent_occ = occurrence(&urgent, 1, 0);
        assert_eq!(urgent_occ["data"]["importance"], "urgent");
        assert_eq!(
            urgent_occ["data"]["action"],
            "call the toron `next` tool; no MCP: toron next --as BoldCliff"
        );

        let normal = json!({
            "event_id": "evt-n", "name": "mail.addressed", "timestamp": 0,
        })
        .to_string();
        assert_eq!(
            occurrence(&normal, 2, 0)["data"],
            json!({
                "action": "call the toron `next` tool; no MCP: toron next",
                "tool": {"name": "next", "arguments": {}},
            })
        );

        let full = json!({
            "event_id": "evt-f", "name": "mail.addressed",
            "project": "flywheel", "recipient_pin": "VioletPike", "timestamp": 0,
        })
        .to_string();
        let data = &occurrence(&full, 4, 0)["data"];
        assert_eq!(
            data["action"],
            "call the toron `next` tool; no MCP: toron next --project flywheel --as VioletPike"
        );
        assert_eq!(
            data["tool"],
            json!({"name": "next", "arguments": {"project": "flywheel", "who": "VioletPike"}})
        );

        let other = json!({
            "event_id": "evt-o", "name": "gap", "importance": "urgent", "timestamp": 0,
        })
        .to_string();
        assert_eq!(occurrence(&other, 3, 0)["data"], json!({}));

        let conflict = json!({
            "event_id": "evt-c", "name": "reservation.conflict",
            "project": "flywheel", "sender_pin": "BoldCliff", "timestamp": 0,
        })
        .to_string();
        assert!(occurrence(&conflict, 5, 0)["data"].get("action").is_none());
    }

    #[test]
    fn a_bad_or_empty_hint_still_yields_a_valid_occurrence() {
        let occ = occurrence("not json", 9, 0);
        assert_eq!(occ["eventId"], "seq-9");
        assert_eq!(occ["name"], "unknown");
        assert_eq!(occ["data"], json!({}));
        assert_eq!(occ["timestamp"], "1970-01-01T00:00:00.000Z");
    }

    #[test]
    fn a_final_shaped_occurrence_is_not_double_converted() {
        let final_occ = json!({
            "eventId": "evt-x", "name": "gap",
            "timestamp": "2026-01-01T00:00:00Z", "data": {}, "cursor": "3",
        })
        .to_string();
        let occ = occurrence(&final_occ, 10, 0);
        assert_eq!(occ["eventId"], "evt-x");
        assert_eq!(
            occ["timestamp"], "1970-01-01T00:00:00.000Z",
            "string ts is not a micros int"
        );
    }
}
