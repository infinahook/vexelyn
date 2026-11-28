use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use syntara_domain::ids::{ProviderId, VaultItemId};
use syntara_domain::provider::{
    ModelInfo, ProviderCapabilities, ProviderKind, ProviderRecord, ProviderStatus,
};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/providers", get(list).post(create))
        .route("/providers/catalog", get(catalog))
        .route("/providers/{id}", get(inspect).delete(delete))
        .route("/providers/{id}/test", post(test))
        .route("/providers/{id}/models", get(models))
        .route("/vault/status", get(vault_status))
        .route("/vault/init", post(vault_init))
        .route("/vault/unlock", post(vault_unlock))
        .route("/vault/lock", post(vault_lock))
        .route("/vault/items", get(vault_items).post(vault_put))
        .route("/vault/items/{id}", axum::routing::delete(vault_delete))
        .route("/vault/items/{id}/reveal", post(vault_reveal))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let providers = state.db.list_providers().await?;
    Ok(Json(serde_json::json!({ "providers": providers })))
}

#[derive(Debug, Deserialize)]
pub struct CreateProviderRequest {
    pub name: String,
    pub kind: ProviderKind,
    #[serde(default)]
    pub base_url: Option<String>,
    #[serde(default)]
    pub default_model: Option<String>,
    #[serde(default)]
    pub models: Option<Vec<ModelInfo>>,
    #[serde(default)]
    pub capabilities: Option<ProviderCapabilities>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub api_key_ref: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateProviderRequest>,
) -> ApiResult<Json<ProviderRecord>> {
    let base_url = request
        .base_url
        .or_else(|| request.kind.default_base_url().map(str::to_owned))
        .ok_or_else(|| {
            ApiError::bad_request(
                "base_url is required for this provider kind (Azure, Bedrock, Vertex or custom)",
            )
        })?;
    let capabilities = request
        .capabilities
        .unwrap_or_else(|| default_capabilities(request.kind));
    let mut api_key_ref = request.api_key_ref;
    if let Some(secret) = request.api_key {
        if !state.vault.is_unlocked().await {
            return Err(ApiError::conflict(
                "unlock the Vault before storing a provider API key",
            ));
        }
        let item = state
            .vault
            .put(
                &state.workspace.id,
                &format!("{} — API key", request.name),
                "api_key",
                &secret,
                serde_json::json!({ "provider": request.name }),
            )
            .await?;
        api_key_ref = Some(format!("vault://{}", item.id));
    }
    let now = Utc::now();
    let record = ProviderRecord {
        id: ProviderId::new(),
        workspace_id: state.workspace.id.clone(),
        name: request.name,
        kind: request.kind,
        base_url,
        api_key_ref,
        default_model: request.default_model,
        models: request.models.unwrap_or_default(),
        capabilities,
        status: ProviderStatus::Unconfigured,
        enabled: request.enabled,
        last_checked_at: None,
        last_error: None,
        created_at: now,
        updated_at: now,
    };
    record.validate()?;
    state.db.upsert_provider(&record).await?;
    state.reload_providers().await?;
    Ok(Json(record))
}

