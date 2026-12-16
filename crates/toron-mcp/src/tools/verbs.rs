// governed-by: ADR-0050
//! The verb tools (ADR-0050): every `/v1/*` verb the CLI runs through toron
//! serve is also an MCP tool of the same meaning. One table names each tool,
//! its route and verb, and its argument type; the tool's input schema is
//! that type's, its call is [`crate::v1::call`] on that route, and the seat
//! gate judges it as that route. The CLI command and the tool therefore run
//! the same code and cannot drift.

use std::sync::Arc;

use rmcp::handler::server::common::schema_for_type;
use rmcp::handler::server::router::tool::{ToolRoute, ToolRouter};
use rmcp::handler::server::tool::IntoCallToolResult;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use rmcp::schemars::JsonSchema;
use serde_json::{Map, Value};

use super::{ToolOutput, ToolServer};
use crate::plane as p;
use crate::v1;

/// One verb tool.
pub struct Verb {
    pub name: &'static str,
    /// The route under `/v1/` (`comms`, `board/post`, ...).
    pub path: &'static str,
    /// The `verb` tag the route reads, when it takes several.
    pub verb: Option<&'static str>,
    pub read_only: bool,
    pub description: &'static str,
    schema: fn() -> Arc<JsonObject>,
}

impl Verb {
    /// The seat gate's name for the route (`v1/comms`).
    pub fn op(&self) -> String {
        format!("v1/{}", self.path)
    }

    /// The route's body for these tool arguments.
    pub fn body(&self, args: &Value) -> Value {
        let mut body = args.as_object().cloned().unwrap_or_default();
        if let Some(verb) = self.verb {
            body.insert("verb".into(), verb.into());
        }
        Value::Object(body)
    }

    fn tool(&self) -> Tool {
        Tool::new(self.name, self.description, (self.schema)())
            .with_raw_output_schema(schema_for_type::<Map<String, Value>>())
            .annotate(ToolAnnotations::new().read_only(self.read_only))
    }
}

const fn verb<T: JsonSchema + 'static>(
    name: &'static str,
    path: &'static str,
    verb: Option<&'static str>,
    read_only: bool,
    description: &'static str,
) -> Verb {
    Verb {
        name,
        path,
        verb,
        read_only,
        description,
        schema: schema_for_type::<T>,
    }
}

