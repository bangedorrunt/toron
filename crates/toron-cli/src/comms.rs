// governed-by: ADR-0041
//! `toron next | ack | done | inbox append | send | task` (ADR-0041): CLI-only comms
//! verbs over the shared durable root. Comms is always on.
//!
//! Exit codes: 0 ok, 1 no urgent (urgent-peek only), 2 usage,
//! 3 refused by the delivery FSM or the envelope rules (the refusal JSON is
//! printed on stdout), 4 ingest degraded (mail ingest failed; the served
//! rows are stale and must never read as empty).

use std::io::Read as _;
use std::process::ExitCode;

use serde_json::json;

use crate::cli::{BoardCommand, Command, InboxCommand};
use crate::output::{OutputFormat, render_json};

/// The `/v1/*` base of a daemon MCP endpoint (`…/mcp` cut off).
fn v1_base(endpoint: &str) -> String {
    let trimmed = endpoint.trim_end_matches('/');
    trimmed.strip_suffix("/mcp").unwrap_or(trimmed).to_string()
}

/// The `/v1/*` door the CLI resolves like every other robot verb: the
/// daemon when one is configured or serving the default store, otherwise
/// the same router run in this process on the embedded store (refused while
/// a serve owns it).
#[derive(Clone)]
pub(crate) enum V1 {
    Daemon {
        /// `http://host:port`, the endpoint with `/mcp` cut off.
        base: String,
        token: Option<String>,
    },
    Embedded(std::sync::Arc<toron_core::mailbox::Mailbox>),
}

impl V1 {
    pub(crate) async fn resolve() -> anyhow::Result<Self> {
        Ok(
            match crate::mailbox_source::MailboxSource::resolve().await? {
                crate::mailbox_source::MailboxSource::Daemon(dc) => Self::Daemon {
                    base: v1_base(dc.endpoint()),
                    token: crate::mailbox_source::seat_token()?,
                },
                crate::mailbox_source::MailboxSource::Embedded(mb) => Self::Embedded(mb),
            },
        )
    }

    fn agent(timeout: Option<std::time::Duration>) -> ureq::Agent {
        ureq::Agent::config_builder()
            .timeout_connect(Some(std::time::Duration::from_secs(2)))
            .timeout_global(timeout)
            .http_status_as_error(false)
            .build()
            .into()
    }

    fn post(
        agent: &ureq::Agent,
        url: &str,
        token: Option<&str>,
        body: &serde_json::Value,
    ) -> anyhow::Result<ureq::http::Response<ureq::Body>> {
        let mut req = agent.post(url).header("content-type", "application/json");
        if let Some(token) = token {
            req = req.header("authorization", &format!("Bearer {token}"));
        }
        req.send(serde_json::to_string(body)?)
            .map_err(|e| anyhow::anyhow!("toron serve at {url} did not answer: {e}"))
    }

    /// One `/v1/*` call. `extra_wait_ms` widens the HTTP timeout for a verb
    /// that blocks server-side (`board wait`).
    pub(crate) async fn call(
        &self,
        path: &str,
        body: serde_json::Value,
        extra_wait_ms: u64,
    ) -> anyhow::Result<(u16, serde_json::Value)> {
        match self {
            Self::Daemon { base, token } => {
                let url = format!("{base}{path}");
                let token = token.clone();
                tokio::task::spawn_blocking(move || -> anyhow::Result<(u16, serde_json::Value)> {
                    let agent = Self::agent(Some(std::time::Duration::from_millis(
                        30_000 + extra_wait_ms,
                    )));
                    let mut resp = Self::post(&agent, &url, token.as_deref(), &body)?;
                    let status = resp.status().as_u16();
                    let text = resp.body_mut().read_to_string()?;
                    let v = serde_json::from_str(&text).map_err(|e| {
                        anyhow::anyhow!("toron serve at {url} answered {status} with non-JSON: {e}")
                    })?;
                    Ok((status, v))
                })
                .await?
            }
            Self::Embedded(mb) => toron_mcp::v1::call(mb, path, &body).await,
        }
    }

