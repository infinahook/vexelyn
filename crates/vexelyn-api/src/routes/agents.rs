use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use chrono::Utc;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use vexelyn_domain::agent::{
    Agent, AgentLimits, AgentStatus, ModelParameters, ModelReference, ModelSelectionMode,
};
use vexelyn_domain::conversation::{Conversation, ConversationMessage, MessageRole};
use vexelyn_domain::events::EventEnvelope;
use vexelyn_domain::ids::{AgentId, ConversationId, MessageId, ProviderId};
use vexelyn_domain::provider::ChatMessage;
use vexelyn_domain::tool::ToolDescriptor;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/agents", get(list).post(create))
        .route("/agents/{id}", get(inspect).put(update).delete(archive))
        .route("/agents/{id}/activate", post(activate))
        .route("/agents/{id}/run", post(run))
        .route("/agents/{id}/versions", get(versions))
        .route("/agents/{id}/messages", get(messages).post(send_message))
        .route("/agents/{id}/messages/read", post(mark_messages_read))
        .route("/tools", get(tools))
        .route(
            "/conversations",
            get(list_conversations).post(create_conversation),
        )
        .route(
            "/conversations/{id}",
            get(inspect_conversation)
                .put(rename_conversation)
                .delete(delete_conversation),
        )
        .route("/conversations/{id}/messages", get(conversation_messages))
        .route("/research/{id}", get(research_task))
        .route("/research/{id}/resume", post(research_resume))
        .route("/research/{id}/cancel", post(research_cancel))
        .route("/conversations/{id}/regenerate", post(regenerate_response))
        .route(
            "/messages/{id}",
            axum::routing::put(edit_message).delete(delete_message),
        )
        .route("/executions", get(list_executions))
        .route("/executions/{id}", get(inspect_execution))
        .route("/executions/{id}/cancel", post(cancel_execution))
        .route("/storage/gc", post(gc_attachments))
        .route(
            "/conversations/{id}/attachments",
            get(conversation_attachments),
        )
        .route(
            "/attachments/{id}",
            get(download_attachment).delete(delete_attachment),
        )
        .route(
            "/conversations/{id}/branches",
            get(list_branches).post(create_branch),
        )
        .route(
            "/conversations/{id}/branches/{branch_id}/messages",
            get(branch_messages),
        )
        .route(
            "/conversations/{id}/active-branch",
            axum::routing::put(set_active_branch),
        )
        .route(
            "/conversations/{id}/branches/{branch_id}/archive",
            post(archive_branch),
        )
        .route(
            "/conversations/{id}/branches/{branch_id}/restore",
            post(restore_branch),
        )
        .route(
            "/conversations/{id}/branches/{branch_id}",
            axum::routing::delete(delete_branch),
        )
}

#[derive(Debug, Deserialize)]
struct ListQuery {
    #[serde(default)]
    include_archived: bool,
}

async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let agents = state.db.list_agents(query.include_archived).await?;
    Ok(Json(serde_json::json!({ "agents": agents })))
}

#[derive(Debug, Deserialize)]
pub struct CreateAgentRequest {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub personality: Option<String>,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub goals: Option<Vec<String>>,
    #[serde(default)]
    pub skills: Option<Vec<String>>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub model_mode: Option<ModelSelectionMode>,
    #[serde(default)]
    pub fallback_models: Option<Vec<ModelReference>>,
    #[serde(default)]
    pub required_capabilities: Option<Vec<String>>,
    #[serde(default)]
    pub model_profile_id: Option<Option<String>>,
    #[serde(default)]
    pub ecosystem_extension_id: Option<Option<String>>,
    #[serde(default)]
    pub parameters: Option<ModelParameters>,
    #[serde(default)]
    pub parameter_overrides: Option<Vec<String>>,
    #[serde(default)]
    pub parameters_explicit: Option<bool>,
    #[serde(default)]
    pub tools: Option<Vec<String>>,
    #[serde(default)]
    pub connectors: Option<Vec<String>>,
    #[serde(default)]
    pub permissions: Option<Vec<String>>,
    #[serde(default)]
    pub memory_scopes: Option<Vec<String>>,
    #[serde(default)]
    pub limits: Option<AgentLimits>,
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateAgentRequest>,
) -> ApiResult<Json<Agent>> {
    let mut agent = Agent::new(state.workspace.id.clone(), request.name.clone());
    apply(&mut agent, request, &state).await?;
    if agent.tools.is_empty() {
        agent.tools = default_tools();
    }
    agent.validate()?;
    agent.status = AgentStatus::Ready;
    agent.updated_at = Utc::now();
    state.db.upsert_agent(&agent).await?;
    state
        .emit(
            vexelyn_domain::events::EventEnvelope::new(
                state.workspace.id.clone(),
                vexelyn_domain::events::kind::AGENT_CREATED,
                serde_json::json!({ "agent_id": agent.id, "name": agent.name }),
            )
            .with_agent(agent.id.clone()),
        )
        .await?;
    Ok(Json(agent))
}

