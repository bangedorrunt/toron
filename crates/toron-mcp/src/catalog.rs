// governed-by: ADR-0003

//! MCP surface catalog extractor (toron.dev ADR-0002 D3).
//!
//! Builds the machine-readable catalog of the 38 AM-Rust parity tools
//! (name, group, description, input/output JSON schemas verbatim from the
//! rmcp `#[tool]` definitions via the assembled [`ToolServer`] router) and
//! the 25 resources. Additive tools (ADR-0033) are excluded — the catalog
//! contract is exactly the frozen 38.

use serde_json::{Map, Value, json};
use std::collections::HashSet;

use rmcp::model::Tool;

use crate::resources::RESOURCES;
use crate::tools::ToolServer;

/// The first non-parity additive tool (bd-h3oj) — NOT part of the 38.
/// (Singular for history; the full list is [`ADDITIVE_TOOLS`].)
pub const ADDITIVE_TOOL: &str = "release_file_reservations_by_reason";

/// Every non-parity additive tool (ADR-0033 discipline): live on the MCP
/// surface, excluded from the frozen 38-parity catalog.
pub const ADDITIVE_TOOLS: &[&str] = &[ADDITIVE_TOOL, "list_file_reservations", "ask_judgment"];

/// Expected parity tool count (frozen: toron ADR-0007 C3).
pub const PARITY_TOOL_COUNT: usize = 38;

/// The 9 catalog groups (toron.dev catalog contract / ADR-0001 D7), each with
/// its parity tool names in canonical order.
pub const TOOL_GROUPS: &[(&str, &[&str])] = &[
    (
        "Identity",
        &[
            "register_agent",
            "create_agent_identity",
            "whois",
            "resolve_pane_identity",
            "cleanup_pane_identities",
            "list_agents",
        ],
    ),
    (
        "Messaging",
        &[
            "send_message",
            "reply_message",
            "fetch_inbox",
            "acknowledge_message",
            "mark_message_read",
        ],
    ),
    (
        "Contacts",
        &[
            "request_contact",
            "respond_contact",
            "list_contacts",
            "set_contact_policy",
        ],
    ),
    (
        "File-reservations",
        &[
            "check_file_reservation_conflicts",
            "file_reservation_paths",
            "renew_file_reservations",
            "release_file_reservations",
            "force_release_file_reservation",
        ],
    ),
    ("Search", &["search_messages", "summarize_thread"]),
    (
        "Macros",
        &[
            "macro_start_session",
            "macro_prepare_thread",
            "macro_contact_handshake",
            "macro_file_reservation_cycle",
        ],
    ),
    (
        "Product-bus",
        &[
            "ensure_product",
            "products_link",
            "search_messages_product",
            "fetch_inbox_product",
            "summarize_thread_product",
        ],
    ),
    (
        "Build-slots",
        &[
            "acquire_build_slot",
            "renew_build_slot",
            "release_build_slot",
        ],
    ),
    (
        "Infrastructure",
        &[
            "health_check",
            "ensure_project",
            "install_precommit_guard",
            "uninstall_precommit_guard",
        ],
    ),
];

/// Extract the 38 parity tools, schemas verbatim from the rmcp router.
///
/// Emits entries in `TOOL_GROUPS` order. Fails on drift: a parity name
/// missing from the live surface, or any tool outside the frozen 38 + the
/// ADR-0033 additives, is a catalog error (ADR-0007 C3).
pub fn tool_catalog() -> anyhow::Result<Vec<Value>> {
    let tools = ToolServer::tool_router().list_all();
    let mut seen: HashSet<&str> = HashSet::with_capacity(PARITY_TOOL_COUNT);
    let mut out = Vec::with_capacity(PARITY_TOOL_COUNT);
    for (group, names) in TOOL_GROUPS {
        for name in *names {
            let tool = tools
                .iter()
                .find(|t| t.name.as_ref() == *name)
                .ok_or_else(|| {
                    anyhow::anyhow!(
                        "catalog drift: tool `{name}` (group `{group}`) missing from the MCP surface"
                    )
                })?;
            seen.insert(*name);
            out.push(tool_entry(tool, group));
        }
    }
    let extras: Vec<&str> = tools
        .iter()
        .map(|t| t.name.as_ref())
        .filter(|n| !seen.contains(*n))
        .collect();
    let unexpected: Vec<&str> = extras
        .iter()
        .copied()
        .filter(|n| !additive_tools().contains(n))
        .collect();
    if !unexpected.is_empty() {
        anyhow::bail!(
            "catalog drift: tools outside the frozen 38 + additive: {unexpected:?} — \
             a new tool needs an ADR (ADR-0007 C3) and a catalog group"
        );
    }
    Ok(out)
}

