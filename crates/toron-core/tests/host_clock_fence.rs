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
/// (file, needle, expected production occurrences, reason). A new read in an
/// allowlisted file breaks the expected count instead of hiding behind it.
const ALLOW: &[(&str, &str, usize, &str)] = &[
    (
        "crates/toron-core/src/wake_measure.rs",
        "SystemTime::now",
        1,
        "wake measurement timestamp (telemetry file, never state)",
    ),
    (
        "crates/toron-core/src/index/writer.rs",
        "SystemTime::now",
        1,
        "SystemClock impl",
    ),
    (
        "crates/toron-core/src/bus/wake.rs",
        "SystemTime::now",
        1,
        "SystemClock impl",
    ),
    (
        "crates/toron-workflow/src/engine/park.rs",
        "SystemTime::now",
        1,
        "workflow SystemClock",
    ),
    (
        "crates/toron-workflow/src/engine/park.rs",
        "system_clock_ms()",
        1,
        "ParkClock default definition",
    ),
    (
        "crates/toron-core/src/serve_build.rs",
        "SystemTime::now",
        1,
        "daemon boot record",
    ),
    (
        "crates/toron-core/src/outbox.rs",
        "SystemTime::now",
        1,
        "unique send-and-recover holder label",
    ),
    (
        "crates/toron-workflow/src/dispatch.rs",
        "SystemTime::now",
        1,
        "documented e2e-only try_acquire shim",
    ),
    (
        "crates/toron-core/src/archive/git.rs",
        "std::time::Instant::now",
        1,
        "git timing observation",
    ),
    (
        "crates/toron-core/src/index/schema.rs",
        "std::time::Instant::now",
        1,
        "schema timing observation",
    ),
    (
        "crates/toron-core/src/bus/in_process.rs",
        "std::time::Instant::now",
        3,
        "WARN throttle",
    ),
    (
        "crates/toron-core/src/bus/presence.rs",
        "std::time::Instant::now",
        2,
        "spool lock deadline",
    ),
    (
        "crates/toron-core/src/mailbox/guard.rs",
        "std::time::Instant::now",
        2,
        "sync child wait",
    ),
    (
        "crates/toron-core/src/testkit.rs",
        "std::time::Instant::now",
        2,
        "sync child wait",
    ),
    (
        "crates/toron-core/src/proc.rs",
        "Instant::now",
        5,
        "sync child wait",
    ),
    (
        "crates/toron-core/src/mailbox/metrics.rs",
        "Instant::now",
        2,
        "metrics timers",
    ),
    (
        "crates/toron-core/src/time_spec.rs",
        "Utc::now",
        1,
        "out-of-range timestamp fallback",
    ),
    (
        "crates/toron-core/src/kernel.rs",
        "SystemClock,",
        1,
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

/// Braces on one source line, excluding strings, chars and line comments.
fn brace_delta(line: &str) -> i32 {
    let chars: Vec<char> = line.chars().collect();
    let mut delta = 0i32;
    let mut in_str = false;
    let mut escaped = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if in_str && c == '\\' {
            escaped = true;
            i += 1;
            continue;
        }
        if c == '"' {
            in_str = !in_str;
            i += 1;
            continue;
        }
        if !in_str && c == '/' && chars.get(i + 1) == Some(&'/') {
            break;
        }
        if !in_str {
            if c == '{' {
                delta += 1;
            } else if c == '}' {
                delta -= 1;
            }
        }
        i += 1;
    }
    delta
}

/// Lines still compiled in production. A `cfg(test)` attribute hides only its
/// annotated item — a one-line `use`/`mod`, or a braced block found by brace
/// counting — so a later production section stays in scope.
fn shipped(src: &str) -> Vec<(usize, &str)> {
    let lines: Vec<&str> = src.lines().collect();
    let mut hidden = vec![false; lines.len()];
    let mut i = 0;
    while i < lines.len() {
        let t = lines[i].trim_start();
        let is_test_item = t.starts_with("#[cfg(test)]")
            || t.starts_with("#[test]")
            || t.starts_with("#[tokio::test]");
        if !is_test_item && !t.starts_with("#![cfg(test)]") {
            i += 1;
            continue;
        }
        hidden[i] = true;
        if t.starts_with("#![cfg(test)]") {
            hidden[i + 1..].fill(true);
            break;
        }
        let mut j = i + 1;
        while j < lines.len() && lines[j].trim_start().starts_with('#') {
            hidden[j] = true;
            j += 1;
        }
        if j >= lines.len() {
            break;
        }
        if lines[j].trim_end().ends_with(';') {
            hidden[j] = true;
            i = j + 1;
            continue;
        }
        let mut depth = 0i32;
        let mut opened = false;
        let mut k = j;
        while k < lines.len() {
            hidden[k] = true;
            let d = brace_delta(lines[k]);
            depth += d;
            if d > 0 {
                opened = true;
            }
            if opened && depth <= 0 {
                break;
            }
            k += 1;
        }
        i = k + 1;
    }
    lines
        .into_iter()
        .enumerate()
        .filter(|(n, _)| !hidden[*n])
        .collect()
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
            if ALLOW
                .iter()
                .any(|(f, nd, _, _)| *f == file && *nd == *needle)
            {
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

fn count_in(src: &str, needle: &str) -> usize {
    shipped(src)
        .iter()
        .filter(|(_, line)| line.contains(needle))
        .count()
}

#[test]
fn allowlist_entries_still_match() {
    for (file, needle, expected, _) in ALLOW {
        let src = std::fs::read_to_string(repo_root().join(file)).expect("allowlisted file exists");
        let actual = count_in(&src, needle);
        assert!(
            actual == *expected && actual > 0,
            "allowlist count mismatch: {file} {needle}: expected {expected}, found {actual}"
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

    // A cfg(test) use hides only that line, not the production code after it.
    let after_test_use =
        "#[cfg(test)]\nuse crate::nostr::Timestamp;\nlet n = SystemClock.now_us();\n";
    assert_eq!(
        offenders(after_test_use, "fixture.rs"),
        vec![(3, "SystemClock.")]
    );

    // A second read in an allowlisted file changes its expected count.
    let two_reads = "let a = SystemTime::now();\nlet b = SystemTime::now();\n";
    assert_eq!(count_in(two_reads, "SystemTime::now"), 2);
}
