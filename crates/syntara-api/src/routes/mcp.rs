use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;
use syntara_domain::policy::{ActionRequest, PolicyDecision, RiskLevel};
use syntara_mcp::client::{McpServerConfig, McpTransport};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;
use sha2::Digest;
use syntara_trust::AuditService;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/mcp/servers", get(list).post(create))
        .route("/mcp/servers/{id}", get(inspect).delete(delete))
        .route("/mcp/servers/{id}/connect", post(connect))
        .route("/mcp/servers/{id}/disconnect", post(disconnect))
        .route("/mcp/servers/{id}/tools", get(tools))
        .route("/mcp/servers/{id}/capabilities", get(capabilities))
        .route("/mcp/servers/{id}/call", post(call))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "servers": state.mcp.list().await? }),
    ))
}

#[derive(Debug, Deserialize)]
struct CreateServer {
    name: String,
    #[serde(default)]
    transport: McpTransport,
    #[serde(default)]
    command: Option<String>,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    env: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    endpoint: Option<String>,
    #[serde(default = "default_enabled")]
    enabled: bool,
}

fn default_enabled() -> bool {
    true
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateServer>,
) -> ApiResult<Json<serde_json::Value>> {
    let config = McpServerConfig {
        id: String::new(),
        name: request.name,
        transport: request.transport,
        command: request.command,
        args: request.args,
        cwd: request.cwd,
        env: request.env,
        endpoint: request.endpoint,
        enabled: request.enabled,
        status: "disconnected".to_owned(),
        tools: Vec::new(),
        last_error: None,
    };
    let view = state.mcp.create(config).await?;
    Ok(Json(serde_json::json!({ "server": view })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "server": state.mcp.get(&id).await? }),
    ))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.mcp.delete(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn connect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let server = state.mcp.connect(&id).await.map_err(|error| {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "mcp_connection_failed",
            error.to_string(),
        )
    })?;
    Ok(Json(serde_json::json!({ "server": server })))
}

async fn disconnect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "server": state.mcp.disconnect(&id).await? }),
    ))
}

async fn tools(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let server = state.mcp.get(&id).await?;
    Ok(Json(serde_json::json!({ "tools": server.tools })))
}

#[derive(Debug, Deserialize)]
struct CallRequest {
    tool: String,
    #[serde(default)]
    arguments: serde_json::Value,
    #[serde(default)]
    approval_id: Option<String>,
}

async fn call(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<CallRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let action = ActionRequest {
        action: "mcp.call".to_owned(),
        tool: "mcp.call".to_owned(),
        agent_id: None,
        mission_id: None,
        task_id: None,
        params: serde_json::json!({"server": id, "tool": request.tool, "arguments": request.arguments}),
        target: Some(id.clone()),
        risk: RiskLevel::Execute,
        idempotency_key: None,
        context: serde_json::Value::Null,
    };
    match state.policy.evaluate_detailed(&action).await? {
        PolicyDecision::Deny { reason } => {
            AuditService::new(state.db.clone())
                .record(
                    &state.workspace.id,
                    "mcp.call_denied",
                    "agent",
                    "mcp.call",
                    Some(&id),
                    Some("denied"),
                    serde_json::json!({"tool": request.tool, "reason": reason}),
                )
                .await?;
            return Err(ApiError::forbidden(reason));
        }
        PolicyDecision::RequireApproval { reason, .. } => {
            if let Some(approval_id) = request.approval_id.as_deref() {
                let approval_id = syntara_domain::ids::ApprovalId::from(approval_id);
                let approval = state
                    .approvals
                    .authorize_execution(&approval_id, &action)
                    .await?;
                if approval.workspace_id != state.workspace.id {
                    return Err(ApiError::forbidden("approval belongs to another workspace"));
                }
            } else {
                let approval = state
                    .approvals
                    .request(&state.workspace.id, &action, reason.clone())
                    .await?;
                return Err(ApiError::new(
                    axum::http::StatusCode::CONFLICT,
                    "approval_required",
                    format!("{reason}; approval_id={}", approval.id),
                ));
            }
        }
        PolicyDecision::Allow => {}
    }
    let result = state.mcp.call(&id, &request.tool, request.arguments).await;
    if let Some(approval_id) = request.approval_id.as_deref() {
        let approval_id = syntara_domain::ids::ApprovalId::from(approval_id);
        match &result {
            Ok(value) => {
                state
                    .approvals
                    .mark_executed(&approval_id, value.clone())
                    .await?
            }
            Err(error) => {
                state
                    .approvals
                    .mark_failed(&approval_id, &error.to_string())
                    .await?
            }
        };
    }
    let result = result?;
    AuditService::new(state.db.clone())
        .record(
            &state.workspace.id,
            "mcp.call_completed",
            "agent",
            "mcp.call",
            Some(&id),
            Some("completed"),
            serde_json::json!({"tool": request.tool}),
        )
        .await?;
    Ok(Json(serde_json::json!({ "result": result })))
}

async fn capabilities(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let server = state.mcp.get(&id).await?;
    let connected = server.status == "connected";
    let tools = server
        .tools
        .iter()
        .map(|tool| {
            let fingerprint = format!(
                "{:x}",
                sha2::Sha256::digest(
                    serde_json::to_vec(&serde_json::json!({
                        "server": server.id,
                        "tool": tool.name,
                        "schema": tool.input_schema
                    }))
                    .unwrap_or_default()
                )
            );
            serde_json::json!({
                "tool": tool.name,
                "capability": format!("mcp.{}.{}", server.id, tool.name),
                "discovered": true,
                "schema_fingerprint": fingerprint,
                "verified": false,
                "state": if connected { "unknown" } else { "requires_user_action" },
                "executable": false,
                "reason": if connected {
                    "discovered MCP tool is not functionally certified"
                } else {
                    "MCP server must be connected"
                }
            })
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({
        "server": server.id,
        "workspace": state.workspace.id,
        "connected": connected,
        "capabilities": tools
    })))
}
