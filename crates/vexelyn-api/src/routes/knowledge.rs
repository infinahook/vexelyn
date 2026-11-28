use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use chrono::Utc;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use vexelyn_domain::ids::{AgentId, KnowledgeId, MemoryId};
use vexelyn_domain::memory::{
    DocumentStatus, KnowledgeChunk, KnowledgeDocument, Memory, MemoryKind, MemoryQuery,
    MemoryStatus, Provenance, TrustLevel, chunk_text,
};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/memory", get(memory_list).post(memory_create))
        .route("/memory/search", get(memory_search))
        .route("/memory/{id}", get(memory_get).delete(memory_delete))
        .route("/knowledge/documents", get(documents).post(ingest))
        .route(
            "/knowledge/documents/{id}",
            get(document).delete(document_delete),
        )
        .route("/knowledge/search", get(knowledge_search))
}

async fn memory_list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "memories": state.db.list_memories(200).await? }),
    ))
}

#[derive(Debug, Deserialize)]
pub struct CreateMemory {
    pub content: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub agent_id: Option<String>,
}

async fn memory_create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateMemory>,
) -> ApiResult<Json<Memory>> {
    if request.content.trim().is_empty() {
        return Err(ApiError::bad_request("memory content is required"));
    }
    if request.content.len() > 100_000 {
        return Err(ApiError::bad_request("memory content is too large"));
    }
    let now = Utc::now();
    let kind = match request.kind.as_deref().unwrap_or("semantic") {
        "episodic" => MemoryKind::Episodic,
        "semantic" => MemoryKind::Semantic,
        "procedural" => MemoryKind::Procedural,
        "project" => MemoryKind::Project,
        "user" => MemoryKind::User,
        "agent" => MemoryKind::Agent,
        "shared" => MemoryKind::Shared,
        "working" => MemoryKind::Working,
        _ => return Err(ApiError::bad_request("unknown memory kind")),
    };
    let summary = request
        .summary
        .unwrap_or_else(|| request.content.chars().take(160).collect());
    let memory = Memory {
        id: MemoryId::new(),
        workspace_id: state.workspace.id.clone(),
        agent_id: request.agent_id.map(AgentId::from),
        kind,
        trust: TrustLevel::UserDeclared,
        content: request.content,
        summary,
        provenance: Provenance {
            source_type: "user".to_owned(),
            source_id: None,
            source_url: None,
            captured_at: now,
            actor: "user".to_owned(),
        },
        confidence: 1.0,
        status: MemoryStatus::Active,
        tags: request.tags,
        created_at: now,
        updated_at: now,
        expires_at: None,
    };
    memory.validate()?;
    state.db.upsert_memory(&memory).await?;
    Ok(Json(memory))
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
    #[serde(default)]
    limit: Option<u32>,
}

async fn memory_search(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let hits = state
        .db
        .search_memories(&MemoryQuery {
            workspace_id: state.workspace.id.clone(),
            text: query.q,
            kinds: Vec::new(),
            tags: Vec::new(),
            limit: query.limit.unwrap_or(20),
            min_trust: None,
        })
        .await?;
    Ok(Json(serde_json::json!({ "hits": hits })))
}

async fn memory_get(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<Memory>> {
    Ok(Json(state.db.get_memory(&MemoryId::from(id)).await?))
}

async fn memory_delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.delete_memory(&MemoryId::from(id)).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn documents(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "documents": state.db.list_documents(200).await? }),
    ))
}

#[derive(Debug, Deserialize)]
pub struct IngestRequest {
    pub title: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub mime: Option<String>,
    pub content: String,
}

async fn ingest(
    State(state): State<Arc<AppState>>,
    Json(request): Json<IngestRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.title.trim().is_empty() {
        return Err(ApiError::bad_request("document title is required"));
    }
    if request.content.len() > 5 * 1024 * 1024 {
        return Err(ApiError::bad_request("document exceeds 5 MiB"));
    }
    let mime = request.mime.unwrap_or_else(|| "text/plain".to_owned());
    if !(mime.starts_with("text/")
        || matches!(
            mime.as_str(),
            "application/json" | "application/xml" | "text/markdown" | "text/csv"
        ))
    {
        return Err(ApiError::bad_request(
            "this build ingests text, Markdown, JSON, CSV, HTML and source code; binary extraction (PDF/DOCX) is not enabled",
        ));
    }
    let now = Utc::now();
    let id = KnowledgeId::new();
    let checksum = hex::encode(Sha256::digest(request.content.as_bytes()));
    let document = KnowledgeDocument {
        id: id.clone(),
        workspace_id: state.workspace.id.clone(),
        title: request.title,
        source: request.source.unwrap_or_else(|| "manual".to_owned()),
        mime,
        size_bytes: request.content.len() as u64,
        checksum,
        status: DocumentStatus::Indexed,
        metadata: serde_json::json!({}),
        created_at: now,
        updated_at: now,
    };
    let chunks = chunk_text(&request.content, 1200, 150)
        .into_iter()
        .enumerate()
        .map(|(ordinal, content)| KnowledgeChunk {
            id: vexelyn_domain::ids::ChunkId::new(),
            document_id: id.clone(),
            ordinal: ordinal as u32,
            tokens: (content.len() / 4).max(1) as u32,
            content,
            embedding: None,
        })
        .collect::<Vec<_>>();
    if chunks.is_empty() {
        return Err(ApiError::bad_request("document contains no indexable text"));
    }
    state.db.insert_document(&document, &chunks).await?;
    Ok(Json(serde_json::json!({
        "document": document,
        "chunks": chunks.len(),
    })))
}

async fn document(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let document = state.db.get_document(&KnowledgeId::from(id)).await?;
    Ok(Json(serde_json::json!({ "document": document })))
}

async fn document_delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.db.delete_document(&KnowledgeId::from(id)).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn knowledge_search(
    State(state): State<Arc<AppState>>,
    Query(query): Query<SearchQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let hits = state
        .db
        .search_knowledge(&query.q, query.limit.unwrap_or(20))
        .await?;
    Ok(Json(serde_json::json!({ "hits": hits })))
}