/// The 25 resources as catalog entries (name, uri, description).
pub fn resource_catalog() -> Vec<Value> {
    RESOURCES
        .iter()
        .map(|(name, uri, description)| {
            json!({ "name": name, "uri": uri, "description": description })
        })
        .collect()
}

/// How one CLI command is covered on the MCP surface (ADR-0050).
#[derive(Debug, Clone, Copy)]
pub enum Cover {
    /// The MCP tools that do what the command does.
    Tools(&'static [&'static str]),
    /// No tool, and why: the command acts on the caller's own machine or
    /// process, so an MCP client has nothing to call it for.
    CliOnly(&'static str),
}

/// Every CLI command (as `toron` subcommand words) and how MCP covers it.
/// Two tests keep it whole: every CLI command has a row and every row is a
/// command (toron-cli `catalog` tests), and every live tool covers at least
/// one command (here). A new command cannot ship without an MCP answer.
pub const CLI_COVER: &[(&str, Cover)] = &[
    (
        "agent bootstrap",
        Cover::Tools(&[
            "register_agent",
            "create_agent_identity",
            "macro_start_session",
        ]),
    ),
    ("agent list", Cover::Tools(&["list_agents"])),
    ("agent mint", Cover::Tools(&["create_agent_identity"])),
    ("agent prune", Cover::Tools(&["agent_prune"])),
    ("agent rename", Cover::Tools(&["agent_rename"])),
    ("mail whois", Cover::Tools(&["whois"])),
    ("mail send", Cover::Tools(&["send_message"])),
    ("mail reply", Cover::Tools(&["reply_message"])),
    ("mail inbox", Cover::Tools(&["fetch_inbox"])),
    ("mail ack", Cover::Tools(&["acknowledge_message"])),
    ("mail read", Cover::Tools(&["mark_message_read"])),
    ("mail search", Cover::Tools(&["search_messages"])),
    ("mail thread-summarize", Cover::Tools(&["summarize_thread"])),
    (
        "mail prepare-thread",
        Cover::Tools(&["macro_prepare_thread"]),
    ),
    ("mail overseer", Cover::Tools(&["mail_overseer"])),
    (
        "mail queue",
        Cover::CliOnly(
            "the offline spool of sends this CLI could not deliver; it lives on the caller's machine",
        ),
    ),
    ("pane resolve", Cover::Tools(&["resolve_pane_identity"])),
    ("pane cleanup", Cover::Tools(&["cleanup_pane_identities"])),
    ("contact request", Cover::Tools(&["request_contact"])),
    ("contact respond", Cover::Tools(&["respond_contact"])),
    ("contact list", Cover::Tools(&["list_contacts"])),
    ("contact policy", Cover::Tools(&["set_contact_policy"])),
    (
        "contact handshake",
        Cover::Tools(&["macro_contact_handshake"]),
    ),
    ("contact captain", Cover::Tools(&["captain"])),
    (
        "reserve conflicts",
        Cover::Tools(&["check_file_reservation_conflicts"]),
    ),
    ("reserve acquire", Cover::Tools(&["file_reservation_paths"])),
    ("reserve renew", Cover::Tools(&["renew_file_reservations"])),
    (
        "reserve release",
        Cover::Tools(&["release_file_reservations"]),
    ),
    (
        "reserve force-release",
        Cover::Tools(&["force_release_file_reservation"]),
    ),
    ("reserve list", Cover::Tools(&["list_file_reservations"])),
    (
        "reserve release-by-reason",
        Cover::Tools(&["release_file_reservations_by_reason"]),
    ),
    (
        "reserve cycle",
        Cover::Tools(&["macro_file_reservation_cycle"]),
    ),
    ("reserve request-release", Cover::Tools(&["send_message"])),
    ("reserve respond", Cover::Tools(&["reply_message"])),
    (
        "reserve transfer",
        Cover::Tools(&["file_reservation_paths"]),
    ),
    (
        "reserve sweep",
        Cover::Tools(&[
            "list_file_reservations",
            "release_file_reservations_by_reason",
        ]),
    ),
    (
        "reserve with-lease",
        Cover::CliOnly("holds a lease for the life of a child process it runs"),
    ),
    ("product ensure", Cover::Tools(&["ensure_product"])),
    ("product link", Cover::Tools(&["products_link"])),
    ("product search", Cover::Tools(&["search_messages_product"])),
    ("product inbox", Cover::Tools(&["fetch_inbox_product"])),
    (
        "product summarize",
        Cover::Tools(&["summarize_thread_product"]),
    ),
    ("slot acquire", Cover::Tools(&["acquire_build_slot"])),
    ("slot renew", Cover::Tools(&["renew_build_slot"])),
    ("slot release", Cover::Tools(&["release_build_slot"])),
    ("status", Cover::Tools(&["health_check"])),
    ("project ensure", Cover::Tools(&["ensure_project"])),
    ("guard install", Cover::Tools(&["install_precommit_guard"])),
    (
        "guard uninstall",
        Cover::Tools(&["uninstall_precommit_guard"]),
    ),
    ("guard check", Cover::CliOnly("runs inside a git hook")),
    ("guard record", Cover::CliOnly("runs inside a git hook")),
    ("judgment ask", Cover::Tools(&["ask_judgment"])),
    ("next", Cover::Tools(&["next"])),
    ("ack", Cover::Tools(&["ack"])),
    ("done", Cover::Tools(&["done"])),
    ("inbox append", Cover::Tools(&["inbox_append"])),
    ("inbox send", Cover::Tools(&["inbox_send"])),
    ("inbox task", Cover::Tools(&["inbox_task"])),
    ("inbox msg", Cover::Tools(&["inbox_msg"])),
    ("inbox cursor", Cover::Tools(&["inbox_cursor"])),
    ("board post", Cover::Tools(&["board_post"])),
    ("board read", Cover::Tools(&["board_read"])),
    ("board wait", Cover::Tools(&["board_wait"])),
    ("presence publish", Cover::Tools(&["presence_publish"])),
    ("presence list", Cover::Tools(&["presence_list"])),
    ("receipt get", Cover::Tools(&["receipt_get"])),
    ("receipt list", Cover::Tools(&["receipt_list"])),
    ("receipt set", Cover::Tools(&["receipt_set"])),
    ("role pin", Cover::Tools(&["role_pin"])),
    ("role list", Cover::Tools(&["role_list"])),
    ("role clear", Cover::Tools(&["role_clear"])),
    ("ack-sla", Cover::Tools(&["ack_sla"])),
    ("channel create", Cover::Tools(&["channel_create"])),
    ("channel join", Cover::Tools(&["channel_join"])),
    ("channel leave", Cover::Tools(&["channel_leave"])),
    ("channel list", Cover::Tools(&["channel_list"])),
    ("channel members", Cover::Tools(&["channel_members"])),
    ("channel post", Cover::Tools(&["channel_post"])),
    ("channel read", Cover::Tools(&["channel_read"])),
    ("channel close", Cover::Tools(&["channel_close"])),
    ("channel purge", Cover::Tools(&["channel_purge"])),
    ("react", Cover::Tools(&["react"])),
    ("job list", Cover::Tools(&["job_list"])),
    ("job show", Cover::Tools(&["job_show"])),
    ("job claim", Cover::Tools(&["job_claim"])),
    ("job progress", Cover::Tools(&["job_progress"])),
    ("job result", Cover::Tools(&["job_result"])),
    ("job error", Cover::Tools(&["job_error"])),
    ("job cancel", Cover::Tools(&["job_cancel"])),
    ("wait", Cover::Tools(&["wait_receipt"])),
    (
        "watch",
        Cover::CliOnly(
            "a live event stream; MCP clients subscribe to toron's events stream instead",
        ),
    ),
    ("serve", Cover::CliOnly("starts the server itself")),
    (
        "catalog",
        Cover::CliOnly("writes this catalog; a build step"),
    ),
    ("config", Cover::CliOnly("edits the local config file")),
    ("metrics", Cover::CliOnly("reads the local process metrics")),
    ("bench", Cover::CliOnly("a local benchmark")),
    ("tui", Cover::CliOnly("an interactive terminal screen")),
    ("wake-report", Cover::CliOnly("reads the local wake log")),
    (
        "daemon status",
        Cover::CliOnly("manages the local toron serve service"),
    ),
    (
        "daemon start",
        Cover::CliOnly("manages the local toron serve service"),
    ),
    (
        "daemon stop",
        Cover::CliOnly("manages the local toron serve service"),
    ),
    (
        "daemon restart",
        Cover::CliOnly("manages the local toron serve service"),
    ),
    (
        "daemon install",
        Cover::CliOnly("manages the local toron serve service"),
    ),
    (
        "daemon uninstall",
        Cover::CliOnly("manages the local toron serve service"),
    ),
    (
        "events token mint",
        Cover::CliOnly("the operator mints seat tokens; the secret is shown once to them"),
    ),
    (
        "events token list",
        Cover::CliOnly("the operator manages seat tokens"),
    ),
    (
        "events token revoke",
        Cover::CliOnly("the operator manages seat tokens"),
    ),
    (
        "doctor reconstruct",
        Cover::CliOnly("rebuilds the local store offline, with toron serve stopped"),
    ),
    (
        "key generate",
        Cover::CliOnly("makes a key file on the caller's machine"),
    ),
    (
        "key inspect",
        Cover::CliOnly("reads a key file on the caller's machine"),
    ),
    ("project list", Cover::CliOnly("not built yet")),
    ("stack show", Cover::CliOnly("reads the local stack.toml")),
    ("stack init", Cover::CliOnly("writes the local stack.toml")),
    ("relay list", Cover::CliOnly("not built yet")),
    ("relay add", Cover::CliOnly("not built yet")),
    ("relay remove", Cover::CliOnly("not built yet")),
    ("relay info", Cover::CliOnly("not built yet")),
    (
        "backend list",
        Cover::CliOnly("reads the local pane backends"),
    ),
    (
        "backend status",
        Cover::CliOnly("reads the local pane backends"),
    ),
    (
        "backend default",
        Cover::CliOnly("sets the local pane backend"),
    ),
    (
        "workflow lint",
        Cover::CliOnly("checks a workflow file in the caller's checkout"),
    ),
    (
        "workflow validate",
        Cover::CliOnly("checks a workflow file in the caller's checkout"),
    ),
    (
        "workflow run",
        Cover::CliOnly("runs a workflow file from the caller's checkout"),
    ),
    (
        "workflow invoke",
        Cover::CliOnly("runs a workflow file from the caller's checkout"),
    ),
    (
        "workflow dry-run",
        Cover::CliOnly("runs a workflow file from the caller's checkout"),
    ),
    (
        "run-state replay",
        Cover::CliOnly("reads a run-state file in the caller's checkout"),
    ),
    (
        "run-state fork",
        Cover::CliOnly("writes a run-state file in the caller's checkout"),
    ),
];

