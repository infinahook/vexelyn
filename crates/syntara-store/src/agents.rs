use crate::db::{Database, db_err, parse_time, time};
use syntara_domain::agent::{Agent, AgentStatus};
use syntara_domain::error::{Result, SyntaraError};
use syntara_domain::ids::AgentId;

fn decode(data: &str) -> Result<Agent> {
    serde_json::from_str(data)
        .map_err(|error| SyntaraError::Storage(format!("invalid agent row: {error}")))
}

impl Database {
    pub async fn upsert_agent(&self, agent: &Agent) -> Result<()> {
        agent.validate()?;
        let data = serde_json::to_string(agent)?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            "INSERT INTO agents (id, workspace_id, name, status, data, created_at, updated_at, archived_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               status = excluded.status,
               data = excluded.data,
               updated_at = excluded.updated_at,
               archived_at = excluded.archived_at",
        )
        .bind(agent.id.as_str())
        .bind(agent.workspace_id.as_str())
        .bind(&agent.name)
        .bind(status_str(agent.status))
        .bind(&data)
        .bind(time(agent.created_at))
        .bind(time(agent.updated_at))
        .bind(agent.archived_at.map(time))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query(
            "INSERT INTO agent_versions (agent_id, version, data, created_at)
             SELECT ?, ?, ?, ? WHERE NOT EXISTS (
               SELECT 1 FROM agent_versions WHERE agent_id = ? AND version = ?
             )",
        )
        .bind(agent.id.as_str())
        .bind(agent.version as i64)
        .bind(&data)
        .bind(time(agent.updated_at))
        .bind(agent.id.as_str())
        .bind(agent.version as i64)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn get_agent(&self, id: &AgentId) -> Result<Agent> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM agents WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(|(data,)| decode(&data))
            .transpose()?
            .ok_or_else(|| SyntaraError::NotFound(format!("agent {id}")))
    }

    pub async fn list_agents(&self, include_archived: bool) -> Result<Vec<Agent>> {
        let rows: Vec<(String,)> = if include_archived {
            sqlx::query_as("SELECT data FROM agents ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?
        } else {
            sqlx::query_as(
                "SELECT data FROM agents WHERE status <> 'archived' ORDER BY updated_at DESC",
            )
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?
        };
        rows.into_iter().map(|(data,)| decode(&data)).collect()
    }

    pub async fn set_agent_status(&self, id: &AgentId, status: AgentStatus) -> Result<Agent> {
        let mut agent = self.get_agent(id).await?;
        agent.status = status;
        agent.updated_at = chrono::Utc::now();
        agent.archived_at = (status == AgentStatus::Archived).then(chrono::Utc::now);
        self.upsert_agent(&agent).await?;
        Ok(agent)
    }

    pub async fn delete_agent(&self, id: &AgentId) -> Result<()> {
        let result = sqlx::query("DELETE FROM agents WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        if result.rows_affected() == 0 {
            return Err(SyntaraError::NotFound(format!("agent {id}")));
        }
        Ok(())
    }

    pub async fn agent_versions(
        &self,
        id: &AgentId,
    ) -> Result<Vec<(i64, chrono::DateTime<chrono::Utc>)>> {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT version, created_at FROM agent_versions WHERE agent_id = ? ORDER BY version DESC",
        )
        .bind(id.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(version, created)| Ok((version, parse_time(&created)?)))
            .collect()
    }
}

pub(crate) fn status_str(status: AgentStatus) -> &'static str {
    match status {
        AgentStatus::Created => "created",
        AgentStatus::Configured => "configured",
        AgentStatus::Idle => "idle",
        AgentStatus::Ready => "ready",
        AgentStatus::Running => "running",
        AgentStatus::Waiting => "waiting",
        AgentStatus::Paused => "paused",
        AgentStatus::Failed => "failed",
        AgentStatus::Cancelling => "cancelling",
        AgentStatus::Stopped => "stopped",
        AgentStatus::Archived => "archived",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syntara_domain::ids::WorkspaceId;

    #[tokio::test]
    async fn agent_crud_round_trip() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let mut agent = Agent::new(workspace.id.clone(), "Scout");
        db.upsert_agent(&agent).await.unwrap();
        let loaded = db.get_agent(&agent.id).await.unwrap();
        assert_eq!(loaded.name, "Scout");
        agent.name = "Scout 2".to_owned();
        agent.version = 2;
        db.upsert_agent(&agent).await.unwrap();
        assert_eq!(db.list_agents(false).await.unwrap().len(), 1);
        assert_eq!(db.agent_versions(&agent.id).await.unwrap().len(), 2);
        db.delete_agent(&agent.id).await.unwrap();
        assert!(db.get_agent(&agent.id).await.is_err());
        let _ = WorkspaceId::new();
    }
}
