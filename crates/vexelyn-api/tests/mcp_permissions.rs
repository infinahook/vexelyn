//! MCP per-tool allow-list: a configured server only accepts listed tools.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::Value;
use tower::ServiceExt;

async fn request(
    state: &std::sync::Arc<vexelyn_api::AppState>,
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
    let response = vexelyn_api::router(state.clone())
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
async fn mcp_tool_allow_list_blocks_unlisted_tools() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = vexelyn_domain::config::AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.require_auth = false;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/mcp/servers",
        Some(serde_json::json!({
            "name": "Restricted MCP", "command": "echo",
            "args": [], "allowed_tools": ["read_file"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let server_id = created["server"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        created["server"]["allowed_tools"],
        serde_json::json!(["read_file"])
    );

    // The tool layer applies policy first (approval for mcp.call in balanced
    // mode); the allow-list is enforced by the MCP manager itself.
    let (status, gated) = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{server_id}/call"),
        Some(serde_json::json!({ "tool": "write_file", "arguments": {} })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{gated}");
    assert!(
        gated["error"]["code"].as_str().unwrap_or_default() == "approval_required",
        "{gated}"
    );

    let denied = state
        .mcp
        .call(&server_id, "write_file", serde_json::json!({}))
        .await
        .unwrap_err();
    assert!(denied.to_string().contains("not allowed"), "{denied}");

    let allowed = state
        .mcp
        .call(&server_id, "read_file", serde_json::json!({}))
        .await
        .unwrap_err();
    assert!(allowed.to_string().contains("not connected"), "{allowed}");
}

#[tokio::test]
async fn app_allow_list_can_be_updated_and_takes_effect() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = vexelyn_domain::config::AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.require_auth = false;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/mcp/servers",
        Some(serde_json::json!({
            "name": "Editable MCP", "command": "echo", "args": [],
            "allowed_tools": ["read_file"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let server_id = created["server"]["id"].as_str().unwrap().to_owned();
    let (status, app) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/mcp",
        Some(serde_json::json!({ "server_id": server_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{app}");
    let app_id = app["app"]["id"].as_str().unwrap().to_owned();

    let (status, updated) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/allowed-tools"),
        Some(serde_json::json!({ "tools": ["read_file", "list_files", " "] })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(
        updated["server"]["allowed_tools"],
        serde_json::json!(["list_files", "read_file"])
    );
    assert_eq!(
        updated["app"]["manifest"]["allowed_tools"],
        serde_json::json!(["list_files", "read_file"])
    );

    let allowed = state
        .mcp
        .call(&server_id, "list_files", serde_json::json!({}))
        .await
        .unwrap_err();
    assert!(allowed.to_string().contains("not connected"), "{allowed}");
    let denied = state
        .mcp
        .call(&server_id, "write_file", serde_json::json!({}))
        .await
        .unwrap_err();
    assert!(denied.to_string().contains("not allowed"), "{denied}");

    let (status, refused) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/unknown/allowed-tools",
        Some(serde_json::json!({ "tools": [] })),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{refused}");
}
