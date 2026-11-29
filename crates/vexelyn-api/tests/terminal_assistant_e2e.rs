//! The terminal assistant must run through the real AgentRuntime and the real
//! provider registry. Only the model boundary is a local mock.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;

async fn state_in(root: &std::path::Path) -> Arc<AppState> {
    let mut config = AppConfig::default();
    config.storage.data_dir = root.join("data");
    config.storage.database_path = root.join("data/vexelyn.db");
    config.storage.backups_dir = root.join("data/backups");
    config.computer.session_root = root.join("data/sessions");
    config.security.allowed_file_roots = vec![root.to_path_buf()];
    config.security.require_auth = false;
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
    let bytes = to_bytes(response.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn terminal_assistant_answers_through_the_real_runtime() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("python3 missing: skipping provider-boundary mock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let state = state_in(dir.path()).await;
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_tool_provider.py");
    let mut mock = tokio::process::Command::new("python3")
        .arg(fixture)
        .arg(port.to_string())
        .env(
            "MOCK_TARGET",
            dir.path().join("unused.txt").display().to_string(),
        )
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let client = reqwest::Client::new();
    let mut ready = false;
    for _ in 0..80 {
        if let Ok(response) = client
            .get(format!("http://127.0.0.1:{port}/v1/models"))
            .timeout(std::time::Duration::from_millis(300))
            .send()
            .await
        {
            if response.status().is_success() {
                ready = true;
                break;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(ready, "mock provider did not start");

    let (status, provider) = request(
        &state,
        "POST",
        "/api/v1/providers",
        Some(json!({
            "name": "Mock assistant provider",
            "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}/v1"),
            "default_model": "mock-tool",
            "capabilities": {
                "streaming": false, "tool_calling": false, "vision": false,
                "structured_output": false, "embeddings": false, "json_mode": false,
                "max_context_tokens": 8192
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{provider}");
    state.reload_providers().await.unwrap();
    // The assistant agent inherits the workspace default route.
    let agent = vexelyn_domain::agent::Agent::new(state.workspace.id.clone(), "Assistant route");
    state.db.upsert_agent(&agent).await.unwrap();

    let (status, body) = request(
        &state,
        "POST",
        "/api/v1/terminal/assistant",
        Some(json!({
            "mode": "explain",
            "prompt": "que fait cette commande ?",
            "command": "ls -la",
            "cwd": dir.path()
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let content = body["content"].as_str().unwrap_or_default();
    assert!(
        content.contains("MOCK_ASSISTANT"),
        "unexpected content: {content}"
    );
    assert_eq!(body["agent_name"], "Terminal Assistant");
    assert_eq!(body["mode"], "explain");
    let execution_id = body["execution_id"].as_str().unwrap();
    let (status, execution) = request(
        &state,
        "GET",
        &format!("/api/v1/executions/{execution_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{execution}");
    let _ = mock.kill().await;
}
