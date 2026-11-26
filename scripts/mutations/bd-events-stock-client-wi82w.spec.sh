# Sourced by scripts/verify-mutations.sh. bd-events-stock-client-wi82w:
# stock-client wire compatibility in events/mod.rs and events_stream.rs.

CARGO_ARGS=(-p toron-mcp --test events_auth --test events_stream)
TEST_FILTER=(
    name_and_arguments_poll_auto_upserts_and_reads_top_level_ttl
    http_events_list_passes_authorization_header_from_context
    a_missing_bearer_token_is_refused
    foreign_and_unknown_subscription_ids_return_identical_not_found
    store_error_on_stream_get_fails_closed
    name_and_arguments_stream_auto_upserts_and_routes_by_request_id
    terminated_notification_carries_error_code_and_message
)

mutation "M1  events/poll skips name+arguments auto-upsert" \
    file=crates/toron-mcp/src/events/mod.rs \
    expect=name_and_arguments_poll_auto_upserts_and_reads_top_level_ttl \
    find='            let sub = if !id.is_empty() {' \
    replace='            let sub = if true {'

mutation "M2  top-level ttlMs is ignored" \
    file=crates/toron-mcp/src/events/mod.rs \
    expect=name_and_arguments_poll_auto_upserts_and_reads_top_level_ttl \
    find='        .and_then(|p| p.get("ttlMs"))' \
    replace='        .and_then(|p| p.get("ttlMs_disabled"))'

mutation "M3  events/stream bad token returns HTTP 401" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=a_missing_bearer_token_is_refused \
    find='    let principal =
        match crate::events::authorize_with_store(authorization, now_us, state.tokens.as_ref()) {
            Ok(p) => p,
            Err(err) => return jsonrpc_error_response(&result_id, &err),
        };' \
    replace='    let principal =
        match crate::events::authorize_with_store(authorization, now_us, state.tokens.as_ref()) {
            Ok(p) => p,
            Err(_) => return StatusCode::UNAUTHORIZED.into_response(),
        };'

mutation "M4  events/stream foreign vs unknown id leaks 403" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=foreign_and_unknown_subscription_ids_return_identical_not_found \
    find='            Ok(Some(_)) | Ok(None) => return StatusCode::NOT_FOUND.into_response(),' \
    replace='            Ok(Some(_)) => return StatusCode::FORBIDDEN.into_response(), Ok(None) => return StatusCode::NOT_FOUND.into_response(),'

mutation "M5  events/stream store error fails open" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=store_error_on_stream_get_fails_closed \
    find='                tracing::warn!("events/stream store lookup failed: {e}");
                let err = rmcp::ErrorData::new(
                    rmcp::model::ErrorCode::INTERNAL_ERROR,
                    "subscription store unavailable",
                    None,
                );
                return jsonrpc_error_response(&result_id, &err);' \
    replace='                tracing::warn!("events/stream store lookup failed (fail-open): {e}");
                return stream_sse_with_correlation(state, subscription_id.to_string(), StreamCorrelation::StoreId, 0, result_id, HEARTBEAT_MS).into_response();'

mutation "M6  name+arguments stream uses store id instead of request id" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=name_and_arguments_stream_auto_upserts_and_routes_by_request_id \
    find='            StreamCorrelation::RequestId => self.result_id.clone(),' \
    replace='            StreamCorrelation::RequestId => json!(self.id),'

mutation "M7  heartbeat carries now instead of cursor" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=name_and_arguments_stream_auto_upserts_and_routes_by_request_id \
    find='            params["cursor"] = json!(self.cursor.to_string());' \
    replace='            params["now"] = json!(now_us);'

mutation "M8  terminated notification omits error object" \
    file=crates/toron-mcp/src/events_stream.rs \
    expect=terminated_notification_carries_error_code_and_message \
    find='    fn terminate(&mut self) {
        let mut params = self.meta();
        params["error"] = json!({' \
    replace='    fn terminate(&mut self) {
        let mut params = self.meta();
        params["ignored_error"] = json!({'

mutation "M9  on_custom_request reads request.extensions instead of context.extensions" \
    file=crates/toron-mcp/src/server.rs \
    expect=http_events_list_passes_authorization_header_from_context \
    find='        let authorization = context
            .extensions
            .get::<axum::http::request::Parts>()
            .or_else(|| request.extensions.get::<axum::http::request::Parts>())' \
    replace='        let authorization = request
            .extensions
            .get::<axum::http::request::Parts>()'
