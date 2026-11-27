# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-deferred-send-stamp.
# The toron send answer publishes the rumor created_ts_us for every delivery.

CARGO_ARGS=(-p toron-core --lib)
TEST_FILTER=(
    mail_shapes
    idempotent_send_retry_with_bcc_replays_variants
)

mutation "P1  the send answer drops the rumor stamp" \
    file=crates/toron-core/src/json.rs \
    expect=mail_shapes \
    find='impl ToJson for DeliveryPayload {
    fn to_json(&self) -> Value {
        json!({
            "recipient": self.recipient,
            "event_id": self.event_id,
            "created_ts_us": self.created_ts_us,' \
    replace='impl ToJson for DeliveryPayload {
    fn to_json(&self) -> Value {
        json!({
            "recipient": self.recipient,
            "event_id": self.event_id,
            "created_us_omitted": self.created_ts_us,'

mutation "P2  idempotent replay uses the second-floored stamp again" \
    file=crates/toron-core/src/mailbox/messaging.rs \
    expect=idempotent_send_retry_with_bcc_replays_variants \
    find='                                    let created_ts_us = cells
                                        .get(2)
                                        .and_then(serde_json::Value::as_i64)
                                        .unwrap_or(legacy_stamp_us);' \
    replace='                                    let created_ts_us = legacy_stamp_us;'
