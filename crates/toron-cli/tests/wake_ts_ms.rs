// governed-by: ADR-0004
//! bd-doorbell-deferred-highwater-1yzgl: the mail-delivered wake carries the
//! exact rumor microsecond stamp, the same value the send answer and the inbox
//! row publish for that mid. Hermetic CLI test over a throwaway data dir.

use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(tag: &str) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = std::env::temp_dir().join(format!("toron-wake-ts-{tag}-{}-{ts}", std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn toron(dir: &Path, args: &[&str]) -> Output {
    toron_core::testkit::toron_command(env!("CARGO_BIN_EXE_toron"))
        .env("TORON_DATA_DIR", dir.join("data"))
        .env("TORON_MCP_DATA_DIR", dir.join("data"))
        .env("TORON_OPERATOR_KEY", dir.join("operator.ncryptsec"))
        .current_dir(dir)
        .args(args)
        .arg("--json")
        .output()
        .expect("run toron")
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

fn tag_value(ev: &serde_json::Value, name: &str) -> Option<String> {
    ev["tags"].as_array()?.iter().find_map(|t| {
        let a = t.as_array()?;
        if a.first()?.as_str()? != name {
            return None;
        }
        a.get(1)?.as_str().map(str::to_string)
    })
}

#[test]
fn wake_ts_ms_equals_rumor_stamp_for_the_same_mid() {
    let dir = scratch("same-mid");
    let keygen = toron(
        &dir,
        &[
            "key",
            "generate",
            "--role",
            "operator",
            "--out",
            dir.join("operator.ncryptsec").to_str().expect("key path"),
        ],
    );
    assert!(
        keygen.status.success(),
        "operator key: {}",
        String::from_utf8_lossy(&keygen.stderr)
    );
    for name in ["SenderOne", "RecvOne"] {
        let boot = toron(
            &dir,
            &["agent", "bootstrap", "--project", "demo", "--as", name],
        );
        assert!(
            boot.status.success(),
            "agent bootstrap {name}: {}",
            String::from_utf8_lossy(&boot.stderr)
        );
    }
    let ensured = toron(&dir, &["project", "ensure", "demo"]);
    assert!(
        ensured.status.success(),
        "project ensure: {}",
        String::from_utf8_lossy(&ensured.stderr)
    );

    let sent = toron(
        &dir,
        &[
            "mail",
            "send",
            "--project",
            "demo",
            "--as",
            "SenderOne",
            "--to",
            "RecvOne",
            "--subject",
            "stamp",
            "--body",
            "hello",
        ],
    );
    assert!(
        sent.status.success(),
        "mail send: {}",
        String::from_utf8_lossy(&sent.stderr)
    );
    let answer = json(&sent);
    let delivery = &answer["deliveries"][0]["payload"];
    let send_us = delivery["created_ts_us"]
        .as_i64()
        .expect("send answer publishes the exact rumor stamp");
    let mid = delivery["event_id"].as_str().expect("send answer mid");

    let watched = toron(
        &dir,
        &[
            "watch",
            "--project",
            "demo",
            "--kinds",
            "9",
            "--once",
            "--timeout-ms",
            "15000",
        ],
    );
    let watch_txt = String::from_utf8_lossy(&watched.stdout);
    let line = watch_txt
        .lines()
        .find(|l| l.trim().starts_with('{'))
        .unwrap_or_else(|| panic!("watch stdout has no JSON line: {watch_txt}"));
    let ev: serde_json::Value = serde_json::from_str(line).expect("watch JSON");
    assert_eq!(tag_value(&ev, "mid").as_deref(), Some(mid));
    assert_eq!(
        tag_value(&ev, "ts_ms")
            .and_then(|s| s.parse::<i64>().ok())
            .expect("wake carries ts_ms"),
        send_us,
        "wake ts_ms is the rumor stamp from the send answer: {ev}"
    );

    let inbox = toron(
        &dir,
        &["mail", "inbox", "--project", "demo", "--as", "RecvOne"],
    );
    let rows = json(&inbox);
    let rows = rows["messages"]
        .as_array()
        .or_else(|| rows.as_array())
        .expect("inbox rows");
    let row = rows
        .iter()
        .find(|r| r["id"].as_str() == Some(mid))
        .unwrap_or_else(|| panic!("no inbox row for {mid}: {rows:?}"));
    assert_eq!(
        row["created_ts_us"].as_i64(),
        Some(send_us),
        "inbox row stamp matches the wake for the same mid: {row}"
    );
    std::fs::remove_dir_all(&dir).ok();
}
