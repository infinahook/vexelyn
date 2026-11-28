use crate::db::{Database, db_err, time};
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::KnowledgeId;
use vexelyn_domain::memory::{
    DocumentStatus, KnowledgeChunk, KnowledgeDocument, Memory, MemoryKind, MemoryQuery,
    MemoryStatus, SearchHit, TrustLevel,
};

fn fts_query(text: &str) -> String {
    text.split_whitespace()
        .take(16)
        .map(|term| {
            let cleaned = term
                .chars()
                .filter(|c| !matches!(c, '"' | '\'' | '*' | '(' | ')' | ':' | '^' | '-'))
                .collect::<String>();
            format!("\"{cleaned}\"")
        })
        .filter(|term| term.len() > 2)
        .collect::<Vec<_>>()
        .join(" OR ")
}

impl Database {
    pub async fn upsert_memory(&self, memory: &Memory) -> Result<()> {
        memory.validate()?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            "INSERT INTO memories (id, workspace_id, agent_id, kind, trust, status, content, summary, tags, confidence, data, created_at, updated_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               kind = excluded.kind,
               trust = excluded.trust,
               status = excluded.status,
               content = excluded.content,
               summary = excluded.summary,
               tags = excluded.tags,
               confidence = excluded.confidence,
               data = excluded.data,
               updated_at = excluded.updated_at,
               expires_at = excluded.expires_at",
        )
        .bind(memory.id.as_str())
        .bind(memory.workspace_id.as_str())
        .bind(memory.agent_id.as_ref().map(|id| id.as_str()))
        .bind(kind_str(memory.kind))
        .bind(trust_str(memory.trust))
        .bind(status_str(memory.status))
        .bind(&memory.content)
        .bind(&memory.summary)
        .bind(memory.tags.join(" "))
        .bind(memory.confidence as f64)
        .bind(serde_json::to_string(memory)?)
        .bind(time(memory.created_at))
        .bind(time(memory.updated_at))
        .bind(memory.expires_at.map(time))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query("DELETE FROM memories_fts WHERE id = ?")
            .bind(memory.id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        if memory.status == MemoryStatus::Active {
            sqlx::query(
                "INSERT INTO memories_fts (id, content, summary, tags) VALUES (?, ?, ?, ?)",
            )
            .bind(memory.id.as_str())
            .bind(&memory.content)
            .bind(&memory.summary)
            .bind(memory.tags.join(" "))
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn get_memory(&self, id: &vexelyn_domain::ids::MemoryId) -> Result<Memory> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM memories WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("memory {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid memory row: {error}")))
    }

    pub async fn list_memories(&self, limit: i64) -> Result<Vec<Memory>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM memories WHERE status <> 'deleted' ORDER BY updated_at DESC LIMIT ?",
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| VexelynError::Storage(format!("invalid memory row: {error}")))
            })
            .collect()
    }

    pub async fn delete_memory(&self, id: &vexelyn_domain::ids::MemoryId) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("DELETE FROM memories_fts WHERE id = ?")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        let result = sqlx::query("DELETE FROM memories WHERE id = ?")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        if result.rows_affected() == 0 {
            return Err(VexelynError::NotFound(format!("memory {id}")));
        }
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn search_memories(&self, query: &MemoryQuery) -> Result<Vec<SearchHit>> {
        let limit = query.limit.clamp(1, 100) as i64;
        let fts = fts_query(&query.text);
        let rows: Vec<(String, String, String, String, String, String, f64)> = if fts.is_empty() {
            sqlx::query_as(
                "SELECT id, content, summary, tags, trust, created_at, 1.0 FROM memories \
                 WHERE status = 'active' AND workspace_id = ? ORDER BY updated_at DESC LIMIT ?",
            )
            .bind(query.workspace_id.as_str())
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?
        } else {
            sqlx::query_as(
                "SELECT m.id, m.content, m.summary, m.tags, m.trust, m.created_at, bm25(memories_fts) \
                 FROM memories_fts JOIN memories m ON m.id = memories_fts.id \
                 WHERE memories_fts MATCH ? AND m.status = 'active' AND m.workspace_id = ? ORDER BY bm25(memories_fts) LIMIT ?",
            )
            .bind(fts)
            .bind(query.workspace_id.as_str())
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?
        };
        Ok(rows
            .into_iter()
            .map(
                |(id, content, summary, _tags, trust, _created, rank)| SearchHit {
                    kind: "memory".to_owned(),
                    id,
                    title: summary.clone(),
                    snippet: content.chars().take(320).collect(),
                    score: (1.0 / (1.0 + rank)) as f32,
                    provenance: trust_label(&trust).to_owned(),
                    trust: parse_trust(&trust),
                },
            )
            .collect())
    }

    pub async fn insert_document(
        &self,
        document: &KnowledgeDocument,
        chunks: &[KnowledgeChunk],
    ) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            "INSERT INTO knowledge_documents (id, workspace_id, title, source, mime, size_bytes, checksum, status, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               status = excluded.status,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(document.id.as_str())
        .bind(document.workspace_id.as_str())
        .bind(&document.title)
        .bind(&document.source)
        .bind(&document.mime)
        .bind(document.size_bytes as i64)
        .bind(&document.checksum)
        .bind(status_doc(document.status))
        .bind(serde_json::to_string(document)?)
        .bind(time(document.created_at))
        .bind(time(document.updated_at))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query("DELETE FROM knowledge_chunks WHERE document_id = ?")
            .bind(document.id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM knowledge_fts WHERE id IN (SELECT id FROM knowledge_chunks WHERE document_id = ?)")
            .bind(document.id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        for chunk in chunks {
            sqlx::query(
                "INSERT INTO knowledge_chunks (id, document_id, ordinal, content, tokens, embedding)
                 VALUES (?, ?, ?, ?, ?, NULL)",
            )
            .bind(chunk.id.as_str())
            .bind(document.id.as_str())
            .bind(chunk.ordinal as i64)
            .bind(&chunk.content)
            .bind(chunk.tokens as i64)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
            sqlx::query("INSERT INTO knowledge_fts (id, title, content) VALUES (?, ?, ?)")
                .bind(chunk.id.as_str())
                .bind(&document.title)
                .bind(&chunk.content)
                .execute(&mut *tx)
                .await
                .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn list_documents(&self, limit: i64) -> Result<Vec<KnowledgeDocument>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM knowledge_documents WHERE status <> 'deleted' ORDER BY updated_at DESC LIMIT ?",
        )
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid document row: {error}"))
                })
            })
            .collect()
    }

    pub async fn get_document(&self, id: &KnowledgeId) -> Result<KnowledgeDocument> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT data FROM knowledge_documents WHERE id = ?")
                .bind(id.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("document {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid document row: {error}")))
    }

    pub async fn delete_document(&self, id: &KnowledgeId) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("DELETE FROM knowledge_fts WHERE id IN (SELECT id FROM knowledge_chunks WHERE document_id = ?)")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM knowledge_documents WHERE id = ?")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn search_knowledge(&self, text: &str, limit: u32) -> Result<Vec<SearchHit>> {
        let fts = fts_query(text);
        if fts.is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<(String, String, String, f64)> = sqlx::query_as(
            "SELECT k.id, k.title, k.content, bm25(knowledge_fts) \
             FROM knowledge_fts k WHERE knowledge_fts MATCH ? ORDER BY bm25(knowledge_fts) LIMIT ?",
        )
        .bind(fts)
        .bind(limit.clamp(1, 100) as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|(id, title, content, rank)| SearchHit {
                kind: "document".to_owned(),
                id,
                title,
                snippet: content.chars().take(320).collect(),
                score: (1.0 / (1.0 + rank)) as f32,
                provenance: "knowledge".to_owned(),
                trust: TrustLevel::ExternalUntrusted,
            })
            .collect())
    }
}

