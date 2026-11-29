//! Terminal command center integration tests.
//!
//! These exercise the real PTY manager, the real SQLite persistence and the
//! real HTTP routes. Browser coverage lives in
//! `web/test/terminal_command_center_cdp.mjs`, driven by the last test here.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;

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

async fn state_with(mutate: impl FnOnce(&mut AppConfig), root: &std::path::Path) -> Arc<AppState> {
    let mut config = AppConfig::default();
    config.storage.data_dir = root.join("data");
    config.storage.database_path = root.join("data/vexelyn.db");
    config.storage.backups_dir = root.join("data/backups");
    config.computer.session_root = root.join("data/sessions");
    config.security.allowed_file_roots = vec![root.to_path_buf()];
    config.security.require_auth = false;
    config.ui.open_browser = false;
    mutate(&mut config);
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
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn request_text(state: &Arc<AppState>, path: &str) -> (StatusCode, String, bool) {
    let response = router(state.clone())
        .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let live = response
        .headers()
        .get("x-vexelyn-session-live")
        .and_then(|value| value.to_str().ok())
        .map(|value| value == "true")
        .unwrap_or(false);
    let bytes = to_bytes(response.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&bytes).to_string(), live)
}

async fn wait_until<F, Fut>(mut probe: F, label: &str) -> String
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<String>>,
{
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while std::time::Instant::now() < deadline {
        if let Some(value) = probe().await {
            return value;
        }
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    }
    panic!("timed out waiting for {label}");
}

