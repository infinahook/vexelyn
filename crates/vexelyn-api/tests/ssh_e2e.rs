//! SSH connector API: strict configuration, allow-list, policy and audit.
//! No local sshd is available: the network path is exercised against a closed
//! port and documented as PARTIAL for real host-key validation.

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
    config.ui.open_browser = false;
    let state = build_state(config).await.unwrap();
    state.vault.initialize("ssh-pass").await.unwrap();
    state.vault.unlock("ssh-pass").await.unwrap();
    state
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
    let bytes = to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn ssh_hosts_are_strict_allow_listed_and_audited() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/ssh/hosts",
        Some(json!({
            "label": "local", "host": "127.0.0.1", "port": 9, "username": "nobody",
            "known_hosts": "[127.0.0.1]:9 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITESTKEY",
            "allowed_commands": ["uptime", "journalctl *"],
            "private_key": "-----BEGIN OPENSSH PRIVATE KEY-----\ntest\n-----END OPENSSH PRIVATE KEY-----\n"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let host_id = created["host"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["host"]["key_configured"], true);

    // Configuration validation.
    for (label, body) in [
        (
            "empty known_hosts",
            json!({ "label": "x", "host": "127.0.0.1", "username": "u",
                "known_hosts": "", "allowed_commands": ["uptime"], "private_key": "k" }),
        ),
        (
            "no allowed commands",
            json!({ "label": "x", "host": "127.0.0.1", "username": "u",
                "known_hosts": "line", "allowed_commands": [], "private_key": "k" }),
        ),
        (
            "host injection",
            json!({ "label": "x", "host": "127.0.0.1;rm", "username": "u",
                "known_hosts": "line", "allowed_commands": ["uptime"], "private_key": "k" }),
        ),
        (
            "no key",
            json!({ "label": "x", "host": "127.0.0.1", "username": "u",
                "known_hosts": "line", "allowed_commands": ["uptime"] }),
        ),
    ] {
        let (status, rejected) =
            request(&state, "POST", "/api/v1/ecosystem/ssh/hosts", Some(body)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{label}: {rejected}");
    }

    // Default balanced policy requires approval for ssh.exec.
    let (status, gated) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/ssh/hosts/{host_id}/exec"),
        Some(json!({ "command": "uptime" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{gated}");
    assert_eq!(gated["error"]["code"], "approval_required", "{gated}");

    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&PolicyRule {
            id: PolicyId::from("policy-ssh-e2e"),
            workspace_id: state.workspace.id.clone(),
            name: "SSH test allowed".to_owned(),
            description: "allow ssh.exec in the isolated test".to_owned(),
            priority: 100_000,
            enabled: true,
            effect: PolicyEffect::Allow,
            risk_at_or_above: RiskLevel::ExternalCommunication,
            tools: vec!["ssh.exec".to_owned()],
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

    let (status, denied) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/ssh/hosts/{host_id}/exec"),
        Some(json!({ "command": "rm -rf /" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{denied}");
    assert!(
        denied["error"]["message"]
            .as_str()
            .unwrap_or_default()
            .contains("allow-list")
    );

    // Allowed command reaches the ssh client; the closed port fails cleanly and
    // the execution is recorded in the audit trail.
    let (status, executed) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/ssh/hosts/{host_id}/exec"),
        Some(json!({ "command": "uptime" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{executed}");
    assert_eq!(executed["success"], false);
    assert_ne!(executed["exit_code"], 0, "{executed}");

    let (status, history) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/ssh/hosts/{host_id}/executions"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    assert_eq!(history["executions"].as_array().unwrap().len(), 1);
    assert_eq!(history["executions"][0]["command"], "uptime");

    let (status, removed) = request(
        &state,
        "DELETE",
        &format!("/api/v1/ecosystem/ssh/hosts/{host_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    let (status, listed) = request(&state, "GET", "/api/v1/ecosystem/ssh/hosts", None).await;
    assert_eq!(listing_count(&listed), 0);
    assert_eq!(status, StatusCode::OK);
}

fn listing_count(value: &Value) -> usize {
    value["hosts"].as_array().map(Vec::len).unwrap_or(0)
}
