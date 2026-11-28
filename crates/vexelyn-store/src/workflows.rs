use crate::db::{Database, db_err, time};
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::{WorkflowId, WorkflowRunId};
use vexelyn_domain::workflow::{
    StepStatus, Workflow, WorkflowRun, WorkflowRunStatus, WorkflowStep,
};

impl Database {
    pub async fn upsert_workflow(&self, workflow: &Workflow) -> Result<()> {
        workflow.validate()?;
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query(
            "INSERT INTO workflows (id, workspace_id, name, status, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               status = excluded.status,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(workflow.id.as_str())
        .bind(workflow.workspace_id.as_str())
        .bind(&workflow.name)
        .bind(workflow_status(workflow))
        .bind(serde_json::to_string(workflow)?)
        .bind(time(workflow.created_at))
        .bind(time(workflow.updated_at))
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query(
            "INSERT INTO workflow_versions (workflow_id, version, data, created_at)
             SELECT ?, ?, ?, ? WHERE NOT EXISTS (
               SELECT 1 FROM workflow_versions WHERE workflow_id = ? AND version = ?
             )",
        )
        .bind(workflow.id.as_str())
        .bind(workflow.version as i64)
        .bind(serde_json::to_string(workflow)?)
        .bind(time(workflow.updated_at))
        .bind(workflow.id.as_str())
        .bind(workflow.version as i64)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn get_workflow(&self, id: &WorkflowId) -> Result<Workflow> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM workflows WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("workflow {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid workflow row: {error}")))
    }

    pub async fn list_workflows(&self) -> Result<Vec<Workflow>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM workflows ORDER BY updated_at DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid workflow row: {error}"))
                })
            })
            .collect()
    }

    pub async fn delete_workflow(&self, id: &WorkflowId) -> Result<()> {
        sqlx::query("DELETE FROM workflows WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn insert_workflow_run(&self, run: &WorkflowRun) -> Result<()> {
        sqlx::query(
            "INSERT INTO workflow_runs (id, workflow_id, workspace_id, status, data, started_at, finished_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(run.id.as_str())
        .bind(run.workflow_id.as_str())
        .bind(run.workspace_id.as_str())
        .bind(run_status(run.status))
        .bind(serde_json::to_string(run)?)
        .bind(time(run.started_at))
        .bind(run.finished_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn update_workflow_run(&self, run: &WorkflowRun) -> Result<()> {
        sqlx::query("UPDATE workflow_runs SET status = ?, data = ?, finished_at = ? WHERE id = ?")
            .bind(run_status(run.status))
            .bind(serde_json::to_string(run)?)
            .bind(run.finished_at.map(time))
            .bind(run.id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_workflow_run(&self, id: &WorkflowRunId) -> Result<WorkflowRun> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM workflow_runs WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("workflow run {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid workflow run row: {error}")))
    }

    pub async fn list_workflow_runs(
        &self,
        workflow_id: &WorkflowId,
        limit: i64,
    ) -> Result<Vec<WorkflowRun>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM workflow_runs WHERE workflow_id = ? ORDER BY started_at DESC LIMIT ?",
        )
        .bind(workflow_id.as_str())
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid workflow run row: {error}"))
                })
            })
            .collect()
    }

    pub async fn upsert_workflow_step(&self, step: &WorkflowStep) -> Result<()> {
        sqlx::query(
            "INSERT INTO workflow_run_steps (id, run_id, node_id, node_name, status, data, started_at, finished_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               data = excluded.data,
               finished_at = excluded.finished_at",
        )
        .bind(&step.id)
        .bind(step.run_id.as_str())
        .bind(&step.node_id)
        .bind(&step.node_name)
        .bind(step_status(step.status))
        .bind(serde_json::to_string(step)?)
        .bind(step.started_at.map(time))
        .bind(step.finished_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn list_workflow_steps(&self, run_id: &WorkflowRunId) -> Result<Vec<WorkflowStep>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM workflow_run_steps WHERE run_id = ? ORDER BY started_at ASC",
        )
        .bind(run_id.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data).map_err(|error| {
                    VexelynError::Storage(format!("invalid workflow step row: {error}"))
                })
            })
            .collect()
    }
}

fn workflow_status(workflow: &Workflow) -> &'static str {
    match workflow.status {
        vexelyn_domain::workflow::WorkflowStatus::Draft => "draft",
        vexelyn_domain::workflow::WorkflowStatus::Active => "active",
        vexelyn_domain::workflow::WorkflowStatus::Disabled => "disabled",
        vexelyn_domain::workflow::WorkflowStatus::Archived => "archived",
    }
}

fn run_status(status: WorkflowRunStatus) -> &'static str {
    match status {
        WorkflowRunStatus::Pending => "pending",
        WorkflowRunStatus::Running => "running",
        WorkflowRunStatus::WaitingApproval => "waiting_approval",
        WorkflowRunStatus::Completed => "completed",
        WorkflowRunStatus::Failed => "failed",
        WorkflowRunStatus::Cancelled => "cancelled",
        WorkflowRunStatus::Paused => "paused",
    }
}

fn step_status(status: StepStatus) -> &'static str {
    match status {
        StepStatus::Pending => "pending",
        StepStatus::Running => "running",
        StepStatus::WaitingApproval => "waiting_approval",
        StepStatus::Completed => "completed",
        StepStatus::Failed => "failed",
        StepStatus::Skipped => "skipped",
        StepStatus::Cancelled => "cancelled",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use vexelyn_domain::ids::WorkspaceId;
    use vexelyn_domain::workflow::{
        NodeKind, Position, WorkflowEdge, WorkflowNode, WorkflowStatus,
    };

    fn workflow(workspace: &WorkspaceId) -> Workflow {
        Workflow {
            id: WorkflowId::new(),
            workspace_id: workspace.clone(),
            name: "Demo".to_owned(),
            description: String::new(),
            version: 1,
            status: WorkflowStatus::Draft,
            nodes: vec![WorkflowNode {
                id: "t".to_owned(),
                kind: NodeKind::ManualTrigger,
                name: "Start".to_owned(),
                config: serde_json::Value::Null,
                position: Position::default(),
                disabled: false,
                retries: 0,
                timeout_seconds: 30,
            }],
            edges: Vec::<WorkflowEdge>::new(),
            variables: serde_json::Value::Null,
            permissions: vec![],
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn workflow_round_trip() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let wf = workflow(&workspace.id);
        db.upsert_workflow(&wf).await.unwrap();
        assert_eq!(db.list_workflows().await.unwrap().len(), 1);
        assert_eq!(db.get_workflow(&wf.id).await.unwrap().name, "Demo");
    }
}