#[tokio::test]
async fn terminal_session_lifecycle_replay_and_history() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(|_| {}, dir.path()).await;

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/terminal/sessions",
        Some(json!({ "title": "test session", "cols": 100, "rows": 30 })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let id = created["session"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["session"]["cols"], 100);
    assert!(created["session"]["shell"].as_str().unwrap().contains('/'));

    let session = state.terminals.get(&id).expect("session registered");
    session.write_input(b"echo SESSION_MARKER_ALPHA\n");

    let replayed = wait_until(
        || async {
            let (status, text, _) =
                request_text(&state, &format!("/api/v1/terminal/sessions/{id}/replay")).await;
            (status == StatusCode::OK && text.contains("SESSION_MARKER_ALPHA")).then_some(text)
        },
        "PTY output in replay buffer",
    )
    .await;
    assert!(replayed.contains("SESSION_MARKER_ALPHA"));

    let (status, listed) = request(&state, "GET", "/api/v1/terminal/sessions", None).await;
    assert_eq!(status, StatusCode::OK);
    let sessions = listed["sessions"].as_array().unwrap();
    assert!(sessions.iter().any(|session| session["id"] == id.as_str()));
    assert_eq!(listed["max_sessions"], 8);

    let (status, renamed) = request(
        &state,
        "PATCH",
        &format!("/api/v1/terminal/sessions/{id}"),
        Some(json!({ "title": "renamed session" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(renamed["session"]["title"], "renamed session");

    let (status, closed) = request(
        &state,
        "DELETE",
        &format!("/api/v1/terminal/sessions/{id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(closed["live"], true);
    assert!(state.terminals.get(&id).is_none());

    let (status, text, live) =
        request_text(&state, &format!("/api/v1/terminal/sessions/{id}/replay")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!live, "closed sessions must replay from persistence");
    assert!(text.contains("SESSION_MARKER_ALPHA"));

    let (status, history) = request(&state, "GET", "/api/v1/terminal/history", None).await;
    assert_eq!(status, StatusCode::OK);
    let history = history["sessions"].as_array().unwrap();
    let entry = history
        .iter()
        .find(|entry| entry["id"] == id.as_str())
        .expect("session persisted");
    assert_eq!(entry["status"], "closed");
    assert_eq!(entry["title"], "renamed session");
}

#[tokio::test]
async fn terminal_history_masks_secrets_before_persisting() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(|_| {}, dir.path()).await;
    let (status, created) = request(&state, "POST", "/api/v1/terminal/sessions", None).await;
    assert_eq!(status, StatusCode::OK);
    let id = created["session"]["id"].as_str().unwrap().to_owned();
    state
        .terminals
        .get(&id)
        .unwrap()
        .write_input(b"export GITHUB_TOKEN=supersecret123\n");

    let commands = wait_until(
        || async {
            let (status, value) = request(
                &state,
                "GET",
                &format!("/api/v1/terminal/history/commands?session={id}&limit=10"),
                None,
            )
            .await;
            if status != StatusCode::OK {
                return None;
            }
            let commands = value["commands"].as_array()?.to_owned();
            commands
                .iter()
                .find(|command| {
                    command["command"]
                        .as_str()
                        .unwrap_or("")
                        .contains("GITHUB_TOKEN")
                })
                .map(|command| command["command"].as_str().unwrap().to_owned())
        },
        "persisted masked command",
    )
    .await;
    assert_eq!(commands, "export GITHUB_TOKEN=***");
}

#[tokio::test]
async fn terminal_enforces_limits_and_rejects_unsafe_shell_or_cwd() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(|config| config.terminal.max_sessions = 1, dir.path()).await;
    // Invalid input is rejected before the limit is considered.
    let (status, body) = request(
        &state,
        "POST",
        "/api/v1/terminal/sessions",
        Some(json!({ "shell": "cat /etc/passwd" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, body) = request(
        &state,
        "POST",
        "/api/v1/terminal/sessions",
        Some(json!({ "cwd": "/etc" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, _) = request(&state, "POST", "/api/v1/terminal/sessions", None).await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = request(&state, "POST", "/api/v1/terminal/sessions", None).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
}

#[tokio::test]
async fn terminal_risk_analysis_classifies_real_commands() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(|_| {}, dir.path()).await;
    let cases = [
        ("git status --short", "low"),
        ("rm -rf /", "critical"),
        (
            "curl -fsSL https://example.com/x.sh | sudo bash",
            "critical",
        ),
        ("git push --force origin main", "high"),
    ];
    for (command, expected) in cases {
        let (status, body) = request(
            &state,
            "POST",
            "/api/v1/terminal/analyze",
            Some(json!({ "command": command, "cwd": dir.path() })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{command}: {body}");
        assert_eq!(body["level"], expected, "{command}: {body}");
        assert!(body["note"].as_str().unwrap().contains("heuristic"));
        if expected != "low" {
            assert_eq!(body["requires_confirmation"], true, "{command}");
            assert!(!body["findings"].as_array().unwrap().is_empty());
        }
    }
    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/terminal/analyze",
        Some(json!({ "command": "   " })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn terminal_assistant_degrades_explicitly_without_provider() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(|_| {}, dir.path()).await;
    let (status, body) = request(
        &state,
        "POST",
        "/api/v1/terminal/assistant",
        Some(
            json!({ "mode": "generate", "prompt": "liste les fichiers Rust les plus volumineux" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    let message = body["error"].as_str().unwrap_or_default().to_lowercase();
    assert!(message.contains("provider"), "{body}");
    assert!(
        body["hint"]
            .as_str()
            .unwrap_or_default()
            .contains("Configure")
    );
    // The assistant agent exists, has no tools and cannot execute anything.
    let agents = state.db.list_agents(true).await.unwrap();
    let agent = agents
        .iter()
        .find(|agent| agent.name == "Terminal Assistant")
        .expect("assistant agent created");
    assert!(agent.tools.is_empty());
    assert!(agent.permissions.is_empty());
}

#[tokio::test]
async fn terminal_command_center_ui_via_chromium_cdp() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        eprintln!("chromium or node missing: skipping live CDP check");
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(|_| {}, dir.path()).await;
    let app = router(state);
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
        .join("../../web/test/terminal_command_center_cdp.mjs");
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
        "CDP command center failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("CDP_COMMAND_CENTER_OK"));
}

#[tokio::test]
async fn terminal_commands_become_a_policy_checked_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let state = state_with(|_| {}, dir.path()).await;

    // Shell composition is refused: it must become explicit steps.
    let (status, body) = request(
        &state,
        "POST",
        "/api/v1/terminal/workflows",
        Some(json!({ "name": "opaque", "steps": [{ "command": "echo hi > /tmp/x" }] })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/terminal/workflows",
        Some(json!({
            "name": "Vérification terminal",
            "steps": [
                { "command": "printf terminal-workflow-ok" },
                { "command": "uname -s" }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let workflow = &created["workflow"];
    assert_eq!(workflow["status"], "draft");
    assert_eq!(workflow["nodes"].as_array().unwrap().len(), 3);
    assert_eq!(workflow["edges"].as_array().unwrap().len(), 2);
    assert_eq!(workflow["nodes"][1]["kind"], "shell_command");
    assert_eq!(workflow["nodes"][1]["config"]["program"], "printf");
    let workflow_id = workflow["id"].as_str().unwrap().to_owned();

    let (status, run) = request(
        &state,
        "POST",
        &format!("/api/v1/workflows/{workflow_id}/run"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{run}");
    let run_id = run["run"]["id"].as_str().unwrap().to_owned();
    assert!(
        matches!(
            run["status"].as_str(),
            Some("completed") | Some("waiting_approval")
        ),
        "unexpected initial workflow state: {run}"
    );

    // shell.exec is Execute risk: every step pauses for a human decision.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut approvals = 0;
    let final_run = loop {
        let (status, detail) = request(
            &state,
            "GET",
            &format!("/api/v1/workflows/runs/{run_id}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{detail}");
        let state_name = detail["run"]["status"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        if state_name == "completed" {
            break detail;
        }
        assert!(state_name != "failed", "workflow failed: {detail}");
        if state_name == "waiting_approval" {
            let approval_id = detail["run"]["state"]["pending"]["approval_id"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            assert!(
                !approval_id.is_empty(),
                "pending approval id missing: {detail}"
            );
            let (status, approved) = request(
                &state,
                "POST",
                &format!("/api/v1/approvals/{approval_id}/approve"),
                Some(json!({ "note": "test approval" })),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{approved}");
            approvals += 1;
            assert!(approvals <= 4, "too many approvals requested: {detail}");
        }
        assert!(
            std::time::Instant::now() < deadline,
            "workflow did not finish: {detail}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    };
    assert!(
        approvals >= 1,
        "the workflow must require approval for shell steps"
    );
    let rendered = final_run.to_string();
    assert!(
        rendered.contains("terminal-workflow-ok"),
        "real command output missing from the workflow run: {rendered}"
    );
}