async fn apply(agent: &mut Agent, request: CreateAgentRequest, state: &AppState) -> ApiResult<()> {
    if let Some(value) = request.description {
        agent.description = value;
    }
    if let Some(value) = request.avatar {
        agent.avatar = value;
    }
    if let Some(value) = request.role {
        agent.role = value;
    }
    if let Some(value) = request.personality {
        agent.personality = value;
    }
    if let Some(value) = request.instructions {
        agent.instructions = value;
    }
    if let Some(value) = request.goals {
        agent.goals = value;
    }
    if let Some(value) = request.skills {
        agent.skills = value;
    }
    if let Some(value) = request.provider_id {
        if value.is_empty() {
            agent.provider_id = None;
        } else {
            let id = ProviderId::from(value);
            state.db.get_provider(&id).await.map_err(|_| {
                ApiError::bad_request("provider_id does not reference a configured provider")
            })?;
            agent.provider_id = Some(id.to_string());
        }
    }
    if let Some(value) = request.model {
        agent.model = if value.is_empty() { None } else { Some(value) };
    }
    if let Some(mode) = request.model_mode {
        if mode == ModelSelectionMode::Fixed
            && (agent.provider_id.is_none() || agent.model.is_none())
        {
            return Err(ApiError::bad_request(
                "fixed model mode requires a provider and a model",
            ));
        }
        agent.model_mode = mode;
    }
    if let Some(fallbacks) = request.fallback_models {
        for fallback in &fallbacks {
            state
                .db
                .get_provider(&ProviderId::from(fallback.provider_id.clone()))
                .await
                .map_err(|_| {
                    ApiError::bad_request(
                        "fallback provider_id does not reference a configured provider",
                    )
                })?;
        }
        agent.fallback_models = fallbacks;
    }
    if let Some(capabilities) = request.required_capabilities {
        let allowed = [
            "text",
            "reasoning",
            "code",
            "tools",
            "tool_calling",
            "vision",
            "image_input",
            "structured_output",
            "long_context",
            "local",
        ];
        if let Some(invalid) = capabilities
            .iter()
            .find(|capability| !allowed.contains(&capability.as_str()))
        {
            return Err(ApiError::bad_request(format!(
                "unknown required capability '{invalid}'"
            )));
        }
        agent.required_capabilities = capabilities;
    }
    if let Some(extension_id) = request.ecosystem_extension_id {
        match extension_id.filter(|value| !value.is_empty()) {
            Some(id) => {
                let extension = state
                    .db
                    .get_extension(state.workspace.id.as_str(), &id)
                    .await
                    .map_err(|_| {
                        ApiError::bad_request("ecosystem_extension_id is not registered")
                    })?;
                if extension.status != vexelyn_domain::ecosystem::ExtensionStatus::Active {
                    return Err(ApiError::bad_request("ecosystem extension is not active"));
                }
                agent.ecosystem_extension_id = Some(id);
            }
            None => agent.ecosystem_extension_id = None,
        }
    }
    if let Some(profile) = request.model_profile_id {
        match profile.filter(|value| !value.is_empty()) {
            Some(id) => {
                let record = state.db.get_model_profile(&id).await.map_err(|_| {
                    ApiError::bad_request(
                        "model_profile_id does not reference a configured profile",
                    )
                })?;
                if record.workspace_id != state.workspace.id {
                    return Err(ApiError::forbidden("profile belongs to another workspace"));
                }
                agent.model_profile_id = Some(id);
            }
            None => agent.model_profile_id = None,
        }
    }
    if let Some(value) = request.parameters {
        agent.parameters = value;
        agent.parameters_explicit = true;
    }
    if let Some(overrides) = request.parameter_overrides {
        agent.parameter_overrides = overrides;
    }
    if let Some(explicit) = request.parameters_explicit {
        agent.parameters_explicit = explicit;
        if !explicit {
            agent.parameter_overrides.clear();
        }
    }
    if let Some(value) = request.tools {
        agent.tools = value;
    }
    if let Some(value) = request.connectors {
        agent.connectors = value;
    }
    if let Some(value) = request.permissions {
        agent.permissions = value;
    }
    if let Some(value) = request.memory_scopes {
        agent.memory_scopes = value;
    }
    if let Some(value) = request.limits {
        agent.limits = value;
    }
    Ok(())
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Agent>> {
    Ok(Json(state.db.get_agent(&AgentId::from(id)).await?))
}

async fn update(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<CreateAgentRequest>,
) -> ApiResult<Json<Agent>> {
    let mut agent = state.db.get_agent(&AgentId::from(id)).await?;
    apply(&mut agent, request, &state).await?;
    agent.version += 1;
    agent.updated_at = Utc::now();
    agent.validate()?;
    state.db.upsert_agent(&agent).await?;
    Ok(Json(agent))
}

async fn archive(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Agent>> {
    let agent = state
        .db
        .set_agent_status(&AgentId::from(id), AgentStatus::Archived)
        .await?;
    Ok(Json(agent))
}

async fn activate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Agent>> {
    let mut agent = state.db.get_agent(&AgentId::from(id)).await?;
    agent.activate()?;
    state.db.upsert_agent(&agent).await?;
    Ok(Json(agent))
}

#[derive(Debug, Deserialize)]
struct MessageQuery {
    #[serde(default = "default_message_limit")]
    limit: i64,
}

fn default_message_limit() -> i64 {
    100
}

async fn messages(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<MessageQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.get_agent(&AgentId::from(id.clone())).await?;
    Ok(Json(serde_json::json!({
        "messages": state.db.list_agent_messages(&id, query.limit.clamp(1, 500)).await?,
    })))
}

#[derive(Debug, Deserialize)]
struct SendMessage {
    #[serde(default)]
    from_agent_id: Option<String>,
    body: String,
    #[serde(default)]
    mission_id: Option<String>,
}

async fn send_message(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<SendMessage>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.body.trim().is_empty() || request.body.len() > 20_000 {
        return Err(ApiError::bad_request("message body must be 1..20000 bytes"));
    }
    state.db.get_agent(&AgentId::from(id.clone())).await?;
    let from = request.from_agent_id.unwrap_or_else(|| "user".to_owned());
    if from != "user" {
        state.db.get_agent(&AgentId::from(from.clone())).await?;
        if !state.db.agents_share_team(&from, &id).await? {
            return Err(ApiError::forbidden(
                "agents must share a team to message each other",
            ));
        }
    }
    let message_id = MessageId::new();
    state
        .db
        .save_agent_message(
            message_id.as_str(),
            &state.workspace.id.to_string(),
            &from,
            &id,
            request.mission_id.as_deref(),
            request.body.trim(),
        )
        .await?;
    state
        .emit(
            EventEnvelope::new(
                state.workspace.id.clone(),
                "agent.message",
                serde_json::json!({
                    "message_id": message_id,
                    "from_agent_id": from,
                    "to_agent_id": id,
                }),
            )
            .with_agent(AgentId::from(id.clone())),
        )
        .await?;
    Ok(Json(serde_json::json!({
        "message": {
            "id": message_id,
            "from_agent_id": from,
            "to_agent_id": id,
        }
    })))
}

async fn mark_messages_read(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let count = state.db.mark_agent_messages_read(&id).await?;
    Ok(Json(serde_json::json!({ "read": count })))
}

async fn versions(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let versions = state.db.agent_versions(&AgentId::from(id)).await?;
    Ok(Json(serde_json::json!({ "versions": versions })))
}

async fn tools(State(state): State<Arc<AppState>>) -> Json<Vec<ToolDescriptor>> {
    Json(state.tools.registry().descriptors())
}

fn default_tools() -> Vec<String> {
    vec![
        "fs.list".to_owned(),
        "fs.read".to_owned(),
        "http.fetch".to_owned(),
        "web.search".to_owned(),
        "web.open".to_owned(),
        "web.find".to_owned(),
        "web.search_news".to_owned(),
        "web.search_images".to_owned(),
        "math.calculate".to_owned(),
        "data.csv_summary".to_owned(),
        "research.gather".to_owned(),
        "data.python".to_owned(),
        "documents.search".to_owned(),
        "data.chart".to_owned(),
        "media.transcribe".to_owned(),
        "media.generate_image".to_owned(),
        "agent.delegate".to_owned(),
        "memory.search".to_owned(),
        "memory.store".to_owned(),
        "agent.message".to_owned(),
        "time.now".to_owned(),
    ]
}

#[derive(Debug, Deserialize)]
pub struct AttachmentInput {
    pub name: String,
    #[serde(default)]
    pub media_type: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub data_base64: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RunAgentRequest {
    pub prompt: String,
    #[serde(default)]
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub attachments: Vec<AttachmentInput>,
    #[serde(default)]
    pub images: Vec<ImageInput>,
    #[serde(default)]
    pub execution_id: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ImageInput {
    pub media_type: String,
    pub data_base64: String,
}

async fn run(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RunAgentRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let agent_id = AgentId::from(id);
    let agent = state.db.get_agent(&agent_id).await?;
    let conversation = match request.conversation_id {
        Some(id) if !id.is_empty() => {
            let conversation = state
                .db
                .get_conversation(&ConversationId::from(id.to_owned()))
                .await?;
            if conversation.agent_id != agent.id {
                return Err(ApiError::bad_request(
                    "conversation belongs to a different agent",
                ));
            }
            conversation
        }
        _ => {
            let title: String = request.prompt.chars().take(80).collect();
            let conversation = Conversation {
                id: ConversationId::new(),
                workspace_id: state.workspace.id.clone(),
                agent_id: agent.id.clone(),
                title,
                created_at: Utc::now(),
                updated_at: Utc::now(),
                message_count: 0,
                provider_id: None,
                model: None,
                active_branch_id: None,
            };
            state.db.create_conversation(&conversation).await?;
            ensure_initial_branch(&state, &conversation).await?;
            let mut conversation = conversation;
            conversation.active_branch_id = Some(format!("initial-{}", conversation.id));
            conversation
        }
    };
    let previous = match conversation.active_branch_id.as_deref() {
        Some(branch_id) => state
            .db
            .list_messages_for_branch(conversation.id.as_str(), branch_id)
            .await?
            .into_iter()
            .rev()
            .take(40)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect(),
        None => state.db.list_messages(&conversation.id, 40).await?,
    };
    let history: Vec<ChatMessage> = previous
        .iter()
        .filter_map(|message| match message.role {
            MessageRole::User => Some(ChatMessage::user(message.content.clone())),
            MessageRole::Assistant => Some(ChatMessage::assistant(message.content.clone())),
            _ => None,
        })
        .collect();
    let selected_provider = request
        .provider_id
        .clone()
        .or_else(|| conversation.provider_id.as_ref().map(|id| id.to_string()));
    let selected_model = request.model.clone().or_else(|| conversation.model.clone());
    if request.attachments.len() > 5 {
        return Err(ApiError::bad_request("at most 5 attachments per message"));
    }
    let mut attachment_context = String::new();
    let mut attachment_metadata = Vec::new();
    let mut prepared_attachments = Vec::new();
    let mut total = 0usize;
    for attachment in &request.attachments {
        let name = attachment.name.trim();
        if name.is_empty() || name.len() > 255 {
            return Err(ApiError::bad_request("invalid attachment name"));
        }
        let office = matches!(
            attachment.media_type.as_str(),
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                | "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                | "application/vnd.openxmlformats-officedocument.presentationml.presentation"
        );
        let bytes = if attachment.media_type == "application/pdf" || office {
            let encoded = attachment.data_base64.as_deref().ok_or_else(|| {
                ApiError::bad_request("PDF/Office attachment requires base64 content")
            })?;
            base64::engine::general_purpose::STANDARD
                .decode(encoded)
                .map_err(|_| ApiError::bad_request("invalid base64 PDF"))?
        } else {
            if attachment.content.contains('\0') {
                return Err(ApiError::bad_request("binary attachment is not supported"));
            }
            attachment.content.as_bytes().to_vec()
        };
        total = total.saturating_add(bytes.len());
        if bytes.len() > 1_000_000 && attachment.media_type != "application/pdf" && !office {
            return Err(ApiError::bad_request("attachment is too large"));
        }
        if bytes.len() > 20_000_000 || total > 30_000_000 {
            return Err(ApiError::bad_request("attachment is too large"));
        }
        let supported = attachment.media_type == "application/pdf"
            || office
            || attachment.media_type.starts_with("text/")
            || matches!(
                attachment.media_type.as_str(),
                "application/json"
                    | "application/xml"
                    | "application/x-yaml"
                    | "application/javascript"
                    | "application/typescript"
                    | "application/x-rust"
                    | "application/sql"
            );
        if !supported {
            return Err(ApiError::bad_request(format!(
                "unsupported attachment type '{}'; PDF, Office, text, code, JSON, CSV and Markdown are accepted",
                attachment.media_type
            )));
        }
        let extraction = crate::extract::extract(&attachment.media_type, &bytes)
            .map_err(ApiError::bad_request)?;
        let chunks = crate::extract::relevant_chunks(&extraction.text, &request.prompt, 8_000);
        attachment_context.push_str(&format!(
            "\n\n[Attached file: {} ({}) | status: {}]\n{}",
            name,
            attachment.media_type,
            extraction.status,
            chunks.join("\n")
        ));
        attachment_metadata.push(serde_json::json!({
            "name": name,
            "media_type": attachment.media_type,
            "size": bytes.len(),
            "extraction_status": extraction.status,
            "pages": extraction.pages,
            "retrieved_chunks": chunks.len(),
        }));
        prepared_attachments.push((
            name.to_owned(),
            attachment.media_type.clone(),
            bytes,
            extraction.text,
            extraction.status,
        ));
    }
    if request.images.len() > 3 {
        return Err(ApiError::bad_request("at most 3 images per message"));
    }
    let mut images = Vec::new();
    for image in &request.images {
        if !matches!(
            image.media_type.as_str(),
            "image/png" | "image/jpeg" | "image/webp"
        ) {
            return Err(ApiError::bad_request("images must be PNG, JPEG or WebP"));
        }
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&image.data_base64)
            .map_err(|_| ApiError::bad_request("invalid base64 image"))?;
        if bytes.len() > 4_000_000 {
            return Err(ApiError::bad_request("image is too large"));
        }
        let valid = match image.media_type.as_str() {
            "image/png" => bytes.starts_with(b"\x89PNG\r\n\x1a\n"),
            "image/jpeg" => bytes.starts_with(b"\xff\xd8\xff"),
            _ => bytes.starts_with(b"RIFF") && bytes.len() > 12 && &bytes[8..12] == b"WEBP",
        };
        if !valid {
            return Err(ApiError::bad_request(
                "image content does not match its media type",
            ));
        }
        images.push(vexelyn_domain::provider::ImagePart {
            media_type: image.media_type.clone(),
            data_base64: image.data_base64.clone(),
        });
    }
    if !images.is_empty() {
        if let Some(provider_id) = selected_provider.as_ref().or(agent.provider_id.as_ref()) {
            if let Ok(provider) = state
                .db
                .get_provider(&ProviderId::from(provider_id.clone()))
                .await
            {
                let capabilities = selected_model
                    .as_ref()
                    .and_then(|model| {
                        provider
                            .models
                            .iter()
                            .find(|info| &info.id == model)
                            .map(|info| info.capabilities.clone())
                    })
                    .unwrap_or_else(|| provider.capabilities.clone());
                if !capabilities.vision {
                    return Err(ApiError::bad_request(
                        "the selected model does not support images; choose a vision-capable model",
                    ));
                }
            }
        }
    }
    let user_message = ConversationMessage {
        id: MessageId::new(),
        conversation_id: conversation.id.clone(),
        role: MessageRole::User,
        content: request.prompt.clone(),
        metadata: if attachment_metadata.is_empty() {
            serde_json::Value::Null
        } else {
            serde_json::json!({ "attachments": attachment_metadata })
        },
        branch_id: conversation.active_branch_id.clone(),
        parent_message_id: None,
        version_of_message_id: None,
        created_at: Utc::now(),
    };
    state.db.insert_message(&user_message).await?;
    let attachment_dir = state.config.storage.data_dir.join("attachments");
    tokio::fs::create_dir_all(&attachment_dir).await?;
    for (name, media_type, bytes, extracted_text, status) in &prepared_attachments {
        persist_attachment(
            &state,
            &attachment_dir,
            &conversation.id,
            &user_message.id,
            name,
            media_type,
            bytes,
            Some(extracted_text.clone()),
            status,
        )
        .await?;
    }
    for image in &request.images {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&image.data_base64)
            .map_err(|_| ApiError::bad_request("invalid base64 image"))?;
        persist_attachment(
            &state,
            &attachment_dir,
            &conversation.id,
            &user_message.id,
            "image",
            &image.media_type,
            &bytes,
            None,
            "ready",
        )
        .await?;
    }
    let mut conversation = conversation;
    conversation.provider_id = selected_provider
        .as_ref()
        .map(|id| ProviderId::from(id.clone()));
    conversation.model = selected_model.clone();
    let mode = request.mode.as_deref().unwrap_or("auto");
    let runtime_prompt = match mode {
        "auto" => request.prompt.clone(),
        "direct" => format!(
            "Réponds directement, sans recherche externe sauf nécessité absolue.\n\n{}",
            request.prompt
        ),
        "web" => format!(
            "Utilise web.search puis web.open pour répondre avec des sources vérifiées et cite les URL consultées.\n\n{}",
            request.prompt
        ),
        "research" => format!(
            "Mode recherche approfondie : planifie plusieurs requêtes, utilise web.search et web.open, compare les sources, signale les contradictions et termine par un rapport cité.\n\n{}",
            request.prompt
        ),
        "documents" => format!(
            "Appuie ta réponse sur les documents joints et cite le fichier concerné.\n\n{}",
            request.prompt
        ),
        "analysis" => format!(
            "Analyse les données disponibles avec des calculs déterministes ; n'invente aucun chiffre.\n\n{}",
            request.prompt
        ),
        "agent" => format!(
            "Décompose la tâche et mobilise les outils et agents pertinents.\n\n{}",
            request.prompt
        ),
        other => {
            return Err(ApiError::bad_request(format!(
                "unknown chat mode '{other}'"
            )));
        }
    };
    let outcome = state
        .agents
        .start_with_context(
            &agent.id,
            &runtime_prompt,
            None,
            None,
            history,
            selected_provider
                .as_ref()
                .map(|id| ProviderId::from(id.clone())),
            selected_model.clone(),
            images,
            request
                .execution_id
                .as_ref()
                .map(|id| vexelyn_domain::ids::ExecutionId::from(id.clone())),
        )
        .await?;
    conversation.message_count += 1;
    conversation.updated_at = Utc::now();
    let (status, content, execution_id, approval, sources) = match &outcome {
        vexelyn_runtime::agent::AgentRunOutcome::Completed {
            execution_id,
            content,
            sources,
            ..
        } => (
            "completed",
            content.clone(),
            execution_id.to_string(),
            None,
            sources.clone(),
        ),
        vexelyn_runtime::agent::AgentRunOutcome::WaitingApproval {
            execution_id,
            approval,
            partial,
        } => (
            "waiting_approval",
            partial.clone(),
            execution_id.to_string(),
            Some(serde_json::json!({
                "id": approval.id,
                "tool": approval.tool,
                "action": approval.action,
                "risk": approval.risk,
                "expires_at": approval.expires_at,
            })),
            Vec::new(),
        ),
        vexelyn_runtime::agent::AgentRunOutcome::Failed {
            execution_id,
            error,
        } => {
            conversation.updated_at = Utc::now();
            state.db.update_conversation(&conversation).await?;
            return Ok(Json(serde_json::json!({
                "status": "failed",
                "conversation_id": conversation.id,
                "execution_id": execution_id,
                "error": error,
            })));
        }
    };
    if !content.is_empty() {
        let assistant = ConversationMessage {
            id: MessageId::new(),
            conversation_id: conversation.id.clone(),
            role: MessageRole::Assistant,
            content: content.clone(),
            metadata: serde_json::json!({
                "execution_id": execution_id,
                "approval": approval,
                "provider_id": selected_provider,
                "model": selected_model,
                "sources": sources,
                "mode": mode,
            }),
            branch_id: conversation.active_branch_id.clone(),
            parent_message_id: None,
            version_of_message_id: None,
            created_at: Utc::now(),
        };
        state.db.insert_message(&assistant).await?;
        conversation.message_count += 1;
    }
    state.db.update_conversation(&conversation).await?;
    Ok(Json(serde_json::json!({
        "status": status,
        "conversation_id": conversation.id,
        "execution_id": execution_id,
        "content": content,
        "approval": approval,
        "provider_id": selected_provider,
        "model": selected_model,
    })))
}

async fn list_conversations(
    State(state): State<Arc<AppState>>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "conversations": state.db.list_conversations().await? }),
    ))
}

