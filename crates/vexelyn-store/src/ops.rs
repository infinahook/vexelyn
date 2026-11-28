use crate::db::{Database, db_err, parse_time, time};
use crate::models::{DashboardCounts, ResourceSnapshot, UsageByModel, UsageRecord, UsageSummary};
use chrono::Utc;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::events::{EventEnvelope, EventLevel};
use vexelyn_domain::ids::{EventId, NotificationId, ProviderId, ScheduleId, WorkspaceId};
use vexelyn_domain::notification::Notification;
use vexelyn_domain::provider::{ProviderRecord, ProviderStatus};
use vexelyn_domain::schedule::Schedule;

impl Database {
    pub async fn upsert_provider(&self, provider: &ProviderRecord) -> Result<()> {
        provider.validate()?;
        sqlx::query(
            "INSERT INTO providers (id, workspace_id, name, kind, status, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               status = excluded.status,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(provider.id.as_str())
        .bind(provider.workspace_id.as_str())
        .bind(&provider.name)
        .bind(format!("{:?}", provider.kind).to_lowercase())
        .bind(format!("{:?}", provider.status).to_lowercase())
        .bind(serde_json::to_string(provider)?)
        .bind(time(provider.created_at))
        .bind(time(provider.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_provider(&self, id: &ProviderId) -> Result<ProviderRecord> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM providers WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("provider {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid provider row: {error}")))
    }

    pub async fn list_providers(&self) -> Result<Vec<ProviderRecord>> {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT data FROM providers ORDER BY name ASC")
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid provider row: {error}"))
                })
            })
            .collect()
    }

    pub async fn delete_provider(&self, id: &ProviderId) -> Result<()> {
        sqlx::query("DELETE FROM providers WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn set_provider_status(
        &self,
        id: &ProviderId,
        status: ProviderStatus,
        error: Option<String>,
    ) -> Result<()> {
        let mut provider = self.get_provider(id).await?;
        provider.status = status;
        provider.last_error = error;
        provider.last_checked_at = Some(Utc::now());
        provider.updated_at = Utc::now();
        self.upsert_provider(&provider).await
    }

    pub async fn upsert_schedule(&self, schedule: &Schedule) -> Result<()> {
        schedule.validate()?;
        sqlx::query(
            "INSERT INTO schedules (id, workspace_id, name, kind, enabled, next_run_at, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               enabled = excluded.enabled,
               next_run_at = excluded.next_run_at,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(schedule.id.as_str())
        .bind(schedule.workspace_id.as_str())
        .bind(&schedule.name)
        .bind(format!("{:?}", schedule.kind).to_lowercase())
        .bind(schedule.enabled as i64)
        .bind(schedule.next_run_at.map(time))
        .bind(serde_json::to_string(schedule)?)
        .bind(time(schedule.created_at))
        .bind(time(schedule.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_schedule(&self, id: &ScheduleId) -> Result<Schedule> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM schedules WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("schedule {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid schedule row: {error}")))
    }

    pub async fn list_schedules(&self) -> Result<Vec<Schedule>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM schedules ORDER BY created_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid schedule row: {error}"))
                })
            })
            .collect()
    }

    pub async fn due_schedules(&self, now: chrono::DateTime<Utc>) -> Result<Vec<Schedule>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM schedules WHERE enabled = 1 AND next_run_at IS NOT NULL AND next_run_at <= ? ORDER BY next_run_at ASC LIMIT 50",
        )
        .bind(time(now))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid schedule row: {error}"))
                })
            })
            .collect()
    }

    pub async fn delete_schedule(&self, id: &ScheduleId) -> Result<()> {
        sqlx::query("DELETE FROM schedules WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn insert_notification(&self, notification: &Notification) -> Result<()> {
        sqlx::query(
            "INSERT INTO notifications (id, workspace_id, category, level, read, data, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(notification.id.as_str())
        .bind(notification.workspace_id.as_str())
        .bind(format!("{:?}", notification.category).to_lowercase())
        .bind(format!("{:?}", notification.level).to_lowercase())
        .bind(notification.read as i64)
        .bind(serde_json::to_string(notification)?)
        .bind(time(notification.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_notifications(&self, limit: i64) -> Result<Vec<Notification>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM notifications ORDER BY created_at DESC LIMIT ?")
                .bind(limit.clamp(1, 500))
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid notification row: {error}"))
                })
            })
            .collect()
    }

    pub async fn mark_notification_read(&self, id: &NotificationId) -> Result<()> {
        let mut notification = self.get_notification(id).await?;
        notification.read = true;
        sqlx::query("UPDATE notifications SET read = 1, data = ? WHERE id = ?")
            .bind(serde_json::to_string(&notification)?)
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_notification(&self, id: &NotificationId) -> Result<Notification> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM notifications WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("notification {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid notification row: {error}")))
    }

    pub async fn append_event(&self, event: &EventEnvelope) -> Result<EventEnvelope> {
        sqlx::query(
            "INSERT INTO events (id, workspace_id, mission_id, task_id, agent_id, kind, level, correlation_id, data, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(event.id.as_str())
        .bind(event.workspace_id.as_str())
        .bind(event.mission_id.as_ref().map(|id| id.as_str()))
        .bind(event.task_id.as_ref().map(|id| id.as_str()))
        .bind(event.agent_id.as_ref().map(|id| id.as_str()))
        .bind(&event.kind)
        .bind(level_str(event.level))
        .bind(&event.correlation_id)
        .bind(event.payload.to_string())
        .bind(time(event.timestamp))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        let sequence: i64 = sqlx::query_scalar("SELECT last_insert_rowid()")
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;
        let mut stored = event.clone();
        stored.sequence = sequence as u64;
        Ok(stored)
    }

    pub async fn list_events_since(&self, sequence: u64, limit: i64) -> Result<Vec<EventEnvelope>> {
        let rows: Vec<(i64, String, String, Option<String>, Option<String>, Option<String>, String, String, String, String)> =
            sqlx::query_as(
                "SELECT sequence, id, workspace_id, mission_id, task_id, agent_id, kind, level, correlation_id, created_at FROM events \
                 WHERE sequence > ? ORDER BY sequence ASC LIMIT ?",
            )
            .bind(sequence as i64)
            .bind(limit.clamp(1, 1000))
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        let mut events = Vec::new();
        for row in rows {
            let payload: Option<(String,)> =
                sqlx::query_as("SELECT data FROM events WHERE sequence = ?")
                    .bind(row.0)
                    .fetch_optional(&self.pool)
                    .await
                    .map_err(db_err)?;
            events.push(EventEnvelope {
                id: EventId::from(row.1),
                sequence: row.0 as u64,
                timestamp: parse_time(&row.9)?,
                workspace_id: WorkspaceId::from(row.2),
                mission_id: row.3.map(vexelyn_domain::ids::MissionId::from),
                task_id: row.4.map(vexelyn_domain::ids::TaskId::from),
                agent_id: row.5.map(vexelyn_domain::ids::AgentId::from),
                kind: row.6,
                level: parse_level(&row.7),
                correlation_id: row.8,
                payload: payload
                    .and_then(|(data,)| serde_json::from_str(&data).ok())
                    .unwrap_or(serde_json::Value::Null),
            });
        }
        Ok(events)
    }

    pub async fn recent_events(&self, limit: i64) -> Result<Vec<EventEnvelope>> {
        let max: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(sequence), 0) FROM events")
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;
        self.list_events_since((max - limit.clamp(1, 1000)).max(0) as u64, limit)
            .await
    }

    pub async fn upsert_team(&self, team: &vexelyn_domain::agent::AgentTeam) -> Result<()> {
        sqlx::query(
            "INSERT INTO agent_teams (id, workspace_id, name, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(team.id.as_str())
        .bind(team.workspace_id.as_str())
        .bind(&team.name)
        .bind(serde_json::to_string(team)?)
        .bind(time(team.created_at))
        .bind(time(team.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_teams(&self) -> Result<Vec<vexelyn_domain::agent::AgentTeam>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM agent_teams ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| VexelynError::Storage(format!("invalid team row: {error}")))
            })
            .collect()
    }

    pub async fn get_team(
        &self,
        id: &vexelyn_domain::ids::TeamId,
    ) -> Result<vexelyn_domain::agent::AgentTeam> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM agent_teams WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("team {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid team row: {error}")))
    }

    pub async fn delete_team(&self, id: &vexelyn_domain::ids::TeamId) -> Result<()> {
        sqlx::query("DELETE FROM agent_teams WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn create_conversation(
        &self,
        conversation: &vexelyn_domain::conversation::Conversation,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO conversations (id, workspace_id, agent_id, title, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(conversation.id.as_str())
        .bind(conversation.workspace_id.as_str())
        .bind(conversation.agent_id.as_str())
        .bind(&conversation.title)
        .bind(serde_json::to_string(conversation)?)
        .bind(time(conversation.created_at))
        .bind(time(conversation.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_conversation(
        &self,
        id: &vexelyn_domain::ids::ConversationId,
    ) -> Result<vexelyn_domain::conversation::Conversation> {
        let row: Option<(String, Option<String>)> =
            sqlx::query_as("SELECT data, active_branch_id FROM conversations WHERE id = ?")
                .bind(id.as_str())
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;
        let (data, active_branch_id) =
            row.ok_or_else(|| VexelynError::NotFound(format!("conversation {id}")))?;
        let mut conversation: vexelyn_domain::conversation::Conversation =
            serde_json::from_str(&data).map_err(|error| {
                VexelynError::Storage(format!("invalid conversation row: {error}"))
            })?;
        if active_branch_id.is_some() {
            conversation.active_branch_id = active_branch_id;
        }
        Ok(conversation)
    }

    pub async fn list_conversations(
        &self,
    ) -> Result<Vec<vexelyn_domain::conversation::Conversation>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM conversations ORDER BY updated_at DESC LIMIT 200")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid conversation row: {error}"))
                })
            })
            .collect()
    }

    pub async fn update_conversation(
        &self,
        conversation: &vexelyn_domain::conversation::Conversation,
    ) -> Result<()> {
        sqlx::query("UPDATE conversations SET title = ?, data = ?, updated_at = ? WHERE id = ?")
            .bind(&conversation.title)
            .bind(serde_json::to_string(conversation)?)
            .bind(time(conversation.updated_at))
            .bind(conversation.id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn save_attachment(&self, attachment: &crate::AttachmentRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO attachments (id, workspace_id, conversation_id, message_id, original_name,
             media_type, size, sha256, storage_name, extracted_text, extraction_status, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&attachment.id)
        .bind(&attachment.workspace_id)
        .bind(&attachment.conversation_id)
        .bind(&attachment.message_id)
        .bind(&attachment.original_name)
        .bind(&attachment.media_type)
        .bind(attachment.size)
        .bind(&attachment.sha256)
        .bind(&attachment.storage_name)
        .bind(&attachment.extracted_text)
        .bind(&attachment.extraction_status)
        .bind(time(attachment.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_attachment(&self, id: &str) -> Result<crate::AttachmentRecord> {
        let row: Option<(
            String,
            String,
            String,
            Option<String>,
            String,
            String,
            i64,
            String,
            String,
            Option<String>,
            String,
            String,
        )> = sqlx::query_as(
            "SELECT id, workspace_id, conversation_id, message_id, original_name, media_type,
             size, sha256, storage_name, extracted_text, extraction_status, created_at
             FROM attachments WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        row.map(|row| crate::AttachmentRecord {
            id: row.0,
            workspace_id: row.1,
            conversation_id: row.2,
            message_id: row.3,
            original_name: row.4,
            media_type: row.5,
            size: row.6,
            sha256: row.7,
            storage_name: row.8,
            extracted_text: row.9,
            extraction_status: row.10,
            created_at: chrono::DateTime::parse_from_rfc3339(&row.11)
                .map(|value| value.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now()),
        })
        .ok_or_else(|| VexelynError::NotFound(format!("attachment {id}")))
    }

    pub async fn list_attachments_for_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<crate::AttachmentRecord>> {
        let rows: Vec<(
            String,
            String,
            String,
            Option<String>,
            String,
            String,
            i64,
            String,
            String,
            Option<String>,
            String,
            String,
        )> = sqlx::query_as(
            "SELECT id, workspace_id, conversation_id, message_id, original_name, media_type,
             size, sha256, storage_name, extracted_text, extraction_status, created_at
             FROM attachments WHERE conversation_id = ? ORDER BY created_at ASC",
        )
        .bind(conversation_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|row| crate::AttachmentRecord {
                id: row.0,
                workspace_id: row.1,
                conversation_id: row.2,
                message_id: row.3,
                original_name: row.4,
                media_type: row.5,
                size: row.6,
                sha256: row.7,
                storage_name: row.8,
                extracted_text: row.9,
                extraction_status: row.10,
                created_at: chrono::DateTime::parse_from_rfc3339(&row.11)
                    .map(|value| value.with_timezone(&chrono::Utc))
                    .unwrap_or_else(|_| chrono::Utc::now()),
            })
            .collect())
    }

    pub async fn delete_attachment(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM attachments WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn delete_conversation(
        &self,
        id: &vexelyn_domain::ids::ConversationId,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("DELETE FROM branches WHERE conversation_id = ?")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM messages WHERE conversation_id = ?")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        let result = sqlx::query("DELETE FROM conversations WHERE id = ?")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        if result.rows_affected() == 0 {
            return Err(VexelynError::NotFound(format!("conversation {id}")));
        }
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn save_extension_permission(
        &self,
        permission: &vexelyn_domain::ecosystem::ExtensionPermission,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO ecosystem_permissions (id, workspace_id, extension_id, permission, status, scope, reason, data, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET status=excluded.status, reason=excluded.reason, data=excluded.data, expires_at=excluded.expires_at",
        )
        .bind(&permission.id).bind(&permission.workspace_id).bind(&permission.extension_id)
        .bind(&permission.permission).bind(format!("{:?}", permission.status).to_lowercase()).bind(&permission.scope)
        .bind(&permission.reason).bind(serde_json::to_string(permission)?).bind(permission.created_at.to_rfc3339())
        .bind(permission.expires_at.map(|value| value.to_rfc3339()))
        .execute(&self.pool).await.map_err(db_err)?;
        Ok(())
    }

    pub async fn record_capability_verification(
        &self,
        workspace_id: &str,
        extension_id: &str,
        capability: &str,
        verified: bool,
        source: &str,
        error: Option<&str>,
        version: Option<&str>,
        fingerprint: &str,
        expires_at: Option<&str>,
        verification_type: &str,
    ) -> Result<()> {
        sqlx::query("UPDATE ecosystem_capabilities SET verified = ?, verified_at = ?, verification_source = ?, verification_error = ?, verification_version = ?, fingerprint = ?, expires_at = ?, verification_type = ? WHERE workspace_id = ? AND extension_id = ? AND capability = ?")
            .bind(if verified {1} else {0})
            .bind(if verified { Some(chrono::Utc::now().to_rfc3339()) } else { None })
            .bind(source).bind(error).bind(version).bind(fingerprint)
            .bind(expires_at).bind(verification_type)
            .bind(workspace_id).bind(extension_id).bind(capability)
            .execute(&self.pool).await.map_err(db_err)?;
        Ok(())
    }

    pub async fn append_capability_history(
        &self,
        workspace_id: &str,
        extension_id: &str,
        capability: &str,
        tool: &str,
        verification_type: &str,
        verified: bool,
        fingerprint: &str,
        source: &str,
        error: Option<&str>,
        expires_at: Option<&str>,
    ) -> Result<()> {
        sqlx::query("INSERT INTO ecosystem_capability_history (id, workspace_id, extension_id, capability, tool, verification_type, state, fingerprint, source, error, verified_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(uuid::Uuid::now_v7().to_string()).bind(workspace_id).bind(extension_id)
            .bind(capability).bind(tool).bind(verification_type)
            .bind(if verified { "verified" } else { "failed" })
            .bind(fingerprint).bind(source).bind(error)
            .bind(chrono::Utc::now().to_rfc3339()).bind(expires_at)
            .execute(&self.pool).await.map_err(db_err)?;
        let cutoff = (chrono::Utc::now() - chrono::Duration::days(90)).to_rfc3339();
        let _ = sqlx::query("DELETE FROM ecosystem_capability_history WHERE verified_at < ?")
            .bind(cutoff)
            .execute(&self.pool)
            .await;
        Ok(())
    }

    pub async fn list_capability_history(
        &self,
        workspace_id: &str,
        extension_id: &str,
        capability: &str,
    ) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String, String, String, String, String, String, Option<String>, Option<String>, Option<String>, String, Option<String>)> = sqlx::query_as(
            "SELECT tool, verification_type, state, source, fingerprint, id, error, expires_at, NULL, verified_at, NULL FROM ecosystem_capability_history WHERE workspace_id = ? AND extension_id = ? AND capability = ? ORDER BY verified_at DESC LIMIT 100"
        ).bind(workspace_id).bind(extension_id).bind(capability).fetch_all(&self.pool).await.map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| {
                serde_json::json!({
                    "id": r.5, "tool": r.0, "verification_type": r.1, "state": r.2,
                    "source": r.3, "fingerprint": r.4, "error": r.6,
                    "expires_at": r.7, "verified_at": r.9
                })
            })
            .collect())
    }

    pub async fn capability_verification(
        &self,
        workspace_id: &str,
        extension_id: &str,
        capability: &str,
    ) -> Result<Option<crate::CapabilityVerification>> {
        let row: Option<(i64, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT verified, verified_at, verification_source, verification_error, verification_version, fingerprint, expires_at, verification_type FROM ecosystem_capabilities WHERE workspace_id = ? AND extension_id = ? AND capability = ?"
        ).bind(workspace_id).bind(extension_id).bind(capability).fetch_optional(&self.pool).await.map_err(db_err)?;
        Ok(row.map(|r| crate::CapabilityVerification {
            verified: r.0 != 0,
            verified_at: r.1,
            source: r.2,
            error: r.3,
            version: r.4,
            fingerprint: r.5,
            expires_at: r.6,
            verification_type: r.7,
        }))
    }

    pub async fn list_extension_permissions(
        &self,
        workspace_id: &str,
        extension_id: &str,
    ) -> Result<Vec<vexelyn_domain::ecosystem::ExtensionPermission>> {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT data FROM ecosystem_permissions WHERE workspace_id = ? AND extension_id = ? ORDER BY created_at DESC")
            .bind(workspace_id).bind(extension_id).fetch_all(&self.pool).await.map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| VexelynError::Storage(format!("invalid permission: {error}")))
            })
            .collect()
    }

    pub async fn get_extension_permission(
        &self,
        id: &str,
    ) -> Result<vexelyn_domain::ecosystem::ExtensionPermission> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT data FROM ecosystem_permissions WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("permission {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid permission: {error}")))
    }

    pub async fn save_extension(
        &self,
        record: &vexelyn_domain::ecosystem::ExtensionRecord,
    ) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            "INSERT INTO ecosystem_extensions (id, workspace_id, name, kind, version, status, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(workspace_id, id) DO UPDATE SET name=excluded.name, kind=excluded.kind,
             version=excluded.version, status=excluded.status, data=excluded.data, updated_at=excluded.updated_at",
        )
        .bind(&record.manifest.id)
        .bind(&record.workspace_id)
        .bind(&record.manifest.name)
        .bind(format!("{:?}", record.manifest.kind).to_lowercase())
        .bind(&record.manifest.version)
        .bind(format!("{:?}", record.status).to_lowercase())
        .bind(serde_json::to_string(record)?)
        .bind(time(record.created_at))
        .bind(time(record.updated_at))
        .execute(&mut *tx).await.map_err(db_err)?;
        sqlx::query(
            "DELETE FROM ecosystem_capabilities WHERE workspace_id = ? AND extension_id = ?",
        )
        .bind(&record.workspace_id)
        .bind(&record.manifest.id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        for capability in &record.manifest.capabilities {
            sqlx::query("INSERT OR IGNORE INTO ecosystem_capabilities (workspace_id, extension_id, capability, verified) VALUES (?, ?, ?, 0)")
                .bind(&record.workspace_id).bind(&record.manifest.id).bind(capability).execute(&mut *tx).await.map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn get_extension(
        &self,
        workspace_id: &str,
        id: &str,
    ) -> Result<vexelyn_domain::ecosystem::ExtensionRecord> {
        let row: Option<(String,)> = sqlx::query_as(
            "SELECT data FROM ecosystem_extensions WHERE workspace_id = ? AND id = ?",
        )
        .bind(workspace_id)
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("extension {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid extension row: {error}")))
    }

    pub async fn list_extensions(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<vexelyn_domain::ecosystem::ExtensionRecord>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM ecosystem_extensions WHERE workspace_id = ? ORDER BY name ASC",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid extension row: {error}"))
                })
            })
            .collect()
    }

    pub async fn delete_extension(&self, workspace_id: &str, id: &str) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            "DELETE FROM ecosystem_capabilities WHERE workspace_id = ? AND extension_id = ?",
        )
        .bind(workspace_id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query("DELETE FROM ecosystem_extensions WHERE workspace_id = ? AND id = ?")
            .bind(workspace_id)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn save_model_profile(
        &self,
        profile: &vexelyn_domain::agent::ModelProfile,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO model_profiles (id, workspace_id, name, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, data = excluded.data, updated_at = excluded.updated_at",
        )
        .bind(&profile.id)
        .bind(profile.workspace_id.as_str())
        .bind(&profile.name)
        .bind(serde_json::to_string(profile)?)
        .bind(time(profile.created_at))
        .bind(time(profile.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_model_profile(&self, id: &str) -> Result<vexelyn_domain::agent::ModelProfile> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM model_profiles WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("model profile {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid model profile: {error}")))
    }

    pub async fn list_model_profiles(
        &self,
        workspace_id: &str,
    ) -> Result<Vec<vexelyn_domain::agent::ModelProfile>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM model_profiles WHERE workspace_id = ? ORDER BY name ASC",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid model profile: {error}"))
                })
            })
            .collect()
    }

    pub async fn delete_model_profile(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM model_profiles WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn create_branch(&self, branch: &crate::BranchRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO branches (id, conversation_id, parent_branch_id, fork_message_id, archived, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&branch.id).bind(&branch.conversation_id).bind(&branch.parent_branch_id)
        .bind(&branch.fork_message_id).bind(if branch.archived { 1 } else { 0 })
        .bind(time(branch.created_at)).bind(time(branch.updated_at))
        .execute(&self.pool).await.map_err(db_err)?;
        Ok(())
    }

    pub async fn get_branch(&self, id: &str) -> Result<crate::BranchRecord> {
        let row: Option<(String,String,Option<String>,Option<String>,i64,String,String)> = sqlx::query_as(
            "SELECT id, conversation_id, parent_branch_id, fork_message_id, archived, created_at, updated_at FROM branches WHERE id = ?"
        ).bind(id).fetch_optional(&self.pool).await.map_err(db_err)?;
        row.map(|r| crate::BranchRecord {
            id: r.0,
            conversation_id: r.1,
            parent_branch_id: r.2,
            fork_message_id: r.3,
            archived: r.4 != 0,
            created_at: parse_time(&r.5).unwrap_or_else(|_| chrono::Utc::now()),
            updated_at: parse_time(&r.6).unwrap_or_else(|_| chrono::Utc::now()),
        })
        .ok_or_else(|| VexelynError::NotFound(format!("branch {id}")))
    }

    pub async fn list_branches(&self, conversation_id: &str) -> Result<Vec<crate::BranchRecord>> {
        let rows: Vec<(String,String,Option<String>,Option<String>,i64,String,String)> = sqlx::query_as(
            "SELECT id, conversation_id, parent_branch_id, fork_message_id, archived, created_at, updated_at FROM branches WHERE conversation_id = ? ORDER BY created_at ASC"
        ).bind(conversation_id).fetch_all(&self.pool).await.map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| crate::BranchRecord {
                id: r.0,
                conversation_id: r.1,
                parent_branch_id: r.2,
                fork_message_id: r.3,
                archived: r.4 != 0,
                created_at: parse_time(&r.5).unwrap_or_else(|_| chrono::Utc::now()),
                updated_at: parse_time(&r.6).unwrap_or_else(|_| chrono::Utc::now()),
            })
            .collect())
    }

    pub async fn set_active_branch(&self, conversation_id: &str, branch_id: &str) -> Result<()> {
        let result = sqlx::query("UPDATE conversations SET active_branch_id = ? WHERE id = ?")
            .bind(branch_id)
            .bind(conversation_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        if result.rows_affected() == 0 {
            return Err(VexelynError::NotFound(format!(
                "conversation {conversation_id}"
            )));
        }
        Ok(())
    }

    pub async fn set_branch_archived(&self, id: &str, archived: bool) -> Result<()> {
        sqlx::query("UPDATE branches SET archived = ?, updated_at = ? WHERE id = ?")
            .bind(if archived { 1 } else { 0 })
            .bind(time(chrono::Utc::now()))
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn delete_branch_data(
        &self,
        conversation_id: &str,
        branch_id: &str,
        fallback_branch: Option<&str>,
    ) -> Result<Vec<crate::AttachmentRecord>> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        let rows: Vec<(
            String,
            String,
            String,
            Option<String>,
            String,
            String,
            i64,
            String,
            String,
            Option<String>,
            String,
            String,
        )> = sqlx::query_as(
            "SELECT a.id, a.workspace_id, a.conversation_id, a.message_id, a.original_name,
             a.media_type, a.size, a.sha256, a.storage_name, a.extracted_text,
             a.extraction_status, a.created_at
             FROM attachments a JOIN messages m ON m.id = a.message_id
             WHERE m.branch_id = ? AND m.conversation_id = ?",
        )
        .bind(branch_id)
        .bind(conversation_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query("DELETE FROM attachments WHERE message_id IN (SELECT id FROM messages WHERE branch_id = ? AND conversation_id = ?)")
            .bind(branch_id).bind(conversation_id).execute(&mut *tx).await.map_err(db_err)?;
        sqlx::query("DELETE FROM messages WHERE branch_id = ? AND conversation_id = ?")
            .bind(branch_id)
            .bind(conversation_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM branches WHERE id = ? AND conversation_id = ?")
            .bind(branch_id)
            .bind(conversation_id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        if let Some(fallback) = fallback_branch {
            sqlx::query("UPDATE conversations SET active_branch_id = ? WHERE id = ? AND active_branch_id = ?")
                .bind(fallback).bind(conversation_id).bind(branch_id).execute(&mut *tx).await.map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(|r| crate::AttachmentRecord {
                id: r.0,
                workspace_id: r.1,
                conversation_id: r.2,
                message_id: r.3,
                original_name: r.4,
                media_type: r.5,
                size: r.6,
                sha256: r.7,
                storage_name: r.8,
                extracted_text: r.9,
                extraction_status: r.10,
                created_at: parse_time(&r.11).unwrap_or_else(|_| chrono::Utc::now()),
            })
            .collect())
    }

    pub async fn list_attachment_storage_names(&self) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT storage_name FROM attachments")
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.into_iter().map(|row| row.0).collect())
    }

    pub async fn attachment_storage_ref_count(&self, storage_name: &str) -> Result<i64> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM attachments WHERE storage_name = ?")
                .bind(storage_name)
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(count)
    }

    pub async fn delete_branch(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM branches WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_messages_for_branch(
        &self,
        conversation_id: &str,
        branch_id: &str,
    ) -> Result<Vec<vexelyn_domain::conversation::ConversationMessage>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM messages WHERE conversation_id = ? AND branch_id = ? ORDER BY created_at ASC"
        ).bind(conversation_id).bind(branch_id).fetch_all(&self.pool).await.map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| VexelynError::Storage(format!("invalid message row: {error}")))
            })
            .collect()
    }

    pub async fn get_message(
        &self,
        id: &vexelyn_domain::ids::MessageId,
    ) -> Result<vexelyn_domain::conversation::ConversationMessage> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM messages WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("message {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid message row: {error}")))
    }

    pub async fn update_message(
        &self,
        message: &vexelyn_domain::conversation::ConversationMessage,
    ) -> Result<()> {
        let result = sqlx::query("UPDATE messages SET content = ?, data = ? WHERE id = ?")
            .bind(&message.content)
            .bind(serde_json::to_string(message)?)
            .bind(message.id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        if result.rows_affected() == 0 {
            return Err(VexelynError::NotFound(format!("message {}", message.id)));
        }
        Ok(())
    }

    pub async fn delete_message(&self, id: &vexelyn_domain::ids::MessageId) -> Result<()> {
        sqlx::query("DELETE FROM messages WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn insert_message(
        &self,
        message: &vexelyn_domain::conversation::ConversationMessage,
    ) -> Result<()> {
        let role = format!("{:?}", message.role).to_lowercase();
        sqlx::query(
            "INSERT INTO messages (id, conversation_id, role, content, data, branch_id, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(message.id.as_str())
        .bind(message.conversation_id.as_str())
        .bind(role)
        .bind(&message.content)
        .bind(serde_json::to_string(message)?)
        .bind(&message.branch_id)
        .bind(time(message.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_messages(
        &self,
        conversation_id: &vexelyn_domain::ids::ConversationId,
        limit: i64,
    ) -> Result<Vec<vexelyn_domain::conversation::ConversationMessage>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM messages WHERE conversation_id = ? ORDER BY created_at ASC LIMIT ?",
        )
        .bind(conversation_id.as_str())
        .bind(limit.clamp(1, 1000))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| VexelynError::Storage(format!("invalid message row: {error}")))
            })
            .collect()
    }

    pub async fn list_waiting_executions(&self) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM executions WHERE status = 'waiting_approval' ORDER BY created_at DESC LIMIT 200",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(data,)| serde_json::from_str(&data).ok())
            .collect())
    }

    pub async fn list_waiting_workflow_runs(
        &self,
    ) -> Result<Vec<vexelyn_domain::workflow::WorkflowRun>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM workflow_runs WHERE status = 'waiting_approval' ORDER BY started_at DESC LIMIT 200",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(data,)| {
                serde_json::from_str::<vexelyn_domain::workflow::WorkflowRun>(&data).ok()
            })
            .collect())
    }

    pub async fn agents_share_team(&self, first: &str, second: &str) -> Result<bool> {
        for team in self.list_teams().await? {
            let first_member = team.orchestrator_id.as_str() == first
                || team.member_ids.iter().any(|id| id.as_str() == first);
            let second_member = team.orchestrator_id.as_str() == second
                || team.member_ids.iter().any(|id| id.as_str() == second);
            if first_member && second_member {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub async fn save_agent_message(
        &self,
        id: &str,
        workspace_id: &str,
        from_agent_id: &str,
        to_agent_id: &str,
        mission_id: Option<&str>,
        body: &str,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO agent_messages (id, workspace_id, from_agent_id, to_agent_id, mission_id, body, read, created_at)
             VALUES (?, ?, ?, ?, ?, ?, 0, ?)",
        )
        .bind(id)
        .bind(workspace_id)
        .bind(from_agent_id)
        .bind(to_agent_id)
        .bind(mission_id)
        .bind(body)
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_agent_messages(
        &self,
        to_agent_id: &str,
        limit: i64,
    ) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String, String, String, Option<String>, String, i64, String)> =
            sqlx::query_as(
                "SELECT id, from_agent_id, to_agent_id, mission_id, body, read, created_at
                 FROM agent_messages WHERE to_agent_id = ?
                 ORDER BY created_at DESC LIMIT ?",
            )
            .bind(to_agent_id)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .map(
                |(id, from_agent_id, to_agent_id, mission_id, body, read, created_at)| {
                    serde_json::json!({
                        "id": id,
                        "from_agent_id": from_agent_id,
                        "to_agent_id": to_agent_id,
                        "mission_id": mission_id,
                        "body": body,
                        "read": read != 0,
                        "created_at": created_at,
                    })
                },
            )
            .collect())
    }

    pub async fn mark_agent_messages_read(&self, to_agent_id: &str) -> Result<u64> {
        let result =
            sqlx::query("UPDATE agent_messages SET read = 1 WHERE to_agent_id = ? AND read = 0")
                .bind(to_agent_id)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(result.rows_affected())
    }

    pub async fn save_plugin(
        &self,
        id: &str,
        workspace_id: &str,
        name: &str,
        version: &str,
        enabled: bool,
        status: &str,
        data: &serde_json::Value,
    ) -> Result<()> {
        let now = time(Utc::now());
        sqlx::query(
            "INSERT INTO plugins (id, workspace_id, name, version, status, enabled, data, installed_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               version = excluded.version,
               status = excluded.status,
               enabled = excluded.enabled,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(id)
        .bind(workspace_id)
        .bind(name)
        .bind(version)
        .bind(status)
        .bind(enabled as i64)
        .bind(data.to_string())
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_plugins(&self) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM plugins ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(data,)| serde_json::from_str(&data).ok())
            .collect())
    }

    pub async fn get_plugin(&self, id: &str) -> Result<serde_json::Value> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM plugins WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("plugin {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid plugin row: {error}")))
    }

    pub async fn delete_plugin(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM plugins WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn save_delivery(
        &self,
        id: &str,
        channel_id: &str,
        event: &serde_json::Value,
        attempts: i64,
        next_attempt_at: &str,
        status: &str,
        last_error: Option<&str>,
    ) -> Result<()> {
        let now = time(Utc::now());
        sqlx::query(
            "INSERT INTO notification_deliveries (id, channel_id, event, attempts, next_attempt_at, status, last_error, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               attempts = excluded.attempts,
               next_attempt_at = excluded.next_attempt_at,
               status = excluded.status,
               last_error = excluded.last_error,
               updated_at = excluded.updated_at",
        )
        .bind(id)
        .bind(channel_id)
        .bind(event.to_string())
        .bind(attempts)
        .bind(next_attempt_at)
        .bind(status)
        .bind(last_error)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn archive_delivery(&self, id: &str) -> Result<()> {
        let now = time(Utc::now());
        let result = sqlx::query(
            "UPDATE notification_deliveries SET status = 'archived', updated_at = ? WHERE id = ?",
        )
        .bind(&now)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        if result.rows_affected() == 0 {
            return Err(VexelynError::NotFound(format!("delivery {id}")));
        }
        Ok(())
    }

    pub async fn archive_failed_deliveries(&self) -> Result<u64> {
        let now = time(Utc::now());
        let result = sqlx::query(
            "UPDATE notification_deliveries SET status = 'archived', updated_at = ? WHERE status = 'failed'",
        )
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(result.rows_affected())
    }

    pub async fn retry_failed_deliveries(&self) -> Result<u64> {
        let now = time(Utc::now());
        let result = sqlx::query(
            "UPDATE notification_deliveries
             SET status = 'pending', attempts = 0, next_attempt_at = ?, last_error = NULL, updated_at = ?
             WHERE status = 'failed'",
        )
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(result.rows_affected())
    }

    pub async fn retry_delivery(&self, id: &str) -> Result<()> {
        let now = time(Utc::now());
        let updated = sqlx::query(
            "UPDATE notification_deliveries
             SET status = 'pending', attempts = 0, next_attempt_at = ?, last_error = NULL, updated_at = ?
             WHERE id = ?",
        )
        .bind(&now)
        .bind(&now)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        if updated.rows_affected() == 0 {
            return Err(VexelynError::NotFound(format!("delivery {id}")));
        }
        Ok(())
    }

    pub async fn list_due_deliveries(
        &self,
        now: &str,
        limit: i64,
    ) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String, String, String, i64, String, Option<String>)> = sqlx::query_as(
            "SELECT id, channel_id, event, attempts, status, last_error
             FROM notification_deliveries
             WHERE status = 'pending' AND next_attempt_at <= ?
             ORDER BY next_attempt_at ASC LIMIT ?",
        )
        .bind(now)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(id, channel_id, event, attempts, status, last_error)| {
                let event: serde_json::Value = serde_json::from_str(&event).ok()?;
                Some(serde_json::json!({
                    "id": id,
                    "channel_id": channel_id,
                    "event": event,
                    "attempts": attempts,
                    "status": status,
                    "last_error": last_error,
                }))
            })
            .collect())
    }

    pub async fn list_deliveries(&self, limit: i64) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String, String, String, i64, String, Option<String>, String)> =
            sqlx::query_as(
                "SELECT id, channel_id, event, attempts, status, last_error, next_attempt_at
             FROM notification_deliveries ORDER BY created_at DESC LIMIT ?",
            )
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(
                |(id, channel_id, event, attempts, status, last_error, next_attempt_at)| {
                    Some(serde_json::json!({
                        "id": id,
                        "channel_id": channel_id,
                        "event": serde_json::from_str::<serde_json::Value>(&event).ok()?,
                        "attempts": attempts,
                        "status": status,
                        "last_error": last_error,
                        "next_attempt_at": next_attempt_at,
                    }))
                },
            )
            .collect())
    }

    pub async fn save_notification_channel(
        &self,
        id: &str,
        workspace_id: &str,
        name: &str,
        kind: &str,
        enabled: bool,
        data: &serde_json::Value,
    ) -> Result<()> {
        let now = time(Utc::now());
        sqlx::query(
            "INSERT INTO notification_channels (id, workspace_id, name, kind, enabled, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               kind = excluded.kind,
               enabled = excluded.enabled,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(id)
        .bind(workspace_id)
        .bind(name)
        .bind(kind)
        .bind(enabled as i64)
        .bind(data.to_string())
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_notification_channels(&self) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM notification_channels ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(data,)| serde_json::from_str(&data).ok())
            .collect())
    }

    pub async fn get_notification_channel(&self, id: &str) -> Result<serde_json::Value> {
        let row: Option<(String,)> =
            sqlx::query_as("SELECT data FROM notification_channels WHERE id = ?")
                .bind(id)
                .fetch_optional(&self.pool)
                .await
                .map_err(db_err)?;
        let (data,) =
            row.ok_or_else(|| VexelynError::NotFound(format!("notification channel {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid channel row: {error}")))
    }

    pub async fn delete_notification_channel(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM notification_channels WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn save_connector(
        &self,
        id: &str,
        workspace_id: &str,
        name: &str,
        kind: &str,
        enabled: bool,
        status: &str,
        data: &serde_json::Value,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO connectors (id, workspace_id, name, kind, enabled, status, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               kind = excluded.kind,
               enabled = excluded.enabled,
               status = excluded.status,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(id)
        .bind(workspace_id)
        .bind(name)
        .bind(kind)
        .bind(enabled as i64)
        .bind(status)
        .bind(data.to_string())
        .bind(time(Utc::now()))
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_connectors(&self) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM connectors ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(data,)| serde_json::from_str(&data).ok())
            .collect())
    }

    pub async fn get_connector(&self, id: &str) -> Result<serde_json::Value> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM connectors WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("connector {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid connector row: {error}")))
    }

    pub async fn delete_connector(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM connectors WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn save_mcp_server(
        &self,
        id: &str,
        workspace_id: &str,
        name: &str,
        transport: &str,
        endpoint: Option<&str>,
        enabled: bool,
        status: &str,
        data: &serde_json::Value,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO mcp_servers (id, workspace_id, name, transport, endpoint, enabled, status, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               transport = excluded.transport,
               endpoint = excluded.endpoint,
               enabled = excluded.enabled,
               status = excluded.status,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(id)
        .bind(workspace_id)
        .bind(name)
        .bind(transport)
        .bind(endpoint)
        .bind(enabled as i64)
        .bind(status)
        .bind(data.to_string())
        .bind(time(Utc::now()))
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_mcp_servers(&self) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM mcp_servers ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(data,)| serde_json::from_str(&data).ok())
            .collect())
    }

    pub async fn get_mcp_server(&self, id: &str) -> Result<serde_json::Value> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM mcp_servers WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("MCP server {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid MCP server row: {error}")))
    }

    pub async fn delete_mcp_server(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM mcp_servers WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn save_execution(
        &self,
        id: &str,
        mission_id: Option<&str>,
        task_id: Option<&str>,
        agent_id: Option<&str>,
        status: &str,
        data: &serde_json::Value,
        finished_at: Option<chrono::DateTime<Utc>>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO executions (id, mission_id, task_id, agent_id, status, data, created_at, finished_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               data = excluded.data,
               finished_at = excluded.finished_at",
        )
        .bind(id)
        .bind(mission_id)
        .bind(task_id)
        .bind(agent_id)
        .bind(status)
        .bind(data.to_string())
        .bind(time(Utc::now()))
        .bind(finished_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_execution_data(&self, id: &str) -> Result<serde_json::Value> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM executions WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("execution {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid execution row: {error}")))
    }

    pub async fn list_executions(&self, limit: i64) -> Result<Vec<serde_json::Value>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM executions ORDER BY created_at DESC LIMIT ?")
                .bind(limit.clamp(1, 500))
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(rows
            .into_iter()
            .filter_map(|(data,)| serde_json::from_str(&data).ok())
            .collect())
    }

    pub async fn record_usage(&self, usage: &UsageRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO usage_records (workspace_id, mission_id, provider_id, model, input_tokens, output_tokens, cost_usd, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(usage.workspace_id.as_str())
        .bind(&usage.mission_id)
        .bind(&usage.provider_id)
        .bind(&usage.model)
        .bind(usage.input_tokens)
        .bind(usage.output_tokens)
        .bind(usage.cost_usd)
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn usage_summary(&self) -> Result<UsageSummary> {
        let (input, output, cost, requests): (i64, i64, f64, i64) = sqlx::query_as(
            "SELECT COALESCE(SUM(input_tokens),0), COALESCE(SUM(output_tokens),0), COALESCE(SUM(cost_usd),0.0), COUNT(*) FROM usage_records",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        let rows: Vec<(Option<String>, Option<String>, i64, i64, f64, i64)> = sqlx::query_as(
            "SELECT provider_id, model, COALESCE(SUM(input_tokens),0), COALESCE(SUM(output_tokens),0), COALESCE(SUM(cost_usd),0.0), COUNT(*) \
             FROM usage_records GROUP BY provider_id, model ORDER BY SUM(cost_usd) DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(UsageSummary {
            input_tokens: input,
            output_tokens: output,
            cost_usd: cost,
            requests,
            by_model: rows
                .into_iter()
                .map(|row| UsageByModel {
                    provider: row.0.unwrap_or_else(|| "unknown".to_owned()),
                    model: row.1.unwrap_or_else(|| "unknown".to_owned()),
                    input_tokens: row.2,
                    output_tokens: row.3,
                    cost_usd: row.4,
                    requests: row.5,
                })
                .collect(),
        })
    }

    pub async fn dashboard_counts(&self) -> Result<DashboardCounts> {
        let agents: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM agents WHERE status <> 'archived'")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        let agents_busy: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM agents WHERE status IN ('running','waiting')")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        let missions_active: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM missions WHERE status IN ('planning','ready','running','waiting_approval','paused')")
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;
        let missions_completed: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM missions WHERE status = 'completed'")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        let workflows_active: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM workflows WHERE status = 'active'")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        let approvals_pending: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM approvals WHERE status = 'pending'")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        let executions_recent: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM workflow_runs WHERE started_at >= datetime('now','-1 day')",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        let errors_recent: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE level IN ('error','critical') AND created_at >= datetime('now','-1 day')")
            .fetch_one(&self.pool)
            .await
            .map_err(db_err)?;
        let notifications_unread: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM notifications WHERE read = 0")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        let memories: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM memories WHERE status = 'active'")
                .fetch_one(&self.pool)
                .await
                .map_err(db_err)?;
        let documents: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM knowledge_documents WHERE status <> 'deleted'",
        )
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?;
        let summary = self.usage_summary().await?;
        Ok(DashboardCounts {
            agents,
            agents_busy,
            missions_active,
            missions_completed,
            workflows_active,
            approvals_pending,
            executions_recent,
            errors_recent,
            notifications_unread,
            memories,
            documents,
            tokens_input: summary.input_tokens,
            tokens_output: summary.output_tokens,
            cost_usd: summary.cost_usd,
        })
    }

    pub async fn record_resource_snapshot(&self, snapshot: &ResourceSnapshot) -> Result<()> {
        sqlx::query(
            "INSERT INTO resource_snapshots (cpu_percent, memory_used_mb, memory_total_mb, disk_used_gb, disk_total_gb, sessions, data, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(snapshot.cpu_percent)
        .bind(snapshot.memory_used_mb)
        .bind(snapshot.memory_total_mb)
        .bind(snapshot.disk_used_gb)
        .bind(snapshot.disk_total_gb)
        .bind(snapshot.sessions)
        .bind(snapshot.data.to_string())
        .bind(time(snapshot.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn latest_resource_snapshot(&self) -> Result<Option<ResourceSnapshot>> {
        let row: Option<(f64, i64, i64, f64, f64, i64, String, String)> = sqlx::query_as(
            "SELECT cpu_percent, memory_used_mb, memory_total_mb, disk_used_gb, disk_total_gb, sessions, data, created_at \
             FROM resource_snapshots ORDER BY id DESC LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        row.map(|row| {
            Ok(ResourceSnapshot {
                cpu_percent: row.0,
                memory_used_mb: row.1,
                memory_total_mb: row.2,
                disk_used_gb: row.3,
                disk_total_gb: row.4,
                sessions: row.5,
                data: serde_json::from_str(&row.6).unwrap_or(serde_json::Value::Null),
                created_at: parse_time(&row.7)?,
            })
        })
        .transpose()
    }
}

fn level_str(level: EventLevel) -> &'static str {
    match level {
        EventLevel::Debug => "debug",
        EventLevel::Info => "info",
        EventLevel::Warning => "warning",
        EventLevel::Error => "error",
        EventLevel::Critical => "critical",
    }
}

fn parse_level(value: &str) -> EventLevel {
    match value {
        "debug" => EventLevel::Debug,
        "warning" => EventLevel::Warning,
        "error" => EventLevel::Error,
        "critical" => EventLevel::Critical,
        _ => EventLevel::Info,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn events_are_sequenced() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let mut event = EventEnvelope::new(
            workspace.id.clone(),
            "test.event",
            serde_json::json!({"value": 1}),
        );
        event.sequence = 0;
        let first = db.append_event(&event).await.unwrap();
        let mut other = event.clone();
        other.id = EventId::new();
        let second = db.append_event(&other).await.unwrap();
        assert!(second.sequence > first.sequence);
        let events = db.list_events_since(0, 10).await.unwrap();
        assert_eq!(events.len(), 2);
    }

    #[tokio::test]
    async fn usage_summary_totals() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        db.record_usage(&UsageRecord {
            workspace_id: workspace.id,
            mission_id: None,
            provider_id: Some("p".to_owned()),
            model: "m".to_owned(),
            input_tokens: 10,
            output_tokens: 5,
            cost_usd: 0.01,
        })
        .await
        .unwrap();
        let summary = db.usage_summary().await.unwrap();
        assert_eq!(summary.input_tokens, 10);
        assert_eq!(summary.by_model.len(), 1);
    }
}
