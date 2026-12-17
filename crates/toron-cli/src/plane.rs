// governed-by: ADR-0003
// governed-by: ADR-0020
// governed-by: ADR-0023
// governed-by: ADR-0050
#![forbid(unsafe_code)]

//! The two-plane commands: channel/react (plane S), job (plane J),
//! presence (plane N), `wait`, and `watch` (plane W).
//!
//! toron serve is the only writer of its store, so every verb goes to
//! serve: channels, reactions, jobs and `wait` as one
//! [`toron_mcp::plane::PlaneVerb`] on `/v1/plane`, presence through
//! `/v1/admin`. The MCP tools of the same names call the same routes
//! (ADR-0050), so the CLI and MCP cannot drift. This module only reads
//! flags and files, fills pane defaults, and prints.
//!
//! `watch` streams from serve's `/v1/watch` the same way.
//!
//! Exit codes: 2 for a usage error (serve answers 400), 1 for a lost job
//! claim (the claim JSON is still printed), 4 for `watch --idle-exit`.

use std::path::PathBuf;

use anyhow::Context;
use serde_json::{Value, json};

use crate::cli::{
    ChannelCommand, JobCommand, JobStateArg, JobStatusArg, PresenceCommand, PresenceStateArg,
    WatchArgs,
};

/// Usage error → exit 2 (clig.dev, ADR-0003). Unknown `--as` and malformed
/// invocations clap cannot express (e.g. `--once` without `--timeout-ms`)
/// land here.
#[derive(Debug)]
pub struct UsageError(pub String);

/// Idle exit → exit 4 (extension to ADR-0003's 0/1/2/3 vocabulary). `watch
/// --live --idle-exit <secs>` gives up after N seconds with no matching
/// event: a silently-disconnected bus subscription delivers nothing AND
/// never errors (observed live as a zombie `toron watch` child whose host
/// saw a quiet workspace for 14 minutes), so the consumer's Died→respawn
/// path needs a timer, not an error it will never get.
#[derive(Debug)]
pub struct IdleExit {
    pub secs: u64,
}

impl std::fmt::Display for IdleExit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "watch --live: no event for {}s (idle exit)", self.secs)
    }
}

impl std::error::Error for IdleExit {}

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for UsageError {}

/// Pretty-print a JSON value to stdout.
fn print_json(value: &Value) -> anyhow::Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// The pane env ladders, shared with the TUI (one ladder, never two copies).
pub(crate) fn pane_project(flag: Option<&str>) -> Option<String> {
    resolve_presence_project(flag, &live_env)
}

/// Acting pin: `--as`, else AGENT_NAME.
pub(crate) fn pane_agent(flag: Option<&str>) -> Option<String> {
    resolve_presence_as(flag, &live_env)
}

/// bd-1wwc: presence flag/env resolution (functional core). Flags win;
/// blank values read as absent. `env` is a provider so tests inject a map
/// while production reads the process environment (laziness-protocol: never
/// demand what the pane already knows).
fn resolve_presence_project(
    flag: Option<&str>,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    nonblank(flag.map(str::to_string)).or_else(|| nonblank(env("TORON_PROJECT")))
}

/// `--as`, else `AGENT_NAME`. The same two rungs as `guard_agent`.
fn resolve_presence_as(flag: Option<&str>, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    nonblank(flag.map(str::to_string)).or_else(|| nonblank(env("AGENT_NAME")))
}

fn nonblank(s: Option<String>) -> Option<String> {
    s.filter(|v| !v.trim().is_empty())
}

/// Production env provider for the resolvers above.
fn live_env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

/// One plane verb on serve's `/v1/plane`: its answer, a [`UsageError`] for
/// a 400, or the refusal as an error.
async fn plane(verb: Value, extra_wait_ms: u64) -> anyhow::Result<Value> {
    let (status, v) = crate::comms::call("/v1/plane", verb, extra_wait_ms).await?;
    let error = || {
        v.get("error")
            .and_then(Value::as_str)
            .map_or_else(|| v.to_string(), str::to_owned)
    };
    match status {
        200 => Ok(v),
        400 => Err(UsageError(error()).into()),
        _ => anyhow::bail!("{}", error()),
    }
}

