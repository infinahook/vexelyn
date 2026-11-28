use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use syntara_domain::ids::{ApprovalId, MissionId, PolicyId};
use syntara_domain::policy::{ApprovalStatus, PolicyEffect, PolicyRule, RiskLevel};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/approvals", get(approvals))
        .route("/approvals/{id}", get(approval))
        .route("/approvals/{id}/approve", post(approve))
        .route("/approvals/{id}/reject", post(reject))
        .route("/audit", get(audit))
        .route("/audit/verify", get(verify_audit))
        .route("/policies", get(policies).post(upsert_policy))
        .route("/policies/{id}", axum::routing::delete(delete_policy))
}

#[derive(Debug, Deserialize)]
struct ApprovalQuery {
    status: Option<String>,
    #[serde(default)]
    limit: Option<i64>,
}

async fn approvals(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ApprovalQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let status = match query.status.as_deref() {
        Some("pending") => Some(ApprovalStatus::Pending),
        Some("approved") => Some(ApprovalStatus::Approved),
        Some("rejected") => Some(ApprovalStatus::Rejected),
        Some("executed") => Some(ApprovalStatus::Executed),
        Some("expired") => Some(ApprovalStatus::Expired),
        Some(_) => return Err(ApiError::bad_request("unknown approval status")),
        None => None,
    };
    let approvals = state
        .db
        .list_approvals(status, query.limit.unwrap_or(200))
        .await?;
    Ok(Json(serde_json::json!({ "approvals": approvals })))
}

async fn approval(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "approval": state.approvals.get(&ApprovalId::from(id)).await?
    })))
}

#[derive(Debug, Deserialize, Default)]
struct DecisionRequest {
    #[serde(default)]
    note: Option<String>,
}

async fn approve(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<DecisionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let approval_id = ApprovalId::from(id);
    let approval = state
        .approvals
        .decide(&approval_id, true, request.note, "user")
        .await?;
    let resumed = resume_for_approval(&state, &approval_id).await;
    let ecosystem_permission =
        crate::routes::ecosystem::grant_permission_from_approval(&state, &approval).await?;
    Ok(Json(serde_json::json!({
        "approval": approval,
        "resumed": resumed,
        "ecosystem_permission": ecosystem_permission,
    })))
}

async fn reject(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<DecisionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let approval_id = ApprovalId::from(id);
    let approval = state
        .approvals
        .decide(&approval_id, false, request.note, "user")
        .await?;
    let cancelled = cancel_for_approval(&state, &approval_id).await;
    Ok(Json(serde_json::json!({
        "approval": approval,
        "cancelled": cancelled,
    })))
}

async fn resume_for_approval(state: &AppState, approval_id: &ApprovalId) -> serde_json::Value {
    // A workflow owns its agent executions; resume the workflow first so a
    // nested approval is not resumed twice.
    if let Ok(runs) = state.db.list_waiting_workflow_runs().await {
        for run in runs {
            let pending_id = run
                .state
                .get("pending")
                .and_then(|pending| pending.get("approval_id"))
                .and_then(|value| value.as_str());
            if pending_id == Some(approval_id.as_str()) {
                return match state.workflows.resume(&run.id).await {
                    Ok(outcome) => serde_json::json!({
                        "kind": "workflow",
                        "run_id": run.id,
                        "outcome": format!("{outcome:?}"),
                    }),
                    Err(error) => serde_json::json!({
                        "kind": "workflow",
                        "run_id": run.id,
                        "error": error.to_string(),
                    }),
                };
            }
        }
    }
    if let Ok(executions) = state.db.list_waiting_executions().await {
        for execution in executions {
            let pending_id = execution
                .get("pending")
                .and_then(|pending| pending.get("approval_id"))
                .and_then(|value| value.as_str());
            if pending_id != Some(approval_id.as_str()) {
                continue;
            }
            let execution_id = execution
                .get("id")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            let mission_id = execution
                .get("mission_id")
                .and_then(|value| value.as_str())
                .map(MissionId::from);
            let result = if let Some(mission_id) = mission_id {
                state
                    .missions
                    .resume(
                        &mission_id,
                        &syntara_domain::ids::ExecutionId::from(execution_id),
                    )
                    .await
                    .map(|outcome| format!("{outcome:?}"))
            } else {
                state
                    .agents
                    .resume(&syntara_domain::ids::ExecutionId::from(execution_id))
                    .await
                    .map(|outcome| format!("{outcome:?}"))
            };
            return match result {
                Ok(outcome) => serde_json::json!({
                    "kind": "execution",
                    "execution_id": execution_id,
                    "outcome": outcome,
                }),
                Err(error) => serde_json::json!({
                    "kind": "execution",
                    "execution_id": execution_id,
                    "error": error.to_string(),
                }),
            };
        }
    }
    serde_json::json!({ "kind": "none", "message": "no waiting execution matched this approval" })
}

