//! App Builder E2E: AgentRuntime generates a manifest, strict validation, and
//! installation only after explicit permission acceptance.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;

async fn state_in(root: &std::path::Path) -> Arc<AppState> {
    let mut config = AppConfig::default();
    config.storage.data_dir = root.join("state");
    config.storage.database_path = root.join("state/vexelyn.db");
    config.storage.backups_dir = root.join("state/backups");
    config.computer.session_root = root.join("state/sessions");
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
    let bytes = to_bytes(response.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn builder_generates_validates_and_requires_explicit_install() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("python3 missing: skipping provider-boundary mock");
        return;
    }
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_builder_provider.py");
    let mut mock = tokio::process::Command::new("python3")
        .arg(fixture)
        .arg(port.to_string())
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
            "name": "Builder provider", "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"), "default_model": "mock-builder",
            "capabilities": {"streaming": false, "tool_calling": true, "vision": false,
                "structured_output": true, "embeddings": false, "json_mode": false,
                "max_context_tokens": 8192}
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{provider}");
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    state.reload_providers().await.unwrap();
    let (status, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(json!({
            "name": "Builder agent", "role": "developer",
            "provider_id": provider_id, "model": "mock-builder", "model_mode": "fixed",
            "tools": []
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{agent}");
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let docs = "Notes API documentation: GET /notes lists notes, POST /notes creates a note. Base URL https://notes.example.test.";

    let (status, draft) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/builder/draft",
        Some(json!({ "agent_id": agent_id, "documentation": docs })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{draft}");
    assert_eq!(draft["draft"]["status"], "draft");
    assert_eq!(draft["draft"]["manifest"]["name"], "Notes API");
    assert_eq!(
        draft["draft"]["manifest"]["capabilities"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    let permissions = draft["permissions"].as_array().unwrap();
    assert!(permissions.iter().any(|permission| {
        permission
            .as_str()
            .unwrap_or_default()
            .starts_with("network:")
    }));
    assert!(
        permissions
            .iter()
            .any(|permission| permission == "approval:required")
    );
    let draft_id = draft["draft"]["id"].as_str().unwrap().to_owned();

    // Installation is refused without explicit permission acceptance.
    let (status, refused) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/builder/drafts/{draft_id}/install"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("accept_permissions")
    );

    let (status, installed) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/builder/drafts/{draft_id}/install"),
        Some(json!({ "accept_permissions": true })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{installed}");
    assert_eq!(installed["draft"]["status"], "installed");
    assert_eq!(
        installed["app"]["capabilities"],
        json!(["list_notes", "create_note"])
    );
    let app_id = installed["app"]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // A second install of the same draft is refused.
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/builder/drafts/{draft_id}/install"),
        Some(json!({ "accept_permissions": true })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // A model answer without usable JSON is rejected, not installed.
    let (status, rejected) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/builder/draft",
        Some(json!({ "agent_id": agent_id, "documentation": "Une documentation sans API structurée du tout." })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{rejected}");

    let (status, drafts) = request(&state, "GET", "/api/v1/ecosystem/builder/drafts", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(drafts["drafts"].as_array().unwrap().len(), 1);

    let _ = mock.kill().await;
}
