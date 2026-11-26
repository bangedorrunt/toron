# Sourced by scripts/verify-mutations.sh. bd-events-owner-check-tbvh9:
# owner checks on events/poll and events/stream must block pin B from reading
# pin A's subscription by id.

CARGO_ARGS=(-p toron-mcp --test events_auth --test events_stream)
TEST_FILTER=(pin_b_cannot_poll_pin_a_subscription_by_id pin_b_cannot_stream_pin_a_subscription_by_id)

mutation "M1  events/poll skips owner check" \
    file=crates/toron-mcp/src/events/mod.rs \
    expect=pin_b_cannot_poll_pin_a_subscription_by_id \
    find='Ok(Some(sub)) if !principal_owns(principal, &sub.principal) =>' \
    replace='Ok(Some(_)) if false =>'

mutation "M2  events/stream skips owner check" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=pin_b_cannot_stream_pin_a_subscription_by_id \
    find='&& !crate::events::principal_owns(&principal, &sub.principal)' \
    replace='&& false'
