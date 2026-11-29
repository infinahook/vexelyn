//! Agent capability bridge E2E: a connected app capability is discovered by the
//! agent prompt, executed through connector.request with policy approval, and
//! disappears from discovery after uninstall.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;
use vexelyn_domain::ids::PolicyId;
use vexelyn_domain::policy::{PolicyEffect, PolicyRule, RiskLevel};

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
    let bytes = to_bytes(response.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn echo_server() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = axum::Router::new().route(
        "/items",
        axum::routing::get(|| async { axum::Json(json!([{"id": 1, "title": "first item"}])) }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

async fn spawn_mock(fixture: &std::path::Path) -> (tokio::process::Child, u16) {
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let child = tokio::process::Command::new("python3")
        .arg(fixture)
        .arg(port.to_string())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let client = reqwest::Client::new();
    for _ in 0..80 {
        if let Ok(response) = client
            .get(format!("http://127.0.0.1:{port}/v1/models"))
            .timeout(std::time::Duration::from_millis(300))
            .send()
            .await
        {
            if response.status().is_success() {
                return (child, port);
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    panic!("mock provider did not start");
}

#[tokio::test]
async fn connected_app_capability_is_discovered_approved_and_removed() {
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
    let address = echo_server().await;
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_app_provider.py");
    let (mut mock, port) = spawn_mock(&fixture).await;

    let (status, provider) = request(
        &state,
        "POST",
        "/api/v1/providers",
        Some(json!({
            "name": "App provider", "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"), "default_model": "mock-app",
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
            "name": "App user", "role": "developer",
            "provider_id": provider_id, "model": "mock-app", "model_mode": "fixed",
            "tools": ["connector.request"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{agent}");
    let agent_id = agent["id"].as_str().unwrap().to_owned();

    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&PolicyRule {
            id: PolicyId::from("policy-app-bridge-e2e"),
            workspace_id: state.workspace.id.clone(),
            name: "App connector approvals".to_owned(),
            description: "outbound connector calls require approval".to_owned(),
            priority: 50_000,
            enabled: true,
            effect: PolicyEffect::RequireApproval,
            risk_at_or_above: RiskLevel::ExternalCommunication,
            tools: vec!["connector.request".to_owned()],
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

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Items service", "base_url": format!("http://{address}"),
            "test_path": "/items",
            "capabilities": [{ "id": "list_items", "method": "GET", "path": "/items", "description": "Liste" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let (status, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tested["ok"], true, "{tested}");

    let (status, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/agents/{agent_id}/capabilities"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{caps}");
    let applications = caps["applications"].as_array().unwrap();
    assert_eq!(applications.len(), 1, "{caps}");
    assert_eq!(
        applications[0]["capabilities"][0]["tool"],
        "connector.request"
    );

    let (status, mission) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(json!({
            "title": "App capability mission",
            "objective": "Récupère les éléments via l'application connectée et rapporte le résultat.",
            "mode": "balanced",
            "agent_ids": [agent_id],
            "plan": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{mission}");
    let mission_id = mission["mission"]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut approvals = 0;
    let inspected = loop {
        let (_, inspected) = request(
            &state,
            "GET",
            &format!("/api/v1/missions/{mission_id}"),
            None,
        )
        .await;
        let name = inspected["mission"]["status"].as_str().unwrap_or_default();
        if name == "completed" {
            break inspected;
        }
        assert!(name != "failed", "mission failed: {inspected}");
        if name == "waiting_approval" {
            let (_, pending) =
                request(&state, "GET", "/api/v1/approvals?status=pending", None).await;
            if let Some(approval) = pending["approvals"].as_array().unwrap().first() {
                let approval_id = approval["id"].as_str().unwrap().to_owned();
                let (status, _) = request(
                    &state,
                    "POST",
                    &format!("/api/v1/approvals/{approval_id}/approve"),
                    Some(json!({})),
                )
                .await;
                assert_eq!(status, StatusCode::OK);
                approvals += 1;
                assert!(approvals <= 4);
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "mission did not finish: {inspected}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    };
    assert!(approvals >= 1, "connector.request needed an approval");
    let output = inspected["tasks"][0]["output"]["content"]
        .as_str()
        .unwrap_or_default();
    assert!(output.contains("APP_RESULT_OK"), "{output}");
    assert!(
        output.contains("first item"),
        "tool result must flow back: {output}"
    );

    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/uninstall"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/agents/{agent_id}/capabilities"),
        None,
    )
    .await;
    assert_eq!(caps["applications"].as_array().unwrap().len(), 0, "{caps}");

    let _ = mock.kill().await;
}
