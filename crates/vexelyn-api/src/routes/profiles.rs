use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use vexelyn_domain::agent::{ModelParameters, ModelProfile, ModelReference, ModelSelectionMode};
use vexelyn_domain::ids::ProviderId;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/model-profiles", get(list).post(create))
        .route(
            "/model-profiles/{id}",
            get(inspect).put(update).delete(delete),
        )
        .route("/model-profiles/{id}/duplicate", post(duplicate))
}

#[derive(Debug, Deserialize)]
struct ProfileRequest {
    name: String,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default = "default_mode")]
    mode: ModelSelectionMode,
    #[serde(default)]
    provider_id: Option<String>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    fallback_models: Vec<ModelReference>,
    #[serde(default)]
    required_capabilities: Vec<String>,
    #[serde(default)]
    min_context: u64,
    #[serde(default)]
    prefer_local: bool,
    #[serde(default)]
    parameters: Option<ModelParameters>,
}

fn default_mode() -> ModelSelectionMode {
    ModelSelectionMode::Automatic
}

async fn validate(state: &AppState, request: &ProfileRequest) -> ApiResult<()> {
    if request.name.trim().is_empty() || request.name.len() > 80 {
        return Err(ApiError::bad_request(
            "profile name must be 1..80 characters",
        ));
    }
    if let Some(provider_id) = &request.provider_id {
        state
            .db
            .get_provider(&ProviderId::from(provider_id.clone()))
            .await
            .map_err(|_| ApiError::bad_request("profile provider_id is not configured"))?;
    }
    for fallback in &request.fallback_models {
        state
            .db
            .get_provider(&ProviderId::from(fallback.provider_id.clone()))
            .await
            .map_err(|_| ApiError::bad_request("fallback provider is not configured"))?;
    }
    if request.mode == ModelSelectionMode::Fixed
        && (request.provider_id.is_none() || request.model.is_none())
    {
        return Err(ApiError::bad_request(
            "fixed profiles require provider_id and model",
        ));
    }
    Ok(())
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    ensure_builtins(&state).await?;
    Ok(Json(serde_json::json!({
        "profiles": state.db.list_model_profiles(state.workspace.id.as_str()).await?
    })))
}

async fn ensure_builtins(state: &AppState) -> ApiResult<()> {
    if !state
        .db
        .list_model_profiles(state.workspace.id.as_str())
        .await?
        .is_empty()
    {
        return Ok(());
    }
    let definitions = [
        ("fast", "Rapide", ModelSelectionMode::Speed, vec![]),
        (
            "balanced",
            "Équilibré",
            ModelSelectionMode::Automatic,
            vec![],
        ),
        (
            "reasoning",
            "Raisonnement",
            ModelSelectionMode::Quality,
            vec!["reasoning"],
        ),
        (
            "coding",
            "Code",
            ModelSelectionMode::Automatic,
            vec!["code", "tools"],
        ),
        (
            "vision",
            "Vision",
            ModelSelectionMode::Automatic,
            vec!["vision"],
        ),
        ("economy", "Économie", ModelSelectionMode::Economy, vec![]),
        (
            "local",
            "Local",
            ModelSelectionMode::Automatic,
            vec!["local"],
        ),
    ];
    for (name, display_name, mode, capabilities) in definitions {
        let profile = ModelProfile {
            id: format!("profile-{name}-{}", state.workspace.id),
            workspace_id: state.workspace.id.clone(),
            name: name.to_owned(),
            display_name: display_name.to_owned(),
            description: String::new(),
            mode,
            provider_id: None,
            model: None,
            fallback_models: Vec::new(),
            required_capabilities: capabilities.into_iter().map(str::to_owned).collect(),
            min_context: 0,
            prefer_local: name == "local",
            parameters: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        state.db.save_model_profile(&profile).await?;
    }
    Ok(())
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ModelProfile>> {
    let profile = state.db.get_model_profile(&id).await?;
    if profile.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden("profile belongs to another workspace"));
    }
    Ok(Json(profile))
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ProfileRequest>,
) -> ApiResult<Json<ModelProfile>> {
    validate(&state, &request).await?;
    let now = Utc::now();
    let profile = ModelProfile {
        id: uuid::Uuid::now_v7().to_string(),
        workspace_id: state.workspace.id.clone(),
        name: request.name.trim().to_owned(),
        display_name: request.display_name.unwrap_or_else(|| request.name.clone()),
        description: request.description.unwrap_or_default(),
        mode: request.mode,
        provider_id: request.provider_id,
        model: request.model,
        fallback_models: request.fallback_models,
        required_capabilities: request.required_capabilities,
        min_context: request.min_context,
        prefer_local: request.prefer_local,
        parameters: request.parameters,
        created_at: now,
        updated_at: now,
    };
    state.db.save_model_profile(&profile).await?;
    Ok(Json(profile))
}

async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ProfileRequest>,
) -> ApiResult<Json<ModelProfile>> {
    validate(&state, &request).await?;
    let mut profile = state.db.get_model_profile(&id).await?;
    if profile.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden("profile belongs to another workspace"));
    }
    profile.name = request.name.trim().to_owned();
    profile.display_name = request.display_name.unwrap_or_else(|| request.name.clone());
    profile.description = request.description.unwrap_or_default();
    profile.mode = request.mode;
    profile.provider_id = request.provider_id;
    profile.model = request.model;
    profile.fallback_models = request.fallback_models;
    profile.required_capabilities = request.required_capabilities;
    profile.min_context = request.min_context;
    profile.prefer_local = request.prefer_local;
    profile.parameters = request.parameters;
    profile.updated_at = Utc::now();
    state.db.save_model_profile(&profile).await?;
    Ok(Json(profile))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let profile = state.db.get_model_profile(&id).await?;
    if profile.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden("profile belongs to another workspace"));
    }
    let used = state
        .db
        .list_agents(false)
        .await?
        .into_iter()
        .filter(|agent| agent.model_profile_id.as_deref() == Some(id.as_str()))
        .count();
    if used > 0 {
        return Err(ApiError::conflict(format!(
            "profile is used by {used} agent(s); reassign them first"
        )));
    }
    state.db.delete_model_profile(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

async fn duplicate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ModelProfile>> {
    let profile = state.db.get_model_profile(&id).await?;
    if profile.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden("profile belongs to another workspace"));
    }
    let now = Utc::now();
    let copy = ModelProfile {
        id: uuid::Uuid::now_v7().to_string(),
        name: format!("{}-copy", profile.name),
        display_name: format!("{} (copie)", profile.display_name),
        created_at: now,
        updated_at: now,
        ..profile
    };
    state.db.save_model_profile(&copy).await?;
    Ok(Json(copy))
}
