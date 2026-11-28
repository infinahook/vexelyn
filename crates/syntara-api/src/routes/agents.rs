use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use std::sync::Arc;
use syntara_domain::agent::{Agent, AgentLimits, AgentStatus, ModelParameters};
use syntara_domain::conversation::{Conversation, ConversationMessage, MessageRole};
use syntara_domain::events::EventEnvelope;
use syntara_domain::ids::{AgentId, ConversationId, MessageId, ProviderId};
use syntara_domain::tool::ToolDescriptor;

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
            get(inspect_conversation).delete(delete_conversation),
        )
        .route("/conversations/{id}/messages", get(conversation_messages))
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
    pub parameters: Option<ModelParameters>,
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
            syntara_domain::events::EventEnvelope::new(
                state.workspace.id.clone(),
                syntara_domain::events::kind::AGENT_CREATED,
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
    if let Some(value) = request.parameters {
        agent.parameters = value;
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
        "memory.search".to_owned(),
        "memory.store".to_owned(),
        "agent.message".to_owned(),
        "time.now".to_owned(),
    ]
}

#[derive(Debug, Deserialize)]
pub struct RunAgentRequest {
    pub prompt: String,
    #[serde(default)]
    pub conversation_id: Option<String>,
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
            let conversation = state.db.get_conversation(&ConversationId::from(id)).await?;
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
            };
            state.db.create_conversation(&conversation).await?;
            conversation
        }
    };
    let user_message = ConversationMessage {
        id: MessageId::new(),
        conversation_id: conversation.id.clone(),
        role: MessageRole::User,
        content: request.prompt.clone(),
        metadata: serde_json::Value::Null,
        created_at: Utc::now(),
    };
    state.db.insert_message(&user_message).await?;
    let outcome = state
        .agents
        .start(&agent.id, &request.prompt, None, None)
        .await?;
    let mut conversation = conversation;
    conversation.message_count += 1;
    conversation.updated_at = Utc::now();
    let (status, content, execution_id, approval) = match &outcome {
        syntara_runtime::agent::AgentRunOutcome::Completed {
            execution_id,
            content,
            ..
        } => ("completed", content.clone(), execution_id.to_string(), None),
        syntara_runtime::agent::AgentRunOutcome::WaitingApproval {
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
        ),
        syntara_runtime::agent::AgentRunOutcome::Failed {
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
            }),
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
    };
    state.db.create_conversation(&conversation).await?;
    Ok(Json(conversation))
}

async fn inspect_conversation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let conversation = state
        .db
        .get_conversation(&ConversationId::from(id.clone()))
        .await?;
    let messages = state
        .db
        .list_messages(&ConversationId::from(id), 500)
        .await?;
    Ok(Json(serde_json::json!({
        "conversation": conversation,
        "messages": messages,
    })))
}

async fn delete_conversation(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .db
        .delete_conversation(&ConversationId::from(id.clone()))
        .await?;
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

async fn conversation_messages(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let messages = state
        .db
        .list_messages(&ConversationId::from(id), 500)
        .await?;
    Ok(Json(serde_json::json!({ "messages": messages })))
}