#[derive(Debug, Deserialize)]
struct NewConversation {
    agent_id: String,
    #[serde(default)]
    title: Option<String>,
}

async fn create_conversation(
    State(state): State<Arc<AppState>>,
    Json(request): Json<NewConversation>,
) -> ApiResult<Json<Conversation>> {
    let agent_id = AgentId::from(request.agent_id);
    state.db.get_agent(&agent_id).await?;
    let conversation = Conversation {
        id: ConversationId::new(),
        workspace_id: state.workspace.id.clone(),
        agent_id,
        title: request
            .title
            .unwrap_or_else(|| "Nouvelle conversation".to_owned()),
        created_at: Utc::now(),
        updated_at: Utc::now(),
        message_count: 0,
        provider_id: None,
        model: None,
        active_branch_id: None,
    };
    state.db.create_conversation(&conversation).await?;
    ensure_initial_branch(&state, &conversation).await?;
    Ok(Json(conversation))
}

async fn inspect_conversation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let conversation = state
        .db
        .get_conversation(&ConversationId::from(id.to_owned()))
        .await?;
    let messages = match conversation.active_branch_id.as_deref() {
        Some(branch_id) => {
            state
                .db
                .list_messages_for_branch(conversation.id.as_str(), branch_id)
                .await?
        }
        None => {
            state
                .db
                .list_messages(&ConversationId::from(id), 500)
                .await?
        }
    };
    Ok(Json(serde_json::json!({
        "conversation": conversation,
        "messages": messages,
    })))
}

