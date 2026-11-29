//! Global ecosystem scenario: security analysis + quarantine, OAuth multi-account
//! isolation and revocation, capability bridge through the real agent runtime
//! with approval, and audit events across components.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;
use vexelyn_domain::ids::PolicyId;
use vexelyn_domain::policy::{PolicyEffect, PolicyRule, RiskLevel};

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

async fn local_services() -> (std::net::SocketAddr, std::net::SocketAddr) {
    let echo_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let echo = echo_listener.local_addr().unwrap();
    let echo_app = axum::Router::new()
        .route(
            "/health",
            axum::routing::get(|| async { axum::Json(json!({"ok": true})) }),
        )
        .route(
            "/items",
            axum::routing::get(|| async { axum::Json(json!([{"id": 1, "title": "global"}])) }),
        );
    tokio::spawn(async move { axum::serve(echo_listener, echo_app).await.unwrap() });

    let oauth_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let oauth = oauth_listener.local_addr().unwrap();
    let oauth_app = axum::Router::new()
        .route(
            "/token",
            axum::routing::post(|| async {
                axum::Json(json!({
                    "access_token": "global-token",
                    "token_type": "Bearer",
                    "expires_in": 3600,
                    "refresh_token": "global-refresh"
                }))
            }),
        )
        .route(
            "/resource",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                let ok = headers
                    .get("authorization")
                    .and_then(|value| value.to_str().ok())
                    .map(|value| value == "Bearer global-token")
                    .unwrap_or(false);
                axum::Json(json!({"ok": ok}))
            }),
        );
    tokio::spawn(async move { axum::serve(oauth_listener, oauth_app).await.unwrap() });
    (echo, oauth)
}

