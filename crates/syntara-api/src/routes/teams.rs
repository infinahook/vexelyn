use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use syntara_domain::agent::AgentTeam;
use syntara_domain::ids::{AgentId, TeamId};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/teams", get(list).post(create))
        .route("/teams/{id}", get(inspect).put(update).delete(delete))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "teams": state.db.list_teams().await? }),
    ))
}

#[derive(Debug, Deserialize)]
struct TeamRequest {
    name: String,
    #[serde(default)]
    description: String,
    orchestrator_id: String,
    #[serde(default)]
    member_ids: Vec<String>,
    #[serde(default)]
    rules: String,
    #[serde(default)]
    shared_memory: bool,
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<TeamRequest>,
) -> ApiResult<Json<AgentTeam>> {
    let now = Utc::now();
    let team = AgentTeam {
        id: TeamId::new(),
        workspace_id: state.workspace.id.clone(),
        name: request.name,
        description: request.description,
        orchestrator_id: AgentId::from(request.orchestrator_id),
        member_ids: request.member_ids.into_iter().map(AgentId::from).collect(),
        rules: request.rules,
        shared_memory: request.shared_memory,
        created_at: now,
        updated_at: now,
    };
    if team.name.trim().is_empty() {
        return Err(ApiError::bad_request("team name is required"));
    }
    state.db.get_agent(&team.orchestrator_id).await?;
    for member in &team.member_ids {
        state.db.get_agent(member).await?;
    }
    state.db.upsert_team(&team).await?;
    Ok(Json(team))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<AgentTeam>> {
    Ok(Json(state.db.get_team(&TeamId::from(id)).await?))
}

async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<TeamRequest>,
) -> ApiResult<Json<AgentTeam>> {
    let mut team = state.db.get_team(&TeamId::from(id)).await?;
    team.name = request.name;
    team.description = request.description;
    team.orchestrator_id = AgentId::from(request.orchestrator_id);
    team.member_ids = request.member_ids.into_iter().map(AgentId::from).collect();
    team.rules = request.rules;
    team.shared_memory = request.shared_memory;
    team.updated_at = Utc::now();
    state.db.upsert_team(&team).await?;
    Ok(Json(team))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.delete_team(&TeamId::from(id)).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}