#[derive(Debug, Deserialize)]
struct RenameConversation {
    title: String,
}

async fn rename_conversation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RenameConversation>,
) -> ApiResult<Json<Conversation>> {
    let title = request.title.trim();
    if title.is_empty() || title.len() > 200 {
        return Err(ApiError::bad_request("title must be 1..200 characters"));
    }
    let mut conversation = state
        .db
        .get_conversation(&ConversationId::from(id.to_owned()))
        .await?;
    conversation.title = title.to_owned();
    conversation.updated_at = Utc::now();
    state.db.update_conversation(&conversation).await?;
    Ok(Json(conversation))
}

async fn delete_conversation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let attachments = state.db.list_attachments_for_conversation(&id).await?;
    for attachment in &attachments {
        let path = state
            .config
            .storage
            .data_dir
            .join("attachments")
            .join(&attachment.storage_name);
        let _ = tokio::fs::remove_file(path).await;
        state.db.delete_attachment(&attachment.id).await?;
    }
    state
        .db
        .delete_conversation(&ConversationId::from(id.to_owned()))
        .await?;
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

async fn research_task(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let data = state.db.get_execution_data(&id).await?;
    let messages = data
        .get("messages")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let steps = messages
        .iter()
        .filter_map(|message| {
            let calls = message.get("tool_calls")?.as_array()?;
            Some(
                calls
                    .iter()
                    .map(|call| {
                        serde_json::json!({
                            "tool": call.get("name").and_then(|value| value.as_str()),
                            "arguments": call.get("arguments"),
                        })
                    })
                    .collect::<Vec<_>>(),
            )
        })
        .flatten()
        .collect::<Vec<_>>();
    let queries = data
        .get("sources")
        .and_then(|value| value.as_array())
        .map(|sources| {
            let mut seen = std::collections::HashSet::new();
            sources
                .iter()
                .filter_map(|source| source.get("query").and_then(|value| value.as_str()))
                .filter(|query| seen.insert((*query).to_owned()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Ok(Json(serde_json::json!({
        "id": id,
        "queries": queries,
        "status": data.get("status"),
        "step": data.get("step"),
        "report": data.get("final_content"),
        "sources": data.get("sources").cloned().unwrap_or(serde_json::json!([])),
        "steps": steps,
        "model": data.get("model_snapshot"),
        "error": data.get("error"),
    })))
}

async fn research_resume(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let outcome = state
        .agents
        .resume(&vexelyn_domain::ids::ExecutionId::from(id))
        .await?;
    let task = match outcome {
        vexelyn_runtime::agent::AgentRunOutcome::Completed {
            execution_id,
            content,
            steps,
            sources,
            ..
        } => serde_json::json!({
            "status": "completed",
            "execution_id": execution_id,
            "content": content,
            "steps": steps,
            "sources": sources,
        }),
        vexelyn_runtime::agent::AgentRunOutcome::WaitingApproval {
            execution_id,
            approval,
            partial,
        } => serde_json::json!({
            "status": "waiting_approval",
            "execution_id": execution_id,
            "content": partial,
            "approval": approval,
        }),
        vexelyn_runtime::agent::AgentRunOutcome::Failed {
            execution_id,
            error,
        } => serde_json::json!({
            "status": "failed",
            "execution_id": execution_id,
            "error": error,
        }),
    };
    Ok(Json(task))
}

async fn research_cancel(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<serde_json::Value>,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .agents
        .cancel(
            &vexelyn_domain::ids::ExecutionId::from(id.clone()),
            request
                .get("reason")
                .and_then(|value| value.as_str())
                .unwrap_or("cancelled by user"),
        )
        .await?;
    Ok(Json(serde_json::json!({"cancelled": true, "id": id})))
}

async fn conversation_messages(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let conversation = state
        .db
        .get_conversation(&ConversationId::from(id.to_owned()))
        .await?;
    let messages = match conversation.active_branch_id.as_deref() {
        Some(branch_id) => {
            state
                .db
                .list_messages_for_branch(conversation.id.as_str(), branch_id)
                .await?
        }
        None => {
            state
                .db
                .list_messages(&ConversationId::from(id), 500)
                .await?
        }
    };
    Ok(Json(serde_json::json!({ "messages": messages })))
}

#[allow(clippy::too_many_arguments)]
fn safe_storage_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.contains(['/', '\\', '\0'])
        && !name.contains("..")
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')
        })
}

#[allow(clippy::too_many_arguments)]
async fn persist_attachment(
    state: &AppState,
    directory: &std::path::Path,
    conversation_id: &ConversationId,
    message_id: &MessageId,
    original_name: &str,
    media_type: &str,
    bytes: &[u8],
    extracted_text: Option<String>,
    extraction_status: &str,
) -> ApiResult<()> {
    let id = uuid::Uuid::now_v7().to_string();
    let extension = match media_type {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        "application/json" => "json",
        "text/markdown" => "md",
        _ => "txt",
    };
    let storage_name = format!("{id}.{extension}");
    let path = directory.join(&storage_name);
    tokio::fs::write(&path, bytes).await?;
    let sha256 = format!("{:x}", Sha256::digest(bytes));
    state
        .db
        .save_attachment(&vexelyn_store::AttachmentRecord {
            id,
            workspace_id: state.workspace.id.to_string(),
            conversation_id: conversation_id.to_string(),
            message_id: Some(message_id.to_string()),
            original_name: original_name
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or("attachment")
                .chars()
                .filter(|character| !character.is_control())
                .take(255)
                .collect(),
            media_type: media_type
                .chars()
                .filter(|character| !character.is_control())
                .collect(),
            size: bytes.len() as i64,
            sha256,
            storage_name,
            extracted_text,
            extraction_status: extraction_status.to_owned(),
            created_at: Utc::now(),
        })
        .await?;
    Ok(())
}

async fn conversation_attachments(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let conversation = state
        .db
        .get_conversation(&ConversationId::from(id.to_owned()))
        .await?;
    if conversation.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden(
            "attachment does not belong to this workspace",
        ));
    }
    let attachments = state.db.list_attachments_for_conversation(&id).await?;
    Ok(Json(serde_json::json!({ "attachments": attachments })))
}

