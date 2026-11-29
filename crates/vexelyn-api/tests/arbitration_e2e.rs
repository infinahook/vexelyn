//! Evidence arbitration E2E: two completed tasks with different proof strength
//! are compared, the stronger evidence wins, and the decision is persisted and
//! visible in the mission timeline.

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
async fn stronger_evidence_wins_and_is_persisted() {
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
    let artifact = workspace.path().join("A.md");
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_arbitration_provider.py");
    let mut mock = tokio::process::Command::new("python3")
        .arg(fixture)
        .arg(port.to_string())
        .env("MOCK_ARTIFACT", artifact.display().to_string())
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

    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&PolicyRule {
            id: PolicyId::from("policy-arbitration-e2e"),
            workspace_id: state.workspace.id.clone(),
            name: "Arbitration approvals".to_owned(),
            description: "writes require approval".to_owned(),
            priority: 50_000,
            enabled: true,
            effect: PolicyEffect::RequireApproval,
            risk_at_or_above: RiskLevel::Write,
            tools: vec!["fs.write".to_owned()],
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
    let (status, provider) = request(
        &state,
        "POST",
        "/api/v1/providers",
        Some(json!({
            "name": "Arbitration provider", "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"), "default_model": "mock-arbitration",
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
            "name": "Arbitration specialist", "role": "developer",
            "provider_id": provider_id, "model": "mock-arbitration", "model_mode": "fixed",
            "tools": ["fs.write"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{agent}");
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(json!({
            "title": "Arbitration mission",
            "objective": "Produis un artefact et un texte, puis compare les preuves.",
            "mode": "balanced",
            "agent_ids": [agent_id],
            "plan": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();

    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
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
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "mission did not finish: {inspected}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    };
    let tasks = inspected["tasks"].as_array().unwrap();
    let find = |title: &str| {
        tasks.iter().find(|task| task["title"] == title).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let task_a = find("WriteA");
    let task_b = find("TextB");
    assert!(artifact.exists());

    let (status, arbitration) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/arbitrate"),
        Some(json!({ "task_a": task_a, "task_b": task_b })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{arbitration}");
    assert_eq!(arbitration["decision"], "a", "{arbitration}");
    let rationale = arbitration["rationale"].as_str().unwrap_or_default();
    assert!(rationale.contains("file.written"), "{rationale}");
    assert!(arbitration["score_a"].as_f64().unwrap() > arbitration["score_b"].as_f64().unwrap());

    let (status, rows) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/arbitrations"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rows}");
    assert_eq!(rows["arbitrations"].as_array().unwrap().len(), 1);
    assert_eq!(rows["arbitrations"][0]["decision"], "a");

    let (status, timeline) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/timeline"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let kinds: Vec<&str> = timeline["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"arbitration"), "{kinds:?}");
    assert!(kinds.contains(&"event:mission.arbitrated"), "{kinds:?}");

    let _ = mock.kill().await;
}
