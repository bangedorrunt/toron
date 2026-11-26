# Sourced by scripts/verify-mutations.sh.
# bd-events-importance-not-cfc42: importance_not partitions mail.addressed
# against importance; missing importance is normal for both; the catalogue
# advertises importance_not on mail.addressed only.

CARGO_ARGS=(-p toron-core --lib)
TEST_FILTER=(
    importance_and_importance_not_partition_every_mail_value
    importance_not_on_non_mail_events_is_ignored_like_importance
    mail_addressed_advertises_importance_not_filter
)

mutation "I1  matcher ignores importance_not" \
    file=crates/toron-core/src/events/dispatcher.rs \
    expect=importance_and_importance_not_partition_every_mail_value \
    find='            && actual_imp == wanted_not' \
    replace='            && false'

mutation "I2  missing importance is not defaulted to normal" \
    file=crates/toron-core/src/events/dispatcher.rs \
    expect=importance_and_importance_not_partition_every_mail_value \
    find='        let actual_imp = fact.importance.as_deref().unwrap_or("normal");' \
    replace='        let actual_imp = fact.importance.as_deref().unwrap_or("");'

mutation "I3  catalogue drops importance_not" \
    file=crates/toron-core/src/events/catalogue.rs \
    expect=mail_addressed_advertises_importance_not_filter \
    find='        properties["importance_not"] = json!({"type": "string"});' \
    replace='        properties["importance_dropped"] = json!({"type": "string"});'
