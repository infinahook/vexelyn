use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use std::sync::Arc;

use crate::error::ApiResult;
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new().route("/backups", get(list).post(create))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "backups": state.backups.list()?,
        "dir": state.backups.dir(),
    })))
}

async fn create(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let path = state.backups.run_once().await?;
    Ok(Json(serde_json::json!({
        "backup": path.file_name().and_then(|value| value.to_str()).unwrap_or_default(),
    })))
}
