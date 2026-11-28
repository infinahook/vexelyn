use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use vexelyn_notify::manager::{ChannelConfig, ChannelKind};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/notification-channels", get(list).post(create))
        .route("/notification-channels/{id}", axum::routing::delete(delete))
        .route("/notification-channels/{id}/test", post(test))
        .route("/notification-deliveries", get(deliveries))
        .route("/notification-deliveries/retry-failed", post(retry_failed))
        .route(
            "/notification-deliveries/archive-failed",
            post(archive_failed),
        )
        .route(
            "/notification-deliveries/{id}/archive",
            post(archive_delivery),
        )
        .route("/notification-deliveries/{id}/retry", post(retry_delivery))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "channels": state.notifier.list().await? }),
    ))
}

#[derive(Debug, Deserialize)]
struct CreateChannel {
    name: String,
    kind: ChannelKind,
    #[serde(default)]
    url: String,
    #[serde(default)]
    token_ref: Option<String>,
    #[serde(default)]
    chat_id: Option<String>,
    #[serde(default)]
    smtp_host: Option<String>,
    #[serde(default)]
    smtp_port: Option<u16>,
    #[serde(default)]
    smtp_username: Option<String>,
    #[serde(default)]
    smtp_password_ref: Option<String>,
    #[serde(default)]
    mail_from: Option<String>,
    #[serde(default)]
    mail_to: Option<String>,
    #[serde(default)]
    starttls: bool,
    #[serde(default)]
    retry_max_attempts: Option<u32>,
    #[serde(default)]
    retry_base_seconds: Option<u64>,
    #[serde(default)]
    events: Vec<String>,
    #[serde(default = "default_enabled")]
    enabled: bool,
}

fn default_enabled() -> bool {
    true
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateChannel>,
) -> ApiResult<Json<serde_json::Value>> {
    let channel = state
        .notifier
        .create(ChannelConfig {
            id: String::new(),
            name: request.name,
            kind: request.kind,
            url: request.url,
            token_ref: request.token_ref,
            chat_id: request.chat_id,
            smtp_host: request.smtp_host,
            smtp_port: request.smtp_port,
            smtp_username: request.smtp_username,
            smtp_password_ref: request.smtp_password_ref,
            mail_from: request.mail_from,
            mail_to: request.mail_to,
            starttls: request.starttls,
            retry_max_attempts: request.retry_max_attempts,
            retry_base_seconds: request.retry_base_seconds,
            events: request.events,
            enabled: request.enabled,
        })
        .await?;
    Ok(Json(serde_json::json!({ "channel": channel })))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.notifier.delete(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn deliveries(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "deliveries": state.notifier.deliveries().await? }),
    ))
}

async fn retry_failed(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let count = state.notifier.retry_failed_deliveries().await?;
    Ok(Json(serde_json::json!({ "retried": count })))
}

async fn archive_failed(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let count = state.notifier.archive_failed_deliveries().await?;
    Ok(Json(serde_json::json!({ "archived": count })))
}

async fn archive_delivery(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.notifier.archive_delivery(&id).await?;
    Ok(Json(serde_json::json!({ "archived": true })))
}

async fn retry_delivery(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.notifier.retry_delivery(&id).await?;
    Ok(Json(serde_json::json!({ "retried": true })))
}

async fn test(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let status = state.notifier.test(&id).await.map_err(|error| {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "notification_test_failed",
            error.to_string(),
        )
    })?;
    Ok(Json(serde_json::json!({ "status": status })))
}
