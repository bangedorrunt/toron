# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-inbox-since-limit-loss.
# since last + limit takes the oldest N unread and consumes only those rows.

CARGO_ARGS=(-p toron-core --lib)
TEST_FILTER=(since_last_limit_returns_oldest_unread_and_consumes_only_those a_plain_inbox_limit_keeps_the_newest_n)

mutation "L1  since last takes the newest N again" \
    file=crates/toron-core/src/mailbox/messaging.rs \
    expect=since_last_limit_returns_oldest_unread_and_consumes_only_those \
    find='            Some(n) if since_last && n < messages.len() => {
                messages.truncate(n);
                messages
            }' \
    replace='            Some(n) if since_last && n < messages.len() => messages.split_off(messages.len() - n),'
