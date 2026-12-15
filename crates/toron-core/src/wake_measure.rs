//! Step 4a of the architecture proposal: one day of ring counters.
//!
//! Every path that wakes a seat writes one line per ring to
//! `<state_dir>/wake-measure/<YYYY-MM-DD>.jsonl`: when, which path, which
//! seat, the id that path knows the cause by, and (when the path knows it)
//! when the cause happened, so latency can be read off. The adapters' path is
//! toron's events stream ([`EVENTS_STREAM`]); every other path is an older
//! one. [`summarize`] answers the question step 4f needs answered before
//! anything is deleted: did an adapter delivery reach the same seat close to
//! every ring an older path made?
//!
//! Recording never fails the caller: a write error is dropped. Set
//! `TORON_WAKE_MEASURE=off` to stop recording. A process under test records
//! into its sandbox state dir, never the operator's.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The adapters' delivery path: toron's events stream sent the occurrence
/// to a subscribed seat.
pub const EVENTS_STREAM: &str = "events-stream";

/// An adapter that polls (`events/poll`) instead of streaming. Counted as
/// an adapter delivery too; flywheel's own pump (codex/grok seats only, both
/// switched off) also polls, and its pane writes carry `events-pump`.
pub const EVENTS_POLL: &str = "events-poll";

/// The paths that count as adapter deliveries in [`summarize`].
pub const ADAPTER_PATHS: [&str; 2] = [EVENTS_STREAM, EVENTS_POLL];

fn is_adapter(path: &str) -> bool {
    ADAPTER_PATHS.contains(&path)
}

/// The env switch: `off`, `0`, `false` or `no` stops recording.
pub const MEASURE_ENV: &str = "TORON_WAKE_MEASURE";

/// One ring as a path reports it.
#[derive(Debug, Clone, Default)]
pub struct Ring<'a> {
    /// Which path delivered: [`EVENTS_STREAM`], `inbox-host`, `mail-wake`, …
    pub path: &'a str,
    /// The seat woken: its pin (`BoldCliff`), or the events principal when
    /// no pin is known.
    pub seat: &'a str,
    /// The id this path knows the cause by (mail id, event id, `wm-<n>`).
    /// Empty when the path knows none.
    pub corr: &'a str,
    pub project: Option<&'a str>,
    /// How the ring was carried, when the path distinguishes (`api`,
    /// `inject`, `deferred`, `typed`).
    pub route: Option<&'a str>,
    /// When the cause happened (ms since the epoch), when the path knows.
    pub event_at_ms: Option<u64>,
}

/// One recorded line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    /// When the ring was delivered (ms since the epoch).
    pub t: u64,
    pub path: String,
    pub seat: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub corr: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_at: Option<u64>,
    /// `t - event_at`, when both are known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lat_ms: Option<u64>,
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Whether recording is on (default on).
pub fn enabled() -> bool {
    !matches!(
        std::env::var(MEASURE_ENV)
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "off" | "0" | "false" | "no"
    )
}

/// Where the day files live.
pub fn measure_dir() -> PathBuf {
    crate::config::state_dir().join("wake-measure")
}

/// The day file name for a delivery time (UTC day).
pub fn day_of(t_ms: u64) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp_millis(t_ms as i64)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Pure: the line a ring becomes at `t`.
pub fn line_of(ring: &Ring<'_>, t: u64) -> Line {
    Line {
        t,
        path: ring.path.to_string(),
        seat: ring.seat.to_string(),
        corr: ring.corr.to_string(),
        project: ring.project.map(ToString::to_string),
        route: ring.route.map(ToString::to_string),
        event_at: ring.event_at_ms,
        lat_ms: ring.event_at_ms.and_then(|at| t.checked_sub(at)),
    }
}

/// Append one ring to `dir`. Errors are returned for tests; [`record`]
/// drops them.
pub fn record_in(dir: &Path, ring: &Ring<'_>, t: u64) -> std::io::Result<()> {
    let line = line_of(ring, t);
    let mut text = serde_json::to_string(&line).map_err(std::io::Error::other)?;
    text.push('\n');
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}.jsonl", day_of(t)));
    // One write of one short line: O_APPEND keeps concurrent writers whole.
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(text.as_bytes())
}

/// Record one ring now, if recording is on. Never fails the caller.
pub fn record(ring: &Ring<'_>) {
    if ring.seat.is_empty() || !enabled() {
        return;
    }
    let _ = record_in(&measure_dir(), ring, now_ms());
}

/// Read one day file; unparsable lines are skipped.
pub fn read_day(dir: &Path, day: &str) -> std::io::Result<Vec<Line>> {
    let text = match std::fs::read_to_string(dir.join(format!("{day}.jsonl"))) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    Ok(text
        .lines()
        .filter_map(|l| serde_json::from_str::<Line>(l).ok())
        .collect())
}

/// Per-path figures.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PathStats {
    pub rings: usize,
    pub seats: usize,
    /// Rings with a known latency.
    pub timed: usize,
    pub p50_ms: Option<u64>,
    pub p95_ms: Option<u64>,
    pub max_ms: Option<u64>,
    /// Older-path rings with an adapter delivery to the same seat within
    /// the window (always 0 for an adapter path itself).
    pub covered: usize,
}

/// What a day of rings says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub rings: usize,
    pub window_ms: u64,
    pub paths: BTreeMap<String, PathStats>,
    /// Older-path rings no events-stream delivery covered.
    pub uncovered: usize,
    /// Seats an older path woke that never got an events-stream delivery.
    pub seats_without_adapter: Vec<String>,
    /// Up to 20 uncovered rings, oldest first, to look into.
    pub uncovered_examples: Vec<Line>,
}

