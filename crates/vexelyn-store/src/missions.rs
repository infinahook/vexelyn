use crate::db::{Database, db_err, time};
use chrono::Utc;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::{MissionId, TaskId};
use vexelyn_domain::mission::{Mission, MissionStatus, Task, TaskPriority, TaskStatus};

fn mission_status(status: MissionStatus) -> &'static str {
    match status {
        MissionStatus::Planning => "planning",
        MissionStatus::Ready => "ready",
        MissionStatus::Running => "running",
        MissionStatus::WaitingApproval => "waiting_approval",
        MissionStatus::Paused => "paused",
        MissionStatus::Completed => "completed",
        MissionStatus::Failed => "failed",
        MissionStatus::Cancelled => "cancelled",
        MissionStatus::Archived => "archived",
    }
}

fn task_status(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Pending => "pending",
        TaskStatus::Ready => "ready",
        TaskStatus::Running => "running",
        TaskStatus::WaitingApproval => "waiting_approval",
        TaskStatus::Completed => "completed",
        TaskStatus::Failed => "failed",
        TaskStatus::Cancelled => "cancelled",
        TaskStatus::Blocked => "blocked",
        TaskStatus::Skipped => "skipped",
        TaskStatus::Uncertain => "uncertain",
    }
}

fn priority(priority: TaskPriority) -> i64 {
    priority.weight()
}

