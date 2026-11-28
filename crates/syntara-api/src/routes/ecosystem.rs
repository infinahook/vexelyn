use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use std::collections::HashSet;
use std::sync::Arc;
use syntara_domain::ecosystem::{
    ExtensionDependency, ExtensionManifest, ExtensionRecord, ExtensionStatus, validate_manifest,
};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/ecosystem/extensions", get(list).post(register))
        .route("/ecosystem/extensions/{id}", get(inspect).delete(uninstall))
        .route("/ecosystem/extensions/{id}/validate", post(validate))
        .route("/ecosystem/extensions/{id}/activate", post(activate))
        .route("/ecosystem/extensions/{id}/disable", post(disable))
        .route("/ecosystem/capabilities", get(capabilities))
        .route(
            "/ecosystem/capabilities/{capability}/providers",
            get(capability_providers),
        )
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "extensions": state.db.list_extensions(state.workspace.id.as_str()).await?
    })))
}

async fn register(
    State(state): State<Arc<AppState>>,
    Json(manifest): Json<ExtensionManifest>,
) -> ApiResult<Json<ExtensionRecord>> {
    validate_manifest(&manifest).map_err(ApiError::bad_request)?;
    if state
        .db
        .get_extension(state.workspace.id.as_str(), &manifest.id)
        .await
        .is_ok()
    {
        return Err(ApiError::conflict(
            "extension id already exists in this workspace",
        ));
    }
    let now = Utc::now();
    let record = ExtensionRecord {
        workspace_id: state.workspace.id.to_string(),
        manifest,
        status: ExtensionStatus::Registered,
        validation_error: None,
        created_at: now,
        updated_at: now,
    };
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    Ok(Json(
        state
            .db
            .get_extension(state.workspace.id.as_str(), &id)
            .await?,
    ))
}

async fn validate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    let mut record = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    match check_dependencies(&state, &record.manifest).await {
        Ok(()) => {
            record.status = ExtensionStatus::Validated;
            record.validation_error = None;
        }
        Err(error) => {
            record.status = ExtensionStatus::Failed;
            record.validation_error = Some(error.clone());
            state.db.save_extension(&record).await?;
            return Err(ApiError::bad_request(error));
        }
    }
    record.updated_at = Utc::now();
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn activate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    let mut record = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    check_dependencies(&state, &record.manifest)
        .await
        .map_err(ApiError::bad_request)?;
    record.status = ExtensionStatus::Active;
    record.validation_error = None;
    record.updated_at = Utc::now();
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn disable(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    let mut record = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    record.status = ExtensionStatus::Disabled;
    record.updated_at = Utc::now();
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn uninstall(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    state
        .db
        .delete_extension(state.workspace.id.as_str(), &id)
        .await?;
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

async fn capabilities(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let extensions = state
        .db
        .list_extensions(state.workspace.id.as_str())
        .await?;
    let mut capabilities = std::collections::BTreeMap::new();
    for extension in extensions {
        for capability in &extension.manifest.capabilities {
            capabilities
                .entry(capability.clone())
                .or_insert_with(Vec::new)
                .push(serde_json::json!({
                    "extension_id": extension.manifest.id,
                    "status": extension.status,
                    "verified": false
                }));
        }
    }
    Ok(Json(serde_json::json!({ "capabilities": capabilities })))
}

async fn capability_providers(
    State(state): State<Arc<AppState>>,
    Path(capability): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let extensions = state
        .db
        .list_extensions(state.workspace.id.as_str())
        .await?;
    let providers: Vec<_> = extensions
        .into_iter()
        .filter(|extension| extension.manifest.capabilities.contains(&capability))
        .map(|extension| {
            serde_json::json!({
                "extension_id": extension.manifest.id,
                "name": extension.manifest.name,
                "status": extension.status,
                "verified": false
            })
        })
        .collect();
    Ok(Json(
        serde_json::json!({ "capability": capability, "providers": providers }),
    ))
}

async fn check_dependencies(state: &AppState, manifest: &ExtensionManifest) -> Result<(), String> {
    let all = state
        .db
        .list_extensions(state.workspace.id.as_str())
        .await
        .map_err(|error| error.to_string())?;
    for dependency in &manifest.dependencies {
        if !dependency.required {
            continue;
        }
        let Some(record) = all
            .iter()
            .find(|record| record.manifest.id == dependency.id)
        else {
            return Err(format!("missing dependency '{}'", dependency.id));
        };
        if record.status == ExtensionStatus::Disabled {
            return Err(format!("dependency '{}' is disabled", dependency.id));
        }
        if let Some(required) = &dependency.version {
            if &record.manifest.version != required {
                return Err(format!(
                    "dependency '{}' version {} does not match required {}",
                    dependency.id, record.manifest.version, required
                ));
            }
        }
    }
    detect_cycle(manifest, &all)?;
    Ok(())
}

fn detect_cycle(manifest: &ExtensionManifest, all: &[ExtensionRecord]) -> Result<(), String> {
    fn visit(
        id: &str,
        all: &[ExtensionRecord],
        visiting: &mut HashSet<String>,
        done: &mut HashSet<String>,
    ) -> Result<(), String> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.to_owned()) {
            return Err(format!("dependency cycle involving '{id}'"));
        }
        if let Some(record) = all.iter().find(|record| record.manifest.id == id) {
            for dependency in &record.manifest.dependencies {
                if dependency.required {
                    visit(&dependency.id, all, visiting, done)?;
                }
            }
        }
        visiting.remove(id);
        done.insert(id.to_owned());
        Ok(())
    }
    let mut visiting = HashSet::new();
    let mut done = HashSet::new();
    visiting.insert(manifest.id.clone());
    for dependency in &manifest.dependencies {
        if dependency.required {
            visit(&dependency.id, all, &mut visiting, &mut done)?;
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn default_dependency(id: &str) -> ExtensionDependency {
    ExtensionDependency {
        id: id.to_owned(),
        version: None,
        required: true,
    }
}