/// The body of one plane verb.
fn verb(verb: &str, args: Value) -> Value {
    let mut body = args;
    body["verb"] = verb.into();
    body
}

/// The array under `key` of an answer (lists print as bare arrays).
fn field(v: &Value, key: &str) -> Value {
    v.get(key).cloned().unwrap_or_else(|| json!([]))
}

const fn job_state(s: JobStateArg) -> &'static str {
    match s {
        JobStateArg::Open => "open",
        JobStateArg::Claimed => "claimed",
        JobStateArg::Done => "done",
        JobStateArg::Error => "error",
    }
}

const fn presence_state(s: PresenceStateArg) -> &'static str {
    match s {
        PresenceStateArg::Idle => "idle",
        PresenceStateArg::Working => "working",
        PresenceStateArg::Blocked => "blocked",
        PresenceStateArg::Done => "done",
    }
}

/// `--witness`: a JSON object, checked before anything is sent.
fn read_witness(path: &PathBuf) -> anyhow::Result<Value> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("read witness {}", path.display()))?;
    let value: Value =
        serde_json::from_str(&raw).with_context(|| format!("parse witness {}", path.display()))?;
    anyhow::ensure!(
        value.is_object(),
        "witness {} must be a JSON object",
        path.display()
    );
    Ok(value)
}

fn pane_project_or_fail(flag: Option<&str>) -> anyhow::Result<String> {
    pane_project(flag).ok_or_else(|| {
        anyhow::anyhow!("pass --project or export TORON_PROJECT (no project in flags or pane env)")
    })
}

async fn channel(cmd: &ChannelCommand) -> anyhow::Result<()> {
    let act = |v: &str, id: &str, project: &str, who: &str| {
        verb(v, json!({ "project": project, "who": who, "channel": id }))
    };
    let out = match cmd {
        ChannelCommand::Create(a) => {
            plane(
                verb(
                    "channel_create",
                    json!({ "project": a.project, "who": a.as_name, "channel": a.id,
                        "name": a.name, "private": a.private }),
                ),
                0,
            )
            .await?
        }
        ChannelCommand::Join(a) => {
            let mut body = act("channel_join", &a.id, &a.project, &a.as_name);
            body["if_missing"] = a.if_missing.into();
            plane(body, 0).await?
        }
        ChannelCommand::Leave(a) => {
            plane(act("channel_leave", &a.id, &a.project, &a.as_name), 0).await?
        }
        ChannelCommand::Close(a) => {
            plane(act("channel_close", &a.id, &a.project, &a.as_name), 0).await?
        }
        ChannelCommand::Purge(a) => {
            plane(act("channel_purge", &a.id, &a.project, &a.as_name), 0).await?
        }
        ChannelCommand::List(a) => field(
            &plane(
                verb(
                    "channel_list",
                    json!({ "project": a.project, "who": a.as_name, "all": a.all }),
                ),
                0,
            )
            .await?,
            "channels",
        ),
        ChannelCommand::Members(a) => {
            plane(
                verb(
                    "channel_members",
                    json!({ "project": a.project, "channel": a.id }),
                ),
                0,
            )
            .await?
        }
        ChannelCommand::Post(a) => {
            let (body, split) = match (&a.body, &a.file) {
                (Some(b), None) => (b.clone(), false),
                (None, Some(f)) => (
                    std::fs::read_to_string(f)
                        .with_context(|| format!("reading {}", f.display()))?,
                    true,
                ),
                (Some(_), Some(_)) => anyhow::bail!("--body and --file are mutually exclusive"),
                (None, None) => anyhow::bail!("provide --body or --file <path>"),
            };
            let wait_ms = a.wait_ack.map_or(0, |s| s.saturating_mul(1000));
            let v = plane(
                verb(
                    "channel_post",
                    json!({ "project": a.project, "who": a.as_name, "channel": a.id, "body": body,
                            "split": split, "mention": a.mention, "wait_ack": a.wait_ack }),
                ),
                wait_ms,
            )
            .await?;
            let posts = field(&v, "posts");
            let posts = posts.as_array().map(Vec::as_slice).unwrap_or_default();
            for post in posts {
                print_json(post)?;
            }
            if posts.len() > 1 {
                eprintln!("posted {n} chunks ((1/{n})-marked thread)", n = posts.len());
            }
            return Ok(());
        }
        ChannelCommand::Read(a) => {
            let v = plane(
                verb(
                    "channel_read",
                    json!({ "project": a.project, "who": a.as_name, "channel": a.id,
                            "limit": a.limit, "since": a.since, "author": a.author }),
                ),
                0,
            )
            .await?;
            if a.author.is_some() {
                v
            } else {
                field(&v, "events")
            }
        }
    };
    print_json(&out)
}