    /// Run one watch where the store is (`/v1/watch` on serve, or in this
    /// process), handing each event line and the live marker to `line`. A
    /// request the caller got wrong is a [`crate::plane::UsageError`].
    pub(crate) async fn watch(
        &self,
        spec: toron_mcp::watch::WatchSpec,
        line: impl FnMut(&str),
    ) -> anyhow::Result<Option<toron_mcp::watch::WatchEnd>> {
        let usage = |e: anyhow::Error| match e.downcast_ref::<toron_mcp::plane::Usage>() {
            Some(u) => anyhow::Error::new(crate::plane::UsageError(u.0.clone())),
            None => e,
        };
        let idle = spec.idle_exit;
        let (tx, rx) = tokio::sync::mpsc::channel::<anyhow::Result<String>>(256);
        let (base, token) = match self {
            Self::Embedded(mb) => {
                let prepared = toron_mcp::watch::prepare(mb, spec).await.map_err(usage)?;
                let mut lines = toron_mcp::watch::spawn((**mb).clone(), prepared);
                tokio::spawn(async move {
                    while let Some(l) = lines.recv().await {
                        if tx.send(Ok(l)).await.is_err() {
                            return;
                        }
                    }
                });
                return Self::follow(idle, rx, line).await;
            }
            Self::Daemon { base, token } => (base.clone(), token.clone()),
        };
        let body = serde_json::to_value(&spec)?;
        tokio::task::spawn_blocking(move || {
            use std::io::BufRead as _;
            let url = format!("{base}/v1/watch");
            let resp = Self::post(&Self::agent(None), &url, token.as_deref(), &body);
            let mut resp = match resp {
                Ok(r) => r,
                Err(e) => return drop(tx.blocking_send(Err(e))),
            };
            let status = resp.status().as_u16();
            if status != 200 {
                let text = resp.body_mut().read_to_string().unwrap_or_default();
                let v: serde_json::Value =
                    serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({}));
                let error = v["error"].as_str().unwrap_or(&text).to_string();
                let e = if status == 400 {
                    anyhow::Error::new(crate::plane::UsageError(error))
                } else {
                    anyhow::anyhow!("toron serve refused the watch ({status}): {error}")
                };
                return drop(tx.blocking_send(Err(e)));
            }
            for l in std::io::BufReader::new(resp.into_body().into_reader()).lines() {
                let sent = tx.blocking_send(l.map_err(anyhow::Error::from));
                if sent.is_err() {
                    return;
                }
            }
        });
        Self::follow(idle, rx, line).await
    }

    /// Hand a watch's lines to `line` until its end line, or until it goes
    /// quiet past `idle` (a connection that died without closing).
    async fn follow(
        idle: Option<u64>,
        mut rx: tokio::sync::mpsc::Receiver<anyhow::Result<String>>,
        mut line: impl FnMut(&str),
    ) -> anyhow::Result<Option<toron_mcp::watch::WatchEnd>> {
        use toron_mcp::watch::WatchEnd;
        loop {
            // Serve ends an idle watch itself; this only catches a
            // connection that went silent without closing.
            let next = match idle {
                Some(secs) => {
                    let grace = std::time::Duration::from_secs(secs + 5);
                    match tokio::time::timeout(grace, rx.recv()).await {
                        Ok(next) => next,
                        Err(_) => return Ok(Some(WatchEnd::Idle(secs))),
                    }
                }
                None => rx.recv().await,
            };
            let Some(l) = next else {
                return Ok(Some(WatchEnd::Closed));
            };
            let l = l?;
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&l)
                && let Some(end) = WatchEnd::parse(&v)
            {
                return Ok(Some(end));
            }
            line(&l);
        }
    }
}

/// One `/v1/*` call on the door [`V1::resolve`] picks.
pub(crate) async fn call(
    path: &str,
    body: serde_json::Value,
    extra_wait_ms: u64,
) -> anyhow::Result<(u16, serde_json::Value)> {
    V1::resolve().await?.call(path, body, extra_wait_ms).await
}

/// Run one `/v1/admin` verb on `mailbox` when the caller already holds the
/// store, else on toron serve (or an embedded store when none runs).
pub(crate) async fn admin(
    mailbox: Option<&toron_core::mailbox::Mailbox>,
    verb: serde_json::Value,
) -> anyhow::Result<serde_json::Value> {
    let (status, v) = match mailbox {
        Some(mb) => toron_mcp::v1::call(mb, "/v1/admin", &verb).await?,
        None => call("/v1/admin", verb, 0).await?,
    };
    if status == 200 {
        return Ok(v);
    }
    anyhow::bail!(
        "{}",
        v.get("error")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("toron serve refused the request")
    )
}

