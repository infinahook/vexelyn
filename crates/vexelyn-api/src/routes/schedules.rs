use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use vexelyn_domain::ids::ScheduleId;
use vexelyn_domain::schedule::{Schedule, ScheduleKind};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/schedules", get(list).post(create))
        .route("/schedules/{id}", get(inspect).delete(delete))
        .route("/schedules/{id}/pause", post(pause))
        .route("/schedules/{id}/resume", post(resume))
        .route("/schedules/{id}/run", post(run_now))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "schedules": state.db.list_schedules().await? }),
    ))
}

#[derive(Debug, Deserialize)]
pub struct CreateSchedule {
    pub name: String,
    pub kind: ScheduleKind,
    pub expression: String,
    #[serde(default = "default_timezone")]
    pub timezone: String,
    pub target_kind: String,
    pub target_id: String,
    #[serde(default)]
    pub payload: serde_json::Value,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_timezone() -> String {
    "UTC".to_owned()
}
fn default_enabled() -> bool {
    true
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateSchedule>,
) -> ApiResult<Json<Schedule>> {
    if !matches!(request.target_kind.as_str(), "workflow" | "mission") {
        return Err(ApiError::bad_request(
            "target_kind must be 'workflow' or 'mission'",
        ));
    }
    let now = Utc::now();
    let mut schedule = Schedule {
        id: ScheduleId::new(),
        workspace_id: state.workspace.id.clone(),
        name: request.name,
        kind: request.kind,
        expression: request.expression,
        timezone: request.timezone,
        enabled: request.enabled,
        target_kind: request.target_kind,
        target_id: request.target_id,
        payload: request.payload,
        next_run_at: None,
        last_run_at: None,
        last_status: None,
        created_at: now,
        updated_at: now,
    };
    schedule.validate()?;
    // Validate the timezone and compute the first occurrence.
    if chrono_tz::Tz::from_str(&schedule.timezone).is_err() {
        return Err(ApiError::bad_request("unknown IANA timezone"));
    }
    schedule.next_run_at = vexelyn_automation::scheduler::next_run(&schedule, now)?;
    if schedule.next_run_at.is_none() {
        schedule.enabled = false;
    }
    state.db.upsert_schedule(&schedule).await?;
    Ok(Json(schedule))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Schedule>> {
    Ok(Json(state.db.get_schedule(&ScheduleId::from(id)).await?))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.delete_schedule(&ScheduleId::from(id)).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn pause(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Schedule>> {
    let mut schedule = state.db.get_schedule(&ScheduleId::from(id)).await?;
    schedule.enabled = false;
    schedule.updated_at = Utc::now();
    state.db.upsert_schedule(&schedule).await?;
    Ok(Json(schedule))
}

async fn resume(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Schedule>> {
    let mut schedule = state.db.get_schedule(&ScheduleId::from(id)).await?;
    schedule.enabled = true;
    schedule.updated_at = Utc::now();
    schedule.next_run_at = vexelyn_automation::scheduler::next_run(&schedule, Utc::now())?;
    state.db.upsert_schedule(&schedule).await?;
    Ok(Json(schedule))
}

async fn run_now(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut schedule = state.db.get_schedule(&ScheduleId::from(id)).await?;
    schedule.next_run_at = Some(Utc::now() - chrono::Duration::seconds(1));
    schedule.updated_at = Utc::now();
    state.db.upsert_schedule(&schedule).await?;
    Ok(Json(serde_json::json!({
        "queued": true,
        "message": "Le scheduler exécutera cette tâche dans les 10 prochaines secondes.",
    })))
}

use std::str::FromStr;
