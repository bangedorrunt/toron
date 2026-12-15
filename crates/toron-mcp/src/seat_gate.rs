// governed-by: ADR-0039
//! One credential per seat (architecture proposal step 3).
//!
//! A caller that presents a seat's token acts only as that seat, in that
//! seat's project: every argument that names the caller must be the seat's
//! pin, every project it names must be the seat's project, and verbs only the
//! operator runs are refused. A caller with no token is the operator's own
//! shell on this machine and keeps every verb.
//!
//! The gate stops a seat from acting under another name (a stale
//! `AGENT_NAME`, a wrong `--as`, a copied command). It is not a wall against
//! a hostile process running as the operator's own user, which could read
//! the operator's files anyway.

use serde_json::Value;
use toron_core::events::principal::Principal;

/// What a seat may do with one operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rule {
    /// Any seat may call it; nothing in it names the caller.
    Open,
    /// Only the operator may call it.
    Operator,
    /// Each of these arguments, when present, names the caller and must be
    /// the seat's pin; `required` means at least one must be present.
    Actor(&'static [&'static str], bool),
}

/// The arguments that name a project. A seat's call may name only its own.
const PROJECT_KEYS: &[&str] = &["project_key", "human_key", "project"];

fn flag(args: &Value, key: &str) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn present(args: &Value, key: &str) -> bool {
    args.get(key).is_some_and(|v| !v.is_null())
}

/// The rule for one MCP tool, or one `/v1` route (`v1/<path>`), given its
/// arguments. Anything not listed is operator-only, so a new verb is closed
/// to seats until someone decides otherwise.
fn rule(op: &str, args: &Value) -> Rule {
    const AGENT: &[&str] = &["agent_name"];
    match op {
        "health_check"
        | "ensure_project"
        | "list_agents"
        | "whois"
        | "search_messages"
        | "summarize_thread"
        | "list_file_reservations"
        | "resolve_pane_identity"
        | "ask_judgment" => Rule::Open,
        "send_message" | "reply_message" => Rule::Actor(&["sender_name"], true),
        "fetch_inbox"
        | "acknowledge_message"
        | "mark_message_read"
        | "list_contacts"
        | "set_contact_policy"
        | "check_file_reservation_conflicts"
        | "file_reservation_paths"
        | "renew_file_reservations"
        | "release_file_reservations"
        | "force_release_file_reservation"
        | "release_file_reservations_by_reason"
        | "acquire_build_slot"
        | "renew_build_slot"
        | "release_build_slot"
        | "macro_file_reservation_cycle"
        | "fetch_inbox_product"
        | "macro_start_session"
        | "macro_prepare_thread" => Rule::Actor(AGENT, true),
        "request_contact" => Rule::Actor(&["from_agent"], true),
        "respond_contact" => Rule::Actor(&["to_agent"], true),
        // An alias fold renames someone; the launcher does that.
        "register_agent" if present(args, "alias") => Rule::Operator,
        "register_agent" => Rule::Actor(&["name"], true),
        // Auto-accept answers for the other side.
        "macro_contact_handshake" if flag(args, "auto_accept") => Rule::Operator,
        "macro_contact_handshake" => Rule::Actor(&["requester", "agent_name"], true),

        "v1/next" => Rule::Actor(&["who"], true),
        "v1/task/send" => Rule::Actor(&["from"], true),
        "v1/board/post" => Rule::Actor(&["author"], true),
        "v1/board/read" => Rule::Open,
        "v1/board/wait" => Rule::Actor(&["recipient"], false),
        "v1/comms" => match args.get("verb").and_then(Value::as_str) {
            Some("ack" | "done" | "send" | "task" | "msg" | "cursor") => {
                Rule::Actor(&["who"], true)
            }
            _ => Rule::Operator,
        },
        "v1/admin" => match args.get("verb").and_then(Value::as_str) {
            Some("send") => Rule::Actor(&["sender"], true),
            Some("head") => Rule::Actor(&["who"], true),
            Some("ensure_registered") => Rule::Actor(&["agent"], true),
            Some("guard_roster") => Rule::Actor(&["agent"], false),
            Some("presence_publish") => Rule::Actor(&["pin"], true),
            Some("release_by_holder") => Rule::Actor(&["requestor"], true),
            Some("captain_alias") if !present(args, "pin") && !flag(args, "clear") => Rule::Open,
            Some("presence_list" | "open_jobs" | "receipt" | "receipts") => Rule::Open,
            _ => Rule::Operator,
        },
        _ => Rule::Operator,
    }
}

