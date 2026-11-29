//! Autonomous intelligence E2E: goal specification, versioned plan with agent
//! selection, execution, a deliberate transient failure, bounded repair,
//! evidence-based verification, and the mission timeline.
//!
//! Only the provider boundary is mocked; planning, policy, approvals, tool
//! execution, repair and verification are the real engines.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;
use vexelyn_domain::ids::PolicyId;
use vexelyn_domain::policy::{PolicyEffect, PolicyRule, RiskLevel};

async fn state_in(root: &std::path::Path, allowed: &std::path::Path) -> Arc<AppState> {
    let mut config = AppConfig::default();
    config.storage.data_dir = root.join("state");
    config.storage.database_path = root.join("state/vexelyn.db");
    config.storage.backups_dir = root.join("state/backups");
    config.computer.session_root = root.join("state/sessions");
    config.security.allowed_file_roots = vec![allowed.to_path_buf()];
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
async fn objective_is_specified_planned_repaired_and_verified() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("python3 missing: skipping provider-boundary mock");
        return;
    }
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path(), workspace.path()).await;
    let report = workspace.path().join("INTELLIGENCE_REPORT.md");
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_repair_provider.py");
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
            id: PolicyId::from("policy-intelligence-e2e"),
            workspace_id: state.workspace.id.clone(),
            name: "Intelligence approvals".to_owned(),
            description: "shell and writes require approval".to_owned(),
            priority: 50_000,
            enabled: true,
            effect: PolicyEffect::RequireApproval,
            risk_at_or_above: RiskLevel::Write,
            tools: vec!["shell.exec".to_owned(), "fs.write".to_owned()],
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
            "name": "Repair provider",
            "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"),
            "default_model": "mock-repair",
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
            "name": "Intelligence specialist",
            "role": "developer",
            "provider_id": provider_id,
            "model": "mock-repair",
            "model_mode": "fixed",
            "tools": ["shell.exec", "fs.write", "git.status"]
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
            "title": "Autonomous inspection",
            "objective": "Inspecte ce projet, réalise une commande réelle autorisée, vérifie le résultat et produis un rapport.",
            "mode": "balanced",
            "agent_ids": [agent_id],
            "budget_usd": 1.0,
            "plan": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    let tasks = created["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2, "{created}");
    let first = tasks
        .iter()
        .find(|task| task["title"] == "First")
        .expect("First task planned");
    assert_eq!(first["idempotent"], true, "{created}");

    // 1. Goal specification persisted by the real planner.
    let (status, spec) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/spec"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{spec}");
    assert!(
        spec["stored_at"].is_string(),
        "spec must be persisted: {spec}"
    );
    let spec = &spec["spec"];
    assert!(!spec["intent"].as_str().unwrap_or_default().is_empty());
    assert!(!spec["success_criteria"].as_array().unwrap().is_empty());
    assert!(!spec["required_capabilities"].as_array().unwrap().is_empty());
    assert_eq!(spec["autonomy"], "balanced");

    // 2. Versioned plan with agent selection rationale.
    let (status, plans) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/plans"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{plans}");
    assert_eq!(plans["count"], 1, "{plans}");
    let version = &plans["versions"][0];
    assert_eq!(version["version"], 1);
    assert!(
        version["plan"]["selection"]["goal"]["intent"].is_string(),
        "{version}"
    );
    let ranked = version["plan"]["selection"]["agents"].as_array().unwrap();
    assert!(!ranked.is_empty());
    assert!(ranked[0]["score"].as_f64().unwrap() > 0.0);
    assert!(!ranked[0]["reasons"].as_array().unwrap().is_empty());
    assert!(
        !version["plan"]["selection"]["route"]["reason"]
            .as_str()
            .unwrap_or_default()
            .is_empty()
    );

    // 3. Execute: the first agent call fails at the provider boundary, the
    // bounded repair retries it, then approvals resume each sensitive step.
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
            let (status, pending) =
                request(&state, "GET", "/api/v1/approvals?status=pending", None).await;
            assert_eq!(status, StatusCode::OK, "{pending}");
            if let Some(approval) = pending["approvals"].as_array().unwrap().first() {
                let approval_id = approval["id"].as_str().unwrap().to_owned();
                let (status, approved) = request(
                    &state,
                    "POST",
                    &format!("/api/v1/approvals/{approval_id}/approve"),
                    Some(json!({ "note": "intelligence e2e" })),
                )
                .await;
                assert_eq!(status, StatusCode::OK, "{approved}");
                approvals += 1;
                assert!(approvals <= 6, "too many approvals: {inspected}");
            }
        }
        assert!(
            std::time::Instant::now() < deadline,
            "mission did not finish: {inspected}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    };
    assert!(
        approvals >= 2,
        "shell and report needed approvals: {approvals}"
    );
    assert!(report.exists(), "report file was not written");
    assert!(
        std::fs::read_to_string(&report)
            .unwrap()
            .contains("Rapport d'intelligence")
    );

    // 4. The repair is recorded and recovered.
    let (status, repairs) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/repairs"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{repairs}");
    let repairs = repairs["repairs"].as_array().unwrap();
    assert_eq!(repairs.len(), 1, "{repairs:?}");
    assert_eq!(repairs[0]["strategy"], "retry_with_error_context");
    assert_eq!(repairs[0]["outcome"], "recovered", "{repairs:?}");

    // 5. Evidence-based verification for each task and for the mission.
    let (status, verifications) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/verifications"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verifications}");
    let rows = verifications["verifications"].as_array().unwrap();
    let task_rows: Vec<&Value> = rows
        .iter()
        .filter(|row| row["task_id"].is_string())
        .collect();
    assert_eq!(task_rows.len(), 2, "{rows:?}");
    for row in &task_rows {
        assert_eq!(row["state"], "verified", "{row}");
        let evidence = row["evidence"]["evidence"].as_array().unwrap();
        assert!(!evidence.is_empty(), "{row}");
    }
    let shell_row = task_rows
        .iter()
        .find(|row| {
            row["evidence"]["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["kind"] == "shell.exit_code")
        })
        .expect("shell evidence present");
    assert!(
        shell_row["evidence"]["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "shell.exit_code" && item["ok"] == true)
    );
    let file_row = task_rows
        .iter()
        .find(|row| {
            row["evidence"]["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["kind"] == "file.written")
        })
        .expect("file evidence present");
    let file_evidence = file_row["evidence"]["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["kind"] == "file.written")
        .unwrap();
    assert!(
        file_evidence["detail"]
            .as_str()
            .unwrap()
            .contains("sha256=")
    );
    let mission_row = rows.iter().find(|row| row["task_id"].is_null()).unwrap();
    assert_eq!(mission_row["state"], "verified", "{mission_row}");

    // 6. Timeline reconstructs plan, repair and verification decisions.
    let (status, timeline) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/timeline"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{timeline}");
    let items = timeline["items"].as_array().unwrap();
    let kinds: Vec<&str> = items
        .iter()
        .filter_map(|item| item["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"plan.version"), "{kinds:?}");
    assert!(kinds.contains(&"repair"), "{kinds:?}");
    assert!(kinds.contains(&"verification"), "{kinds:?}");
    assert!(
        kinds.iter().any(|kind| kind.starts_with("event:")),
        "{kinds:?}"
    );
    let mut previous = String::new();
    for item in items {
        let at = item["at"].as_str().unwrap_or_default().to_owned();
        assert!(at >= previous, "timeline is not ordered: {at} < {previous}");
        previous = at;
    }

    // 7. Task outputs and report come from the real ledger.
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
    assert!(content("First").contains("FIRST_OK"), "{outputs:?}");
    assert!(content("Report").contains("REPORT_OK"), "{outputs:?}");

    let _ = mock.kill().await;
}