async fn job(cmd: &JobCommand) -> anyhow::Result<()> {
    let act = |v: &str, id: &str, project: &str, who: &str| {
        verb(v, json!({ "project": project, "who": who, "job_id": id }))
    };
    let out = match cmd {
        JobCommand::List(a) => field(
            &plane(
                verb(
                    "job_list",
                    json!({ "project": a.project, "who": a.as_name, "assignee": a.assignee,
                            "state": a.state.map(job_state) }),
                ),
                0,
            )
            .await?,
            "jobs",
        ),
        JobCommand::Show(a) => {
            plane(
                verb(
                    "job_show",
                    json!({ "project": a.project, "job_id": a.job_id }),
                ),
                0,
            )
            .await?
        }
        JobCommand::Claim(a) => {
            let v = plane(act("job_claim", &a.job_id, &a.project, &a.as_name), 0).await?;
            print_json(&v)?;
            if v["won"].as_bool() == Some(true) {
                return Ok(());
            }
            anyhow::bail!(
                "job claim lost: {} already claimed {}",
                v["winner"].as_str().unwrap_or("another agent"),
                a.job_id
            );
        }
        JobCommand::Progress(a) => {
            let mut body = act("job_progress", &a.job_id, &a.project, &a.as_name);
            body["body"] = a.body.clone().into();
            plane(body, 0).await?
        }
        JobCommand::Result(a) => {
            let witness = a.witness.as_ref().map(read_witness).transpose()?;
            let mut body = act("job_result", &a.job_id, &a.project, &a.as_name);
            body["status"] = match a.status {
                JobStatusArg::Ok => "ok",
                JobStatusArg::Failed => "failed",
            }
            .into();
            body["body"] = json!(a.body);
            body["witness"] = json!(witness);
            plane(body, 0).await?
        }
        JobCommand::Error(a) => {
            let mut body = act("job_error", &a.job_id, &a.project, &a.as_name);
            body["message"] = a.message.clone().into();
            plane(body, 0).await?
        }
        JobCommand::Cancel(a) => {
            plane(act("job_cancel", &a.job_id, &a.project, &a.as_name), 0).await?
        }
    };
    print_json(&out)
}

async fn presence(cmd: &PresenceCommand) -> anyhow::Result<()> {
    let out = match cmd {
        PresenceCommand::Publish(a) => {
            let project = pane_project_or_fail(a.project.as_deref())?;
            let pin = pane_agent(a.as_name.as_deref()).ok_or_else(|| {
                anyhow::anyhow!("pass --as or export AGENT_NAME (no pin in flags or pane env)")
            })?;
            crate::comms::admin(
                None,
                json!({ "verb": "presence_publish", "project": project, "pin": pin,
                        "state": presence_state(a.state), "status": a.status }),
            )
            .await?
        }
        PresenceCommand::List(a) => {
            let project = pane_project_or_fail(a.project.as_deref())?;
            field(
                &crate::comms::admin(None, json!({ "verb": "presence_list", "project": project }))
                    .await?,
                "rows",
            )
        }
    };
    print_json(&out)
}

/// `wait --corr`: serve blocks until the receipt lands (0 waits without limit).
async fn wait(a: &crate::cli::WaitArgs) -> anyhow::Result<()> {
    let timeout = a.timeout.unwrap_or(30);
    let extra_ms = if timeout == 0 {
        u64::MAX / 4
    } else {
        timeout * 1000
    };
    let v = plane(
        verb(
            "wait",
            json!({ "project": a.project, "corr": a.corr, "timeout": timeout }),
        ),
        extra_ms,
    )
    .await?;
    println!("{}", serde_json::to_string(&v)?);
    Ok(())
}

