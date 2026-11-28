use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, Method, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;
use subtle::ConstantTimeEq;

use crate::error::ApiError;
use crate::state::AppState;

pub const COOKIE_NAME: &str = "syntara_session";

fn is_public_path(path: &str) -> bool {
    path == "/"
        || path == "/healthz"
        || path == "/favicon.ico"
        || path == "/api/v1/oauth/callback"
        || path.starts_with("/assets/")
}

fn host_allowed(state: &AppState, headers: &HeaderMap) -> bool {
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        // HTTP/1.1 always sends Host from a browser; tests and local tools may
        // omit it. Rejecting missing Host would break those without adding
        // meaningful protection.
        return true;
    };
    let hostname = host
        .split(':')
        .next()
        .unwrap_or(host)
        .trim_matches(['[', ']']);
    if matches!(hostname, "127.0.0.1" | "localhost" | "::1") {
        return true;
    }
    if let Some(public) = &state.config.server.public_url {
        if let Ok(url) = url::Url::parse(public) {
            if url.host_str() == Some(hostname) {
                return true;
            }
        }
    }
    state.config.server.host == hostname
}

fn cookie_token(headers: &HeaderMap) -> Option<String> {
    let cookies = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in cookies.split(';') {
        if let Some((name, value)) = part.trim().split_once('=') {
            if name == COOKIE_NAME {
                return Some(value.to_owned());
            }
        }
    }
    None
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.as_bytes().ct_eq(right.as_bytes()).into()
}

fn token_from_headers(headers: &HeaderMap) -> Option<(String, bool)> {
    if let Some(value) = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
    {
        return Some((value.trim().to_owned(), false));
    }
    if let Some(value) = headers
        .get("x-syntara-token")
        .and_then(|value| value.to_str().ok())
    {
        return Some((value.trim().to_owned(), false));
    }
    cookie_token(headers).map(|token| (token, true))
}

fn origin_matches_host(headers: &HeaderMap) -> bool {
    let Some(origin) = headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
    else {
        return true;
    };
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    url::Url::parse(origin)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .is_some_and(|origin_host| host.split(':').next() == Some(origin_host.as_str()))
}

pub async fn require_auth(
    State(state): State<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if is_public_path(path) {
        return next.run(request).await;
    }
    if !state.config.security.require_auth {
        return next.run(request).await;
    }
    if !host_allowed(&state, request.headers()) {
        return ApiError::forbidden(
            "request Host is not a configured VEXELYN address (possible DNS rebinding)",
        )
        .into_response();
    }
    let Some((token, from_cookie)) = token_from_headers(request.headers()) else {
        return ApiError::unauthorized("missing VEXELYN access token").into_response();
    };
    if !constant_time_eq(&token, &state.token) {
        return ApiError::unauthorized("invalid VEXELYN access token").into_response();
    }
    let method = request.method();
    if from_cookie
        && method != Method::GET
        && method != Method::HEAD
        && !origin_matches_host(request.headers())
    {
        return ApiError::forbidden("cross-origin cookie request refused").into_response();
    }
    next.run(request).await
}

pub async fn whoami(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    axum::Json(serde_json::json!({
        "authenticated": true,
        "workspace": state.workspace,
        "version": syntara_domain::VERSION,
        "approval_mode": state.config.security.approval_mode,
    }))
}

pub fn unauthorized_response() -> Response<Body> {
    (StatusCode::UNAUTHORIZED, "unauthorized").into_response()
}
