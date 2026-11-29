use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;

use crate::artifacts::{self, Artifact, DOWNLOAD_LIMIT, MAX_ARTIFACTS, PREVIEW_LIMIT};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/artifacts", get(list))
        .route("/artifacts/{id}", get(detail))
        .route("/artifacts/{id}/download", get(download))
}

fn roots(state: &AppState) -> Vec<PathBuf> {
    if state.config.security.allowed_file_roots.is_empty() {
        vec![
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_default(),
        ]
    } else {
        state.config.security.allowed_file_roots.clone()
    }
}

async fn collect(state: &AppState) -> Vec<Artifact> {
    let executions = match state.db.list_executions(MAX_ARTIFACTS as i64).await {
        Ok(executions) => executions,
        Err(_) => return Vec::new(),
    };
    artifacts::collect(&executions, &roots(state), state.workspace.id.as_str())
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    mission_id: Option<String>,
    task_id: Option<String>,
    agent_id: Option<String>,
    limit: Option<usize>,
    q: Option<String>,
}

async fn list(State(state): State<Arc<AppState>>, Query(query): Query<ListQuery>) -> Response {
    let mut items = collect(&state).await;
    if let Some(mission) = query.mission_id.as_deref().filter(|v| !v.is_empty()) {
        items.retain(|artifact| artifact.mission_id.as_deref() == Some(mission));
    }
    if let Some(task) = query.task_id.as_deref().filter(|v| !v.is_empty()) {
        items.retain(|artifact| artifact.task_id.as_deref() == Some(task));
    }
    if let Some(agent) = query.agent_id.as_deref().filter(|v| !v.is_empty()) {
        items.retain(|artifact| artifact.agent_id.as_deref() == Some(agent));
    }
    if let Some(needle) = query.q.as_deref().filter(|v| !v.trim().is_empty()) {
        let needle = needle.to_lowercase();
        items.retain(|artifact| {
            artifact.name.to_lowercase().contains(&needle)
                || artifact.path.to_lowercase().contains(&needle)
        });
    }
    let total = items.len();
    let limit = query.limit.unwrap_or(200).clamp(1, MAX_ARTIFACTS);
    items.truncate(limit);
    Json(serde_json::json!({
        "artifacts": items,
        "total": total,
        "note": "Artefacts = fichiers réellement écrits par un outil fs.write réussi, vérifiés sur disque dans les racines autorisées.",
    }))
    .into_response()
}

async fn detail(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let items = collect(&state).await;
    let Some(artifact) = artifacts::find(&items, &id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "unknown artifact" })),
        )
            .into_response();
    };
    let preview = if artifact.exists && artifact.text {
        artifacts::read_preview(std::path::Path::new(&artifact.path), PREVIEW_LIMIT)
    } else {
        None
    };
    Json(serde_json::json!({
        "artifact": artifact,
        "preview": preview,
        "preview_truncated": artifact.size_bytes as usize > PREVIEW_LIMIT,
    }))
    .into_response()
}

async fn download(State(state): State<Arc<AppState>>, Path(id): Path<String>) -> Response {
    let items = collect(&state).await;
    let Some(artifact) = artifacts::find(&items, &id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "unknown artifact" })),
        )
            .into_response();
    };
    if !artifact.exists {
        return (
            StatusCode::GONE,
            Json(serde_json::json!({ "error": "artifact no longer exists on disk" })),
        )
            .into_response();
    }
    if artifact.size_bytes > DOWNLOAD_LIMIT {
        return (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(serde_json::json!({
                "error": format!("artifact is {} bytes; the API serves at most {DOWNLOAD_LIMIT}", artifact.size_bytes)
            })),
        )
            .into_response();
    }
    let Ok(bytes) = std::fs::read(&artifact.path) else {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "cannot read artifact" })),
        )
            .into_response();
    };
    let disposition = format!(
        "attachment; filename=\"{}\"",
        artifact.name.replace('"', "_")
    );
    let mut response = bytes.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_str(&artifact.media_type)
            .unwrap_or_else(|_| header::HeaderValue::from_static("application/octet-stream")),
    );
    if let Ok(value) = header::HeaderValue::from_str(&disposition) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    response
}
