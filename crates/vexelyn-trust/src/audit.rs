use vexelyn_domain::error::Result;
use vexelyn_domain::ids::WorkspaceId;
use vexelyn_store::Database;
use vexelyn_store::models::{AuditRecord, AuditVerification, NewAuditEvent};

#[derive(Clone)]
pub struct AuditService {
    db: Database,
}

impl AuditService {
    pub fn new(db: Database) -> Self {
        Self { db }
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn record(
        &self,
        workspace_id: &WorkspaceId,
        event_type: &str,
        actor: &str,
        action: &str,
        resource: Option<&str>,
        decision: Option<&str>,
        data: serde_json::Value,
    ) -> Result<AuditRecord> {
        self.db
            .append_audit(NewAuditEvent {
                workspace_id: workspace_id.clone(),
                event_type: event_type.to_owned(),
                actor: actor.to_owned(),
                action: action.to_owned(),
                resource: resource.map(str::to_owned),
                decision: decision.map(str::to_owned),
                data,
            })
            .await
    }

    pub async fn list(&self, limit: i64) -> Result<Vec<AuditRecord>> {
        self.db.list_audit(limit).await
    }

    pub async fn verify(&self) -> Result<AuditVerification> {
        self.db.verify_audit().await
    }
}
