//! SEP-3415 Streamable HTTP routing headers (bd-keokq).
//!
//! `Mcp-Name` must mirror `params.name` on the named `events/*` methods
//! (poll, stream, subscribe, unsubscribe), including the SEP-2243 Base64
//! sentinel form. `events/list` carries no name and is exempt. Enforcement
//! applies on the 2026-07-28 wire only, so legacy clients keep working.
//! A violation is HTTP 400 with a JSON-RPC `-32020 HeaderMismatch` body,
//! decided before dispatch (no store touched).

use axum::{
    body::Body,
    http::{Request, Response, StatusCode},
    middleware::Next,
};
use rmcp::model::ErrorCode;
use serde_json::Value;

pub const HEADER_MISMATCH: ErrorCode = ErrorCode(-32020);

const NAMED_METHODS: [&str; 4] = [
    "events/poll",
    "events/stream",
    "events/subscribe",
    "events/unsubscribe",
];

/// Decode SEP-2243's `=?base64?<utf8>?=` sentinel. Returns `None` when the
/// value is not in sentinel form or does not decode.
pub fn decode_sentinel(value: &str) -> Option<String> {
    let inner = value
        .strip_prefix("=?base64?")
        .and_then(|v| v.strip_suffix("?="))?;
    let bytes = toron_core::events::webhook::b64_decode_inner(inner)?;
    String::from_utf8(bytes).ok()
}

/// True when the `Mcp-Name` header carries `expected`: plain or sentinel form.
pub fn mcp_name_matches(header: &str, expected: &str) -> bool {
    if header == expected {
        return true;
    }
    decode_sentinel(header).as_deref() == Some(expected)
}

fn is_2026_07_28(headers: &axum::http::HeaderMap, params: Option<&Value>) -> bool {
    if headers
        .get("mcp-protocol-version")
        .and_then(|v| v.to_str().ok())
        == Some("2026-07-28")
    {
        return true;
    }
    params
        .and_then(|p| p.get("_meta"))
        .and_then(|m| m.get("io.modelcontextprotocol/protocolVersion"))
        .and_then(Value::as_str)
        == Some("2026-07-28")
}

fn mismatch_response(id: Option<&Value>, message: String) -> Response<Body> {
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": id.cloned().unwrap_or(Value::Null),
        "error": {"code": HEADER_MISMATCH.0, "message": message},
    });
    Response::builder()
        .status(StatusCode::BAD_REQUEST)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("valid response")
}

/// Axum middleware: enforce `Mcp-Name` / `Mcp-Method` on `events/*` POSTs.
/// Anything else (non-POST, unparsable body, other methods, legacy wire,
/// `events/list` without a name) passes through untouched. `Mcp-Method` must
/// always match the body method (rmcp enforces it on its own paths, but
/// `events/stream` bypasses rmcp, so the middleware covers every method).
pub async fn enforce_mcp_routing_headers(req: Request<Body>, next: Next) -> Response<Body> {
    let (parts, body) = req.into_parts();
    if parts.method != axum::http::Method::POST {
        return next.run(Request::from_parts(parts, body)).await;
    }
    let bytes = match axum::body::to_bytes(body, 2 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return next.run(Request::from_parts(parts, Body::empty())).await;
        }
    };
    let parsed: Option<(String, Option<Value>, Option<Value>)> = (|| {
        let v: Value = serde_json::from_slice(&bytes).ok()?;
        let method = v.get("method")?.as_str()?.to_string();
        let id = v.get("id").cloned();
        let params = v.get("params").cloned();
        Some((method, id, params))
    })();
    let Some((method, id, params)) = parsed else {
        return next
            .run(Request::from_parts(parts, Body::from(bytes)))
            .await;
    };
    if method.starts_with("events/") && is_2026_07_28(&parts.headers, params.as_ref()) {
        let method_ok = parts
            .headers
            .get("mcp-method")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|h| h == method);
        if !method_ok {
            return mismatch_response(
                id.as_ref(),
                format!("Mcp-Method header must match body method {method}"),
            );
        }
        if let Some(expected) = params
            .as_ref()
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
            .filter(|_| NAMED_METHODS.contains(&method.as_str()))
        {
            let ok = parts
                .headers
                .get("mcp-name")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|h| mcp_name_matches(h, expected));
            if !ok {
                return mismatch_response(
                    id.as_ref(),
                    format!("Mcp-Name header must match params.name for {method}"),
                );
            }
        }
    }
    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_name_matches_itself_only() {
        assert!(mcp_name_matches("mail.addressed", "mail.addressed"));
        assert!(!mcp_name_matches("other.event", "mail.addressed"));
        assert!(!mcp_name_matches("", "mail.addressed"));
    }

    #[test]
    fn sentinel_decodes_to_the_name() {
        // "mail.addressed" base64-encodes to bWFpbC5hZGRyZXNzZWQ=.
        assert!(mcp_name_matches(
            "=?base64?bWFpbC5hZGRyZXNzZWQ=?=",
            "mail.addressed"
        ));
        assert!(!mcp_name_matches(
            "=?base64?bWFpbC5hZGRyZXNzZWQ=?=",
            "other.event"
        ));
        assert!(!mcp_name_matches("=?base64?!!!?=", "mail.addressed"));
        assert!(!mcp_name_matches("=?base64?bWFpbA=?= extra", "mail"));
    }
}
