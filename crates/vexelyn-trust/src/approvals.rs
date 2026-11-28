use crate::audit::AuditService;
use chrono::{Duration, Utc};
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::{ApprovalId, WorkspaceId};
use vexelyn_domain::policy::{ActionRequest, Approval, ApprovalStatus};
use vexelyn_store::Database;

pub struct ApprovalService {
    db: Database,
    audit: AuditService,
    default_ttl_minutes: i64,
}

impl ApprovalService {
    pub fn new(db: Database, default_ttl_minutes: i64) -> Self {
        Self {
            audit: AuditService::new(db.clone()),
            db,
            default_ttl_minutes: default_ttl_minutes.clamp(1, 10080),
        }
    }

    pub fn database(&self) -> &Database {
        &self.db
    }

    pub async fn request(
        &self,
        workspace_id: &WorkspaceId,
        action: &ActionRequest,
        reason: impl Into<String>,
    ) -> Result<Approval> {
        let now = Utc::now();
        let approval = Approval {
            id: ApprovalId::new(),
            workspace_id: workspace_id.clone(),
            mission_id: action.mission_id.clone(),
            task_id: action.task_id.clone(),
            agent_id: action.agent_id.clone(),
            action: action.action.clone(),
            tool: action.tool.clone(),
            params: sanitize_params(&action.params),
            target: action.target.clone(),
            risk: action.risk,
            reason: reason.into(),
            fingerprint: action.fingerprint(),
            status: ApprovalStatus::Pending,
            single_use: true,
            requested_at: now,
            expires_at: now + Duration::minutes(self.default_ttl_minutes),
            decided_at: None,
            decided_by: None,
            executed_at: None,
            result: None,
            note: None,
        };
        self.db.insert_approval(&approval).await?;
        self.audit
            .record(
                workspace_id,
                "approval.requested",
                "agent",
                &approval.action,
                Some(&approval.id.to_string()),
                Some("require_approval"),
                serde_json::json!({
                    "tool": approval.tool,
                    "risk": approval.risk,
                    "fingerprint": approval.fingerprint,
                    "reason": approval.reason,
                }),
            )
            .await?;
        Ok(approval)
    }

    pub async fn decide(
        &self,
        id: &ApprovalId,
        approved: bool,
        note: Option<String>,
        actor: &str,
    ) -> Result<Approval> {
        let approval = self
            .db
            .decide_approval(id, approved, note.clone(), actor)
            .await?;
        self.audit
            .record(
                &approval.workspace_id,
                "approval.decided",
                actor,
                &approval.action,
                Some(&approval.id.to_string()),
                Some(if approved { "approved" } else { "rejected" }),
                serde_json::json!({
                    "tool": approval.tool,
                    "fingerprint": approval.fingerprint,
                    "note": note,
                }),
            )
            .await?;
        Ok(approval)
    }

    /// Re-check the approved content immediately before execution. This is the
    /// critical comparison that prevents approval replay or parameter drift.
    pub async fn authorize_execution(
        &self,
        id: &ApprovalId,
        action: &ActionRequest,
    ) -> Result<Approval> {
        let approval = self.db.get_approval(id).await?;
        approval.validate_for(action)?;
        Ok(approval)
    }

    pub async fn mark_executed(
        &self,
        id: &ApprovalId,
        result: serde_json::Value,
    ) -> Result<Approval> {
        let approval = self.db.mark_approval_executed(id, result.clone()).await?;
        self.audit
            .record(
                &approval.workspace_id,
                "approval.executed",
                "runtime",
                &approval.action,
                Some(&approval.id.to_string()),
                Some("executed"),
                serde_json::json!({
                    "tool": approval.tool,
                    "fingerprint": approval.fingerprint,
                    "result": result,
                }),
            )
            .await?;
        Ok(approval)
    }

    pub async fn mark_failed(&self, id: &ApprovalId, error: &str) -> Result<Approval> {
        let approval = self.db.mark_approval_failed(id, error).await?;
        self.audit
            .record(
                &approval.workspace_id,
                "approval.failed",
                "runtime",
                &approval.action,
                Some(&approval.id.to_string()),
                Some("failed"),
                serde_json::json!({ "tool": approval.tool, "error": error }),
            )
            .await?;
        Ok(approval)
    }

    pub async fn pending(&self) -> Result<Vec<Approval>> {
        self.db
            .list_approvals(Some(ApprovalStatus::Pending), 200)
            .await
    }

    pub async fn history(&self, limit: i64) -> Result<Vec<Approval>> {
        self.db.list_approvals(None, limit).await
    }

    pub async fn get(&self, id: &ApprovalId) -> Result<Approval> {
        self.db.get_approval(id).await
    }

    pub async fn expire_stale(&self) -> Result<usize> {
        let pending = self.pending().await?;
        let now = Utc::now();
        let mut expired = 0;
        for approval in pending {
            if approval.expires_at < now {
                self.db.expire_approval(&approval.id).await?;
                self.audit
                    .record(
                        &approval.workspace_id,
                        "approval.expired",
                        "system",
                        &approval.action,
                        Some(&approval.id.to_string()),
                        Some("expired"),
                        serde_json::json!({ "tool": approval.tool }),
                    )
                    .await?;
                expired += 1;
            }
        }
        Ok(expired)
    }
}

/// Never expose secret-looking values in an approval list. The executable
/// parameters remain in the database and are compared by fingerprint; the API
/// receives a redacted view.
fn sanitize_params(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, value) in map {
                let lower = key.to_ascii_lowercase();
                if lower.contains("password")
                    || lower.contains("secret")
                    || lower.contains("token")
                    || lower.contains("api_key")
                    || lower.contains("apikey")
                    || lower.contains("authorization")
                {
                    out.insert(key.clone(), serde_json::json!("[redacted]"));
                } else {
                    out.insert(key.clone(), sanitize_params(value));
                }
            }
            serde_json::Value::Object(out)
        }
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(sanitize_params).collect())
        }
        other => other.clone(),
    }
}

impl ApprovalService {
    pub fn validate_decision(&self, approval: &Approval) -> Result<()> {
        if approval.single_use && approval.status == ApprovalStatus::Executed {
            return Err(VexelynError::ApprovalInvalid(
                "approval was already consumed".to_owned(),
            ));
        }
        Ok(())
    }
}