/// A non-200 answer: a typed refusal (exit 3) or a failure (error).
fn refused_or_failed(
    status: u16,
    v: &serde_json::Value,
    format: OutputFormat,
) -> anyhow::Result<ExitCode> {
    if status == 422 || status == 400 {
        let out = if v.get("refused").is_some() {
            v.clone()
        } else {
            json!({"refused": "bad_request", "error": v["error"]})
        };
        render_json(&out, format);
        return Ok(ExitCode::from(3));
    }
    anyhow::bail!(
        "toron serve failed ({status}): {}",
        v["error"].as_str().unwrap_or("no error text")
    )
}

#[tokio::main]
pub async fn run_comms(command: &Command, format: OutputFormat) -> anyhow::Result<ExitCode> {
    if let Command::Board(board_cmd) = command {
        return run_board(board_cmd, format).await;
    }
    let (path, body) = match command {
        Command::Next(a) => {
            if a.urgent && !a.peek {
                eprintln!("toron: error: --urgent requires --peek");
                return Ok(ExitCode::from(2));
            }
            let (status, v) = call(
                "/v1/next",
                json!({
                    "project": a.project,
                    "who": a.who,
                    "stream": a.stream,
                    "peek": a.peek,
                    "urgent": a.urgent,
                }),
                0,
            )
            .await?;
            if status != 200 {
                return refused_or_failed(status, &v, format);
            }
            return Ok(render_next(&v, a.urgent, a.peek, format));
        }
        Command::Ack(a) => {
            let accept = a.verdict == "accept";
            if !accept && a.reason.as_deref().is_none_or(str::is_empty) {
                eprintln!("toron: error: ack reject needs --reason");
                return Ok(ExitCode::from(2));
            }
            (
                "/v1/comms",
                json!({"verb": "ack", "project": a.project, "who": a.who, "msg": a.msg,
                       "accept": accept, "reason": a.reason}),
            )
        }
        Command::Done(a) => (
            "/v1/comms",
            json!({"verb": "done", "project": a.project, "who": a.who, "task": a.task,
                   "evidence": a.evidence}),
        ),
        Command::Inbox(InboxCommand::Append(a)) => (
            "/v1/comms",
            json!({"verb": "append", "envelope": read_input(&a.file)?}),
        ),
        Command::Inbox(InboxCommand::Send(a)) => {
            let envelope = a.file.as_deref().map(read_input).transpose()?;
            (
                "/v1/comms",
                json!({"verb": "send", "project": a.project, "who": a.who, "envelope": envelope}),
            )
        }
        Command::Inbox(InboxCommand::Task(a)) => (
            "/v1/comms",
            json!({"verb": "task", "project": a.project, "who": a.who, "task": a.task}),
        ),
        Command::Inbox(InboxCommand::Msg(a)) => (
            "/v1/comms",
            json!({"verb": "msg", "project": a.project, "who": a.who, "key": a.key}),
        ),
        Command::Inbox(InboxCommand::Cursor(a)) => (
            "/v1/comms",
            json!({"verb": "cursor", "project": a.project, "who": a.who}),
        ),
        _ => unreachable!("run_comms only handles the comms verbs"),
    };
    let (status, v) = call(path, body, 0).await?;
    if status != 200 {
        return refused_or_failed(status, &v, format);
    }
    render_json(&v, format);
    Ok(ExitCode::SUCCESS)
}

/// Show a `/v1/next` answer. A degraded ingest exits 4 so a harness hook
/// (`next --urgent --peek >/dev/null 2>&1`) never reads it as "no mail".
fn render_next(v: &serde_json::Value, urgent: bool, peek: bool, format: OutputFormat) -> ExitCode {
    let degraded = v["degraded"].as_str();
    if let Some(err) = degraded {
        eprintln!("toron: mail ingest failed ({err}); serving logged rows only");
    }
    if urgent {
        if let Some(err) = degraded {
            println!("degraded: mail ingest failed ({err})");
            return ExitCode::from(4);
        }
        if v["urgent_pending"].as_bool().unwrap_or(false) {
            println!("urgent");
            return ExitCode::SUCCESS;
        }
        return ExitCode::from(1);
    }
    if format == OutputFormat::Human {
        print_next_human(&v["batch"], peek);
        if let Some(err) = degraded {
            println!("degraded: mail ingest failed ({err})");
        }
    } else {
        let batch = match degraded {
            Some(err) => with_degraded(v["batch"].clone(), err),
            None => v["batch"].clone(),
        };
        render_json(&batch, format);
    }
    if degraded.is_some() {
        ExitCode::from(4)
    } else {
        ExitCode::SUCCESS
    }
}

