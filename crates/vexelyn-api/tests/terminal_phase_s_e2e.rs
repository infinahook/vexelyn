//! Phase S — central deterministic scenario, driven end to end.
//!
//! A real Rust project in a temporary workspace, real Git and real Cargo, a
//! three-task mission planned by the real MissionExecutor, one approval per
//! sensitive action, a report artifact, and consultation through the terminal
//! routes. Only the model boundary is a local OpenAI-compatible mock.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;
use vexelyn_domain::ids::PolicyId;
use vexelyn_domain::policy::{PolicyEffect, PolicyRule, RiskLevel};

async fn state_in(root: &std::path::Path, allowed_root: &std::path::Path) -> Arc<AppState> {
    let mut config = AppConfig::default();
    config.storage.data_dir = root.join("state");
    config.storage.database_path = root.join("state/vexelyn.db");
    config.storage.backups_dir = root.join("state/backups");
    config.computer.session_root = root.join("state/sessions");
    config.security.allowed_file_roots = vec![allowed_root.to_path_buf()];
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

fn toolchain_cargo() -> Option<std::path::PathBuf> {
    if let Ok(output) = std::process::Command::new("rustup")
        .args(["which", "cargo"])
        .output()
    {
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
            if !path.is_empty() {
                return Some(std::path::PathBuf::from(path));
            }
        }
    }
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from)?;
    let toolchains = std::fs::read_dir(home.join(".rustup/toolchains")).ok()?;
    for entry in toolchains.flatten() {
        let candidate = entry.path().join("bin/cargo");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn rustc_next_to(cargo: &std::path::Path) -> Option<std::path::PathBuf> {
    let rustc = cargo.with_file_name("rustc");
    rustc.is_file().then_some(rustc)
}

fn make_demo_project(root: &std::path::Path) -> std::path::PathBuf {
    let project = root.join("demo-project");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(
        project.join("Cargo.toml"),
        "[package]\nname = \"demo-project\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(
        project.join("src/lib.rs"),
        "pub fn add(left: u32, right: u32) -> u32 { left + right }\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn adds() {\n        assert_eq!(add(1, 1), 3, \"intentional failure for the scenario\");\n    }\n}\n",
    )
    .unwrap();
    std::fs::write(
        project.join("README.md"),
        "# Demo\n\nProjet de démonstration.\n",
    )
    .unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(&project)
            .env("GIT_AUTHOR_NAME", "Demo")
            .env("GIT_AUTHOR_EMAIL", "demo@example.invalid")
            .env("GIT_COMMITTER_NAME", "Demo")
            .env("GIT_COMMITTER_EMAIL", "demo@example.invalid")
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?} failed: {:?}", status);
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "initial demo project"]);
    project
}

