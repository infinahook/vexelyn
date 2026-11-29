//! App Ecosystem E2E: register a REST connector app, verify a real connection to
//! a local HTTP service, list capabilities, import OpenAPI, uninstall cleanly.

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
    config.security.allow_private_http = true;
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

async fn serve_echo() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .route(
            "/",
            axum::routing::get(|| async { axum::Json(json!({"root": true})) }),
        )
        .route(
            "/health",
            axum::routing::get(|| async { axum::Json(json!({"ok": true})) }),
        )
        .route(
            "/items",
            axum::routing::get(|| async { axum::Json(json!([{"id": 1, "title": "first"}])) }),
        )
        .route(
            "/repos",
            axum::routing::get(|| async { axum::Json(json!([{"name": "demo", "commits": []}])) }),
        )
        .route(
            "/graphql",
            axum::routing::post(
                |axum::Json(body): axum::Json<serde_json::Value>| async move {
                    axum::Json(json!({"data": {"echo": body}}))
                },
            ),
        )
        .route(
            "/flaky",
            axum::routing::get(|| async {
                static CALLS: std::sync::atomic::AtomicUsize =
                    std::sync::atomic::AtomicUsize::new(0);
                let call = CALLS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if call < 2 {
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        axum::Json(json!({"flaky": true})),
                    )
                } else {
                    (StatusCode::OK, axum::Json(json!({"recovered": true})))
                }
            }),
        )
        .route(
            "/header",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                let ok = headers
                    .get("x-api-key")
                    .and_then(|value| value.to_str().ok())
                    .map(|value| value == "right-key")
                    .unwrap_or(false);
                axum::Json(json!({"ok": ok}))
            }),
        );
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    address
}

#[tokio::test]
async fn connector_app_is_registered_connected_and_removed() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let base_url = format!("http://{address}");

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Echo local", "description": "service local de test", "category": "developer",
            "base_url": base_url, "test_path": "/health",
            "capabilities": [
                { "id": "list_items", "method": "GET", "path": "/items", "description": "Liste" },
                { "id": "health", "method": "GET", "path": "/health" }
            ]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let connector_id = created["app"]["connector_id"].as_str().unwrap().to_owned();
    assert_eq!(created["app"]["status"], "installed");
    assert_eq!(created["app"]["connection_state"], "disconnected");

    let (status, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["ok"], true, "{tested}");
    assert_eq!(tested["app"]["connection_state"], "connected");
    assert_eq!(tested["response"]["status"], 200);

    let (status, listed) = request(
        &state,
        "GET",
        "/api/v1/ecosystem/apps?q=echo&kind=connector",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(listed["count"], 1);

    let (status, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/capabilities"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{caps}");
    let capabilities = caps["capabilities"].as_array().unwrap();
    assert_eq!(capabilities.len(), 2);
    assert!(
        capabilities
            .iter()
            .all(|capability| capability["tool"] == "connector.request")
    );
    assert!(
        capabilities
            .iter()
            .all(|capability| capability["executable"] == true)
    );
    assert_eq!(caps["connected"], true);

    let (status, overview) = request(&state, "GET", "/api/v1/ecosystem/overview", None).await;
    assert_eq!(status, StatusCode::OK, "{overview}");
    assert_eq!(overview["apps"]["total"], 1);
    assert_eq!(overview["apps"]["connected"], 1);
    assert_eq!(overview["connectors"], 1);

    let (status, detail) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{detail}");
    assert!(!detail["versions"].as_array().unwrap().is_empty());
    assert!(
        detail["events"]
            .as_array()
            .unwrap()
            .iter()
            .any(|event| event["kind"] == "connected")
    );

    let (status, removed) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/uninstall"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    assert_eq!(removed["removed"], true);
    let (status, _) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{connector_id}"),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "connector must be deleted with the app"
    );
}

