use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use vexelyn_runtime::tools::safe_path;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/files", get(list).delete(delete))
        .route("/files/read", get(read))
        .route("/files/write", axum::routing::put(write))
        .route("/files/mkdir", post(mkdir))
        .route("/files/roots", get(roots))
}

fn allowed_roots(state: &AppState) -> Vec<PathBuf> {
    if state.config.security.allowed_file_roots.is_empty() {
        vec![
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(".")),
        ]
    } else {
        state.config.security.allowed_file_roots.clone()
    }
}

async fn roots_handler(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "roots": allowed_roots(&state) }))
}

async fn roots(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    roots_handler(State(state)).await
}

#[derive(Debug, Deserialize)]
struct PathQuery {
    #[serde(default)]
    path: Option<String>,
}

async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PathQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let allowed = allowed_roots(&state);
    let requested = query
        .path
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            allowed
                .first()
                .map(|path| path.to_string_lossy().to_string())
                .unwrap_or_default()
        });
    let resolved = safe_path(&allowed, &requested)?;
    let metadata = tokio::fs::metadata(&resolved).await.map_err(|error| {
        ApiError::not_found(format!("cannot read {}: {error}", resolved.display()))
    })?;
    if !metadata.is_dir() {
        return Err(ApiError::bad_request("path is not a directory"));
    }
    let mut entries = Vec::new();
    let mut reader = tokio::fs::read_dir(&resolved).await.map_err(|error| {
        ApiError::new(
            axum::http::StatusCode::FORBIDDEN,
            "unreadable_directory",
            error.to_string(),
        )
    })?;
    while let Some(entry) = reader.next_entry().await.map_err(|error| {
        ApiError::new(
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            "read_error",
            error.to_string(),
        )
    })? {
        let meta = entry.metadata().await.ok();
        let path = entry.path();
        let modified: Option<DateTime<Utc>> = meta
            .as_ref()
            .and_then(|meta| meta.modified().ok())
            .map(DateTime::from);
        let mime = meta.as_ref().filter(|meta| meta.is_file()).map(|_| {
            mime_guess::from_path(&path)
                .first_or_octet_stream()
                .to_string()
        });
        entries.push(serde_json::json!({
            "name": entry.file_name().to_string_lossy(),
            "path": path.to_string_lossy(),
            "is_dir": meta.as_ref().map(|m| m.is_dir()).unwrap_or(false),
            "size": meta.as_ref().map(|m| m.len()).unwrap_or(0),
            "readonly": meta.as_ref().map(|m| m.permissions().readonly()).unwrap_or(false),
            "modified": modified,
            "mime": mime,
        }));
    }
    entries.sort_by(|a, b| {
        let a_dir = a["is_dir"].as_bool().unwrap_or(false);
        let b_dir = b["is_dir"].as_bool().unwrap_or(false);
        b_dir
            .cmp(&a_dir)
            .then_with(|| a["name"].as_str().cmp(&b["name"].as_str()))
    });
    Ok(Json(serde_json::json!({
        "path": resolved,
        "entries": entries,
        "roots": allowed,
    })))
}

async fn read(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PathQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let path = query
        .path
        .ok_or_else(|| ApiError::bad_request("path is required"))?;
    let resolved = safe_path(&allowed_roots(&state), &path)?;
    let metadata = tokio::fs::metadata(&resolved)
        .await
        .map_err(|error| ApiError::not_found(error.to_string()))?;
    if !metadata.is_file() {
        return Err(ApiError::bad_request("path is not a file"));
    }
    if metadata.len() > 2 * 1024 * 1024 {
        return Err(ApiError::bad_request(
            "file exceeds the 2 MiB text preview limit",
        ));
    }
    let bytes = tokio::fs::read(&resolved).await?;
    match String::from_utf8(bytes) {
        Ok(content) => Ok(Json(serde_json::json!({
            "path": resolved,
            "content": content,
            "size": metadata.len(),
            "modified": metadata.modified().ok().map(DateTime::<Utc>::from),
        }))),
        Err(_) => Err(ApiError::bad_request(
            "file is binary; text preview is unavailable",
        )),
    }
}

#[derive(Debug, Deserialize)]
struct WriteRequest {
    path: String,
    content: String,
    #[serde(default)]
    append: bool,
}

async fn write(
    State(state): State<Arc<AppState>>,
    Json(request): Json<WriteRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.content.len() > 2 * 1024 * 1024 {
        return Err(ApiError::bad_request("content exceeds 2 MiB"));
    }
    let resolved = safe_path(&allowed_roots(&state), &request.path)?;
    if let Some(parent) = resolved.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    if request.append {
        use tokio::io::AsyncWriteExt;
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&resolved)
            .await?;
        file.write_all(request.content.as_bytes()).await?;
    } else {
        tokio::fs::write(&resolved, request.content.as_bytes()).await?;
    }
    state
        .audit
        .record(
            &state.workspace.id,
            "file.written",
            "user",
            "files.write",
            Some(&resolved.to_string_lossy()),
            Some("allowed"),
            serde_json::json!({ "bytes": request.content.len(), "append": request.append }),
        )
        .await?;
    Ok(Json(
        serde_json::json!({ "path": resolved, "bytes": request.content.len() }),
    ))
}

#[derive(Debug, Deserialize)]
struct MkdirRequest {
    path: String,
}

async fn mkdir(
    State(state): State<Arc<AppState>>,
    Json(request): Json<MkdirRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let resolved = safe_path(&allowed_roots(&state), &request.path)?;
    tokio::fs::create_dir_all(&resolved).await?;
    Ok(Json(serde_json::json!({ "path": resolved })))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Query(query): Query<PathQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let path = query
        .path
        .ok_or_else(|| ApiError::bad_request("path is required"))?;
    let resolved = safe_path(&allowed_roots(&state), &path)?;
    let metadata = tokio::fs::symlink_metadata(&resolved)
        .await
        .map_err(|error| ApiError::not_found(error.to_string()))?;
    if metadata.is_dir() {
        tokio::fs::remove_dir(&resolved).await?;
    } else {
        tokio::fs::remove_file(&resolved).await?;
    }
    state
        .audit
        .record(
            &state.workspace.id,
            "file.deleted",
            "user",
            "files.delete",
            Some(&resolved.to_string_lossy()),
            Some("allowed"),
            serde_json::json!({}),
        )
        .await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}
