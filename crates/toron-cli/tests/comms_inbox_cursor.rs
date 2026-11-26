// governed-by: ADR-0041
//! `toron inbox cursor` through the real binary (bd-yc6jf).
//!
//! Hermetic: the environment is cleared and HOME, XDG and the data dir are a
//! throwaway directory per test. A fresh reader's committed pull cursor is 0,
//! served with a stable JSON shape the doorbell ring guard can take as the
//! one notion of consumed.

use std::path::{Path, PathBuf};
use std::process::Output;

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "toron-inbox-cursor-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn toron(dir: &Path, args: &[&str]) -> Output {
    let mut cmd = toron_core::testkit::toron_command_clean(env!("CARGO_BIN_EXE_toron"));
    cmd.env("HOME", dir)
        .env("XDG_DATA_HOME", dir.join("xdg-data"))
        .env("XDG_STATE_HOME", dir.join("xdg-state"))
        .env("XDG_CONFIG_HOME", dir.join("xdg-config"))
        .env("TORON_DATA_DIR", dir.join("data"))
        .env("TORON_MCP_DATA_DIR", dir.join("data"))
        .env("TORON_COMMS_INBOX", "1")
        .current_dir(dir)
        .args(args)
        .arg("--json");
    cmd.output().expect("run toron")
}

fn json(o: &Output) -> serde_json::Value {
    serde_json::from_slice(&o.stdout).unwrap_or_else(|_| {
        panic!(
            "not JSON (exit {:?}): {} | {}",
            o.status.code(),
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        )
    })
}

#[test]
fn a_fresh_reader_cursor_is_zero() {
    let dir = scratch("cold");
    let out = toron(
        &dir,
        &["inbox", "cursor", "--project", "demo", "--as", "BlueLake"],
    );
    assert!(
        out.status.success(),
        "cursor is read-only: {} | {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json(&out);
    assert_eq!(v["project"], "demo");
    assert_eq!(v["agent"], "BlueLake");
    assert_eq!(v["cursor_us"], 0, "cold start reads zero: {v}");
    assert_eq!(
        v["cursor_id"], "",
        "no last-read message on a cold start: {v}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

fn ok(o: &Output) -> serde_json::Value {
    assert!(
        o.status.success(),
        "exit {:?}: {} | {}",
        o.status.code(),
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    json(o)
}

const NOW_US: i64 = 1_700_000_000_500_000;

/// Seed one read mail and one later unread mail in the same second, in the
/// CLI's durable root. The fixed clock makes the shared second deterministic.
fn seed_same_second(dir: &Path) -> (String, String) {
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    tokio::runtime::Runtime::new().unwrap().block_on(async {
        use std::sync::Arc;
        use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
        use toron_core::index::{schema, writer::FakeClock};
        use toron_core::mailbox::{FetchInbox, Mailbox, SendMessage};
        use toron_core::nostr::identity::AgentProfile;

        let db = data.join("index.sqlite");
        let pool = schema::connect(db.to_str().unwrap()).await.unwrap();
        schema::migrate(&pool).await.unwrap();
        let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
            .await
            .unwrap();
        let mailbox = Mailbox::new(Arc::new(bus), data.clone(), None)
            .with_index_pool(pool)
            .with_clock(Arc::new(FakeClock::new(NOW_US)));
        for name in ["SenderCID", "ReaderCID"] {
            mailbox
                .register_agent(
                    "demo",
                    &AgentProfile {
                        name: name.into(),
                        program: Some("opencode".into()),
                        model: None,
                        persona: None,
                        task_description: None,
                    },
                )
                .await
                .unwrap_or_else(|e| panic!("register {name}: {e}"));
        }
        let send = |subject: &str| SendMessage {
            project_slug: "demo".into(),
            sender_name: "SenderCID".into(),
            to: vec!["ReaderCID".into()],
            subject: subject.into(),
            body_md: "cursor probe".into(),
            ..Default::default()
        };
        let fi = FetchInbox {
            project_slug: "demo".into(),
            agent_name: "ReaderCID".into(),
            ..Default::default()
        };
        mailbox.send_message(&send("first")).await.unwrap();
        let rows = mailbox.fetch_inbox(&fi).await.unwrap();
        let first_id = rows[0].id.clone();
        assert_eq!(rows[0].created_ts_us, NOW_US);
        mailbox
            .note_committed_read("demo", "ReaderCID")
            .await
            .unwrap();
        for i in 0..16 {
            mailbox
                .send_message(&send(&format!("later-{i}")))
                .await
                .unwrap();
            let rows = mailbox.fetch_inbox(&fi).await.unwrap();
            if let Some(m) = rows
                .iter()
                .find(|m| m.created_ts_us == NOW_US && m.id.as_str() > first_id.as_str())
            {
                return (first_id, m.id.clone());
            }
        }
        panic!("no later rumor id in the same second");
    })
}

/// bd-686h: two mails in one second; after a pull reads the first, the CLI
/// answer still names it and the `(created_us, id)` pair leaves the later one
/// unread.
#[test]
fn inbox_cursor_same_second_read_names_only_the_first_message() {
    let dir = scratch("same-second");
    let (first_id, later_id) = seed_same_second(&dir);
    let answer = ok(&toron(
        &dir,
        &["inbox", "cursor", "--project", "demo", "--as", "ReaderCID"],
    ));
    assert_eq!(answer["cursor_us"], NOW_US);
    assert_eq!(answer["cursor_id"], first_id);
    assert!(
        (NOW_US, later_id.as_str()) > (NOW_US, answer["cursor_id"].as_str().unwrap()),
        "(created_us, id) says the later mail is unread"
    );
    std::fs::remove_dir_all(&dir).ok();
}
