//! Terminal command center persistence.
//!
//! Sessions, typed commands and bounded replay buffers are stored so the
//! Studio can list, search and replay what happened without keeping the PTY
//! alive. Only command text and terminal output are stored: environment
//! variables, credentials and process arguments are never persisted here.

use chrono::{DateTime, Utc};
use uuid::Uuid;
use vexelyn_domain::error::Result;

use crate::db::{Database, db_err, parse_time, time};

/// Persisted metadata for one terminal session.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TerminalSessionFile {
    pub id: String,
    pub workspace_id: String,
    pub title: String,
    pub shell: String,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
}

/// One command typed into a terminal session.
#[derive(Debug, Clone, serde::Serialize)]
pub struct TerminalCommandFile {
    pub id: String,
    pub session_id: String,
    pub command: String,
    pub created_at: DateTime<Utc>,
}

fn row_session(row: &sqlx::sqlite::SqliteRow) -> TerminalSessionFile {
    use sqlx::Row;
    TerminalSessionFile {
        id: row.get("id"),
        workspace_id: row.get("workspace_id"),
        title: row.get("title"),
        shell: row.get("shell"),
        cwd: row.get("cwd"),
        cols: row.get::<i64, _>("cols").clamp(0, u16::MAX as i64) as u16,
        rows: row.get::<i64, _>("rows").clamp(0, u16::MAX as i64) as u16,
        status: row.get("status"),
        created_at: row
            .get::<String, _>("created_at")
            .parse()
            .unwrap_or_default(),
        updated_at: row
            .get::<String, _>("updated_at")
            .parse()
            .unwrap_or_default(),
        closed_at: row
            .get::<Option<String>, _>("closed_at")
            .and_then(|value| value.parse().ok()),
    }
}

