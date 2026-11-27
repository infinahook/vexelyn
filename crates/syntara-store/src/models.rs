use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use syntara_domain::ids::{AuditId, VaultItemId, WorkspaceId};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DashboardCounts {
    pub agents: i64,
    pub agents_busy: i64,
    pub missions_active: i64,
    pub missions_completed: i64,
    pub workflows_active: i64,
    pub approvals_pending: i64,
    pub executions_recent: i64,
    pub errors_recent: i64,
    pub notifications_unread: i64,
    pub memories: i64,
    pub documents: i64,
    pub tokens_input: i64,
    pub tokens_output: i64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultRecord {
    pub id: VaultItemId,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub kind: String,
    pub ciphertext: Vec<u8>,
    pub nonce: Vec<u8>,
    pub salt: Vec<u8>,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    pub sequence: i64,
    pub id: AuditId,
    pub workspace_id: WorkspaceId,
    pub event_type: String,
    pub actor: String,
    pub action: String,
    pub resource: Option<String>,
    pub decision: Option<String>,
    pub prev_hash: String,
    pub hash: String,
    pub data: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAuditEvent {
    pub workspace_id: WorkspaceId,
    pub event_type: String,
    pub actor: String,
    pub action: String,
    pub resource: Option<String>,
    pub decision: Option<String>,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UsageSummary {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
    pub requests: i64,
    pub by_model: Vec<UsageByModel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageByModel {
    pub provider: String,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
    pub requests: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageRecord {
    pub workspace_id: WorkspaceId,
    pub mission_id: Option<String>,
    pub provider_id: Option<String>,
    pub model: String,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSnapshot {
    pub cpu_percent: f64,
    pub memory_used_mb: i64,
    pub memory_total_mb: i64,
    pub disk_used_gb: f64,
    pub disk_total_gb: f64,
    pub sessions: i64,
    pub data: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditVerification {
    pub valid: bool,
    pub checked: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broken_at: Option<i64>,
    pub message: String,
}
