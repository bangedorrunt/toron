# Sourced by scripts/verify-mutations.sh. bd-dgq1a R8.
# The subscribe upsert must fail after a bounded wait, never hang.

CARGO_ARGS=(-p toron-mcp --test events_subscribe_timeout)
TEST_FILTER=(a_held_writer_fails_the_subscribe_after_the_bounded_wait)

mutation "T7  the subscribe upsert wait is unbounded in practice" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=a_held_writer_fails_the_subscribe_after_the_bounded_wait \
    find='pub const SUBSCRIBE_UPSERT_TIMEOUT: Duration = Duration::from_secs(5);' \
    replace='pub const SUBSCRIBE_UPSERT_TIMEOUT: Duration = Duration::from_secs(30);'