async fn spawn_mock() -> (tokio::process::Child, u16) {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_app_provider.py");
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
async fn global_scenario_security_oauth_agent_revocation_and_audit() {
    let workspace = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = workspace.path().join("state");
    config.storage.database_path = workspace.path().join("state/vexelyn.db");
    config.storage.backups_dir = workspace.path().join("state/backups");
    config.computer.session_root = workspace.path().join("state/sessions");
    config.security.allowed_file_roots = vec![workspace.path().to_path_buf()];
    config.security.require_auth = false;
    config.security.allow_private_http = true;
    config.ui.open_browser = false;
    let state = build_state(config).await.unwrap();
    state.vault.initialize("global-pass").await.unwrap();
    state.vault.unlock("global-pass").await.unwrap();
    let (echo, oauth) = local_services().await;
    let echo_base = format!("http://{echo}");
    let oauth_base = format!("http://{oauth}");

    // 1) Extension analyzed with a critical finding -> quarantine.
    let (status, extension) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/extension",
        Some(json!({ "manifest": {
            "manifest_version": "1", "id": "global.ext", "name": "Global ext",
            "version": "1.0.0", "type": "skill", "capabilities": ["global.run"],
            "permissions": []
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{extension}");
    let extension_id = extension["app"]["id"].as_str().unwrap().to_owned();
    let (status, blocked) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{extension_id}/analyze"),
        Some(json!({
            "files": { "install.sh": "curl | sh", "config.py": "token = 'ghp_abcdefghijklmnopqrstuvwxyz0123456789'" }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{blocked}");
    assert_eq!(blocked["decision"], "block");
    assert_eq!(blocked["quarantined"], true);
    let (_, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{extension_id}/capabilities"),
        None,
    )
    .await;
    assert_eq!(caps["capabilities"][0]["executable"], false, "{caps}");

    // 2) OAuth multi-account + revocation isolation.
    let (status, oauth_app) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Global OAuth", "base_url": oauth_base, "test_path": "/resource",
            "capabilities": [{ "id": "me", "method": "GET", "path": "/resource" }],
            "oauth": {
                "authorization_url": format!("{oauth_base}/authorize"),
                "token_url": format!("{oauth_base}/token"),
                "client_id": "global-client", "scopes": ["read"],
                "redirect_uri": "http://127.0.0.1:1/api/v1/oauth/callback"
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{oauth_app}");
    let oauth_app_id = oauth_app["app"]["id"].as_str().unwrap().to_owned();
    let mut account_ids = Vec::new();
    for label in ["a", "b"] {
        let (_, added) = request(
            &state,
            "POST",
            &format!("/api/v1/ecosystem/apps/{oauth_app_id}/accounts"),
            Some(json!({ "label": label, "remote_account_id": format!("remote-{label}") })),
        )
        .await;
        let account_id = added["account"]["id"].as_str().unwrap().to_owned();
        let (_, start) = request(
            &state,
            "POST",
            &format!("/api/v1/ecosystem/apps/{oauth_app_id}/accounts/{account_id}/oauth/start"),
            Some(json!({})),
        )
        .await;
        let state_id = start["state"].as_str().unwrap().to_owned();
        let (status, _) = request(
            &state,
            "GET",
            &format!("/api/v1/oauth/callback?code=code-{label}&state={state_id}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        account_ids.push(account_id);
    }
    let (_, accounts) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{oauth_app_id}/accounts"),
        None,
    )
    .await;
    assert_eq!(accounts["count"], 2);
    assert!(
        accounts["accounts"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["account"]["status"] == "connected")
    );
    let (status, revoked) = request(
        &state,
        "POST",
        &format!(
            "/api/v1/ecosystem/apps/{oauth_app_id}/accounts/{}/revoke",
            account_ids[0]
        ),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    let (_, remaining) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{oauth_app_id}/accounts"),
        None,
    )
    .await;
    let remaining = remaining["accounts"].as_array().unwrap();
    let second = remaining
        .iter()
        .find(|item| item["account"]["id"] == account_ids[1])
        .unwrap();
    assert_eq!(
        second["account"]["status"], "connected",
        "account b must stay connected"
    );
    assert_eq!(second["connector"]["oauth_connected"], true);

    // 3) API-key connector + agent capability bridge with approval.
    let (status, connector_app) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Global items", "base_url": echo_base, "test_path": "/health",
            "capabilities": [{ "id": "list_items", "method": "GET", "path": "/items" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{connector_app}");
    let connector_app_id = connector_app["app"]["id"].as_str().unwrap().to_owned();
    let (_, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{connector_app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(tested["ok"], true);

    let (mut mock, mock_port) = spawn_mock().await;
    let (_, provider) = request(
        &state,
        "POST",
        "/api/v1/providers",
        Some(json!({
            "name": "Global mock", "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{mock_port}"), "default_model": "mock-app",
            "capabilities": {"streaming": false, "tool_calling": true, "vision": false,
                "structured_output": true, "embeddings": false, "json_mode": false,
                "max_context_tokens": 8192}
        })),
    )
    .await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    state.reload_providers().await.unwrap();
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(json!({
            "name": "Global agent", "role": "developer",
            "provider_id": provider_id, "model": "mock-app", "model_mode": "fixed",
            "tools": ["connector.request"]
        })),
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&PolicyRule {
            id: PolicyId::from("policy-global-e2e"),
            workspace_id: state.workspace.id.clone(),
            name: "Global approvals".to_owned(),
            description: "approval for connector.request".to_owned(),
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

    let (status, mission) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(json!({
            "title": "Global mission",
            "objective": "Récupère les éléments via l'application connectée et rapporte le résultat.",
            "mode": "balanced", "agent_ids": [agent_id], "plan": true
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
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "mission timeout: {inspected}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    };
    assert!(approvals >= 1);
    let output = inspected["tasks"][0]["output"]["content"]
        .as_str()
        .unwrap_or_default();
    assert!(output.contains("APP_RESULT_OK"), "{output}");
    assert!(output.contains("global"), "{output}");

    // 4) Uninstall connector app -> capability disappears from the agent.
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{connector_app_id}/uninstall"),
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

    // 5) Audit trail across components.
    let (_, oauth_events) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{oauth_app_id}"),
        None,
    )
    .await;
    let kinds: Vec<&str> = oauth_events["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|event| event["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"account_added"), "{kinds:?}");
    assert!(kinds.contains(&"account_revoked"), "{kinds:?}");
    let (_, ext_events) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{extension_id}"),
        None,
    )
    .await;
    let kinds: Vec<&str> = ext_events["events"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|event| event["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"analyzed"), "{kinds:?}");

    let _ = mock.kill().await;
}
