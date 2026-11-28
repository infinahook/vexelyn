use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use std::sync::Arc;

use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/marketplace", get(list))
        .route("/marketplace/catalog", post(refresh_catalog))
        .route("/marketplace/{id}/install", post(install))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "entries": state.marketplace.list().await?,
        "root": state.marketplace.root(),
        "notice": "Local catalogue; only signed plugins with a trusted key can be installed."
    })))
}

#[derive(Debug, serde::Deserialize)]
struct CatalogRequest {
    url: String,
}

async fn refresh_catalog(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CatalogRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let count = state.marketplace.refresh_catalog(&request.url).await?;
    Ok(Json(serde_json::json!({ "count": count })))
}

async fn install(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let plugin = state.marketplace.install(&id).await?;
    Ok(Json(serde_json::json!({ "plugin": plugin })))
}
