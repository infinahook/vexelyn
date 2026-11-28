use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use vexelyn_domain::ids::{AgentId, ExecutionId, MissionId, TeamId};
use vexelyn_domain::mission::{Mission, MissionMode, MissionStatus, TaskStatus};
use vexelyn_runtime::mission::{MissionOutcome, MissionStart};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/missions", get(list).post(create))
        .route("/missions/{id}", get(inspect))
        .route("/missions/{id}/plan", post(plan))
        .route("/missions/{id}/start", post(start))
        .route("/missions/{id}/resume", post(resume))
        .route("/missions/{id}/recover", post(recover))
        .route("/missions/{id}/cancel", post(cancel))
}

async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let missions = state.db.list_missions(query.limit.unwrap_or(100)).await?;
    Ok(Json(serde_json::json!({ "missions": missions })))
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    #[serde(default)]
    limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMissionRequest {
    pub title: String,
    pub objective: String,
    #[serde(default)]
    pub mode: Option<MissionMode>,
    #[serde(default)]
    pub agent_ids: Vec<String>,
    #[serde(default)]
    pub team_id: Option<String>,
    #[serde(default)]
    pub orchestrator_agent_id: Option<String>,
    #[serde(default = "default_budget")]
    pub budget_usd: f64,
    #[serde(default)]
    pub max_parallel: Option<usize>,
    #[serde(default)]
    pub plan: bool,
}

fn default_budget() -> f64 {
    5.0
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateMissionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mode = request.mode.unwrap_or_default();
    let mut mission = Mission::new(
        state.workspace.id.clone(),
        request.title,
        request.objective,
        mode,
    );
    mission.budget_usd = request.budget_usd;
    if let Some(max_parallel) = request.max_parallel {
        mission.max_parallel = max_parallel;
    }
    mission.orchestrator_agent_id = request
        .orchestrator_agent_id
        .filter(|id| !id.is_empty())
        .map(AgentId::from);
    mission.validate()?;
    state.db.upsert_mission(&mission).await?;
    if request.plan {
        let mut agent_ids: Vec<AgentId> =
            request.agent_ids.into_iter().map(AgentId::from).collect();
        if let Some(team_id) = request.team_id {
            let team = state.db.get_team(&TeamId::from(team_id)).await?;
            if agent_ids.is_empty() {
                agent_ids = team.member_ids.clone();
            }
            if mission.orchestrator_agent_id.is_none() {
                mission.orchestrator_agent_id = Some(team.orchestrator_id.clone());
                mission.validate()?;
                state.db.upsert_mission(&mission).await?;
            }
        }
        let start = MissionStart {
            mission_id: mission.id.clone(),
            agent_ids,
            orchestrator_agent_id: mission.orchestrator_agent_id.clone(),
        };
        let planned = state.missions.plan(start).await?;
        let tasks = state.db.list_tasks(&planned.id).await?;
        return Ok(Json(serde_json::json!({
            "mission": planned,
            "tasks": tasks,
            "planned": true,
        })));
    }
    Ok(Json(serde_json::json!({
        "mission": mission,
        "tasks": [],
        "planned": false,
    })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mission = state.db.get_mission(&MissionId::from(id)).await?;
    let tasks = state.db.list_tasks(&mission.id).await?;
    let executions = state.db.list_executions(100).await?;
    let executions = executions
        .into_iter()
        .filter(|execution| {
            execution.get("mission_id").and_then(|value| value.as_str())
                == Some(mission.id.as_str())
        })
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({
        "mission": mission,
        "tasks": tasks,
        "executions": executions,
    })))
}

#[derive(Debug, Deserialize, Default)]
pub struct PlanRequest {
    #[serde(default)]
    pub agent_ids: Vec<String>,
    #[serde(default)]
    pub team_id: Option<String>,
    #[serde(default)]
    pub orchestrator_agent_id: Option<String>,
}

async fn plan(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<PlanRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mission = state
        .missions
        .plan(MissionStart {
            mission_id: MissionId::from(id),
            agent_ids: request.agent_ids.into_iter().map(AgentId::from).collect(),
            orchestrator_agent_id: request.orchestrator_agent_id.map(AgentId::from),
        })
        .await?;
    let tasks = state.db.list_tasks(&mission.id).await?;
    Ok(Json(
        serde_json::json!({ "mission": mission, "tasks": tasks }),
    ))
}

async fn start(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let outcome = state.missions.start(&MissionId::from(id)).await?;
    Ok(Json(outcome_value(outcome)))
}

async fn recover(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let outcome = state.missions.recover(&MissionId::from(id)).await?;
    Ok(Json(outcome_value(outcome)))
}

async fn resume(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ResumeRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let outcome = state
        .missions
        .resume(
            &MissionId::from(id),
            &ExecutionId::from(request.execution_id),
        )
        .await?;
    Ok(Json(outcome_value(outcome)))
}

#[derive(Debug, Deserialize)]
struct ResumeRequest {
    execution_id: String,
}

async fn cancel(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut mission = state.db.get_mission(&MissionId::from(id)).await?;
    if mission.status.is_terminal() {
        return Err(ApiError::conflict("mission is already terminal"));
    }
    mission.status = MissionStatus::Cancelled;
    mission.completed_at = Some(Utc::now());
    state.db.upsert_mission(&mission).await?;
    for mut task in state.db.list_tasks(&mission.id).await? {
        if !task.status.is_terminal() {
            task.status = TaskStatus::Cancelled;
            task.completed_at = Some(Utc::now());
            state.db.upsert_task(&task).await?;
        }
    }
    Ok(Json(serde_json::json!({ "mission": mission })))
}

fn outcome_value(outcome: MissionOutcome) -> serde_json::Value {
    match outcome {
        MissionOutcome::Completed { mission, report } => serde_json::json!({
            "status": "completed",
            "mission": mission,
            "report": report,
        }),
        MissionOutcome::WaitingApproval {
            mission_id,
            task_id,
            execution_id,
            approval_id,
        } => serde_json::json!({
            "status": "waiting_approval",
            "mission_id": mission_id,
            "task_id": task_id,
            "execution_id": execution_id,
            "approval_id": approval_id,
        }),
        MissionOutcome::Failed { mission_id, error } => serde_json::json!({
            "status": "failed",
            "mission_id": mission_id,
            "error": error,
        }),
        MissionOutcome::Cancelled { mission_id } => serde_json::json!({
            "status": "cancelled",
            "mission_id": mission_id,
        }),
    }
}
