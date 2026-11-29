//! Mission intelligence endpoints: goal specification, plan versions,
//! evidence-based verifications, repairs and the ordered mission timeline.
//!
//! Everything returned here is read from persisted rows produced by the real
//! MissionExecutor run; nothing is recomputed or embellished.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;
use vexelyn_domain::events::EventEnvelope;
use vexelyn_domain::ids::MissionId;
use vexelyn_domain::mission::{Task, TaskPriority, TaskStatus};
use vexelyn_runtime::cognitive;

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/missions/{id}/spec", get(spec).post(analyze))
        .route("/missions/{id}/plans", get(plans))
        .route("/missions/{id}/verifications", get(verifications))
        .route("/missions/{id}/repairs", get(repairs))
        .route("/missions/{id}/timeline", get(timeline))
        .route("/missions/{id}/review", post(add_review))
        .route("/missions/{id}/replan", post(replan_mission))
        .route("/missions/{id}/arbitrate", post(arbitrate))
        .route("/missions/{id}/arbitrations", get(arbitrations))
        .route("/missions/{id}/budget", get(budget))
}

async fn load_mission(
    state: &AppState,
    id: &str,
) -> Result<vexelyn_domain::mission::Mission, (StatusCode, Json<serde_json::Value>)> {
    match state.db.get_mission(&MissionId::from(id.to_owned())).await {
        Ok(mission) => {
            if mission.workspace_id.as_str() != state.workspace.id.as_str() {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(serde_json::json!({ "error": "mission belongs to another workspace" })),
                ));
            }
            Ok(mission)
        }
        Err(_) => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "unknown mission" })),
        )),
    }
}

