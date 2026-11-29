//! Replanning E2E: a failed mission is replanned explicitly, completed work is
//! kept, the replacement plan is versioned and the new plan can complete.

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

async fn wait_mission(state: &Arc<AppState>, id: &str, target: &[&str]) -> Value {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
    loop {
        let (_, inspected) = request(state, "GET", &format!("/api/v1/missions/{id}"), None).await;
        let name = inspected["mission"]["status"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if target.contains(&name.as_str()) {
            return inspected;
        }
        assert!(
            name != "waiting_approval",
            "unexpected approval: {inspected}"
        );
        assert!(
            std::time::Instant::now() < deadline,
            "mission did not reach {target:?}: {inspected}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    }
}

#[tokio::test]
async fn failed_mission_is_replanned_and_completes() {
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
        .join("../../tests/fixtures/mock_replan_provider.py");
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
            "name": "Replan provider", "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"), "default_model": "mock-replan",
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
            "name": "Replan specialist", "role": "developer",
            "provider_id": provider_id, "model": "mock-replan", "model_mode": "fixed",
            "tools": []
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
            "title": "Replan mission",
            "objective": "Tente une tâche qui échoue, puis replanifie et réussis.",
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
    let failed = wait_mission(&state, &mission_id, &["failed"]).await;
    assert_eq!(failed["mission"]["status"], "failed");
    assert!(
        failed["tasks"][0]["error"]
            .as_str()
            .unwrap_or_default()
            .contains("doomed")
    );

    // Replanning is refused while nothing has failed? Here it is allowed and
    // keeps completed work (none yet).
    let (status, replanned) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/replan"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{replanned}");
    assert_eq!(replanned["mission"]["status"], "ready", "{replanned}");
    let tasks = replanned["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1, "{replanned}");
    assert_eq!(tasks[0]["title"], "Recovered");
    assert!(!replanned["mission"]["report"].is_object());

    let (status, plans) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/plans"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{plans}");
    assert_eq!(plans["count"], 2, "{plans}");
    assert_eq!(plans["versions"][1]["source"], "replan");

    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let completed = wait_mission(&state, &mission_id, &["completed"]).await;
    assert_eq!(completed["mission"]["status"], "completed");
    assert!(
        completed["tasks"][0]["output"]["content"]
            .as_str()
            .unwrap_or_default()
            .contains("RECOVERED_OK")
    );

    let (status, timeline) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}/timeline"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{timeline}");
    let kinds: Vec<&str> = timeline["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["kind"].as_str())
        .collect();
    assert!(kinds.contains(&"event:mission.replanned"), "{kinds:?}");

    let _ = mock.kill().await;
}
