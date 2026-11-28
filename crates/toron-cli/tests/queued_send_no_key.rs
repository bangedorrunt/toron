// governed-by: ADR-0040
//! bd-queued-send-no-key-xk54c: a send from a pin with no local key must reach
//! a terminal, journaled failure once, and must not poison later JSON output.

use std::path::{Path, PathBuf};
use std::process::Output;

fn sandbox(tag: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("toron-no-key-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for rel in [
        "home",
        "xdg/config",
        "xdg/data",
        "xdg/state",
        "xdg/run",
        "data",
    ] {
        std::fs::create_dir_all(root.join(rel)).unwrap();
    }
    root
}

fn run(root: &Path, args: &[&str]) -> Output {
    toron_core::testkit::toron_command(env!("CARGO_BIN_EXE_toron"))
        .env("HOME", root.join("home"))
        .env("XDG_CONFIG_HOME", root.join("xdg/config"))
        .env("XDG_DATA_HOME", root.join("xdg/data"))
        .env("XDG_STATE_HOME", root.join("xdg/state"))
        .env("XDG_RUNTIME_DIR", root.join("xdg/run"))
        .env("TORON_DATA_DIR", root.join("data"))
        .args(args)
        .output()
        .expect("run toron")
}

fn err(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

#[test]
fn queued_send_without_a_key_fails_or_cancels() {
    let root = sandbox("terminal");
    let send = run(
        &root,
        &[
            "--json",
            "mail",
            "send",
            "--project",
            "p",
            "--as",
            "NoKey",
            "--to",
            "b982ab19a60527d28f5bdf5e0e7bdbeb1d195061d6db9e77374448fa28cacd20",
            "--subject",
            "terminal",
            "--body",
            "never delivered",
        ],
    );
    assert!(
        !send.status.success(),
        "the send must fail loudly: {}",
        err(&send)
    );
    assert!(
        err(&send).contains("no local key"),
        "the error must name the missing key: {}",
        err(&send)
    );

    let flush = run(&root, &["--json", "mail", "queue"]);
    assert!(flush.status.success(), "{}", err(&flush));
    let stdout = String::from_utf8_lossy(&flush.stdout);
    serde_json::from_str::<serde_json::Value>(&stdout).expect("JSON stdout stays parseable");
    assert!(
        err(&flush).contains("failed permanently"),
        "the terminal failure is reported once: {}",
        err(&flush)
    );

    let again = run(&root, &["--json", "mail", "queue"]);
    assert!(
        !err(&again).contains("queued send"),
        "no queued-send warning on later commands: {}",
        err(&again)
    );

    let failed = root.join("xdg/state/toron/queued-sends.failed.jsonl");
    let rows = std::fs::read_to_string(&failed).expect("the terminal journal exists");
    let row: serde_json::Value = serde_json::from_str(rows.lines().next().unwrap_or_default())
        .expect("one journal row per failed send");
    assert!(
        row.get("corr")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .starts_with("q-"),
        "the journal keeps the minted corr: {row}"
    );
    assert!(
        row.get("reason")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .contains("no local key"),
        "the reason is journaled: {row}"
    );
    std::fs::remove_dir_all(&root).ok();
}
