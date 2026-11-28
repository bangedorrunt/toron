# Sourced by scripts/verify-mutations.sh. bd-dgq1a.
# The durable bus tail, the one-time head init, the error retry and the
# (subscription,event) claim are all load-bearing.

CARGO_ARGS=(-p toron-core --test events_dispatcher)
TEST_FILTER=(
    a_second_bus_handle_on_the_same_store_wakes_the_dispatcher
    the_same_event_on_both_paths_delivers_once
    a_first_start_begins_at_the_bus_head_without_replaying_old_mail
    a_cursor_read_error_does_not_jump_the_cursor
    append_keeps_rows_until_the_sweep_bounds_both_tables
)

mutation "T1  the dispatcher stops reading the durable bus tail" \
    file=crates/toron-core/src/events/dispatcher.rs \
    expect=a_second_bus_handle_on_the_same_store_wakes_the_dispatcher \
    find='                        _ = tail.tick(), if tail_pool.is_some() => {
                            if let Some(pool) = &tail_pool {
                                if cursor.is_none() {
                                    cursor = self.resume_cursor(pool).await;
                                }
                                if let Some(current) = cursor {
                                    cursor = Some(self.tail_once(pool, current, &mut stuck).await);
                                }
                            }
                        }' \
    replace='                        _ = tail.tick(), if tail_pool.is_some() => {
                            let _ = &cursor;
                        }'

mutation "T2  duplicate deliveries are no longer claimed once" \
    file=crates/toron-core/src/events/store.rs \
    expect=the_same_event_on_both_paths_delivers_once \
    find='            if claimed == 0 {
                tx.commit().await?;
                return Ok(());
            }' \
    replace='            if false {
                tx.commit().await?;
                return Ok(());
            }'

mutation "T3  first start begins at zero instead of the bus head" \
    file=crates/toron-core/src/events/dispatcher.rs \
    expect=a_first_start_begins_at_the_bus_head_without_replaying_old_mail \
    find='                    Some(head)
                }
                Err(e) => {
                    tracing::warn!("events dispatcher head read failed: {e}");' \
    replace='                    Some(0)
                }
                Err(e) => {
                    tracing::warn!("events dispatcher head read failed: {e}");'

mutation "T4  a cursor read error jumps to head instead of retrying" \
    file=crates/toron-core/src/events/dispatcher.rs \
    expect=a_cursor_read_error_does_not_jump_the_cursor \
    find='                tracing::warn!("events dispatcher cursor read failed: {e}");
                None' \
    replace='                tracing::warn!("events dispatcher cursor read failed: {e}");
                Some(0)'

mutation "T5  prune moved back into append" \
    file=crates/toron-core/src/events/store.rs \
    expect=append_keeps_rows_until_the_sweep_bounds_both_tables \
    find='        tx.commit().await?;
        Ok(())
    }

    async fn poll(' \
    replace='        tx.commit().await?;
        sqlx::query("DELETE FROM event_deliveries WHERE subscription_id = ?1 AND created_us < ?2")
            .bind(id)
            .bind(now_us)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn poll('

mutation "T6  the sweep stops releasing delivery keys" \
    file=crates/toron-core/src/events/store.rs \
    expect=append_keeps_rows_until_the_sweep_bounds_both_tables \
    find='                    .bind(&id)
                    .bind(event_id)
                    .execute(&mut *tx)' \
    replace='                    .bind(&id)
                    .bind("__none__")
                    .execute(&mut *tx)'
