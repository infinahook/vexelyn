//! WebSocket connector API: policy-gated connect/send, receive and close.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use futures::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;
use vexelyn_domain::ids::PolicyId;
use vexelyn_domain::policy::{PolicyEffect, PolicyRule, RiskLevel};

async fn echo_server() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                    return;
                };
                while let Some(Ok(message)) = socket.next().await {
                    if let tokio_tungstenite::tungstenite::Message::Text(text) = message {
                        let _ = socket
                            .send(tokio_tungstenite::tungstenite::Message::Text(text))
                            .await;
                    }
                }
            });
        }
    });
    address
}

async fn state_in(root: &std::path::Path) -> Arc<AppState> {
    let mut config = AppConfig::default();
    config.storage.data_dir = root.join("state");
    config.storage.database_path = root.join("state/vexelyn.db");
    config.storage.backups_dir = root.join("state/backups");
    config.computer.session_root = root.join("state/sessions");
    config.security.allowed_file_roots = vec![root.to_path_buf()];
    config.security.require_auth = false;
    config.security.allow_private_http = true;
    config.ui.open_browser = false;
    build_state(config).await.unwrap()
}

async fn request(
    state: &Arc<AppState>,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(path);
    let body = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    let response = router(state.clone())
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn websocket_is_policy_gated_and_session_lifecycle_works() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = echo_server().await;
    let url = format!("ws://{address}");

    // Balanced mode requires approval for outbound WebSocket connects.
    let (status, gated) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/websockets",
        Some(json!({ "url": url })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{gated}");
    assert_eq!(gated["error"]["code"], "approval_required", "{gated}");

    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&PolicyRule {
            id: PolicyId::from("policy-ws-e2e"),
            workspace_id: state.workspace.id.clone(),
            name: "WebSocket allowed".to_owned(),
            description: "allow ws operations in this isolated test".to_owned(),
            priority: 100_000,
            enabled: true,
            effect: PolicyEffect::Allow,
            risk_at_or_above: RiskLevel::ExternalCommunication,
            tools: vec!["ws.connect".to_owned(), "ws.send".to_owned()],
            agents: Vec::new(),
            targets: Vec::new(),
            conditions: serde_json::Value::Null,
            builtin: false,
            expires_at: None,
            created_at: now,
            updated_at: now,
        })
        .await
        .unwrap();

    let (status, connected) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/websockets",
        Some(json!({ "url": url, "max_message_bytes": 1024, "heartbeat_secs": 30 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{connected}");
    assert_eq!(connected["session"]["status"], "connected");
    let session_id = connected["session"]["id"].as_str().unwrap().to_owned();

    let (status, sent) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/websockets/{session_id}/send"),
        Some(json!({ "message": "bonjour" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{sent}");

    let (status, received) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/websockets/{session_id}/receive"),
        Some(json!({ "timeout_ms": 2000, "limit": 5 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{received}");
    assert!(
        received["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| message["data"] == "bonjour"),
        "{received}"
    );

    let (status, listed) = request(&state, "GET", "/api/v1/ecosystem/websockets", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["count"], 1);

    let (status, oversized) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/websockets/{session_id}/send"),
        Some(json!({ "message": "x".repeat(4096) })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{oversized}");

    let (status, closed) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/websockets/{session_id}/close"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["session"]["status"], "closed");
    let (status, _) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/websockets/{session_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
