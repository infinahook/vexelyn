//! SSH hosts and execution history (secrets stay in the Vault).

use chrono::{DateTime, Utc};
use vexelyn_domain::error::Result;

use crate::db::{Database, db_err, time};

#[derive(Debug, Clone, serde::Serialize)]
pub struct SshHostRecord {
    pub id: String,
    pub workspace_id: String,
    pub label: String,
    pub host: String,
    pub port: i64,
    pub username: String,
    pub key_ref: Option<String>,
    pub known_hosts: String,
    pub allowed_commands: Vec<String>,
    pub permissions: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SshExecutionRecord {
    pub id: String,
    pub host_id: String,
    pub workspace_id: String,
    pub command: String,
    pub exit_code: Option<i64>,
    pub duration_ms: i64,
    pub success: bool,
    pub error: Option<String>,
    pub stdout_tail: String,
    pub stderr_tail: String,
    pub created_at: DateTime<Utc>,
}

fn row_host(row: &sqlx::sqlite::SqliteRow) -> SshHostRecord {
    use sqlx::Row;
    SshHostRecord {
        id: row.get("id"),
        workspace_id: row.get("workspace_id"),
        label: row.get("label"),
        host: row.get("host"),
        port: row.get("port"),
        username: row.get("username"),
        key_ref: row.get("key_ref"),
        known_hosts: row.get("known_hosts"),
        allowed_commands: serde_json::from_str(&row.get::<String, _>("allowed_commands"))
            .unwrap_or_default(),
        permissions: serde_json::from_str(&row.get::<String, _>("permissions")).unwrap_or_default(),
        created_at: row
            .get::<String, _>("created_at")
            .parse()
            .unwrap_or_else(|_| Utc::now()),
        updated_at: row
            .get::<String, _>("updated_at")
            .parse()
            .unwrap_or_else(|_| Utc::now()),
    }
}

impl Database {
    pub async fn save_ssh_host(&self, host: &SshHostRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO ssh_hosts
               (id, workspace_id, label, host, port, username, key_ref, known_hosts,
                allowed_commands, permissions, created_at, updated_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
               label=excluded.label, host=excluded.host, port=excluded.port,
               username=excluded.username, key_ref=excluded.key_ref,
               known_hosts=excluded.known_hosts, allowed_commands=excluded.allowed_commands,
               permissions=excluded.permissions, updated_at=excluded.updated_at",
        )
        .bind(&host.id)
        .bind(&host.workspace_id)
        .bind(&host.label)
        .bind(&host.host)
        .bind(host.port)
        .bind(&host.username)
        .bind(&host.key_ref)
        .bind(&host.known_hosts)
        .bind(serde_json::to_string(&host.allowed_commands).unwrap_or_else(|_| "[]".to_owned()))
        .bind(serde_json::to_string(&host.permissions).unwrap_or_else(|_| "[]".to_owned()))
        .bind(time(host.created_at))
        .bind(time(host.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn ssh_hosts(&self, workspace_id: &str) -> Result<Vec<SshHostRecord>> {
        let rows = sqlx::query("SELECT * FROM ssh_hosts WHERE workspace_id = ? ORDER BY label ASC")
            .bind(workspace_id)
            .fetch_all(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(rows.iter().map(row_host).collect())
    }

    pub async fn get_ssh_host(&self, id: &str) -> Result<SshHostRecord> {
        let row = sqlx::query("SELECT * FROM ssh_hosts WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(|row| row_host(&row))
            .ok_or_else(|| vexelyn_domain::error::VexelynError::NotFound(format!("ssh host {id}")))
    }

    pub async fn delete_ssh_host(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM ssh_hosts WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn save_ssh_execution(&self, execution: &SshExecutionRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO ssh_executions
               (id, host_id, workspace_id, command, exit_code, duration_ms, success, error,
                stdout_tail, stderr_tail, created_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&execution.id)
        .bind(&execution.host_id)
        .bind(&execution.workspace_id)
        .bind(&execution.command)
        .bind(execution.exit_code)
        .bind(execution.duration_ms)
        .bind(i64::from(execution.success))
        .bind(&execution.error)
        .bind(&execution.stdout_tail)
        .bind(&execution.stderr_tail)
        .bind(time(execution.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn ssh_executions(&self, host_id: &str) -> Result<Vec<SshExecutionRecord>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT * FROM ssh_executions WHERE host_id = ? ORDER BY created_at DESC LIMIT 50",
        )
        .bind(host_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| SshExecutionRecord {
                id: row.get("id"),
                host_id: row.get("host_id"),
                workspace_id: row.get("workspace_id"),
                command: row.get("command"),
                exit_code: row.get("exit_code"),
                duration_ms: row.get("duration_ms"),
                success: row.get::<i64, _>("success") != 0,
                error: row.get("error"),
                stdout_tail: row.get("stdout_tail"),
                stderr_tail: row.get("stderr_tail"),
                created_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
            })
            .collect())
    }
}
