# Sourced by scripts/verify-mutations.sh. bd-apmcl.
# The retention index and the bounded batch are both load-bearing.

CARGO_ARGS=(-p toron-core --test bus_retention)
TEST_FILTER=(retention_uses_the_partial_index_and_deletes_in_bounded_batches)

mutation "A1  the partial expiry index is not registered" \
    file=crates/toron-core/src/index/schema.rs \
    expect=retention_uses_the_partial_index_and_deletes_in_bounded_batches \
    find='    AdditiveIndex {
        name: "bus_events_expiry",
        ddl: include_str!("../../schema/additive/bus_events_expiry.sql"),
    },
' \
    replace='    // AdditiveIndex {
    //     name: "bus_events_expiry",
    //     ddl: include_str!("../../schema/additive/bus_events_expiry.sql"),
    // },
'

mutation "A2  the retention batch is unbounded" \
    file=crates/toron-core/src/bus/event_store.rs \
    expect=retention_uses_the_partial_index_and_deletes_in_bounded_batches \
    find='pub const RETENTION_BATCH_SIZE: usize = 500;' \
    replace='pub const RETENTION_BATCH_SIZE: usize = 100000;'
