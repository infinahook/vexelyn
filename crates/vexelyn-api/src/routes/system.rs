use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;
use vexelyn_trust::AuditService;

use crate::state::AppState;
use crate::system::{ProbeError, ProcessQuery, ProcessSort, Signal, SystemProbe};

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/system/overview", get(overview))
        .route("/system/processes", get(processes))
        .route("/system/processes/{pid}", get(process_details))
        .route("/system/processes/{pid}/signal", post(signal_process))
}

async fn overview() -> Response {
    match SystemProbe::new().overview().await {
        Ok(overview) => Json(overview).into_response(),
        Err(error) => probe_error(error),
    }
}

#[derive(Debug, Default, Deserialize)]
struct ProcessQueryParams {
    sort: Option<String>,
    limit: Option<String>,
    q: Option<String>,
}

async fn processes(query: Result<Query<ProcessQueryParams>, QueryRejection>) -> Response {
    let Query(params) = match query {
        Ok(query) => query,
        Err(rejection) => return bad_request(format!("invalid query: {rejection}")),
    };
    let sort = match params
        .sort
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        None => ProcessSort::Cpu,
        Some(value) if value.eq_ignore_ascii_case("cpu") => ProcessSort::Cpu,
        Some(value) if value.eq_ignore_ascii_case("mem") => ProcessSort::Mem,
        Some(_) => return bad_request("sort must be one of: cpu, mem"),
    };
    let limit = match params
        .limit
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        None => 50,
        Some(value) => match value.parse::<usize>() {
            Ok(limit) => limit.clamp(1, 200),
            Err(_) => return bad_request("limit must be an integer between 1 and 200"),
        },
    };
    let filter = params
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    let query = ProcessQuery {
        sort,
        limit,
        filter,
    };
    match SystemProbe::new().processes(&query).await {
        Ok(processes) => Json(processes).into_response(),
        Err(error) => probe_error(error),
    }
}

async fn process_details(Path(raw_pid): Path<String>) -> Response {
    let pid = match parse_pid(&raw_pid) {
        Ok(pid) => pid,
        Err(message) => return bad_request(message),
    };
    match SystemProbe::new().process(pid).await {
        Ok(details) => Json(details).into_response(),
        Err(error) => probe_error(error),
    }
}

#[derive(Debug, Default, Deserialize)]
struct SignalRequest {
    signal: Option<String>,
    confirm: Option<bool>,
}

async fn signal_process(
    State(state): State<Arc<AppState>>,
    Path(raw_pid): Path<String>,
    payload: Result<Json<SignalRequest>, JsonRejection>,
) -> Response {
    let pid = match parse_pid(&raw_pid) {
        Ok(pid) => pid,
        Err(message) => return bad_request(message),
    };
    let Json(request) = match payload {
        Ok(payload) => payload,
        Err(rejection) => {
            return bad_request(format!("invalid request body: {rejection}"));
        }
    };
    if request.confirm != Some(true) {
        return bad_request("confirm must be true to signal a process");
    }
    let signal = match request
        .signal
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(value) => match Signal::parse(value) {
            Some(signal) => signal,
            None => return bad_request("signal must be one of: term, kill"),
        },
        None => return bad_request("signal is required (term or kill)"),
    };
    if let Err(error) = SystemProbe::new().signal(pid, signal) {
        return probe_error(error);
    }
    let resource = pid.to_string();
    let audit = AuditService::new(state.db.clone())
        .record(
            &state.workspace.id,
            "system.process.signal",
            "api",
            "system.process.signal",
            Some(resource.as_str()),
            Some("allowed"),
            serde_json::json!({ "pid": pid, "signal": signal.name() }),
        )
        .await;
    if let Err(error) = audit {
        tracing::warn!(%error, pid, signal = signal.name(), "failed to record process signal audit event");
    }
    Json(serde_json::json!({ "signalled": true, "pid": pid })).into_response()
}

fn parse_pid(raw: &str) -> Result<u32, String> {
    match raw.trim().parse::<u32>() {
        Ok(pid) if pid > 0 => Ok(pid),
        _ => Err("pid must be a positive integer".to_owned()),
    }
}

fn bad_request(message: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({ "error": message.into() })),
    )
        .into_response()
}

fn probe_error(error: ProbeError) -> Response {
    let status = match &error {
        ProbeError::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
        ProbeError::NotFound(_) => StatusCode::NOT_FOUND,
        ProbeError::Forbidden(_) => StatusCode::FORBIDDEN,
        ProbeError::Invalid(_) => StatusCode::BAD_REQUEST,
        ProbeError::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (
        status,
        Json(serde_json::json!({ "error": error.to_string() })),
    )
        .into_response()
}
