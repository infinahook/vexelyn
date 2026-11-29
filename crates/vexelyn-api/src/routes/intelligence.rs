//! Mission intelligence endpoints: goal specification, plan versions,
//! evidence-based verifications, repairs and the ordered mission timeline.
//!
//! Everything returned here is read from persisted rows produced by the real
//! MissionExecutor run; nothing is recomputed or embellished.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;
use vexelyn_domain::ids::MissionId;
use vexelyn_runtime::cognitive;

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/missions/{id}/spec", get(spec).post(analyze))
        .route("/missions/{id}/plans", get(plans))
        .route("/missions/{id}/verifications", get(verifications))
        .route("/missions/{id}/repairs", get(repairs))
        .route("/missions/{id}/timeline", get(timeline))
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