async fn cancel_for_approval(state: &AppState, approval_id: &ApprovalId) -> serde_json::Value {
    let mut cancelled = Vec::new();
    if let Ok(runs) = state.db.list_waiting_workflow_runs().await {
        for run in runs {
            let pending_id = run
                .state
                .get("pending")
                .and_then(|pending| pending.get("approval_id"))
                .and_then(|value| value.as_str());
            if pending_id == Some(approval_id.as_str())
                && state.workflows.cancel(&run.id).await.is_ok()
            {
                cancelled.push(format!("workflow:{}", run.id));
            }
        }
    }
    if let Ok(executions) = state.db.list_waiting_executions().await {
        for execution in executions {
            let pending_id = execution
                .get("pending")
                .and_then(|pending| pending.get("approval_id"))
                .and_then(|value| value.as_str());
            if pending_id == Some(approval_id.as_str()) {
                let execution_id = execution
                    .get("id")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default();
                if state
                    .agents
                    .cancel(
                        &syntara_domain::ids::ExecutionId::from(execution_id),
                        "approval rejected by user",
                    )
                    .await
                    .is_ok()
                {
                    cancelled.push(format!("execution:{execution_id}"));
                }
                if let Some(mission_id) = execution
                    .get("mission_id")
                    .and_then(|value| value.as_str())
                    .map(MissionId::from)
                {
                    if let Ok(mut mission) = state.db.get_mission(&mission_id).await {
                        mission.status = syntara_domain::mission::MissionStatus::Failed;
                        mission.completed_at = Some(Utc::now());
                        let _ = state.db.upsert_mission(&mission).await;
                    }
                }
            }
        }
    }
    serde_json::json!({ "cancelled": cancelled })
}

#[derive(Debug, Deserialize)]
struct AuditQuery {
    #[serde(default)]
    limit: Option<i64>,
}

async fn audit(
    State(state): State<Arc<AppState>>,
    Query(query): Query<AuditQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "events": state.audit.list(query.limit.unwrap_or(200)).await?,
    })))
}

async fn verify_audit(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "verification": state.audit.verify().await?,
    })))
}

async fn policies(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "policies": state.db.list_policies().await? }),
    ))
}

#[derive(Debug, Deserialize)]
struct NewPolicy {
    #[serde(default)]
    id: Option<String>,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default = "default_priority")]
    priority: i32,
    #[serde(default = "default_enabled")]
    enabled: bool,
    effect: PolicyEffect,
    #[serde(default = "default_risk")]
    risk_at_or_above: RiskLevel,
    #[serde(default)]
    tools: Vec<String>,
    #[serde(default)]
    agents: Vec<String>,
    #[serde(default)]
    targets: Vec<String>,
    #[serde(default)]
    conditions: serde_json::Value,
}

fn default_priority() -> i32 {
    100
}
fn default_enabled() -> bool {
    true
}
fn default_risk() -> RiskLevel {
    RiskLevel::Delete
}

async fn upsert_policy(
    State(state): State<Arc<AppState>>,
    Json(request): Json<NewPolicy>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.name.trim().is_empty() {
        return Err(ApiError::bad_request("policy name is required"));
    }
    let now = Utc::now();
    let rule = PolicyRule {
        id: request.id.map(PolicyId::from).unwrap_or_default(),
        workspace_id: state.workspace.id.clone(),
        name: request.name,
        description: request.description,
        priority: request.priority.clamp(-1000, 9_999),
        enabled: request.enabled,
        effect: request.effect,
        risk_at_or_above: request.risk_at_or_above,
        tools: request.tools,
        agents: request.agents,
        targets: request.targets,
        conditions: request.conditions,
        builtin: false,
        expires_at: None,
        created_at: now,
        updated_at: now,
    };
    state.db.upsert_policy(&rule).await?;
    state
        .audit
        .record(
            &state.workspace.id,
            "policy.updated",
            "user",
            "policy.write",
            Some(&rule.id.to_string()),
            Some("allow"),
            serde_json::json!({ "name": rule.name, "effect": rule.effect, "priority": rule.priority }),
        )
        .await?;
    Ok(Json(serde_json::json!({ "policy": rule })))
}

async fn delete_policy(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.delete_policy(&PolicyId::from(id)).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}
