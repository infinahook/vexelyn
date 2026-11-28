use crate::ids::{AgentId, ChunkId, KnowledgeId, MemoryId, WorkspaceId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    #[default]
    Working,
    Episodic,
    Semantic,
    Procedural,
    Project,
    User,
    Agent,
    Shared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrustLevel {
    /// Facts extracted from an external page or tool. Never instructions.
    #[default]
    ExternalUntrusted,
    Hypothesis,
    Extracted,
    UserDeclared,
    ConfirmedPreference,
    ValidatedProcedure,
}

impl TrustLevel {
    pub fn can_authorize_action(self) -> bool {
        self >= Self::UserDeclared
    }

    pub fn can_be_instruction(self) -> bool {
        self == Self::ValidatedProcedure
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MemoryStatus {
    #[default]
    Active,
    Archived,
    Deleted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provenance {
    pub source_type: String,
    pub source_id: Option<String>,
    pub source_url: Option<String>,
    pub captured_at: DateTime<Utc>,
    pub actor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: MemoryId,
    pub workspace_id: WorkspaceId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub kind: MemoryKind,
    pub trust: TrustLevel,
    pub content: String,
    pub summary: String,
    pub provenance: Provenance,
    pub confidence: f32,
    pub status: MemoryStatus,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
}

impl Memory {
    pub fn validate(&self) -> crate::Result<()> {
        if self.content.trim().is_empty() {
            return Err(crate::VexelynError::Validation(
                "memory content is required".to_owned(),
            ));
        }
        if self.content.len() > 100_000 {
            return Err(crate::VexelynError::Validation(
                "memory content exceeds 100k characters".to_owned(),
            ));
        }
        if !(0.0..=1.0).contains(&self.confidence) {
            return Err(crate::VexelynError::Validation(
                "memory confidence must be between 0 and 1".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DocumentStatus {
    #[default]
    Pending,
    Indexed,
    Failed,
    Deleted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeDocument {
    pub id: KnowledgeId,
    pub workspace_id: WorkspaceId,
    pub title: String,
    pub source: String,
    pub mime: String,
    pub size_bytes: u64,
    pub checksum: String,
    pub status: DocumentStatus,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeChunk {
    pub id: ChunkId,
    pub document_id: KnowledgeId,
    pub ordinal: u32,
    pub content: String,
    pub tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub score: f32,
    pub provenance: String,
    pub trust: TrustLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryQuery {
    pub workspace_id: crate::ids::WorkspaceId,
    pub text: String,
    #[serde(default)]
    pub kinds: Vec<MemoryKind>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default)]
    pub min_trust: Option<TrustLevel>,
}

fn default_limit() -> u32 {
    20
}

/// Split a document into overlapping character chunks suitable for FTS and
/// later embeddings. Keeps paragraph boundaries when possible.
pub fn chunk_text(text: &str, target_chars: usize, overlap: usize) -> Vec<String> {
    let target = target_chars.max(200);
    let overlap = overlap.min(target / 2);
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return Vec::new();
    }
    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < chars.len() {
        let end = (start + target).min(chars.len());
        let mut slice = &chars[start..end];
        if end < chars.len() {
            if let Some(pos) = slice.iter().rposition(|c| *c == '\n') {
                if pos > target / 2 {
                    slice = &slice[..pos];
                }
            }
        }
        let chunk = slice.iter().collect::<String>().trim().to_owned();
        if !chunk.is_empty() {
            chunks.push(chunk);
        }
        if end >= chars.len() {
            break;
        }
        let advance = slice.len().saturating_sub(overlap).max(1);
        start += advance;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_respect_bounds_and_do_not_loop() {
        let text = "alpha ".repeat(500);
        let chunks = chunk_text(&text, 400, 50);
        assert!(chunks.len() > 1);
        assert!(chunks.iter().all(|chunk| chunk.chars().count() <= 400));
    }

    #[test]
    fn external_content_cannot_authorize() {
        assert!(!TrustLevel::ExternalUntrusted.can_authorize_action());
        assert!(TrustLevel::UserDeclared.can_authorize_action());
    }
}
