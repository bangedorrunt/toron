// governed-by: ADR-0039

//! Architecture step 3: one credential per seat. Over the real HTTP router, a
//! seat's token acts only as that seat in its own project; no token is the
//! operator's shell; an unknown token is refused.

use axum::body::Body;
use axum::http::{Request, header};
use http_body_util::BodyExt;
use toron_core::events::principal::{FileTokenStore, Principal, Scope};
use tower::ServiceExt;

static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

async fn router() -> (axum::Router, std::path::PathBuf, String) {
    let dir = std::env::temp_dir().join(format!(
        "toron-seat-gate-{}-{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let keys = toron_core::keys::generate();
    let key_path = dir.join("op.ncryptsec");
    toron_core::keys::write_encrypted_key(
        &key_path,
        &keys,
        "test-pass",
        toron_core::keys::TEST_LOG_N,
    )
    .unwrap();
    let router = toron_mcp::router_with_isolated(dir.clone(), key_path, "test-pass")
        .await
        .unwrap();
    let store = FileTokenStore::at_root(&toron_core::config::ToronPaths::resolve().root);
    let token = toron_core::events::principal::mint(
        Principal::Pin {
            pin: "AdaSeat".into(),
            project: "gateproj".into(),
        },
        Scope::for_pin("AdaSeat", "gateproj"),
        1000,
        &store,
    )
    .unwrap();
    (router, dir, token)
}

async fn send(
    router: &axum::Router,
    uri: &str,
    bearer: Option<&str>,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let mut req = Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "localhost")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .header("mcp-protocol-version", "2026-07-28");
    if let Some(method) = body["method"].as_str() {
        req = req.header("mcp-method", method);
    }
    if let Some(name) = body["params"]["name"].as_str() {
        req = req.header("mcp-name", name);
    }
    if let Some(token) = bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let resp = router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

fn tool_call(name: &str, arguments: serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": arguments,
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientInfo": {"name": "seat-gate-test", "version": "1"},
                "io.modelcontextprotocol/clientCapabilities": {}
            }
        }
    })
}

fn error_text(v: &serde_json::Value) -> String {
    v["error"]["message"]
        .as_str()
        .or_else(|| v["error"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn a_seat_token_acts_only_as_its_own_seat_over_mcp() {
    let (router, dir, token) = router().await;
    let as_other = tool_call(
        "fetch_inbox",
        serde_json::json!({"project_key": "gateproj", "agent_name": "BoOther"}),
    );
    let (_, v) = send(&router, "/mcp", Some(&token), as_other.clone()).await;
    assert!(
        error_text(&v).contains("may act only as itself, not as BoOther"),
        "{v}"
    );

    let elsewhere = tool_call(
        "fetch_inbox",
        serde_json::json!({"project_key": "otherproj", "agent_name": "AdaSeat"}),
    );
    let (_, v) = send(&router, "/mcp", Some(&token), elsewhere).await;
    assert!(error_text(&v).contains("belongs to project"), "{v}");

    let (_, v) = send(&router, "/mcp", Some("not-a-token"), as_other.clone()).await;
    assert!(error_text(&v).contains("unauthorized"), "{v}");

    // No token: the operator's shell is not stopped by the gate.
    let (_, v) = send(&router, "/mcp", None, as_other).await;
    assert!(!error_text(&v).contains("may act only"), "{v}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_seat_token_on_v1_routes_is_checked_by_verb() {
    let (router, dir, token) = router().await;
    let rename = serde_json::json!({
        "verb": "rename", "project": "gateproj", "old_name": "A", "new_name": "B"
    });
    let (status, v) = send(&router, "/v1/admin", Some(&token), rename.clone()).await;
    assert_eq!(status, 403, "{v}");
    assert!(error_text(&v).contains("only the operator"), "{v}");

    let as_other = serde_json::json!({
        "verb": "send", "project": "gateproj", "sender": "BoOther",
        "to": ["AdaSeat"], "subject": "s", "body": "b"
    });
    let (status, v) = send(&router, "/v1/admin", Some(&token), as_other).await;
    assert_eq!(status, 403, "{v}");

    let (status, _) = send(&router, "/v1/admin", Some("not-a-token"), rename.clone()).await;
    assert_eq!(status, 401);

    // A seat's own read passes the gate and reaches the verb.
    let head = serde_json::json!({"verb": "presence_list", "project": "gateproj"});
    let (status, v) = send(&router, "/v1/admin", Some(&token), head).await;
    assert_eq!(status, 200, "{v}");

    // No token: the operator's verb reaches the store (which then answers).
    let (status, _) = send(&router, "/v1/admin", None, rename).await;
    assert_ne!(status, 403);
    assert_ne!(status, 401);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Architecture step 4: flywheel's system facts go through the serve. The
/// serve mints the message id and signs as its operator; seats may read the
/// facts but may not append.
#[tokio::test]
async fn the_serve_mints_and_signs_system_facts_and_seats_only_read_them() {
    use toron_core::contracts::context_v1::ContextV1;
    use toron_core::envelope::{ContextId, MsgId};
    let (router, dir, token) = router().await;
    let placeholder = "ab".repeat(32);
    let env = ContextV1 {
        topology: toron_core::topology::Topology::Swarm,
        generation: 1,
    }
    .into_envelope(
        MsgId {
            producer: placeholder.clone(),
            epoch: 0,
            seq: 0,
        },
        ContextId("gateproj".into()),
        placeholder.clone(),
    );
    let append = serde_json::json!({
        "verb": "append",
        "envelope": serde_json::to_string(&env).unwrap(),
        "mint": true,
        "as_operator": true,
    });
    let (status, _) = send(&router, "/v1/comms", Some(&token), append.clone()).await;
    assert_eq!(status, 403, "a seat may not sign as the operator");
    let (status, v) = send(&router, "/v1/comms", None, append.clone()).await;
    assert_eq!(status, 200, "{v}");
    assert!(!v["msg"].as_str().unwrap().starts_with(&placeholder), "{v}");
    // A second mint is a fresh epoch, never a replay of the first id.
    let (_, again) = send(&router, "/v1/comms", None, append).await;
    assert_ne!(v["msg"], again["msg"], "{again}");

    let read = serde_json::json!({"verb": "context_of", "context": "gateproj"});
    let (status, v) = send(&router, "/v1/comms", Some(&token), read).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["topology"], "swarm", "{v}");
    let levels = serde_json::json!({"verb": "levels", "npub": "cd".repeat(32)});
    let (status, v) = send(&router, "/v1/comms", Some(&token), levels).await;
    assert_eq!((status, v["head"].as_u64()), (200, Some(0)), "{v}");
    let _ = std::fs::remove_dir_all(&dir);
}
