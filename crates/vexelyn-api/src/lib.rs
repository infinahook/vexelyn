pub mod app_builder;
pub mod app_manifest;
pub mod artifacts;
pub mod auth;
pub mod backups;
pub mod dev;
pub mod error;
pub mod extract;
pub mod routes;
pub mod security;
pub mod state;
pub mod system;
pub mod terminal;
pub mod terminal_ai;

pub use state::{AppState, build_state, build_state_with_workspace};

use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use rust_embed::RustEmbed;
use std::sync::Arc;
use std::time::Duration;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::trace::TraceLayer;

#[derive(RustEmbed)]
#[folder = "../../web"]
struct WebAssets;

pub fn router(state: Arc<AppState>) -> Router {
    let api = routes::api_router();
    let max_body = state.config.server.max_request_body_mb * 1024 * 1024;
    Router::new()
        .route("/", get(index))
        .route("/healthz", get(health))
        .route("/assets/{*path}", get(asset))
        .fallback(index)
        .nest("/api/v1", api)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth,
        ))
        .layer(RequestBodyLimitLayer::new(max_body))
        .layer(
            TraceLayer::new_for_http().make_span_with(|request: &axum::http::Request<_>| {
                tracing::info_span!(
                    "http",
                    method = %request.method(),
                    path = %request.uri().path(),
                    request_id = %uuid::Uuid::now_v7()
                )
            }),
        )
        .with_state(state)
}

async fn health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let database = state.db.health().await.is_ok();
    let status = if database {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (
        status,
        Json(serde_json::json!({
            "status": if database { "ok" } else { "degraded" },
            "version": vexelyn_domain::VERSION,
            "database": database,
            "uptime_seconds": state.started_at.elapsed().as_secs(),
        })),
    )
}

async fn index(State(state): State<Arc<AppState>>) -> Response {
    let html = WebAssets::get("index.html")
        .map(|file| String::from_utf8_lossy(&file.data).to_string())
        .unwrap_or_else(|| "<h1>VEXELYN</h1><p>Studio assets are missing.</p>".to_owned())
        .replace("__VEXELYN_VERSION__", vexelyn_domain::VERSION);
    let mut response = Html(html).into_response();
    if let Ok(cookie) = HeaderValue::from_str(&format!(
        "{}={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=2592000",
        auth::COOKIE_NAME,
        state.token
    )) {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn asset(State(_state): State<Arc<AppState>>, Path(path): Path<String>) -> Response {
    let Some(file) = WebAssets::get(&format!("assets/{path}")) else {
        return (StatusCode::NOT_FOUND, "asset not found").into_response();
    };
    let mime = mime_guess::from_path(&path).first_or_octet_stream();
    let mut response = file.data.into_response();
    if let Ok(value) = HeaderValue::from_str(mime.as_ref()) {
        response.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    // Studio assets are embedded and updated on install: force revalidation so a
    // browser never keeps an old layout/JS after an upgrade.
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache"),
    );
    response
}

/// Start the background scheduler. Returns a shutdown handle.
pub fn spawn_scheduler(
    state: Arc<AppState>,
) -> (
    tokio::task::JoinHandle<()>,
    tokio::sync::watch::Sender<bool>,
) {
    let (tx, rx) = tokio::sync::watch::channel(false);
    let scheduler = state.scheduler.clone();
    let handle = tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        scheduler.run_forever(rx).await;
    });
    (handle, tx)
}
