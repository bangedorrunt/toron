// governed-by: ADR-0041
//! R1 review: `TORON_COMMS_INBOX=0` is an opt-out of the log, not a send
//! failure. A local recipient's send still reaches the bus and answers ok.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn scratch(tag: &str) -> PathBuf {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = std::env::temp_dir().join(format!("toron-off-send-{tag}-{}-{ts}", std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn toron(dir: &Path, inbox: Option<&str>, args: &[&str]) -> Output {
    let mut cmd: Command = toron_core::testkit::toron_command(env!("CARGO_BIN_EXE_toron"));
    cmd.env("TORON_DATA_DIR", dir.join("data"))
        .env("TORON_MCP_DATA_DIR", dir.join("data"))
        .env("TORON_OPERATOR_KEY", dir.join("operator.ncryptsec"))
        .current_dir(dir)
        .args(args);
    if let Some(flag) = inbox {
        cmd.env("TORON_COMMS_INBOX", flag);
    }
    cmd.arg("--json").output().expect("run toron")
}

#[test]
fn send_to_a_local_pin_succeeds_with_the_inbox_log_off() {
    let dir = scratch("off");
    let keygen = toron(
        &dir,
        None,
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
            None,
            &["agent", "bootstrap", "--project", "demo", "--as", name],
        );
        assert!(
            boot.status.success(),
            "agent bootstrap {name}: {}",
            String::from_utf8_lossy(&boot.stderr)
        );
    }
    let ensured = toron(&dir, None, &["project", "ensure", "demo"]);
    assert!(
        ensured.status.success(),
        "project ensure: {}",
        String::from_utf8_lossy(&ensured.stderr)
    );

    let sent = toron(
        &dir,
        Some("0"),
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
            "off",
            "--body",
            "bus only",
        ],
    );
    assert!(
        sent.status.success(),
        "send with the inbox log off must still deliver on the bus: {}",
        String::from_utf8_lossy(&sent.stderr)
    );
    let answer: serde_json::Value = serde_json::from_slice(&sent.stdout).expect("send JSON");
    assert_eq!(answer["deliveries"].as_array().map(Vec::len), Some(1));
}
