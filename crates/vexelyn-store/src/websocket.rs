//! Persisted WebSocket session metadata (no secrets stored).

use chrono::{DateTime, Utc};
use vexelyn_domain::error::Result;

use crate::db::{Database, db_err, time};

#[derive(Debug, Clone, serde::Serialize)]
pub struct WsSessionRecord {
    pub id: String,
    pub workspace_id: String,
    pub app_id: Option<String>,
    pub url: String,
    pub headers: serde_json::Value,
    pub status: String,
    pub messages_sent: i64,
    pub messages_received: i64,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
}

fn row_record(row: &sqlx::sqlite::SqliteRow) -> WsSessionRecord {
    use sqlx::Row;
    WsSessionRecord {
        id: row.get("id"),
        workspace_id: row.get("workspace_id"),
        app_id: row.get("app_id"),
        url: row.get("url"),
        headers: serde_json::from_str(&row.get::<String, _>("headers")).unwrap_or_default(),
        status: row.get("status"),
        messages_sent: row.get("messages_sent"),
        messages_received: row.get("messages_received"),
        last_error: row.get("last_error"),
        created_at: row
            .get::<String, _>("created_at")
            .parse()
            .unwrap_or_else(|_| Utc::now()),
        updated_at: row
            .get::<String, _>("updated_at")
            .parse()
            .unwrap_or_else(|_| Utc::now()),
        closed_at: row
            .get::<Option<String>, _>("closed_at")
            .and_then(|value| value.parse().ok()),
    }
}

impl Database {
    pub async fn save_ws_session(&self, record: &WsSessionRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO ws_sessions
               (id, workspace_id, app_id, url, headers, status, messages_sent,
                messages_received, last_error, created_at, updated_at, closed_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
               status=excluded.status, messages_sent=excluded.messages_sent,
               messages_received=excluded.messages_received,
               last_error=excluded.last_error, updated_at=excluded.updated_at,
               closed_at=excluded.closed_at",
        )
        .bind(&record.id)
        .bind(&record.workspace_id)
        .bind(&record.app_id)
        .bind(&record.url)
        .bind(record.headers.to_string())
        .bind(&record.status)
        .bind(record.messages_sent)
        .bind(record.messages_received)
        .bind(&record.last_error)
        .bind(time(record.created_at))
        .bind(time(record.updated_at))
        .bind(record.closed_at.map(time))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn ws_sessions(&self, workspace_id: &str) -> Result<Vec<WsSessionRecord>> {
        let rows = sqlx::query(
            "SELECT * FROM ws_sessions WHERE workspace_id = ? ORDER BY created_at DESC LIMIT 100",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.iter().map(row_record).collect())
    }

    pub async fn get_ws_session(&self, id: &str) -> Result<WsSessionRecord> {
        let row = sqlx::query("SELECT * FROM ws_sessions WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(|row| row_record(&row)).ok_or_else(|| {
            vexelyn_domain::error::VexelynError::NotFound(format!("ws session {id}"))
        })
    }
}
