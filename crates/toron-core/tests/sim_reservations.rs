use std::collections::BTreeSet;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;

use futures_util::future::join_all;
use proptest::prelude::*;
use toron_core::bus::in_process::{InProcessBus, InProcessBusConfig};
use toron_core::index::schema;
use toron_core::index::writer::{Clock, FakeClock};
use toron_core::mailbox::dirty_path::UnknownDirtyPathSource;
use toron_core::mailbox::reservations::DEFAULT_RESERVATION_TTL_SECS;
use toron_core::mailbox::{Mailbox, Reservation, overlaps};
use toron_core::nostr::identity::AgentProfile;

const PROJECT: &str = "sim";
const PATHS: [&str; 4] = ["src/a.rs", "src/b.rs", "src/**", "docs/x.md"];
const PINS: [&str; 4] = ["AmberFinch", "BlueLake", "CoralFinch", "DawnGrove"];
const PASSPHRASE: &str = "sim-reservation-pass";

#[derive(Clone, Debug)]
enum Op {
    Acquire {
        agent: usize,
        paths: Vec<usize>,
        exclusive: bool,
        ttl: u64,
    },
    Release {
        agent: usize,
        paths: Vec<usize>,
    },
    Renew {
        agent: usize,
        extend: u64,
    },
    Advance {
        secs: u64,
    },
    Sweep,
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        (
            0usize..PINS.len(),
            prop::collection::vec(0usize..PATHS.len(), 1..=2),
            any::<bool>(),
            prop_oneof![Just(1u64), Just(30u64), Just(180u64)],
        )
            .prop_map(|(agent, paths, exclusive, ttl)| Op::Acquire {
                agent,
                paths,
                exclusive,
                ttl,
            }),
        (
            0usize..PINS.len(),
            prop::collection::vec(0usize..PATHS.len(), 1..=2)
        )
            .prop_map(|(agent, paths)| Op::Release { agent, paths }),
        (0usize..PINS.len(), 1u64..180u64).prop_map(|(agent, extend)| Op::Renew { agent, extend }),
        (0u64..200u64).prop_map(|secs| Op::Advance { secs }),
        Just(Op::Sweep),
    ]
}

fn paths_of(indices: &[usize]) -> Vec<String> {
    indices.iter().map(|&i| PATHS[i].to_string()).collect()
}

#[derive(Debug)]
enum Outcome {
    Acquire(Vec<String>),
    Release,
    Renew,
}

fn lease_key(r: &Reservation) -> (String, String) {
    (r.agent_pubkey.clone(), r.path_pattern.clone())
}

async fn world() -> (
    Mailbox,
    Arc<FakeClock>,
    sqlx::SqlitePool,
    PathBuf,
    PathBuf,
    [String; 4],
) {
    let db = std::env::temp_dir().join(format!("toron-sim-res-{}.sqlite", uuid::Uuid::new_v4()));
    let pool = schema::connect(db.to_str().unwrap())
        .await
        .expect("connect");
    schema::migrate(&pool).await.expect("migrate");
    let clock = Arc::new(FakeClock::new(1_700_000_000_000_000));
    let bus =
        InProcessBus::open_with_clock(pool.clone(), InProcessBusConfig::default(), clock.clone())
            .await
            .expect("bus");
    let data_dir =
        std::env::temp_dir().join(format!("toron-sim-res-data-{}", uuid::Uuid::new_v4()));
    let mailbox = Mailbox::new(
        Arc::new(bus),
        data_dir.clone(),
        Some(toron_core::keys::generate()),
    )
    .with_agent_passphrase(PASSPHRASE)
    .with_index_pool(pool.clone())
    .with_clock(clock.clone())
    .with_dirty_source(Arc::new(UnknownDirtyPathSource));
    let mut pubkeys: [String; PINS.len()] = std::array::from_fn(|_| String::new());
    for (i, pin) in PINS.iter().enumerate() {
        let agent = mailbox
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
        pubkeys[i] = agent.npub;
    }
    (mailbox, clock, pool, db, data_dir, pubkeys)
}

