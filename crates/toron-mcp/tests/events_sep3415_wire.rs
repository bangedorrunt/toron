//! bd-keokq: SEP-3415 wire conformance for the toron MCP server.
//! -32023 NotFound for unknown event names (not -32602); arguments validated
//! against inputSchema (-32602 on mismatch); Mcp-Name/Mcp-Method enforced on
//! Streamable HTTP (missing/mismatched -> HTTP 400 + -32020), except
//! events/list which carries no name. Hermetic: isolated router, temp dirs.

use rmcp::model::ErrorCode;
use toron_mcp::events::route_events;

async fn memory_store() -> (
    toron_core::events::store::SqliteSubscriptionStore,
    std::path::PathBuf,
) {
    use toron_core::events::store::SqliteSubscriptionStore;
    let path = std::env::temp_dir().join(format!(
        "toron-events-sep3415-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    (SqliteSubscriptionStore::new(pool), path)
}

// --- route_events level: unknown names are NotFound -------------------------

#[tokio::test]
async fn unknown_event_name_is_not_found_on_poll() {
    let (store, _path) = memory_store().await;
    let params = serde_json::json!({"name": "not.an.event", "arguments": {}});
    let err = route_events(
        "events/poll",
        Some(&params),
        &toron_core::events::principal::Principal::Operator,
        Some(&store),
        0,
    )
    .await
    .expect("routed")
    .expect_err("unknown name must fail");
    assert_eq!(err.code, ErrorCode(-32023), "SEP-3415 NotFound: {err:?}");
    assert_eq!(
        err.data
            .as_ref()
            .and_then(|d| d.get("kind"))
            .and_then(serde_json::Value::as_str),
        Some("event"),
        "removal row wants data.kind == event: {err:?}"
    );
}

#[tokio::test]
async fn unknown_event_name_is_not_found_on_subscribe() {
    let params = serde_json::json!({"name": "not.an.event", "arguments": {}});
    let err = route_events(
        "events/subscribe",
        Some(&params),
        &toron_core::events::principal::Principal::Operator,
        None,
        0,
    )
    .await
    .expect("routed")
    .expect_err("unknown name must fail");
    assert_eq!(err.code, ErrorCode(-32023), "SEP-3415 NotFound: {err:?}");
}

// --- route_events level: arguments validated against inputSchema -------------

#[tokio::test]
async fn poll_args_violating_input_schema_are_invalid_params() {
    // mail.addressed declares importance as string; a number must not pass.
    let params = serde_json::json!({
        "name": "mail.addressed",
        "arguments": {"project": "flywheel", "importance": 12345},
    });
    let (store, _path) = memory_store().await;
    let err = route_events(
        "events/poll",
        Some(&params),
        &toron_core::events::principal::Principal::Operator,
        Some(&store),
        0,
    )
    .await
    .expect("routed")
    .expect_err("schema-violating arguments must fail");
    assert_eq!(err.code, ErrorCode::INVALID_PARAMS, "{err:?}");
}

#[tokio::test]
async fn poll_args_satisfying_input_schema_pass_validation() {
    use toron_core::events::store::SqliteSubscriptionStore;
    let path = std::env::temp_dir().join(format!(
        "toron-events-args-ok-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    let pool = toron_core::index::schema::connect(path.to_str().unwrap())
        .await
        .unwrap();
    toron_core::index::schema::migrate(&pool).await.unwrap();
    let store = SqliteSubscriptionStore::new(pool);
    let params = serde_json::json!({
        "name": "mail.addressed",
        "arguments": {"project": "flywheel", "importance": "urgent"},
    });
    let out = route_events(
        "events/poll",
        Some(&params),
        &toron_core::events::principal::Principal::Operator,
        Some(&store),
        0,
    )
    .await
    .expect("routed")
    .expect("valid arguments must pass validation");
    let _ = out;
    let _ = std::fs::remove_file(&path);
}

#[tokio::test]
async fn subscribe_args_violating_input_schema_are_invalid_params() {
    let params = serde_json::json!({
        "name": "mail.addressed",
        "arguments": {"project": 12345},
    });
    let (store, _path) = memory_store().await;
    let err = route_events(
        "events/subscribe",
        Some(&params),
        &toron_core::events::principal::Principal::Operator,
        Some(&store),
        0,
    )
    .await
    .expect("routed")
    .expect_err("schema-violating arguments must fail");
    assert_eq!(err.code, ErrorCode::INVALID_PARAMS, "{err:?}");
}

// --- HTTP boundary: Mcp-Name / Mcp-Method enforcement ------------------------

/// Serialize the tests in this file: they pin process-wide TORON_DATA_DIR to
/// a per-test sandbox (each test binary is its own process, so other files
/// are unaffected) and mint an operator token there.
static ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

async fn authed_router()
-> anyhow::Result<(axum::Router, String, tokio::sync::MutexGuard<'static, ()>)> {
    let guard = ENV_LOCK.lock().await;
    let dir = std::env::temp_dir().join(format!(
        "toron-events-sep3415-auth-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir)?;
    unsafe { std::env::set_var("TORON_DATA_DIR", &dir) };
    let store = toron_core::events::principal::FileTokenStore::at_root(&dir);
    let token = toron_core::events::principal::mint(
        toron_core::events::principal::Principal::Operator,
        toron_core::events::principal::Scope::operator(),
        1_000_000,
        &store,
    )?;
    let keys = toron_core::keys::generate();
    let key_path = dir.join("op.ncryptsec");
    toron_core::keys::write_encrypted_key(
        &key_path,
        &keys,
        "test-pass",
        toron_core::keys::TEST_LOG_N,
    )?;
    let router = toron_mcp::router_with_isolated(dir, key_path, "test-pass").await?;
    // The guard stays alive in the caller: TORON_DATA_DIR must not move while
    // this router serves requests.
    Ok((router, token, guard))
}

fn post_2026(
    id: u64,
    method: &str,
    params: serde_json::Value,
    mcp_name: Option<&str>,
    mcp_method: Option<&str>,
    token: &str,
) -> axum::http::Request<axum::body::Body> {
    use axum::http::{Request, header};
    let mut builder = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "localhost")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header("mcp-protocol-version", "2026-07-28");
    if let Some(name) = mcp_name {
        builder = builder.header("mcp-name", name);
    }
    builder = builder.header("mcp-method", mcp_method.unwrap_or(method));
    builder
        .body(axum::body::Body::from(
            serde_json::json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
                .to_string(),
        ))
        .unwrap()
}

async fn post_json(
    router: axum::Router,
    req: axum::http::Request<axum::body::Body>,
) -> (axum::http::StatusCode, String) {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let resp = router.oneshot(req).await.unwrap();
    let status = resp.status();
    let text = String::from_utf8(
        resp.into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
    .unwrap();
    (status, text)
}

fn poll_params(name: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name,
        "arguments": {"project": "x"},
        "_meta": {
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "events-test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {}
        }
    })
}

#[tokio::test]
async fn poll_without_mcp_name_is_http_400_header_mismatch() -> anyhow::Result<()> {
    let (router, token, _env) = authed_router().await?;
    let (status, text) = post_json(
        router,
        post_2026(
            1,
            "events/poll",
            poll_params("mail.addressed"),
            None,
            None,
            &token,
        ),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(
        text.contains("-32020"),
        "HeaderMismatch code in body: {text}"
    );
    Ok(())
}

#[tokio::test]
async fn poll_without_mcp_method_is_http_400() -> anyhow::Result<()> {
    let (router, token, _env) = authed_router().await?;
    let mut req = post_2026(
        1,
        "events/poll",
        poll_params("mail.addressed"),
        Some("mail.addressed"),
        None,
        &token,
    );
    req.headers_mut().remove("mcp-method");
    let (status, text) = post_json(router, req).await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(
        text.contains("-32020"),
        "HeaderMismatch code in body: {text}"
    );
    Ok(())
}

#[tokio::test]
async fn stream_without_mcp_name_is_http_400() -> anyhow::Result<()> {
    // events/stream bypasses rmcp dispatch, so the middleware is the only
    // enforcement point on this path: no subscription needed to grade it.
    let (router, token, _env) = authed_router().await?;
    let (status, text) = post_json(
        router,
        post_2026(
            1,
            "events/stream",
            poll_params("mail.addressed"),
            None,
            None,
            &token,
        ),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(
        text.contains("-32020"),
        "HeaderMismatch code in body: {text}"
    );
    Ok(())
}

#[tokio::test]
async fn poll_with_mismatched_mcp_name_is_http_400() -> anyhow::Result<()> {
    let (router, token, _env) = authed_router().await?;
    let (status, text) = post_json(
        router,
        post_2026(
            1,
            "events/poll",
            poll_params("mail.addressed"),
            Some("other.event"),
            None,
            &token,
        ),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(
        text.contains("-32020"),
        "HeaderMismatch code in body: {text}"
    );
    Ok(())
}

#[tokio::test]
async fn poll_with_mismatched_mcp_method_is_http_400() -> anyhow::Result<()> {
    let (router, token, _env) = authed_router().await?;
    let (status, text) = post_json(
        router,
        post_2026(
            1,
            "events/poll",
            poll_params("mail.addressed"),
            Some("mail.addressed"),
            Some("events/list"),
            &token,
        ),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(
        text.contains("-32020"),
        "HeaderMismatch code in body: {text}"
    );
    Ok(())
}

#[tokio::test]
async fn poll_with_matching_headers_is_not_rejected_for_headers() -> anyhow::Result<()> {
    // Correct headers must not produce -32020 (the request may still fail
    // in-band for other reasons, e.g. unknown subscription state).
    let (router, token, _env) = authed_router().await?;
    let (status, text) = post_json(
        router,
        post_2026(
            1,
            "events/poll",
            poll_params("mail.addressed"),
            Some("mail.addressed"),
            None,
            &token,
        ),
    )
    .await;
    assert_ne!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(!text.contains("-32020"), "no HeaderMismatch: {text}");
    Ok(())
}

#[tokio::test]
async fn poll_with_base64_sentinel_name_is_accepted() -> anyhow::Result<()> {
    // SEP-2243 sentinel: =?base64?<utf8>?=. Must decode to params.name.
    // "mail.addressed" base64-encodes to bWFpbC5hZGRyZXNzZWQ=.
    let sentinel = "=?base64?bWFpbC5hZGRyZXNzZWQ=?=";
    let (router, token, _env) = authed_router().await?;
    let (status, text) = post_json(
        router,
        post_2026(
            1,
            "events/poll",
            poll_params("mail.addressed"),
            Some(sentinel),
            None,
            &token,
        ),
    )
    .await;
    assert_ne!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(!text.contains("-32020"), "no HeaderMismatch: {text}");
    Ok(())
}

#[tokio::test]
async fn list_without_mcp_name_is_not_rejected() -> anyhow::Result<()> {
    // events/list carries no params.name: a missing Mcp-Name must not fail it.
    let (router, token, _env) = authed_router().await?;
    let params = serde_json::json!({
        "_meta": {
            "io.modelcontextprotocol/protocolVersion": "2026-07-28",
            "io.modelcontextprotocol/clientInfo": {"name": "events-test", "version": "1"},
            "io.modelcontextprotocol/clientCapabilities": {}
        }
    });
    let (status, text) = post_json(
        router,
        post_2026(1, "events/list", params, None, None, &token),
    )
    .await;
    assert_ne!(status, axum::http::StatusCode::BAD_REQUEST, "body: {text}");
    assert!(!text.contains("-32020"), "no HeaderMismatch: {text}");
    Ok(())
}
