//! bd-lease-ledger-ambient-7l31n: the acquire/conflict path must take its
//! closed-bead set from an injected port, never from the ambient tracker.
//!
//! This lives in `tests/` on purpose: toron-core is built without `cfg(test)`
//! here, which is exactly the build where the old reconcile read
//! `.beads/issues.jsonl` from the cwd ancestors.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
use toron_core::closed_beads::ClosedBeads;
use toron_core::index::schema;
use toron_core::mailbox::Mailbox;
use toron_core::nostr::identity::AgentProfile;

const PROJECT: &str = "closed-port";
const PASS: &str = "closed-port-pass";
const CLOSED: &str = "bd-port-closed-x";
const PINS: [&str; 2] = ["BlueLake", "RoseDune"];

struct CwdGuard(PathBuf);

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.0);
    }
}

async fn world(tag: &str, port: Option<Arc<dyn ClosedBeads>>) -> (Mailbox, PathBuf, PathBuf) {
    let db = std::env::temp_dir().join(format!(
        "toron-closed-{tag}-{}.sqlite",
        uuid::Uuid::new_v4()
    ));
    let pool = schema::connect(db.to_str().unwrap())
        .await
        .expect("connect");
    schema::migrate(&pool).await.expect("migrate");
    let bus = InProcessBus::open(pool.clone(), InProcessBusConfig::default())
        .await
        .expect("bus");
    let data =
        std::env::temp_dir().join(format!("toron-closed-data-{tag}-{}", uuid::Uuid::new_v4()));
    let mut mailbox = Mailbox::new(
        Arc::new(bus),
        data.clone(),
        Some(toron_core::keys::generate()),
    )
    .with_agent_passphrase(PASS)
    .with_index_pool(pool);
    if let Some(port) = port {
        mailbox = mailbox.with_closed_beads(port);
    }
    for pin in PINS {
        mailbox
            .register_agent(
                PROJECT,
                &AgentProfile {
                    name: pin.to_string(),
                    program: None,
                    model: None,
                    persona: None,
                    task_description: None,
                },
            )
            .await
            .expect("register");
    }
    (mailbox, db, data)
}

struct FakeClosedBeads(BTreeSet<String>);

impl ClosedBeads for FakeClosedBeads {
    fn closed_bead_ids(&self) -> BTreeSet<String> {
        self.0.clone()
    }
}

async fn hold_then_probe(
    tag: &str,
    port: Option<Arc<dyn ClosedBeads>>,
) -> toron_core::mailbox::AcquireResult {
    let (mailbox, db, data) = world(tag, port).await;
    let held = mailbox
        .file_reservation_paths(
            PROJECT,
            PINS[0],
            &["src/reconcile.rs".into()],
            Some(3600),
            true,
            Some(CLOSED),
        )
        .await
        .expect("holder acquire");
    assert_eq!(held.granted.len(), 1, "holder grant: {held:?}");
    let probe = mailbox
        .file_reservation_paths(
            PROJECT,
            PINS[1],
            &["src/reconcile.rs".into()],
            Some(3600),
            true,
            Some("other"),
        )
        .await
        .expect("peer acquire");
    let _ = std::fs::remove_file(&db);
    let _ = std::fs::remove_dir_all(&data);
    probe
}

/// The sandbox's fake ledger says `CLOSED` is closed. With no port wired the
/// lease must still block; a wired fake port drops it.
#[tokio::test]
async fn the_closed_bead_reconcile_reads_only_the_injected_port() {
    let root = std::env::temp_dir().join(format!("toron-closed-ledger-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(root.join(".beads")).expect("ledger dir");
    std::fs::write(
        root.join(".beads/issues.jsonl"),
        format!("{{\"id\":\"{CLOSED}\",\"status\":\"closed\"}}\n"),
    )
    .expect("ledger file");
    let _cwd = CwdGuard(std::env::current_dir().expect("cwd"));
    std::env::set_current_dir(&root).expect("enter sandbox");

    let probe = hold_then_probe("no-port", None).await;
    assert!(
        probe.granted.is_empty(),
        "a lease reasoned by a closed bead blocks when no port is wired: {probe:?}"
    );
    assert!(
        !probe.conflicts.is_empty(),
        "the no-port acquire must report the hard conflict: {probe:?}"
    );

    let wired = hold_then_probe(
        "port",
        Some(Arc::new(FakeClosedBeads(BTreeSet::from([
            CLOSED.to_string()
        ])))),
    )
    .await;
    assert_eq!(
        wired.granted.len(),
        1,
        "a wired closed-bead port drops the lease: {wired:?}"
    );
    assert!(
        wired.conflicts.is_empty() && wired.soft_conflicts.is_empty(),
        "the dropped lease blocks nothing: {wired:?}"
    );
}