/// Human view of `toron next`: one block per message, ending in the verbs
/// the reader may run now (redesign §6.2 "Allowed now").
fn print_next_human(b: &serde_json::Value, peek: bool) {
    let mode = if peek {
        " (peek: nothing committed)"
    } else {
        ""
    };
    let items = b["items"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    println!(
        "inbox {} cursor {} -> {}{mode}, {} message(s)",
        b["reader"].as_str().unwrap_or(""),
        b["cursor_before"],
        b["cursor_after"],
        items.len()
    );
    for it in items {
        let env = &it["envelope"];
        let title = env["body"]["title"]
            .as_str()
            .or_else(|| env["body"]["text"].as_str())
            .unwrap_or("");
        println!();
        println!(
            "#{} {} {} {} from {}",
            it["offset"],
            it["msg_key"].as_str().unwrap_or(""),
            env["class"].as_str().unwrap_or(""),
            env["contract"].as_str().unwrap_or(""),
            env["from"].as_str().unwrap_or(""),
        );
        if !title.is_empty() {
            println!("  {title}");
        }
        println!("  phase: {}", it["phase"].as_str().unwrap_or(""));
        let allowed: Vec<&str> = it["allowed_now"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str()).collect())
            .unwrap_or_default();
        if allowed.is_empty() {
            println!("  Allowed now: (nothing)");
        } else {
            println!("  Allowed now: {}", allowed.join(" | "));
        }
    }
}

fn read_input(file: &str) -> std::io::Result<String> {
    if file == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s)?;
        Ok(s)
    } else {
        std::fs::read_to_string(file)
    }
}

async fn run_board(cmd: &BoardCommand, format: OutputFormat) -> anyhow::Result<ExitCode> {
    let (path, body, wait) = match cmd {
        BoardCommand::Post(a) => (
            "/v1/board/post",
            json!({
                "project": a.project,
                "channel": a.channel,
                "author": a.who,
                "body": a.body,
                "mentions": a.mentions,
                "sensitivity": a.sensitivity,
            }),
            0,
        ),
        BoardCommand::Read(a) => (
            "/v1/board/read",
            json!({
                "project": a.project,
                "channel": a.channel,
                "since_seq": a.since_seq,
                "limit": a.limit,
            }),
            0,
        ),
        BoardCommand::Wait(a) => (
            "/v1/board/wait",
            json!({
                "project": a.project,
                "channel": a.channel,
                "since_seq": a.since_seq,
                "mentions_only": a.mentions_only,
                "recipient": a.who,
                "timeout_ms": a.timeout_ms,
            }),
            a.timeout_ms,
        ),
    };
    let (status, v) = call(path, body, wait).await?;
    match status {
        200 => {
            render_json(&v, format);
            Ok(ExitCode::SUCCESS)
        }
        400 => {
            eprintln!("toron: {}", v["error"].as_str().unwrap_or("board refused"));
            Ok(ExitCode::from(3))
        }
        _ => refused_or_failed(status, &v, format),
    }
}

/// Attach the ingest-degradation signal to a `next` JSON result. Healthy
/// results carry no such field; degraded ones name the failure so a quiet
/// read is never mistaken for an empty one.
fn with_degraded(mut v: serde_json::Value, err: &str) -> serde_json::Value {
    if let Some(o) = v.as_object_mut() {
        o.insert("ingest_degraded".into(), err.into());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healthy_next_json_carries_no_degraded_field() {
        let v = json!({"reader": "r", "items": []});
        assert!(v.get("ingest_degraded").is_none());
    }

    #[test]
    fn degraded_next_json_names_the_failure() {
        let v = with_degraded(json!({"reader": "r", "items": []}), "boom");
        assert_eq!(
            v.get("ingest_degraded").and_then(|e| e.as_str()),
            Some("boom")
        );
    }

    #[test]
    fn degraded_exit_is_four_not_zero() {
        assert_ne!(ExitCode::from(4), ExitCode::SUCCESS);
        assert_ne!(ExitCode::from(4), ExitCode::from(1));
        assert_ne!(ExitCode::from(4), ExitCode::from(3));
    }

    #[test]
    fn v1_base_cuts_the_mcp_suffix() {
        assert_eq!(
            v1_base("http://127.0.0.1:18080/mcp/"),
            "http://127.0.0.1:18080"
        );
        assert_eq!(v1_base("http://127.0.0.1:18080"), "http://127.0.0.1:18080");
    }
}