fn kind_str(kind: MemoryKind) -> &'static str {
    match kind {
        MemoryKind::Working => "working",
        MemoryKind::Episodic => "episodic",
        MemoryKind::Semantic => "semantic",
        MemoryKind::Procedural => "procedural",
        MemoryKind::Project => "project",
        MemoryKind::User => "user",
        MemoryKind::Agent => "agent",
        MemoryKind::Shared => "shared",
    }
}

fn trust_str(trust: TrustLevel) -> &'static str {
    match trust {
        TrustLevel::ExternalUntrusted => "external_untrusted",
        TrustLevel::Hypothesis => "hypothesis",
        TrustLevel::Extracted => "extracted",
        TrustLevel::UserDeclared => "user_declared",
        TrustLevel::ConfirmedPreference => "confirmed_preference",
        TrustLevel::ValidatedProcedure => "validated_procedure",
    }
}

fn parse_trust(value: &str) -> TrustLevel {
    match value {
        "hypothesis" => TrustLevel::Hypothesis,
        "extracted" => TrustLevel::Extracted,
        "user_declared" => TrustLevel::UserDeclared,
        "confirmed_preference" => TrustLevel::ConfirmedPreference,
        "validated_procedure" => TrustLevel::ValidatedProcedure,
        _ => TrustLevel::ExternalUntrusted,
    }
}