/// The CLI command a tool covers first, for the catalog.
fn cli_of(tool: &str) -> Option<&'static str> {
    CLI_COVER
        .iter()
        .find(|(_, c)| matches!(c, Cover::Tools(t) if t.contains(&tool)))
        .map(|(cli, _)| *cli)
}

/// Every additive tool: the three named in [`ADDITIVE_TOOLS`], then the verb
/// tools (ADR-0050).
pub fn additive_tools() -> Vec<&'static str> {
    ADDITIVE_TOOLS
        .iter()
        .copied()
        .chain(crate::tools::verbs::VERBS.iter().map(|v| v.name))
        .collect()
}

/// The live additive tools as catalog entries (bd-5jeyj): same shape as
/// the parity rows, plus the CLI command that covers each one. The frozen
/// 38-tool table stays byte-identical (ADR-0007 C3); this section is how
/// the catalog lists ALL live tools.
pub fn additive_tool_catalog() -> anyhow::Result<Vec<Value>> {
    let tools = ToolServer::tool_router().list_all();
    let additive = additive_tools();
    let mut out = Vec::with_capacity(additive.len());
    for name in additive {
        let tool = tools
            .iter()
            .find(|t| t.name.as_ref() == name)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "catalog drift: additive tool `{name}` missing from the MCP surface"
                )
            })?;
        let cli = cli_of(name).ok_or_else(|| {
            anyhow::anyhow!("catalog drift: additive tool `{name}` has no CLI mapping")
        })?;
        let mut entry = tool_entry(tool, "Additive");
        entry["cli"] = Value::String(cli.to_string());
        out.push(entry);
    }
    Ok(out)
}

