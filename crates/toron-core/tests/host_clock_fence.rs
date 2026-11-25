// governed-by: ADR-0035

use std::path::{Path, PathBuf};

const NEEDLES: &[&str] = &[
    "SystemTime::now",
    "std::time::Instant::now",
    "Instant::now",
    "Utc::now",
    "Local::now",
    "Timestamp::now(",
    "&SystemClock",
    "SystemClock)",
];

/// (file, needle, reason) — each entry must still match a shipped line.
const ALLOW: &[(&str, &str, &str)] = &[
    (
        "crates/toron-core/src/index/writer.rs",
        "SystemTime::now",
        "SystemClock impl",
    ),
    (
        "crates/toron-core/src/bus/wake.rs",
        "SystemTime::now",
        "SystemClock impl",
    ),
    (
        "crates/toron-workflow/src/engine/park.rs",
        "SystemTime::now",
        "workflow SystemClock",
    ),
    (
        "crates/toron-core/src/serve_build.rs",
        "SystemTime::now",
        "daemon boot record",
    ),
    (
        "crates/toron-core/src/outbox.rs",
        "SystemTime::now",
        "unique send-and-recover holder label",
    ),
    (
        "crates/toron-workflow/src/dispatch.rs",
        "SystemTime::now",
        "documented e2e-only try_acquire shim",
    ),
    (
        "crates/toron-core/src/archive/git.rs",
        "std::time::Instant::now",
        "git timing observation",
    ),
    (
        "crates/toron-core/src/index/schema.rs",
        "std::time::Instant::now",
        "schema timing observation",
    ),
    (
        "crates/toron-core/src/bus/in_process.rs",
        "std::time::Instant::now",
        "WARN throttle",
    ),
    (
        "crates/toron-core/src/bus/presence.rs",
        "std::time::Instant::now",
        "spool lock deadline",
    ),
    (
        "crates/toron-core/src/mailbox/guard.rs",
        "std::time::Instant::now",
        "sync child wait",
    ),
    (
        "crates/toron-core/src/testkit.rs",
        "std::time::Instant::now",
        "sync child wait",
    ),
    (
        "crates/toron-core/src/proc.rs",
        "Instant::now",
        "sync child wait",
    ),
    (
        "crates/toron-core/src/mailbox/metrics.rs",
        "Instant::now",
        "metrics timers",
    ),
    (
        "crates/toron-core/src/time_spec.rs",
        "Utc::now",
        "out-of-range timestamp fallback",
    ),
    (
        "crates/toron-core/src/bus/event_store.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/bus/presence.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/events/dispatcher.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/inbox.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/index/durable_engine.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/index/durable_workflow.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/index/workflow_effects.rs",
        "SystemClock)",
        "default clock and process-edge shim",
    ),
    (
        "crates/toron-core/src/mailbox/messaging.rs",
        "SystemClock)",
        "default clock and process-edge shim",
    ),
    (
        "crates/toron-core/src/mailbox/mod.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/mailbox/unwrap.rs",
        "SystemClock)",
        "default clock construction",
    ),
    (
        "crates/toron-core/src/nostr/proof.rs",
        "SystemClock)",
        "default clock construction",
    ),
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn relative(path: &Path) -> String {
    path.strip_prefix(repo_root())
        .expect("scanned file is under the repo")
        .to_string_lossy()
        .replace('\\', "/")
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read source dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn shipped(src: &str) -> impl Iterator<Item = (usize, &str)> {
    src.lines().enumerate().take_while(|(_, line)| {
        let t = line.trim_start();
        !(t.starts_with("#[cfg(test)]") || t.starts_with("#![cfg(test)]"))
    })
}

fn offenders(src: &str, file: &str) -> Vec<(usize, &'static str)> {
    let mut hits = Vec::new();
    for (n, line) in shipped(src) {
        if line.trim_start().starts_with("//") {
            continue;
        }
        for needle in NEEDLES {
            if !line.contains(needle) {
                continue;
            }
            if *needle == "Instant::now"
                && (line.contains("tokio::time::Instant::now")
                    || line.contains("std::time::Instant::now"))
            {
                continue;
            }
            if ALLOW.iter().any(|(f, nd, _)| *f == file && *nd == *needle) {
                continue;
            }
            hits.push((n + 1, *needle));
        }
    }
    hits
}

#[test]
fn production_code_uses_injected_clocks() {
    let mut all = Vec::new();
    for dir in [
        repo_root().join("crates/toron-core/src"),
        repo_root().join("crates/toron-workflow/src"),
    ] {
        let mut files = Vec::new();
        collect(&dir, &mut files);
        for path in files {
            let label = relative(&path);
            let src = std::fs::read_to_string(&path).expect("read source");
            for (line, needle) in offenders(&src, &label) {
                all.push(format!(
                    "{label}:{line}: {needle} — use the injected clock (index::writer::Clock / ParkClock)"
                ));
            }
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}

#[test]
fn allowlist_entries_still_match() {
    for (file, needle, _) in ALLOW {
        let src = std::fs::read_to_string(repo_root().join(file)).expect("allowlisted file exists");
        assert!(
            shipped(&src).any(|(_, line)| line.contains(needle)),
            "stale allowlist entry: {file} {needle}"
        );
    }
}

#[test]
fn fence_detects_offender_but_exempts_allowlisted_file() {
    let bad = "fn f() { let _ = std::time::SystemTime::now(); }\n";
    assert_eq!(offenders(bad, "fixture.rs"), vec![(1, "SystemTime::now")]);
    let clean = "fn f() { let _ = tokio::time::Instant::now(); }\n";
    assert!(offenders(clean, "fixture.rs").is_empty());
}
