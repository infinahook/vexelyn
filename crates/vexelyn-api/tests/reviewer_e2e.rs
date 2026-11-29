//! Reviewer task E2E: an explicit independent review task receives the
//! evidence ledger digest, is scheduled after every task, runs through the real
//! engine and is recorded as a new plan version.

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
async fn reviewer_task_receives_evidence_and_completes() {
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
    let report = workspace.path().join("REVIEWED_REPORT.md");
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_review_provider.py");
    let mut mock = tokio::process::Command::new("python3")
        .arg(fixture)
        .arg(port.to_string())
        .env("MOCK_REPORT", report.display().to_string())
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
            id: PolicyId::from("policy-reviewer-e2e"),
            workspace_id: state.workspace.id.clone(),
            name: "Reviewer approvals".to_owned(),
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
            "name": "Review provider", "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"), "default_model": "mock-review",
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
            "name": "Reviewer specialist", "role": "developer",
            "provider_id": provider_id, "model": "mock-review", "model_mode": "fixed",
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
            "title": "Report with review",
            "objective": "Écris un rapport puis fais-le vérifier par une revue indépendante.",
            "mode": "balanced",
            "agent_ids": [agent_id],
            "plan": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    let writer = created["tasks"][0]["id"].as_str().unwrap().to_owned();

    let (status, review) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/review"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{review}");
    assert_eq!(review["task"]["title"], "Review evidence");
    assert_eq!(review["task"]["inputs"]["reviewer"], true);
    assert_eq!(review["task"]["dependencies"], json!([writer]));
    assert_eq!(review["plan_version"], 2, "{review}");
    assert_eq!(review["self_review"], true);
    let review_task_id = review["task"]["id"].as_str().unwrap().to_owned();

    // A second review is refused: the task is explicit and unique.
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/review"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, plans) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/plans"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{plans}");
    assert_eq!(plans["count"], 2, "{plans}");
    assert_eq!(plans["versions"][1]["source"], "review_task");

    let (status, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut approvals = 0;
    let inspected = loop {
        let (status, inspected) = request(
            &state,
            "GET",
            &format!("/api/v1/missions/{mission_id}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{inspected}");
        let state_name = inspected["mission"]["status"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if state_name == "completed" {
            break inspected;
        }
        assert!(state_name != "failed", "mission failed: {inspected}");
        if state_name == "waiting_approval" {
            let (_, pending) =
                request(&state, "GET", "/api/v1/approvals?status=pending", None).await;
            if let Some(approval) = pending["approvals"].as_array().unwrap().first() {
                let approval_id = approval["id"].as_str().unwrap().to_owned();
                let (status, approved) = request(
                    &state,
                    "POST",
                    &format!("/api/v1/approvals/{approval_id}/approve"),
                    Some(json!({ "note": "reviewer e2e" })),
                )
                .await;
                assert_eq!(status, StatusCode::OK, "{approved}");
                approvals += 1;
                assert!(approvals <= 4);
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "mission did not finish: {inspected}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    };
    assert!(approvals >= 1, "the write needed one approval");

    let outputs = inspected["mission"]["report"]["outputs"]
        .as_array()
        .unwrap();
    let content = |title: &str| {
        outputs
            .iter()
            .find(|output| output["title"] == title)
            .map(|output| {
                output["output"]["content"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned()
            })
            .unwrap_or_default()
    };
    assert!(content("WriteReport").contains("WRITE_OK"), "{outputs:?}");
    // The mock refuses to answer without an evidence digest (sha256 present),
    // so this output is the proof that the reviewer received real proofs.
    assert!(
        content("Review evidence").contains("REVIEW_PASS"),
        "{outputs:?}"
    );
    assert!(report.exists());

    let (status, verifications) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/verifications"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verifications}");
    let rows = verifications["verifications"].as_array().unwrap();
    let review_row = rows
        .iter()
        .find(|row| row["task_id"] == review_task_id.as_str())
        .expect("reviewer verification persisted");
    assert_eq!(review_row["state"], "verified", "{review_row}");

    let _ = mock.kill().await;
}
