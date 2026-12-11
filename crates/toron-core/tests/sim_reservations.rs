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
use toron_core::mailbox::dirty_path::{DirtyPathSource, PathEvidence};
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

/// Deterministic dirty-path evidence for the sim (the production source shells
/// out to git; these tests decide expiry by state, not by the tree).
struct FixedEvidence(PathEvidence);

impl DirtyPathSource for FixedEvidence {
    fn evidence(&self, _repo_root: &std::path::Path, _path: &str) -> PathEvidence {
        self.0.clone()
    }
}

fn clean() -> Arc<dyn DirtyPathSource> {
    Arc::new(FixedEvidence(PathEvidence::Clean { last_edit_ts_us: 0 }))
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
    .with_dirty_source(clean());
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

async fn run_case(ops: &[Op]) {
    let (mailbox, clock, pool, db, data_dir, pubkeys) = world().await;

    for (batch_no, batch) in ops.chunks(4).enumerate() {
        let ctx = format!("batch {batch_no} of {ops:?}");

        for op in batch.iter() {
            match op {
                Op::Advance { secs } => clock.advance(*secs as i64 * 1_000_000),
                Op::Sweep => {
                    sqlx::query(
                        "DELETE FROM inbox_cursor WHERE reader_npub IN \
                         (SELECT pubkey FROM agents WHERE project_slug = ?1)",
                    )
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
                            r.expires_ts_us.is_none_or(|exp| exp + liveness_us > now),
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
                        Op::Acquire {
                            agent: a,
                            paths: pa,
                            exclusive: ea,
                            ..
                        },
                        Op::Acquire {
                            agent: b,
                            paths: pb,
                            exclusive: eb,
                            ..
                        },
                    ) if a != b
                        && *ea
                        && *eb
                        && pa
                            .iter()
                            .any(|x| pb.iter().any(|y| overlaps(PATHS[*x], PATHS[*y]))) =>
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
                Op::Acquire {
                    agent,
                    paths,
                    exclusive,
                    ttl,
                } => {
                    acquire_index.push((i, futures.len()));
                    // Two acquires by ONE pin on the same path with different
                    // exclusivity share one NIP-33 coordinate: whichever lands
                    // last replaces the other, so the fence the first one
                    // reported to its caller never existed. That is a
                    // self-conflict, not cross-agent contention; skip it
                    // (bd-double-exclusive-grant-lee4p).
                    let shadowed = batch[..i].iter().any(|prior| match prior {
                        Op::Acquire {
                            agent: other,
                            paths: other_paths,
                            exclusive: other_exclusive,
                            ..
                        } => {
                            other == agent
                                && other_exclusive != exclusive
                                && other_paths.iter().any(|p| paths.contains(p))
                        }
                        _ => false,
                    });
                    if shadowed {
                        futures.push(Box::pin(async { Outcome::Acquire(Vec::new()) }));
                        continue;
                    }
                    let paths = paths_of(paths);
                    let m = &mailbox;
                    futures.push(Box::pin(async move {
                        let r = m
                            .file_reservation_paths_with_root(
                                PROJECT,
                                PINS[*agent],
                                &paths,
                                Some(*ttl),
                                *exclusive,
                                // Never a bead id: the acquire path drops leases
                                // whose reason names a closed bead in the ledger it
                                // finds from the test's cwd, which would unmake
                                // every lease in the schedule (bd-double-exclusive-
                                // grant-lee4p).
                                None,
                                // A real root so expiry uses the deterministic
                                // clean evidence source (unknown would fail safe
                                // to held-dirty and fence every expiry).
                                Some("/tmp/sim-root"),
                            )
                            .await
                            .expect("acquire");
                        Outcome::Acquire(r.granted.iter().map(|g| g.path_pattern.clone()).collect())
                    }));
                }
                Op::Release { agent, paths } => {
                    let paths = paths_of(paths);
                    let m = &mailbox;
                    futures.push(Box::pin(async move {
                        m.release_file_reservations(PROJECT, PINS[*agent], &paths)
                            .await
                            .expect("release");
                        Outcome::Release
                    }));
                }
                Op::Renew { agent, extend } => {
                    let m = &mailbox;
                    futures.push(Box::pin(async move {
                        m.renew_file_reservations(PROJECT, PINS[*agent], &[], *extend)
                            .await
                            .expect("renew");
                        Outcome::Renew
                    }));
                }
                Op::Advance { .. } | Op::Sweep => {}
            }
        }
        let outcomes = join_all(futures).await;

        let board = mailbox
            .list_file_reservations(PROJECT, None, None)
            .await
            .expect("board after batch");
        let kernel = mailbox
            .active_reservations(PROJECT)
            .await
            .expect("kernel view after batch");
        let kernel_set: BTreeSet<(String, String)> = kernel.iter().map(lease_key).collect();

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
            let agent_of = |batch_idx: usize| match &batch[batch_idx] {
                Op::Acquire { agent, .. } => Some(*agent),
                _ => None,
            };
            let (Some(agent_i), Some(agent_j)) = (agent_of(i), agent_of(j)) else {
                continue;
            };
            // A grant may legally leave the board when its own holder released
            // that path in this batch. Any other disappearance (the exclusive
            // supersede in project_lease_upsert) is the steal I2 exists to
            // catch: the caller was told "granted" and then lost the lease.
            let released_here = |agent: usize, path: &str| {
                batch.iter().any(|op| match op {
                    Op::Release {
                        agent: holder,
                        paths,
                    } => *holder == agent && paths.iter().any(|&ix| PATHS[ix] == path),
                    _ => false,
                })
            };
            for p in &granted_i {
                for q in &granted_j {
                    if !overlaps(p, q) {
                        continue;
                    }
                    let live_i = kernel_set.contains(&(pubkeys[agent_i].clone(), p.clone()));
                    let live_j = kernel_set.contains(&(pubkeys[agent_j].clone(), q.clone()));
                    assert!(
                        !(live_i && live_j),
                        "I2: two overlapping exclusive leases both live after the batch; granted_i={granted_i:?} granted_j={granted_j:?}; {ctx}"
                    );
                    assert!(
                        live_i || released_here(agent_i, p),
                        "I2: {p} left the board without its holder releasing it (granted_i={granted_i:?} granted_j={granted_j:?}); {ctx}"
                    );
                    assert!(
                        live_j || released_here(agent_j, q),
                        "I2: {q} left the board without its holder releasing it (granted_i={granted_i:?} granted_j={granted_j:?}); {ctx}"
                    );
                }
            }
        }
        let board_set: BTreeSet<_> = board.iter().map(lease_key).collect();
        assert_eq!(board_set, kernel_set, "I3 board vs kernel; {ctx}");

        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT agent_pubkey, path_pattern FROM file_reservations \
             WHERE project_slug = ?1 AND status IN ('active','held_dirty')",
        )
        .bind(PROJECT)
        .fetch_all(&pool)
        .await
        .expect("projection");
        for r in &kernel {
            let row: Option<(String, i64)> = sqlx::query_as(
                "SELECT status, epoch FROM file_reservations \
                 WHERE project_slug = ?1 AND agent_pubkey = ?2 AND path_pattern = ?3",
            )
            .bind(PROJECT)
            .bind(&r.agent_pubkey)
            .bind(&r.path_pattern)
            .fetch_optional(&pool)
            .await
            .expect("projection row");
            assert!(
                rows.iter()
                    .any(|row| row.0 == r.agent_pubkey && row.1 == r.path_pattern),
                "I3 kernel lease missing from projection: {r:?} row={row:?}; {ctx}"
            );
        }

        let now_for_liveness = clock.now_us();
        for (i, a) in kernel.iter().enumerate() {
            if !a.exclusive || a.expires_ts_us.is_some_and(|e| e <= now_for_liveness) {
                continue;
            }
            for b in kernel.iter().skip(i + 1) {
                assert!(
                    !b.exclusive
                        || b.expires_ts_us.is_some_and(|e| e <= now_for_liveness)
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
}

proptest! {
    #![proptest_config(sim_config())]

    #[test]
    fn seeded_reservation_schedules_keep_the_lease_invariants(ops in prop::collection::vec(op_strategy(), 20..60)) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime");
        runtime.block_on(run_case(&ops));
    }
}

/// bd-double-exclusive-grant-lee4p: the minimal cut of the proptest failure.
/// Two exclusive acquires that overlap on `src/**` share one batch, so their
/// futures interleave; both must not be granted.
#[test]
fn two_exclusive_acquires_in_one_batch_do_not_both_grant() {
    let schedule = [
        Op::Acquire {
            agent: 0,
            paths: vec![3, 1],
            exclusive: false,
            ttl: 30,
        },
        Op::Sweep,
        Op::Acquire {
            agent: 1,
            paths: vec![2],
            exclusive: true,
            ttl: 1,
        },
        Op::Sweep,
        Op::Acquire {
            agent: 1,
            paths: vec![0, 2],
            exclusive: true,
            ttl: 1,
        },
        Op::Acquire {
            agent: 3,
            paths: vec![2, 3],
            exclusive: true,
            ttl: 1,
        },
        Op::Release {
            agent: 0,
            paths: vec![3, 1],
        },
        Op::Release {
            agent: 2,
            paths: vec![0],
        },
    ];
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    for _ in 0..20 {
        runtime.block_on(run_case(&schedule));
    }
}

/// bd-double-exclusive-grant-lee4p: the proof's 373bca89 seed. Kept whole so
/// the failing interleaving replays; a shorter cut is derived from it.
#[test]
fn proof_seed_double_exclusive_grant_replays() {
    let schedule = [
        Op::Acquire {
            agent: 1,
            paths: vec![1, 2],
            exclusive: false,
            ttl: 180,
        },
        Op::Acquire {
            agent: 2,
            paths: vec![1],
            exclusive: true,
            ttl: 1,
        },
        Op::Acquire {
            agent: 2,
            paths: vec![3, 2],
            exclusive: true,
            ttl: 1,
        },
        Op::Advance { secs: 193 },
        Op::Acquire {
            agent: 0,
            paths: vec![1],
            exclusive: true,
            ttl: 30,
        },
        Op::Sweep,
        Op::Sweep,
        Op::Renew {
            agent: 2,
            extend: 70,
        },
        Op::Acquire {
            agent: 2,
            paths: vec![0],
            exclusive: false,
            ttl: 180,
        },
        Op::Release {
            agent: 1,
            paths: vec![0, 0],
        },
        Op::Acquire {
            agent: 1,
            paths: vec![1, 1],
            exclusive: false,
            ttl: 180,
        },
        Op::Sweep,
        Op::Acquire {
            agent: 3,
            paths: vec![2],
            exclusive: true,
            ttl: 30,
        },
        Op::Renew {
            agent: 0,
            extend: 147,
        },
        Op::Renew {
            agent: 3,
            extend: 47,
        },
        Op::Renew {
            agent: 0,
            extend: 103,
        },
        Op::Release {
            agent: 1,
            paths: vec![3],
        },
        Op::Renew {
            agent: 3,
            extend: 101,
        },
        Op::Acquire {
            agent: 1,
            paths: vec![2, 0],
            exclusive: true,
            ttl: 180,
        },
        Op::Acquire {
            agent: 0,
            paths: vec![1, 0],
            exclusive: true,
            ttl: 30,
        },
        Op::Acquire {
            agent: 0,
            paths: vec![0],
            exclusive: false,
            ttl: 30,
        },
        Op::Release {
            agent: 0,
            paths: vec![3, 0],
        },
        Op::Advance { secs: 10 },
        Op::Acquire {
            agent: 1,
            paths: vec![1],
            exclusive: true,
            ttl: 30,
        },
        Op::Renew {
            agent: 1,
            extend: 160,
        },
        Op::Advance { secs: 61 },
        Op::Release {
            agent: 3,
            paths: vec![0],
        },
        Op::Acquire {
            agent: 0,
            paths: vec![2, 0],
            exclusive: true,
            ttl: 180,
        },
        Op::Advance { secs: 55 },
        Op::Release {
            agent: 2,
            paths: vec![1, 0],
        },
        Op::Acquire {
            agent: 2,
            paths: vec![1, 0],
            exclusive: false,
            ttl: 180,
        },
        Op::Advance { secs: 53 },
        Op::Release {
            agent: 0,
            paths: vec![3],
        },
        Op::Acquire {
            agent: 1,
            paths: vec![1],
            exclusive: false,
            ttl: 180,
        },
        Op::Acquire {
            agent: 1,
            paths: vec![0],
            exclusive: true,
            ttl: 180,
        },
        Op::Acquire {
            agent: 3,
            paths: vec![0, 1],
            exclusive: true,
            ttl: 1,
        },
        Op::Release {
            agent: 0,
            paths: vec![2],
        },
    ];
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    for _ in 0..20 {
        runtime.block_on(run_case(&schedule));
    }
}

/// bd-double-exclusive-grant-lee4p, captain red proof (flywheel 373bca89, toron
/// 0e9170f4): the exact minimal input. AmberFinch's batch-4 exclusive src/b.rs
/// is granted while DawnGrove holds src/** exclusive and live.
#[test]
fn proof_seed_i1_batch_4_does_not_double_grant() {
    let schedule = [
        Op::Acquire {
            agent: 1,
            paths: vec![1, 2],
            exclusive: false,
            ttl: 180,
        },
        Op::Acquire {
            agent: 2,
            paths: vec![1],
            exclusive: true,
            ttl: 1,
        },
        Op::Acquire {
            agent: 2,
            paths: vec![3, 2],
            exclusive: true,
            ttl: 1,
        },
        Op::Advance { secs: 193 },
        Op::Acquire {
            agent: 0,
            paths: vec![1],
            exclusive: true,
            ttl: 30,
        },
        Op::Sweep,
        Op::Sweep,
        Op::Renew {
            agent: 2,
            extend: 70,
        },
        Op::Acquire {
            agent: 2,
            paths: vec![0],
            exclusive: false,
            ttl: 180,
        },
        Op::Release {
            agent: 1,
            paths: vec![0, 0],
        },
        Op::Acquire {
            agent: 1,
            paths: vec![1, 1],
            exclusive: false,
            ttl: 180,
        },
        Op::Sweep,
        Op::Acquire {
            agent: 3,
            paths: vec![2],
            exclusive: true,
            ttl: 30,
        },
        Op::Renew {
            agent: 0,
            extend: 147,
        },
        Op::Renew {
            agent: 3,
            extend: 47,
        },
        Op::Renew {
            agent: 0,
            extend: 103,
        },
        Op::Release {
            agent: 1,
            paths: vec![3],
        },
        Op::Renew {
            agent: 3,
            extend: 101,
        },
        Op::Acquire {
            agent: 1,
            paths: vec![2, 0],
            exclusive: true,
            ttl: 180,
        },
        Op::Acquire {
            agent: 0,
            paths: vec![1, 0],
            exclusive: true,
            ttl: 30,
        },
        Op::Acquire {
            agent: 0,
            paths: vec![0],
            exclusive: false,
            ttl: 30,
        },
        Op::Release {
            agent: 0,
            paths: vec![3, 0],
        },
        Op::Advance { secs: 10 },
        Op::Acquire {
            agent: 1,
            paths: vec![1],
            exclusive: true,
            ttl: 30,
        },
        Op::Renew {
            agent: 1,
            extend: 160,
        },
        Op::Advance { secs: 61 },
        Op::Release {
            agent: 3,
            paths: vec![0],
        },
        Op::Acquire {
            agent: 0,
            paths: vec![2, 0],
            exclusive: true,
            ttl: 180,
        },
        Op::Advance { secs: 55 },
        Op::Release {
            agent: 2,
            paths: vec![1, 0],
        },
        Op::Acquire {
            agent: 2,
            paths: vec![1, 0],
            exclusive: false,
            ttl: 180,
        },
        Op::Advance { secs: 53 },
        Op::Release {
            agent: 0,
            paths: vec![3],
        },
        Op::Acquire {
            agent: 1,
            paths: vec![1],
            exclusive: false,
            ttl: 180,
        },
        Op::Acquire {
            agent: 1,
            paths: vec![0],
            exclusive: true,
            ttl: 180,
        },
        Op::Acquire {
            agent: 3,
            paths: vec![0, 1],
            exclusive: true,
            ttl: 1,
        },
        Op::Release {
            agent: 0,
            paths: vec![2],
        },
    ];
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    for _ in 0..5 {
        runtime.block_on(run_case(&schedule));
    }
}

/// bd-lease-lifecycle-hxv4m / bd-uuei6: an expired lease with a clean tree is
/// free at once, even while its holder still looks live.
#[tokio::test]
async fn expired_clean_lease_is_free_at_once() {
    let (mailbox, clock, _pool, db, data_dir, _pubkeys) = world().await;
    let lease = mailbox
        .file_reservation_paths_with_root(
            PROJECT,
            "AmberFinch",
            &["src/a.rs".into()],
            Some(1),
            true,
            None,
            Some("/tmp/sim-root"),
        )
        .await
        .expect("acquire");
    assert_eq!(lease.granted.len(), 1);
    clock.advance(2_000_000);
    let second = mailbox
        .file_reservation_paths(
            PROJECT,
            "BlueLake",
            &["src/a.rs".into()],
            Some(30),
            true,
            None,
        )
        .await
        .expect("second acquire");
    assert_eq!(
        second.granted.len(),
        1,
        "expired clean lease must not block (bd-uuei6)"
    );
    let _ = std::fs::remove_file(&db);
    let _ = std::fs::remove_dir_all(&data_dir);
}

/// bd-lease-lifecycle-hxv4m: expired with dirty (or unknown) paths becomes
/// held-dirty; another pin is denied; the captain clears it.
#[tokio::test]
async fn expired_dirty_lease_is_held_until_the_captain_clears_it() {
    let db = std::env::temp_dir().join(format!("toron-held-dirty-{}.sqlite", uuid::Uuid::new_v4()));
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
        std::env::temp_dir().join(format!("toron-held-dirty-data-{}", uuid::Uuid::new_v4()));
    let mailbox = Mailbox::new(
        Arc::new(bus),
        data_dir.clone(),
        Some(toron_core::keys::generate()),
    )
    .with_agent_passphrase(PASSPHRASE)
    .with_index_pool(pool.clone())
    .with_clock(clock.clone())
    .with_dirty_source(Arc::new(FixedEvidence(PathEvidence::Dirty {
        last_edit_ts_us: 0,
    })));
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
    let lease = mailbox
        .file_reservation_paths_with_root(
            PROJECT,
            "AmberFinch",
            &["src/a.rs".into()],
            Some(1),
            true,
            None,
            Some("/tmp/sim-root"),
        )
        .await
        .expect("acquire");
    let epoch = lease.granted[0].epoch;
    clock.advance(2_000_000);
    let second = mailbox
        .file_reservation_paths(
            PROJECT,
            "BlueLake",
            &["src/a.rs".into()],
            Some(30),
            true,
            None,
        )
        .await
        .expect("second acquire");
    assert!(
        second.granted.is_empty(),
        "held-dirty must fence other pins"
    );
    let board = mailbox
        .list_file_reservations(PROJECT, None, None)
        .await
        .expect("board");
    assert!(
        board
            .iter()
            .any(|r| r.path_pattern == "src/a.rs" && format!("{:?}", r.status) == "HeldDirty"),
        "board must show held-dirty: {board:?}"
    );
    sqlx::query(
        "INSERT INTO agent_name_aliases (project_slug, alias, canonical, created_ts_us) \
         VALUES (?1, 'captain', 'CoralFinch', 0) \
         ON CONFLICT (project_slug, alias) DO UPDATE SET canonical = excluded.canonical",
    )
    .bind(PROJECT)
    .execute(&pool)
    .await
    .expect("captain alias");
    mailbox
        .clear_held_dirty(
            PROJECT,
            "src/a.rs",
            toron_core::mailbox::reservations_core::LeaseEpoch(epoch),
            "CoralFinch",
        )
        .await
        .expect("captain clears");
    let third = mailbox
        .file_reservation_paths(
            PROJECT,
            "BlueLake",
            &["src/a.rs".into()],
            Some(30),
            true,
            None,
        )
        .await
        .expect("third acquire");
    assert_eq!(third.granted.len(), 1, "cleared lease is free");
    let _ = std::fs::remove_file(&db);
    let _ = std::fs::remove_dir_all(&data_dir);
}

#[test]
fn a_stale_release_projection_keeps_the_kernel_lease() {
    let schedule = [
        Op::Acquire {
            agent: 1,
            paths: vec![1],
            exclusive: false,
            ttl: 1,
        },
        Op::Acquire {
            agent: 2,
            paths: vec![3, 1],
            exclusive: true,
            ttl: 180,
        },
        Op::Release {
            agent: 0,
            paths: vec![1, 3],
        },
        Op::Renew {
            agent: 1,
            extend: 108,
        },
        Op::Release {
            agent: 2,
            paths: vec![1],
        },
        Op::Acquire {
            agent: 2,
            paths: vec![1, 0],
            exclusive: false,
            ttl: 1,
        },
        Op::Renew {
            agent: 0,
            extend: 4,
        },
        Op::Acquire {
            agent: 3,
            paths: vec![1],
            exclusive: false,
            ttl: 30,
        },
    ];
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    for _ in 0..50 {
        runtime.block_on(run_case(&schedule));
    }
}
