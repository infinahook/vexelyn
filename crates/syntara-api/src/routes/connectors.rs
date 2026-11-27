use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use syntara_connectors::manager::{ConnectorConfig, ConnectorKind, OAuthConfig};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/connectors", get(list).post(create))
        .route("/connectors/kinds", get(kinds))
        .route("/connectors/{id}", get(inspect).delete(delete))
        .route("/connectors/{id}/test", post(test))
        .route("/connectors/{id}/oauth/start", post(oauth_start))
        .route("/connectors/{id}/request", post(request))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "connectors": state.connectors.list().await? }),
    ))
}

async fn kinds() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "kinds": [
            {"kind":"generic_http","base_url":null},
            {"kind":"github","base_url":"https://api.github.com"},
            {"kind":"gitlab","base_url":"https://gitlab.com/api/v4"},
            {"kind":"slack","base_url":"https://slack.com/api"},
            {"kind":"notion","base_url":"https://api.notion.com/v1"},
            {"kind":"gmail","base_url":"https://www.googleapis.com"},
            {"kind":"calendar","base_url":"https://www.googleapis.com"},
            {"kind":"webhook","base_url":null}
        ]
    }))
}

#[derive(Debug, Deserialize)]
struct CreateConnector {
    name: String,
    #[serde(default)]
    kind: ConnectorKind,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    auth_ref: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    oauth: Option<OAuthConfig>,
    #[serde(default = "default_enabled")]
    enabled: bool,
}

fn default_enabled() -> bool {
    true
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateConnector>,
) -> ApiResult<Json<serde_json::Value>> {
    let config = ConnectorConfig {
        id: String::new(),
        name: request.name,
        kind: request.kind,
        base_url: request.base_url,
        auth_ref: request.auth_ref,
        headers: request.headers,
        oauth: request.oauth,
        enabled: request.enabled,
        status: "unconfigured".to_owned(),
        last_error: None,
    };
    let view = state.connectors.create(config).await?;
    Ok(Json(serde_json::json!({ "connector": view })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "connector": state.connectors.get(&id).await? }),
    ))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.connectors.delete(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn oauth_start(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let start = state.connectors.start_oauth(&id).await?;
    Ok(Json(serde_json::json!({ "oauth": start })))
}

async fn test(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let response = state.connectors.test(&id).await.map_err(|error| {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "connector_test_failed",
            error.to_string(),
        )
    })?;
    Ok(Json(serde_json::json!({ "response": response })))
}

#[derive(Debug, Deserialize)]
struct RequestBody {
    #[serde(default = "default_method")]
    method: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    query: BTreeMap<String, String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    body: Option<String>,
}

fn default_method() -> String {
    "GET".to_owned()
}

async fn request(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RequestBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let response = state
        .connectors
        .request(
            &id,
            &request.method,
            &request.path,
            request.query,
            request.headers,
            request.body,
        )
        .await?;
    Ok(Json(serde_json::json!({ "response": response })))
}
