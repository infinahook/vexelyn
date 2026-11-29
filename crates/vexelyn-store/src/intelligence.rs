//! Cognitive-core persistence: goal specifications, versioned plans,
//! evidence-based verifications and bounded repair records.
//!
//! All of this is additive: missions, tasks and executions keep their existing
//! shape, and the rows here are the audit trail of *why* the engine acted.

use chrono::{DateTime, Utc};
use uuid::Uuid;
use vexelyn_domain::error::Result;

use crate::db::{Database, db_err, time};

#[derive(Debug, Clone, serde::Serialize)]
pub struct MissionGoalFile {
    pub mission_id: String,
    pub workspace_id: String,
    pub spec: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PlanVersionFile {
    pub id: String,
    pub mission_id: String,
    pub version: i64,
    pub plan: serde_json::Value,
    pub rationale: String,
    pub estimated_tokens: i64,
    pub estimated_cost_usd: f64,
    pub source: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MissionVerificationFile {
    pub id: String,
    pub mission_id: String,
    pub task_id: Option<String>,
    pub state: String,
    pub reason: String,
    pub evidence: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MissionRepairFile {
    pub id: String,
    pub mission_id: String,
    pub task_id: String,
    pub attempt: i64,
    pub strategy: String,
    pub error: String,
    pub outcome: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn parse_time(value: &str) -> DateTime<Utc> {
    value.parse().unwrap_or_else(|_| Utc::now())
}

impl Database {
    pub async fn save_mission_goal(
        &self,
        mission_id: &str,
        workspace_id: &str,
        spec: &serde_json::Value,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO mission_goals (mission_id, workspace_id, spec, created_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(mission_id) DO UPDATE SET spec = excluded.spec",
        )
        .bind(mission_id)
        .bind(workspace_id)
        .bind(spec.to_string())
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn mission_goal(&self, mission_id: &str) -> Result<Option<MissionGoalFile>> {
        use sqlx::Row;
        let row = sqlx::query("SELECT * FROM mission_goals WHERE mission_id = ?")
            .bind(mission_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(|row| MissionGoalFile {
            mission_id: row.get("mission_id"),
            workspace_id: row.get("workspace_id"),
            spec: serde_json::from_str(&row.get::<String, _>("spec"))
                .unwrap_or(serde_json::Value::Null),
            created_at: parse_time(&row.get::<String, _>("created_at")),
        }))
    }

    /// Append a plan version; the version number is assigned monotonically.
    pub async fn save_plan_version(
        &self,
        mission_id: &str,
        plan: &serde_json::Value,
        rationale: &str,
        estimated_tokens: u64,
        estimated_cost_usd: f64,
        source: &str,
    ) -> Result<PlanVersionFile> {
        use sqlx::Row;
        let next: i64 = sqlx::query(
            "SELECT COALESCE(MAX(version), 0) + 1 AS next FROM mission_plans WHERE mission_id = ?",
        )
        .bind(mission_id)
        .fetch_one(&self.pool)
        .await
        .map_err(db_err)?
        .get("next");
        let file = PlanVersionFile {
            id: Uuid::now_v7().to_string(),
            mission_id: mission_id.to_owned(),
            version: next,
            plan: plan.clone(),
            rationale: rationale.to_owned(),
            estimated_tokens: estimated_tokens as i64,
            estimated_cost_usd,
            source: source.to_owned(),
            created_at: Utc::now(),
        };
        sqlx::query(
            "INSERT INTO mission_plans
               (id, mission_id, version, plan, rationale, estimated_tokens, estimated_cost_usd, source, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&file.id)
        .bind(&file.mission_id)
        .bind(file.version)
        .bind(file.plan.to_string())
        .bind(&file.rationale)
        .bind(file.estimated_tokens)
        .bind(file.estimated_cost_usd)
        .bind(&file.source)
        .bind(time(file.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(file)
    }

    pub async fn plan_versions(&self, mission_id: &str) -> Result<Vec<PlanVersionFile>> {
        use sqlx::Row;
        let rows =
            sqlx::query("SELECT * FROM mission_plans WHERE mission_id = ? ORDER BY version ASC")
                .bind(mission_id)
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| PlanVersionFile {
                id: row.get("id"),
                mission_id: row.get("mission_id"),
                version: row.get("version"),
                plan: serde_json::from_str(&row.get::<String, _>("plan"))
                    .unwrap_or(serde_json::Value::Null),
                rationale: row.get("rationale"),
                estimated_tokens: row.get("estimated_tokens"),
                estimated_cost_usd: row.get("estimated_cost_usd"),
                source: row.get("source"),
                created_at: parse_time(&row.get::<String, _>("created_at")),
            })
            .collect())
    }

    pub async fn save_verification(
        &self,
        mission_id: &str,
        task_id: Option<&str>,
        state: &str,
        reason: &str,
        evidence: &serde_json::Value,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO mission_verifications
               (id, mission_id, task_id, state, reason, evidence, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(mission_id)
        .bind(task_id)
        .bind(state)
        .bind(reason)
        .bind(evidence.to_string())
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn mission_verifications(
        &self,
        mission_id: &str,
    ) -> Result<Vec<MissionVerificationFile>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT * FROM mission_verifications WHERE mission_id = ? ORDER BY created_at ASC",
        )
        .bind(mission_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| MissionVerificationFile {
                id: row.get("id"),
                mission_id: row.get("mission_id"),
                task_id: row.get("task_id"),
                state: row.get("state"),
                reason: row.get("reason"),
                evidence: serde_json::from_str(&row.get::<String, _>("evidence"))
                    .unwrap_or(serde_json::Value::Null),
                created_at: parse_time(&row.get::<String, _>("created_at")),
            })
            .collect())
    }

    pub async fn save_repair(
        &self,
        mission_id: &str,
        task_id: &str,
        attempt: i64,
        strategy: &str,
        error: &str,
    ) -> Result<String> {
        let id = Uuid::now_v7().to_string();
        let now = time(Utc::now());
        sqlx::query(
            "INSERT INTO mission_repairs
               (id, mission_id, task_id, attempt, strategy, error, outcome, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, NULL, ?, ?)",
        )
        .bind(&id)
        .bind(mission_id)
        .bind(task_id)
        .bind(attempt)
        .bind(strategy)
        .bind(error)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(id)
    }

    /// Close every still-open repair row for a task (used when an approval
    /// resume completes or fails the task outside the main loop).
    pub async fn finish_repairs_for_task(
        &self,
        mission_id: &str,
        task_id: &str,
        outcome: &str,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE mission_repairs SET outcome = ?, updated_at = ?
             WHERE mission_id = ? AND task_id = ? AND outcome IS NULL",
        )
        .bind(outcome)
        .bind(time(Utc::now()))
        .bind(mission_id)
        .bind(task_id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn finish_repair(&self, id: &str, outcome: &str) -> Result<()> {
        sqlx::query("UPDATE mission_repairs SET outcome = ?, updated_at = ? WHERE id = ?")
            .bind(outcome)
            .bind(time(Utc::now()))
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn mission_repairs(&self, mission_id: &str) -> Result<Vec<MissionRepairFile>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT * FROM mission_repairs WHERE mission_id = ? ORDER BY created_at ASC",
        )
        .bind(mission_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| MissionRepairFile {
                id: row.get("id"),
                mission_id: row.get("mission_id"),
                task_id: row.get("task_id"),
                attempt: row.get("attempt"),
                strategy: row.get("strategy"),
                error: row.get("error"),
                outcome: row.get("outcome"),
                created_at: parse_time(&row.get::<String, _>("created_at")),
                updated_at: parse_time(&row.get::<String, _>("updated_at")),
            })
            .collect())
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MissionEventFile {
    pub sequence: i64,
    pub kind: String,
    pub level: String,
    pub task_id: Option<String>,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

impl Database {
    /// Events attached to one mission, oldest first. Used to build the mission
    /// timeline together with plan versions, verifications and repairs.
    pub async fn mission_events(
        &self,
        mission_id: &str,
        limit: i64,
    ) -> Result<Vec<MissionEventFile>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT sequence, kind, level, task_id, data, created_at FROM events
             WHERE mission_id = ? ORDER BY sequence ASC LIMIT ?",
        )
        .bind(mission_id)
        .bind(limit.clamp(1, 2000))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| MissionEventFile {
                sequence: row.get("sequence"),
                kind: row.get("kind"),
                level: row.get("level"),
                task_id: row.get("task_id"),
                payload: serde_json::from_str(&row.get::<String, _>("data"))
                    .unwrap_or(serde_json::Value::Null),
                created_at: parse_time(&row.get::<String, _>("created_at")),
            })
            .collect())
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ArbitrationFile {
    pub id: String,
    pub mission_id: String,
    pub task_a: String,
    pub task_b: String,
    pub decision: String,
    pub rationale: String,
    pub evidence: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

impl Database {
    pub async fn save_arbitration(
        &self,
        mission_id: &str,
        task_a: &str,
        task_b: &str,
        decision: &str,
        rationale: &str,
        evidence: &serde_json::Value,
    ) -> Result<ArbitrationFile> {
        let file = ArbitrationFile {
            id: Uuid::now_v7().to_string(),
            mission_id: mission_id.to_owned(),
            task_a: task_a.to_owned(),
            task_b: task_b.to_owned(),
            decision: decision.to_owned(),
            rationale: rationale.to_owned(),
            evidence: evidence.clone(),
            created_at: Utc::now(),
        };
        sqlx::query(
            "INSERT INTO mission_arbitrations
               (id, mission_id, task_a, task_b, decision, rationale, evidence, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&file.id)
        .bind(&file.mission_id)
        .bind(&file.task_a)
        .bind(&file.task_b)
        .bind(&file.decision)
        .bind(&file.rationale)
        .bind(file.evidence.to_string())
        .bind(time(file.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(file)
    }

    pub async fn mission_arbitrations(&self, mission_id: &str) -> Result<Vec<ArbitrationFile>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT * FROM mission_arbitrations WHERE mission_id = ? ORDER BY created_at ASC",
        )
        .bind(mission_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| ArbitrationFile {
                id: row.get("id"),
                mission_id: row.get("mission_id"),
                task_a: row.get("task_a"),
                task_b: row.get("task_b"),
                decision: row.get("decision"),
                rationale: row.get("rationale"),
                evidence: serde_json::from_str(&row.get::<String, _>("evidence"))
                    .unwrap_or(serde_json::Value::Null),
                created_at: parse_time(&row.get::<String, _>("created_at")),
            })
            .collect())
    }
}
