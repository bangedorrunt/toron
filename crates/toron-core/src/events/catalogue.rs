// governed-by: ADR-0039
#![forbid(unsafe_code)]

//! Pure fact → catalogue-event classifier and the SEP-3415 six-name catalogue.

use serde::Serialize;
use serde_json::{Value, json};

/// The six event names U1 advertises (R4); `gap` is synthetic per R11.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventName {
    MailAddressed,
    ReservationConflict,
    AckSlaExpired,
    RoleChanged,
    PolicyChanged,
    Gap,
}

impl EventName {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MailAddressed => "mail.addressed",
            Self::ReservationConflict => "reservation.conflict",
            Self::AckSlaExpired => "ack_sla_expired",
            Self::RoleChanged => "role.changed",
            Self::PolicyChanged => "policy.changed",
            Self::Gap => "gap",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::MailAddressed => "A gift-wrapped or addressed post resolved to your pin",
            Self::ReservationConflict => {
                "An acquire refusal, request-release or revocation touching your leases"
            }
            Self::AckSlaExpired => "An ack-required post you left past its SLA",
            Self::RoleChanged => "A 30013 role binding for your pin was added or removed",
            Self::PolicyChanged => "A contact policy on your pin changed",
            Self::Gap => "Events were shed; resume from the cursor in the hint",
        }
    }
}

const NAMES: [EventName; 6] = [
    EventName::MailAddressed,
    EventName::ReservationConflict,
    EventName::AckSlaExpired,
    EventName::RoleChanged,
    EventName::PolicyChanged,
    EventName::Gap,
];

/// `events/list` advertises poll, push and webhook; webhook delivery is live.
const DELIVERY: &[&str] = &["poll", "push", "webhook"];

/// One SEP-3415 `events/list` row. The wire keys are camelCase.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogueEvent {
    pub name: &'static str,
    pub description: &'static str,
    pub delivery: &'static [&'static str],
    pub input_schema: Value,
    pub payload_schema: Value,
}

/// Validate subscription `arguments` against the event's `inputSchema`
/// (bd-keokq: -32602 on mismatch). Deliberate subset, matching what
/// `input_schema` emits: `type` (object/string/number/integer/boolean),
/// `properties`, `required`. Unknown keywords are ignored per JSON Schema
/// (annotations); `additionalProperties` defaults to allowed.
pub fn validate_arguments(name: &str, args: &Value) -> Result<(), String> {
    let event = NAMES
        .into_iter()
        .find(|e| e.as_str() == name)
        .ok_or_else(|| format!("unknown event name {name:?}"))?;
    check_value(&input_schema(event), args, "$").map_err(|e| format!("invalid arguments: {e}"))
}

fn check_value(schema: &Value, value: &Value, path: &str) -> Result<(), String> {
    if let Some(expected) = schema.get("type").and_then(Value::as_str) {
        let ok = match expected {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "number" => value.is_number(),
            "integer" => value.as_i64().is_some() || value.as_u64().is_some(),
            "boolean" => value.is_boolean(),
            "null" => value.is_null(),
            _ => true,
        };
        if !ok {
            return Err(format!("{path}: expected {expected}"));
        }
    }
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        let obj = value
            .as_object()
            .ok_or_else(|| format!("{path}: required fields need an object"))?;
        for key in required.iter().filter_map(Value::as_str) {
            if !obj.contains_key(key) {
                return Err(format!("{path}: missing required field {key:?}"));
            }
        }
    }
    if let (Some(props), Some(obj)) = (
        schema.get("properties").and_then(Value::as_object),
        value.as_object(),
    ) {
        for (key, subschema) in props {
            if let Some(v) = obj.get(key) {
                check_value(subschema, v, &format!("{path}.{key}"))?;
            }
        }
    }
    Ok(())
}

/// The event's OWN arguments (SEP-3415), not the subscribe envelope: each
/// catalogue fact is addressed by its project, and `mail.addressed` accepts
/// `importance` and `importance_not` filters for disjoint steer/queue watches.
fn input_schema(name: EventName) -> Value {
    let mut properties = json!({
        "project": {"type": "string"}
    });
    if name == EventName::MailAddressed {
        properties["importance"] = json!({"type": "string"});
        properties["importance_not"] = json!({"type": "string"});
    }
    json!({
        "type": "object",
        "properties": properties,
        "required": ["project"]
    })
}