impl Database {
    pub async fn upsert_mission(&self, mission: &Mission) -> Result<()> {
        mission.validate()?;
        let data = serde_json::to_string(mission)?;
        sqlx::query(
            "INSERT INTO missions (id, workspace_id, title, mode, status, data, created_at, started_at, completed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               title = excluded.title,
               status = excluded.status,
               data = excluded.data,
               started_at = excluded.started_at,
               completed_at = excluded.completed_at",
        )
        .bind(mission.id.as_str())
        .bind(mission.workspace_id.as_str())
        .bind(&mission.title)
        .bind(format!("{:?}", mission.mode).to_lowercase())
        .bind(mission_status(mission.status))
        .bind(&data)
        .bind(time(mission.created_at))
        .bind(mission.started_at.map(time))
        .bind(mission.completed_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_mission(&self, id: &MissionId) -> Result<Mission> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM missions WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("mission {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid mission row: {error}")))
    }

    pub async fn list_missions(&self, limit: i64) -> Result<Vec<Mission>> {
        let rows: Vec<(String,)> =
            sqlx::query_as("SELECT data FROM missions ORDER BY created_at DESC LIMIT ?")
                .bind(limit.clamp(1, 500))
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| VexelynError::Storage(format!("invalid mission row: {error}")))
            })
            .collect()
    }

    pub async fn set_mission_status(
        &self,
        id: &MissionId,
        status: MissionStatus,
    ) -> Result<Mission> {
        let mut mission = self.get_mission(id).await?;
        mission.status = status;
        if status == MissionStatus::Running && mission.started_at.is_none() {
            mission.started_at = Some(Utc::now());
        }
        if status.is_terminal() {
            mission.completed_at = Some(Utc::now());
        }
        self.upsert_mission(&mission).await?;
        Ok(mission)
    }

    pub async fn replace_tasks(&self, mission_id: &MissionId, tasks: &[Task]) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("DELETE FROM tasks WHERE mission_id = ?")
            .bind(mission_id.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        for task in tasks {
            if task.mission_id != *mission_id {
                return Err(VexelynError::Validation(
                    "task belongs to another mission".to_owned(),
                ));
            }
            sqlx::query(
                "INSERT INTO tasks (id, mission_id, workspace_id, status, priority, data, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(task.id.as_str())
            .bind(task.mission_id.as_str())
            .bind(task.workspace_id.as_str())
            .bind(task_status(task.status))
            .bind(priority(task.priority))
            .bind(serde_json::to_string(task)?)
            .bind(time(task.created_at))
            .bind(time(task.created_at))
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        }
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }

    pub async fn upsert_task(&self, task: &Task) -> Result<()> {
        sqlx::query(
            "INSERT INTO tasks (id, mission_id, workspace_id, status, priority, data, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               priority = excluded.priority,
               data = excluded.data,
               updated_at = excluded.updated_at",
        )
        .bind(task.id.as_str())
        .bind(task.mission_id.as_str())
        .bind(task.workspace_id.as_str())
        .bind(task_status(task.status))
        .bind(priority(task.priority))
        .bind(serde_json::to_string(task)?)
        .bind(time(task.created_at))
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_task(&self, id: &TaskId) -> Result<Task> {
        let row: Option<(String,)> = sqlx::query_as("SELECT data FROM tasks WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let (data,) = row.ok_or_else(|| VexelynError::NotFound(format!("task {id}")))?;
        serde_json::from_str(&data)
            .map_err(|error| VexelynError::Storage(format!("invalid task row: {error}")))
    }

    pub async fn list_tasks(&self, mission_id: &MissionId) -> Result<Vec<Task>> {
        let rows: Vec<(String,)> = sqlx::query_as(
            "SELECT data FROM tasks WHERE mission_id = ? ORDER BY priority DESC, created_at ASC",
        )
        .bind(mission_id.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        rows.into_iter()
            .map(|(data,)| {
                serde_json::from_str(&data)
                    .map_err(|error| VexelynError::Storage(format!("invalid task row: {error}")))
            })
            .collect()
    }

    pub async fn record_attempt(
        &self,
        task_id: &TaskId,
        attempt: u32,
        status: &str,
        error: Option<&str>,
        started_at: chrono::DateTime<Utc>,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO task_attempts (task_id, attempt, status, error, started_at, finished_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(task_id.as_str())
        .bind(attempt as i64)
        .bind(status)
        .bind(error)
        .bind(time(started_at))
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    /// Called once at boot. In-flight work is not blindly replayed: idempotent
    /// tasks become ready, non-idempotent tasks become `uncertain`, and their
    /// mission is paused so the user can inspect the real external state.
    pub async fn recover_interrupted_work(&self) -> Result<usize> {
        let missions = self.list_missions(500).await?;
        let mut recovered = 0usize;
        for mut mission in missions {
            if !matches!(
                mission.status,
                MissionStatus::Running | MissionStatus::WaitingApproval
            ) {
                continue;
            }
            let tasks = self.list_tasks(&mission.id).await?;
            let mut any_uncertain = false;
            for mut task in tasks {
                if matches!(
                    task.status,
                    TaskStatus::Running | TaskStatus::WaitingApproval | TaskStatus::Ready
                ) {
                    if task.idempotent {
                        task.status = TaskStatus::Ready;
                        task.started_at = None;
                    } else {
                        task.status = TaskStatus::Uncertain;
                        task.error = Some(
                            "process restarted while a non-idempotent action was in flight; verify the external state"
                                .to_owned(),
                        );
                        any_uncertain = true;
                    }
                    self.upsert_task(&task).await?;
                    recovered += 1;
                }
            }
            mission.status = MissionStatus::Paused;
            mission.metadata = serde_json::json!({
                "recovered_at": Utc::now().to_rfc3339(),
                "uncertain_tasks": any_uncertain,
            });
            self.upsert_mission(&mission).await?;
        }
        Ok(recovered)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vexelyn_domain::ids::WorkspaceId;
    use vexelyn_domain::mission::{MissionMode, TaskPriority};

    fn task(mission: &Mission, title: &str) -> Task {
        Task {
            id: TaskId::new(),
            mission_id: mission.id.clone(),
            workspace_id: mission.workspace_id.clone(),
            parent_id: None,
            agent_id: None,
            title: title.to_owned(),
            description: String::new(),
            required_capabilities: Vec::new(),
            model: None,
            permissions: Vec::new(),
            budget_used_usd: 0.0,
            status: TaskStatus::Pending,
            priority: TaskPriority::Normal,
            dependencies: Vec::new(),
            inputs: serde_json::Value::Null,
            expected_output: String::new(),
            output: None,
            attempts: 0,
            max_attempts: 2,
            idempotent: true,
            timeout_seconds: 60,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            error: None,
        }
    }

    #[tokio::test]
    async fn mission_and_tasks_round_trip() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let mut mission = Mission::new(workspace.id, "Demo", "Do the demo", MissionMode::Balanced);
        mission.status = MissionStatus::Ready;
        db.upsert_mission(&mission).await.unwrap();
        let tasks = vec![task(&mission, "a"), task(&mission, "b")];
        db.replace_tasks(&mission.id, &tasks).await.unwrap();
        assert_eq!(db.list_tasks(&mission.id).await.unwrap().len(), 2);
        assert_eq!(db.list_missions(10).await.unwrap().len(), 1);
        let _ = WorkspaceId::new();
    }

    #[tokio::test]
    async fn recovery_pauses_mission_and_flags_non_idempotent() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let mut mission = Mission::new(workspace.id, "Demo", "Do it", MissionMode::Balanced);
        mission.status = MissionStatus::Running;
        db.upsert_mission(&mission).await.unwrap();
        let mut t1 = task(&mission, "idem");
        t1.status = TaskStatus::Running;
        let mut t2 = task(&mission, "non-idem");
        t2.status = TaskStatus::Running;
        t2.idempotent = false;
        db.replace_tasks(&mission.id, &[t1, t2]).await.unwrap();
        assert_eq!(db.recover_interrupted_work().await.unwrap(), 2);
        let tasks = db.list_tasks(&mission.id).await.unwrap();
        assert!(tasks.iter().any(|t| t.status == TaskStatus::Uncertain));
        assert_eq!(
            db.get_mission(&mission.id).await.unwrap().status,
            MissionStatus::Paused
        );
    }
}
