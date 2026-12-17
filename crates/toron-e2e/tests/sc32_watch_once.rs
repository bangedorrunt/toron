// governed-by: ADR-0020
#![forbid(unsafe_code)]

//! SC-32 — Watch --once (ADR-0020 §6.2).
//!
//! With toron serve running, process 1: `toron watch --kinds 9 --channel
//! <id> --once --timeout-ms 15000` streams from serve's `/v1/watch`.
//! Process 2 (after the watch is listening): `toron channel post`.
//! Process 1 exits 0, stdout JSON `kind == 9`.
//!
//! With no serve, a watch with no post times out: exit 1.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Output, Stdio};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
use toron_core::index::schema;
use toron_core::mailbox::Mailbox;
use toron_core::nostr::identity::AgentProfile;

const PROJECT: &str = "crew-demo";
const CHANNEL: &str = "steer-sc32";
const A: &str = "flywheel-toron-coder";
const B: &str = "flywheel-toron-coder2";

mod common;

fn toron_bin() -> PathBuf {
    common::toron_bin()
}

/// Where a command finds the store: its root (embedded) or a serve's address.
enum Store<'a> {
    Root(&'a Path),
    Served(&'a str),
}

fn command(store: &Store<'_>) -> std::process::Command {
    let mut cmd = toron_core::testkit::toron_command(toron_bin());
    match store {
        Store::Root(dir) => cmd
            .env("TORON_MCP_DATA_DIR", dir)
            .env_remove("TORON_MCP_URL"),
        Store::Served(url) => cmd
            .env("TORON_MCP_URL", url)
            .env_remove("TORON_MCP_DATA_DIR"),
    };
    cmd
}

fn run(store: &Store<'_>, args: &[&str]) -> Output {
    command(store)
        .args(args)
        .arg("--json")
        .output()
        .expect("spawn toron")
}

fn exit_code(out: &Output) -> i32 {
    out.status.code().unwrap_or(-1)
}

/// Kills the serve when the test ends, pass or fail.
struct Serve(Child);

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Start `toron serve` on `data_dir`; returns it and its `/mcp` address.
fn boot_serve(data_dir: &Path) -> (Serve, String) {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .expect("free port");
    let child = toron_core::testkit::toron_command(toron_bin())
        .args(["serve", "--mcp-http", &format!("127.0.0.1:{port}")])
        .env("TORON_MCP_DATA_DIR", data_dir)
        .env("RUST_LOG", "error")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn toron serve");
    let serve = Serve(child);
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    while std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(
            std::time::Instant::now() < deadline,
            "serve did not start listening on :{port}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    (serve, format!("http://127.0.0.1:{port}/mcp"))
}

/// Spawn watch in the background (process 1). Returns the child and a
/// reader that captures its stderr once it exits.
fn spawn_watch(store: &Store<'_>, timeout_ms: &str) -> (Child, std::thread::JoinHandle<String>) {
    let mut child = command(store)
        .args([
            "watch",
            "--project",
            PROJECT,
            "--as",
            B,
            "--channel",
            CHANNEL,
            "--kinds",
            "9",
            "--once",
            "--timeout-ms",
            timeout_ms,
        ])
        .arg("--json")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn watch");
    let mut stderr = child.stderr.take().expect("watch stderr");
    let reader = std::thread::spawn(move || {
        let mut buf = String::new();
        let _ = stderr.read_to_string(&mut buf);
        buf
    });
    (child, reader)
}

/// Register `names` in a fresh store, before any serve owns it.
async fn setup(data_dir: &Path, project: &str, names: &[&str]) {
    std::fs::create_dir_all(data_dir).expect("create data dir");
    let db = data_dir.join("index.sqlite");
    let pool = schema::connect(db.to_str().unwrap())
        .await
        .expect("connect");
    schema::migrate(&pool).await.expect("migrate");
    let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
        .await
        .expect("bus");
    let mailbox =
        Mailbox::new(Arc::new(bus), data_dir.to_path_buf(), None).with_index_pool(pool.clone());
    for name in names {
        mailbox
            .register_agent(project, &AgentProfile::new(*name))
            .await
            .expect("register agent");
    }
    drop(mailbox);
    pool.close().await;
}

#[tokio::test]
async fn sc32_watch_once_sees_cross_process_post() {
    let dir = std::env::temp_dir().join(format!("toron-sc32-{}", uuid::Uuid::new_v4()));
    setup(&dir, PROJECT, &[A, B]).await;
    let (_serve, url) = boot_serve(&dir);
    let served = Store::Served(&url);

    for args in [
        &[
            "channel",
            "create",
            CHANNEL,
            "--name",
            "bead sc32",
            "--project",
            PROJECT,
            "--as",
            A,
        ][..],
        &["channel", "join", CHANNEL, "--project", PROJECT, "--as", B][..],
    ] {
        let out = run(&served, args);
        assert_eq!(
            exit_code(&out),
            0,
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let (mut child, stderr_reader) = spawn_watch(&served, "15000");
    tokio::time::sleep(Duration::from_millis(1000)).await;

    let out = run(
        &served,
        &[
            "channel",
            "post",
            CHANNEL,
            "--body",
            "watch me",
            "--project",
            PROJECT,
            "--as",
            A,
        ],
    );
    assert_eq!(
        exit_code(&out),
        0,
        "channel post: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let deadline = tokio::time::Instant::now() + Duration::from_secs(20);
    let status = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if tokio::time::Instant::now() >= deadline {
            let _ = child.kill();
            panic!("watch did not exit within deadline");
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    };
    let stderr = stderr_reader.join().expect("stderr reader");
    assert!(
        status.success(),
        "watch --once must exit 0, stderr: {stderr}"
    );

    let out = run(
        &served,
        &[
            "watch",
            "--project",
            PROJECT,
            "--as",
            B,
            "--channel",
            CHANNEL,
            "--kinds",
            "9",
            "--once",
            "--timeout-ms",
            "15000",
        ],
    );
    assert_eq!(
        exit_code(&out),
        0,
        "watch --once (replay) must exit 0: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let watched: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "watch stdout JSON: {e}: {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    assert_eq!(
        watched["kind"].as_u64(),
        Some(9),
        "watch --once must emit kind 9: {watched}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn sc32_watch_once_timeout_exits_1() {
    let dir = std::env::temp_dir().join(format!("toron-sc32b-{}", uuid::Uuid::new_v4()));
    setup(&dir, PROJECT, &[A, B]).await;

    let out = run(
        &Store::Root(&dir),
        &[
            "watch",
            "--project",
            PROJECT,
            "--as",
            B,
            "--kinds",
            "9",
            "--once",
            "--timeout-ms",
            "500",
        ],
    );
    assert_eq!(
        exit_code(&out),
        1,
        "watch timeout must exit 1: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    assert!(
        stderr.contains("watch: timeout"),
        "timeout stderr must say 'watch: timeout', got: {stderr}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