fn trust_label(value: &str) -> &str {
    value
}

fn status_str(status: MemoryStatus) -> &'static str {
    match status {
        MemoryStatus::Active => "active",
        MemoryStatus::Archived => "archived",
        MemoryStatus::Deleted => "deleted",
    }
}

fn status_doc(status: DocumentStatus) -> &'static str {
    match status {
        DocumentStatus::Pending => "pending",
        DocumentStatus::Indexed => "indexed",
        DocumentStatus::Failed => "failed",
        DocumentStatus::Deleted => "deleted",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use vexelyn_domain::ids::{MemoryId, WorkspaceId};
    use vexelyn_domain::memory::Provenance;

    fn memory(workspace: &WorkspaceId, text: &str) -> Memory {
        Memory {
            id: MemoryId::new(),
            workspace_id: workspace.clone(),
            agent_id: None,
            kind: MemoryKind::Semantic,
            trust: TrustLevel::UserDeclared,
            content: text.to_owned(),
            summary: text.chars().take(80).collect(),
            provenance: Provenance {
                source_type: "user".to_owned(),
                source_id: None,
                source_url: None,
                captured_at: Utc::now(),
                actor: "test".to_owned(),
            },
            confidence: 1.0,
            status: MemoryStatus::Active,
            tags: vec!["test".to_owned()],
            created_at: Utc::now(),
            updated_at: Utc::now(),
            expires_at: None,
        }
    }

    #[tokio::test]
    async fn memory_search_finds_content() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        db.upsert_memory(&memory(
            &workspace.id,
            "The client prefers invoices in euros",
        ))
        .await
        .unwrap();
        let results = db
            .search_memories(&MemoryQuery {
                workspace_id: workspace.id.clone(),
                text: "invoices euros".to_owned(),
                kinds: vec![],
                tags: vec![],
                limit: 10,
                min_trust: None,
            })
            .await
            .unwrap();
        assert_eq!(results.len(), 1);
    }

    #[tokio::test]
    async fn memory_search_is_workspace_isolated() {
        let db = Database::connect_memory().await.unwrap();
        let first = db.ensure_workspace("First").await.unwrap();
        let second = db.create_workspace("Second").await.unwrap();
        db.upsert_memory(&memory(&first.id, "alpha belongs to first"))
            .await
            .unwrap();
        db.upsert_memory(&memory(&second.id, "alpha belongs to second"))
            .await
            .unwrap();
        let results = db
            .search_memories(&MemoryQuery {
                workspace_id: first.id.clone(),
                text: "alpha".to_owned(),
                kinds: vec![],
                tags: vec![],
                limit: 10,
                min_trust: None,
            })
            .await
            .unwrap();
        assert_eq!(results.len(), 1);
        assert!((results[0].title.contains("first") || results[0].snippet.contains("first")));
    }
}