/// `watch`: the watch runs on serve (`POST /v1/watch`), or on the embedded
/// store when no serve runs. Event lines print as NDJSON; `--once` exits 1
/// on its deadline, `--idle-exit` maps to exit 4.
async fn watch(a: &WatchArgs) -> anyhow::Result<()> {
    use toron_mcp::watch::{LIVE_LINE, WatchEnd, WatchSpec};
    let spec = WatchSpec {
        project: a.project.clone(),
        as_name: a.as_name.clone(),
        kinds: a.kinds.clone(),
        channel: a.channel.clone(),
        once: !a.live && a.once,
        timeout_ms: a.timeout_ms,
        idle_exit: a.idle_exit,
    };
    eprintln!("watching kinds={}", a.kinds);
    let end = crate::comms::V1::resolve()
        .await?
        .watch(spec, |line| {
            if line != LIVE_LINE {
                println!("{line}");
            }
        })
        .await?;
    match end {
        Some(WatchEnd::Timeout) => {
            eprintln!("watch: timeout");
            std::process::exit(1);
        }
        Some(WatchEnd::Idle(secs)) => Err(IdleExit { secs }.into()),
        Some(WatchEnd::Closed) => {
            eprintln!("watch: subscription closed");
            Ok(())
        }
        Some(WatchEnd::Done) | None => Ok(()),
    }
}

/// Run one two-plane command; every verb goes to serve.
#[tokio::main]
pub async fn run_plane_command(command: &crate::cli::Command) -> anyhow::Result<()> {
    match command {
        crate::cli::Command::Channel(cmd) => channel(cmd).await,
        crate::cli::Command::React(a) => print_json(
            &plane(
                verb(
                    "react",
                    json!({ "project": a.project, "who": a.as_name, "to": a.to,
                            "emoji": a.emoji, "channel": a.channel }),
                ),
                0,
            )
            .await?,
        ),
        crate::cli::Command::Job(cmd) => job(cmd).await,
        crate::cli::Command::Presence(cmd) => presence(cmd).await,
        crate::cli::Command::Wait(a) => wait(a).await,
        crate::cli::Command::Watch(a) => watch(a).await,
        _ => anyhow::bail!("not a two-plane command"),
    }
}

#[cfg(test)]
mod presence_env_tests {
    use super::{resolve_presence_as, resolve_presence_project};
    use std::collections::HashMap;

    fn env_map(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    fn lookup(map: &HashMap<String, String>) -> impl Fn(&str) -> Option<String> + '_ {
        move |k: &str| map.get(k).cloned()
    }

    #[test]
    fn presence_project_precedence() {
        for (flag, env, want) in [
            (
                Some("flag-proj"),
                vec![("TORON_PROJECT", "env-proj")],
                Some("flag-proj"),
            ),
            (None, vec![("TORON_PROJECT", "env-proj")], Some("env-proj")),
            (None, vec![("TORON_PROJECT", "  ")], None),
        ] {
            assert_eq!(
                resolve_presence_project(flag, &lookup(&env_map(&env))),
                want.map(str::to_string),
                "flag={flag:?} env={env:?}"
            );
        }
    }

    #[test]
    fn presence_project_and_as_precedence() {
        assert_eq!(resolve_presence_project(None, &lookup(&env_map(&[]))), None);
        for (flag, env, want) in [
            (
                Some("FlagPin"),
                vec![("AGENT_NAME", "EnvPin")],
                Some("FlagPin"),
            ),
            (
                None,
                vec![
                    ("TORON_AGENT", "OldPin"),
                    ("FLYWHEEL_MAIL_AS", "MailPin"),
                    ("AGENT_NAME", "AgentPin"),
                ],
                Some("AgentPin"),
            ),
            (
                None,
                vec![("TORON_AGENT", "OldPin"), ("FLYWHEEL_MAIL_AS", "MailPin")],
                None,
            ),
            (None, vec![("AGENT_NAME", "AgentPin")], Some("AgentPin")),
            (None, vec![], None),
        ] {
            assert_eq!(
                resolve_presence_as(flag, &lookup(&env_map(&env))),
                want.map(str::to_string),
                "flag={flag:?} env={env:?}"
            );
        }
    }
}
