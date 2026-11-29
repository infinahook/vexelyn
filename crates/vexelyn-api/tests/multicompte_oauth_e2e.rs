//! OAuth multi-account E2E: two independent accounts for one app, separate
//! connectors/tokens, default selection and per-account revocation.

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

async fn provider() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = axum::Router::new()
        .route(
            "/token",
            axum::routing::post(|| async {
                axum::Json(json!({
                    "access_token": "multi-token",
                    "token_type": "Bearer",
                    "expires_in": 3600,
                    "refresh_token": "multi-refresh"
                }))
            }),
        )
        .route(
            "/resource",
            axum::routing::get(|headers: axum::http::HeaderMap| async move {
                let ok = headers
                    .get("authorization")
                    .and_then(|value| value.to_str().ok())
                    .map(|value| value == "Bearer multi-token")
                    .unwrap_or(false);
                axum::Json(json!({ "ok": ok }))
            }),
        );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

#[tokio::test]
async fn two_oauth_accounts_are_isolated_and_individually_revocable() {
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
    state.vault.initialize("multi-pass").await.unwrap();
    state.vault.unlock("multi-pass").await.unwrap();
    let address = provider().await;
    let base = format!("http://{address}");

    let (status, created, _) = request(
        &state,
        "POST",
        "/api/v1/ecosystem/apps/connector",
        Some(json!({
            "name": "Multi OAuth", "base_url": base, "test_path": "/resource",
            "capabilities": [{ "id": "me", "method": "GET", "path": "/resource" }],
            "oauth": {
                "authorization_url": format!("{base}/authorize"),
                "token_url": format!("{base}/token"),
                "client_id": "multi-client", "scopes": ["read"],
                "redirect_uri": "http://127.0.0.1:1/api/v1/oauth/callback"
            }
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let mut accounts = Vec::new();
    for (label, remote) in [("perso", "remote-1"), ("pro", "remote-2")] {
        let (status, added, _) = request(
            &state,
            "POST",
            &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
            Some(json!({ "label": label, "remote_account_id": remote })),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{added}");
        let account_id = added["account"]["id"].as_str().unwrap().to_owned();
        let connector_id = added["connector"]["id"].as_str().unwrap().to_owned();
        let (status, start, _) = request(
            &state,
            "POST",
            &format!("/api/v1/ecosystem/apps/{app_id}/accounts/{account_id}/oauth/start"),
            Some(json!({})),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{start}");
        let state_id = start["state"].as_str().unwrap().to_owned();
        let (status, _, html) = request(
            &state,
            "GET",
            &format!("/api/v1/oauth/callback?code=code-{label}&state={state_id}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{html}");
        assert!(!html.contains("multi-token"), "token must not be rendered");
        accounts.push((account_id, connector_id));
    }

    let (status, listed, _) = request(
        &state,
        "GET",
        &format!("/api/v1/ecosystem/apps/{app_id}/accounts"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{listed}");
    assert_eq!(listed["count"], 2);
    let items = listed["accounts"].as_array().unwrap();
    assert!(
        items
            .iter()
            .all(|item| item["account"]["status"] == "connected")
    );
    let connector_ids: std::collections::HashSet<&str> = items
        .iter()
        .map(|item| item["account"]["connector_id"].as_str().unwrap())
        .collect();
    assert_eq!(connector_ids.len(), 2, "each account has its own connector");
    for item in items {
        assert_eq!(item["connector"]["oauth_connected"], true, "{item}");
    }

    // Default selection is explicit and does not move credentials.
    let (status, _, _) = request(
        &state,
        "POST",
        &format!(
            "/api/v1/ecosystem/apps/{app_id}/accounts/{}/default",
            accounts[1].0
        ),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Revoking account #1 must not affect account #2's credentials.
    let (status, revoked, _) = request(
        &state,
        "POST",
        &format!(
            "/api/v1/ecosystem/apps/{app_id}/accounts/{}/revoke",
            accounts[0].0
        ),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["account"]["status"], "revoked");
    let (_, first_view, _) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{}", accounts[0].1),
        None,
    )
    .await;
    let (_, second_view, _) = request(
        &state,
        "GET",
        &format!("/api/v1/connectors/{}", accounts[1].1),
        None,
    )
    .await;
    assert_eq!(first_view["connector"]["oauth_connected"], false);
    assert_eq!(second_view["connector"]["oauth_connected"], true);
}