/// A name argument may carry its project (`pin@project`, as task sends do).
fn split_name(raw: &str) -> (&str, Option<&str>) {
    match raw.split_once('@') {
        Some((name, project)) if !project.is_empty() => (name, Some(project)),
        _ => (raw, None),
    }
}

/// Check one seat's call. On success, returns the projects the call names,
/// which the caller must find equal to the seat's own project once both are
/// canonical (that needs the store, so it is not done here).
pub fn check(pin: &str, op: &str, args: &Value) -> Result<Vec<String>, String> {
    let mut projects: Vec<String> = PROJECT_KEYS
        .iter()
        .filter_map(|k| args.get(*k).and_then(Value::as_str))
        .map(str::to_owned)
        .collect();
    match rule(op, args) {
        Rule::Open => {}
        Rule::Operator => {
            return Err(format!(
                "seat {pin} may not call {op}: only the operator can"
            ));
        }
        Rule::Actor(keys, required) => {
            let mut named = false;
            for key in keys {
                let Some(raw) = args.get(*key).and_then(Value::as_str) else {
                    continue;
                };
                named = true;
                let (name, project) = split_name(raw);
                if name != pin {
                    return Err(format!(
                        "seat {pin} may act only as itself, not as {name} ({op} {key})"
                    ));
                }
                projects.extend(project.map(str::to_owned));
            }
            if required && !named {
                return Err(format!(
                    "seat {pin} must name itself in {op} ({})",
                    keys.join(" or ")
                ));
            }
        }
    }
    Ok(projects)
}

/// The whole decision for one call: `None` is the operator (no token, or an
/// operator token); a pin is checked by [`check`] and then by project, with
/// `canonical` mapping a project key to the store's canonical slug.
pub async fn admit<F, Fut>(
    principal: Option<&Principal>,
    op: &str,
    args: &Value,
    canonical: F,
) -> Result<(), String>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = String>,
{
    let Some(Principal::Pin { pin, project }) = principal else {
        return Ok(());
    };
    let named = check(pin, op, args)?;
    if named.is_empty() {
        return Ok(());
    }
    let own = canonical(project.clone()).await;
    for p in named {
        let theirs = canonical(p.clone()).await;
        if theirs != own {
            return Err(format!(
                "seat {pin} belongs to project {own}, not {theirs} ({op})"
            ));
        }
    }
    Ok(())
}

/// The bearer on a request, if it carries one.
pub fn bearer(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned)
}

/// Who is calling: `Ok(None)` with no token, the token's principal when it
/// is valid, and a refusal for a token the store does not know.
pub fn principal(authorization: Option<&str>) -> Result<Option<Principal>, String> {
    match authorization {
        None => Ok(None),
        Some(raw) => crate::events::authorize(Some(raw)).map(Some).map_err(|_| {
            "unauthorized: the token is not one toron issued, or it was revoked".into()
        }),
    }
}

