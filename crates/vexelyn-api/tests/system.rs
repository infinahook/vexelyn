use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;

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
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {}", state.token));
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
    let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

#[tokio::test]
async fn overview_returns_live_metrics_twice() {
    let state = test_state().await;

    let (status, body) = request(&state, "GET", "/api/v1/system/overview", None).await;
    assert_eq!(status, StatusCode::OK, "overview failed: {body}");

    let overall = body["cpu"]["overall_percent"].as_f64().unwrap_or(f64::NAN);
    assert!(
        (0.0..=100.0).contains(&overall),
        "cpu.overall_percent out of range: {body}"
    );
    assert!(
        body["memory"]["total_bytes"].as_u64().unwrap_or(0) > 0,
        "memory.total_bytes must be > 0: {body}"
    );
    assert!(
        body["disks"]
            .as_array()
            .map(|disks| !disks.is_empty())
            .unwrap_or(false),
        "disks must not be empty: {body}"
    );
    assert!(
        !body["sampled_at"].as_str().unwrap_or_default().is_empty(),
        "sampled_at must be an RFC3339 timestamp: {body}"
    );

    let (status, body) = request(&state, "GET", "/api/v1/system/overview", None).await;
    assert_eq!(status, StatusCode::OK, "second overview failed: {body}");
    let overall = body["cpu"]["overall_percent"].as_f64().unwrap_or(f64::NAN);
    assert!(
        (0.0..=100.0).contains(&overall),
        "second cpu.overall_percent out of range: {body}"
    );
}

#[tokio::test]
async fn processes_include_the_test_process_without_environment_leaks() {
    let state = test_state().await;
    let pid = std::process::id();

    let (status, body) = request(
        &state,
        "GET",
        "/api/v1/system/processes?sort=cpu&limit=200&q=system",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "processes failed: {body}");
    let Some(processes) = body["processes"].as_array() else {
        panic!("processes must be an array: {body}");
    };
    let Some(process) = processes
        .iter()
        .find(|process| process["pid"].as_u64() == Some(pid as u64))
    else {
        panic!("test process {pid} is missing from {body}");
    };
    assert!(
        process["name"]
            .as_str()
            .map(|name| !name.is_empty())
            .unwrap_or(false),
        "process name must be present: {process}"
    );
    assert!(
        process["rss_bytes"]
            .as_u64()
            .map(|rss| rss > 0)
            .unwrap_or(false),
        "process rss must be present: {process}"
    );
    let serialized = body.to_string();
    assert!(
        !serialized.contains("\"environ\""),
        "environ leaked: {serialized}"
    );
    assert!(
        !serialized.contains("\"argv\""),
        "argv leaked: {serialized}"
    );
}

#[tokio::test]
async fn process_details_and_validation_errors() {
    let state = test_state().await;
    let pid = std::process::id();

    let (status, body) = request(
        &state,
        "GET",
        &format!("/api/v1/system/processes/{pid}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "details failed: {body}");
    assert_eq!(body["pid"].as_u64(), Some(pid as u64));
    assert!(
        body["user"]
            .as_str()
            .map(|user| !user.is_empty())
            .unwrap_or(false),
        "user must be present: {body}"
    );
    assert!(
        body["threads"].as_u64().map(|threads| threads > 0) == Some(true),
        "thread count must be present: {body}"
    );
    assert!(
        body["parent_pid"].as_u64().is_some(),
        "parent pid must be present: {body}"
    );

    let (status, body) = request(&state, "GET", "/api/v1/system/processes/not-a-pid", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(!body["error"].as_str().unwrap_or_default().is_empty());

    let (status, body) = request(&state, "GET", "/api/v1/system/processes/4294967295", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "unknown pid: {body}");
    assert!(!body["error"].as_str().unwrap_or_default().is_empty());
}

#[tokio::test]
async fn signals_require_confirmation_and_refuse_pid_one() {
    let state = test_state().await;
    let pid = std::process::id();

    let (status, body) = request(
        &state,
        "POST",
        &format!("/api/v1/system/processes/{pid}/signal"),
        Some(serde_json::json!({ "signal": "term" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(!body["error"].as_str().unwrap_or_default().is_empty());

    let (status, body) = request(
        &state,
        "POST",
        "/api/v1/system/processes/1/signal",
        Some(serde_json::json!({ "signal": "kill", "confirm": true })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert!(!body["error"].as_str().unwrap_or_default().is_empty());
}

#[tokio::test]
async fn term_signal_reaches_an_owned_child_process() {
    let state = test_state().await;
    let mut child = match std::process::Command::new("sleep").arg("30").spawn() {
        Ok(child) => child,
        Err(error) => {
            eprintln!("skipping signal delivery test: cannot spawn sleep: {error}");
            return;
        }
    };
    let child_pid = child.id();

    let (status, body) = request(
        &state,
        "POST",
        &format!("/api/v1/system/processes/{child_pid}/signal"),
        Some(serde_json::json!({ "signal": "term", "confirm": true })),
    )
    .await;
    if status != StatusCode::OK {
        let _ = child.kill();
        let _ = child.wait();
    }
    assert_eq!(status, StatusCode::OK, "signal failed: {body}");
    assert_eq!(body["signalled"], true);
    assert_eq!(body["pid"].as_u64(), Some(child_pid as u64));
    assert!(child.wait().is_ok(), "signalled child did not terminate");
}

#[tokio::test]
async fn gpu_absence_is_explicit() {
    let state = test_state().await;
    let (status, body) = request(&state, "GET", "/api/v1/system/overview", None).await;
    assert_eq!(status, StatusCode::OK, "overview failed: {body}");
    let gpu = &body["gpu"];
    if gpu["available"].as_bool().unwrap_or(false) {
        let devices = gpu["devices"].as_array();
        assert!(
            devices.map(|devices| !devices.is_empty()).unwrap_or(false),
            "available GPU must list at least one device: {gpu}"
        );
    } else {
        assert!(
            !gpu["reason"].as_str().unwrap_or_default().is_empty(),
            "unavailable GPU must carry a concrete reason: {gpu}"
        );
    }
}
