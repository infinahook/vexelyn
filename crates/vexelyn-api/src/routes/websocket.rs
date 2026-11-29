//! WebSocket connector API: bounded sessions behind PolicyEngine and approvals.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use std::sync::Arc;
use vexelyn_connectors::websocket::WsConnectRequest;
use vexelyn_domain::ids::ApprovalId;
use vexelyn_domain::policy::{ActionRequest, PolicyDecision, RiskLevel};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/ecosystem/websockets", get(list).post(connect))
        .route("/ecosystem/websockets/{id}", get(inspect))
        .route("/ecosystem/websockets/{id}/send", post(send))
        .route("/ecosystem/websockets/{id}/receive", post(receive))
        .route("/ecosystem/websockets/{id}/close", post(close))
        .route("/ecosystem/websockets/{id}/reconnect", post(reconnect))
}

#[derive(Debug, serde::Deserialize)]
struct ConnectBody {
    #[serde(default)]
    app_id: Option<String>,
    url: String,
    #[serde(default)]
    headers: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    auth_ref: Option<String>,
    #[serde(default)]
    max_message_bytes: Option<usize>,
    #[serde(default)]
    heartbeat_secs: Option<u64>,
    #[serde(default)]
    approval_id: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct SendBody {
    message: String,
    #[serde(default)]
    approval_id: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct ReceiveBody {
    #[serde(default = "default_timeout")]
    timeout_ms: u64,
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_timeout() -> u64 {
    2000
}
fn default_limit() -> usize {
    20
}

async fn authorize(
    state: &AppState,
    action_name: &str,
    target: &str,
    params: serde_json::Value,
    approval_id: Option<&str>,
) -> ApiResult<Option<ApprovalId>> {
    let action = ActionRequest {
        action: action_name.to_owned(),
        tool: action_name.to_owned(),
        agent_id: None,
        mission_id: None,
        task_id: None,
        params,
        target: Some(target.to_owned()),
        risk: RiskLevel::ExternalCommunication,
        idempotency_key: None,
        context: serde_json::Value::Null,
    };
    match state.policy.evaluate_detailed(&action).await? {
        PolicyDecision::Deny { reason } => Err(ApiError::forbidden(reason)),
        PolicyDecision::RequireApproval { reason, .. } => {
            if let Some(approval_id) = approval_id {
                let approval_id = ApprovalId::from(approval_id);
                let approval = state
                    .approvals
                    .authorize_execution(&approval_id, &action)
                    .await?;
                if approval.workspace_id != state.workspace.id {
                    return Err(ApiError::forbidden("approval belongs to another workspace"));
                }
                Ok(Some(approval_id))
            } else {
                let approval = state
                    .approvals
                    .request(&state.workspace.id, &action, reason.clone())
                    .await?;
                Err(ApiError::new(
                    axum::http::StatusCode::CONFLICT,
                    "approval_required",
                    format!("{reason}; approval_id={}", approval.id),
                ))
            }
        }
        PolicyDecision::Allow => Ok(None),
    }
}

async fn finish_approval(
    state: &AppState,
    approval: Option<ApprovalId>,
    result: &Result<serde_json::Value, vexelyn_domain::error::VexelynError>,
) -> ApiResult<()> {
    if let Some(approval_id) = approval {
        match result {
            Ok(value) => {
                state
                    .approvals
                    .mark_executed(&approval_id, value.clone())
                    .await?;
            }
            Err(error) => {
                state
                    .approvals
                    .mark_failed(&approval_id, &error.to_string())
                    .await?;
            }
        }
    }
    Ok(())
}

async fn connect(
    State(state): State<Arc<AppState>>,
    Json(body): Json<ConnectBody>,
) -> ApiResult<Json<serde_json::Value>> {
    if let Some(app_id) = &body.app_id {
        let app = state.db.get_app(app_id).await?;
        if app.workspace_id != state.workspace.id.as_str() {
            return Err(ApiError::not_found("app not found"));
        }
    }
    let approval = authorize(
        &state,
        "ws.connect",
        &body.url,
        serde_json::json!({ "app_id": body.app_id, "session": serde_json::Value::Null }),
        body.approval_id.as_deref(),
    )
    .await?;
    let result = state
        .websockets
        .connect(WsConnectRequest {
            app_id: body.app_id.clone(),
            url: body.url.clone(),
            headers: body.headers,
            auth_ref: body.auth_ref,
            max_message_bytes: body.max_message_bytes.unwrap_or(256 * 1024),
            heartbeat_secs: body.heartbeat_secs.unwrap_or(30),
        })
        .await;
    let approval_result = match &result {
        Ok(view) => Ok(serde_json::json!({ "session": view })),
        Err(error) => Err(vexelyn_domain::error::VexelynError::Tool(error.to_string())),
    };
    finish_approval(&state, approval, &approval_result).await?;
    let view = result?;
    if let Some(app_id) = &view.app_id {
        let _ = state
            .db
            .add_app_event(app_id, "ws_connected", &view.url)
            .await;
    }
    Ok(Json(serde_json::json!({ "session": view })))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let sessions = state.websockets.list().await?;
    Ok(Json(serde_json::json!({
        "sessions": sessions,
        "count": sessions.len(),
    })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "session": state.websockets.get(&id).await?,
    })))
}

async fn send(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<SendBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let session = state.websockets.get(&id).await?;
    let approval = authorize(
        &state,
        "ws.send",
        &session.url,
        serde_json::json!({
            "session": id,
            "app_id": session.app_id,
            "message_bytes": body.message.len(),
        }),
        body.approval_id.as_deref(),
    )
    .await?;
    let result = state.websockets.send(&id, body.message).await;
    let approval_result = match &result {
        Ok(view) => Ok(serde_json::json!({ "session": view })),
        Err(error) => Err(vexelyn_domain::error::VexelynError::Tool(error.to_string())),
    };
    finish_approval(&state, approval, &approval_result).await?;
    let view = result?;
    if let Some(app_id) = &view.app_id {
        let _ = state.db.add_app_event(app_id, "ws_sent", "").await;
    }
    Ok(Json(serde_json::json!({ "session": view })))
}

async fn receive(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(body): Json<ReceiveBody>,
) -> ApiResult<Json<serde_json::Value>> {
    let (messages, view) = state
        .websockets
        .receive(&id, body.timeout_ms, body.limit)
        .await?;
    Ok(Json(serde_json::json!({
        "messages": messages,
        "session": view,
        "count": messages.len(),
    })))
}

async fn close(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let view = state.websockets.close(&id).await?;
    if let Some(app_id) = &view.app_id {
        let _ = state.db.add_app_event(app_id, "ws_closed", "").await;
    }
    Ok(Json(serde_json::json!({ "session": view })))
}

async fn reconnect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let existing = state.websockets.get(&id).await?;
    let approval = authorize(
        &state,
        "ws.connect",
        &existing.url,
        serde_json::json!({ "app_id": existing.app_id, "session": id, "reconnect": true }),
        None,
    )
    .await?;
    let result = state.websockets.reconnect(&id).await;
    let approval_result = match &result {
        Ok(view) => Ok(serde_json::json!({ "session": view })),
        Err(error) => Err(vexelyn_domain::error::VexelynError::Tool(error.to_string())),
    };
    finish_approval(&state, approval, &approval_result).await?;
    Ok(Json(serde_json::json!({ "session": result? })))
}
