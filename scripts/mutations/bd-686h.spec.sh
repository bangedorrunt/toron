# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-686h.
# Consumption in the cursor's own second is set membership, never id order.

CARGO_ARGS=(-p toron-core --lib)
TEST_FILTER=(
    a_lower_hash_in_the_cursor_second_is_unread
    a_same_second_cursor_tracks_the_ids_it_read
    a_same_second_mail_after_a_pull_is_returned_by_the_next_pull
    a_later_second_replaces_the_consumed_set
)

mutation "M1  set membership becomes an id-order comparison" \
    file=crates/toron-core/src/mailbox/messaging.rs \
    expect=a_lower_hash_in_the_cursor_second_is_unread \
    find='created_ts_us == self.cursor_us && self.cursor_ids.iter().any(|x| x == id)' \
    replace='created_ts_us == self.cursor_us && self.cursor_ids.first().is_some_and(|x| x.as_str() >= id)'

mutation "M2  an equal second does not union the newly read ids" \
    file=crates/toron-core/src/mailbox/messaging.rs \
    expect=a_same_second_mail_after_a_pull_is_returned_by_the_next_pull \
    find='UNION SELECT value FROM json_each(excluded.last_seen_ids)' \
    replace='UNION SELECT value FROM json_each(last_seen_ids)'

mutation "M3  --since last filters by created_us alone again" \
    file=crates/toron-core/src/mailbox/messaging.rs \
    expect=a_same_second_mail_after_a_pull_is_returned_by_the_next_pull \
    find='messages.retain(|m| !cursor.consumes(m.created_ts_us, &m.id));' \
    replace='messages.retain(|m| m.created_ts_us > cursor.cursor_us);'