#[tokio::test]
async fn phase_s_central_mission_is_planned_executed_and_consultable_from_terminal() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("python3 missing: skipping provider-boundary mock");
        return;
    }
    let Some(cargo) = toolchain_cargo() else {
        eprintln!("cargo toolchain not found: skipping central scenario");
        return;
    };
    let git = which_git();
    let Some(git) = git else {
        eprintln!("git not found: skipping central scenario");
        return;
    };
    assert!(git.is_file());

    let dir = tempfile::tempdir().unwrap();
    let project = make_demo_project(dir.path());
    let state = state_in(dir.path(), &project).await;
    let report = project.join("MISSION_REPORT.md");
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/mock_mission_provider.py");
    let mut mock = tokio::process::Command::new("python3")
        .arg(fixture)
        .arg(port.to_string())
        .env("MOCK_CARGO", cargo.display().to_string())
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

    // The toolchain binary needs an explicit rustc: the shell tool clears the
    // environment (HOME=cwd), so a rustup shim would not resolve.
    if let Some(rustc) = rustc_next_to(&cargo) {
        std::fs::create_dir_all(project.join(".cargo")).unwrap();
        std::fs::write(
            project.join(".cargo/config.toml"),
            format!("[build]\nrustc = \"{}\"\n", rustc.display()),
        )
        .unwrap();
    }

    // Sensitive actions must pause for a human decision.
    let now = chrono::Utc::now();
    state
        .db
        .upsert_policy(&PolicyRule {
            id: PolicyId::from("policy-phase-s"),
            workspace_id: state.workspace.id.clone(),
            name: "Phase S approvals".to_owned(),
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
            "name": "Phase S provider",
            "kind": "ollama",
            "base_url": format!("http://127.0.0.1:{port}"),
            "default_model": "mock-mission",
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
            "name": "Phase S specialist",
            "role": "developer",
            "provider_id": provider_id,
            "model": "mock-mission",
            "model_mode": "fixed",
            "tools": ["git.status", "shell.exec", "fs.write"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{agent}");
    let agent_id = agent["id"].as_str().unwrap().to_owned();

    // A user PTY exists before the mission and must stay untouched by agents.
    let (status, session) = request(&state, "POST", "/api/v1/terminal/sessions", None).await;
    assert_eq!(status, StatusCode::OK, "{session}");
    let session_id = session["session"]["id"].as_str().unwrap().to_owned();
    state
        .terminals
        .get(&session_id)
        .unwrap()
        .write_input(b"echo USER_PTY_MARKER\n");

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/missions",
        Some(json!({
            "title": "Inspection du projet de démonstration",
            "objective": "Inspecte le projet Rust de démonstration, analyse son état Git, lance les tests, diagnostique les erreurs et produis un rapport.",
            "mode": "deep",
            "agent_ids": [agent_id],
            "budget_usd": 2.0,
            "plan": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let mission_id = created["mission"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["tasks"].as_array().unwrap().len(), 3, "{created}");

    let (status, started) = request(
        &state,
        "POST",
        &format!("/api/v1/missions/{mission_id}/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{started}");
    assert!(
        matches!(
            started["status"].as_str(),
            Some("waiting_approval") | Some("completed")
        ),
        "unexpected initial mission state: {started}"
    );
    assert!(
        !report.exists(),
        "the report must not exist before its approval"
    );

    // Approve every sensitive step until the mission completes.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(90);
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
            let approval = pending["approvals"].as_array().unwrap().first().cloned();
            let Some(approval) = approval else {
                assert!(
                    std::time::Instant::now() < deadline,
                    "no pending approval: {inspected}"
                );
                tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                continue;
            };
            let approval_id = approval["id"].as_str().unwrap().to_owned();
            let (status, approved) = request(
                &state,
                "POST",
                &format!("/api/v1/approvals/{approval_id}/approve"),
                Some(json!({ "note": "phase S" })),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{approved}");
            approvals += 1;
            assert!(approvals <= 6, "too many approvals: {inspected}");
        }
        assert!(
            std::time::Instant::now() < deadline,
            "mission did not finish: {inspected}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(120)).await;
    };
    assert!(approvals >= 1, "sensitive steps must require approval");

    // Task results and verification come from the real report.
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
    assert!(content("Inspect").contains("INSPECT_OK"), "{outputs:?}");
    assert!(content("Test").contains("TESTS_FAIL"), "{outputs:?}");
    assert!(content("Report").contains("RAPPORT_OK"), "{outputs:?}");

    // Real Git + real Cargo outputs are in the execution ledger.
    let (status, executions) = request(&state, "GET", "/api/v1/executions?limit=20", None).await;
    assert_eq!(status, StatusCode::OK);
    let mission_executions: Vec<Value> = executions["executions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|execution| execution["mission_id"] == mission_id.as_str())
        .cloned()
        .collect();
    assert_eq!(mission_executions.len(), 3, "{mission_executions:?}");
    let tools: Vec<Value> = mission_executions
        .iter()
        .flat_map(|execution| execution["tools"].as_array().cloned().unwrap_or_default())
        .collect();
    assert!(
        tools
            .iter()
            .any(|tool| tool["tool"] == "git.status" && tool["status"] == "completed"),
        "{tools:?}"
    );
    let shell = tools
        .iter()
        .find(|tool| tool["tool"] == "shell.exec")
        .unwrap_or_else(|| panic!("no shell.exec execution: {tools:?}"));
    let shell_output = shell["stdout"].as_str().unwrap_or_default();
    assert!(
        shell_output.contains("FAILED")
            || shell_output.contains("panicked")
            || shell_output.contains("test result"),
        "cargo output missing: {shell:?}"
    );
    assert!(
        tools
            .iter()
            .any(|tool| tool["tool"] == "fs.write" && tool["status"] == "completed"),
        "{tools:?}"
    );

    // The report artifact exists on disk and is inventoried with provenance.
    assert!(report.exists(), "report file was not written");
    let written = std::fs::read_to_string(&report).unwrap();
    assert!(written.contains("Rapport de mission"));
    let (status, artifacts) = request(
        &state,
        "GET",
        &format!("/api/v1/artifacts?mission_id={mission_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{artifacts}");
    let artifacts = artifacts["artifacts"].as_array().unwrap();
    let report_artifact = artifacts
        .iter()
        .find(|artifact| artifact["name"] == "MISSION_REPORT.md")
        .unwrap_or_else(|| panic!("report artifact missing: {artifacts:?}"));
    assert_eq!(report_artifact["mission_id"], mission_id.as_str());
    assert_eq!(report_artifact["agent_id"], agent_id.as_str());
    assert_eq!(report_artifact["status"], "present");
    assert_eq!(report_artifact["sha256"].as_str().unwrap().len(), 64);

    // Consultation from the terminal surface: executions and artifacts are the
    // same real rows, and the user PTY never saw an agent command.
    let (_, session_text, _) = {
        let response = router(state.clone())
            .oneshot(
                Request::builder()
                    .uri(format!("/api/v1/terminal/sessions/{session_id}/replay"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        (status, String::from_utf8_lossy(&bytes).to_string(), ())
    };
    assert!(session_text.contains("USER_PTY_MARKER"), "{session_text}");
    assert!(
        !session_text.contains("cargo test") && !session_text.contains("test result"),
        "agent command leaked into the user PTY: {session_text}"
    );

    let _ = mock.kill().await;
}

fn which_git() -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join("git"))
        .find(|candidate| candidate.is_file())
}