fn default_capabilities(kind: ProviderKind) -> ProviderCapabilities {
    let mut capabilities = ProviderCapabilities {
        streaming: true,
        tool_calling: !matches!(kind, ProviderKind::Anthropic),
        vision: false,
        audio: false,
        image_generation: false,
        structured_output: !matches!(kind, ProviderKind::Ollama),
        embeddings: false,
        json_mode: true,
        max_context_tokens: 8192,
    };
    if matches!(
        kind,
        ProviderKind::OpenAi
            | ProviderKind::Anthropic
            | ProviderKind::Gemini
            | ProviderKind::OpenRouter
            | ProviderKind::DeepSeek
            | ProviderKind::Xai
    ) {
        capabilities.max_context_tokens = 128_000;
        capabilities.vision = true;
    }
    if kind == ProviderKind::Anthropic {
        capabilities.tool_calling = true;
        capabilities.streaming = false;
        capabilities.structured_output = true;
    }
    capabilities
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ProviderRecord>> {
    Ok(Json(state.db.get_provider(&ProviderId::from(id)).await?))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.delete_provider(&ProviderId::from(id)).await?;
    state.reload_providers().await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn test(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let provider_id = ProviderId::from(id);
    let mut record = state.db.get_provider(&provider_id).await?;
    let secret = resolve_secret(&state, &record).await?;
    let live = syntara_runtime::provider::build_provider(&record, secret)?;
    match live.health().await {
        Ok(()) => {
            let models = live.list_models().await.unwrap_or_default();
            record.models = models;
            record.status = ProviderStatus::Ready;
            record.last_error = None;
            record.last_checked_at = Some(Utc::now());
            record.updated_at = Utc::now();
            state.db.upsert_provider(&record).await?;
            state.reload_providers().await?;
            Ok(Json(serde_json::json!({
                "ok": true,
                "models": record.models,
                "status": record.status,
            })))
        }
        Err(error) => {
            record.status = ProviderStatus::Error;
            record.last_error = Some(error.to_string());
            record.last_checked_at = Some(Utc::now());
            record.updated_at = Utc::now();
            state.db.upsert_provider(&record).await?;
            state.reload_providers().await?;
            Err(ApiError::new(
                axum::http::StatusCode::BAD_GATEWAY,
                "provider_unreachable",
                error.to_string(),
            ))
        }
    }
}

async fn models(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let provider_id = ProviderId::from(id);
    let record = state.db.get_provider(&provider_id).await?;
    let secret = resolve_secret(&state, &record).await?;
    let live = syntara_runtime::provider::build_provider(&record, secret)?;
    let models = live.list_models().await?;
    Ok(Json(serde_json::json!({ "models": models })))
}

async fn resolve_secret(state: &AppState, record: &ProviderRecord) -> ApiResult<Option<String>> {
    match &record.api_key_ref {
        Some(reference) => {
            let id = reference.trim_start_matches("vault://");
            match state
                .vault
                .reveal(
                    &VaultItemId::from(id),
                    "provider-test",
                    &format!("provider {}", record.name),
                )
                .await
            {
                Ok(value) => Ok(Some(value.to_string())),
                Err(syntara_domain::SyntaraError::Unauthorized(_)) => Err(ApiError::conflict(
                    "the Vault is locked; unlock it to use this provider",
                )),
                Err(error) => Err(error.into()),
            }
        }
        None => Ok(None),
    }
}

async fn catalog() -> Json<serde_json::Value> {
    let kinds = [
        ProviderKind::OpenAiCompatible,
        ProviderKind::OpenAi,
        ProviderKind::Anthropic,
        ProviderKind::Ollama,
        ProviderKind::Gemini,
        ProviderKind::OpenRouter,
        ProviderKind::Mistral,
        ProviderKind::DeepSeek,
        ProviderKind::Groq,
        ProviderKind::Together,
        ProviderKind::Xai,
        ProviderKind::AzureOpenAi,
        ProviderKind::Bedrock,
        ProviderKind::Vertex,
        ProviderKind::Custom,
    ];
    Json(serde_json::json!({
        "kinds": kinds.iter().map(|kind| serde_json::json!({
            "kind": kind,
            "base_url": kind.default_base_url(),
            "requires_api_key": kind.requires_api_key(),
            "local": kind.is_local(),
        })).collect::<Vec<_>>()
    }))
}

async fn vault_status(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "vault": state.vault.status().await?,
        "initialized": state.vault.is_initialized().await?,
    })))
}

#[derive(Debug, Deserialize)]
struct PassphraseRequest {
    passphrase: String,
}

async fn vault_init(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PassphraseRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    state.vault.initialize(&request.passphrase).await?;
    state.reload_providers().await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "vault": state.vault.status().await?,
    })))
}

async fn vault_unlock(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PassphraseRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    state.vault.unlock(&request.passphrase).await?;
    state.reload_providers().await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "vault": state.vault.status().await?,
        "providers": state.reload_providers().await?,
    })))
}

async fn vault_lock(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    state.vault.lock().await;
    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn vault_items(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "items": state.vault.list().await?,
        "status": state.vault.status().await?,
    })))
}

#[derive(Debug, Deserialize)]
struct VaultPutRequest {
    name: String,
    kind: String,
    secret: String,
    #[serde(default)]
    metadata: serde_json::Value,
}

async fn vault_put(
    State(state): State<Arc<AppState>>,
    Json(request): Json<VaultPutRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let item = state
        .vault
        .put(
            &state.workspace.id,
            &request.name,
            &request.kind,
            &request.secret,
            request.metadata,
        )
        .await?;
    Ok(Json(serde_json::json!({ "item": item })))
}

async fn vault_delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.vault.delete(&VaultItemId::from(id), "user").await?;
    state.reload_providers().await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

#[derive(Debug, Deserialize)]
struct RevealRequest {
    purpose: String,
}

async fn vault_reveal(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RevealRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.purpose.trim().len() < 3 {
        return Err(ApiError::bad_request(
            "a purpose is required to reveal a secret",
        ));
    }
    let value = state
        .vault
        .reveal(&VaultItemId::from(id), "user", &request.purpose)
        .await?;
    Ok(Json(serde_json::json!({ "secret": value.as_str() })))
}