/// HINT-ONLY (R5): an id, name, project, sender pin, correlation id and
/// timestamp — never a body or a subject.
fn hint_payload() -> Value {
    // SEP-3415 Final: `data` is an object of server-defined fields; the wire
    // keys are eventId/name/timestamp/data, never the old draft hint names.
    json!({
        "type": "object",
        "properties": {
            "project": {"type": "string"},
            "senderPin": {"type": "string"},
            "correlationId": {"type": "string"},
            "action": {"type": "string"}
        },
        "additionalProperties": true
    })
}

pub fn catalogue() -> Vec<CatalogueEvent> {
    NAMES
        .into_iter()
        .map(|name| CatalogueEvent {
            name: name.as_str(),
            description: name.description(),
            delivery: DELIVERY,
            input_schema: input_schema(name),
            payload_schema: hint_payload(),
        })
        .collect()
}

/// A bus fact reduced to the fields the classifier needs (no Nostr types).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fact {
    /// The bus event's OWN unique id — D8 bridges and doorbell dedupe by it.
    pub id: String,
    pub kind: u16,
    pub toron_kind: Option<String>,
    /// The pin this fact concerns: recipient, lease holder or bound pin.
    pub subject_pin: Option<String>,
    pub project: Option<String>,
    /// Candidate projects resolved from a multi-project pubkey when an outer
    /// envelope (kind-1059) carries no `t` tag (ADR-0037 W2).
    pub candidate_projects: Vec<String>,
    pub role_change: bool,
    pub policy_change: bool,
    /// bd-cdite: the outer urgency tag on a mail wrap (`importance=urgent`).
    /// Typed data, never parsed out of the sealed body.
    pub importance: Option<String>,
    /// The mail's visible id from the wrap's outer `mid` tag: the one id a
    /// keyless reader (dispatcher, plugin) shares with the doorbell wake.
    pub mail_id: Option<String>,
}

