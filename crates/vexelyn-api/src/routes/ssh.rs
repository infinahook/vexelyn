//! SSH connector API: strict known_hosts, Vault keys, allow-list and approvals.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use std::sync::Arc;
use vexelyn_domain::ids::{ApprovalId, VaultItemId};
use vexelyn_domain::policy::{ActionRequest, PolicyDecision, RiskLevel};
use vexelyn_store::SshHostRecord;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/ecosystem/ssh/hosts", get(list).post(create))
        .route("/ecosystem/ssh/hosts/{id}", get(inspect).delete(remove))
        .route("/ecosystem/ssh/hosts/{id}/exec", post(exec))
        .route("/ecosystem/ssh/hosts/{id}/executions", get(executions))
}

#[derive(Debug, serde::Deserialize)]
struct CreateHostRequest {
    label: String,
    host: String,
    #[serde(default = "default_port")]
    port: i64,
    username: String,
    known_hosts: String,
    #[serde(default)]
    allowed_commands: Vec<String>,
    #[serde(default)]
    permissions: Vec<String>,
    #[serde(default)]
    private_key: Option<String>,
    #[serde(default)]
    key_ref: Option<String>,
}

fn default_port() -> i64 {
    22
}

fn safe_token(value: &str, max: usize) -> bool {
    !value.trim().is_empty()
        && value.len() <= max
        && !value.starts_with('-')
        && !value.chars().any(|c| {
            c.is_whitespace()
                || c.is_control()
                || matches!(c, ';' | '&' | '|' | '$' | '`' | '\\' | '"' | '\'')
        })
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let hosts = state.db.ssh_hosts(state.workspace.id.as_str()).await?;
    let views: Vec<serde_json::Value> = hosts
        .into_iter()
        .map(|host| {
            serde_json::json!({
                "id": host.id,
                "label": host.label,
                "host": host.host,
                "port": host.port,
                "username": host.username,
                "key_configured": host.key_ref.is_some(),
                "known_hosts_configured": !host.known_hosts.trim().is_empty(),
                "allowed_commands": host.allowed_commands,
                "permissions": host.permissions,
                "created_at": host.created_at,
            })
        })
        .collect();
    Ok(Json(
        serde_json::json!({ "hosts": views, "count": views.len() }),
    ))
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateHostRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.label.trim().is_empty() {
        return Err(ApiError::bad_request("host label is required"));
    }
    if !safe_token(&request.host, 255) {
        return Err(ApiError::bad_request(
            "invalid SSH host (no spaces, controls or option injection)",
        ));
    }
    if !safe_token(&request.username, 64) {
        return Err(ApiError::bad_request("invalid SSH username"));
    }
    if !(1..=65535).contains(&request.port) {
        return Err(ApiError::bad_request("invalid SSH port"));
    }
    if request.known_hosts.trim().is_empty() {
        return Err(ApiError::bad_request(
            "known_hosts is required: automatic host trust is refused",
        ));
    }
    if request.known_hosts.contains('\0') {
        return Err(ApiError::bad_request("invalid known_hosts content"));
    }
    if request.allowed_commands.is_empty() {
        return Err(ApiError::bad_request(
            "at least one allowed command is required",
        ));
    }
    for command in &request.allowed_commands {
        if command.trim().is_empty()
            || command.len() > 512
            || command.contains('\n')
            || command.contains('\0')
            || command.trim() == "*"
        {
            return Err(ApiError::bad_request(format!(
                "invalid allowed command '{command}'"
            )));
        }
    }
    let key_ref = match request
        .private_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(secret) => {
            let item = state
                .vault
                .put(
                    &state.workspace.id,
                    &format!("SSH key {}", request.label.trim()),
                    "ssh_key",
                    secret,
                    serde_json::json!({ "host": request.host }),
                )
                .await?;
            Some(format!("vault://{}", item.id))
        }
        None => request.key_ref,
    };
    if key_ref.is_none() {
        return Err(ApiError::bad_request(
            "a Vault-backed private key is required",
        ));
    }
    let now = Utc::now();
    let host = SshHostRecord {
        id: uuid::Uuid::now_v7().to_string(),
        workspace_id: state.workspace.id.to_string(),
        label: request.label.trim().to_owned(),
        host: request.host.trim().to_owned(),
        port: request.port,
        username: request.username.trim().to_owned(),
        key_ref,
        known_hosts: request.known_hosts,
        allowed_commands: request.allowed_commands,
        permissions: request.permissions,
        created_at: now,
        updated_at: now,
    };
    state.db.save_ssh_host(&host).await?;
    Ok(Json(serde_json::json!({
        "host": {
            "id": host.id,
            "label": host.label,
            "host": host.host,
            "port": host.port,
            "username": host.username,
            "key_configured": true,
            "allowed_commands": host.allowed_commands,
        },
        "note": "Clé privée stockée dans le Vault ; known_hosts strict, aucun TOFU.",
    })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let host = state.db.get_ssh_host(&id).await?;
    if host.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("ssh host not found"));
    }
    Ok(Json(serde_json::json!({
        "host": {
            "id": host.id,
            "label": host.label,
            "host": host.host,
            "port": host.port,
            "username": host.username,
            "key_configured": host.key_ref.is_some(),
            "known_hosts_configured": !host.known_hosts.trim().is_empty(),
            "allowed_commands": host.allowed_commands,
            "permissions": host.permissions,
            "created_at": host.created_at,
        },
    })))
}