async fn download_attachment(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let attachment = state.db.get_attachment(&id).await?;
    if attachment.workspace_id != state.workspace.id.to_string() {
        return Err(ApiError::forbidden(
            "attachment does not belong to this workspace",
        ));
    }
    if !safe_storage_name(&attachment.storage_name) {
        return Err(ApiError::forbidden("invalid attachment storage name"));
    }
    let path = state
        .config
        .storage
        .data_dir
        .join("attachments")
        .join(&attachment.storage_name);
    let bytes = tokio::fs::read(&path).await?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != attachment.sha256 {
        return Err(ApiError::conflict(
            "attachment integrity check failed; file may be corrupted",
        ));
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, attachment.media_type)
        .header(
            header::CONTENT_DISPOSITION,
            format!(
                "attachment; filename=\"{}\"",
                attachment.original_name.replace('"', "")
            ),
        )
        .body(Body::from(bytes))
        .map_err(|error| {
            ApiError::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal_error",
                error.to_string(),
            )
        })
}

async fn delete_attachment(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let attachment = state.db.get_attachment(&id).await?;
    if attachment.workspace_id != state.workspace.id.to_string() {
        return Err(ApiError::forbidden(
            "attachment does not belong to this workspace",
        ));
    }
    if !safe_storage_name(&attachment.storage_name) {
        return Err(ApiError::forbidden("invalid attachment storage name"));
    }
    let path = state
        .config
        .storage
        .data_dir
        .join("attachments")
        .join(&attachment.storage_name);
    let _ = tokio::fs::remove_file(path).await;
    state.db.delete_attachment(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

#[derive(Debug, Deserialize)]
struct EditMessageRequest {
    content: String,
}

async fn edit_message(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<EditMessageRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let content = request.content.trim();
    if content.is_empty() || content.len() > 20_000 {
        return Err(ApiError::bad_request("message must be 1..20000 characters"));
    }
    let message = state.db.get_message(&MessageId::from(id.clone())).await?;
    if message.role != MessageRole::User {
        return Err(ApiError::bad_request("only user messages can be edited"));
    }
    let conversation = state.db.get_conversation(&message.conversation_id).await?;
    if conversation.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden("message belongs to another workspace"));
    }
    let parent_branch_id = message
        .branch_id
        .clone()
        .or_else(|| conversation.active_branch_id.clone())
        .ok_or_else(|| ApiError::conflict("conversation has no branch"))?;
    let branch = state.db.get_branch(&parent_branch_id).await?;
    if branch.conversation_id != conversation.id.to_string() {
        return Err(ApiError::forbidden(
            "branch belongs to another conversation",
        ));
    }
    let messages = state
        .db
        .list_messages_for_branch(conversation.id.as_str(), &parent_branch_id)
        .await?;
    let Some(index) = messages
        .iter()
        .position(|candidate| candidate.id == message.id)
    else {
        return Err(ApiError::not_found("message is not in its branch"));
    };
    let new_branch_id = format!("branch-{}", uuid::Uuid::now_v7());
    state
        .db
        .create_branch(&vexelyn_store::BranchRecord {
            id: new_branch_id.clone(),
            conversation_id: conversation.id.to_string(),
            parent_branch_id: Some(parent_branch_id.clone()),
            fork_message_id: Some(message.id.to_string()),
            archived: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .await?;
    for prior in &messages[..index] {
        let mut copy = prior.clone();
        copy.id = MessageId::new();
        copy.branch_id = Some(new_branch_id.clone());
        copy.parent_message_id = Some(prior.id.to_string());
        copy.created_at = Utc::now();
        state.db.insert_message(&copy).await?;
    }
    let mut edited = message.clone();
    edited.id = MessageId::new();
    edited.branch_id = Some(new_branch_id.clone());
    edited.parent_message_id = Some(message.id.to_string());
    edited.version_of_message_id = Some(message.id.to_string());
    edited.content = content.to_owned();
    edited.metadata = serde_json::json!({ "edited_at": Utc::now(), "forked_from": message.id });
    edited.created_at = Utc::now();
    state.db.insert_message(&edited).await?;
    state
        .db
        .set_active_branch(conversation.id.as_str(), &new_branch_id)
        .await?;
    refresh_message_count(&state, &conversation.id).await?;
    Ok(Json(serde_json::json!({
        "message": edited,
        "branch_id": new_branch_id,
        "parent_branch_id": parent_branch_id,
    })))
}

async fn delete_message(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let message = state.db.get_message(&MessageId::from(id.clone())).await?;
    let conversation = state.db.get_conversation(&message.conversation_id).await?;
    if conversation.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden("message belongs to another workspace"));
    }
    let later: Vec<_> = state
        .db
        .list_messages(&conversation.id, 500)
        .await?
        .into_iter()
        .filter(|candidate| candidate.created_at >= message.created_at)
        .collect();
    for candidate in &later {
        state.db.delete_message(&candidate.id).await?;
    }
    cleanup_message_attachments(
        &state,
        later.iter().map(|message| message.id.to_string()).collect(),
    )
    .await?;
    refresh_message_count(&state, &conversation.id).await?;
    Ok(Json(
        serde_json::json!({ "deleted": true, "removed": later.len() }),
    ))
}

