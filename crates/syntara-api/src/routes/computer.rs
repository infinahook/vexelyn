use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;
use syntara_domain::computer::ComputerMode;
use syntara_world::computer::ComputerAction;

use crate::error::ApiResult;
use crate::state::AppState;
use syntara_trust::audit::AuditService;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/computer/sessions", get(list).post(launch))
        .route("/computer/modes", get(modes))
        .route("/computer/sessions/{id}", get(inspect).delete(close))
        .route("/computer/sessions/{id}/screenshot", get(screenshot))
        .route("/computer/sessions/{id}/action", post(action))
}

async fn list(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "sessions": state.computer.list().await,
        "modes": state.computer.supported_modes(),
    }))
}

async fn modes(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(state.computer.supported_modes())
}

#[derive(Debug, Deserialize, Default)]
struct LaunchRequest {
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    mode: Option<ComputerMode>,
}

async fn launch(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LaunchRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state
        .computer
        .launch(
            request.mode.unwrap_or(ComputerMode::Local),
            request.url.as_deref(),
        )
        .await?;
    Ok(Json(serde_json::json!({ "session": session.view() })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.computer.get(&id).await?;
    Ok(Json(serde_json::json!({ "session": session.view() })))
}

async fn close(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.computer.close(&id).await?;
    Ok(Json(serde_json::json!({ "closed": true })))
}

async fn screenshot(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let session = state.computer.get(&id).await?;
    let png = session.screenshot().await?;
    let mut response = Response::new(Body::from(png));
    *response.status_mut() = StatusCode::OK;
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

async fn action(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(action): Json<ComputerAction>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.computer.get(&id).await?;
    let mode = session.view().mode;
    let action_name = match &action {
        syntara_world::computer::ComputerAction::Click { .. } => "click",
        syntara_world::computer::ComputerAction::DoubleClick { .. } => "double_click",
        syntara_world::computer::ComputerAction::Move { .. } => "move",
        syntara_world::computer::ComputerAction::Type { .. } => "type",
        syntara_world::computer::ComputerAction::Key { .. } => "key",
        syntara_world::computer::ComputerAction::Scroll { .. } => "scroll",
        syntara_world::computer::ComputerAction::Wait { .. } => "wait",
    };
    if let Err(error) = session.action(&action).await {
        let _ = AuditService::new(state.db.clone())
            .record(
                &state.workspace.id,
                "computer.action",
                "api",
                "computer.action",
                Some(&id),
                Some("error"),
                serde_json::json!({ "action": action_name, "mode": mode }),
            )
            .await;
        return Err(error.into());
    }
    AuditService::new(state.db.clone())
        .record(
            &state.workspace.id,
            "computer.action",
            "api",
            "computer.action",
            Some(&id),
            Some("allowed"),
            serde_json::json!({ "action": action_name, "mode": mode }),
        )
        .await?;
    Ok(Json(serde_json::json!({ "ok": true })))
}