async fn remove(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let host = state.db.get_ssh_host(&id).await?;
    if host.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("ssh host not found"));
    }
    if let Some(reference) = &host.key_ref {
        let item = VaultItemId::from(reference.trim_start_matches("vault://"));
        let _ = state.vault.delete(&item, "ssh host removal").await;
    }
    state.db.delete_ssh_host(&id).await?;
    Ok(Json(serde_json::json!({
        "removed": true,
        "note": "Clé Vault supprimée avec l'hôte.",
    })))
}

#[derive(Debug, serde::Deserialize)]
struct ExecRequest {
    command: String,
    #[serde(default)]
    approval_id: Option<String>,
}

async fn authorize(
    state: &AppState,
    host: &SshHostRecord,
    command: &str,
    approval_id: Option<&str>,
) -> ApiResult<Option<ApprovalId>> {
    let action = ActionRequest {
        action: "ssh.exec".to_owned(),
        tool: "ssh.exec".to_owned(),
        agent_id: None,
        mission_id: None,
        task_id: None,
        params: serde_json::json!({ "host_id": host.id, "command": command }),
        target: Some(format!("{}@{}:{}", host.username, host.host, host.port)),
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

async fn exec(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ExecRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let host = state.db.get_ssh_host(&id).await?;
    if host.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("ssh host not found"));
    }
    let approval = authorize(
        &state,
        &host,
        &request.command,
        request.approval_id.as_deref(),
    )
    .await?;
    let result = state.ssh.execute(&id, &request.command).await;
    if let Some(approval_id) = approval {
        match &result {
            Ok(execution) => {
                state
                    .approvals
                    .mark_executed(
                        &approval_id,
                        serde_json::json!({
                            "exit_code": execution.exit_code,
                            "success": execution.success,
                        }),
                    )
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
    let execution = result?;
    Ok(Json(serde_json::json!({
        "execution": execution,
        "stdout": execution.stdout,
        "stderr": execution.stderr,
        "exit_code": execution.exit_code,
        "success": execution.success,
    })))
}

async fn executions(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let host = state.db.get_ssh_host(&id).await?;
    if host.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("ssh host not found"));
    }
    Ok(Json(serde_json::json!({
        "host_id": id,
        "executions": state.ssh.executions(&id).await?,
    })))
}