async fn regenerate_response(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let conversation = state
        .db
        .get_conversation(&ConversationId::from(id.to_owned()))
        .await?;
    if conversation.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden(
            "conversation belongs to another workspace",
        ));
    }
    let active_branch_id = conversation
        .active_branch_id
        .clone()
        .ok_or_else(|| ApiError::conflict("conversation has no active branch"))?;
    let messages = state
        .db
        .list_messages_for_branch(conversation.id.as_str(), &active_branch_id)
        .await?;
    let Some(assistant_index) = messages
        .iter()
        .rposition(|message| message.role == MessageRole::Assistant)
    else {
        return Err(ApiError::bad_request(
            "conversation has no assistant response",
        ));
    };
    let Some(user_index) = messages[..assistant_index]
        .iter()
        .rposition(|message| message.role == MessageRole::User)
    else {
        return Err(ApiError::bad_request(
            "assistant response has no user message",
        ));
    };
    let user_message = messages[user_index].clone();
    let new_branch_id = format!("branch-{}", uuid::Uuid::now_v7());
    state
        .db
        .create_branch(&vexelyn_store::BranchRecord {
            id: new_branch_id.clone(),
            conversation_id: conversation.id.to_string(),
            parent_branch_id: Some(active_branch_id.clone()),
            fork_message_id: Some(user_message.id.to_string()),
            archived: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .await?;
    for prior in &messages[..=user_index] {
        let mut copy = prior.clone();
        copy.id = MessageId::new();
        copy.branch_id = Some(new_branch_id.clone());
        copy.parent_message_id = Some(prior.id.to_string());
        copy.created_at = Utc::now();
        state.db.insert_message(&copy).await?;
    }
    state
        .db
        .set_active_branch(conversation.id.as_str(), &new_branch_id)
        .await?;
    let history: Vec<ChatMessage> = messages[..user_index]
        .iter()
        .filter_map(|message| match message.role {
            MessageRole::User => Some(ChatMessage::user(message.content.clone())),
            MessageRole::Assistant => Some(ChatMessage::assistant(message.content.clone())),
            _ => None,
        })
        .collect();
    let outcome = state
        .agents
        .start_with_context(
            &conversation.agent_id,
            &user_message.content,
            None,
            None,
            history,
            conversation.provider_id.clone(),
            conversation.model.clone(),
            Vec::new(),
            None,
        )
        .await?;
    let (status, content, execution_id) = match outcome {
        vexelyn_runtime::agent::AgentRunOutcome::Completed {
            execution_id,
            content,
            ..
        } => ("completed", content, execution_id.to_string()),
        vexelyn_runtime::agent::AgentRunOutcome::WaitingApproval {
            execution_id,
            partial,
            ..
        } => ("waiting_approval", partial, execution_id.to_string()),
        vexelyn_runtime::agent::AgentRunOutcome::Failed {
            execution_id,
            error,
        } => {
            refresh_message_count(&state, &conversation.id).await?;
            return Ok(Json(serde_json::json!({
                "status": "failed",
                "conversation_id": conversation.id,
                "branch_id": new_branch_id,
                "execution_id": execution_id,
                "error": error,
            })));
        }
    };
    state
        .db
        .insert_message(&ConversationMessage {
            id: MessageId::new(),
            conversation_id: conversation.id.clone(),
            role: MessageRole::Assistant,
            content: content.clone(),
            metadata: serde_json::json!({
                "execution_id": execution_id,
                "regenerated": true,
                "variant": true,
                "provider_id": conversation.provider_id,
                "model": conversation.model,
            }),
            branch_id: Some(new_branch_id.clone()),
            parent_message_id: Some(user_message.id.to_string()),
            version_of_message_id: Some(user_message.id.to_string()),
            created_at: Utc::now(),
        })
        .await?;
    refresh_message_count(&state, &conversation.id).await?;
    Ok(Json(serde_json::json!({
        "status": status,
        "conversation_id": conversation.id,
        "branch_id": new_branch_id,
        "execution_id": execution_id,
        "content": content,
    })))
}

#[derive(Debug, Deserialize)]
struct CancelRequest {
    #[serde(default)]
    reason: Option<String>,
}

async fn cancel_execution(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<CancelRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .agents
        .cancel(
            &vexelyn_domain::ids::ExecutionId::from(id.clone()),
            request.reason.as_deref().unwrap_or("cancelled by user"),
        )
        .await?;
    Ok(Json(
        serde_json::json!({ "cancelled": true, "execution_id": id }),
    ))
}

async fn cleanup_message_attachments(state: &AppState, message_ids: Vec<String>) -> ApiResult<()> {
    if message_ids.is_empty() {
        return Ok(());
    }
    let conversations = state.db.list_conversations().await?;
    for conversation in conversations {
        for attachment in state
            .db
            .list_attachments_for_conversation(conversation.id.as_str())
            .await?
        {
            if attachment
                .message_id
                .as_ref()
                .is_some_and(|id| message_ids.contains(id))
            {
                let path = state
                    .config
                    .storage
                    .data_dir
                    .join("attachments")
                    .join(&attachment.storage_name);
                let _ = tokio::fs::remove_file(path).await;
                state.db.delete_attachment(&attachment.id).await?;
            }
        }
    }
    Ok(())
}

async fn refresh_message_count(
    state: &AppState,
    conversation_id: &ConversationId,
) -> ApiResult<()> {
    let mut conversation = state.db.get_conversation(conversation_id).await?;
    conversation.message_count = state.db.list_messages(conversation_id, 1000).await?.len() as u32;
    conversation.updated_at = Utc::now();
    state.db.update_conversation(&conversation).await?;
    Ok(())
}

async fn ensure_initial_branch(state: &AppState, conversation: &Conversation) -> ApiResult<()> {
    let id = format!("initial-{}", conversation.id);
    if state.db.get_branch(&id).await.is_err() {
        state
            .db
            .create_branch(&vexelyn_store::BranchRecord {
                id: id.clone(),
                conversation_id: conversation.id.to_string(),
                parent_branch_id: None,
                fork_message_id: None,
                archived: false,
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .await?;
    }
    state
        .db
        .set_active_branch(conversation.id.as_str(), &id)
        .await?;
    Ok(())
}

async fn owned_conversation(state: &AppState, id: &str) -> ApiResult<Conversation> {
    let conversation = state
        .db
        .get_conversation(&ConversationId::from(id.to_owned()))
        .await?;
    if conversation.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden(
            "conversation belongs to another workspace",
        ));
    }
    Ok(conversation)
}

async fn list_branches(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    owned_conversation(&state, &id).await?;
    Ok(Json(
        serde_json::json!({ "branches": state.db.list_branches(&id).await? }),
    ))
}

#[derive(Debug, Deserialize)]
struct CreateBranchRequest {
    parent_branch_id: String,
    fork_message_id: Option<String>,
}

async fn create_branch(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<CreateBranchRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    owned_conversation(&state, &id).await?;
    let parent = state.db.get_branch(&request.parent_branch_id).await?;
    if parent.conversation_id != id {
        return Err(ApiError::forbidden(
            "parent branch belongs to another conversation",
        ));
    }
    let branch_id = format!("branch-{}", uuid::Uuid::now_v7());
    state
        .db
        .create_branch(&vexelyn_store::BranchRecord {
            id: branch_id.clone(),
            conversation_id: id.clone(),
            parent_branch_id: Some(request.parent_branch_id),
            fork_message_id: request.fork_message_id,
            archived: false,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .await?;
    state.db.set_active_branch(&id, &branch_id).await?;
    Ok(Json(serde_json::json!({ "branch_id": branch_id })))
}

async fn branch_messages(
    State(state): State<Arc<AppState>>,
    Path((id, branch_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    owned_conversation(&state, &id).await?;
    let branch = state.db.get_branch(&branch_id).await?;
    if branch.conversation_id != id {
        return Err(ApiError::forbidden(
            "branch belongs to another conversation",
        ));
    }
    Ok(Json(serde_json::json!({
        "messages": state.db.list_messages_for_branch(&id, &branch_id).await?
    })))
}

#[derive(Debug, Deserialize)]
struct ActiveBranchRequest {
    branch_id: String,
}

async fn set_active_branch(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<ActiveBranchRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    owned_conversation(&state, &id).await?;
    let branch = state.db.get_branch(&request.branch_id).await?;
    if branch.conversation_id != id {
        return Err(ApiError::forbidden(
            "branch belongs to another conversation",
        ));
    }
    state.db.set_active_branch(&id, &branch.id).await?;
    Ok(Json(serde_json::json!({ "active_branch_id": branch.id })))
}

async fn archive_branch(
    State(state): State<Arc<AppState>>,
    Path((id, branch_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    owned_conversation(&state, &id).await?;
    let branch = state.db.get_branch(&branch_id).await?;
    if branch.conversation_id != id {
        return Err(ApiError::forbidden(
            "branch belongs to another conversation",
        ));
    }
    state.db.set_branch_archived(&branch_id, true).await?;
    Ok(Json(
        serde_json::json!({ "archived": true, "branch_id": branch_id }),
    ))
}

async fn restore_branch(
    State(state): State<Arc<AppState>>,
    Path((id, branch_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    owned_conversation(&state, &id).await?;
    let branch = state.db.get_branch(&branch_id).await?;
    if branch.conversation_id != id {
        return Err(ApiError::forbidden(
            "branch belongs to another conversation",
        ));
    }
    state.db.set_branch_archived(&branch_id, false).await?;
    Ok(Json(
        serde_json::json!({ "archived": false, "branch_id": branch_id }),
    ))
}

async fn delete_branch(
    State(state): State<Arc<AppState>>,
    Path((id, branch_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let conversation = owned_conversation(&state, &id).await?;
    let branch = state.db.get_branch(&branch_id).await?;
    if branch.conversation_id != id {
        return Err(ApiError::forbidden(
            "branch belongs to another conversation",
        ));
    }
    let branches = state.db.list_branches(&id).await?;
    if branches.len() <= 1 {
        return Err(ApiError::bad_request("cannot delete the last branch"));
    }
    if branches
        .iter()
        .any(|candidate| candidate.parent_branch_id.as_deref() == Some(branch_id.as_str()))
    {
        return Err(ApiError::conflict(
            "branch has child branches; delete or archive children first",
        ));
    }
    let fallback = if conversation.active_branch_id.as_deref() == Some(branch_id.as_str()) {
        branch.parent_branch_id.clone().or_else(|| {
            branches
                .iter()
                .find(|candidate| candidate.id != branch_id && !candidate.archived)
                .map(|candidate| candidate.id.clone())
        })
    } else {
        None
    };
    if conversation.active_branch_id.as_deref() == Some(branch_id.as_str()) && fallback.is_none() {
        return Err(ApiError::conflict("no valid fallback branch"));
    }
    let attachments = state
        .db
        .delete_branch_data(&id, &branch_id, fallback.as_deref())
        .await?;
    for attachment in &attachments {
        if state
            .db
            .attachment_storage_ref_count(&attachment.storage_name)
            .await?
            == 0
        {
            let path = state
                .config
                .storage
                .data_dir
                .join("attachments")
                .join(&attachment.storage_name);
            let _ = tokio::fs::remove_file(path).await;
        }
    }
    Ok(Json(serde_json::json!({
        "deleted": true,
        "branch_id": branch_id,
        "fallback_branch_id": fallback,
        "messages_removed": true,
        "attachments_checked": attachments.len(),
    })))
}

async fn gc_attachments(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let directory = state.config.storage.data_dir.join("attachments");
    let known: std::collections::HashSet<String> = state
        .db
        .list_attachment_storage_names()
        .await?
        .into_iter()
        .collect();
    let mut removed = 0usize;
    let mut missing = 0usize;
    let mut failed = 0usize;
    let mut invalid = 0usize;
    let mut entries = match tokio::fs::read_dir(&directory).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Json(
                serde_json::json!({ "removed": 0, "missing": 0, "failed": 0, "invalid": 0 }),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();
        if !safe_storage_name(&name) {
            invalid += 1;
            continue;
        }
        if known.contains(&name) {
            continue;
        }
        let file_type = entry.file_type().await?;
        if !file_type.is_file() || file_type.is_symlink() {
            continue;
        }
        match tokio::fs::remove_file(entry.path()).await {
            Ok(()) => removed += 1,
            Err(_) => failed += 1,
        }
    }
    for name in known {
        if !safe_storage_name(&name) {
            invalid += 1;
        } else if !directory.join(&name).exists() {
            missing += 1;
        }
    }
    Ok(Json(serde_json::json!({
        "removed": removed, "missing": missing, "failed": failed, "invalid": invalid
    })))
}

#[derive(Debug, Deserialize)]
struct ExecutionListQuery {
    limit: Option<i64>,
}

async fn list_executions(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ExecutionListQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let limit = query.limit.unwrap_or(50).clamp(1, 200);
    let executions = state
        .db
        .list_executions(limit)
        .await?
        .into_iter()
        .filter(|data| {
            data.get("workspace_id").and_then(|value| value.as_str())
                == Some(state.workspace.id.as_str())
        })
        .map(|data| execution_summary(&data))
        .collect::<Vec<_>>();
    Ok(Json(serde_json::json!({ "executions": executions })))
}

fn trim_text(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_owned();
    }
    let mut text = value.chars().take(max).collect::<String>();
    text.push('…');
    text
}

pub(crate) fn execution_summary(data: &serde_json::Value) -> serde_json::Value {
    let mut tools: Vec<serde_json::Value> = Vec::new();
    let mut tool_index = std::collections::HashMap::<String, usize>::new();
    if let Some(messages) = data.get("messages").and_then(|value| value.as_array()) {
        for message in messages {
            let role = message.get("role").and_then(|value| value.as_str());
            if role == Some("assistant") {
                if let Some(calls) = message.get("tool_calls").and_then(|value| value.as_array()) {
                    for call in calls {
                        let id = call
                            .get("id")
                            .and_then(|value| value.as_str())
                            .unwrap_or_default();
                        let name = call
                            .get("name")
                            .and_then(|value| value.as_str())
                            .unwrap_or("tool")
                            .replace("__", ".");
                        let arguments = call
                            .get("arguments")
                            .cloned()
                            .unwrap_or(serde_json::json!({}));
                        let command = arguments
                            .get("program")
                            .and_then(|value| value.as_str())
                            .map(|program| {
                                let args = arguments
                                    .get("args")
                                    .and_then(|value| value.as_array())
                                    .map(|args| {
                                        args.iter()
                                            .filter_map(|arg| arg.as_str())
                                            .collect::<Vec<_>>()
                                            .join(" ")
                                    })
                                    .unwrap_or_default();
                                format!("{program} {args}").trim().to_owned()
                            })
                            .filter(|value| !value.is_empty());
                        tool_index.insert(id.to_owned(), tools.len());
                        tools.push(serde_json::json!({
                            "id": id,
                            "tool": name,
                            "arguments": arguments,
                            "command": command,
                            "status": "pending",
                        }));
                    }
                }
            } else if role == Some("tool") {
                let id = message
                    .get("tool_call_id")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default();
                let Some(index) = tool_index.get(id).copied() else {
                    continue;
                };
                let raw = message
                    .get("content")
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                let parsed: serde_json::Value = serde_json::from_str(raw)
                    .unwrap_or_else(|_| serde_json::json!({ "text": raw }));
                let failed = parsed.get("error").is_some()
                    || parsed.get("ok").and_then(|value| value.as_bool()) == Some(false);
                let output = parsed
                    .get("output")
                    .cloned()
                    .unwrap_or_else(|| parsed.clone());
                let stdout = output
                    .get("stdout")
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                let stderr = output
                    .get("stderr")
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                let exit_code = output.get("exit_code").cloned();
                let duration_ms = output.get("duration_ms").cloned();
                let rendered = if !stdout.is_empty() || !stderr.is_empty() {
                    let mut text = String::new();
                    if !stdout.is_empty() {
                        text.push_str(stdout);
                    }
                    if !stderr.is_empty() {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        text.push_str(stderr);
                    }
                    text
                } else {
                    output.to_string()
                };
                tools[index]["status"] =
                    serde_json::json!(if failed { "failed" } else { "completed" });
                tools[index]["error"] = parsed
                    .get("error")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                tools[index]["stdout"] = serde_json::json!(trim_text(stdout, 12_000));
                tools[index]["stderr"] = serde_json::json!(trim_text(stderr, 12_000));
                tools[index]["exit_code"] = exit_code.unwrap_or(serde_json::Value::Null);
                tools[index]["duration_ms"] = duration_ms.unwrap_or(serde_json::Value::Null);
                tools[index]["output"] = serde_json::json!(trim_text(&rendered, 12_000));
            }
        }
    }
    let prompt = data
        .get("prompt")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    let final_content = data
        .get("final_content")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    serde_json::json!({
        "id": data.get("id").cloned().unwrap_or(serde_json::Value::Null),
        "status": data.get("status").cloned().unwrap_or(serde_json::Value::Null),
        "agent_id": data.get("agent_id").cloned().unwrap_or(serde_json::Value::Null),
        "mission_id": data.get("mission_id").cloned().unwrap_or(serde_json::Value::Null),
        "task_id": data.get("task_id").cloned().unwrap_or(serde_json::Value::Null),
        "workspace_id": data.get("workspace_id").cloned().unwrap_or(serde_json::Value::Null),
        "created_at": data.get("created_at").cloned().unwrap_or(serde_json::Value::Null),
        "updated_at": data.get("updated_at").cloned().unwrap_or(serde_json::Value::Null),
        "model": data.get("model_snapshot").cloned().unwrap_or(serde_json::Value::Null),
        "prompt": trim_text(prompt, 2_000),
        "final_content": trim_text(final_content, 12_000),
        "error": data.get("error").cloned().unwrap_or(serde_json::Value::Null),
        "usage": data.get("usage").cloned().unwrap_or(serde_json::Value::Null),
        "tool_calls": data.get("tool_calls").cloned().unwrap_or(serde_json::json!(0)),
        "tools": tools,
    })
}

async fn inspect_execution(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let data = state.db.get_execution_data(&id).await?;
    let workspace = data
        .get("workspace_id")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if workspace != state.workspace.id.to_string() {
        return Err(ApiError::forbidden(
            "execution belongs to another workspace",
        ));
    }
    Ok(Json(serde_json::json!({
        "execution": data,
        "model_snapshot": data.get("model_snapshot").cloned(),
    })))
}
