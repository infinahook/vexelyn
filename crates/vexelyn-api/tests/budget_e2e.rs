//! Mission budget enforcement E2E: an exhausted budget stops the mission before
//! any task runs, is visible through the API/timeline, and blocks replanning.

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

async fn create_mission(state: &Arc<AppState>, agent_id: &str, budget: f64, title: &str) -> Value {
    let (status, created) = request(
        state,
        "POST",
        "/api/v1/missions",
        Some(json!({
            "title": title,
            "objective": "Réponds avec une salutation via le modèle configuré.",
            "mode": "balanced",
            "agent_ids": [agent_id],
            "budget_usd": budget,
            "plan": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    created
}

#[tokio::test]
async fn exhausted_budget_stops_the_mission_and_blocks_replan() {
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
        .join("../../tests/fixtures/mock_route_provider.py");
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
            "name": "Budget provider", "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"), "default_model": "mock-route",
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
            "name": "Budget specialist", "role": "developer",
            "provider_id": provider_id, "model": "mock-route", "model_mode": "fixed",
            "tools": []
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{agent}");
    let agent_id = agent["id"].as_str().unwrap().to_owned();

    // A mission created with a zero budget cannot start any task.
    let created = create_mission(&state, &agent_id, 0.0, "Zero budget mission").await;
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    let (status, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["status"], "failed", "{started}");
    assert!(
        started["error"]
            .as_str()
            .unwrap_or_default()
            .contains("budget"),
        "{started}"
    );
    let (_, inspected) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}"),
        None,
    )
    .await;
    assert_eq!(inspected["mission"]["status"], "failed");
    for task in inspected["tasks"].as_array().unwrap() {
        assert_eq!(
            task["status"], "pending",
            "no task may run with an exhausted budget: {task}"
        );
        assert!(task["output"].is_null(), "{task}");
    }
    let (_, budget) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/budget"),
        None,
    )
    .await;
    assert_eq!(budget["exhausted"], true, "{budget}");
    assert_eq!(budget["budget_usd"], 0.0);
    let (_, executions) = request(&state, "GET", "/api/v1/executions?limit=10", None).await;
    assert!(
        !executions["executions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|execution| execution["mission_id"] == mission_id.as_str()),
        "no execution may exist for an exhausted mission"
    );
    let (_, timeline) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/timeline"),
        None,
    )
    .await;
    let kinds: Vec<&str> = timeline["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["kind"].as_str())
        .collect();
    assert!(
        kinds.contains(&"event:mission.budget_exceeded"),
        "{kinds:?}"
    );

    // Replanning such a mission is refused.
    let (status, replanned) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/replan"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{replanned}");
    assert!(
        replanned["error"]
            .as_str()
            .unwrap_or_default()
            .contains("budget")
    );

    // A funded mission still completes normally.
    let funded = create_mission(&state, &agent_id, 2.0, "Funded mission").await;
    let funded_id = funded["mission"]["id"].as_str().unwrap().to_owned();
    let (status, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{funded_id}/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let (_, inspected) = request(
            &state,
            "GET",
            &format!("/api/v1/missions/{funded_id}"),
            None,
        )
        .await;
        let name = inspected["mission"]["status"].as_str().unwrap_or_default();
        if name == "completed" {
            break;
        }
        assert!(name != "failed", "funded mission failed: {inspected}");
        assert!(std::time::Instant::now() < deadline);
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    }
    let (_, budget) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{funded_id}/budget"),
        None,
    )
    .await;
    assert_eq!(budget["exhausted"], false, "{budget}");

    let _ = mock.kill().await;
}
