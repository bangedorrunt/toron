// governed-by: ADR-0035

use std::path::{Path, PathBuf};

const NEEDLES: &[&str] = &[
    "SystemTime::now",
    "std::time::Instant::now",
    "Instant::now",
    "Utc::now",
    "Local::now",
    "Timestamp::now(",
    "SystemClock)",
    "&SystemClock",
    "SystemClock.",
    "SystemClock,",
    "system_clock_ms()",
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
        "crates/toron-workflow/src/engine/park.rs",
        "system_clock_ms()",
        "ParkClock default definition",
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
        "crates/toron-core/src/kernel.rs",
        "SystemClock,",
        "elm-effect clock re-export",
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

fn default_clock_value(line: &str) -> bool {
    line.contains("Arc::new(")
        && (line.contains("SystemClock)") || line.contains("system_clock_ms)"))
        && !line.contains("now_us(")
        && !line.contains("now_ms(")
        && !line.contains("now_timestamp(")
}

fn offenders(src: &str, file: &str) -> Vec<(usize, &'static str)> {
    let mut hits = Vec::new();
    for (n, line) in shipped(src) {
        let trimmed = line.trim_start();
        if trimmed.starts_with("//") || default_clock_value(line) {
            continue;
        }
        for needle in NEEDLES {
            if !line.contains(needle) {
                continue;
            }
            if *needle == "SystemClock," && trimmed.starts_with("use ") {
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
fn fence_detects_reads_but_accepts_default_clock_construction() {
    let read = "let n = crate::index::writer::Clock::now_us(&crate::index::writer::SystemClock);\n";
    assert_eq!(offenders(read, "fixture.rs"), vec![(1, "SystemClock)")]);
    let call = "let t = system_clock_ms();\n";
    assert_eq!(
        offenders(call, "fixture.rs"),
        vec![(1, "system_clock_ms()")]
    );
    let split_read = "let n = crate::index::writer::Clock::now_us(\n    &crate::index::writer::SystemClock,\n);\n";
    assert_eq!(
        offenders(split_read, "fixture.rs"),
        vec![(2, "SystemClock,")]
    );
    let method_read = "let n = SystemClock.now_us();\n";
    assert_eq!(
        offenders(method_read, "fixture.rs"),
        vec![(1, "SystemClock.")]
    );
    let system_default = "    clock: Arc::new(SystemClock),\n";
    assert!(offenders(system_default, "fixture.rs").is_empty());
    let park_default = "    clock: Arc::new(system_clock_ms),\n";
    assert!(offenders(park_default, "fixture.rs").is_empty());
}
