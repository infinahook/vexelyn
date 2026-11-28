use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use base64::Engine;
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;
use vexelyn_domain::conversation::{ConversationMessage, MessageRole};
use vexelyn_domain::ids::{ConversationId, MessageId};

fn chromium_binary() -> String {
    if let Ok(binary) = std::env::var("VEXELYN_CHROMIUM") {
        return binary;
    }
    for candidate in ["google-chrome", "chromium", "chromium-browser"] {
        if std::process::Command::new(candidate)
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false)
        {
            return candidate.to_owned();
        }
    }
    "chromium".to_owned()
}

async fn wait_for_cdp(port: u16) -> bool {
    let client = reqwest::Client::new();
    for _ in 0..100 {
        if let Ok(response) = client
            .get(format!("http://127.0.0.1:{port}/json/version"))
            .timeout(std::time::Duration::from_millis(500))
            .send()
            .await
        {
            if response.status().is_success() {
                return true;
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    false
}

async fn test_state() -> Arc<AppState> {
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.ui.open_browser = false;
    // Leak the temp dir for the duration of the test process.
    std::mem::forget(dir);
    build_state(config).await.unwrap()
}

async fn request(
    state: &Arc<AppState>,
    method: &str,
    path: &str,
    body: Option<Value>,
    auth: bool,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(path);
    if auth {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {}", state.token));
    }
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
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

#[tokio::test]
async fn health_is_public_and_api_requires_auth() {
    let state = test_state().await;
    let (status, body) = request(&state, "GET", "/healthz", None, false).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");

    let (status, _) = request(&state, "GET", "/api/v1/meta", None, false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = request(&state, "GET", "/api/v1/meta", None, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["product"], "VEXELYN");
}

#[tokio::test]
async fn metrics_are_authenticated_and_expose_counts() {
    let state = test_state().await;
    let (status, _) = request(&state, "GET", "/api/v1/metrics", None, false).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let response = router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/v1/metrics")
                .header(header::AUTHORIZATION, format!("Bearer {}", state.token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    let text = String::from_utf8_lossy(&body);
    assert!(text.contains("vexelyn_uptime_seconds"));
    assert!(text.contains("vexelyn_agents_total"));
}

#[tokio::test]
async fn agent_and_workflow_vertical_slice() {
    let state = test_state().await;
    let (status, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Test agent",
            "role": "tester",
            "tools": ["time.now"]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{agent}");
    assert_eq!(agent["name"], "Test agent");
    assert_eq!(agent["status"], "ready");

    let (status, agents) = request(&state, "GET", "/api/v1/agents", None, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(agents["agents"].as_array().unwrap().len(), 1);

    let (status, workflow) = request(
        &state,
        "POST",
        "/api/v1/workflows",
        Some(serde_json::json!({
            "name": "Test workflow",
            "nodes": [
                {"id": "start", "kind": "manual_trigger", "name": "Start", "config": {}},
                {"id": "set", "kind": "set", "name": "Set", "config": {"values": {"ok": true}}}
            ],
            "edges": [{"id": "e1", "source": "start", "source_port": "main", "target": "set", "target_port": "main"}],
            "activate": true
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{workflow}");
    let workflow_id = workflow["id"].as_str().unwrap().to_owned();
    let (status, run) = request(
        &state,
        "POST",
        &format!("/api/v1/workflows/{workflow_id}/run"),
        Some(serde_json::json!({"input": {}})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{run}");
    assert_eq!(run["status"], "completed");
    assert_eq!(run["output"]["ok"], true);
}

#[tokio::test]
async fn files_are_confined_to_allowed_roots() {
    let state = test_state().await;
    let root = state.config.security.allowed_file_roots[0]
        .to_string_lossy()
        .to_string();
    let path = format!("{root}/notes.txt");
    let (status, _) = request(
        &state,
        "PUT",
        "/api/v1/files/write",
        Some(serde_json::json!({"path": path, "content": "bonjour"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = request(
        &state,
        "GET",
        &format!("/api/v1/files/read?path={}", urlencoding(&path)),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["content"], "bonjour");

    let (status, _) = request(
        &state,
        "GET",
        "/api/v1/files/read?path=../../etc/passwd",
        None,
        true,
    )
    .await;
    assert!(status.is_client_error());
}

fn urlencoding(value: &str) -> String {
    value.replace('/', "%2F").replace(' ', "%20")
}

#[tokio::test]
async fn agent_message_inbox_round_trip() {
    let state = test_state().await;
    let (status, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Inbox agent",
            "role": "tester",
            "tools": ["time.now"]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = agent["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{id}/messages"),
        Some(serde_json::json!({"body": "hello from the user"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, messages) = request(
        &state,
        "GET",
        &format!("/api/v1/agents/{id}/messages"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(messages["messages"][0]["body"], "hello from the user");
    assert_eq!(messages["messages"][0]["read"], false);
    let (status, read) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{id}/messages/read"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(read["read"], 1);
}

#[tokio::test]
async fn agent_messages_require_shared_team() {
    let state = test_state().await;
    let mut ids = Vec::new();
    for name in ["One", "Two", "Three"] {
        let (status, agent) = request(
            &state,
            "POST",
            "/api/v1/agents",
            Some(serde_json::json!({"name": name, "role": "tester", "tools": ["time.now"]})),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        ids.push(agent["id"].as_str().unwrap().to_owned());
    }
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/teams",
        Some(serde_json::json!({
            "name": "Pair",
            "orchestrator_id": ids[0],
            "member_ids": [ids[1]],
            "description": "",
            "rules": "",
            "shared_memory": false
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{}/messages", ids[1]),
        Some(serde_json::json!({"from_agent_id": ids[0], "body": "hello teammate"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{}/messages", ids[2]),
        Some(serde_json::json!({"from_agent_id": ids[0], "body": "not allowed"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn conversation_can_be_deleted_with_its_messages() {
    let state = test_state().await;
    let (status, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Conversation agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id, "title": "To delete"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({
            "prompt": "hello",
            "conversation_id": conversation_id
        })),
        true,
    )
    .await;
    assert!(
        status == StatusCode::OK
            || status == StatusCode::CONFLICT
            || status == StatusCode::BAD_GATEWAY
    );
    let (status, renamed) = request(
        &state,
        "PUT",
        &format!("/api/v1/conversations/{conversation_id}"),
        Some(serde_json::json!({"title": "Renamed"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(renamed["title"], "Renamed");
    let (status, _) = request(
        &state,
        "DELETE",
        &format!("/api/v1/conversations/{conversation_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, conversations) = request(&state, "GET", "/api/v1/conversations", None, true).await;
    assert!(
        conversations["conversations"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn chat_rejects_unsupported_attachment_types() {
    let state = test_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Attachment agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id, "title": "Attachment test"})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (status, body) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({
            "prompt": "read this",
            "conversation_id": conversation_id,
            "attachments": [{
                "name": "image.png",
                "media_type": "image/png",
                "content": "not-an-image"
            }]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("unsupported")
    );
}

#[tokio::test]
async fn chat_rejects_image_with_invalid_signature() {
    let state = test_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Vision agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({
            "prompt": "look",
            "conversation_id": conversation_id,
            "images": [{"media_type": "image/png", "data_base64": "bm90IGEgcG5n"}]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn chat_attachment_is_persisted_and_downloadable() {
    let state = test_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Storage agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({
            "prompt": "summarize",
            "conversation_id": conversation_id,
            "attachments": [{
                "name": "../../notes.txt",
                "media_type": "text/plain",
                "content": "durable content"
            }]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["status"], "failed");
    let (_, listed) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/attachments"),
        None,
        true,
    )
    .await;
    let items = listed["attachments"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["original_name"], "notes.txt");
    let attachment_id = items[0]["id"].as_str().unwrap().to_owned();
    let response = router(state.clone())
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/attachments/{attachment_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {}", state.token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    assert_eq!(bytes.as_ref(), b"durable content");
    let storage_name = items[0]["storage_name"].as_str().unwrap();
    let path = state
        .config
        .storage
        .data_dir
        .join("attachments")
        .join(storage_name);
    std::fs::write(&path, b"tampered").unwrap();
    let response = router(state.clone())
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/attachments/{attachment_id}"))
                .header(header::AUTHORIZATION, format!("Bearer {}", state.token))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::CONFLICT);
}

#[tokio::test]
async fn pdf_attachment_is_extracted_with_page_text() {
    let state = test_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "PDF agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let encoded =
        base64::engine::general_purpose::STANDARD.encode(include_bytes!("fixtures/sample.pdf"));
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({
            "prompt": "summarize",
            "conversation_id": conversation_id,
            "attachments": [{
                "name": "sample.pdf",
                "media_type": "application/pdf",
                "data_base64": encoded
            }]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, listed) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/attachments"),
        None,
        true,
    )
    .await;
    let item = &listed["attachments"][0];
    assert_eq!(item["extraction_status"], "ready");
    assert!(
        item["extracted_text"]
            .as_str()
            .unwrap()
            .contains("Hello PDF clause")
    );
}

#[tokio::test]
async fn user_message_can_be_edited_and_deleted() {
    let state = test_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Edit agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "original", "conversation_id": conversation_id})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["status"], "failed");
    let (_, messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/messages"),
        None,
        true,
    )
    .await;
    let message_id = messages["messages"][0]["id"].as_str().unwrap().to_owned();
    let (status, edited) = request(
        &state,
        "PUT",
        &format!("/api/v1/messages/{message_id}"),
        Some(serde_json::json!({"content": "edited"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(edited["message"]["content"], "edited");
    let (status, _) = request(
        &state,
        "DELETE",
        &format!("/api/v1/messages/{message_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/messages"),
        None,
        true,
    )
    .await;
    assert!(messages["messages"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn attachment_and_conversation_survive_state_rebuild() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.ui.open_browser = false;
    let state = build_state(config.clone()).await.unwrap();
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Restart agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({
            "prompt": "persist me",
            "conversation_id": conversation_id,
            "attachments": [{"name": "restart.txt", "media_type": "text/plain", "content": "survives"}]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    drop(state);

    let state = build_state(config).await.unwrap();
    let (status, _) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, listed) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/attachments"),
        None,
        true,
    )
    .await;
    assert_eq!(listed["attachments"][0]["original_name"], "restart.txt");
    assert_eq!(
        listed["attachments"][0]["sha256"].as_str().unwrap().len(),
        64
    );
}

#[tokio::test]
async fn editing_a_message_forks_a_preserved_branch() {
    let state = test_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Branch agent", "role": "tester", "tools": ["time.now"]})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (_, branches) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches"),
        None,
        true,
    )
    .await;
    let initial = branches["branches"][0]["id"].as_str().unwrap().to_owned();
    for index in 0..5 {
        let (status, _) = request(
            &state,
            "POST",
            &format!("/api/v1/agents/{agent_id}/run"),
            Some(serde_json::json!({"prompt": format!("message {index}"), "conversation_id": conversation_id})),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let (_, messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches/{initial}/messages"),
        None,
        true,
    )
    .await;
    let (_, all) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/messages"),
        None,
        true,
    )
    .await;
    println!("ALL={all}");
    println!("MSGS={messages}");
    let second = messages["messages"][1]["id"].as_str().unwrap().to_owned();
    let (status, edited) = request(
        &state,
        "PUT",
        &format!("/api/v1/messages/{second}"),
        Some(serde_json::json!({"content": "edited second"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let new_branch = edited["branch_id"].as_str().unwrap().to_owned();
    let (_, initial_messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches/{initial}/messages"),
        None,
        true,
    )
    .await;
    assert_eq!(initial_messages["messages"].as_array().unwrap().len(), 5);
    let (_, new_messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches/{new_branch}/messages"),
        None,
        true,
    )
    .await;
    assert_eq!(new_messages["messages"].as_array().unwrap().len(), 2);
    assert_eq!(new_messages["messages"][1]["content"], "edited second");
    let (status, _) = request(
        &state,
        "PUT",
        &format!("/api/v1/conversations/{conversation_id}/active-branch"),
        Some(serde_json::json!({"branch_id": initial})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, active) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/messages"),
        None,
        true,
    )
    .await;
    assert_eq!(active["messages"].as_array().unwrap().len(), 5);
    let (status, _) = request(
        &state,
        "DELETE",
        &format!("/api/v1/conversations/{conversation_id}/branches/{new_branch}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, remaining) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches"),
        None,
        true,
    )
    .await;
    assert_eq!(remaining["branches"].as_array().unwrap().len(), 1);
    let (status, _) = request(
        &state,
        "DELETE",
        &format!("/api/v1/conversations/{conversation_id}/branches/{initial}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn deterministic_provider_regeneration_preserves_two_branches() {
    let state = test_state().await;
    let (status, provider) = request(
        &state,
        "POST",
        "/api/v1/providers",
        Some(serde_json::json!({
            "name": "Deterministic",
            "kind": "ollama",
            "base_url": "http://deterministic.invalid",
            "default_model": "deterministic",
            "capabilities": {"streaming": true, "tool_calling": true, "vision": true, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{provider}");
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let (status, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    let (status, profile) = request(
        &state,
        "POST",
        "/api/v1/model-profiles",
        Some(serde_json::json!({
            "name": "deterministic-profile",
            "display_name": "Deterministic profile",
            "mode": "fixed",
            "provider_id": provider_id,
            "model": "deterministic",
            "required_capabilities": []
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{profile}");
    let profile_id = profile["id"].as_str().unwrap().to_owned();
    let (status, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Deterministic agent",
            "role": "tester",
            "model_profile_id": profile_id,
            "tools": []
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let (status, first) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "hello", "conversation_id": conversation_id})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["content"], "first deterministic response", "{first}");
    let execution_id = first["execution_id"].as_str().unwrap().to_owned();
    let (status, snapshot) = request(
        &state,
        "GET",
        &format!("/api/v1/executions/{execution_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(snapshot["model_snapshot"]["model"], "deterministic");
    assert_eq!(snapshot["model_snapshot"]["profile_id"], profile_id);
    assert_eq!(
        snapshot["model_snapshot"]["profile_name"],
        "deterministic-profile"
    );
    assert_eq!(
        snapshot["model_snapshot"]["profile_fingerprint"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    let initial_branch = first["conversation_id"].as_str().unwrap();
    let _ = initial_branch;
    let (_, branches) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches"),
        None,
        true,
    )
    .await;
    let initial = branches["branches"][0]["id"].as_str().unwrap().to_owned();
    let (status, regenerated) = request(
        &state,
        "POST",
        &format!("/api/v1/conversations/{conversation_id}/regenerate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(regenerated["content"], "deterministic response 2");
    let variant = regenerated["branch_id"].as_str().unwrap().to_owned();
    let (_, initial_messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches/{initial}/messages"),
        None,
        true,
    )
    .await;
    assert!(
        initial_messages["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| message["content"] == "first deterministic response")
    );
    let (_, variant_messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/branches/{variant}/messages"),
        None,
        true,
    )
    .await;
    assert!(
        variant_messages["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| message["content"] == "deterministic response 2")
    );
    let (status, _) = request(
        &state,
        "PUT",
        &format!("/api/v1/conversations/{conversation_id}/active-branch"),
        Some(serde_json::json!({"branch_id": initial})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, active_initial) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}"),
        None,
        true,
    )
    .await;
    assert!(
        active_initial["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|message| message["content"] == "first deterministic response")
    );
    let (status, continued_initial) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "continue initial", "conversation_id": conversation_id})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let response = continued_initial["content"].as_str().unwrap();
    assert!(response.contains("first deterministic response"));
    assert!(!response.contains("deterministic response 2"));
    let (status, _) = request(
        &state,
        "PUT",
        &format!("/api/v1/conversations/{conversation_id}/active-branch"),
        Some(serde_json::json!({"branch_id": variant})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, continued_variant) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "continue variant", "conversation_id": conversation_id})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let response = continued_variant["content"].as_str().unwrap();
    assert!(response.contains("deterministic response 2"));
    assert!(!response.contains("first deterministic response"));
}

#[tokio::test]
async fn orphan_attachment_gc_is_idempotent() {
    let state = test_state().await;
    let directory = state.config.storage.data_dir.join("attachments");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("orphan.bin"), b"orphan").unwrap();
    let (status, first) = request(&state, "POST", "/api/v1/storage/gc", None, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["removed"], 1);
    let (status, second) = request(&state, "POST", "/api/v1/storage/gc", None, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(second["removed"], 0);
}

#[tokio::test]
async fn shared_attachment_survives_branch_deletion() {
    let state = test_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "Shared storage agent", "role": "tester", "tools": []})),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({"agent_id": agent_id})),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let initial = format!("initial-{conversation_id}");
    let second = format!("branch-{}", uuid::Uuid::now_v7());
    state
        .db
        .create_branch(&vexelyn_store::BranchRecord {
            id: second.clone(),
            conversation_id: conversation_id.clone(),
            parent_branch_id: Some(initial.clone()),
            fork_message_id: None,
            archived: false,
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        })
        .await
        .unwrap();
    let directory = state.config.storage.data_dir.join("attachments");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("shared.bin"), b"shared bytes").unwrap();
    let mut attachment_ids = Vec::new();
    for (index, branch_id) in [&initial, &second].iter().enumerate() {
        let message_id = MessageId::new();
        state
            .db
            .insert_message(&ConversationMessage {
                id: message_id.clone(),
                conversation_id: ConversationId::from(conversation_id.clone()),
                role: MessageRole::User,
                content: format!("message {index}"),
                metadata: serde_json::json!(null),
                branch_id: Some((*branch_id).clone()),
                parent_message_id: None,
                version_of_message_id: None,
                created_at: chrono::Utc::now(),
            })
            .await
            .unwrap();
        let attachment_id = format!("attachment-{index}");
        state
            .db
            .save_attachment(&vexelyn_store::AttachmentRecord {
                id: attachment_id.clone(),
                workspace_id: state.workspace.id.to_string(),
                conversation_id: conversation_id.clone(),
                message_id: Some(message_id.to_string()),
                original_name: "shared.bin".to_owned(),
                media_type: "application/octet-stream".to_owned(),
                size: 12,
                sha256: "0".repeat(64),
                storage_name: "shared.bin".to_owned(),
                extracted_text: None,
                extraction_status: "ready".to_owned(),
                created_at: chrono::Utc::now(),
            })
            .await
            .unwrap();
        attachment_ids.push(attachment_id);
    }
    let (status, _) = request(
        &state,
        "DELETE",
        &format!("/api/v1/conversations/{conversation_id}/branches/{second}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(state.db.get_attachment(&attachment_ids[0]).await.is_ok());
    assert!(state.db.get_attachment(&attachment_ids[1]).await.is_err());
    assert!(directory.join("shared.bin").exists());
    let (status, gc) = request(&state, "POST", "/api/v1/storage/gc", None, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(gc["removed"], 0);
    assert!(directory.join("shared.bin").exists());
}

#[tokio::test]
async fn model_profile_crud_and_duplicate() {
    let state = test_state().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/model-profiles",
        Some(serde_json::json!({"name": "custom", "display_name": "Custom", "mode": "automatic"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let id = created["id"].as_str().unwrap().to_owned();
    let (status, updated) = request(
        &state,
        "PUT",
        &format!("/api/v1/model-profiles/{id}"),
        Some(serde_json::json!({"name": "custom", "display_name": "Updated", "mode": "quality", "required_capabilities": ["reasoning"]})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["display_name"], "Updated");
    let (status, duplicate) = request(
        &state,
        "POST",
        &format!("/api/v1/model-profiles/{id}/duplicate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_ne!(duplicate["id"], id);
    let (status, _) = request(
        &state,
        "DELETE",
        &format!("/api/v1/model-profiles/{id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn profile_parameters_reach_the_http_provider_payload() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (capture_tx, mut capture_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let path = headers.lines().next().unwrap_or_default();
            if path.contains("/models") {
                let body = r#"{"data":[{"id":"http-model"}]}"#;
                let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes()).await;
            } else {
                let _ = capture_tx.send(String::from_utf8_lossy(&buffer[header_end..]).to_string());
                let body = r#"{"choices":[{"message":{"content":"http answer"},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":2}}"#;
                let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes()).await;
            }
        }
    });

    let state = test_state().await;
    let (status, provider) = request(
        &state,
        "POST",
        "/api/v1/providers",
        Some(serde_json::json!({
            "name": "HTTP deterministic",
            "kind": "ollama",
            "base_url": format!("http://{address}"),
            "default_model": "http-model",
            "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{provider}");
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let (status, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    let (status, profile) = request(
        &state,
        "POST",
        "/api/v1/model-profiles",
        Some(serde_json::json!({
            "name": "http-profile",
            "mode": "fixed",
            "provider_id": provider_id,
            "model": "http-model",
            "parameters": {"temperature": 0.35, "top_p": 0.82, "max_tokens": 1200, "frequency_penalty": 0.15, "presence_penalty": 0.25, "reasoning_effort": "low"}
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{profile}");
    let profile_id = profile["id"].as_str().unwrap().to_owned();
    let (status, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({"name": "HTTP agent", "role": "tester", "model_profile_id": profile_id, "tools": []})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{agent}");
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "hello"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["content"], "http answer");
    let body = capture_rx.recv().await.unwrap();
    let payload: Value = serde_json::from_str(&body).unwrap();
    assert!((payload["temperature"].as_f64().unwrap() - 0.35).abs() < 0.0001);
    assert!((payload["top_p"].as_f64().unwrap() - 0.82).abs() < 0.0001);
    assert_eq!(payload["max_tokens"], 1200);
    assert!((payload["frequency_penalty"].as_f64().unwrap() - 0.15).abs() < 0.0001);
    assert!((payload["presence_penalty"].as_f64().unwrap() - 0.25).abs() < 0.0001);
    assert_eq!(payload["reasoning_effort"], "low");
    let execution_id = result["execution_id"].as_str().unwrap();
    let (status, snapshot) = request(
        &state,
        "GET",
        &format!("/api/v1/executions/{execution_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let effective = &snapshot["model_snapshot"]["parameters"];
    assert!(
        (effective["temperature"].as_f64().unwrap() - payload["temperature"].as_f64().unwrap())
            .abs()
            < 0.0001
    );
    assert!(
        (effective["top_p"].as_f64().unwrap() - payload["top_p"].as_f64().unwrap()).abs() < 0.0001
    );
    assert_eq!(effective["max_tokens"], payload["max_tokens"]);

    let (status, override_agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Override agent",
            "role": "tester",
            "model_profile_id": profile_id,
            "tools": [],
            "parameters": {"temperature": 0.7, "top_p": 0.82, "max_tokens": 500, "frequency_penalty": 0.15, "presence_penalty": 0.25, "reasoning_effort": "low"},
            "parameter_overrides": ["temperature", "max_tokens"]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{override_agent}");
    let override_agent_id = override_agent["id"].as_str().unwrap().to_owned();
    let (status, overridden) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{override_agent_id}/run"),
        Some(serde_json::json!({"prompt": "hello"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{overridden}");
    let override_body = capture_rx.recv().await.unwrap();
    let override_payload: Value = serde_json::from_str(&override_body).unwrap();
    assert!((override_payload["temperature"].as_f64().unwrap() - 0.7).abs() < 0.0001);
    assert_eq!(override_payload["max_tokens"], 500);
    assert!((override_payload["top_p"].as_f64().unwrap() - 0.82).abs() < 0.0001);
    assert!((override_payload["frequency_penalty"].as_f64().unwrap() - 0.15).abs() < 0.0001);
    assert!((override_payload["presence_penalty"].as_f64().unwrap() - 0.25).abs() < 0.0001);
    assert_eq!(override_payload["reasoning_effort"], "low");
}

#[tokio::test]
async fn ecosystem_extension_lifecycle_and_capabilities() {
    let state = test_state().await;
    let manifest = serde_json::json!({
        "manifest_version": "1",
        "id": "com.example.research",
        "name": "Research",
        "version": "1.0.0",
        "type": "agent",
        "compatibility": {"vexelyn_min": "0.1.0"},
        "capabilities": ["agent.execution", "research.web"],
        "permissions": ["network.search"],
        "dependencies": []
    });
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(manifest.clone()),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(manifest),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, validated) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.research/validate",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{validated}");
    assert_eq!(validated["status"], "validated");
    let (status, active) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.research/activate",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{active}");
    assert_eq!(active["status"], "active");
    let (_, capabilities) =
        request(&state, "GET", "/api/v1/ecosystem/capabilities", None, true).await;
    assert!(capabilities["capabilities"]["agent.execution"].is_array());
    let providers = &capabilities["capabilities"]["agent.execution"];
    assert_eq!(providers[0]["verified"], false);
}

#[tokio::test]
async fn ecosystem_rejects_missing_dependency_and_invalid_manifest() {
    let state = test_state().await;
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({"id": "x", "name": "bad", "version": "1", "type": "agent"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({
            "manifest_version": "1", "id": "com.example.dependent", "name": "Dependent",
            "version": "1.0.0", "type": "tool",
            "dependencies": [{"id": "com.example.missing", "required": true}]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.dependent/activate",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn ecosystem_permission_is_granted_by_policy_and_revoked() {
    let state = test_state().await;
    let manifest = serde_json::json!({
        "manifest_version": "1", "id": "com.example.reader", "name": "Reader",
        "version": "1.0.0", "type": "tool", "capabilities": ["tool.files.read"],
        "permissions": ["files.read"]
    });
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(manifest),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, permission) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.reader/permissions/request",
        Some(serde_json::json!({"permission": "files.read", "scope": "workspace"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{permission}");
    assert_eq!(permission["status"], "granted");
    assert_eq!(permission["permission"]["status"], "granted");
    let permission_id = permission["permission"]["id"].as_str().unwrap().to_owned();
    let (status, revoked) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/permissions/{permission_id}/revoke"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(revoked["status"], "revoked");
}

#[tokio::test]
async fn ecosystem_permission_requires_persistent_approval_then_grants() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.approval_mode = vexelyn_domain::config::ApprovalMode::Strict;
    config.ui.open_browser = false;
    let state = build_state(config.clone()).await.unwrap();
    let manifest = serde_json::json!({
        "manifest_version": "1", "id": "com.example.writer", "name": "Writer",
        "version": "1.0.0", "type": "tool", "capabilities": ["tool.files.write"],
        "permissions": ["files.write"]
    });
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(manifest),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer/activate",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, requested) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer/permissions/request",
        Some(serde_json::json!({"permission": "files.write", "scope": "workspace"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{requested}");
    assert_eq!(requested["status"], "approval_required");
    let approval_id = requested["approval"]["id"].as_str().unwrap().to_owned();
    let (_, before) = request(
        &state,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.writer/permissions",
        None,
        true,
    )
    .await;
    assert!(before["permissions"].as_array().unwrap().is_empty());
    let (status, approved) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(
        approved["ecosystem_permission"]["permission"],
        "files.write"
    );
    let (_, after) = request(
        &state,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.writer/permissions",
        None,
        true,
    )
    .await;
    assert_eq!(after["permissions"][0]["status"], "granted");
    let permission_id = after["permissions"][0]["id"].as_str().unwrap().to_owned();
    let (status, revoked) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/permissions/{permission_id}/revoke"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(revoked["status"], "revoked");
    drop(state);
    let state = build_state(config).await.unwrap();
    let (_, after_rebuild) = request(
        &state,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.writer/permissions",
        None,
        true,
    )
    .await;
    assert_eq!(after_rebuild["permissions"][0]["status"], "revoked");
    let (status, rejected_request) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rejected_request}");
    let rejected_approval = rejected_request["approval"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{rejected_approval}/reject"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, after_reject) = request(
        &state,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.writer/permissions",
        None,
        true,
    )
    .await;
    assert!(
        after_reject["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|permission| permission["status"] != "granted")
    );
    let (status, reusable) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let approval_id = reusable["approval"]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert!(status.is_client_error(), "approval was reusable: {status}");
}

async fn spawn_tool_call_server(path: String, content: String) -> std::net::SocketAddr {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let path_line = headers.lines().next().unwrap_or_default();
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if path_line.contains("/models") {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") {
                r#"{"choices":[{"message":{"content":"tool completed"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                let arguments = serde_json::json!({"path": path, "content": content}).to_string();
                format!(
                    r#"{{"choices":[{{"message":{{"content":"","tool_calls":[{{"id":"call-1","type":"function","function":{{"name":"fs__write","arguments":{}}}}}]}},"finish_reason":"tool_calls"}}],"usage":{{"prompt_tokens":4,"completion_tokens":2}}}}"#,
                    serde_json::to_string(&arguments).unwrap()
                )
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", response.len(), response).as_bytes()).await;
        }
    });
    address
}

async fn ecosystem_runtime_state() -> (Arc<AppState>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.ui.open_browser = false;
    let state = build_state(config).await.unwrap();
    (state, dir)
}

#[tokio::test]
async fn ecosystem_runtime_executes_authorized_tool_and_blocks_unauthorized() {
    let (state, dir) = ecosystem_runtime_state().await;
    let target = dir.path().join("allowed.txt").to_string_lossy().to_string();
    let denied_target = dir.path().join("denied.txt").to_string_lossy().to_string();
    let address = spawn_tool_call_server(target.clone(), "written by agent".to_owned()).await;
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Tool HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let manifest = serde_json::json!({
        "manifest_version": "1", "id": "com.example.writer-tool", "name": "Writer Tool",
        "version": "1.0.0", "type": "tool", "capabilities": ["tool.files.write"],
        "permissions": ["files.write"]
    });
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(manifest.clone()),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/activate",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Authorized tool agent", "role": "tester", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["fs.write"],
            "ecosystem_extension_id": "com.example.writer-tool"
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, unverified) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write before verify"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unverified["status"], "failed", "{unverified}");
    assert!(!std::path::Path::new(&target).exists());
    let (status, verified) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/capabilities/tool.files.write/verify",
        Some(serde_json::json!({"tool": "fs.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    let (status, history) = request(
        &state,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/capabilities/tool.files.write/history",
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(history["history"][0]["state"], "verified", "{history}");
    let (status, agent_caps) = request(
        &state,
        "GET",
        &format!("/api/v1/agents/{agent_id}/capabilities"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        agent_caps["capabilities"][0]["verification_state"],
        "verified"
    );
    assert_eq!(agent_caps["capabilities"][0]["executable"], true);
    assert!(agent_caps["capabilities"][0]["policy_allowed"].is_boolean());
    assert!(agent_caps["capabilities"][0]["approval_required"].is_boolean());
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["status"], "completed", "{result}");
    assert_eq!(
        std::fs::read_to_string(&target).unwrap(),
        "written by agent"
    );
    sqlx::query("UPDATE ecosystem_extensions SET version = '1.0.1', data = json_set(data, '$.manifest.version', '1.0.1') WHERE id = 'com.example.writer-tool'")
        .execute(state.db.pool())
        .await
        .unwrap();
    std::fs::remove_file(&target).unwrap();
    let (status, invalidated) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write after version change"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(invalidated["status"], "failed", "{invalidated}");
    assert!(!std::path::Path::new(&target).exists());
    let (status, reverified) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/capabilities/tool.files.write/verify",
        Some(serde_json::json!({"tool": "fs.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reverified}");
    let (status, after_reverify) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write after re-verify"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after_reverify["status"], "completed", "{after_reverify}");
    sqlx::query("UPDATE ecosystem_capabilities SET expires_at = '2000-01-01T00:00:00Z' WHERE extension_id = 'com.example.writer-tool' AND capability = 'tool.files.write'")
        .execute(state.db.pool())
        .await
        .unwrap();
    std::fs::remove_file(&target).unwrap();
    let (status, expired) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write after expiry"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(expired["status"], "failed", "{expired}");
    assert!(!std::path::Path::new(&target).exists());
    let (_, permissions) = request(
        &state,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/permissions",
        None,
        true,
    )
    .await;
    let permission_id = permissions["permissions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/permissions/{permission_id}/revoke"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = std::fs::remove_file(&target);
    let (status, revoked_run) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write after revoke"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(revoked_run["status"], "failed", "{revoked_run}");
    assert!(!std::path::Path::new(&target).exists());
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer-tool/disable",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = std::fs::remove_file(&target);
    let (status, disabled_run) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write after disable"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(disabled_run["status"], "failed", "{disabled_run}");
    assert!(!std::path::Path::new(&target).exists());

    let target2 = denied_target.clone();
    let address2 = spawn_tool_call_server(target2, "must not exist".to_owned()).await;
    let (_, provider2) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Tool HTTP denied", "kind": "ollama", "base_url": format!("http://{address2}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider2_id = provider2["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider2_id}/test"),
        None,
        true,
    )
    .await;
    let manifest2 = serde_json::json!({
        "manifest_version": "1", "id": "com.example.writer-denied", "name": "Writer Denied",
        "version": "1.0.0", "type": "tool", "capabilities": ["tool.files.write"],
        "permissions": ["files.write"]
    });
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(manifest2),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.writer-denied/activate",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let (_, denied_agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Denied tool agent", "role": "tester", "provider_id": provider2_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["fs.write"],
            "ecosystem_extension_id": "com.example.writer-denied"
        })),
        true,
    )
    .await;
    let denied_id = denied_agent["id"].as_str().unwrap().to_owned();
    let (status, denied) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{denied_id}/run"),
        Some(serde_json::json!({"prompt": "write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(denied["status"], "failed", "{denied}");
    assert!(!std::path::Path::new(&denied_target).exists());
    let (_, audit) = request(&state, "GET", "/api/v1/audit?limit=200", None, true).await;
    assert!(
        audit["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| event["event_type"] == "permission.check_failed"),
        "{audit}"
    );
}

#[tokio::test]
async fn ecosystem_multi_workspace_isolation_prevents_cross_workspace_access() {
    use vexelyn_api::build_state_with_workspace;
    use vexelyn_store::Database;
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.ui.open_browser = false;
    let db = Database::connect(&config.storage.database_path)
        .await
        .unwrap();
    let workspace_a = db.create_workspace("Workspace A").await.unwrap();
    let workspace_b = db.create_workspace("Workspace B").await.unwrap();
    drop(db);
    let state_a = build_state_with_workspace(config.clone(), Some(workspace_a))
        .await
        .unwrap();
    let state_b = build_state_with_workspace(config, Some(workspace_b))
        .await
        .unwrap();
    for (state, id) in [
        (&state_a, "com.example.workspace-a"),
        (&state_b, "com.example.workspace-b"),
    ] {
        let (status, _) = request(
            state,
            "POST",
            "/api/v1/ecosystem/extensions",
            Some(serde_json::json!({
                "manifest_version": "1", "id": id, "name": id, "version": "1.0.0",
                "type": "tool", "capabilities": ["tool.files.write"], "permissions": ["files.write"]
            })),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let (status, _) = request(
            state,
            "POST",
            &format!("/api/v1/ecosystem/extensions/{id}/activate"),
            Some(serde_json::json!({})),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let (status, _) = request(
        &state_a,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.workspace-a/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state_b,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.workspace-a",
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = request(
        &state_b,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.workspace-a/permissions",
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = request(
        &state_b,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Cross agent", "role": "tester", "tools": [],
            "ecosystem_extension_id": "com.example.workspace-a"
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = request(
        &state_b,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.workspace-b/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, a_permissions) = request(
        &state_a,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.workspace-a/permissions",
        None,
        true,
    )
    .await;
    let a_permission_id = a_permissions["permissions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (status, _) = request(
        &state_a,
        "POST",
        &format!("/api/v1/ecosystem/permissions/{a_permission_id}/revoke"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, b_permissions) = request(
        &state_b,
        "GET",
        "/api/v1/ecosystem/extensions/com.example.workspace-b/permissions",
        None,
        true,
    )
    .await;
    assert_eq!(b_permissions["permissions"][0]["status"], "granted");
}

#[tokio::test]
async fn ecosystem_runtime_fails_closed_when_permission_storage_is_unavailable() {
    let (state, dir) = ecosystem_runtime_state().await;
    let target = dir
        .path()
        .join("fail-closed.txt")
        .to_string_lossy()
        .to_string();
    let address = spawn_tool_call_server(target.clone(), "must not be written".to_owned()).await;
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Fail closed provider", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let manifest = serde_json::json!({
        "manifest_version": "1", "id": "com.example.fail-closed", "name": "Fail Closed",
        "version": "1.0.0", "type": "tool", "capabilities": ["tool.files.write"],
        "permissions": ["files.write"]
    });
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(manifest),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.fail-closed/activate",
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.fail-closed/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    let (status, verified) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.fail-closed/capabilities/tool.files.write/verify",
        Some(serde_json::json!({"tool": "fs.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Fail closed agent", "role": "tester", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["fs.write"],
            "ecosystem_extension_id": "com.example.fail-closed"
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    // Corrupt the serialized permission row: the production repository must fail
    // to deserialize it and the runtime must refuse execution.
    sqlx::query("UPDATE ecosystem_permissions SET data = 'not-json' WHERE extension_id = 'com.example.fail-closed'")
        .execute(state.db.pool())
        .await
        .unwrap();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["status"], "failed", "{result}");
    assert!(!std::path::Path::new(&target).exists());
}

#[tokio::test]
async fn ecosystem_runtime_prevents_cross_workspace_extension_and_permission_use() {
    use vexelyn_api::build_state_with_workspace;
    use vexelyn_store::Database;
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.ui.open_browser = false;
    let db = Database::connect(&config.storage.database_path)
        .await
        .unwrap();
    let workspace_a = db.create_workspace("Runtime A").await.unwrap();
    let workspace_b = db.create_workspace("Runtime B").await.unwrap();
    drop(db);
    let state_a = build_state_with_workspace(config.clone(), Some(workspace_a))
        .await
        .unwrap();
    let state_b = build_state_with_workspace(config, Some(workspace_b))
        .await
        .unwrap();

    let target_a = dir
        .path()
        .join("runtime-a.txt")
        .to_string_lossy()
        .to_string();
    let target_b = dir
        .path()
        .join("runtime-b.txt")
        .to_string_lossy()
        .to_string();
    let address_a = spawn_tool_call_server(target_a.clone(), "workspace A".to_owned()).await;
    let address_b = spawn_tool_call_server(target_b.clone(), "workspace B".to_owned()).await;

    for (state, id, address) in [
        (&state_a, "com.example.runtime-a", address_a),
        (&state_b, "com.example.runtime-b", address_b),
    ] {
        let _ = request(
            state,
            "POST",
            "/api/v1/ecosystem/extensions",
            Some(serde_json::json!({
                "manifest_version": "1", "id": id, "name": id, "version": "1.0.0",
                "type": "tool", "capabilities": ["tool.files.write"], "permissions": ["files.write"]
            })),
            true,
        )
        .await;
        let _ = request(
            state,
            "POST",
            &format!("/api/v1/ecosystem/extensions/{id}/activate"),
            Some(serde_json::json!({})),
            true,
        )
        .await;
        let _ = request(state, "POST", "/api/v1/providers", Some(serde_json::json!({
            "name": format!("Provider {id}"), "kind": "ollama", "base_url": format!("http://{address}"),
            "default_model": "http-model",
            "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
        })), true).await;
    }
    let (status, _) = request(
        &state_a,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.runtime-a/permissions/request",
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, verified) = request(
        &state_a,
        "POST",
        "/api/v1/ecosystem/extensions/com.example.runtime-a/capabilities/tool.files.write/verify",
        Some(serde_json::json!({"tool": "fs.write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");

    let (_, providers_a) = request(&state_a, "GET", "/api/v1/providers", None, true).await;
    let provider_a = providers_a["providers"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (_, providers_b) = request(&state_b, "GET", "/api/v1/providers", None, true).await;
    let provider_b = providers_b["providers"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (_, agent_a) = request(
        &state_a,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Runtime A agent", "role": "tester", "provider_id": provider_a,
            "model": "http-model", "model_mode": "fixed", "tools": ["fs.write"],
            "ecosystem_extension_id": "com.example.runtime-a"
        })),
        true,
    )
    .await;
    let (_, agent_b) = request(
        &state_b,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Runtime B agent", "role": "tester", "provider_id": provider_b,
            "model": "http-model", "model_mode": "fixed", "tools": ["fs.write"],
            "ecosystem_extension_id": "com.example.runtime-b"
        })),
        true,
    )
    .await;
    let (status, result_a) = request(
        &state_a,
        "POST",
        &format!("/api/v1/agents/{}/run", agent_a["id"].as_str().unwrap()),
        Some(serde_json::json!({"prompt": "write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result_a["status"], "completed", "{result_a}");
    assert_eq!(std::fs::read_to_string(&target_a).unwrap(), "workspace A");
    let (status, result_b) = request(
        &state_b,
        "POST",
        &format!("/api/v1/agents/{}/run", agent_b["id"].as_str().unwrap()),
        Some(serde_json::json!({"prompt": "write"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result_b["status"], "failed", "{result_b}");
    assert!(!std::path::Path::new(&target_b).exists());
}

#[tokio::test]
async fn ecosystem_terminal_capability_uses_real_tool_probe() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let id = "com.example.terminal-probe";
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({
            "manifest_version": "1", "id": id, "name": "Terminal Probe", "version": "1.0.0",
            "type": "tool", "capabilities": ["tool.terminal.exec"], "permissions": ["terminal.exec"]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/activate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/permissions/request"),
        Some(serde_json::json!({"permission": "terminal.exec"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.terminal.exec/verify"),
        Some(serde_json::json!({"tool": "shell.exec"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["decision"]["verified"], true, "{verified}");
    assert_eq!(verified["decision"]["verification_state"], "verified");
    assert_eq!(verified["decision"]["reason"], "functional probe succeeded");
}

#[tokio::test]
async fn ecosystem_http_capability_uses_real_http_tool() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.allow_private_http = true;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();
    let id = "com.example.http-probe";
    let (status, _) = request(&state, "POST", "/api/v1/ecosystem/extensions", Some(serde_json::json!({
        "manifest_version": "1", "id": id, "name": "HTTP Probe", "version": "1.0.0",
        "type": "tool", "capabilities": ["tool.network.access"], "permissions": ["network.access"]
    })), true).await;
    assert_eq!(status, StatusCode::OK);
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/activate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/permissions/request"),
        Some(serde_json::json!({"permission": "network.access"})),
        true,
    )
    .await;
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.network.access/verify"),
        Some(serde_json::json!({"tool": "http.fetch"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["decision"]["verified"], true, "{verified}");
    assert_eq!(verified["decision"]["reason"], "functional probe succeeded");
}

#[tokio::test]
async fn filesystem_tool_blocks_traversal_and_symlink_escape() {
    let (state, dir) = ecosystem_runtime_state().await;
    let inside = dir.path().join("inside.txt");
    std::fs::write(&inside, "inside").unwrap();
    let outside = dir
        .path()
        .parent()
        .unwrap()
        .join(format!("vexelyn-outside-{}.txt", std::process::id()));
    std::fs::write(&outside, "must-not-leak").unwrap();
    let registry = state.tools.registry();
    let tool = registry.get("fs.read").unwrap();
    let traversal = tool
        .invoke(serde_json::json!({"path": "../vexelyn-outside.txt"}))
        .await
        .unwrap();
    assert!(matches!(
        traversal,
        vexelyn_domain::tool::ToolOutcome::Failure { .. }
    ));
    let link = dir.path().join("escape-link");
    let _ = std::fs::remove_file(&link);
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    let via_link = tool
        .invoke(serde_json::json!({"path": link.to_string_lossy()}))
        .await
        .unwrap();
    match via_link {
        vexelyn_domain::tool::ToolOutcome::Failure { .. } => {}
        vexelyn_domain::tool::ToolOutcome::Success { output, .. } => {
            assert!(!output.to_string().contains("must-not-leak"));
        }
    }
    let _ = std::fs::remove_file(&link);
    let victim = dir
        .path()
        .parent()
        .unwrap()
        .join(format!("vexelyn-victim-{}.txt", std::process::id()));
    std::fs::write(&victim, "keep").unwrap();
    let delete_link = dir.path().join("delete-link");
    let _ = std::fs::remove_file(&delete_link);
    std::os::unix::fs::symlink(&victim, &delete_link).unwrap();
    let delete_tool = registry.get("fs.delete").unwrap();
    let deleted = delete_tool
        .invoke(serde_json::json!({"path": delete_link.to_string_lossy()}))
        .await
        .unwrap();
    assert!(matches!(
        deleted,
        vexelyn_domain::tool::ToolOutcome::Failure { .. }
    ));
    assert!(
        victim.exists(),
        "fs.delete followed the symlink outside the root"
    );
    let _ = std::fs::remove_file(&victim);
    let _ = std::fs::remove_file(&outside);
}

#[tokio::test]
async fn concurrent_terminal_verifications_are_serialized_safely() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let id = "com.example.concurrent-probe";
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({
            "manifest_version": "1", "id": id, "name": "Concurrent Probe", "version": "1.0.0",
            "type": "tool", "capabilities": ["tool.terminal.exec"], "permissions": ["terminal.exec"]
        })),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/activate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/permissions/request"),
        Some(serde_json::json!({"permission": "terminal.exec"})),
        true,
    )
    .await;
    let path = format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.terminal.exec/verify");
    let first = request(
        &state,
        "POST",
        &path,
        Some(serde_json::json!({"tool": "shell.exec"})),
        true,
    );
    let second = request(
        &state,
        "POST",
        &path,
        Some(serde_json::json!({"tool": "shell.exec"})),
        true,
    );
    let ((status_a, body_a), (status_b, body_b)) = tokio::join!(first, second);
    assert_eq!(status_a, StatusCode::OK, "{body_a}");
    assert_eq!(status_b, StatusCode::OK, "{body_b}");
    assert_eq!(body_a["decision"]["verified"], true);
    assert_eq!(body_b["decision"]["verified"], true);
    let (_, history) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.terminal.exec/history"),
        None,
        true,
    )
    .await;
    assert!(history["history"].as_array().unwrap().len() >= 2);
}

async fn spawn_gated_tool_call_server(
    path: String,
    content: String,
    started: tokio::sync::oneshot::Sender<()>,
    release: tokio::sync::oneshot::Receiver<()>,
) -> std::net::SocketAddr {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut started = Some(started);
        let mut release = Some(release);
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if body.contains("\"role\":\"tool\"") {
                r#"{"choices":[{"message":{"content":"tool completed"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                if let Some(tx) = started.take() {
                    let _ = tx.send(());
                }
                if let Some(rx) = release.take() {
                    let _ = rx.await;
                }
                let arguments = serde_json::json!({"path": path, "content": content}).to_string();
                format!(
                    r#"{{"choices":[{{"message":{{"content":"","tool_calls":[{{"id":"call-1","type":"function","function":{{"name":"fs__write","arguments":{}}}}}]}},"finish_reason":"tool_calls"}}],"usage":{{"prompt_tokens":4,"completion_tokens":2}}}}"#,
                    serde_json::to_string(&arguments).unwrap()
                )
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", response.len(), response).as_bytes()).await;
        }
    });
    address
}

#[tokio::test]
async fn permission_revoked_during_execution_blocks_next_tool_call() {
    let (state, dir) = ecosystem_runtime_state().await;
    let target = dir
        .path()
        .join("revoked-during-run.txt")
        .to_string_lossy()
        .to_string();
    let (started_tx, started_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = tokio::sync::oneshot::channel();
    let address = spawn_gated_tool_call_server(
        target.clone(),
        "must not write".to_owned(),
        started_tx,
        release_rx,
    )
    .await;
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Gated", "kind": "ollama", "base_url": format!("http://{address}"), "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let id = "com.example.gated";
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({
            "manifest_version": "1", "id": id, "name": "Gated", "version": "1.0.0", "type": "tool",
            "capabilities": ["tool.files.write"], "permissions": ["files.write"]
        })),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/activate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/permissions/request"),
        Some(serde_json::json!({"permission": "files.write"})),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.files.write/verify"),
        Some(serde_json::json!({"tool": "fs.write"})),
        true,
    )
    .await;
    let (_, agent) = request(&state, "POST", "/api/v1/agents", Some(serde_json::json!({
        "name": "Gated agent", "role": "tester", "provider_id": provider_id, "model": "http-model",
        "model_mode": "fixed", "tools": ["fs.write"], "ecosystem_extension_id": id
    })), true).await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, permissions) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/extensions/{id}/permissions"),
        None,
        true,
    )
    .await;
    let permission_id = permissions["permissions"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let run = tokio::spawn({
        let state = state.clone();
        let agent_id = agent_id.clone();
        async move {
            request(
                &state,
                "POST",
                &format!("/api/v1/agents/{agent_id}/run"),
                Some(serde_json::json!({"prompt": "write"})),
                true,
            )
            .await
        }
    });
    started_rx.await.unwrap();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/permissions/{permission_id}/revoke"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let _ = release_tx.send(());
    let (status, result) = run.await.unwrap();
    assert_eq!(status, StatusCode::OK);
    assert_eq!(result["status"], "failed", "{result}");
    assert!(!std::path::Path::new(&target).exists());
}

#[tokio::test]
async fn git_capability_uses_real_git_tool() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let id = "com.example.git-probe";
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({
            "manifest_version": "1", "id": id, "name": "Git Probe", "version": "1.0.0",
            "type": "tool", "capabilities": ["tool.git.read"], "permissions": ["git.read"]
        })),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/activate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.git.read/verify"),
        Some(serde_json::json!({"tool": "git.status"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["decision"]["verified"], true, "{verified}");
}

#[tokio::test]
async fn git_write_capability_uses_real_git_tools() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let id = "com.example.git-write-probe";
    let _ = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({
            "manifest_version": "1", "id": id, "name": "Git Write Probe", "version": "1.0.0",
            "type": "tool", "capabilities": ["tool.git.write"], "permissions": ["git.write"]
        })),
        true,
    )
    .await;
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/activate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.git.write/verify"),
        Some(serde_json::json!({"tool": "git.add"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["decision"]["verified"], true, "{verified}");
}

#[tokio::test]
async fn mcp_and_connector_capabilities_expose_non_certified_states() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let (status, server) = request(
        &state,
        "POST",
        "/api/v1/mcp/servers",
        Some(serde_json::json!({
            "name": "Probe MCP", "transport": "stdio", "command": "true"
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let server_id = server["server"]["id"].as_str().unwrap().to_owned();
    let (status, mcp) = request(
        &state,
        "GET",
        &format!("/api/v1/mcp/servers/{server_id}/capabilities"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mcp["connected"], false);

    let (status, connector) = request(
        &state,
        "POST",
        "/api/v1/connectors",
        Some(serde_json::json!({
            "name": "Probe connector", "kind": "generic_http", "base_url": "http://127.0.0.1:9"
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{connector}");
    let connector_id = connector["connector"]["id"].as_str().unwrap().to_owned();
    let (status, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{connector_id}/capabilities"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{caps}");
    assert_eq!(caps["capabilities"][0]["executable"], false);
    assert_eq!(caps["capabilities"][0]["state"], "requires_user_action");
}

#[tokio::test]
async fn mcp_call_requires_and_consumes_approval() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let (state, _dir) = ecosystem_runtime_state().await;
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_mcp.py")
        .to_string_lossy()
        .to_string();
    let (status, server) = request(
        &state,
        "POST",
        "/api/v1/mcp/servers",
        Some(serde_json::json!({
            "name": "Approval MCP", "transport": "stdio", "command": "python3", "args": [fixture]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let server_id = server["server"]["id"].as_str().unwrap().to_owned();
    assert!(state.tools.registry().get("mcp.call").is_some());
    let (status, connected) = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{server_id}/connect"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{connected}");
    let (status, blocked) = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{server_id}/call"),
        Some(serde_json::json!({"tool": "echo", "arguments": {"text": "bonjour"}})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{blocked}");
    let (_, pending) = request(
        &state,
        "GET",
        "/api/v1/approvals?status=pending",
        None,
        true,
    )
    .await;
    let approval_id = pending["approvals"][0]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, approved) = request(&state, "POST", &format!("/api/v1/mcp/servers/{server_id}/call"), Some(serde_json::json!({"tool": "echo", "arguments": {"text": "bonjour"}, "approval_id": approval_id})), true).await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["result"]["content"][0]["text"], "bonjour");
}

#[tokio::test]
async fn connector_request_requires_and_consumes_approval() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = [0u8; 2048];
            let _ = socket.read(&mut buffer).await;
            let body = r#"{"ok":true}"#;
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes()).await;
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.allow_private_http = true;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();
    let (status, connector) = request(&state, "POST", "/api/v1/connectors", Some(serde_json::json!({
        "name": "Local connector", "kind": "generic_http", "base_url": format!("http://{address}")
    })), true).await;
    assert_eq!(status, StatusCode::OK, "{connector}");
    let id = connector["connector"]["id"].as_str().unwrap().to_owned();
    let (status, blocked) = request(
        &state,
        "POST",
        &format!("/api/v1/connectors/{id}/request"),
        Some(serde_json::json!({"method": "GET", "path": "/probe"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{blocked}");
    let (_, pending) = request(
        &state,
        "GET",
        "/api/v1/approvals?status=pending",
        None,
        true,
    )
    .await;
    let approval_id = pending["approvals"][0]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, approved) = request(
        &state,
        "POST",
        &format!("/api/v1/connectors/{id}/request"),
        Some(serde_json::json!({"method": "GET", "path": "/probe", "approval_id": approval_id})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    let verify = format!("/api/v1/connectors/{id}/capabilities/verify");
    let (status, _) = request(
        &state,
        "POST",
        &verify,
        Some(serde_json::json!({"method": "GET", "path": "/probe"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, pending) = request(
        &state,
        "GET",
        "/api/v1/approvals?status=pending",
        None,
        true,
    )
    .await;
    let approval_id = pending["approvals"][0]["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let (status, proof) = request(
        &state,
        "POST",
        &verify,
        Some(serde_json::json!({"method": "GET", "path": "/probe", "approval_id": approval_id})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{proof}");
    assert_eq!(proof["verified"], true);
    let (_, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{id}/capabilities"),
        None,
        true,
    )
    .await;
    assert_eq!(caps["capabilities"][0]["verified"], true, "{caps}");
    assert_eq!(caps["capabilities"][0]["state"], "verified");
}

#[tokio::test]
async fn mcp_capabilities_expose_schema_fingerprint() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let (state, _dir) = ecosystem_runtime_state().await;
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_mcp.py")
        .to_string_lossy()
        .to_string();
    let (_, server) = request(
        &state,
        "POST",
        "/api/v1/mcp/servers",
        Some(serde_json::json!({
            "name": "Fingerprint MCP", "transport": "stdio", "command": "python3", "args": [fixture]
        })),
        true,
    )
    .await;
    let id = server["server"]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{id}/connect"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/mcp/servers/{id}/capabilities"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tools = caps["capabilities"].as_array().unwrap();
    assert!(!tools.is_empty());
    assert_eq!(tools[0]["schema_fingerprint"].as_str().unwrap().len(), 64);
    assert_eq!(tools[0]["verified"], false);
    assert_eq!(tools[0]["executable"], false);
}

#[tokio::test]
async fn mcp_reconnect_detects_schema_change() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let (state, _dir) = ecosystem_runtime_state().await;
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_mcp.py")
        .to_string_lossy()
        .to_string();
    let (_, server) = request(
        &state,
        "POST",
        "/api/v1/mcp/servers",
        Some(serde_json::json!({
            "name": "Schema MCP", "transport": "stdio", "command": "python3", "args": [fixture]
        })),
        true,
    )
    .await;
    let id = server["server"]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{id}/connect"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{id}/disconnect"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    sqlx::query("UPDATE mcp_servers SET data = json_set(data, '$.tools', json('[{\"name\":\"echo\",\"description\":\"old\",\"input_schema\":{\"type\":\"object\"}}]')) WHERE id = ?")
        .bind(&id)
        .execute(state.db.pool())
        .await
        .unwrap();
    let (status, connected) = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{id}/connect"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{connected}");
    assert!(
        connected["server"]["last_error"]
            .as_str()
            .unwrap_or_default()
            .contains("schema changed"),
        "{connected}"
    );
}

#[tokio::test]
async fn mcp_tool_verification_records_functional_proof() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let (state, _dir) = ecosystem_runtime_state().await;
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_mcp.py")
        .to_string_lossy()
        .to_string();
    let (_, server) = request(
        &state,
        "POST",
        "/api/v1/mcp/servers",
        Some(serde_json::json!({
            "name": "Verify MCP", "transport": "stdio", "command": "python3", "args": [fixture]
        })),
        true,
    )
    .await;
    let id = server["server"]["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/mcp/servers/{id}/connect"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let gateway = state.tools.registry().get("mcp.call").unwrap();
    let unverified = gateway
        .invoke(serde_json::json!({"server": id, "tool": "echo", "arguments": {"text": "probe"}}))
        .await
        .unwrap();
    assert!(matches!(
        unverified,
        vexelyn_domain::tool::ToolOutcome::Failure { .. }
    ));
    let verify = format!("/api/v1/mcp/servers/{id}/capabilities/echo/verify");
    let (status, blocked) = request(
        &state,
        "POST",
        &verify,
        Some(serde_json::json!({"arguments": {"text": "probe"}})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{blocked}");
    let (_, pending) = request(
        &state,
        "GET",
        "/api/v1/approvals?status=pending",
        None,
        true,
    )
    .await;
    let approval_id = pending["approvals"][0]["id"].as_str().unwrap().to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, verified) = request(
        &state,
        "POST",
        &verify,
        Some(serde_json::json!({"arguments": {"text": "probe"}, "approval_id": approval_id})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["verified"], true);
    let (_, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/mcp/servers/{id}/capabilities"),
        None,
        true,
    )
    .await;
    let echo = caps["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cap| cap["tool"] == "echo")
        .unwrap();
    assert_eq!(echo["verified"], true);
    assert_eq!(echo["state"], "verified");
    assert_eq!(echo["executable"], false);
    sqlx::query("UPDATE ecosystem_capability_history SET expires_at = '2000-01-01T00:00:00Z' WHERE capability = ?")
        .bind(format!("mcp.{id}.echo"))
        .execute(state.db.pool())
        .await
        .unwrap();
    let (_, expired) = request(
        &state,
        "GET",
        &format!("/api/v1/mcp/servers/{id}/capabilities"),
        None,
        true,
    )
    .await;
    let echo = expired["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cap| cap["tool"] == "echo")
        .unwrap();
    assert_eq!(echo["verified"], false);
    assert_eq!(echo["state"], "expired");
    let expired = gateway
        .invoke(serde_json::json!({"server": id, "tool": "echo", "arguments": {"text": "probe"}}))
        .await
        .unwrap();
    assert!(matches!(
        expired,
        vexelyn_domain::tool::ToolOutcome::Failure { .. }
    ));
}

#[tokio::test]
async fn mcp_gateway_capability_is_certified_for_extensions() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let id = "com.example.mcp-gateway";
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/extensions",
        Some(serde_json::json!({
            "manifest_version": "1", "id": id, "name": "MCP Gateway", "version": "1.0.0",
            "type": "tool", "capabilities": ["tool.mcp.execute"], "permissions": ["tool.use"]
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/activate"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/extensions/{id}/capabilities/tool.mcp.execute/verify"),
        Some(serde_json::json!({"tool": "mcp.call"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["decision"]["verified"], true);
    assert_eq!(verified["decision"]["verification_state"], "verified");
}

#[tokio::test]
async fn real_chromium_renders_capability_api_response() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();
    let token = state.token.clone();
    let page = format!(
        r#"<!doctype html><body>WAIT<script>
fetch('/api/v1/ecosystem/extensions',{{headers:{{Authorization:'Bearer {token}'}}}})
 .then(r=>r.json()).then(d=>{{document.body.textContent='OK:'+d.extensions.length}})
 .catch(e=>{{document.body.textContent='ERR:'+e}});
</script></body>"#
    );
    let app = vexelyn_api::router(state).route(
        "/e2e",
        axum::routing::get(move || {
            let page = page.clone();
            async move { axum::response::Html(page) }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let dom_path = dir.path().join("dom.html");
    let stdout = std::fs::File::create(&dom_path).unwrap();
    let mut child = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--virtual-time-budget=10000",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            "--dump-dom",
            &format!("http://{address}/e2e"),
        ])
        .stdout(stdout)
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(20), child.wait()).await;
    let _ = child.kill().await;
    let dom = std::fs::read_to_string(&dom_path).unwrap_or_default();
    assert!(
        dom.contains("OK:0"),
        "browser did not render API result: {dom}"
    );
}

#[tokio::test]
async fn studio_assets_render_in_headless_chromium() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("python3")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let mut server = std::process::Command::new("python3")
        .args([
            "-m",
            "http.server",
            &port.to_string(),
            "--bind",
            "127.0.0.1",
        ])
        .current_dir(&web)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let dir = tempfile::tempdir().unwrap();
    let dom_path = dir.path().join("studio.html");
    let stdout = std::fs::File::create(&dom_path).unwrap();
    let mut child = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            "--virtual-time-budget=10000",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            "--dump-dom",
            &format!("http://127.0.0.1:{port}/"),
        ])
        .stdout(stdout)
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let _ = tokio::time::timeout(std::time::Duration::from_secs(20), child.wait()).await;
    let _ = child.kill().await;
    let _ = server.kill();
    let _ = server.wait();
    let dom = std::fs::read_to_string(&dom_path).unwrap_or_default();
    assert!(dom.contains("VEXELYN"), "Studio did not render: {dom}");
}

#[tokio::test]
async fn studio_root_serves_vexelyn_html() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let app = vexelyn_api::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let response = reqwest::get(format!("http://{address}/")).await.unwrap();
    assert_eq!(response.status(), reqwest::StatusCode::OK);
    let body = response.text().await.unwrap();
    assert!(body.contains("VEXELYN"));
}

#[tokio::test]
async fn studio_capabilities_verify_click_via_chromium_cdp() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.require_auth = false;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();
    let app = vexelyn_api::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools endpoint did not start"
    );
    let client = reqwest::Client::new();
    let extension = serde_json::json!({
        "manifest_version": "1", "id": "com.example.ui-verify", "name": "UI Verify",
        "version": "1.0.0", "type": "tool", "capabilities": ["tool.files.write"],
        "permissions": ["files.write"]
    });
    let _ = client
        .post(format!("http://{address}/api/v1/ecosystem/extensions"))
        .json(&extension)
        .send()
        .await
        .unwrap();
    let _ = client
        .post(format!(
            "http://{address}/api/v1/ecosystem/extensions/com.example.ui-verify/activate"
        ))
        .json(&serde_json::json!({}))
        .send()
        .await
        .unwrap();
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/test/studio_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CDP_STUDIO_OK"));
}

#[tokio::test]
async fn terminal_supports_pty_unicode_ansi_resize_and_cleanup() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.require_auth = false;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();
    let app = vexelyn_api::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools endpoint did not start"
    );
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/test/terminal_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "terminal CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CDP_TERMINAL_OK"));
}

#[tokio::test]
async fn studio_chat_modes_render_via_chromium_cdp() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.require_auth = false;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();
    let app = vexelyn_api::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools endpoint did not start"
    );
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/test/chat_modes_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "chat CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CDP_CHAT_MODES_OK"));
}

#[tokio::test]
async fn chat_web_search_end_to_end_persists_sources() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let request_line = headers.lines().next().unwrap_or_default().to_owned();
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if request_line.contains("/models") {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if request_line.contains("/search") {
                r#"{"results":[{"title":"VEXELYN docs","url":"https://example.com/vexelyn","content":"VEXELYN is a local agent workspace."}]}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") {
                r#"{"choices":[{"message":{"content":"found answer"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"web__search","arguments":"{\"query\":\"vexelyn\"}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", response.len(), response).as_bytes()).await;
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.allow_private_http = true;
    config.security.require_auth = false;
    config.ui.open_browser = false;
    config.web.searxng_url = Some(format!("http://{address}"));
    let state = build_state(config).await.unwrap();
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Search HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Search agent", "role": "researcher", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["web.search"]
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "search vexelyn", "mode": "web"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["status"], "completed", "{result}");
    assert_eq!(result["content"], "found answer");
    let conversation_id = result["conversation_id"].as_str().unwrap();
    let (_, messages) = request(
        &state,
        "GET",
        &format!("/api/v1/conversations/{conversation_id}/messages"),
        None,
        true,
    )
    .await;
    let assistant = messages["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["role"] == "assistant")
        .unwrap();
    assert_eq!(
        assistant["metadata"]["sources"][0]["url"],
        "https://example.com/vexelyn"
    );
}

#[tokio::test]
async fn deep_research_end_to_end_persists_report_and_plan() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let request_line = headers.lines().next().unwrap_or_default().to_owned();
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let (content_type, response) = if request_line.contains("/models") {
                (
                    "application/json",
                    r#"{"data":[{"id":"http-model"}]}"#.to_owned(),
                )
            } else if request_line.contains("/search") {
                (
                    "application/json",
                    format!(
                        r#"{{"results":[{{"title":"Research page","url":"http://{address}/page","content":"Evidence snippet"}}]}}"#
                    ),
                )
            } else if request_line.contains("/page") {
                ("text/html", "<html><title>Research page</title><body>Evidence body for deep research.</body></html>".to_owned())
            } else if body.contains("\"role\":\"tool\"") {
                ("application/json", r#"{"choices":[{"message":{"content":"research report"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned())
            } else {
                ("application/json", r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"research__gather","arguments":"{\"queries\":[\"vexelyn research\"],\"open_pages\":1}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned())
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.allow_private_http = true;
    config.security.require_auth = false;
    config.ui.open_browser = false;
    config.web.searxng_url = Some(format!("http://{address}"));
    let state = build_state(config).await.unwrap();
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Research HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Research agent", "role": "researcher", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["research.gather"]
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "deep research vexelyn", "mode": "research"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["status"], "completed", "{result}");
    assert_eq!(result["content"], "research report");
    let execution_id = result["execution_id"].as_str().unwrap();
    let (status, task) = request(
        &state,
        "GET",
        &format!("/api/v1/research/{execution_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{task}");
    assert_eq!(task["report"], "research report");
    assert_eq!(task["queries"][0], "vexelyn research");
    assert_eq!(task["sources"][0]["url"], format!("http://{address}/page"));
}

#[tokio::test]
async fn media_capabilities_report_explicit_unsupported_states() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let (status, body) = request(&state, "GET", "/api/v1/media/capabilities", None, true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["audio_transcription"]["available"], false);
    assert_eq!(body["image_generation"]["available"], false);
    assert!(body["audio_transcription"]["reason"].as_str().is_some());
}

#[tokio::test]
async fn studio_chat_renders_persisted_sources_via_chromium_cdp() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let (state, dir) = ecosystem_runtime_state().await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Source UI agent", "role": "tester", "tools": []
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, conversation) = request(
        &state,
        "POST",
        "/api/v1/conversations",
        Some(serde_json::json!({
            "agent_id": agent_id, "title": "Sources"
        })),
        true,
    )
    .await;
    let conversation_id = conversation["id"].as_str().unwrap().to_owned();
    let stored = state
        .db
        .get_conversation(&ConversationId::from(conversation_id.clone()))
        .await
        .unwrap();
    let branch_id = stored.active_branch_id.clone();
    let message = ConversationMessage {
        id: MessageId::new(),
        conversation_id: ConversationId::from(conversation_id.clone()),
        role: MessageRole::Assistant,
        content: "Answer with a citation.".to_owned(),
        metadata: serde_json::json!({
            "sources": [{"title": "Source title", "url": "https://example.com/source", "snippet": "Source snippet"}]
        }),
        branch_id,
        parent_message_id: None,
        version_of_message_id: None,
        created_at: chrono::Utc::now(),
    };
    state.db.insert_message(&message).await.unwrap();
    let app = vexelyn_api::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools endpoint did not start"
    );
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web/test/chat_sources_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .arg(conversation_id)
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "sources CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CDP_SOURCES_OK"));
}

#[tokio::test]
async fn mission_planner_executes_dependency_graph_end_to_end() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if headers
                .lines()
                .next()
                .unwrap_or_default()
                .contains("/models")
            {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if body.contains("mission orchestrator") {
                r#"{"choices":[{"message":{"content":"{\"rationale\":\"two dependent tasks\",\"tasks\":[{\"title\":\"Gather\",\"description\":\"collect evidence\",\"agent_index\":0,\"depends_on\":[],\"expected_output\":\"evidence\",\"idempotent\":true,\"priority\":\"normal\"},{\"title\":\"Synthesize\",\"description\":\"use the evidence\",\"agent_index\":0,\"depends_on\":[0],\"expected_output\":\"report\",\"idempotent\":true,\"priority\":\"normal\"}]}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"task output"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, _dir) = ecosystem_runtime_state().await;
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Mission HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": true, "tool_calling": true, "vision": true, "structured_output": true, "embeddings": true, "json_mode": true, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Mission worker", "role": "worker", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": []
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(serde_json::json!({
            "title": "Dependent mission", "objective": "gather then synthesize",
            "mode": "balanced", "agent_ids": [agent_id], "plan": true
        })),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    let tasks = created["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[1]["dependencies"][0], tasks[0]["id"]);
    assert_eq!(tasks[0]["model"], "http-model");
    let (status, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["status"], "completed", "{started}");
    let (_, inspected) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(inspected["mission"]["status"], "completed", "{inspected}");
    assert!(
        inspected["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|task| task["status"] == "completed")
    );
    assert_eq!(inspected["executions"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn studio_mission_graph_renders_via_chromium_cdp() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let (state, dir) = ecosystem_runtime_state().await;
    let mission = vexelyn_domain::mission::Mission::new(
        state.workspace.id.clone(),
        "Studio mission",
        "prove the task graph",
        vexelyn_domain::mission::MissionMode::Balanced,
    );
    state.db.upsert_mission(&mission).await.unwrap();
    let now = chrono::Utc::now();
    let first = vexelyn_domain::mission::Task {
        id: vexelyn_domain::ids::TaskId::new(),
        mission_id: mission.id.clone(),
        workspace_id: state.workspace.id.clone(),
        parent_id: None,
        agent_id: None,
        title: "Gather evidence".to_owned(),
        description: "collect".to_owned(),
        required_capabilities: Vec::new(),
        model: None,
        permissions: Vec::new(),
        budget_used_usd: 0.0,
        status: vexelyn_domain::mission::TaskStatus::Completed,
        priority: vexelyn_domain::mission::TaskPriority::Normal,
        dependencies: Vec::new(),
        inputs: serde_json::Value::Null,
        expected_output: "evidence".to_owned(),
        output: None,
        attempts: 1,
        max_attempts: 2,
        idempotent: true,
        timeout_seconds: 60,
        created_at: now,
        started_at: None,
        completed_at: Some(now),
        error: None,
    };
    let second = vexelyn_domain::mission::Task {
        id: vexelyn_domain::ids::TaskId::new(),
        mission_id: mission.id.clone(),
        workspace_id: state.workspace.id.clone(),
        parent_id: None,
        agent_id: None,
        title: "Synthesize".to_owned(),
        description: "report".to_owned(),
        required_capabilities: Vec::new(),
        model: None,
        permissions: Vec::new(),
        budget_used_usd: 0.0,
        status: vexelyn_domain::mission::TaskStatus::Pending,
        priority: vexelyn_domain::mission::TaskPriority::Normal,
        dependencies: vec![first.id.clone()],
        inputs: serde_json::Value::Null,
        expected_output: "report".to_owned(),
        output: None,
        attempts: 0,
        max_attempts: 2,
        idempotent: true,
        timeout_seconds: 60,
        created_at: now,
        started_at: None,
        completed_at: None,
        error: None,
    };
    state
        .db
        .replace_tasks(&mission.id, &[first, second])
        .await
        .unwrap();
    let app = vexelyn_api::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools endpoint did not start"
    );
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/test/mission_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .arg(mission.id.to_string())
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "mission CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CDP_MISSION_OK"));
}

#[tokio::test]
async fn mission_waits_for_approval_and_resumes_after_approval() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if headers
                .lines()
                .next()
                .unwrap_or_default()
                .contains("/models")
            {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if body.contains("mission orchestrator") {
                r#"{"choices":[{"message":{"content":"{\"rationale\":\"one approved task\",\"tasks\":[{\"title\":\"Write approval marker\",\"description\":\"touch a file\",\"agent_index\":0,\"depends_on\":[],\"expected_output\":\"marker\",\"idempotent\":false,\"priority\":\"high\"}]}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") {
                r#"{"choices":[{"message":{"content":"approval task done"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"shell__exec","arguments":"{\"program\":\"/usr/bin/touch\",\"args\":[\"approved.txt\"]}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, dir) = ecosystem_runtime_state().await;
    let now = chrono::Utc::now();
    let policy = vexelyn_domain::policy::PolicyRule {
        id: vexelyn_domain::ids::PolicyId::from("policy-test-shell-approval"),
        workspace_id: state.workspace.id.clone(),
        name: "Approve shell".to_owned(),
        description: "test".to_owned(),
        priority: 50_000,
        enabled: true,
        effect: vexelyn_domain::policy::PolicyEffect::RequireApproval,
        risk_at_or_above: vexelyn_domain::policy::RiskLevel::Execute,
        tools: vec!["shell.exec".to_owned()],
        agents: Vec::new(),
        targets: Vec::new(),
        conditions: serde_json::Value::Null,
        builtin: false,
        expires_at: None,
        created_at: now,
        updated_at: now,
    };
    state.db.upsert_policy(&policy).await.unwrap();
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Approval HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": true, "structured_output": true, "embeddings": true, "json_mode": true, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Approval worker", "role": "worker", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["shell.exec"]
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, created) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(serde_json::json!({
            "title": "Approval mission", "objective": "touch after approval",
            "mode": "balanced", "agent_ids": [agent_id], "plan": true
        })),
        true,
    )
    .await;
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    let (status, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["status"], "waiting_approval", "{started}");
    let approval_id = started["approval_id"].as_str().unwrap().to_owned();
    assert!(!dir.path().join("approved.txt").exists());
    let (status, approved) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert!(dir.path().join("approved.txt").exists(), "{approved}");
    let (_, inspected) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(inspected["mission"]["status"], "completed", "{inspected}");
    assert!(
        inspected["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|task| task["status"] == "completed")
    );
}

#[tokio::test]
async fn mission_uses_web_and_documents_then_reports() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let request_line = headers.lines().next().unwrap_or_default().to_owned();
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if request_line.contains("/models") {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if request_line.contains("/search") {
                format!(
                    r#"{{"results":[{{"title":"Best practice","url":"http://{address}/page","content":"Use checked boundaries"}}]}}"#
                )
            } else if request_line.contains("/page") {
                "<html><title>Best practice</title><body>Use checked boundaries and tests.</body></html>".to_owned()
            } else if body.contains("mission orchestrator") {
                r#"{"choices":[{"message":{"content":"{\"rationale\":\"research then analyze\",\"tasks\":[{\"title\":\"Research\",\"description\":\"search web\",\"agent_index\":0,\"depends_on\":[],\"expected_output\":\"evidence\",\"idempotent\":true,\"priority\":\"normal\"},{\"title\":\"Analyze\",\"description\":\"search documents\",\"agent_index\":0,\"depends_on\":[0],\"expected_output\":\"report\",\"idempotent\":true,\"priority\":\"normal\"}]}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") && body.contains("Your task: Research") {
                r#"{"choices":[{"message":{"content":"research evidence"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") && body.contains("Your task: Analyze") {
                r#"{"choices":[{"message":{"content":"analysis report"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("Your task: Research") {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"web__search","arguments":"{\"query\":\"checked boundaries\"}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"documents__search","arguments":"{\"path\":\".\",\"query\":\"evidence\"}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, dir) = ecosystem_runtime_state().await;
    std::fs::write(
        dir.path().join("notes.md"),
        "VEXELYN evidence and checked boundaries.",
    )
    .unwrap();
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Central HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": true, "structured_output": true, "embeddings": true, "json_mode": true, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(&state, "POST", "/api/v1/agents", Some(serde_json::json!({
        "name": "Central worker", "role": "researcher", "provider_id": provider_id,
        "model": "http-model", "model_mode": "fixed", "tools": ["web.search", "documents.search"]
    })), true).await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, created) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(serde_json::json!({
            "title": "Central mission", "objective": "research and analyze evidence",
            "mode": "balanced", "agent_ids": [agent_id], "plan": true,
            "metadata": {"test": "web-documents"}
        })),
        true,
    )
    .await;
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    let (status, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert_eq!(started["status"], "completed", "{started}");
    let outputs = started["report"]["outputs"].as_array().unwrap();
    assert_eq!(outputs[0]["output"]["content"], "research evidence");
    assert_eq!(outputs[1]["output"]["content"], "analysis report");
    let (_, inspected) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(inspected["executions"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn mission_recovery_refuses_to_replay_interrupted_task() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let mut mission = vexelyn_domain::mission::Mission::new(
        state.workspace.id.clone(),
        "Interrupted mission",
        "must not replay",
        vexelyn_domain::mission::MissionMode::Balanced,
    );
    mission.status = vexelyn_domain::mission::MissionStatus::Running;
    state.db.upsert_mission(&mission).await.unwrap();
    let execution_id = vexelyn_domain::ids::ExecutionId::new();
    let task = vexelyn_domain::mission::Task {
        id: vexelyn_domain::ids::TaskId::new(),
        mission_id: mission.id.clone(),
        workspace_id: state.workspace.id.clone(),
        parent_id: None,
        agent_id: None,
        title: "Interrupted work".to_owned(),
        description: "was running at crash".to_owned(),
        required_capabilities: Vec::new(),
        model: None,
        permissions: Vec::new(),
        budget_used_usd: 0.0,
        status: vexelyn_domain::mission::TaskStatus::Running,
        priority: vexelyn_domain::mission::TaskPriority::Normal,
        dependencies: Vec::new(),
        inputs: serde_json::Value::Null,
        expected_output: "result".to_owned(),
        output: Some(serde_json::json!({"execution_id": execution_id})),
        attempts: 1,
        max_attempts: 2,
        idempotent: false,
        timeout_seconds: 60,
        created_at: chrono::Utc::now(),
        started_at: Some(chrono::Utc::now()),
        completed_at: None,
        error: None,
    };
    state.db.replace_tasks(&mission.id, &[task]).await.unwrap();
    state
        .db
        .save_execution(
            execution_id.as_str(),
            Some(mission.id.as_str()),
            None,
            None,
            "running",
            &serde_json::json!({"status": "running"}),
            None,
        )
        .await
        .unwrap();
    let (status, recovered) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{}/recover", mission.id),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{recovered}");
    assert_eq!(recovered["status"], "failed", "{recovered}");
    let (_, inspected) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{}", mission.id),
        None,
        true,
    )
    .await;
    assert_eq!(inspected["tasks"][0]["status"], "uncertain");
    assert!(
        inspected["tasks"][0]["error"]
            .as_str()
            .unwrap()
            .contains("refusing")
    );
}

#[tokio::test]
async fn central_scenario_web_change_approval_and_verification() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let first = headers.lines().next().unwrap_or_default();
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if first.contains("/models") {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if first.contains("/search") {
                format!(
                    r#"{{"results":[{{"title":"Practice","url":"http://{address}/page","content":"Verify changes"}}]}}"#
                )
            } else if first.contains("/page") {
                "<html><title>Practice</title><body>Verify changes with tests.</body></html>"
                    .to_owned()
            } else if body.contains("mission orchestrator") {
                r#"{"choices":[{"message":{"content":"{\"rationale\":\"research, change, verify\",\"tasks\":[{\"title\":\"Research\",\"description\":\"search web\",\"agent_index\":0,\"depends_on\":[],\"expected_output\":\"evidence\",\"idempotent\":true,\"priority\":\"normal\"},{\"title\":\"Change\",\"description\":\"touch marker\",\"agent_index\":0,\"depends_on\":[0],\"expected_output\":\"change\",\"idempotent\":false,\"priority\":\"high\"},{\"title\":\"Verify\",\"description\":\"search documents\",\"agent_index\":0,\"depends_on\":[1],\"expected_output\":\"verification\",\"idempotent\":true,\"priority\":\"high\"}]}"},"finish_reason":"stop"}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") && body.contains("Your task: Research") {
                r#"{"choices":[{"message":{"content":"research evidence"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") && body.contains("Your task: Change") {
                r#"{"choices":[{"message":{"content":"change applied"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") && body.contains("Your task: Verify") {
                r#"{"choices":[{"message":{"content":"verification passed"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("Your task: Research") {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"web__search","arguments":"{\"query\":\"verify changes\"}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("Your task: Change") {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"shell__exec","arguments":"{\"program\":\"/usr/bin/touch\",\"args\":[\"central-marker.txt\"]}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"documents__search","arguments":"{\"path\":\".\",\"query\":\"change\"}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, dir) = ecosystem_runtime_state().await;
    std::fs::write(dir.path().join("change.txt"), "change applied and verified").unwrap();
    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&vexelyn_domain::policy::PolicyRule {
            id: vexelyn_domain::ids::PolicyId::from("policy-central-shell"),
            workspace_id: state.workspace.id.clone(),
            name: "Central approval".to_owned(),
            description: "shell requires approval".to_owned(),
            priority: 50_000,
            enabled: true,
            effect: vexelyn_domain::policy::PolicyEffect::RequireApproval,
            risk_at_or_above: vexelyn_domain::policy::RiskLevel::Execute,
            tools: vec!["shell.exec".to_owned()],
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
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Central full", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": true, "structured_output": true, "embeddings": true, "json_mode": true, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Central specialist", "role": "researcher", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed",
            "tools": ["web.search", "shell.exec", "documents.search"]
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, created) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(serde_json::json!({
            "title": "Central scenario", "objective": "research, change, verify",
            "mode": "deep", "agent_ids": [agent_id], "plan": true
        })),
        true,
    )
    .await;
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    let (_, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(started["status"], "waiting_approval", "{started}");
    assert!(!dir.path().join("central-marker.txt").exists());
    let approval_id = started["approval_id"].as_str().unwrap().to_owned();
    let (_, approved) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(approved["resumed"]["kind"], "execution", "{approved}");
    assert!(dir.path().join("central-marker.txt").exists(), "{approved}");
    let (_, inspected) = request(
        &state,
        "GET",
        &format!("/api/v1/missions/{mission_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(inspected["mission"]["status"], "completed", "{inspected}");
    let outputs = inspected["mission"]["report"]["outputs"]
        .as_array()
        .unwrap();
    let content = |title: &str| {
        outputs
            .iter()
            .find(|output| output["title"] == title)
            .unwrap()["output"]["content"]
            .as_str()
            .unwrap()
    };
    assert_eq!(content("Research"), "research evidence");
    assert_eq!(content("Change"), "change applied");
    assert_eq!(content("Verify"), "verification passed");
    assert_eq!(inspected["executions"].as_array().unwrap().len(), 3);
    assert_eq!(
        inspected["mission"]["report"]["verification"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["state"] == "verified")
            .count(),
        3
    );
}

#[tokio::test]
async fn chat_agent_delegates_to_another_agent() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if headers
                .lines()
                .next()
                .unwrap_or_default()
                .contains("/models")
            {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if body.contains("You are Worker") {
                r#"{"choices":[{"message":{"content":"worker result"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") {
                r#"{"choices":[{"message":{"content":"supervisor final"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                let worker_id = body
                    .split("worker id: ")
                    .nth(1)
                    .and_then(|rest| rest.get(..36))
                    .unwrap_or_default();
                let arguments =
                    serde_json::json!({"agent_id": worker_id, "prompt": "child task"}).to_string();
                format!(
                    r#"{{"choices":[{{"message":{{"content":"","tool_calls":[{{"id":"call-1","type":"function","function":{{"name":"agent__delegate","arguments":{}}}}}]}},"finish_reason":"tool_calls"}}],"usage":{{"prompt_tokens":4,"completion_tokens":2}}}}"#,
                    serde_json::to_string(&arguments).unwrap()
                )
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, _dir) = ecosystem_runtime_state().await;
    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&vexelyn_domain::policy::PolicyRule {
            id: vexelyn_domain::ids::PolicyId::from("policy-test-delegation"),
            workspace_id: state.workspace.id.clone(),
            name: "Allow delegation".to_owned(),
            description: "test".to_owned(),
            priority: 50_000,
            enabled: true,
            effect: vexelyn_domain::policy::PolicyEffect::Allow,
            risk_at_or_above: vexelyn_domain::policy::RiskLevel::Execute,
            tools: vec!["agent.delegate".to_owned()],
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
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Delegation HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": true, "structured_output": true, "embeddings": true, "json_mode": true, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, worker) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Worker", "role": "worker", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": []
        })),
        true,
    )
    .await;
    let worker_id = worker["id"].as_str().unwrap().to_owned();
    let (_, supervisor) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Supervisor", "role": "supervisor", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["agent.delegate"],
            "instructions": format!("worker id: {worker_id}")
        })),
        true,
    )
    .await;
    let supervisor_id = supervisor["id"].as_str().unwrap().to_owned();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{supervisor_id}/run"),
        Some(serde_json::json!({"prompt": "delegate this"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["status"], "completed", "{result}");
    assert_eq!(result["content"], "supervisor final");
    let executions = state.db.list_executions(100).await.unwrap();
    let worker_runs = executions
        .iter()
        .filter(|execution| {
            execution.get("agent_id").and_then(|value| value.as_str()) == Some(worker_id.as_str())
        })
        .count();
    assert_eq!(worker_runs, 1, "delegated worker execution missing");
    let supervisor_runs = executions
        .iter()
        .filter(|execution| {
            execution.get("agent_id").and_then(|value| value.as_str())
                == Some(supervisor_id.as_str())
        })
        .count();
    assert_eq!(supervisor_runs, 1);
}

#[tokio::test]
async fn workflow_runs_an_agent_node_end_to_end() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let response = if headers
                .lines()
                .next()
                .unwrap_or_default()
                .contains("/models")
            {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"workflow agent result"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, _dir) = ecosystem_runtime_state().await;
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Workflow HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": true, "structured_output": true, "embeddings": true, "json_mode": true, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Workflow agent", "role": "worker", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": []
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, workflow) = request(&state, "POST", "/api/v1/workflows", Some(serde_json::json!({
        "name": "Agent workflow",
        "nodes": [
            {"id": "start", "kind": "manual_trigger", "name": "Start", "config": {}},
            {"id": "agent", "kind": "ai_agent", "name": "Agent", "config": {"agent_id": agent_id, "prompt": "run"}}
        ],
        "edges": [{"id": "e1", "source": "start", "source_port": "main", "target": "agent", "target_port": "main"}],
        "activate": true
    })), true).await;
    assert_eq!(status, StatusCode::OK, "{workflow}");
    let workflow_id = workflow["id"].as_str().unwrap().to_owned();
    let (status, run) = request(
        &state,
        "POST",
        &format!("/api/v1/workflows/{workflow_id}/run"),
        Some(serde_json::json!({"input": {}})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{run}");
    assert_eq!(run["status"], "completed", "{run}");
    assert_eq!(run["output"]["content"], "workflow agent result");
}

#[tokio::test]
async fn workflow_waits_for_approval_and_resumes_after_approval() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if headers
                .lines()
                .next()
                .unwrap_or_default()
                .contains("/models")
            {
                r#"{"data":[{"id":"http-model"}]}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") {
                r#"{"choices":[{"message":{"content":"workflow changed"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"shell__exec","arguments":"{\"program\":\"/usr/bin/touch\",\"args\":[\"workflow-marker.txt\"]}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, dir) = ecosystem_runtime_state().await;
    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&vexelyn_domain::policy::PolicyRule {
            id: vexelyn_domain::ids::PolicyId::from("policy-workflow-shell"),
            workspace_id: state.workspace.id.clone(),
            name: "Workflow approval".to_owned(),
            description: "shell requires approval".to_owned(),
            priority: 50_000,
            enabled: true,
            effect: vexelyn_domain::policy::PolicyEffect::RequireApproval,
            risk_at_or_above: vexelyn_domain::policy::RiskLevel::Execute,
            tools: vec!["shell.exec".to_owned()],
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
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Workflow approval HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "http-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": true, "structured_output": true, "embeddings": true, "json_mode": true, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let _ = request(
        &state,
        "POST",
        &format!("/api/v1/providers/{provider_id}/test"),
        None,
        true,
    )
    .await;
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Workflow approval agent", "role": "worker", "provider_id": provider_id,
            "model": "http-model", "model_mode": "fixed", "tools": ["shell.exec"]
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (_, workflow) = request(&state, "POST", "/api/v1/workflows", Some(serde_json::json!({
        "name": "Workflow approval",
        "nodes": [
            {"id": "start", "kind": "manual_trigger", "name": "Start", "config": {}},
            {"id": "agent", "kind": "ai_agent", "name": "Agent", "config": {"agent_id": agent_id, "prompt": "change"}}
        ],
        "edges": [{"id": "e1", "source": "start", "source_port": "main", "target": "agent", "target_port": "main"}],
        "activate": true
    })), true).await;
    let workflow_id = workflow["id"].as_str().unwrap().to_owned();
    let (status, run) = request(
        &state,
        "POST",
        &format!("/api/v1/workflows/{workflow_id}/run"),
        Some(serde_json::json!({"input": {}})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{run}");
    assert_eq!(run["status"], "waiting_approval", "{run}");
    let approval_id = run["approval"]["id"].as_str().unwrap().to_owned();
    let run_id = run["run"]["id"].as_str().unwrap().to_owned();
    assert!(!dir.path().join("workflow-marker.txt").exists());
    let (status, approved) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(serde_json::json!({})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert!(
        dir.path().join("workflow-marker.txt").exists(),
        "{approved}"
    );
    let (_, detail) = request(
        &state,
        "GET",
        &format!("/api/v1/workflows/runs/{run_id}"),
        None,
        true,
    )
    .await;
    assert_eq!(detail["run"]["status"], "completed", "{detail}");
}

#[tokio::test]
async fn studio_approval_button_decides_pending_action() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let (state, dir) = ecosystem_runtime_state().await;
    let action = vexelyn_domain::policy::ActionRequest {
        action: "shell.exec".to_owned(),
        tool: "shell.exec".to_owned(),
        agent_id: None,
        mission_id: None,
        task_id: None,
        params: serde_json::json!({"program": "/usr/bin/true"}),
        target: None,
        risk: vexelyn_domain::policy::RiskLevel::Execute,
        idempotency_key: None,
        context: serde_json::Value::Null,
    };
    let approval = state
        .approvals
        .request(&state.workspace.id, &action, "studio approval test")
        .await
        .unwrap();
    let app = vexelyn_api::router(state.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!(
                "--user-data-dir={}",
                dir.path().join("chromium-profile").display()
            ),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools endpoint did not start"
    );
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/test/approval_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "approval CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let stored = state.approvals.get(&approval.id).await.unwrap();
    assert_eq!(
        stored.status,
        vexelyn_domain::policy::ApprovalStatus::Approved
    );
}

#[tokio::test]
async fn scheduler_fires_a_workflow() {
    let (state, _dir) = ecosystem_runtime_state().await;
    let (_, workflow) = request(&state, "POST", "/api/v1/workflows", Some(serde_json::json!({
        "name": "Scheduled workflow",
        "nodes": [
            {"id": "start", "kind": "manual_trigger", "name": "Start", "config": {}},
            {"id": "set", "kind": "set", "name": "Set", "config": {"values": {"scheduled": true}}}
        ],
        "edges": [{"id": "e1", "source": "start", "source_port": "main", "target": "set", "target_port": "main"}],
        "activate": true
    })), true).await;
    let workflow_id = workflow["id"].as_str().unwrap().to_owned();
    let now = chrono::Utc::now();
    let schedule = vexelyn_domain::schedule::Schedule {
        id: vexelyn_domain::ids::ScheduleId::new(),
        workspace_id: state.workspace.id.clone(),
        name: "Run workflow once".to_owned(),
        kind: vexelyn_domain::schedule::ScheduleKind::Once,
        expression: (now - chrono::Duration::seconds(1)).to_rfc3339(),
        timezone: "UTC".to_owned(),
        enabled: true,
        target_kind: "workflow".to_owned(),
        target_id: workflow_id.clone(),
        payload: serde_json::json!({"input": {}}),
        next_run_at: Some(now - chrono::Duration::seconds(1)),
        last_run_at: None,
        last_status: None,
        created_at: now,
        updated_at: now,
    };
    state.db.upsert_schedule(&schedule).await.unwrap();
    let processed = state.scheduler.tick().await.unwrap();
    assert_eq!(processed, 1);
    let runs = state
        .db
        .list_workflow_runs(&vexelyn_domain::ids::WorkflowId::from(workflow_id), 10)
        .await
        .unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(
        runs[0].status,
        vexelyn_domain::workflow::WorkflowRunStatus::Completed
    );
    let stored = state.db.get_schedule(&schedule.id).await.unwrap();
    assert!(!stored.enabled);
    assert!(stored.next_run_at.is_none());
}

#[tokio::test]
async fn streaming_tool_call_names_are_decoded_before_execution() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let (content_type, response) = if headers
                .lines()
                .next()
                .unwrap_or_default()
                .contains("/models")
            {
                (
                    "application/json",
                    r#"{"data":[{"id":"stream-model"}]}"#.to_owned(),
                )
            } else if body.contains("\"role\":\"tool\"") {
                ("text/event-stream", "data: {\"choices\":[{\"delta\":{\"content\":\"time checked\"}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n".to_owned())
            } else {
                ("text/event-stream", "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call-1\",\"type\":\"function\",\"function\":{\"name\":\"time__now\",\"arguments\":\"\"}}]}}]}\n\ndata: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{}\"}}]}}]}\n\ndata: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\ndata: [DONE]\n\n".to_owned())
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, _dir) = ecosystem_runtime_state().await;
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Streaming tools", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "stream-model",
        "capabilities": {"streaming": true, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Streaming agent", "role": "worker", "provider_id": provider_id,
            "model": "stream-model", "model_mode": "fixed", "tools": ["time.now"]
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let (status, result) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "time please"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    assert_eq!(result["status"], "completed", "{result}");
    assert_eq!(result["content"], "time checked");
    let execution = state
        .db
        .get_execution_data(result["execution_id"].as_str().unwrap())
        .await
        .unwrap();
    let tool_content = execution["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|message| message["role"] == "tool")
        .and_then(|message| message["content"].as_str())
        .unwrap_or_default();
    assert!(
        tool_content.contains("utc"),
        "tool did not execute: {tool_content}"
    );
    let (status, activity) =
        request(&state, "GET", "/api/v1/executions?limit=10", None, true).await;
    assert_eq!(status, StatusCode::OK, "{activity}");
    let summary = activity["executions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == result["execution_id"])
        .expect("execution summary missing");
    assert_eq!(summary["tools"][0]["tool"], "time.now");
    assert_eq!(summary["tools"][0]["status"], "completed");
    assert!(
        summary["tools"][0]["output"]
            .as_str()
            .unwrap_or_default()
            .contains("utc")
    );
}

#[tokio::test]
async fn terminal_activity_console_shows_real_agent_execution() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buffer = Vec::new();
            let mut chunk = [0u8; 8192];
            loop {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
                if buffer.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let header_end = buffer.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let headers = String::from_utf8_lossy(&buffer[..header_end]).to_string();
            let length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length:")
                        .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                })
                .unwrap_or(0);
            while buffer.len() < header_end + length {
                let read = socket.read(&mut chunk).await.unwrap();
                if read == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..read]);
            }
            let body = String::from_utf8_lossy(&buffer[header_end..]).to_string();
            let response = if headers
                .lines()
                .next()
                .unwrap_or_default()
                .contains("/models")
            {
                r#"{"data":[{"id":"activity-model"}]}"#.to_owned()
            } else if body.contains("\"role\":\"tool\"") {
                r#"{"choices":[{"message":{"content":"time checked"},"finish_reason":"stop"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else if body.contains("live shell check") {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-shell","type":"function","function":{"name":"shell__exec","arguments":"{\"program\":\"/usr/bin/true\",\"args\":[]}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            } else {
                r#"{"choices":[{"message":{"content":"","tool_calls":[{"id":"call-1","type":"function","function":{"name":"time__now","arguments":"{}"}}]},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":4,"completion_tokens":2}}"#.to_owned()
            };
            let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}", response.len()).as_bytes()).await;
        }
    });
    let (state, _dir) = ecosystem_runtime_state().await;
    let (_, provider) = request(&state, "POST", "/api/v1/providers", Some(serde_json::json!({
        "name": "Activity HTTP", "kind": "ollama", "base_url": format!("http://{address}"),
        "default_model": "activity-model",
        "capabilities": {"streaming": false, "tool_calling": true, "vision": false, "structured_output": false, "embeddings": false, "json_mode": false, "max_context_tokens": 8192}
    })), true).await;
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    let (_, agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Activity agent", "role": "worker", "provider_id": provider_id,
            "model": "activity-model", "model_mode": "fixed", "tools": ["time.now"]
        })),
        true,
    )
    .await;
    let agent_id = agent["id"].as_str().unwrap().to_owned();
    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&vexelyn_domain::policy::PolicyRule {
            id: vexelyn_domain::ids::PolicyId::from("policy-activity-shell"),
            workspace_id: state.workspace.id.clone(),
            name: "Activity shell approval".to_owned(),
            description: "shell requires approval in the activity test".to_owned(),
            priority: 50_000,
            enabled: true,
            effect: vexelyn_domain::policy::PolicyEffect::RequireApproval,
            risk_at_or_above: vexelyn_domain::policy::RiskLevel::Execute,
            tools: vec!["shell.exec".to_owned()],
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
    let (_, shell_agent) = request(
        &state,
        "POST",
        "/api/v1/agents",
        Some(serde_json::json!({
            "name": "Shell agent", "role": "worker", "provider_id": provider_id,
            "model": "activity-model", "model_mode": "fixed", "tools": ["shell.exec"]
        })),
        true,
    )
    .await;
    let shell_agent_id = shell_agent["id"].as_str().unwrap().to_owned();
    let (status, run) = request(
        &state,
        "POST",
        &format!("/api/v1/agents/{agent_id}/run"),
        Some(serde_json::json!({"prompt": "time please"})),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{run}");
    assert_eq!(run["status"], "completed", "{run}");
    let app = vexelyn_api::router(state.clone());
    let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = server.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(server, app).await;
    });
    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!(
                "--user-data-dir={}",
                _dir.path().join("chromium-activity").display()
            ),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools endpoint did not start"
    );
    let script = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../web/test/terminal_activity_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .arg(&shell_agent_id)
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "activity CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CDP_TERMINAL_ACTIVITY_OK"));
}