fn sim_config() -> ProptestConfig {
    let mut config = ProptestConfig::default();
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 4;
    }
    if std::env::var_os("PROPTEST_MAX_SHRINK_ITERS").is_none() {
        config.max_shrink_iters = 1;
    }
    config
}

proptest! {
    #![proptest_config(sim_config())]

    #[test]
    fn seeded_reservation_schedules_keep_the_lease_invariants(ops in prop::collection::vec(op_strategy(), 20..60)) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(async {
            let (mailbox, clock, pool, db, data_dir, pubkeys) = world().await;

            for (batch_no, batch) in ops.chunks(4).enumerate() {
                let ctx = format!("batch {batch_no} of {ops:?}");

                for op in batch.iter() {
                    match op {
                        Op::Advance { secs } => clock.advance(*secs as i64 * 1_000_000),
                        Op::Sweep => {
                            sqlx::query("DELETE FROM inbox_cursors WHERE project_slug = ?1")
                                .bind(PROJECT)
                                .execute(&pool)
                                .await
                                .expect("idle holders for sweep");
                            clock.advance(181 * 1_000_000);
                            let now = clock.now_us();
                            for r in mailbox
                                .active_reservations(PROJECT)
                                .await
                                .expect("sweep reads the live set")
                            {
                                let liveness_us = DEFAULT_RESERVATION_TTL_SECS as i64 * 1_000_000;
                                assert!(
                                    r.expires_ts_us
                                        .is_none_or(|exp| exp + liveness_us > now),
                                    "I4 after sweep: an expired lease outlived its TTL plus the liveness window: {r:?} at {now}; {ctx}"
                                );
                            }
                        }
                        _ => {}
                    }
                }

                let before = mailbox
                    .list_file_reservations(PROJECT, None, None)
                    .await
                    .expect("board before batch");
                let before_set: BTreeSet<_> = before.iter().map(lease_key).collect();

                let competing: Vec<(usize, usize)> = (0..batch.len())
                    .flat_map(|i| {
                        (i + 1..batch.len()).filter_map(move |j| match (&batch[i], &batch[j]) {
                            (
                                Op::Acquire { agent: a, paths: pa, exclusive: ea, .. },
                                Op::Acquire { agent: b, paths: pb, exclusive: eb, .. },
                            ) if a != b && *ea && *eb
                                && pa.iter().any(|x| pb.iter().any(|y| overlaps(PATHS[*x], PATHS[*y]))) =>
                            {
                                Some((i, j))
                            }
                            _ => None,
                        })
                    })
                    .collect();

                let mut futures: Vec<Pin<Box<dyn Future<Output = Outcome>>>> = Vec::new();
                let mut acquire_index = Vec::new();
                for (i, op) in batch.iter().enumerate() {
                    match op {
                        Op::Acquire { agent, paths, exclusive, ttl } => {
                            acquire_index.push((i, futures.len()));
                            let paths = paths_of(paths);
                            let m = &mailbox;
                            futures.push(Box::pin(async move {
                                let r = m
                                    .file_reservation_paths(
                                        PROJECT,
                                        PINS[*agent],
                                        &paths,
                                        Some(*ttl),
                                        *exclusive,
                                        Some("bd-gdg2.7"),
                                    )
                                    .await
                                    .expect("acquire");
                                Outcome::Acquire(
                                    r.granted
                                        .iter()
                                        .map(|g| g.path_pattern.clone())
                                        .collect(),
                                )
                            }));
                        }
                        Op::Release { agent, paths } => {
                            let paths = paths_of(paths);
                            let m = &mailbox;
                            futures.push(Box::pin(async move {
                                m
                                    .release_file_reservations(PROJECT, PINS[*agent], &paths)
                                    .await
                                    .expect("release");
                                Outcome::Release
                            }));
                        }
                        Op::Renew { agent, extend } => {
                            let m = &mailbox;
                            futures.push(Box::pin(async move {
                                m
                                    .renew_file_reservations(
                                        PROJECT,
                                        PINS[*agent],
                                        &[],
                                        *extend,
                                    )
                                    .await
                                    .expect("renew");
                                Outcome::Renew
                            }));
                        }
                        Op::Advance { .. } | Op::Sweep => {}
                    }
                }
                let outcomes = join_all(futures).await;

                for (i, j) in competing {
                    let granted_i = acquire_index
                        .iter()
                        .find(|(batch_idx, _)| *batch_idx == i)
                        .and_then(|(_, out_idx)| match &outcomes[*out_idx] {
                            Outcome::Acquire(paths) => Some(paths.clone()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    let granted_j = acquire_index
                        .iter()
                        .find(|(batch_idx, _)| *batch_idx == j)
                        .and_then(|(_, out_idx)| match &outcomes[*out_idx] {
                            Outcome::Acquire(paths) => Some(paths.clone()),
                            _ => None,
                        })
                        .unwrap_or_default();
                    assert!(
                        !granted_i
                            .iter()
                            .any(|p| granted_j.iter().any(|q| overlaps(p, q))),
                        "I2: two overlapping exclusive acquires both granted on an overlapping path; granted_i={granted_i:?} granted_j={granted_j:?}; {ctx}"
                    );
                }

                let board = mailbox
                    .list_file_reservations(PROJECT, None, None)
                    .await
                    .expect("board after batch");
                let kernel = mailbox
                    .active_reservations(PROJECT)
                    .await
                    .expect("kernel view after batch");
                let board_set: BTreeSet<_> = board.iter().map(lease_key).collect();
                let kernel_set: BTreeSet<_> = kernel.iter().map(lease_key).collect();
                assert_eq!(board_set, kernel_set, "I3 board vs kernel; {ctx}");

                let rows: Vec<(String, String)> = sqlx::query_as(
                    "SELECT agent_pubkey, path_pattern FROM file_reservations \
                     WHERE project_slug = ?1 AND status = 'active'",
                )
                .bind(PROJECT)
                .fetch_all(&pool)
                .await
                .expect("projection");
                for r in &kernel {
                    assert!(
                        rows.iter().any(|row| row.0 == r.agent_pubkey && row.1 == r.path_pattern),
                        "I3 kernel lease missing from projection: {r:?}; {ctx}"
                    );
                }

                for (i, a) in kernel.iter().enumerate() {
                    if !a.exclusive {
                        continue;
                    }
                    for b in kernel.iter().skip(i + 1) {
                        assert!(
                            !b.exclusive
                                || a.agent_pubkey == b.agent_pubkey
                                || !overlaps(&a.path_pattern, &b.path_pattern),
                            "I1: overlapping exclusive leases by different agents: {a:?} {b:?}; {ctx}"
                        );
                    }
                }

                let now = clock.now_us();
                for gone in before_set.difference(&kernel_set) {
                    let prior = before.iter().find(|r| lease_key(r) == *gone);
                    let released_by_holder = batch.iter().any(|op| match op {
                        Op::Release { agent, .. } => {
                            prior.is_some_and(|r| r.agent_pubkey == pubkeys[*agent])
                        }
                        _ => false,
                    });
                    let expired = prior
                        .and_then(|r| r.expires_ts_us)
                        .is_some_and(|exp| exp <= now);
                    let acquired_same = batch.iter().any(|op| match op {
                        Op::Acquire { agent, paths, .. } => {
                            prior.is_some_and(|r| r.agent_pubkey == pubkeys[*agent])
                                && paths.iter().any(|&i| overlaps(PATHS[i], &gone.1))
                        }
                        _ => false,
                    });
                    assert!(
                        released_by_holder || expired || acquired_same,
                        "I5: a non-holder release removed {gone:?}; {ctx}"
                    );
                }
            }

            let _ = std::fs::remove_file(&db);
            let _ = std::fs::remove_dir_all(&data_dir);
        });
    }
}
