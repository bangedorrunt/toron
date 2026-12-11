// governed-by: ADR-0003
#![forbid(unsafe_code)]

//! bd-led.8.1 acceptance: clap framework, exit codes, --json vs human.

use std::process::{Command, Output};

fn toron() -> Command {
    toron_core::testkit::toron_command(env!("CARGO_BIN_EXE_toron"))
}

fn run(args: &[&str]) -> Output {
    toron().args(args).output().expect("run toron")
}

#[test]
fn help_is_examples_first() {
    let out = run(&["--help"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("Examples") || text.contains("example"),
        "help must surface examples, got: {text}"
    );
    assert!(text.contains("serve"));
    assert!(text.contains("status"));
}

#[test]
fn usage_error_exits_2() {
    let out = run(&["definitely-not-a-command"]);
    assert_eq!(out.status.code(), Some(2), "usage errors must exit 2");
}

#[test]
fn missing_required_arg_exits_2() {
    let out = run(&[]);
    assert_eq!(out.status.code(), Some(2), "no command must exit 2");
}

#[test]
fn status_json_parses() {
    let out = run(&["status", "--json"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    let value: serde_json::Value =
        serde_json::from_str(&text).expect("status --json must emit valid JSON");
    assert!(value.is_object());
    assert_eq!(value["relays"], serde_json::json!([]));
}

#[test]
fn status_human_is_not_json() {
    let out = run(&["status"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("toron status") || text.contains("data_dir"));
    let first_line = text.lines().next().unwrap_or("");
    assert!(
        !first_line.starts_with('{'),
        "human status must not start with a JSON object"
    );
}

#[test]
fn env_config_overrides_project_file() {
    let mut cmd = toron();
    cmd.current_dir("tests")
        .env("TORON_BACKEND", "hc")
        .args(["status", "--json"]);
    let out = cmd.output().expect("run toron with env");
    assert!(out.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("status --json must parse");
    assert_eq!(value["backend"], serde_json::json!("hc"));
}

#[test]
fn config_show_emits_effective_defaults() {
    let out = run(&["config", "--json"]);
    assert!(out.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("config --json must parse");
    assert_eq!(
        value["relays"],
        serde_json::json!([]),
        "zero egress by default"
    );
    assert_eq!(value["envelope_ttl_days"], serde_json::json!(90));
    // ADR-0045 rex-first: the shipped default is `auto` (rex primary, hc
    // fallback), not the pre-rex `hc` literal (bd-config-default-test-red-98gy).
    assert_eq!(value["backend"], serde_json::json!("auto"));
    assert_eq!(value["federation_auth"], serde_json::json!(false));
    assert_eq!(value["proof_scheme"], serde_json::json!("schnorr"));
}

/// bd-delete-queue-flag-i61ee: ADR-0047 removed the waitlist, so clap must
/// reject the stale `--queue` flag as a usage error (exit 2), not accept it and
/// bail at run time.
#[test]
fn reserve_acquire_rejects_the_removed_queue_flag() {
    let out = run(&[
        "reserve",
        "acquire",
        "--paths",
        "src/x.rs",
        "--project",
        "demo",
        "--as",
        "BlueLake",
        "--queue",
    ]);
    assert_eq!(
        out.status.code(),
        Some(2),
        "a removed flag is a usage error; stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("--queue"),
        "clap must name the rejected flag: {err}"
    );
}
