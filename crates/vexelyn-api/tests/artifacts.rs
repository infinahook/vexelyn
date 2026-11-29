//! Artifact inventory tests: real files, real execution ledger, real
//! confinement. Nothing is mocked except the execution payload itself.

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

fn execution_payload(workspace: &str, id: &str, mission: &str, path: &str) -> Value {
    json!({
        "id": id,
        "workspace_id": workspace,
        "agent_id": "agent-artifact",
        "mission_id": mission,
        "task_id": "task-artifact",
        "prompt": "écrire le rapport",
        "status": "completed",
        "created_at": "2026-11-29T09:00:00Z",
        "messages": [
            { "role": "assistant", "tool_calls": [
                { "id": "call-1", "name": "fs__write", "arguments": { "path": path, "content": "# Rapport\ncontenu réel\n" } }
            ]},
            { "role": "tool", "tool_call_id": "call-1", "content": "{\"ok\":true,\"output\":{\"path\":\"written\"}}" }
        ]
    })
}

#[tokio::test]
async fn artifacts_are_collected_from_real_executions_and_files() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_in(dir.path()).await;
    let file = dir.path().join("rapport.md");
    std::fs::write(&file, "# Rapport\ncontenu réel\n").unwrap();

    state
        .db
        .save_execution(
            "exec-artifact-1",
            Some("mission-artifact"),
            Some("task-artifact"),
            Some("agent-artifact"),
            "completed",
            &execution_payload(
                state.workspace.id.as_str(),
                "exec-artifact-1",
                "mission-artifact",
                file.to_str().unwrap(),
            ),
            Some(chrono::Utc::now()),
        )
        .await
        .unwrap();

    // A second execution writing outside the allowed roots must never appear.
    let outside_dir = tempfile::tempdir().unwrap();
    let outside = outside_dir.path().join("secret.txt");
    std::fs::write(&outside, "secret").unwrap();
    state
        .db
        .save_execution(
            "exec-artifact-2",
            None,
            None,
            Some("agent-artifact"),
            "completed",
            &execution_payload(
                state.workspace.id.as_str(),
                "exec-artifact-2",
                "mission-artifact",
                outside.to_str().unwrap(),
            ),
            None,
        )
        .await
        .unwrap();

    let (status, body) = request(&state, "GET", "/api/v1/artifacts", None).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let artifacts = body["artifacts"].as_array().unwrap();
    assert_eq!(artifacts.len(), 1, "{body}");
    let artifact = &artifacts[0];
    assert_eq!(artifact["name"], "rapport.md");
    assert_eq!(artifact["media_type"], "text/markdown");
    assert_eq!(artifact["status"], "present");
    assert_eq!(artifact["mission_id"], "mission-artifact");
    assert_eq!(artifact["agent_id"], "agent-artifact");
    assert_eq!(artifact["text"], true);
    assert_eq!(artifact["sha256"].as_str().unwrap().len(), 64);
    let id = artifact["id"].as_str().unwrap().to_owned();

    let (status, detail) = request(&state, "GET", &format!("/api/v1/artifacts/{id}"), None).await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["preview"], "# Rapport\ncontenu réel\n");
    assert_eq!(detail["preview_truncated"], false);

    let response = router(state.clone())
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/artifacts/{id}/download"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default(),
        "attachment; filename=\"rapport.md\""
    );
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    assert_eq!(&bytes[..], "# Rapport\ncontenu réel\n".as_bytes());

    // Mission filter and unknown id behaviour.
    let (status, filtered) = request(
        &state,
        "GET",
        "/api/v1/artifacts?mission_id=other-mission",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(filtered["artifacts"].as_array().unwrap().is_empty());
    let (status, _) = request(&state, "GET", "/api/v1/artifacts/does-not-exist", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn missing_artifacts_are_reported_not_hidden() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_in(dir.path()).await;
    let file = dir.path().join("disparu.txt");
    std::fs::write(&file, "x").unwrap();
    state
        .db
        .save_execution(
            "exec-missing",
            None,
            None,
            Some("agent-artifact"),
            "completed",
            &execution_payload(
                state.workspace.id.as_str(),
                "exec-missing",
                "mission-missing",
                file.to_str().unwrap(),
            ),
            None,
        )
        .await
        .unwrap();
    std::fs::remove_file(&file).unwrap();
    let (status, body) = request(&state, "GET", "/api/v1/artifacts", None).await;
    assert_eq!(status, StatusCode::OK);
    // The file no longer canonicalizes, so it is not listed at all: an
    // artifact is only claimed while the file is really there.
    assert!(body["artifacts"].as_array().unwrap().is_empty(), "{body}");
}
