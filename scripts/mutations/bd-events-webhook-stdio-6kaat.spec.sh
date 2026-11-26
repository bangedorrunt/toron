# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-events-webhook-stdio-6kaat.
# Webhook dispatch uses the core resolve+plan path, limit(0) with a startup
# gap, and stdio never advertises events without a pin token.

CARGO_ARGS=(-p toron-mcp)
TEST_FILTER=(
    a_gift_wrapped_mail_reaches_the_webhook_subscriber_with_resolved_pin_and_plan
    a_startup_gap_is_recorded_for_a_preexisting_webhook_subscription
    stdio_capabilities_do_not_advertise_events
)

PROOF=crates/toron-mcp/src/server.rs

mutation "W1  skip resolve_fact on the webhook path" \
    file=$PROOF \
    expect=a_gift_wrapped_mail_reaches_the_webhook_subscriber_with_resolved_pin_and_plan \
    find='toron_core::events::dispatcher::resolve_fact(fact, store.as_ref()).await' \
    replace='Ok::<_, anyhow::Error>(fact)'

mutation "W2  since(started) instead of limit(0) on the webhook bus filter" \
    file=$PROOF \
    expect=a_gift_wrapped_mail_reaches_the_webhook_subscriber_with_resolved_pin_and_plan \
    find='toron_core::bus::Filter::new().limit(0)' \
    replace='toron_core::bus::Filter::new().since(toron_core::nostr::Timestamp::now())'

mutation "W3  stdio advertises events again" \
    file=$PROOF \
    expect=stdio_capabilities_do_not_advertise_events \
    find='        if !stdio {' \
    replace='        if true {'
