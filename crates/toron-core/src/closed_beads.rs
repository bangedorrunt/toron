//! Closed-bead reconcile port (bd-lease-ledger-ambient-7l31n).
//!
//! The acquire/conflict path ignores leases whose reason names a closed bead.
//! The kernel never reads a tracker: the embedder injects [`ClosedBeads`], and
//! a mailbox with no port drops nothing. [`CwdBeadsLedger`] is the production
//! adapter (`.beads/issues.jsonl` from the cwd and its ancestors).

use std::collections::BTreeSet;

/// The closed-bead set the lease conflict check may ignore leases by.
pub trait ClosedBeads: Send + Sync {
    fn closed_bead_ids(&self) -> BTreeSet<String>;
}

/// Reads `.beads/issues.jsonl` from the cwd and its project ancestors.
#[derive(Debug, Clone, Copy, Default)]
pub struct CwdBeadsLedger;

impl ClosedBeads for CwdBeadsLedger {
    fn closed_bead_ids(&self) -> BTreeSet<String> {
        let Ok(dir) = std::env::current_dir() else {
            return BTreeSet::new();
        };
        Self::read_from(&dir)
    }
}

impl CwdBeadsLedger {
    fn read_from(start: &std::path::Path) -> BTreeSet<String> {
        let mut closed = BTreeSet::new();
        let mut dir = start.to_path_buf();
        loop {
            let path = dir.join(".beads").join("issues.jsonl");
            if let Ok(text) = std::fs::read_to_string(&path) {
                for line in text.lines() {
                    let line = line.trim();
                    if line.is_empty() {
                        continue;
                    }
                    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
                        continue;
                    };
                    let status = v.get("status").and_then(|s| s.as_str()).unwrap_or("");
                    if (status == "closed" || status == "tombstone")
                        && let Some(id) = v.get("id").and_then(|s| s.as_str())
                        && id.starts_with("bd-")
                    {
                        closed.insert(id.to_string());
                    }
                }
            }
            if !dir.pop() {
                break;
            }
        }
        closed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cwd_ledger_reads_closed_and_tombstone_entries() {
        let root = std::env::temp_dir().join(format!("toron-ledger-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join(".beads")).expect("beads dir");
        std::fs::write(
            root.join(".beads/issues.jsonl"),
            "{\"id\":\"bd-open\",\"status\":\"open\"}\n\
             {\"id\":\"bd-done\",\"status\":\"closed\"}\n\
             {\"id\":\"bd-gone\",\"status\":\"tombstone\"}\n\
             {\"id\":\"not-a-bead\",\"status\":\"closed\"}\n",
        )
        .expect("ledger");
        let closed = CwdBeadsLedger::read_from(&root);
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            closed,
            BTreeSet::from(["bd-done".to_string(), "bd-gone".to_string()])
        );
    }
}
