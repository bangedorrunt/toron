# Sourced by scripts/verify-mutations.sh.
# bd-doorbell-deferred-highwater-1yzgl: the mail-delivered wake must carry the
# exact rumor microsecond stamp, not a second-floored created_at.

CARGO_ARGS=(-p toron-cli --test wake_ts_ms)
TEST_FILTER=(wake_ts_ms_equals_rumor_stamp_for_the_same_mid)

mutation "W1  wake omits the ts_ms tag" \
    file=crates/toron-core/src/mailbox/messaging.rs \
    expect=wake_ts_ms_equals_rumor_stamp_for_the_same_mid \
    find='                Tag::parse(["ts_ms", &now_us.to_string()]).expect("ts_ms"),' \
    replace='                Tag::parse(["ts_ms", "0"]).expect("ts_ms"),'
