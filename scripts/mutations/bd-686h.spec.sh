# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-686h.
# The cursor answer must name the message that advanced the high-water.

CARGO_ARGS=(-p toron-cli --test comms_inbox_cursor)
TEST_FILTER=(inbox_cursor_same_second_read_names_only_the_first_message)

mutation "M1  the CLI answer drops the last-read id" \
    file=crates/toron-cli/src/comms.rs \
    expect=inbox_cursor_same_second_read_names_only_the_first_message \
    find='"cursor_id": pos.cursor_id,' \
    replace='"cursor_id_x": pos.cursor_id,'

mutation "M2  the cursor stores no id with the high-water" \
    file=crates/toron-core/src/mailbox/messaging.rs \
    expect=inbox_cursor_same_second_read_names_only_the_first_message \
    find="VALUES (?1, ?2, 'P', ?3, ?4)" \
    replace="VALUES (?1, ?2, 'P', ?3, '')"
