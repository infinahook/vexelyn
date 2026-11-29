//! End-to-end proof that an agent really writes a file through the
//! ToolExecutor, that the sensitive write is approval-gated, and that the
//! artifact inventory then exposes that file with its provenance.
//!
//! The only test double is the provider boundary (a local HTTP mock), which is
//! exactly where the mission allows mocks. The PTY/terminal, policy, approvals,
//! tool execution, ledger and artifact collection all run for real.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::agent::{Agent, AgentStatus};
use vexelyn_domain::config::AppConfig;
use vexelyn_runtime::agent::AgentRunOutcome;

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
    let bytes = to_bytes(response.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn agent_write_is_approved_then_becomes_a_verifiable_artifact() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("python3 missing: skipping provider-boundary mock");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let state = state_in(dir.path()).await;
    let target = dir.path().join("rapport-agent.md");
    let free_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_tool_provider.py");
    let mut mock = tokio::process::Command::new("python3")
        .arg(fixture)
        .arg(free_port.to_string())
        .env("MOCK_TARGET", target.display().to_string())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    // Wait for the mock to answer /models.
    let client = reqwest::Client::new();
    let mut ready = false;
    for _ in 0..80 {
        if let Ok(response) = client
            .get(format!("http://127.0.0.1:{free_port}/v1/models"))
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
            "name": "Mock tool provider",
            "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{free_port}/v1"),
            "default_model": "mock-tool",
            "capabilities": {
                "streaming": false, "tool_calling": true, "vision": false,
                "structured_output": false, "embeddings": false, "json_mode": false,
                "max_context_tokens": 8192
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{provider}");
    let provider_id = provider["id"].as_str().unwrap().to_owned();
    state.reload_providers().await.unwrap();

    let mut agent = Agent::new(state.workspace.id.clone(), "Artifact agent");
    agent.tools = vec!["fs.write".to_owned()];
    agent.provider_id = Some(provider_id);
    agent.model = Some("mock-tool".to_owned());
    agent.status = AgentStatus::Ready;
    state.db.upsert_agent(&agent).await.unwrap();

    let outcome = state
        .agents
        .start(&agent.id, "Écris le rapport dans le workspace.", None, None)
        .await
        .expect("agent run started");
    let final_content = match outcome {
        AgentRunOutcome::Completed { content, .. } => content,
        AgentRunOutcome::WaitingApproval {
            execution_id,
            approval,
            ..
        } => {
            // The write is sensitive: nothing may have happened yet.
            assert!(
                !target.exists(),
                "the file must not exist before the approval"
            );
            state
                .approvals
                .decide(&approval.id, true, Some("e2e".to_owned()), "test")
                .await
                .unwrap();
            match state.agents.resume(&execution_id).await.unwrap() {
                AgentRunOutcome::Completed { content, .. } => content,
                AgentRunOutcome::WaitingApproval { .. } => panic!("second approval requested"),
                AgentRunOutcome::Failed { error, .. } => panic!("resume failed: {error}"),
            }
        }
        AgentRunOutcome::Failed { error, .. } => panic!("agent failed: {error}"),
    };
    assert!(
        final_content.contains("Rapport écrit"),
        "unexpected final content: {final_content}"
    );
    assert!(target.exists(), "the agent did not write the file");
    let written = std::fs::read_to_string(&target).unwrap();
    assert!(written.contains("Fichier écrit par un agent réel"));

    // The execution ledger records the real tool call.
    let (status, executions) = request(&state, "GET", "/api/v1/executions?limit=5", None).await;
    assert_eq!(status, StatusCode::OK);
    let execution = executions["executions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|execution| execution["agent_id"] == agent.id.as_str())
        .expect("execution persisted")
        .clone();
    let tools = execution["tools"].as_array().unwrap();
    assert!(tools.iter().any(|tool| tool["tool"] == "fs.write"
        && tool["status"] == "completed"
        && tool["arguments"]["path"] == target.to_str().unwrap()));

    // Artifact inventory exposes the file with provenance and a real hash.
    let (status, artifacts) = request(&state, "GET", "/api/v1/artifacts", None).await;
    assert_eq!(status, StatusCode::OK, "{artifacts}");
    let artifacts = artifacts["artifacts"].as_array().unwrap();
    assert_eq!(artifacts.len(), 1, "{artifacts:?}");
    let artifact = &artifacts[0];
    assert_eq!(artifact["name"], "rapport-agent.md");
    assert_eq!(artifact["agent_id"], agent.id.as_str());
    assert_eq!(artifact["status"], "present");
    assert_eq!(artifact["sha256"].as_str().unwrap().len(), 64);
    assert_eq!(artifact["size_bytes"], written.len() as u64);

    let id = artifact["id"].as_str().unwrap();
    let (status, detail) = request(&state, "GET", &format!("/api/v1/artifacts/{id}"), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        detail["preview"]
            .as_str()
            .unwrap()
            .contains("Fichier écrit par un agent réel")
    );

    let _ = mock.kill().await;
}