fn percentile(sorted: &[u64], pct: usize) -> Option<u64> {
    if sorted.is_empty() {
        return None;
    }
    let idx = ((sorted.len() - 1) * pct).div_ceil(100);
    sorted.get(idx).copied()
}

/// Pure: summarize a day of rings. An older-path ring counts as covered
/// when the events stream delivered to the same seat within `window_ms`
/// either side of it (a corr id match is not required: the paths name the
/// cause differently).
pub fn summarize(lines: &[Line], window_ms: u64) -> Summary {
    let mut adapter_times: BTreeMap<&str, Vec<u64>> = BTreeMap::new();
    for l in lines.iter().filter(|l| is_adapter(&l.path)) {
        adapter_times.entry(l.seat.as_str()).or_default().push(l.t);
    }
    for times in adapter_times.values_mut() {
        times.sort_unstable();
    }
    let covered = |l: &Line| {
        adapter_times.get(l.seat.as_str()).is_some_and(|times| {
            let lo = l.t.saturating_sub(window_ms);
            let hi = l.t.saturating_add(window_ms);
            let start = times.partition_point(|t| *t < lo);
            times.get(start).is_some_and(|t| *t <= hi)
        })
    };
    let mut summary = Summary {
        rings: lines.len(),
        window_ms,
        ..Summary::default()
    };
    let mut by_path: BTreeMap<&str, Vec<&Line>> = BTreeMap::new();
    for l in lines {
        by_path.entry(l.path.as_str()).or_default().push(l);
    }
    let mut seats_without = BTreeSet::new();
    let mut uncovered = Vec::new();
    for (path, rings) in by_path {
        let mut lat: Vec<u64> = rings.iter().filter_map(|l| l.lat_ms).collect();
        lat.sort_unstable();
        let seats: BTreeSet<&str> = rings.iter().map(|l| l.seat.as_str()).collect();
        let mut stats = PathStats {
            rings: rings.len(),
            seats: seats.len(),
            timed: lat.len(),
            p50_ms: percentile(&lat, 50),
            p95_ms: percentile(&lat, 95),
            max_ms: lat.last().copied(),
            covered: 0,
        };
        if !is_adapter(path) {
            for l in rings {
                if covered(l) {
                    stats.covered += 1;
                } else {
                    uncovered.push(l.clone());
                    if !adapter_times.contains_key(l.seat.as_str()) {
                        seats_without.insert(l.seat.clone());
                    }
                }
            }
        }
        summary.paths.insert(path.to_string(), stats);
    }
    uncovered.sort_by_key(|l| l.t);
    summary.uncovered = uncovered.len();
    summary.uncovered_examples = uncovered.into_iter().take(20).collect();
    summary.seats_without_adapter = seats_without.into_iter().collect();
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring<'a>(path: &'a str, seat: &'a str) -> Ring<'a> {
        Ring {
            path,
            seat,
            ..Ring::default()
        }
    }

    #[test]
    fn a_ring_becomes_one_line_in_its_day_file() {
        let dir = tempfile::tempdir().unwrap();
        let t = 1_765_000_000_000; // 2025-12-06
        let r = Ring {
            corr: "mail-1",
            event_at_ms: Some(t - 250),
            route: Some("inject"),
            ..ring("inbox-host", "BoldCliff")
        };
        record_in(dir.path(), &r, t).unwrap();
        record_in(dir.path(), &ring(EVENTS_STREAM, "BoldCliff"), t + 5).unwrap();
        let lines = read_day(dir.path(), &day_of(t)).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].lat_ms, Some(250));
        assert_eq!(lines[0].corr, "mail-1");
        assert_eq!(lines[1].lat_ms, None);
        assert!(read_day(dir.path(), "1999-01-01").unwrap().is_empty());
    }

    #[test]
    fn an_older_ring_is_covered_only_by_an_adapter_delivery_to_its_seat_in_the_window() {
        let at = |path: &str, seat: &str, t: u64| line_of(&ring(path, seat), t);
        let lines = vec![
            at(EVENTS_STREAM, "A", 10_000),
            at("inbox-host", "A", 12_000),  // 2 s after: covered
            at("inbox-host", "A", 100_000), // nothing near: uncovered
            at("mail-wake", "B", 10_000),   // B never got an adapter delivery
            at(EVENTS_STREAM, "C", 50_000),
            at("doorbell", "A", 9_000), // 1 s before: covered
        ];
        let s = summarize(&lines, 5_000);
        assert_eq!(s.rings, 6);
        assert_eq!(s.paths["inbox-host"].rings, 2);
        assert_eq!(s.paths["inbox-host"].covered, 1);
        assert_eq!(s.paths["doorbell"].covered, 1);
        assert_eq!(s.paths["mail-wake"].covered, 0);
        assert_eq!(s.paths[EVENTS_STREAM].covered, 0);
        assert_eq!(s.uncovered, 2);
        assert_eq!(s.seats_without_adapter, vec!["B".to_string()]);
        assert_eq!(s.uncovered_examples[0].seat, "B");
    }

    #[test]
    fn latency_percentiles_use_the_timed_rings() {
        let lines: Vec<Line> = (1..=100u64)
            .map(|n| {
                line_of(
                    &Ring {
                        event_at_ms: Some(1_000_000),
                        ..ring(EVENTS_STREAM, "A")
                    },
                    1_000_000 + n,
                )
            })
            .collect();
        let s = summarize(&lines, 1_000);
        let p = &s.paths[EVENTS_STREAM];
        assert_eq!(p.timed, 100);
        assert_eq!(p.p50_ms, Some(51));
        assert_eq!(p.p95_ms, Some(96));
        assert_eq!(p.max_ms, Some(100));
    }
}
