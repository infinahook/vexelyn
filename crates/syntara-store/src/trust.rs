use crate::db::{Database, db_err, parse_time, time};
use crate::models::{AuditRecord, AuditVerification, NewAuditEvent, VaultRecord};
use chrono::Utc;
use syntara_domain::error::{Result, SyntaraError};
use syntara_domain::ids::{ApprovalId, AuditId, PolicyId, VaultItemId};
use syntara_domain::policy::{Approval, ApprovalStatus, PolicyRule, RiskLevel, sha256_hex};
use syntara_domain::vault::VaultItem;

fn risk_str(risk: RiskLevel) -> &'static str {
    risk.as_str()
}

impl Database {
    pub async fn insert_approval(&self, approval: &Approval) -> Result<()> {
        sqlx::query(
            "INSERT INTO approvals (id, workspace_id, mission_id, task_id, agent_id, status, action, tool, risk, fingerprint, expires_at, data, created_at, decided_at, executed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(approval.id.as_str())
        .bind(approval.workspace_id.as_str())
        .bind(approval.mission_id.as_ref().map(|id| id.as_str()))
        .bind(approval.task_id.as_ref().map(|id| id.as_str()))
        .bind(approval.agent_id.as_ref().map(|id| id.as_str()))
        .bind(status_str(approval.status))
        .bind(&approval.action)
        .bind(&approval.tool)
        .bind(risk_str(approval.risk))
        .bind(&approval.fingerprint)
        .bind(time(approval.expires_at))
        .bind(serde_json::to_string(approval)?)
        .bind(time(approval.requested_at))
        .bind(approval.decided_at.map(time))
        .bind(approval.executed_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_approval(&self, id: &ApprovalId) -> Result<Approval> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM approvals WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| SyntaraError::NotFound(format!("approval {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| SyntaraError::Storage(format!("invalid approval row: {error}")))
    }

    pub async fn list_approvals(
        &self,
        status: Option<ApprovalStatus>,
        limit: i64,
    ) -> Result<Vec<Approval>> {
        let rows: Vec<(String,)> = if let Some(status) = status {
            sqlx::query_as(
                "SELECT data FROM approvals WHERE status = ? ORDER BY created_at DESC LIMIT ?",
            )
            .bind(status_str(status))
            .bind(limit.clamp(1, 500))
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?
        } else {
            sqlx::query_as("SELECT data FROM approvals ORDER BY created_at DESC LIMIT ?")
                .bind(limit.clamp(1, 500))
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?
        };
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    SyntaraError::Storage(format!("invalid approval row: {error}"))
                })
            })
            .collect()
    }

    pub async fn decide_approval(
        &self,
        id: &ApprovalId,
        approved: bool,
        note: Option<String>,
        actor: &str,
    ) -> Result<Approval> {
        let mut approval = self.get_approval(id).await?;
        if !approval.status.is_open() {
            return Err(SyntaraError::ApprovalInvalid(format!(
                "approval is already {:?}",
                approval.status
            )));
        }
        if approval.expires_at < Utc::now() {
            approval.status = ApprovalStatus::Expired;
            self.update_approval(&approval).await?;
            return Err(SyntaraError::ApprovalInvalid(
                "approval has expired".to_owned(),
            ));
        }
        approval.status = if approved {
            ApprovalStatus::Approved
        } else {
            ApprovalStatus::Rejected
        };
        approval.decided_at = Some(Utc::now());
        approval.decided_by = Some(actor.to_owned());
        approval.note = note;
        self.update_approval(&approval).await?;
        Ok(approval)
    }

    pub async fn mark_approval_executed(
        &self,
        id: &ApprovalId,
        result: serde_json::Value,
    ) -> Result<Approval> {
        let mut approval = self.get_approval(id).await?;
        approval.status = ApprovalStatus::Executed;
        approval.executed_at = Some(Utc::now());
        approval.result = Some(result);
        self.update_approval(&approval).await?;
        Ok(approval)
    }

    pub async fn expire_approval(&self, id: &ApprovalId) -> Result<()> {
        let mut approval = self.get_approval(id).await?;
        if approval.status.is_open() {
            approval.status = ApprovalStatus::Expired;
            self.update_approval(&approval).await?;
        }
        Ok(())
    }

