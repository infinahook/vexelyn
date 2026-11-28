use crate::ids::VaultItemId;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Public metadata of a Vault item. It never contains the secret value.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultItem {
    pub id: VaultItemId,
    pub workspace_id: crate::ids::WorkspaceId,
    pub name: String,
    pub kind: String,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum VaultState {
    #[default]
    Locked,
    Unlocked,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultStatus {
    pub state: VaultState,
    pub items: u64,
    pub auto_lock_minutes: u64,
    pub last_used_at: Option<DateTime<Utc>>,
}
