//! OAuth callback E2E: authorization URL -> local token exchange -> Vault token
//! -> real authenticated connector call. No real provider, no secret printed.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::AppConfig;

async fn request(
    state: &Arc<AppState>,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> (StatusCode, Value, String) {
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
    let bytes = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        String::from_utf8_lossy(&bytes).to_string(),
    )
}

async fn fake_provider() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .route(
            "/token",
            axum::routing::post(|| async {
                axum::Json(json!({
                    "access_token": "tok-e2e-123",
                    "token_type": "Bearer",
                    "expires_in": 3600,
                    "refresh_token": "refresh-e2e-456",
                    "scope": "read"
                }))
            }),
        )
        .route(
            "/resource",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                let authorized = headers
                    .get("authorization")
                    .and_then(|value| value.to_str().ok())
                    .map(|value| value == "Bearer tok-e2e-123")
                    .unwrap_or(false);
                if authorized {
                    axum::Json(json!({"items": [{"id": 1, "title": "connected"}]}))
                } else {
                    axum::Json(json!({"error": "missing bearer"}))
                }
            }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

#[tokio::test]
async fn oauth_callback_exchanges_code_and_unlocks_real_connector_calls() {
    let workspace = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = workspace.path().join("state");
    config.storage.database_path = workspace.path().join("state/vexelyn.db");
    config.storage.backups_dir = workspace.path().join("state/backups");
    config.computer.session_root = workspace.path().join("state/sessions");
    config.security.allowed_file_roots = vec![workspace.path().to_path_buf()];
    config.security.require_auth = false;
    config.security.allow_private_http = true;
    config.ui.open_browser = false;
    let state = build_state(config).await.unwrap();
    state
        .vault
        .initialize("oauth-test-passphrase")
        .await
        .unwrap();
    state.vault.unlock("oauth-test-passphrase").await.unwrap();
    let provider = fake_provider().await;
    let base = format!("http://{provider}");

    let (status, created, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "OAuth callback app",
            "base_url": base,
            "test_path": "/resource",
            "capabilities": [{ "id": "list", "method": "GET", "path": "/resource" }],
            "oauth": {
                "authorization_url": format!("{base}/authorize"),
                "token_url": format!("{base}/token"),
                "client_id": "client-e2e",
                "scopes": ["read"],
                "redirect_uri": "http://127.0.0.1:1/api/v1/oauth/callback"
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let connector_id = created["app"]["connector_id"].as_str().unwrap().to_owned();

    let (status, start, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/oauth/start"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{start}");
    let state_id = start["state"].as_str().unwrap().to_owned();
    assert!(
        !start.to_string().contains("tok-"),
        "no token before exchange"
    );

    // The real OAuth callback performs the token exchange server-side.
    let (status, _, html) = request(
        &state,
        "GET",
        &format!("/api/v1/oauth/callback?code=code-e2e&state={state_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{html}");
    assert!(html.contains("réussie"), "{html}");
    assert!(
        !html.contains("tok-e2e-123"),
        "token must never be rendered: {html}"
    );

    let (status, connector, _) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{connector_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{connector}");
    assert_eq!(
        connector["connector"]["oauth_connected"], true,
        "{connector}"
    );

    // The connector now calls the provider with the Vault-stored bearer token.
    let (status, tested, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{tested}");
    assert_eq!(tested["ok"], true, "{tested}");
    assert_eq!(tested["app"]["connection_state"], "connected");
    assert!(
        tested["response"]["body_preview"]
            .as_str()
            .unwrap_or_default()
            .contains("connected")
    );
}

async fn refresh_provider() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .route(
            "/token",
            axum::routing::post(
                |form: axum::extract::Form<std::collections::HashMap<String, String>>| async move {
                    let grant = form.0.get("grant_type").cloned().unwrap_or_default();
                    if grant == "refresh_token" {
                        axum::Json(json!({
                            "access_token": "tok-refreshed",
                            "token_type": "Bearer",
                            "expires_in": 3600,
                            "refresh_token": "refresh-2"
                        }))
                    } else {
                        axum::Json(json!({
                            "access_token": "tok-first",
                            "token_type": "Bearer",
                            "expires_in": 3600,
                            "refresh_token": "refresh-1"
                        }))
                    }
                },
            ),
        )
        .route(
            "/resource",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                let authorized = headers
                    .get("authorization")
                    .and_then(|value| value.to_str().ok())
                    .map(|value| value == "Bearer tok-refreshed")
                    .unwrap_or(false);
                axum::Json(json!({ "refreshed": authorized }))
            }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

#[tokio::test]
async fn explicit_refresh_replaces_the_token_and_enables_calls() {
    let workspace = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = workspace.path().join("state");
    config.storage.database_path = workspace.path().join("state/vexelyn.db");
    config.storage.backups_dir = workspace.path().join("state/backups");
    config.computer.session_root = workspace.path().join("state/sessions");
    config.security.allowed_file_roots = vec![workspace.path().to_path_buf()];
    config.security.require_auth = false;
    config.security.allow_private_http = true;
    config.ui.open_browser = false;
    let state = build_state(config).await.unwrap();
    state.vault.initialize("refresh-passphrase").await.unwrap();
    state.vault.unlock("refresh-passphrase").await.unwrap();
    let provider = refresh_provider().await;
    let base = format!("http://{provider}");

    let (status, created, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Refresh app",
            "base_url": base,
            "test_path": "/resource",
            "capabilities": [{ "id": "list", "method": "GET", "path": "/resource" }],
            "oauth": {
                "authorization_url": format!("{base}/authorize"),
                "token_url": format!("{base}/token"),
                "client_id": "client-refresh",
                "scopes": ["read"],
                "redirect_uri": "http://127.0.0.1:1/api/v1/oauth/callback"
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let (_, start, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/oauth/start"),
        Some(json!({})),
    )
    .await;
    let state_id = start["state"].as_str().unwrap().to_owned();
    let (status, _, html) = request(
        &state,
        "GET",
        &format!("/api/v1/oauth/callback?code=code-refresh&state={state_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{html}");

    // Before refresh the provider only accepts tok-refreshed.
    let (_, before, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(before["ok"], true, "{before}");
    assert!(
        before["response"]["body_preview"]
            .as_str()
            .unwrap_or_default()
            .contains("false")
    );

    let (status, refreshed, raw) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/oauth/refresh"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{refreshed}");
    assert_eq!(refreshed["connector"]["oauth_connected"], true);
    assert!(!raw.contains("tok-"), "token must stay in the Vault: {raw}");

    let (_, after, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(after["ok"], true, "{after}");
    assert!(
        after["response"]["body_preview"]
            .as_str()
            .unwrap_or_default()
            .contains("true")
    );
}

async fn revoke_provider() -> (std::net::SocketAddr, Arc<std::sync::atomic::AtomicUsize>) {
    use std::sync::atomic::AtomicUsize;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let revocations = Arc::new(AtomicUsize::new(0));
    let app = axum::Router::new()
        .route(
            "/token",
            axum::routing::post(|| async {
                axum::Json(json!({
                    "access_token": "tok-revoke",
                    "token_type": "Bearer",
                    "expires_in": 3600,
                    "refresh_token": "refresh-revoke"
                }))
            }),
        )
        .route(
            "/resource",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                let authorized = headers
                    .get("authorization")
                    .and_then(|value| value.to_str().ok())
                    .map(|value| value == "Bearer tok-revoke")
                    .unwrap_or(false);
                if authorized {
                    axum::Json(json!({"ok": true}))
                } else {
                    axum::Json(json!({"ok": false}))
                }
            }),
        )
        .route(
            "/revoke",
            axum::routing::post(
                |axum::extract::State(counter): axum::extract::State<
                    Arc<std::sync::atomic::AtomicUsize>,
                >| async move {
                    counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    axum::Json(json!({"revoked": true}))
                },
            ),
        )
        .with_state(revocations.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (address, revocations)
}

#[tokio::test]
async fn revocation_deletes_the_vault_token_and_disables_calls() {
    let workspace = tempfile::tempdir().unwrap();
    let mut config = AppConfig::default();
    config.storage.data_dir = workspace.path().join("state");
    config.storage.database_path = workspace.path().join("state/vexelyn.db");
    config.storage.backups_dir = workspace.path().join("state/backups");
    config.computer.session_root = workspace.path().join("state/sessions");
    config.security.allowed_file_roots = vec![workspace.path().to_path_buf()];
    config.security.require_auth = false;
    config.security.allow_private_http = true;
    config.ui.open_browser = false;
    let state = build_state(config).await.unwrap();
    state.vault.initialize("revoke-passphrase").await.unwrap();
    state.vault.unlock("revoke-passphrase").await.unwrap();
    let (provider, revocations) = revoke_provider().await;
    let base = format!("http://{provider}");

    let (status, created, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Revoke app",
            "base_url": base,
            "test_path": "/resource",
            "capabilities": [{ "id": "check", "method": "GET", "path": "/resource" }],
            "oauth": {
                "authorization_url": format!("{base}/authorize"),
                "token_url": format!("{base}/token"),
                "revocation_url": format!("{base}/revoke"),
                "client_id": "client-revoke",
                "scopes": ["read"],
                "redirect_uri": "http://127.0.0.1:1/api/v1/oauth/callback"
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();
    let (_, start, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/oauth/start"),
        Some(json!({})),
    )
    .await;
    let state_id = start["state"].as_str().unwrap().to_owned();
    let (status, _, _) = request(
        &state,
        "GET",
        &format!("/api/v1/oauth/callback?code=code-revoke&state={state_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (_, before, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(before["ok"], true, "{before}");

    let (status, revoked, raw) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/oauth/revoke"),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revocations.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(revoked["connector"]["oauth_connected"], false);
    assert_eq!(revoked["connector"]["auth_configured"], false);
    assert_eq!(revoked["app"]["connection_state"], "disconnected");
    assert!(
        !raw.contains("tok-"),
        "token must be deleted, not returned: {raw}"
    );

    let (_, after, _) = request(
        &state,
        "POST",
        &format!("/api/v1/ecosystem/apps/{app_id}/test"),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        after["response"]["body_preview"]
            .as_str()
            .unwrap_or_default()
            .contains("false"),
        true,
        "{after}"
    );
}
