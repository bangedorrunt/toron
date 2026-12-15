//! The store id: a random name a toron store gets the first time a serve
//! (or an embedded mailbox) opens it.
//!
//! Two daemons, a CLI and a flywheel can each resolve "the store" from a
//! different mix of env vars and defaults. Comparing paths does not catch
//! a wrong universe (symlinks, a second `$HOME`, a stale `TORON_DATA_DIR`),
//! so every store carries one id in `<root>/store-id`. `/health` reports
//! it, and a client or a second serve that sees a different id than the
//! store it meant to use fails loudly instead of quietly using the wrong one.

use std::io::Write;
use std::path::{Path, PathBuf};

/// File name of the id inside the store root.
pub const STORE_ID_FILE: &str = "store-id";

/// Path of the id file for a store root.
pub fn store_id_path(root: &Path) -> PathBuf {
    root.join(STORE_ID_FILE)
}

/// Is `s` a well-formed id: 32 lowercase hex characters.
pub fn is_valid_store_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Read the id of the store at `root`, if it has one. A malformed file is
/// an error, not "no id": silently minting a new one would split the store.
pub fn read_store_id(root: &Path) -> std::io::Result<Option<String>> {
    match std::fs::read_to_string(store_id_path(root)) {
        Ok(raw) => {
            let id = raw.trim();
            if is_valid_store_id(id) {
                Ok(Some(id.to_string()))
            } else {
                Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!(
                        "{} does not hold a store id (expected 32 hex characters)",
                        store_id_path(root).display()
                    ),
                ))
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Read the id of the store at `root`, minting one if the store has none.
/// Creation is race-safe: two openers that both find no id agree on the
/// one that won `create_new`.
pub fn load_or_create_store_id(root: &Path) -> std::io::Result<String> {
    if let Some(id) = read_store_id(root)? {
        return Ok(id);
    }
    std::fs::create_dir_all(root)?;
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| std::io::Error::other(e.to_string()))?;
    let id = hex::encode(bytes);
    let path = store_id_path(root);
    // The temp name carries the new id itself, so concurrent openers (in
    // one process or many) never share a temp file.
    let tmp = root.join(format!(".{STORE_ID_FILE}.{id}"));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(id.as_bytes())?;
        f.write_all(b"\n")?;
        f.sync_all()?;
    }
    // hard_link fails if the id file appeared meanwhile; the winner's id
    // is then the store's id.
    let linked = std::fs::hard_link(&tmp, &path);
    let _ = std::fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(id),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => read_store_id(root)?
            .ok_or_else(|| std::io::Error::other("store id vanished while being created")),
        Err(e) => Err(e),
    }
}

/// What a client concludes when it compares the store it meant to use with
/// the id a daemon reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreMatch {
    /// Same id: same store.
    Same,
    /// Different ids: a different store. Never use it silently.
    Different { expected: String, reported: String },
    /// One side has no id yet (a store never served, or an older daemon).
    Unknown,
}

/// Compare an expected id (from the local store root) with a reported one.
pub fn compare_store_ids(expected: Option<&str>, reported: Option<&str>) -> StoreMatch {
    match (expected, reported) {
        (Some(a), Some(b)) if a == b => StoreMatch::Same,
        (Some(a), Some(b)) => StoreMatch::Different {
            expected: a.to_string(),
            reported: b.to_string(),
        },
        _ => StoreMatch::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_store_gets_one_id_and_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_store_id(dir.path()).unwrap(), None);
        let a = load_or_create_store_id(dir.path()).unwrap();
        assert!(is_valid_store_id(&a));
        let b = load_or_create_store_id(dir.path()).unwrap();
        assert_eq!(a, b);
        assert_eq!(read_store_id(dir.path()).unwrap(), Some(a));
    }

    #[test]
    fn two_stores_get_different_ids() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        assert_ne!(
            load_or_create_store_id(a.path()).unwrap(),
            load_or_create_store_id(b.path()).unwrap()
        );
    }

    #[test]
    fn a_damaged_id_file_is_an_error_not_a_new_store() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(store_id_path(dir.path()), "not-an-id").unwrap();
        assert!(read_store_id(dir.path()).is_err());
        assert!(load_or_create_store_id(dir.path()).is_err());
    }

    #[test]
    fn racing_openers_agree_on_one_id() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let ids: Vec<String> = (0..8)
            .map(|_| {
                let r = root.clone();
                std::thread::spawn(move || load_or_create_store_id(&r).unwrap())
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect();
        assert!(ids.windows(2).all(|w| w[0] == w[1]), "{ids:?}");
    }

    #[test]
    fn comparison_names_the_three_outcomes() {
        assert_eq!(compare_store_ids(Some("a"), Some("a")), StoreMatch::Same);
        assert!(matches!(
            compare_store_ids(Some("a"), Some("b")),
            StoreMatch::Different { .. }
        ));
        assert_eq!(compare_store_ids(None, Some("b")), StoreMatch::Unknown);
        assert_eq!(compare_store_ids(Some("a"), None), StoreMatch::Unknown);
    }
}
