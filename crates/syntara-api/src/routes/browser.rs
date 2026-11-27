use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/browser/sessions", get(list).post(launch))
        .route("/browser/sessions/{id}", get(inspect).delete(close))
        .route("/browser/sessions/{id}/observation", get(observe))
        .route("/browser/sessions/{id}/navigate", post(navigate))
        .route("/browser/sessions/{id}/click", post(click))
        .route("/browser/sessions/{id}/type", post(type_text))
        .route("/browser/sessions/{id}/evaluate", post(evaluate))
        .route("/browser/sessions/{id}/screenshot", get(screenshot))
}

async fn list(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "sessions": state.browser.list().await,
        "browser_path": state.config.computer.browser_path,
        "headless": state.config.computer.browser_headless,
    }))
}

#[derive(Debug, Deserialize, Default)]
struct LaunchRequest {
    #[serde(default)]
    url: Option<String>,
}

async fn launch(
    State(state): State<Arc<AppState>>,
    Json(request): Json<LaunchRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state
        .browser
        .launch(request.url.as_deref())
        .await
        .map_err(ApiError::from)?;
    Ok(Json(serde_json::json!({
        "session": {
            "id": session.id,
            "url": session.url.lock().await.clone(),
            "created_at": session.created_at,
        }
    })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.browser.get(&id).await?;
    Ok(Json(serde_json::json!({
        "session": {
            "id": session.id,
            "url": session.url.lock().await.clone(),
            "created_at": session.created_at,
        }
    })))
}

async fn close(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.browser.close(&id).await?;
    Ok(Json(serde_json::json!({ "closed": true })))
}

async fn observe(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.browser.get(&id).await?;
    let observation = session.observe().await?;
    Ok(Json(serde_json::json!({ "observation": observation })))
}

#[derive(Debug, Deserialize)]
struct NavigateRequest {
    url: String,
}

async fn navigate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<NavigateRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.browser.get(&id).await?;
    let observation = session.navigate(&request.url).await?;
    Ok(Json(serde_json::json!({ "observation": observation })))
}

#[derive(Debug, Deserialize)]
struct ClickRequest {
    selector: String,
}

async fn click(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ClickRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.browser.get(&id).await?;
    let clicked = session.click(&request.selector).await?;
    if !clicked {
        return Err(ApiError::bad_request("no element matched the selector"));
    }
    let observation = session.observe().await?;
    Ok(Json(
        serde_json::json!({ "clicked": true, "observation": observation }),
    ))
}

#[derive(Debug, Deserialize)]
struct TypeRequest {
    selector: String,
    text: String,
}

async fn type_text(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<TypeRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.browser.get(&id).await?;
    let typed = session.type_text(&request.selector, &request.text).await?;
    if !typed {
        return Err(ApiError::bad_request("no element matched the selector"));
    }
    Ok(Json(serde_json::json!({ "typed": true })))
}

#[derive(Debug, Deserialize)]
struct EvaluateRequest {
    expression: String,
}

async fn evaluate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<EvaluateRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.expression.len() > 100_000 {
        return Err(ApiError::bad_request("expression too large"));
    }
    let session = state.browser.get(&id).await?;
    let value = session.evaluate_public(&request.expression).await?;
    Ok(Json(serde_json::json!({ "value": value })))
}

async fn screenshot(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let session = state.browser.get(&id).await?;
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
