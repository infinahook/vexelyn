use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/plugins", get(list).post(install))
        .route("/plugins/{id}", get(inspect).delete(uninstall))
        .route("/plugins/{id}/enable", post(enable))
        .route("/plugins/{id}/disable", post(disable))
        .route("/plugins/{id}/start", post(start))
        .route("/plugins/{id}/stop", post(stop))
        .route("/plugins/{id}/tools", get(tools))
        .route("/plugins/{id}/call", post(call))
        .route("/plugins/trusted-keys", get(trusted_keys).post(trust_key))
        .route(
            "/plugins/trusted-keys/{key}",
            axum::routing::delete(untrust_key),
        )
        .route("/plugins/revoked-keys", get(revoked_keys).post(revoke_key))
        .route(
            "/plugins/revoked-keys/{key}",
            axum::routing::delete(unrevoke_key),
        )
        .route(
            "/plugins/revoked-checksums",
            get(revoked_checksums).post(revoke_checksum),
        )
        .route(
            "/plugins/revoked-checksums/{checksum}",
            axum::routing::delete(unrevoke_checksum),
        )
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "plugins": state.plugins.list().await? }),
    ))
}

async fn trusted_keys(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "keys": state.plugins.trusted_keys().await }))
}

#[derive(Debug, Deserialize)]
struct TrustKeyRequest {
    public_key: String,
}

async fn revoked_keys(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "keys": state.plugins.revoked_keys().await }))
}

async fn revoke_key(
    State(state): State<Arc<AppState>>,
    Json(request): Json<TrustKeyRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    state.plugins.revoke_key(&request.public_key).await?;
    Ok(Json(
        serde_json::json!({ "keys": state.plugins.revoked_keys().await }),
    ))
}

async fn unrevoke_key(
    State(state): State<Arc<AppState>>,
    Path(key): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.plugins.unrevoke_key(&key).await?;
    Ok(Json(
        serde_json::json!({ "keys": state.plugins.revoked_keys().await }),
    ))
}

async fn revoked_checksums(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "checksums": state.plugins.revoked_checksums().await }))
}

#[derive(Debug, Deserialize)]
struct ChecksumRequest {
    checksum: String,
}

async fn revoke_checksum(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ChecksumRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    state.plugins.revoke_checksum(&request.checksum).await?;
    Ok(Json(
        serde_json::json!({ "checksums": state.plugins.revoked_checksums().await }),
    ))
}

async fn unrevoke_checksum(
    State(state): State<Arc<AppState>>,
    Path(checksum): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.plugins.unrevoke_checksum(&checksum).await?;
    Ok(Json(
        serde_json::json!({ "checksums": state.plugins.revoked_checksums().await }),
    ))
}

async fn trust_key(
    State(state): State<Arc<AppState>>,
    Json(request): Json<TrustKeyRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    state.plugins.trust_key(&request.public_key).await?;
    Ok(Json(
        serde_json::json!({ "keys": state.plugins.trusted_keys().await }),
    ))
}

async fn untrust_key(
    State(state): State<Arc<AppState>>,
    Path(key): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.plugins.untrust_key(&key).await?;
    Ok(Json(
        serde_json::json!({ "keys": state.plugins.trusted_keys().await }),
    ))
}

#[derive(Debug, Deserialize)]
struct InstallRequest {
    path: String,
}

async fn install(
    State(state): State<Arc<AppState>>,
    Json(request): Json<InstallRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.path.trim().is_empty() {
        return Err(ApiError::bad_request("plugin directory path is required"));
    }
    let plugin = state
        .plugins
        .install(std::path::Path::new(&request.path))
        .await?;
    Ok(Json(serde_json::json!({ "plugin": plugin })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "plugin": state.plugins.get(&id).await? }),
    ))
}

async fn enable(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "plugin": state.plugins.enable(&id).await? }),
    ))
}

async fn disable(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "plugin": state.plugins.disable(&id).await? }),
    ))
}

async fn start(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let plugin = state.plugins.start(&id).await.map_err(|error| {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "plugin_start_failed",
            error.to_string(),
        )
    })?;
    Ok(Json(serde_json::json!({ "plugin": plugin })))
}

async fn stop(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "plugin": state.plugins.stop(&id).await? }),
    ))
}

async fn tools(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let plugin = state.plugins.get(&id).await?;
    Ok(Json(serde_json::json!({ "tools": plugin.tools })))
}

#[derive(Debug, Deserialize)]
struct CallRequest {
    tool: String,
    #[serde(default)]
    arguments: serde_json::Value,
}

async fn call(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<CallRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let result = state
        .plugins
        .call(&id, &request.tool, request.arguments)
        .await?;
    Ok(Json(serde_json::json!({ "result": result })))
}

async fn uninstall(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.plugins.uninstall(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}
