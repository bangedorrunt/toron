# Sourced by scripts/verify-mutations.sh.
# bd-queued-send-no-key-xk54c: a send whose sender has no local key can never
# deliver; it must move to the terminal failure journal and leave the queue.

CARGO_ARGS=(-p toron-cli --bin toron)
TEST_FILTER=(
    a_send_with_no_local_key_becomes_a_terminal_failure
    a_transient_send_error_stays_pending
    a_missing_sender_key_is_terminal_but_an_outage_is_retryable
)

mutation "Q1 a missing local key is treated as transient" \
    file=crates/toron-cli/src/robot.rs \
    expect=a_send_with_no_local_key_becomes_a_terminal_failure \
    find=$'    text.contains(queued_send::NO_LOCAL_KEY_HINT)\n        .then_some(text)' \
    replace=$'    let _ = &text;\n    None'