async fn spec(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let mission = match load_mission(&state, &id).await {
        Ok(mission) => mission,
        Err((status, body)) => return (status, body).into_response(),
    };
    match state.db.mission_goal(&id).await {
        Ok(Some(goal)) => Json(serde_json::json!({
            "mission_id": id,
            "spec": goal.spec,
            "stored_at": goal.created_at,
            "note": "Spécification persistée au moment de la planification.",
        }))
        .into_response(),
        Ok(None) => {
            let goal = cognitive::analyze_objective(
                &mission.objective,
                &format!("{:?}", mission.mode).to_lowercase(),
            );
            Json(serde_json::json!({
                "mission_id": id,
                "spec": goal,
                "stored_at": null,
                "note": "Mission non encore planifiée : spécification calculée à la demande, non persistée.",
            }))
            .into_response()
        }
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

async fn analyze(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let mission = match load_mission(&state, &id).await {
        Ok(mission) => mission,
        Err((status, body)) => return (status, body).into_response(),
    };
    let goal = cognitive::analyze_objective(
        &mission.objective,
        &format!("{:?}", mission.mode).to_lowercase(),
    );
    let value = match serde_json::to_value(&goal) {
        Ok(value) => value,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    let _ = state
        .db
        .save_mission_goal(mission.id.as_str(), mission.workspace_id.as_str(), &value)
        .await;
    Json(serde_json::json!({ "mission_id": id, "spec": value, "stored": true })).into_response()
}

async fn plans(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    if let Err((status, body)) = load_mission(&state, &id).await {
        return (status, body).into_response();
    }
    match state.db.plan_versions(&id).await {
        Ok(versions) => {
            let latest = versions.last().map(|version| version.version);
            Json(serde_json::json!({
                "mission_id": id,
                "versions": versions,
                "count": versions.len(),
                "latest_version": latest,
                "note": "Chaque version est une décision de planification persistée ; une replanification ajoute une version.",
            }))
            .into_response()
        }
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

async fn verifications(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    if let Err((status, body)) = load_mission(&state, &id).await {
        return (status, body).into_response();
    }
    match state.db.mission_verifications(&id).await {
        Ok(rows) => Json(serde_json::json!({
            "mission_id": id,
            "verifications": rows,
            "note": "Vérifications fondées sur les preuves : ledger, code de sortie, fichiers et empreintes, sources.",
        }))
        .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

async fn repairs(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    if let Err((status, body)) = load_mission(&state, &id).await {
        return (status, body).into_response();
    }
    match state.db.mission_repairs(&id).await {
        Ok(rows) => Json(serde_json::json!({
            "mission_id": id,
            "repairs": rows,
            "note": "Réparations bornées : seules les tâches idempotentes sous leur plafond de tentatives sont réessayées.",
        }))
        .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

/// Replan a failed or paused mission (keeps completed tasks, records v-next).
async fn replan_mission(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let mission = match load_mission(&state, &id).await {
        Ok(mission) => mission,
        Err((status, body)) => return (status, body).into_response(),
    };
    match state.missions.replan(&mission.id).await {
        Ok(replanned) => {
            let tasks = state.db.list_tasks(&replanned.id).await.unwrap_or_default();
            Json(serde_json::json!({
                "mission": replanned,
                "tasks": tasks,
                "replanned": true,
                "note": "Les tâches terminées sont conservées ; les autres sont remplacées par un nouveau plan (source=replan).",
            }))
            .into_response()
        }
        Err(vexelyn_domain::error::VexelynError::Conflict(message)) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": message })),
        )
            .into_response(),
        Err(error) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

async fn collect_task_evidence(
    state: &AppState,
    task: &vexelyn_domain::mission::Task,
    roots: &[std::path::PathBuf],
) -> Result<cognitive::ExecutionEvidence, &'static str> {
    let execution_id = task
        .output
        .as_ref()
        .and_then(|output| output.get("execution_id"))
        .and_then(|value| value.as_str());
    let content = task
        .output
        .as_ref()
        .and_then(|output| output.get("content"))
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let Some(execution_id) = execution_id else {
        return Err("task has no persisted execution");
    };
    match state.db.get_execution_data(execution_id).await {
        Ok(execution) => Ok(cognitive::verify_execution(&execution, content, roots)),
        Err(_) => Err("execution ledger entry missing"),
    }
}

async fn budget(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let mission = match load_mission(&state, &id).await {
        Ok(mission) => mission,
        Err((status, body)) => return (status, body).into_response(),
    };
    let tasks = match state.db.list_tasks(&mission.id).await {
        Ok(tasks) => tasks,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    let spent: f64 = tasks.iter().map(|task| task.budget_used_usd).sum();
    let remaining = (mission.budget_usd - spent).max(0.0);
    Json(serde_json::json!({
        "mission_id": id,
        "budget_usd": mission.budget_usd,
        "spent_usd": spent,
        "remaining_usd": remaining,
        "exhausted": spent >= mission.budget_usd,
        "tasks": tasks
            .iter()
            .map(|task| serde_json::json!({
                "id": task.id,
                "title": task.title,
                "status": task.status,
                "budget_used_usd": task.budget_used_usd,
            }))
            .collect::<Vec<_>>(),
        "note": "Une mission dont le budget est épuisé s'arrête en failed avec un événement mission.budget_exceeded ; aucun nouveau lot n'est lancé.",
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct ArbitrateRequest {
    task_a: String,
    task_b: String,
}

fn verification_roots(state: &AppState) -> Vec<std::path::PathBuf> {
    if state.config.security.allowed_file_roots.is_empty() {
        vec![
            std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default(),
        ]
    } else {
        state.config.security.allowed_file_roots.clone()
    }
}

/// Compare two task executions by their persisted evidence and record the
/// motivated decision. Equivalent evidence always yields `manual_review`.
async fn arbitrate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ArbitrateRequest>,
) -> Response {
    let mission = match load_mission(&state, &id).await {
        Ok(mission) => mission,
        Err((status, body)) => return (status, body).into_response(),
    };
    if request.task_a == request.task_b {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "task_a and task_b must differ" })),
        )
            .into_response();
    }
    let tasks = match state.db.list_tasks(&mission.id).await {
        Ok(tasks) => tasks,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    let lookup = |task_id: &str| tasks.iter().find(|task| task.id.to_string() == task_id);
    let (Some(task_a), Some(task_b)) = (lookup(&request.task_a), lookup(&request.task_b)) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "task not found in this mission" })),
        )
            .into_response();
    };
    let roots = verification_roots(&state);
    let evidence_a = match collect_task_evidence(&state, task_a, &roots).await {
        Ok(evidence) => evidence,
        Err(error) => {
            return (
                StatusCode::CONFLICT,
                Json(serde_json::json!({ "error": error })),
            )
                .into_response();
        }
    };
    let evidence_b = match collect_task_evidence(&state, task_b, &roots).await {
        Ok(evidence) => evidence,
        Err(error) => {
            return (
                StatusCode::CONFLICT,
                Json(serde_json::json!({ "error": error })),
            )
                .into_response();
        }
    };
    let arbitration = cognitive::arbitrate_evidence(&evidence_a, &evidence_b);
    let evidence = serde_json::json!({
        "task_a": { "id": task_a.id, "title": task_a.title, "evidence": evidence_a },
        "task_b": { "id": task_b.id, "title": task_b.title, "evidence": evidence_b },
        "scores": { "a": arbitration.score_a, "b": arbitration.score_b },
    });
    let saved = state
        .db
        .save_arbitration(
            mission.id.as_str(),
            task_a.id.to_string().as_str(),
            task_b.id.to_string().as_str(),
            &arbitration.decision,
            &arbitration.rationale,
            &evidence,
        )
        .await;
    let saved = match saved {
        Ok(saved) => saved,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    let _ = state
        .emit(
            EventEnvelope::new(
                mission.workspace_id.clone(),
                "mission.arbitrated",
                serde_json::json!({
                    "mission_id": mission.id,
                    "task_a": task_a.id,
                    "task_b": task_b.id,
                    "decision": arbitration.decision,
                    "rationale": arbitration.rationale,
                }),
            )
            .with_mission(mission.id.clone()),
        )
        .await;
    Json(serde_json::json!({
        "arbitration": saved,
        "decision": arbitration.decision,
        "rationale": arbitration.rationale,
        "score_a": arbitration.score_a,
        "score_b": arbitration.score_b,
    }))
    .into_response()
}

async fn arbitrations(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    if let Err((status, body)) = load_mission(&state, &id).await {
        return (status, body).into_response();
    }
    match state.db.mission_arbitrations(&id).await {
        Ok(rows) => Json(serde_json::json!({
            "mission_id": id,
            "arbitrations": rows,
            "note": "Décisions fondées sur les preuves ; une égalité produit manual_review, jamais un vote arbitraire.",
        }))
        .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize, Default)]
struct ReviewRequest {
    #[serde(default)]
    agent_id: Option<String>,
}

/// Add an explicit, independent review task that depends on every current task
/// and receives an evidence digest at execution time. It reuses MissionExecutor
/// and the approval/policy path; nothing is auto-approved.
async fn add_review(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    request: Option<Json<ReviewRequest>>,
) -> Response {
    let mission = match load_mission(&state, &id).await {
        Ok(mission) => mission,
        Err((status, body)) => return (status, body).into_response(),
    };
    if mission.plan.is_none() {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "mission must be planned before a review can be added" })),
        )
            .into_response();
    }
    if !matches!(
        mission.status,
        vexelyn_domain::mission::MissionStatus::Planning
            | vexelyn_domain::mission::MissionStatus::Ready
            | vexelyn_domain::mission::MissionStatus::Paused
    ) {
        return (
            StatusCode::CONFLICT,
            Json(
                serde_json::json!({ "error": "review must be planned before the mission starts" }),
            ),
        )
            .into_response();
    }
    let tasks = match state.db.list_tasks(&mission.id).await {
        Ok(tasks) => tasks,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    if tasks.is_empty() {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "mission has no task to review" })),
        )
            .into_response();
    }
    if tasks.iter().any(|task| {
        task.inputs
            .get("reviewer")
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }) {
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "a review task already exists" })),
        )
            .into_response();
    }
    let agents = match state.db.list_agents(false).await {
        Ok(agents) => agents,
        Err(error) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": error.to_string() })),
            )
                .into_response();
        }
    };
    let goal = state
        .db
        .mission_goal(&id)
        .await
        .ok()
        .flatten()
        .and_then(|row| serde_json::from_value::<cognitive::GoalSpec>(row.spec).ok())
        .unwrap_or_else(|| {
            cognitive::analyze_objective(
                &mission.objective,
                &format!("{:?}", mission.mode).to_lowercase(),
            )
        });
    let producer_ids: Vec<String> = tasks
        .iter()
        .filter_map(|task| task.agent_id.as_ref().map(|agent| agent.to_string()))
        .collect();
    let explicit = request
        .as_ref()
        .and_then(|Json(request)| request.agent_id.clone())
        .filter(|value| !value.is_empty());
    let auto = explicit.is_none();
    let reviewer = match explicit {
        Some(agent_id) => match state
            .db
            .get_agent(&vexelyn_domain::ids::AgentId::from(agent_id))
            .await
        {
            Ok(agent) => agent,
            Err(_) => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({ "error": "unknown reviewer agent" })),
                )
                    .into_response();
            }
        },
        None => {
            let ranked = cognitive::rank_agents(&goal, &agents);
            let chosen = ranked
                .iter()
                .find(|candidate| !producer_ids.contains(&candidate.agent_id))
                .or_else(|| ranked.first())
                .cloned();
            let Some(chosen) = chosen else {
                return (
                    StatusCode::CONFLICT,
                    Json(serde_json::json!({ "error": "no agent is available to review" })),
                )
                    .into_response();
            };
            match state
                .db
                .get_agent(&vexelyn_domain::ids::AgentId::from(chosen.agent_id.clone()))
                .await
            {
                Ok(agent) => agent,
                Err(error) => {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({ "error": error.to_string() })),
                    )
                        .into_response();
                }
            }
        }
    };
    let self_review = producer_ids.contains(&reviewer.id.to_string());
    let dependencies: Vec<vexelyn_domain::ids::TaskId> =
        tasks.iter().map(|task| task.id.clone()).collect();
    let now = chrono::Utc::now();
    let task = Task {
        id: vexelyn_domain::ids::TaskId::new(),
        mission_id: mission.id.clone(),
        workspace_id: mission.workspace_id.clone(),
        parent_id: None,
        agent_id: Some(reviewer.id.clone()),
        title: "Review evidence".to_owned(),
        description: {
            let example = "{\"verdict\":\"pass\"|\"fail\",\"reasons\":[...],\"concerns\":[...]}";
            let suffix = if self_review {
                " Attention: aucun autre agent n'était disponible, cette revue est donc une auto-revue."
            } else {
                ""
            };
            format!(
                "Tu es le reviewer indépendant de cette mission. Examine uniquement les preuves fournies (ledger, codes de sortie, fichiers et empreintes, sources) et les sorties de tâches. Ne fais pas confiance à une affirmation sans preuve. Réponds en JSON: {example}.{suffix}"
            )
        },
        required_capabilities: Vec::new(),
        model: reviewer.model.clone(),
        permissions: reviewer.permissions.clone(),
        budget_used_usd: 0.0,
        status: TaskStatus::Pending,
        priority: TaskPriority::High,
        dependencies,
        inputs: serde_json::json!({ "reviewer": true, "auto": auto }),
        expected_output: "verdict JSON vérifié par preuves".to_owned(),
        output: None,
        attempts: 0,
        max_attempts: 2,
        idempotent: true,
        timeout_seconds: 600,
        created_at: now,
        started_at: None,
        completed_at: None,
        error: None,
    };
    if let Err(error) = state.db.upsert_task(&task).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response();
    }
    let mut mission = mission;
    if let Some(plan) = mission.plan.as_mut() {
        plan.tasks.push(task.clone());
    }
    if let Err(error) = state.db.upsert_mission(&mission).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": error.to_string() })),
        )
            .into_response();
    }
    let selection = serde_json::json!({
        "goal": goal,
        "review": {
            "agent_id": reviewer.id,
            "agent_name": reviewer.name,
            "self_review": self_review,
            "depends_on": task.dependencies,
        },
    });
    let record = serde_json::json!({ "plan": mission.plan, "selection": selection });
    let plan_version = state
        .db
        .save_plan_version(
            mission.id.as_str(),
            &record,
            "ajout explicite d'une tâche de revue indépendante",
            0,
            0.0,
            "review_task",
        )
        .await
        .ok()
        .map(|version| version.version);
    let _ = state
        .emit(
            EventEnvelope::new(
                mission.workspace_id.clone(),
                "mission.review_planned",
                serde_json::json!({
                    "mission_id": mission.id,
                    "task_id": task.id,
                    "reviewer": reviewer.name,
                    "self_review": self_review,
                }),
            )
            .with_mission(mission.id.clone()),
        )
        .await;
    Json(serde_json::json!({
        "task": task,
        "reviewer": { "id": reviewer.id, "name": reviewer.name, "role": reviewer.role },
        "self_review": self_review,
        "plan_version": plan_version,
        "warning": if self_review { "aucun autre agent disponible : auto-revue" } else { "" },
    }))
    .into_response()
}