/// The `/v1/*` door: a seat's request is read, checked and passed on whole;
/// anything else passes untouched.
pub async fn v1_gate(
    axum::extract::State(mailbox): axum::extract::State<toron_core::mailbox::Mailbox>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse as _;
    let refuse = |status: axum::http::StatusCode, error: String| {
        (status, axum::Json(serde_json::json!({ "error": error }))).into_response()
    };
    let who = match principal(bearer(req.headers()).as_deref()) {
        Ok(who) => who,
        Err(e) => return refuse(axum::http::StatusCode::UNAUTHORIZED, e),
    };
    if !matches!(who, Some(Principal::Pin { .. })) {
        return next.run(req).await;
    }
    let op = format!("v1/{}", req.uri().path().trim_start_matches("/v1/"));
    let (parts, body) = req.into_parts();
    let bytes = match axum::body::to_bytes(body, crate::events_stream::MCP_BODY_LIMIT).await {
        Ok(b) => b,
        Err(e) => return refuse(axum::http::StatusCode::BAD_REQUEST, e.to_string()),
    };
    let args: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    let canonical = |p: String| {
        let mb = mailbox.clone();
        async move { mb.canonical_project(&p).await }
    };
    if let Err(e) = admit(who.as_ref(), &op, &args, canonical).await {
        return refuse(axum::http::StatusCode::FORBIDDEN, e);
    }
    next.run(axum::extract::Request::from_parts(
        parts,
        axum::body::Body::from(bytes),
    ))
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_seat_sends_only_as_itself() {
        let ok = json!({"project_key": "p", "sender_name": "Ada", "to": ["Bo"]});
        assert_eq!(check("Ada", "send_message", &ok), Ok(vec!["p".into()]));
        let other = json!({"project_key": "p", "sender_name": "Bo", "to": ["Ada"]});
        let err = check("Ada", "send_message", &other).unwrap_err();
        assert!(err.contains("only as itself, not as Bo"), "{err}");
    }

    #[test]
    fn a_seat_must_name_itself_where_the_verb_names_a_caller() {
        let err = check("Ada", "fetch_inbox", &json!({"project_key": "p"})).unwrap_err();
        assert!(err.contains("must name itself"), "{err}");
    }

    #[test]
    fn operator_verbs_and_unknown_verbs_are_closed_to_seats() {
        for op in [
            "create_agent_identity",
            "install_precommit_guard",
            "cleanup_pane_identities",
            "search_messages_product",
            "a_verb_added_tomorrow",
        ] {
            assert!(check("Ada", op, &json!({})).is_err(), "{op}");
        }
        let fold = json!({"project_key": "p", "name": "Ada", "alias": "Bo"});
        assert!(check("Ada", "register_agent", &fold).is_err());
        let accept = json!({"project_key": "p", "agent_name": "Ada", "auto_accept": true});
        assert!(check("Ada", "macro_contact_handshake", &accept).is_err());
    }

    #[test]
    fn lookups_of_others_stay_open() {
        let who = json!({"project_key": "p", "agent_name": "Bo"});
        assert!(check("Ada", "whois", &who).is_ok());
        let search = json!({"project_key": "p", "query": "x", "sender": "Bo"});
        assert!(check("Ada", "search_messages", &search).is_ok());
    }

    #[test]
    fn v1_routes_check_the_caller_by_verb() {
        let ack = json!({"verb": "ack", "project": "p", "who": "Ada", "msg": "m"});
        assert!(check("Ada", "v1/comms", &ack).is_ok());
        let as_other = json!({"verb": "ack", "project": "p", "who": "Bo", "msg": "m"});
        assert!(check("Ada", "v1/comms", &as_other).is_err());
        assert!(
            check(
                "Ada",
                "v1/comms",
                &json!({"verb": "append", "envelope": "e"})
            )
            .is_err()
        );
        let send = json!({"verb": "send", "project": "p", "sender": "Ada", "to": ["Bo"]});
        assert!(check("Ada", "v1/admin", &send).is_ok());
        assert!(
            check(
                "Ada",
                "v1/admin",
                &json!({"verb": "rename", "project": "p"})
            )
            .is_err()
        );
        let read = json!({"verb": "captain_alias", "project": "p"});
        assert!(check("Ada", "v1/admin", &read).is_ok());
        let set = json!({"verb": "captain_alias", "project": "p", "pin": "Ada"});
        assert!(check("Ada", "v1/admin", &set).is_err());
    }

    #[test]
    fn a_task_sender_with_its_project_names_that_project_too() {
        let task = json!({"project": "p", "from": "Ada@q", "to": ["Bo"]});
        assert_eq!(
            check("Ada", "v1/task/send", &task),
            Ok(vec!["p".into(), "q".into()])
        );
    }

    #[tokio::test]
    async fn a_seat_stays_in_its_own_project_and_the_operator_goes_anywhere() {
        let canonical = |p: String| async move { p.trim_start_matches("/repo/").to_string() };
        let seat = Principal::Pin {
            pin: "Ada".into(),
            project: "chie".into(),
        };
        let home = json!({"project_key": "/repo/chie", "agent_name": "Ada"});
        assert!(
            admit(Some(&seat), "fetch_inbox", &home, canonical)
                .await
                .is_ok()
        );
        let away = json!({"project_key": "/repo/other", "agent_name": "Ada"});
        let err = admit(Some(&seat), "fetch_inbox", &away, canonical)
            .await
            .unwrap_err();
        assert!(err.contains("belongs to project chie, not other"), "{err}");
        assert!(
            admit(Some(&Principal::Operator), "rename", &away, canonical)
                .await
                .is_ok()
        );
        assert!(
            admit(None, "create_agent_identity", &away, canonical)
                .await
                .is_ok()
        );
    }
}