/// Every verb tool, in catalog order.
pub const VERBS: &[Verb] = &[
    verb::<v1::Next>(
        "next",
        "next",
        None,
        false,
        "Read the next batch of your inbox (tasks, messages, review asks) and commit the cursor; \
         peek reads without committing. Each item lists allowed_now: the ack/done calls it takes. \
         REQUIRED: project, who (your pin). Same as `toron next`.",
    ),
    verb::<v1::Ack>(
        "ack",
        "comms",
        Some("ack"),
        false,
        "Accept a delivered message, or reject it with a reason. REQUIRED: project, who, msg \
         (the key from next), accept. Same as `toron ack`.",
    ),
    verb::<v1::Done>(
        "done",
        "comms",
        Some("done"),
        false,
        "Mark an accepted task done with its evidence (commits, paths, URLs). REQUIRED: project, \
         who, task, evidence. Same as `toron done`.",
    ),
    verb::<v1::Append>(
        "inbox_append",
        "comms",
        Some("append"),
        false,
        "Append one signed envelope to the comms log (the project's captain or the operator). \
         Same as `toron inbox append`.",
    ),
    verb::<v1::InboxSend>(
        "inbox_send",
        "comms",
        Some("send"),
        false,
        "Send one envelope from your outbox and retry stuck sends. REQUIRED: project, who. \
         Same as `toron inbox send`.",
    ),
    verb::<v1::InboxTask>(
        "inbox_task",
        "comms",
        Some("task"),
        true,
        "Every message of one task you may see. Same as `toron inbox task`.",
    ),
    verb::<v1::InboxMsg>(
        "inbox_msg",
        "comms",
        Some("msg"),
        true,
        "One message by key (producer:epoch:seq). Same as `toron inbox msg`.",
    ),
    verb::<v1::Seat>(
        "inbox_cursor",
        "comms",
        Some("cursor"),
        true,
        "Your inbox cursor position. Same as `toron inbox cursor`.",
    ),
    verb::<v1::BoardPost>(
        "board_post",
        "board/post",
        None,
        false,
        "Post to a project board channel (default main). REQUIRED: project, author (your pin), \
         body. Same as `toron board post`.",
    ),
    verb::<v1::BoardRead>(
        "board_read",
        "board/read",
        None,
        true,
        "Read a board channel after since_seq. Same as `toron board read`.",
    ),
    verb::<v1::BoardWait>(
        "board_wait",
        "board/wait",
        None,
        true,
        "Wait up to timeout_ms for a board post after since_seq. Same as `toron board wait`.",
    ),
    verb::<v1::PresencePublish>(
        "presence_publish",
        "admin",
        Some("presence_publish"),
        false,
        "Publish your presence heartbeat (idle|working|blocked|done, optional status line). \
         REQUIRED: project, pin, state. Same as `toron presence publish`.",
    ),
    verb::<v1::ProjectRef>(
        "presence_list",
        "admin",
        Some("presence_list"),
        true,
        "The last heartbeat per agent inside the presence TTL. Same as `toron presence list`.",
    ),
    verb::<v1::ReceiptGet>(
        "receipt_get",
        "admin",
        Some("receipt"),
        true,
        "The receipt for one correlation id (receipt is null when none). Same as \
         `toron receipt get`.",
    ),
    verb::<v1::ReceiptList>(
        "receipt_list",
        "admin",
        Some("receipts"),
        true,
        "Receipts on record, optionally in one state (owed|acked|resulted). Same as \
         `toron receipt list`.",
    ),
    verb::<v1::ReceiptSet>(
        "receipt_set",
        "admin",
        Some("receipt_set"),
        false,
        "Mark a receipt resulted (operator). Same as `toron receipt set`.",
    ),
    verb::<v1::RolePin>(
        "role_pin",
        "admin",
        Some("role_pin"),
        false,
        "Bind a role to a registered pin (captain or operator). Same as `toron role pin`.",
    ),
    verb::<v1::ProjectRef>(
        "role_list",
        "admin",
        Some("role_list"),
        true,
        "Every role and the pin that holds it. Same as `toron role list`.",
    ),
    verb::<v1::RoleRef>(
        "role_clear",
        "admin",
        Some("role_unpin"),
        false,
        "Clear a role's pin (captain or operator). Same as `toron role clear`.",
    ),
    verb::<v1::CaptainAlias>(
        "captain",
        "admin",
        Some("captain_alias"),
        false,
        "Read the project's captain, or set (pin) or clear it (operator). Same as \
         `toron contact captain`.",
    ),
    verb::<v1::Prune>(
        "agent_prune",
        "admin",
        Some("prune"),
        false,
        "Absorb folded-slug agent leftovers, or list them with dry_run (operator). Same as \
         `toron agent prune`.",
    ),
    verb::<v1::Rename>(
        "agent_rename",
        "admin",
        Some("rename"),
        false,
        "Rename an agent; its key and leases follow (operator). Same as `toron agent rename`.",
    ),
    verb::<v1::AckSla>(
        "ack_sla",
        "admin",
        Some("ack_sla"),
        false,
        "Wake the senders of overdue ack-required mail (operator). Same as `toron ack-sla`.",
    ),
    verb::<v1::Overseer>(
        "mail_overseer",
        "admin",
        Some("overseer"),
        false,
        "Operator override: a high-importance message signed by the operator key that contact \
         policy cannot block (operator). Same as `toron mail overseer`.",
    ),
    verb::<p::ChannelCreate>(
        "channel_create",
        "plane",
        Some("channel_create"),
        false,
        "Create a channel. REQUIRED: project, who, channel, name. Same as `toron channel create`.",
    ),
    verb::<p::ChannelJoin>(
        "channel_join",
        "plane",
        Some("channel_join"),
        false,
        "Join a channel. Same as `toron channel join`.",
    ),
    verb::<p::ChannelAct>(
        "channel_leave",
        "plane",
        Some("channel_leave"),
        false,
        "Leave a channel. Same as `toron channel leave`.",
    ),
    verb::<p::ChannelList>(
        "channel_list",
        "plane",
        Some("channel_list"),
        true,
        "List a project's channels (private ones only to a member named in who). Same as \
         `toron channel list`.",
    ),
    verb::<p::ChannelMembers>(
        "channel_members",
        "plane",
        Some("channel_members"),
        true,
        "A channel's members. Same as `toron channel members`.",
    ),
    verb::<p::ChannelPost>(
        "channel_post",
        "plane",
        Some("channel_post"),
        false,
        "Post to a channel; each mention must appear as @name in the body and dispatches a job \
         to that agent. REQUIRED: project, who, channel, body. Same as `toron channel post`.",
    ),
    verb::<p::ChannelRead>(
        "channel_read",
        "plane",
        Some("channel_read"),
        true,
        "Read a channel's posts and reactions, newest first. Same as `toron channel read`.",
    ),
    verb::<p::ChannelAct>(
        "channel_close",
        "plane",
        Some("channel_close"),
        false,
        "Close a channel (creator only). Same as `toron channel close`.",
    ),
    verb::<p::ChannelAct>(
        "channel_purge",
        "plane",
        Some("channel_purge"),
        false,
        "Remove a closed channel's events (operator). Same as `toron channel purge`.",
    ),
    verb::<p::React>(
        "react",
        "plane",
        Some("react"),
        false,
        "React to a channel post. Same as `toron react`.",
    ),
    verb::<p::JobList>(
        "job_list",
        "plane",
        Some("job_list"),
        true,
        "List a project's jobs, newest first. Same as `toron job list`.",
    ),
    verb::<p::JobShow>(
        "job_show",
        "plane",
        Some("job_show"),
        true,
        "One job by id. Same as `toron job show`.",
    ),
    verb::<p::JobAct>(
        "job_claim",
        "plane",
        Some("job_claim"),
        false,
        "Claim a job; won is false (with the winner) when another agent claimed first. Same as \
         `toron job claim`.",
    ),
    verb::<p::JobProgress>(
        "job_progress",
        "plane",
        Some("job_progress"),
        false,
        "Report progress on a job. Same as `toron job progress`.",
    ),
    verb::<p::JobResultReport>(
        "job_result",
        "plane",
        Some("job_result"),
        false,
        "Report a job's result (ok|failed) with a body or a witness object. Same as \
         `toron job result`.",
    ),
    verb::<p::JobErrorReport>(
        "job_error",
        "plane",
        Some("job_error"),
        false,
        "Report a job error. Same as `toron job error`.",
    ),
    verb::<p::JobAct>(
        "job_cancel",
        "plane",
        Some("job_cancel"),
        false,
        "Cancel a job (requester or operator). Same as `toron job cancel`.",
    ),
    verb::<p::Wait>(
        "wait_receipt",
        "plane",
        Some("wait"),
        true,
        "Wait until the receipt for a correlation id exists, then return it (timeout seconds, \
         default 30). Same as `toron wait`.",
    ),
];