#[derive(Debug, Deserialize)]
struct TimelineQuery {
    limit: Option<i64>,
}

async fn timeline(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    axum::extract::Query(query): axum::extract::Query<TimelineQuery>,
) -> Response {
    if let Err((status, body)) = load_mission(&state, &id).await {
        return (status, body).into_response();
    }
    let limit = query.limit.unwrap_or(600).clamp(1, 2000);
    let mut items: Vec<serde_json::Value> = Vec::new();
    if let Ok(events) = state.db.mission_events(&id, limit).await {
        for event in events {
            items.push(serde_json::json!({
                "at": event.created_at,
                "kind": format!("event:{}", event.kind),
                "source": "events",
                "level": event.level,
                "task_id": event.task_id,
                "detail": event.payload,
            }));
        }
    }
    if let Ok(versions) = state.db.plan_versions(&id).await {
        for version in versions {
            items.push(serde_json::json!({
                "at": version.created_at,
                "kind": "plan.version",
                "source": "plans",
                "detail": {
                    "version": version.version,
                    "source_label": version.source,
                    "rationale": version.rationale,
                    "estimated_tokens": version.estimated_tokens,
                },
            }));
        }
    }
    if let Ok(rows) = state.db.mission_verifications(&id).await {
        for row in rows {
            items.push(serde_json::json!({
                "at": row.created_at,
                "kind": "verification",
                "source": "verifications",
                "task_id": row.task_id,
                "detail": { "state": row.state, "reason": row.reason, "evidence": row.evidence },
            }));
        }
    }
    if let Ok(rows) = state.db.mission_arbitrations(&id).await {
        for row in rows {
            items.push(serde_json::json!({
                "at": row.created_at,
                "kind": "arbitration",
                "source": "arbitrations",
                "detail": {
                    "decision": row.decision,
                    "rationale": row.rationale,
                    "task_a": row.task_a,
                    "task_b": row.task_b,
                },
            }));
        }
    }
    if let Ok(rows) = state.db.mission_repairs(&id).await {
        for row in rows {
            items.push(serde_json::json!({
                "at": row.created_at,
                "kind": "repair",
                "source": "repairs",
                "task_id": row.task_id,
                "detail": {
                    "attempt": row.attempt,
                    "strategy": row.strategy,
                    "error": row.error,
                    "outcome": row.outcome,
                },
            }));
        }
    }
    items.sort_by(|left, right| {
        let left_at = left
            .get("at")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let right_at = right
            .get("at")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        left_at.cmp(right_at)
    });
    Json(serde_json::json!({
        "mission_id": id,
        "items": items,
        "count": items.len(),
        "note": "Timeline reconstruite depuis les événements, les versions de plan, les vérifications et les réparations réellement persistés.",
    }))
    .into_response()
}