/// Pure classifier. D6: every event is own-pin only — a fact about somebody
/// else's mail, leases, role or policy maps to nothing for this subscriber.
pub fn classify(fact: &Fact, subscriber_pin: &str) -> Option<EventName> {
    if fact.subject_pin.as_deref() != Some(subscriber_pin) {
        return None;
    }
    if fact.toron_kind.as_deref() == Some("ack-sla-expired") {
        return Some(EventName::AckSlaExpired);
    }
    if matches!(
        fact.toron_kind.as_deref(),
        Some("request-release" | "reservation-revoked" | "reservation-conflict")
    ) {
        return Some(EventName::ReservationConflict);
    }
    if fact.role_change {
        return Some(EventName::RoleChanged);
    }
    if fact.policy_change {
        return Some(EventName::PolicyChanged);
    }
    if fact.toron_kind.as_deref() == Some("mail-delivered") {
        // bd-crt8o: the kind-9 mail-delivered wake is the doorbell's private
        // ring (wake.sock, deferred highwater), not a second feed event. The
        // sealed gift wrap is the one mail.addressed source per mail, so one
        // send emits one event instead of two with distinct ids.
        return None;
    }
    if matches!(fact.kind, 9 | 1059) {
        return Some(EventName::MailAddressed);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_rows_use_sep3415_wire_keys() {
        let rows = catalogue();
        assert_eq!(rows.len(), 6);
        let value = serde_json::to_value(&rows).expect("serialize catalogue");
        let mut seen = std::collections::BTreeSet::new();
        for row in value.as_array().expect("array") {
            let mut keys: Vec<&str> = row
                .as_object()
                .expect("object")
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "delivery",
                    "description",
                    "inputSchema",
                    "name",
                    "payloadSchema"
                ],
                "exact SEP-3415 row keys"
            );
            let name = row["name"].as_str().expect("name");
            assert!(seen.insert(name), "duplicate event name {name}");
            assert_eq!(row["delivery"], json!(["poll", "push", "webhook"]));
            assert_eq!(
                row["inputSchema"]["properties"]["project"]["type"],
                "string"
            );
            assert_eq!(row["payloadSchema"]["type"], "object");
            let props = row["payloadSchema"]["properties"].as_object().unwrap();
            assert!(props.contains_key("senderPin"));
            assert!(!props.contains_key("body"), "hint-only payload (R5)");
            assert!(!props.contains_key("subject"));
        }
    }

    #[test]
    fn every_event_kind_requires_the_subscribers_own_subject() {
        let cases = [
            (
                Fact {
                    kind: 9,
                    toron_kind: Some("ack-sla-expired".into()),
                    ..Fact::default()
                },
                EventName::AckSlaExpired,
            ),
            (
                Fact {
                    kind: 9,
                    toron_kind: Some("request-release".into()),
                    ..Fact::default()
                },
                EventName::ReservationConflict,
            ),
            (
                Fact {
                    kind: 30013,
                    role_change: true,
                    ..Fact::default()
                },
                EventName::RoleChanged,
            ),
            (
                Fact {
                    kind: 30014,
                    policy_change: true,
                    ..Fact::default()
                },
                EventName::PolicyChanged,
            ),
            (
                Fact {
                    kind: 1059,
                    ..Fact::default()
                },
                EventName::MailAddressed,
            ),
        ];
        for (mut fact, expected) in cases {
            fact.subject_pin = Some("PinA".into());
            assert_eq!(classify(&fact, "PinA"), Some(expected), "{fact:?}");
            assert_eq!(classify(&fact, "PinB"), None, "other pin: {fact:?}");
            fact.subject_pin = Some("PinB".into());
            assert_eq!(classify(&fact, "PinA"), None, "other subject: {fact:?}");
            fact.subject_pin = None;
            assert_eq!(classify(&fact, "PinA"), None, "no subject: {fact:?}");
        }
    }

    #[test]
    fn chatter_with_no_subject_maps_to_nothing() {
        let chatter = Fact {
            kind: 9,
            ..Fact::default()
        };
        assert_eq!(classify(&chatter, "PinA"), None);
    }

    #[test]
    fn mail_addressed_advertises_optional_importance_filter() {
        let rows = catalogue();
        let mail = rows
            .iter()
            .find(|r| r.name == "mail.addressed")
            .expect("mail.addressed row");
        assert_eq!(
            mail.input_schema["properties"]["importance"]["type"],
            "string"
        );
        let required = mail.input_schema["required"].as_array().expect("required");
        assert_eq!(required, &vec![json!("project")]);
        for row in rows.iter().filter(|r| r.name != "mail.addressed") {
            assert!(
                row.input_schema["properties"].get("importance").is_none(),
                "{} must not advertise importance",
                row.name
            );
        }
    }

    #[test]
    fn mail_addressed_advertises_importance_not_filter() {
        let rows = catalogue();
        let mail = rows
            .iter()
            .find(|r| r.name == "mail.addressed")
            .expect("mail.addressed row");
        assert_eq!(
            mail.input_schema["properties"]["importance_not"]["type"],
            "string"
        );
        assert_eq!(
            mail.input_schema["required"].as_array().expect("required"),
            &vec![json!("project")]
        );
        for row in rows.iter().filter(|r| r.name != "mail.addressed") {
            assert!(
                row.input_schema["properties"]
                    .get("importance_not")
                    .is_none(),
                "{} must not advertise importance_not",
                row.name
            );
        }
    }

    #[test]
    fn validate_arguments_accepts_matching_shapes() {
        assert!(validate_arguments("mail.addressed", &json!({"project": "x"})).is_ok());
        assert!(
            validate_arguments(
                "mail.addressed",
                &json!({"project": "x", "importance": "urgent", "importance_not": "low"}),
            )
            .is_ok()
        );
        // Unknown properties are allowed (additionalProperties defaults open).
        assert!(
            validate_arguments("mail.addressed", &json!({"project": "x", "future": 1})).is_ok()
        );
    }

    #[test]
    fn validate_arguments_rejects_mismatches() {
        // Wrong type.
        assert!(
            validate_arguments(
                "mail.addressed",
                &json!({"project": "x", "importance": 12345}),
            )
            .is_err()
        );
        // Missing required project.
        assert!(validate_arguments("mail.addressed", &json!({})).is_err());
        // Non-object arguments.
        assert!(validate_arguments("mail.addressed", &json!("x")).is_err());
        // Unknown event name.
        assert!(validate_arguments("not.an.event", &json!({})).is_err());
    }
}