    pub async fn mark_approval_failed(&self, id: &ApprovalId, error: &str) -> Result<Approval> {
        let mut approval = self.get_approval(id).await?;
        approval.status = ApprovalStatus::Failed;
        approval.executed_at = Some(Utc::now());
        approval.result = Some(serde_json::json!({ "error": error }));
        self.update_approval(&approval).await?;
        Ok(approval)
    }

    async fn update_approval(&self, approval: &Approval) -> Result<()> {
        sqlx::query(
            "UPDATE approvals SET status = ?, data = ?, decided_at = ?, executed_at = ? WHERE id = ?",
        )
        .bind(status_str(approval.status))
        .bind(serde_json::to_string(approval)?)
        .bind(approval.decided_at.map(time))
        .bind(approval.executed_at.map(time))
        .bind(approval.id.as_str())
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn upsert_policy(&self, policy: &PolicyRule) -> Result<()> {
        sqlx::query(
            "INSERT INTO policies (id, workspace_id, name, priority, enabled, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               priority = excluded.priority,
               enabled = excluded.enabled,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(policy.id.as_str())
        .bind(policy.workspace_id.as_str())
        .bind(&policy.name)
        .bind(policy.priority)
        .bind(policy.enabled as i64)
        .bind(serde_json::to_string(policy)?)
        .bind(time(policy.created_at))
        .bind(time(policy.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_policies(&self) -> Result<Vec<PolicyRule>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM policies ORDER BY priority DESC, created_at ASC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| SyntaraError::Storage(format!("invalid policy row: {error}")))
            })
            .collect()
    }

    pub async fn delete_policy(&self, id: &PolicyId) -> Result<()> {
        sqlx::query("DELETE FROM policies WHERE id = ? AND priority < 1000")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn append_audit(&self, event: NewAuditEvent) -> Result<AuditRecord> {
        let mut conn = self.pool.acquire().await.map_err(db_err)?;
        sqlx::query("BEGIN IMMEDIATE")
            .execute(&mut *conn)
            .await
            .map_err(db_err)?;
        let result: Result<AuditRecord> = async {
            let previous: Option<(String,)> =
                sqlx::query_as("SELECT hash FROM audit_events ORDER BY sequence DESC LIMIT 1")
                    .fetch_optional(&mut *conn)
                    .await
                    .map_err(db_err)?;
            let prev_hash = previous.map(|(hash,)| hash).unwrap_or_else(|| "genesis".to_owned());
            let created_at = Utc::now();
            let id = AuditId::new();
            let canonical = serde_json::json!({
                "id": id,
                "workspace_id": event.workspace_id,
                "event_type": event.event_type,
                "actor": event.actor,
                "action": event.action,
                "resource": event.resource,
                "decision": event.decision,
                "data": event.data,
                "created_at": created_at.to_rfc3339(),
                "prev_hash": prev_hash,
            });
            let hash = sha256_hex(canonical.to_string().as_bytes());
            sqlx::query(
                "INSERT INTO audit_events (id, workspace_id, event_type, actor, action, resource, decision, prev_hash, hash, data, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(id.as_str())
            .bind(event.workspace_id.as_str())
            .bind(&event.event_type)
            .bind(&event.actor)
            .bind(&event.action)
            .bind(&event.resource)
            .bind(&event.decision)
            .bind(&prev_hash)
            .bind(&hash)
            .bind(event.data.to_string())
            .bind(time(created_at))
            .execute(&mut *conn)
            .await
            .map_err(db_err)?;
            let sequence: i64 = sqlx::query_scalar("SELECT last_insert_rowid()")
                .fetch_one(&mut *conn)
                .await
                .map_err(db_err)?;
            Ok(AuditRecord {
                sequence,
                id,
                workspace_id: event.workspace_id,
                event_type: event.event_type,
                actor: event.actor,
                action: event.action,
                resource: event.resource,
                decision: event.decision,
                prev_hash,
                hash,
                data: event.data,
                created_at,
            })
        }
        .await;
        match result {
            Ok(record) => {
                sqlx::query("COMMIT")
                    .execute(&mut *conn)
                    .await
                    .map_err(db_err)?;
                Ok(record)
            }
            Err(error) => {
                let _ = sqlx::query("ROLLBACK").execute(&mut *conn).await;
                Err(error)
            }
        }
    }

    pub async fn list_audit(&self, limit: i64) -> Result<Vec<AuditRecord>> {
        let rows: Vec<(i64, String, String, String, String, String, Option<String>, Option<String>, String, String, String, String)> =
            sqlx::query_as(
                "SELECT sequence, id, workspace_id, event_type, actor, action, resource, decision, prev_hash, hash, data, created_at \
                 FROM audit_events ORDER BY sequence DESC LIMIT ?",
            )
            .bind(limit.clamp(1, 1000))
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        rows.into_iter()
            .map(|row| {
                Ok(AuditRecord {
                    sequence: row.0,
                    id: AuditId::from(row.1),
                    workspace_id: syntara_domain::ids::WorkspaceId::from(row.2),
                    event_type: row.3,
                    actor: row.4,
                    action: row.5,
                    resource: row.6,
                    decision: row.7,
                    prev_hash: row.8,
                    hash: row.9,
                    data: serde_json::from_str(&row.10).unwrap_or(serde_json::Value::Null),
                    created_at: parse_time(&row.11)?,
                })
            })
            .collect()
    }

    pub async fn verify_audit(&self) -> Result<AuditVerification> {
        let rows: Vec<(i64, String, String, String, String, String, Option<String>, Option<String>, String, String, String, String)> =
            sqlx::query_as(
                "SELECT sequence, id, workspace_id, event_type, actor, action, resource, decision, prev_hash, hash, data, created_at \
                 FROM audit_events ORDER BY sequence ASC",
            )
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        let mut prev = "genesis".to_owned();
        let count = rows.len();
        for row in rows {
            let sequence = row.0;
            let canonical = serde_json::json!({
                "id": row.1,
                "workspace_id": row.2,
                "event_type": row.3,
                "actor": row.4,
                "action": row.5,
                "resource": row.6,
                "decision": row.7,
                "data": serde_json::from_str::<serde_json::Value>(&row.10).unwrap_or(serde_json::Value::Null),
                "created_at": row.11,
                "prev_hash": row.8,
            });
            let expected = sha256_hex(canonical.to_string().as_bytes());
            if row.8 != prev || row.9 != expected {
                return Ok(AuditVerification {
                    valid: false,
                    checked: count,
                    broken_at: Some(sequence),
                    message: "audit chain verification failed".to_owned(),
                });
            }
            prev = row.9;
        }
        Ok(AuditVerification {
            valid: true,
            checked: count,
            broken_at: None,
            message: "audit chain is valid".to_owned(),
        })
    }

    pub async fn put_vault_item(&self, item: &VaultRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO vault_items (id, workspace_id, name, kind, ciphertext, nonce, salt, data, created_at, updated_at, last_used_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               kind = excluded.kind,
               ciphertext = excluded.ciphertext,
               nonce = excluded.nonce,
               salt = excluded.salt,
               data = excluded.data,
               updated_at = excluded.updated_at,
               last_used_at = excluded.last_used_at",
        )
        .bind(item.id.as_str())
        .bind(item.workspace_id.as_str())
        .bind(&item.name)
        .bind(&item.kind)
        .bind(&item.ciphertext)
        .bind(&item.nonce)
        .bind(&item.salt)
        .bind(item.metadata.to_string())
        .bind(time(item.created_at))
        .bind(time(item.updated_at))
        .bind(item.last_used_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_vault_items(&self) -> Result<Vec<VaultItem>> {
        let rows: Vec<(
            String,
            String,
            String,
            String,
            String,
            String,
            String,
            Option<String>,
        )> = sqlx::query_as(
            "SELECT id, workspace_id, name, kind, data, created_at, updated_at, last_used_at \
                 FROM vault_items ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|row| {
                Ok(VaultItem {
                    id: VaultItemId::from(row.0),
                    workspace_id: syntara_domain::ids::WorkspaceId::from(row.1),
                    name: row.2,
                    kind: row.3,
                    metadata: serde_json::from_str(&row.4).unwrap_or(serde_json::Value::Null),
                    created_at: parse_time(&row.5)?,
                    updated_at: parse_time(&row.6)?,
                    last_used_at: row.7.as_deref().map(parse_time).transpose()?,
                })
            })
            .collect()
    }

    pub async fn get_vault_record(&self, id: &VaultItemId) -> Result<VaultRecord> {
        let row: Option<(String, String, String, String, Vec<u8>, Vec<u8>, Vec<u8>, String, String, String, Option<String>)> =
            sqlx::query_as(
                "SELECT id, workspace_id, name, kind, ciphertext, nonce, salt, data, created_at, updated_at, last_used_at \
                 FROM vault_items WHERE id = ?",
            )
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let row = row.ok_or_else(|| SyntaraError::NotFound(format!("vault item {id}")))?;
        Ok(VaultRecord {
            id: VaultItemId::from(row.0),
            workspace_id: syntara_domain::ids::WorkspaceId::from(row.1),
            name: row.2,
            kind: row.3,
            ciphertext: row.4,
            nonce: row.5,
            salt: row.6,
            metadata: serde_json::from_str(&row.7).unwrap_or(serde_json::Value::Null),
            created_at: parse_time(&row.8)?,
            updated_at: parse_time(&row.9)?,
            last_used_at: row.10.as_deref().map(parse_time).transpose()?,
        })
    }

    pub async fn delete_vault_item(&self, id: &VaultItemId) -> Result<()> {
        sqlx::query("DELETE FROM vault_items WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn touch_vault_item(&self, id: &VaultItemId) -> Result<()> {
        sqlx::query("UPDATE vault_items SET last_used_at = ? WHERE id = ?")
            .bind(time(Utc::now()))
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn log_vault_access(
        &self,
        item_id: Option<&VaultItemId>,
        actor: &str,
        action: &str,
        allowed: bool,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO vault_access_log (item_id, actor, action, allowed, created_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(item_id.map(|id| id.as_str()))
        .bind(actor)
        .bind(action)
        .bind(allowed as i64)
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }
}

fn status_str(status: ApprovalStatus) -> &'static str {
    match status {
        ApprovalStatus::Pending => "pending",
        ApprovalStatus::Approved => "approved",
        ApprovalStatus::Rejected => "rejected",
        ApprovalStatus::Expired => "expired",
        ApprovalStatus::Cancelled => "cancelled",
        ApprovalStatus::Revoked => "revoked",
        ApprovalStatus::Executed => "executed",
        ApprovalStatus::Failed => "failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration;
    use syntara_domain::ids::WorkspaceId;
    use syntara_domain::policy::ActionRequest;

    fn approval(workspace: &WorkspaceId) -> Approval {
        let action = ActionRequest {
            action: "send".to_owned(),
            tool: "http.request".to_owned(),
            agent_id: None,
            mission_id: None,
            task_id: None,
            params: serde_json::json!({"url": "https://example.com"}),
            target: None,
            risk: RiskLevel::ExternalCommunication,
            idempotency_key: None,
            context: serde_json::Value::Null,
        };
        Approval {
            id: ApprovalId::new(),
            workspace_id: workspace.clone(),
            mission_id: None,
            task_id: None,
            agent_id: None,
            action: action.action.clone(),
            tool: action.tool.clone(),
            params: action.params.clone(),
            target: None,
            risk: action.risk,
            reason: "test".to_owned(),
            fingerprint: action.fingerprint(),
            status: ApprovalStatus::Pending,
            single_use: true,
            requested_at: Utc::now(),
            expires_at: Utc::now() + Duration::minutes(10),
            decided_at: None,
            decided_by: None,
            executed_at: None,
            result: None,
            note: None,
        }
    }

    #[tokio::test]
    async fn approval_lifecycle_enforces_one_decision() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let approval = approval(&workspace.id);
        db.insert_approval(&approval).await.unwrap();
        let approved = db
            .decide_approval(&approval.id, true, None, "test")
            .await
            .unwrap();
        assert_eq!(approved.status, ApprovalStatus::Approved);
        assert!(
            db.decide_approval(&approval.id, true, None, "test")
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn audit_chain_detects_tampering() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        for index in 0..3 {
            db.append_audit(NewAuditEvent {
                workspace_id: workspace.id.clone(),
                event_type: "test".to_owned(),
                actor: "test".to_owned(),
                action: format!("action-{index}"),
                resource: None,
                decision: Some("allow".to_owned()),
                data: serde_json::json!({"index": index}),
            })
            .await
            .unwrap();
        }
        assert!(db.verify_audit().await.unwrap().valid);
        sqlx::query("UPDATE audit_events SET data = '{\"tampered\":true}' WHERE sequence = 2")
            .execute(&db.pool)
            .await
            .unwrap();
        assert!(!db.verify_audit().await.unwrap().valid);
    }
}