impl Database {
    pub async fn terminal_open_session(&self, file: &TerminalSessionFile) -> Result<()> {
        sqlx::query(
            "INSERT INTO terminal_sessions
               (id, workspace_id, title, shell, cwd, cols, rows, status, created_at, updated_at, closed_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO NOTHING",
        )
        .bind(&file.id)
        .bind(&file.workspace_id)
        .bind(&file.title)
        .bind(&file.shell)
        .bind(&file.cwd)
        .bind(file.cols as i64)
        .bind(file.rows as i64)
        .bind(&file.status)
        .bind(time(file.created_at))
        .bind(time(file.updated_at))
        .bind(file.closed_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    /// Update only the mutable fields of a session; unknown ids are ignored.
    pub async fn terminal_touch_session(
        &self,
        id: &str,
        title: Option<&str>,
        cwd: Option<&str>,
        cols: Option<u16>,
        rows: Option<u16>,
        status: Option<&str>,
    ) -> Result<()> {
        let now = time(Utc::now());
        if let Some(title) = title {
            sqlx::query("UPDATE terminal_sessions SET title = ?, updated_at = ? WHERE id = ?")
                .bind(title)
                .bind(&now)
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        }
        if let Some(cwd) = cwd {
            sqlx::query("UPDATE terminal_sessions SET cwd = ?, updated_at = ? WHERE id = ?")
                .bind(cwd)
                .bind(&now)
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        }
        if cols.is_some() || rows.is_some() {
            sqlx::query(
                "UPDATE terminal_sessions
                 SET cols = COALESCE(?, cols), rows = COALESCE(?, rows), updated_at = ?
                 WHERE id = ?",
            )
            .bind(cols.map(|value| value as i64))
            .bind(rows.map(|value| value as i64))
            .bind(&now)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        }
        if let Some(status) = status {
            sqlx::query("UPDATE terminal_sessions SET status = ?, updated_at = ? WHERE id = ?")
                .bind(status)
                .bind(&now)
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(db_err)?;
        }
        Ok(())
    }

    pub async fn terminal_close_session(&self, id: &str) -> Result<()> {
        let now = time(Utc::now());
        sqlx::query(
            "UPDATE terminal_sessions
             SET status = 'closed', updated_at = ?, closed_at = ?
             WHERE id = ? AND status != 'closed'",
        )
        .bind(&now)
        .bind(&now)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn terminal_record_command(&self, session_id: &str, command: &str) -> Result<String> {
        let id = Uuid::now_v7().to_string();
        sqlx::query(
            "INSERT INTO terminal_commands (id, session_id, command, created_at)
             VALUES (?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(session_id)
        .bind(command)
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(id)
    }

    pub async fn terminal_commands(
        &self,
        session_id: &str,
        limit: i64,
    ) -> Result<Vec<TerminalCommandFile>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT id, session_id, command, created_at FROM terminal_commands
             WHERE session_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(session_id)
        .bind(limit.clamp(1, 1000))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| TerminalCommandFile {
                id: row.get("id"),
                session_id: row.get("session_id"),
                command: row.get("command"),
                created_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_default(),
            })
            .collect())
    }

    pub async fn terminal_sessions(
        &self,
        workspace_id: &str,
        limit: i64,
    ) -> Result<Vec<TerminalSessionFile>> {
        let rows = sqlx::query(
            "SELECT * FROM terminal_sessions
             WHERE workspace_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(workspace_id)
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.iter().map(row_session).collect())
    }

    /// Search typed commands across sessions of one workspace.
    pub async fn terminal_search_commands(
        &self,
        workspace_id: &str,
        query: &str,
        limit: i64,
    ) -> Result<Vec<TerminalCommandFile>> {
        use sqlx::Row;
        let needle = format!("%{}%", query.to_lowercase());
        let rows = sqlx::query(
            "SELECT c.id, c.session_id, c.command, c.created_at
             FROM terminal_commands c
             JOIN terminal_sessions s ON s.id = c.session_id
             WHERE s.workspace_id = ? AND lower(c.command) LIKE ?
             ORDER BY c.created_at DESC LIMIT ?",
        )
        .bind(workspace_id)
        .bind(needle)
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| TerminalCommandFile {
                id: row.get("id"),
                session_id: row.get("session_id"),
                command: row.get("command"),
                created_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_default(),
            })
            .collect())
    }

    pub async fn terminal_save_recording(&self, session_id: &str, bytes: &[u8]) -> Result<()> {
        sqlx::query(
            "INSERT INTO terminal_recordings (session_id, bytes, size, updated_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(session_id) DO UPDATE SET
               bytes = excluded.bytes,
               size = excluded.size,
               updated_at = excluded.updated_at",
        )
        .bind(session_id)
        .bind(bytes.to_vec())
        .bind(bytes.len() as i64)
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn terminal_recording(&self, session_id: &str) -> Result<Option<Vec<u8>>> {
        use sqlx::Row;
        let row = sqlx::query("SELECT bytes FROM terminal_recordings WHERE session_id = ?")
            .bind(session_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(|row| row.get::<Vec<u8>, _>("bytes")))
    }

    pub async fn terminal_recording_size(&self, session_id: &str) -> Result<Option<i64>> {
        use sqlx::Row;
        let row = sqlx::query("SELECT size FROM terminal_recordings WHERE session_id = ?")
            .bind(session_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(row.map(|row| row.get::<i64, _>("size")))
    }

    /// Delete a session and every row that belongs to it.
    pub async fn terminal_delete_session(&self, id: &str) -> Result<()> {
        let mut tx = self.pool.begin().await.map_err(db_err)?;
        sqlx::query("DELETE FROM terminal_commands WHERE session_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM terminal_recordings WHERE session_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM terminal_sessions WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
        tx.commit().await.map_err(db_err)?;
        Ok(())
    }
}

/// Parse a RFC3339 timestamp coming from the API layer.
pub fn parse_timestamp(value: &str) -> Result<DateTime<Utc>> {
    parse_time(value)
}
