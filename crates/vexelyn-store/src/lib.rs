#![allow(clippy::type_complexity, clippy::too_many_arguments)]

//! VEXELYN persistence layer.

pub mod agents;
pub mod apps;
pub mod db;
pub mod intelligence;
pub mod knowledge;
pub mod missions;
pub mod models;
pub mod ops;
pub mod security;
pub mod ssh;
pub mod terminal;
pub mod trust;
pub mod websocket;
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

#[derive(Debug, Clone, serde::Serialize)]
pub struct CapabilityVerification {
    pub verified: bool,
    pub verified_at: Option<String>,
    pub source: Option<String>,
    pub error: Option<String>,
    pub version: Option<String>,
    pub fingerprint: Option<String>,
    pub expires_at: Option<String>,
    pub verification_type: Option<String>,
}

pub use apps::{AppAccount, AppDraft, AppEvent, AppRecord};
pub use db::Database;
pub use intelligence::{
    MissionGoalFile, MissionRepairFile, MissionVerificationFile, PlanVersionFile,
};
pub use models::*;
pub use security::{AdvisoryRecord, SecurityScanRecord};
pub use ssh::{SshExecutionRecord, SshHostRecord};
pub use terminal::{TerminalCommandFile, TerminalSessionFile};
pub use vexelyn_domain::agent::ModelProfile;
pub use websocket::WsSessionRecord;
