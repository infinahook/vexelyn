#![allow(clippy::type_complexity, clippy::too_many_arguments)]

//! SYNTARA persistence layer.

pub mod agents;
pub mod db;
pub mod knowledge;
pub mod missions;
pub mod models;
pub mod ops;
pub mod trust;
pub mod workflows;

#[derive(Debug, Clone, serde::Serialize)]
pub struct AttachmentRecord {
    pub id: String,
    pub workspace_id: String,
    pub conversation_id: String,
    pub message_id: Option<String>,
    pub original_name: String,
    pub media_type: String,
    pub size: i64,
    pub sha256: String,
    pub storage_name: String,
    pub extracted_text: Option<String>,
    pub extraction_status: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BranchRecord {
    pub id: String,
    pub conversation_id: String,
    pub parent_branch_id: Option<String>,
    pub fork_message_id: Option<String>,
    pub archived: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

pub use db::Database;
pub use models::*;
pub use syntara_domain::agent::ModelProfile;