/// The verb tool named `name`.
pub fn find(name: &str) -> Option<&'static Verb> {
    VERBS.iter().find(|v| v.name == name)
}

/// Run one verb tool: its route's 200 answer, or the route's error text.
async fn run(verb: &Verb, mailbox: &toron_core::mailbox::Mailbox, args: Value) -> ToolOutput {
    let path = format!("/v1/{}", verb.path);
    ToolOutput(match v1::call(mailbox, &path, &verb.body(&args)).await {
        Ok((200, v)) if v.is_object() => Ok(v),
        Ok((200, v)) => Ok(serde_json::json!({ "result": v })),
        Ok((status, v)) => Err(anyhow::anyhow!(
            "{}",
            v.get("error").and_then(Value::as_str).map_or_else(
                || format!("{} failed ({status}): {v}", verb.name),
                str::to_owned
            )
        )),
        Err(e) => Err(e),
    })
}

impl ToolServer {
    /// The verb tools as one router.
    pub(crate) fn verbs_router() -> ToolRouter<Self> {
        let mut router = ToolRouter::new();
        for verb in VERBS {
            router.add_route(ToolRoute::new_dyn(
                verb.tool(),
                move |ctx: ToolCallContext<'_, Self>| {
                    let mailbox = ctx.service.mailbox().clone();
                    let args = Value::Object(ctx.arguments.clone().unwrap_or_default());
                    Box::pin(async move { run(verb, &mailbox, args).await.into_call_tool_result() })
                },
            ));
        }
        router
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verb_names_are_unique_and_route_to_real_paths() {
        let mut names: Vec<&str> = VERBS.iter().map(|v| v.name).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(names.len(), before, "duplicate verb tool name");
        for v in VERBS {
            assert!(
                [
                    "next",
                    "comms",
                    "admin",
                    "board/post",
                    "board/read",
                    "board/wait",
                    "plane"
                ]
                .contains(&v.path),
                "{} routes to an unknown path {}",
                v.name,
                v.path
            );
            assert_eq!(
                (v.schema)().get("type").and_then(Value::as_str),
                Some("object"),
                "{} input schema must be an object",
                v.name
            );
        }
    }

    #[test]
    fn body_adds_the_verb_tag() {
        let v = find("ack").expect("ack is a verb tool");
        let body = v.body(&serde_json::json!({"project": "p", "who": "A"}));
        assert_eq!(body["verb"], "ack");
        assert_eq!(body["who"], "A");
        assert_eq!(v.op(), "v1/comms");
    }
}