fn tool_entry(tool: &Tool, group: &str) -> Value {
    let input_schema = Value::Object((*tool.input_schema).clone());
    let output_schema = tool
        .output_schema
        .as_ref()
        .map(|s| Value::Object((**s).clone()));
    json!({
        "name": tool.name.to_string(),
        "group": group,
        "description": tool.description.clone().unwrap_or_default().to_string(),
        "input_schema": input_schema,
        "output_schema": output_schema,
        "parity": "AM-Rust 38-tool surface",
        "example": sample_schema(&input_schema),
    })
}

/// Deterministic schema-derived example payload (one sample value per
/// `properties` entry, in schema order).
fn sample_schema(schema: &Value) -> Value {
    let mut obj = Map::new();
    if let Some(props) = schema.get("properties").and_then(|p| p.as_object()) {
        for (k, v) in props {
            obj.insert(k.clone(), sample_value(v));
        }
    }
    Value::Object(obj)
}

fn sample_value(schema: &Value) -> Value {
    match schema.get("type").and_then(|t| t.as_str()) {
        Some("string") => schema
            .get("enum")
            .and_then(|e| e.as_array())
            .and_then(|e| e.first().cloned())
            .unwrap_or_else(|| Value::String("<string>".to_string())),
        Some("integer") | Some("number") => Value::from(0),
        Some("boolean") => Value::Bool(true),
        Some("array") => Value::Array(vec![
            schema.get("items").map(sample_value).unwrap_or(Value::Null),
        ]),
        Some("object") => sample_schema(schema),
        _ => Value::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every live tool covers a CLI command, and every tool a row names is
    /// live (ADR-0050). The other direction, every CLI command has a row,
    /// is toron-cli's test, which owns the clap tree.
    #[test]
    fn cli_cover_and_the_live_surface_agree() {
        let live: Vec<String> = ToolServer::tool_router()
            .list_all()
            .iter()
            .map(|t| t.name.to_string())
            .collect();
        let uncovered: Vec<&String> = live.iter().filter(|t| cli_of(t).is_none()).collect();
        assert!(
            uncovered.is_empty(),
            "tools that cover no CLI command: {uncovered:?}"
        );
        let dead: Vec<&str> = CLI_COVER
            .iter()
            .filter_map(|(_, c)| match c {
                Cover::Tools(t) => Some(*t),
                Cover::CliOnly(_) => None,
            })
            .flatten()
            .copied()
            .filter(|t| !live.iter().any(|l| l == t))
            .collect();
        assert!(
            dead.is_empty(),
            "CLI_COVER names tools that are not live: {dead:?}"
        );
        let mut paths: Vec<&str> = CLI_COVER.iter().map(|(p, _)| *p).collect();
        paths.sort_unstable();
        let n = paths.len();
        paths.dedup();
        assert_eq!(paths.len(), n, "a CLI command appears twice in CLI_COVER");
    }

    #[test]
    fn the_catalog_lists_every_live_tool() {
        let live = ToolServer::tool_router().list_all().len();
        assert_eq!(
            tool_catalog().expect("catalog").len()
                + additive_tool_catalog().expect("additive").len(),
            live
        );
    }
}
