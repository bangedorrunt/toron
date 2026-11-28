# Sourced by scripts/verify-mutations.sh. bd-c224j.
CARGO_ARGS=(-p toron-core --lib)
TEST_FILTER=(a_periodic_checkpoint_does_not_stall_a_writer_behind_a_reader)

mutation "C1  periodic checkpoint restored to TRUNCATE" \
    file=crates/toron-core/src/bus/event_store.rs \
    expect=a_periodic_checkpoint_does_not_stall_a_writer_behind_a_reader \
    find='        let (_busy, log, _checkpointed) = self.checkpoint(CheckpointMode::Passive).await;
        if log > WAL_TRUNCATE_FRAME_BOUND {
            let (busy, _, _) = self.checkpoint(CheckpointMode::Truncate).await;
            if busy != 0 {
                tracing::warn!(busy, log, "wal TRUNCATE busy; leaving the WAL for shutdown");
            }
        }' \
    replace='        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&self.pool)
            .await;'