#[tokio::test]
async fn openapi_document_generates_and_installs_an_app() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let document = json!({
        "openapi": "3.0.0",
        "info": { "title": "Local items API", "version": "2.0.0" },
        "servers": [{ "url": format!("http://{address}") }],
        "paths": { "/items": { "get": { "operationId": "list_items", "summary": "Liste" } } }
    });
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/from-openapi",
        Some(json!({ "document": document })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    assert_eq!(created["app"]["name"], "Local items API");
    assert_eq!(created["app"]["version"], "2.0.0");
    assert_eq!(created["app"]["capabilities"], json!(["list_items"]));
    assert_eq!(created["app"]["tags"], json!(["generated", "openapi"]));

    let (status, tested) = request(
        &state,
        "POST",
        &format!(
            "/api/v1/ecosystem/apps/{}/test",
            created["app"]["id"].as_str().unwrap()
        ),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["ok"], true);

    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/from-openapi",
        Some(json!({ "document": { "paths": {} } })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "an empty document is rejected"
    );
}

#[tokio::test]
async fn validation_levels_are_honest_and_intelligence_explains_issues() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Untested service", "base_url": format!("http://{address}"),
            "test_path": "/health",
            "capabilities": [{ "id": "health", "method": "GET", "path": "/health" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let (status, intelligence) =
        request(&state, "GET", "/api/v1/ecosystem/intelligence", None).await;
    assert_eq!(status, StatusCode::OK, "{intelligence}");
    let issue_kinds: Vec<&str> = intelligence["issues"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|issue| issue["kind"].as_str())
        .collect();
    assert!(
        issue_kinds.contains(&"connection_untested"),
        "{intelligence}"
    );
    assert!(
        intelligence["recommendations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|recommendation| recommendation["action"] == "test")
    );
    assert_eq!(intelligence["coverage"]["connected_capabilities"], 0);

    // Verification runs the real probe; the level reflects what actually passed.
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/verify"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["level"], "integration_tested", "{verified}");
    let checks = verified["checks"].as_array().unwrap();
    assert!(
        checks
            .iter()
            .all(|check| check["id"] == "signature" || check["passed"] == true),
        "{verified}"
    );
    assert_eq!(
        verified["app"]["manifest"]["validation"]["level"],
        "integration_tested"
    );

    let (status, history) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/validations"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    assert_eq!(history["validations"][0]["level"], "integration_tested");

    let (_, intelligence) = request(&state, "GET", "/api/v1/ecosystem/intelligence", None).await;
    assert_eq!(intelligence["coverage"]["connected_capabilities"], 1);

    // An extension without a runtime integration cannot go above security_checked.
    let (status, extension) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/extension",
        Some(json!({ "manifest": {
            "manifest_version": "1", "id": "notes.reader", "name": "Notes reader",
            "version": "1.0.0", "type": "skill", "capabilities": ["notes.read"],
            "permissions": [], "dependencies": []
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{extension}");
    let extension_app = extension["app"]["id"].as_str().unwrap().to_owned();
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{extension_app}/verify"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    assert_eq!(verified["level"], "security_checked", "{verified}");
    assert_eq!(
        verified["checks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|check| check["id"] == "integration")
            .unwrap()["passed"],
        false
    );
}

#[tokio::test]
async fn discover_lists_catalog_and_refuses_unsigned_install() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let entry = workspace.path().join("state/marketplace/local-tool");
    std::fs::create_dir_all(&entry).unwrap();
    std::fs::write(
        entry.join("plugin.json"),
        serde_json::to_string(&json!({
            "name": "Local tool", "version": "1.2.3", "description": "plugin local de test"
        }))
        .unwrap(),
    )
    .unwrap();

    let (status, discover) = request(&state, "GET", "/api/v1/ecosystem/discover", None).await;
    assert_eq!(status, StatusCode::OK, "{discover}");
    let entries = discover["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 1, "{discover}");
    assert_eq!(entries[0]["name"], "Local tool");
    assert_eq!(entries[0]["signed"], false);
    assert_eq!(entries[0]["install_allowed"], false);
    assert_eq!(entries[0]["installed"], false);

    // The real installer refuses an unsigned plugin; no fake success.
    let (status, install) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/discover/local-tool/install",
        Some(json!({})),
    )
    .await;
    assert_ne!(status, StatusCode::OK, "{install}");
    assert!(install["error"].is_object(), "{install}");

    let (status, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/discover/..%2Fetc/install",
        Some(json!({})),
    )
    .await;
    assert!(
        status.is_client_error(),
        "path traversal must be rejected: {status}"
    );
}

#[tokio::test]
async fn manifest_export_and_import_round_trip_without_secrets() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Exportable app", "description": "export test", "category": "developer",
            "base_url": format!("http://{address}"), "test_path": "/health",
            "capabilities": [{ "id": "health", "method": "GET", "path": "/health", "description": "Santé" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let (status, exported) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/export"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{exported}");
    assert_eq!(exported["format"], "vexelyn.app/v1");
    assert_eq!(exported["app"]["name"], "Exportable app");
    assert_eq!(exported["app"]["capabilities"], json!(["health"]));
    assert!(exported["manifest"]["auth"]["kind"] == "none");
    assert!(
        !exported.to_string().contains("api_key\":"),
        "no secret in export"
    );

    let (status, imported) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/import",
        Some(json!({ "document": exported })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{imported}");
    assert_eq!(imported["imported"], true);
    assert_eq!(imported["kind"], "connector");
    let imported_id = imported["app"]["id"].as_str().unwrap().to_owned();
    assert_ne!(imported_id, app_id);
    assert_eq!(imported["app"]["capabilities"], json!(["health"]));
    let (status, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{imported_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tested["ok"], true);

    // Extension round-trip: export, uninstall (deletes the extension), re-import.
    let (status, extension) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/extension",
        Some(json!({ "manifest": {
            "manifest_version": "1", "id": "roundtrip.ext", "name": "Roundtrip ext",
            "version": "1.0.0", "type": "skill", "capabilities": ["roundtrip.run"],
            "permissions": [], "dependencies": []
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{extension}");
    let extension_app_id = extension["app"]["id"].as_str().unwrap().to_owned();
    let (_, exported) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{extension_app_id}/export"),
        None,
    )
    .await;
    assert_eq!(exported["format"], "vexelyn.app/v1");
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{extension_app_id}/uninstall"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, imported) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/import",
        Some(json!({ "document": exported })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{imported}");
    assert_eq!(imported["kind"], "extension");

    let (status, _rejected) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/import",
        Some(json!({ "document": { "app": { "kind": "connector" }, "manifest": {} } })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "missing format must be rejected"
    );

    let (status, _rejected) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/import",
        Some(json!({ "document": {
            "format": "vexelyn.app/v1",
            "app": { "kind": "plugin", "name": "x" },
            "manifest": {}
        }})),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "plugin import is refused explicitly"
    );
}

#[tokio::test]
async fn github_reference_manifest_imports_and_connects_locally() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let document: serde_json::Value = serde_json::from_str(include_str!(
        "../../../docs/ecosystem/examples/github-app.json"
    ))
    .unwrap();
    // The reference manifest targets api.github.com; for the isolated test we
    // override it with the local service only (no network, no credentials).
    let (status, imported) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/import",
        Some(json!({
            "document": document,
            "base_url": format!("http://{address}"),
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{imported}");
    assert_eq!(imported["kind"], "connector");
    assert_eq!(imported["app"]["name"], "GitHub");
    assert_eq!(
        imported["app"]["capabilities"],
        json!(["get_repo", "list_commits"])
    );
    let app_id = imported["app"]["id"].as_str().unwrap().to_owned();
    let (status, verified) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/verify"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{verified}");
    let checks = verified["checks"].as_array().unwrap();
    // No Vault reference was provided: the credential check must fail honestly.
    assert_eq!(
        checks
            .iter()
            .find(|check| check["id"] == "credential")
            .unwrap()["passed"],
        false
    );
    assert_eq!(verified["level"], "manifest_validated", "{verified}");
}

#[tokio::test]
async fn oauth_app_start_delegates_to_the_connector_manager() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "OAuth app",
            "base_url": "https://oauth.example.test/api",
            "capabilities": [{ "id": "me", "method": "GET", "path": "/me" }],
            "oauth": {
                "authorization_url": "https://oauth.example.test/authorize",
                "token_url": "https://oauth.example.test/token",
                "client_id": "public-client",
                "scopes": ["read:profile"]
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    assert_eq!(created["app"]["auth_kind"], "oauth");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    assert!(
        created["app"]["manifest"]["auth"]["oauth"]["client_id"] == "public-client",
        "{created}"
    );
    assert!(
        created["app"]["manifest"]["auth"]["oauth"]["client_secret_ref"].is_null(),
        "no client secret was provided"
    );

    let (status, start) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/oauth/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{start}");
    let url = start["authorization_url"].as_str().unwrap();
    assert!(
        url.starts_with("https://oauth.example.test/authorize?"),
        "{url}"
    );
    assert!(url.contains("client_id=public-client"), "{url}");
    assert!(url.contains("code_challenge="), "PKCE must be used: {url}");
    assert!(url.contains("state="), "{url}");
    assert!(!start.to_string().contains("client_secret"), "{start}");
}

#[tokio::test]
async fn api_key_header_authentication_is_sent_from_the_vault() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    state.vault.initialize("header-passphrase").await.unwrap();
    state.vault.unlock("header-passphrase").await.unwrap();
    let address = serve_echo().await;

    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Header app",
            "base_url": format!("http://{address}"),
            "test_path": "/header",
            "api_key": "right-key",
            "api_key_header": "X-API-Key",
            "capabilities": [{ "id": "check", "method": "GET", "path": "/header" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    assert_eq!(created["app"]["manifest"]["auth"]["header"], "X-API-Key");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let (status, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tested["ok"], true, "{tested}");
    assert!(
        tested["response"]["body_preview"]
            .as_str()
            .unwrap_or_default()
            .contains("true")
    );

    let (status, wrong) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Wrong header app",
            "base_url": format!("http://{address}"),
            "test_path": "/header",
            "api_key": "wrong-key",
            "api_key_header": "X-API-Key",
            "capabilities": [{ "id": "check", "method": "GET", "path": "/header" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{wrong}");
    let wrong_id = wrong["app"]["id"].as_str().unwrap().to_owned();
    let (_, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{wrong_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        tested["ok"], true,
        "HTTP 200 is still a reachable endpoint: {tested}"
    );
    assert!(
        tested["response"]["body_preview"]
            .as_str()
            .unwrap_or_default()
            .contains("false")
    );
}

#[tokio::test]
async fn manifest_validation_endpoint_checks_without_installing() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let document: serde_json::Value = serde_json::from_str(include_str!(
        "../../../docs/ecosystem/examples/github-app.json"
    ))
    .unwrap();
    let (status, checked) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/validate",
        Some(json!({ "document": document })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{checked}");
    assert_eq!(checked["valid"], true, "{checked}");

    let (status, rejected) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/validate",
        Some(json!({ "document": {
            "format": "vexelyn.app/v1",
            "app": { "name": "Bad", "kind": "connector" },
            "manifest": { "base_url": "ftp://x", "capabilities": [{ "id": "a", "method": "GET" }] }
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rejected}");
    assert_eq!(rejected["valid"], false, "{rejected}");
    let errors = rejected["errors"].as_array().unwrap();
    assert!(errors.len() >= 2, "{rejected}");

    let (_, listed) = request(&state, "GET", "/api/v1/ecosystem/apps", None).await;
    assert_eq!(listed["count"], 0, "validation must not install anything");

    // Static warnings: destructive method and sensitive extension permission.
    let (status, warned) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/validate",
        Some(json!({ "document": {
            "format": "vexelyn.app/v1",
            "app": { "name": "Risky", "kind": "connector" },
            "manifest": {
                "base_url": "https://risky.example.test",
                "capabilities": [{ "id": "drop", "method": "DELETE", "path": "/data" }]
            }
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{warned}");
    assert_eq!(warned["valid"], true, "{warned}");
    assert!(
        warned["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning.as_str().unwrap_or_default().contains("DELETE")),
        "{warned}"
    );

    let (_, warned) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/validate",
        Some(json!({ "document": {
            "format": "vexelyn.app/v1",
            "app": { "name": "Risky ext", "kind": "extension" },
            "manifest": {
                "manifest_version": "1", "id": "risky.ext", "name": "Risky ext",
                "version": "1.0.0", "type": "skill", "capabilities": ["x"],
                "permissions": ["filesystem.write"]
            }
        }})),
    )
    .await;
    assert!(
        warned["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning.as_str().unwrap_or_default().contains("sensible")),
        "{warned}"
    );
}

#[tokio::test]
async fn bulk_export_and_import_restores_connector_and_extension() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, connector) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Bulk connector", "base_url": format!("http://{address}"),
            "test_path": "/health",
            "capabilities": [{ "id": "health", "method": "GET", "path": "/health" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{connector}");
    let connector_app = connector["app"]["id"].as_str().unwrap().to_owned();
    let (status, extension) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/extension",
        Some(json!({ "manifest": {
            "manifest_version": "1", "id": "bulk.ext", "name": "Bulk ext",
            "version": "1.0.0", "type": "skill", "capabilities": ["bulk.run"],
            "permissions": [], "dependencies": []
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{extension}");
    let extension_app = extension["app"]["id"].as_str().unwrap().to_owned();

    let (_, exported) = request(&state, "GET", "/api/v1/ecosystem/apps/export", None).await;
    assert_eq!(exported["count"], 2, "{exported}");
    assert_eq!(exported["format"], "vexelyn.apps/v1");

    for app_id in [&connector_app, &extension_app] {
        let (status, _) = request(
            &state,
            "POST",
            &format!("/api/v1/ecosystem/apps/{app_id}/uninstall"),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
    }
    let (_, empty) = request(&state, "GET", "/api/v1/ecosystem/apps", None).await;
    assert_eq!(empty["count"], 0);

    let (status, imported) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/import-bulk",
        Some(json!({ "document": exported, "base_url": format!("http://{address}") })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{imported}");
    assert_eq!(imported["imported_count"], 2, "{imported}");
    assert_eq!(imported["skipped_count"], 0, "{imported}");
    let (_, restored) = request(&state, "GET", "/api/v1/ecosystem/apps", None).await;
    assert_eq!(restored["count"], 2);
    let names: Vec<&str> = restored["apps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|app| app["name"].as_str())
        .collect();
    assert!(names.contains(&"Bulk connector"));
    assert!(names.contains(&"Bulk ext"));

    let (status, refused) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/import-bulk",
        Some(json!({ "document": { "apps": [] } })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
}

#[tokio::test]
async fn quarantine_is_a_real_kill_switch() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Quarantine app", "base_url": format!("http://{address}"),
            "test_path": "/health",
            "capabilities": [{ "id": "health", "method": "GET", "path": "/health" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let connector_id = created["app"]["connector_id"].as_str().unwrap().to_owned();
    let (_, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(tested["ok"], true, "{tested}");
    let (_, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/capabilities"),
        None,
    )
    .await;
    assert_eq!(caps["capabilities"][0]["executable"], true, "{caps}");

    let (status, quarantined) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/quarantine"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{quarantined}");
    assert_eq!(quarantined["app"]["status"], "quarantined");
    let (_, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/capabilities"),
        None,
    )
    .await;
    assert_eq!(caps["capabilities"][0]["executable"], false, "{caps}");
    assert!(
        caps["capabilities"][0]["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("quarantaine")
    );
    let (_, connector) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{connector_id}"),
        None,
    )
    .await;
    assert_eq!(connector["connector"]["enabled"], false, "{connector}");

    // Restoring re-enables the connector but the connection must be tested again.
    let (status, restored) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/restore"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{restored}");
    assert_eq!(restored["app"]["status"], "installed");
    let (_, retested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(retested["ok"], true, "{retested}");
    let (_, caps) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/capabilities"),
        None,
    )
    .await;
    assert_eq!(caps["capabilities"][0]["executable"], true, "{caps}");
}

#[tokio::test]
async fn connector_rate_limit_is_enforced_and_expires() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Throttled app", "base_url": format!("http://{address}"),
            "test_path": "/health", "min_interval_ms": 400,
            "capabilities": [{ "id": "health", "method": "GET", "path": "/health" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    assert_eq!(created["app"]["manifest"]["min_interval_ms"], 400);
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let (_, first) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(first["ok"], true, "{first}");
    let (_, second) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(second["ok"], false, "{second}");
    assert!(
        second["error"]
            .as_str()
            .unwrap_or_default()
            .contains("rate limited"),
        "{second}"
    );
    assert_eq!(second["app"]["status"], "failed");

    tokio::time::sleep(std::time::Duration::from_millis(450)).await;
    let (_, third) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(third["ok"], true, "the limit must expire: {third}");
}

#[tokio::test]
async fn transient_503_is_retried_for_get_requests() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Flaky app", "base_url": format!("http://{address}"),
            "test_path": "/flaky",
            "capabilities": [{ "id": "flaky", "method": "GET", "path": "/flaky" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let (_, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(tested["ok"], true, "two 503 must be retried: {tested}");
    assert_eq!(tested["response"]["status"], 200, "{tested}");
    assert!(
        tested["response"]["body_preview"]
            .as_str()
            .unwrap_or_default()
            .contains("recovered")
    );
}

#[tokio::test]
async fn intelligence_recommends_signed_marketplace_entries() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let entry = workspace.path().join("state/marketplace/signed-tool");
    std::fs::create_dir_all(&entry).unwrap();
    std::fs::write(
        entry.join("plugin.json"),
        serde_json::to_string(&json!({
            "name": "Signed tool", "version": "1.0.0", "description": "signé"
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(entry.join("plugin.sig"), b"signature").unwrap();

    let (status, intelligence) =
        request(&state, "GET", "/api/v1/ecosystem/intelligence", None).await;
    assert_eq!(status, StatusCode::OK, "{intelligence}");
    let recommendations = intelligence["recommendations"].as_array().unwrap();
    assert!(
        recommendations.iter().any(|recommendation| {
            recommendation["action"] == "install"
                && recommendation["app"] == "Signed tool"
                && recommendation["reason"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("signée")
        }),
        "{intelligence}"
    );
    // Recommendation only: nothing installed or registered.
    let (_, listed) = request(&state, "GET", "/api/v1/ecosystem/apps", None).await;
    assert_eq!(listed["count"], 0);
}

#[tokio::test]
async fn graphql_requests_go_through_policy_and_approval() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "GraphQL app", "base_url": format!("http://{address}"),
            "test_path": "/health", "graphql_path": "/graphql",
            "capabilities": [{ "id": "me", "method": "POST", "path": "/graphql" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let (status, gated) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/graphql"),
        Some(json!({ "query": "{ me { id } }" })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{gated}");
    assert_eq!(gated["error"]["code"], "approval_required", "{gated}");
    let (_, pending) = request(&state, "GET", "/api/v1/approvals?status=pending", None).await;
    let approval_id = pending["approvals"].as_array().unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (status, _) = request(
        &state,
        "POST",
        &format!("/api/v1/approvals/{approval_id}/approve"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    let (status, executed) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/graphql"),
        Some(json!({ "query": "{ me { id } }", "approval_id": approval_id })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{executed}");
    let echo = executed["result"]["response"]["body"]
        .as_str()
        .unwrap_or_default();
    assert!(echo.contains("me { id }"), "{executed}");
}

#[tokio::test]
async fn connector_apps_support_multiple_accounts_with_own_connectors() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    let address = serve_echo().await;
    let (status, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Team app", "base_url": format!("http://{address}"),
            "test_path": "/health",
            "capabilities": [{ "id": "health", "method": "GET", "path": "/health" }]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let (status, added) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
        Some(json!({ "label": "team-b" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{added}");
    let account_id = added["account"]["id"].as_str().unwrap().to_owned();
    let account_connector = added["connector"]["id"].as_str().unwrap().to_owned();
    assert_eq!(added["account"]["label"], "team-b");
    assert_eq!(added["connector"]["name"], "Team app (team-b)");

    let (status, listed) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(listed["count"], 1, "{listed}");
    assert_eq!(listed["accounts"][0]["account"]["label"], "team-b");

    let (status, tested) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{account_connector}/test"),
        None,
    )
    .await;
    // test is POST; verify through the test endpoint instead
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "{tested}");
    let (status, tested) = request(
        &state,
        "POST",
        &format!("/api/v1/connectors/{account_connector}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["response"]["status"], 200, "{tested}");

    let (status, oauth) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts/{account_id}/oauth/start"),
        Some(json!({})),
    )
    .await;
    assert!(
        status.is_client_error(),
        "no OAuth config on this app: {oauth}"
    );

    let (status, removed) = request(
        &state,
        "DELETE",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts/{account_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{removed}");
    let (_, listed) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
        None,
    )
    .await;
    assert_eq!(listed["count"], 0);
    let (status, _) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{account_connector}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let (status, extension) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/extension",
        Some(json!({ "manifest": {
            "manifest_version": "1", "id": "accounts.ext", "name": "Accounts ext",
            "version": "1.0.0", "type": "skill", "capabilities": ["x"], "permissions": []
        }})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{extension}");
    let extension_app = extension["app"]["id"].as_str().unwrap().to_owned();
    let (status, refused) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{extension_app}/accounts"),
        Some(json!({ "label": "nope" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{refused}");
}

#[tokio::test]
async fn account_metadata_default_disconnect_and_revoke() {
    let workspace = tempfile::tempdir().unwrap();
    let state = state_in(workspace.path()).await;
    state.vault.initialize("accounts-pass").await.unwrap();
    state.vault.unlock("accounts-pass").await.unwrap();
    let address = serve_echo().await;
    let (_, created) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Accounts app", "base_url": format!("http://{address}"),
            "test_path": "/health",
            "capabilities": [{ "id": "health", "method": "GET", "path": "/health" }]
        })),
    )
    .await;
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let (status, first) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
        Some(json!({
            "label": "perso", "api_key": "key-one", "make_default": true,
            "remote_account_id": "remote-1", "display_name": "Compte perso",
            "scopes": ["repo:read"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let first_id = first["account"]["id"].as_str().unwrap().to_owned();
    assert_eq!(first["account"]["remote_account_id"], "remote-1");
    assert_eq!(first["account"]["display_name"], "Compte perso");
    assert_eq!(first["account"]["scopes"], json!(["repo:read"]));
    assert_eq!(first["account"]["status"], "connected");
    assert_eq!(first["account"]["is_default"], true);

    let (status, second) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
        Some(json!({ "label": "pro", "api_key": "key-two" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{second}");
    let second_id = second["account"]["id"].as_str().unwrap().to_owned();
    let (status, switched) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts/{second_id}/default"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{switched}");
    let (_, listed) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
        None,
    )
    .await;
    let accounts = listed["accounts"].as_array().unwrap();
    let by_id = |id: &str| {
        accounts
            .iter()
            .find(|item| item["account"]["id"] == id)
            .unwrap()
    };
    assert_eq!(by_id(&first_id)["account"]["is_default"], false);
    assert_eq!(by_id(&second_id)["account"]["is_default"], true);

    // Disconnect removes the Vault secret for that account only.
    let (status, disconnected) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts/{first_id}/disconnect"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{disconnected}");
    assert_eq!(disconnected["account"]["status"], "disconnected");
    let first_connector = first["connector"]["id"].as_str().unwrap();
    let (_, view) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{first_connector}"),
        None,
    )
    .await;
    assert_eq!(view["connector"]["auth_configured"], false, "{view}");
    let (_, second_view) = request(
        &state,
        "GET",
        &format!(
            "/api/v1/connectors/{}",
            second["connector"]["id"].as_str().unwrap()
        ),
        None,
    )
    .await;
    assert_eq!(second_view["connector"]["auth_configured"], true);

    // Revoke marks the account revoked, even without a provider endpoint.
    let (status, revoked) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts/{second_id}/revoke"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["account"]["status"], "revoked");
    assert!(revoked["account"]["revoked_at"].is_string());
    let (_, view) = request(
        &state,
        "GET",
        &format!(
            "/api/v1/connectors/{}",
            second["connector"]["id"].as_str().unwrap()
        ),
        None,
    )
    .await;
    assert_eq!(view["connector"]["auth_configured"], false);
}
