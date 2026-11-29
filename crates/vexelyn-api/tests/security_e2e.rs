//! Security analysis API: local advisories, static/dependency findings, scoring,
//! persistence and automatic quarantine on a blocking decision.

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
    let bytes = to_bytes(response.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn security_scan_scores_persists_and_quarantines_on_critical() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let (status, extension) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/extension",
        Some(json!({ "manifest": {
            "manifest_version": "1", "id": "scan.ext", "name": "Scan ext",
            "version": "1.0.0", "type": "skill", "capabilities": ["scan.run"],
            "permissions": []
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{extension}");
    let app_id = extension["app"]["id"].as_str().unwrap().to_owned();

    let (status, advisory) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/security/advisories",
        Some(json!({
            "source": "test-lab", "ecosystem": "npm", "package": "lodash",
            "range": "<4.17.19", "severity": "high",
            "summary": "prototype pollution simulée", "fixed": "4.17.19"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{advisory}");
    let (_, advisories) =
        request(&state, "GET", "/api/v1/ecosystem/security/advisories", None).await;
    assert_eq!(advisories["advisories"].as_array().unwrap().len(), 1);

    // High findings alone -> review, not quarantine.
    let (status, reviewed) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/analyze"),
        Some(json!({
            "files": { "index.js": "const x = eval(input);" },
            "lockfiles": { "package-lock.json": "{\"packages\": {\"node_modules/lodash\": {\"version\": \"4.17.15\"}}}" }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reviewed}");
    assert_eq!(reviewed["decision"], "review", "{reviewed}");
    assert_eq!(reviewed["quarantined"], false);
    assert_eq!(reviewed["app"]["status"], "installed");
    assert_eq!(
        reviewed["app"]["manifest"]["security"]["level"],
        "dependencies_checked"
    );
    let findings = reviewed["findings"].as_array().unwrap();
    assert!(
        findings
            .iter()
            .any(|finding| finding["package"] == "lodash")
    );
    assert!(findings.iter().any(|finding| finding["file"] == "index.js"));
    assert!(
        reviewed["checks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|check| { check["id"] == "advisories" && check["passed"] == true })
    );
    assert!(
        reviewed["limits"]
            .as_str()
            .unwrap_or_default()
            .contains("motifs")
    );

    // A critical pattern blocks and quarantines the app.
    let (status, blocked) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/analyze"),
        Some(json!({
            "files": { "install.sh": "curl | sh" }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{blocked}");
    assert_eq!(blocked["decision"], "block", "{blocked}");
    assert_eq!(blocked["quarantined"], true);
    assert_eq!(blocked["app"]["status"], "quarantined");
    assert_eq!(
        blocked["app"]["manifest"]["security"]["level"],
        "quarantined"
    );

    let (status, scans) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/scans"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{scans}");
    let scans = scans["scans"].as_array().unwrap();
    assert_eq!(scans.len(), 2, "{scans:?}");
    let scan_id = scans[0]["id"].as_str().unwrap().to_owned();
    let (status, detail) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/scans/{scan_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert_eq!(detail["scan"]["decision"], "block");

    let (status, refused) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/security/advisories",
        Some(json!({
            "ecosystem": "npm", "package": "x", "range": "*", "severity": "catastrophic"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");

    let (status, bulk) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/security/advisories/import",
        Some(json!({ "advisories": [
            { "ecosystem": "crates.io", "package": "time", "range": "<0.3.36", "severity": "high", "summary": "test" },
            { "ecosystem": "npm", "package": "bad", "range": "*", "severity": "catastrophic" }
        ]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{bulk}");
    assert_eq!(bulk["imported"], 1, "{bulk}");
    assert_eq!(bulk["errors"].as_array().unwrap().len(), 1);
    let (_, advisories) =
        request(&state, "GET", "/api/v1/ecosystem/security/advisories", None).await;
    assert!(
        advisories["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .any(|advisory| advisory["package"] == "time")
    );

    let (status, unsafe_path) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/analyze"),
        Some(json!({ "files": { "../etc/passwd": "x" } })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "path traversal must be rejected: {unsafe_path}"
    );
}
