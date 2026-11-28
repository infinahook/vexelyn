use crate::ids::{AgentId, ApprovalId, MissionId, PolicyId, TaskId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Risk is ordered: a policy can match everything at or above a level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    #[default]
    Information,
    Read,
    Write,
    Modify,
    Delete,
    Execute,
    ExternalCommunication,
    Publish,
    Financial,
    Secrets,
    SystemControl,
}

impl RiskLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Information => "information",
            Self::Read => "read",
            Self::Write => "write",
            Self::Modify => "modify",
            Self::Delete => "delete",
            Self::Execute => "execute",
            Self::ExternalCommunication => "external_communication",
            Self::Publish => "publish",
            Self::Financial => "financial",
            Self::Secrets => "secrets",
            Self::SystemControl => "system_control",
        }
    }

    /// The minimum risk that always needs a human decision under the balanced
    /// profile. Individual policies can be stricter.
    pub fn requires_human_by_default(self) -> bool {
        self >= Self::ExternalCommunication
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "information" => Self::Information,
            "read" => Self::Read,
            "write" => Self::Write,
            "modify" => Self::Modify,
            "delete" => Self::Delete,
            "execute" => Self::Execute,
            "external_communication" => Self::ExternalCommunication,
            "publish" => Self::Publish,
            "financial" => Self::Financial,
            "secrets" => Self::Secrets,
            "system_control" => Self::SystemControl,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRequest {
    pub action: String,
    pub tool: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mission_id: Option<MissionId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<TaskId>,
    pub params: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub risk: RiskLevel,
    #[serde(default)]
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub context: serde_json::Value,
}

impl ActionRequest {
    /// Canonical JSON used for approval fingerprints. Key order is normalized
    /// by `serde_json` map ordering, and the action identity is included.
    pub fn canonical(&self) -> serde_json::Value {
        serde_json::json!({
            "action": self.action,
            "tool": self.tool,
            "agent_id": self.agent_id,
            "mission_id": self.mission_id,
            "task_id": self.task_id,
            "target": self.target,
            "params": self.params,
            "risk": self.risk,
        })
    }

    pub fn fingerprint(&self) -> String {
        crate::policy::sha256_hex(self.canonical().to_string().as_bytes())
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum PolicyDecision {
    Allow,
    Deny { reason: String },
    RequireApproval { reason: String, risk: RiskLevel },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PolicyEffect {
    Allow,
    Deny,
    #[default]
    RequireApproval,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyRule {
    pub id: PolicyId,
    pub workspace_id: crate::ids::WorkspaceId,
    pub name: String,
    pub description: String,
    pub priority: i32,
    pub enabled: bool,
    pub effect: PolicyEffect,
    pub risk_at_or_above: RiskLevel,
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub agents: Vec<String>,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub conditions: serde_json::Value,
    pub builtin: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl PolicyRule {
    pub fn matches(&self, action: &ActionRequest) -> bool {
        if !self.enabled {
            return false;
        }
        if self.expires_at.is_some_and(|exp| exp < Utc::now()) {
            return false;
        }
        if action.risk < self.risk_at_or_above {
            return false;
        }
        if !self.tools.is_empty() && !self.tools.iter().any(|tool| tool == &action.tool) {
            return false;
        }
        if !self.agents.is_empty() {
            let Some(agent) = action.agent_id.as_ref() else {
                return false;
            };
            if !self.agents.iter().any(|id| id == agent.as_str()) {
                return false;
            }
        }
        if !self.targets.is_empty() {
            let Some(target) = action.target.as_ref() else {
                return false;
            };
            if !self.targets.iter().any(|value| target.starts_with(value)) {
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalStatus {
    #[default]
    Pending,
    Approved,
    Rejected,
    Expired,
    Cancelled,
    Revoked,
    Executed,
    Failed,
}

impl ApprovalStatus {
    pub fn is_open(self) -> bool {
        self == Self::Pending
    }

    pub fn can_execute(self) -> bool {
        self == Self::Approved
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Approval {
    pub id: ApprovalId,
    pub workspace_id: crate::ids::WorkspaceId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mission_id: Option<MissionId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<TaskId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub action: String,
    pub tool: String,
    pub params: serde_json::Value,
    pub target: Option<String>,
    pub risk: RiskLevel,
    pub reason: String,
    /// SHA-256 of the canonical action. The executor recomputes it.
    pub fingerprint: String,
    pub status: ApprovalStatus,
    pub single_use: bool,
    pub requested_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executed_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Approval {
    pub fn validate_for(&self, action: &ActionRequest) -> crate::Result<()> {
        if !self.status.can_execute() {
            return Err(crate::SyntaraError::ApprovalInvalid(format!(
                "approval status is {:?}",
                self.status
            )));
        }
        if self.expires_at < Utc::now() {
            return Err(crate::SyntaraError::ApprovalInvalid(
                "approval has expired".to_owned(),
            ));
        }
        let expected = action.fingerprint();
        if self.fingerprint != expected {
            return Err(crate::SyntaraError::ApprovalInvalid(
                "action changed after approval".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::WorkspaceId;
    use chrono::Duration;

    fn action() -> ActionRequest {
        ActionRequest {
            action: "send_email".to_owned(),
            tool: "gmail.send".to_owned(),
            agent_id: None,
            mission_id: None,
            task_id: None,
            params: serde_json::json!({"to": "a@example.com", "body": "hello"}),
            target: Some("gmail".to_owned()),
            risk: RiskLevel::ExternalCommunication,
            idempotency_key: None,
            context: serde_json::Value::Null,
        }
    }

    #[test]
    fn fingerprint_changes_when_params_change() {
        let a = action();
        let mut b = action();
        b.params = serde_json::json!({"to": "b@example.com", "body": "hello"});
        assert_ne!(a.fingerprint(), b.fingerprint());
    }

    fn approval_for(action: &ActionRequest) -> Approval {
        let now = Utc::now();
        Approval {
            id: ApprovalId::new(),
            workspace_id: WorkspaceId::new(),
            mission_id: None,
            task_id: None,
            agent_id: None,
            action: action.action.clone(),
            tool: action.tool.clone(),
            params: action.params.clone(),
            target: action.target.clone(),
            risk: action.risk,
            reason: "test".to_owned(),
            fingerprint: action.fingerprint(),
            status: ApprovalStatus::Approved,
            single_use: true,
            requested_at: now,
            expires_at: now + Duration::minutes(30),
            decided_at: Some(now),
            decided_by: Some("test".to_owned()),
            executed_at: None,
            result: None,
            note: None,
        }
    }

    #[test]
    fn approval_rejects_changed_parameters() {
        let a = action();
        let approval = approval_for(&a);
        let mut changed = a.clone();
        changed.params = serde_json::json!({"to": "other@example.com", "body": "hello"});
        assert!(approval.validate_for(&changed).is_err());
    }

    #[test]
    fn approval_rejects_expired_or_consumed() {
        let a = action();
        let mut expired = approval_for(&a);
        expired.expires_at = Utc::now() - Duration::minutes(1);
        assert!(expired.validate_for(&a).is_err());
        let mut consumed = approval_for(&a);
        consumed.status = ApprovalStatus::Executed;
        assert!(consumed.validate_for(&a).is_err());
    }

    #[test]
    fn risk_is_ordered() {
        assert!(RiskLevel::Financial > RiskLevel::Write);
        assert!(RiskLevel::SystemControl.requires_human_by_default());
        assert!(!RiskLevel::Read.requires_human_by_default());
    }
}
