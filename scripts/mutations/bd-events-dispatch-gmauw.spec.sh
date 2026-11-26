# shellcheck shell=bash
# Sourced by scripts/verify-mutations.sh. bd-events-dispatch-gmauw.
# Prove each dispatch, pubkey-resolution, persistence, startup-gap, and
# occurrence-action invariant can fail under a single targeted break.

CARGO_ARGS=(-p toron-core --lib --test events_store --test events_dispatcher)
TEST_FILTER=(
    gift_wrap_kind_1059_resolves_pin_and_project_and_filters_subscriptions
    plan_dispatch_filters_by_event_name_project_and_importance
    addressed_mail_on_bus_becomes_one_hint_on_poll
    mail_importance_is_carried_when_present_only
    a_pin_cannot_request_no_expiry_and_48h_is_capped
    subscription_args_persist_and_upsert_by_key_reuses_row
    plan_dispatch_omits_sender_pin_on_mail_addressed_and_keeps_recipient_pin
    resolve_pubkey_error_appends_gap_instead_of_dropping_mail
)

DISP=crates/toron-core/src/events/dispatcher.rs
OCC=crates/toron-core/src/events/occurrence.rs
STORE=crates/toron-core/src/events/store.rs

mutation "M1  gift-wrap outer p pubkey resolution is skipped" \
    file=$DISP \
    expect=gift_wrap_kind_1059_resolves_pin_and_project_and_filters_subscriptions \
    find='    if let Some((pin, projects)) = resolved {' \
    replace='    if let Some((pin, projects)) = Option::<(String, Vec<String>)>::None {'

mutation "M2  event name filter is dropped in match_subscription" \
    file=$DISP \
    expect=plan_dispatch_filters_by_event_name_project_and_importance \
    find='    if name.as_str() != sub.name {' \
    replace='    if false {'

mutation "M3  project filter is dropped in match_subscription" \
    file=$DISP \
    expect=plan_dispatch_filters_by_event_name_project_and_importance \
    find='        && !fact_matches_project(fact, sub_project)' \
    replace='        && false'

mutation "M4  importance filter is dropped in match_subscription" \
    file=$DISP \
    expect=plan_dispatch_filters_by_event_name_project_and_importance \
    find='        if actual_imp != wanted_imp {' \
    replace='        if false {'

mutation "M5  startup gap is dropped from EventDispatcher::start" \
    file=$DISP \
    expect=addressed_mail_on_bus_becomes_one_hint_on_poll \
    find='        append_gap(self.store.as_ref(), self.clock.now_us()).await;' \
    replace='        let _ = self.store.as_ref();'

mutation "M6  occurrence data.action is omitted on mail.addressed" \
    file=$OCC \
    expect=mail_importance_is_carried_when_present_only \
    find='        data["action"] = json!(action);' \
    replace='        let _ = action;'

mutation "M7  missing pin TTL stops defaulting to MAX_PIN_TTL_US" \
    file=$STORE \
    expect=a_pin_cannot_request_no_expiry_and_48h_is_capped \
    find='        (None, true) => Ok(Some(MAX_PIN_TTL_US)),' \
    replace='        (None, true) => anyhow::bail!("missing ttl"),'

mutation "M8  persisted subscription args are discarded on load" \
    file=$STORE \
    expect=gift_wrap_kind_1059_resolves_pin_and_project_and_filters_subscriptions \
    find='        args: parse_args(&args_raw),' \
    replace='        args: serde_json::json!({}),'

mutation "M9  upsert_by_key stops reusing non-webhook subscription across delivery modes" \
    file=$STORE \
    expect=subscription_args_persist_and_upsert_by_key_reuses_row \
    find='        if let Some(row) = existing.map(row_to_sub) {' \
    replace='        if let Some(row) = Option::<Subscription>::None {'

mutation "M10  plan_dispatch emits wrong sender_pin on mail.addressed" \
    file=$DISP \
    expect=plan_dispatch_omits_sender_pin_on_mail_addressed_and_keeps_recipient_pin \
    find='            if name != EventName::MailAddressed {' \
    replace='            if true {'

mutation "M11  resolve_fact swallows resolve_pubkey store error instead of appending a gap" \
    file=$DISP \
    expect=resolve_pubkey_error_appends_gap_instead_of_dropping_mail \
    find='        Some(pk) => store.resolve_pubkey(&pk.to_hex()).await?,' \
    replace='        Some(pk) => store.resolve_pubkey(&pk.to_hex()).await.ok().flatten(),'
