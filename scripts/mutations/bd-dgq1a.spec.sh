# Sourced by scripts/verify-mutations.sh. bd-dgq1a.
# The durable bus tail and the (subscription,event) dedupe are both load-bearing.

CARGO_ARGS=(-p toron-core --test events_dispatcher)
TEST_FILTER=(
    a_second_bus_handle_on_the_same_store_wakes_the_dispatcher
    the_same_event_on_both_paths_delivers_once
)

mutation "T1  the dispatcher stops reading the durable bus tail" \
    file=crates/toron-core/src/events/dispatcher.rs \
    expect=a_second_bus_handle_on_the_same_store_wakes_the_dispatcher \
    find='                        _ = tail.tick(), if tail_pool.is_some() => {
                            if let Some(pool) = &tail_pool {
                                cursor = self.tail_once(pool, cursor).await;
                            }
                        }' \
    replace='                        _ = tail.tick(), if tail_pool.is_some() => {
                            let _ = &cursor;
                        }'

mutation "T2  duplicate deliveries are no longer ignored" \
    file=crates/toron-core/src/events/store.rs \
    expect=the_same_event_on_both_paths_delivers_once \
    find='            if claimed == 0 {
                return Ok(());
            }' \
    replace='            if false {
                return Ok(());
            }'
