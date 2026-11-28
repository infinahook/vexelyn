use chrono::{DateTime, Utc};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use std::path::Path;
use std::time::Duration;
use syntara_domain::error::{Result, SyntaraError};
use syntara_domain::ids::WorkspaceId;
use syntara_domain::workspace::Workspace;

#[derive(Clone)]
pub struct Database {
    pub(crate) pool: SqlitePool,
}

pub(crate) fn db_err(error: sqlx::Error) -> SyntaraError {
    match error {
        sqlx::Error::RowNotFound => SyntaraError::NotFound("row".to_owned()),
        sqlx::Error::Database(database) if database.code().as_deref() == Some("2067") => {
            SyntaraError::Conflict("unique constraint violated".to_owned())
        }
        other => SyntaraError::Storage(other.to_string()),
    }
}

pub(crate) fn parse_time(value: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|error| SyntaraError::Storage(format!("invalid timestamp in database: {error}")))
}

pub(crate) fn time(value: DateTime<Utc>) -> String {
    value.to_rfc3339()
}

impl Database {
    pub async fn connect(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .foreign_keys(true)
            .busy_timeout(Duration::from_secs(15));
        let pool = SqlitePoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await
            .map_err(db_err)?;
        let database = Self { pool };
        database.migrate().await?;
        Ok(database)
    }

    pub async fn connect_memory() -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(":memory:")
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(db_err)?;
        let database = Self { pool };
        database.migrate().await?;
        Ok(database)
    }

    pub async fn migrate(&self) -> Result<()> {
        sqlx::migrate!("./migrations")
            .run(&self.pool)
            .await
            .map_err(|error| SyntaraError::Storage(format!("migration failed: {error}")))?;
        Ok(())
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    pub async fn health(&self) -> Result<()> {
        sqlx::query("SELECT 1")
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    /// Create the default workspace if none exists. Safe to call on every boot.
    pub async fn ensure_workspace(&self, name: &str) -> Result<Workspace> {
        if let Some(workspace) = self.first_workspace().await? {
            return Ok(workspace);
        }
        let workspace = Workspace::new(name);
        sqlx::query(
            "INSERT INTO workspaces (id, name, created_at, updated_at) VALUES (?, ?, ?, ?)",
        )
        .bind(workspace.id.as_str())
        .bind(&workspace.name)
        .bind(time(workspace.created_at))
        .bind(time(workspace.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(workspace)
    }

    pub async fn create_workspace(&self, name: &str) -> Result<Workspace> {
        let workspace = Workspace::new(name);
        sqlx::query(
            "INSERT INTO workspaces (id, name, created_at, updated_at) VALUES (?, ?, ?, ?)",
        )
        .bind(workspace.id.as_str())
        .bind(&workspace.name)
        .bind(time(workspace.created_at))
        .bind(time(workspace.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(workspace)
    }

    pub async fn first_workspace(&self) -> Result<Option<Workspace>> {
        let row: Option<(String, String, String, String)> = sqlx::query_as(
            "SELECT id, name, created_at, updated_at FROM workspaces ORDER BY created_at LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;
        row.map(|(id, name, created_at, updated_at)| {
            Ok(Workspace {
                id: WorkspaceId::from(id),
                name,
                created_at: parse_time(&created_at)?,
                updated_at: parse_time(&updated_at)?,
            })
        })
        .transpose()
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let row: Option<(String,)> = sqlx::query_as("SELECT value FROM settings WHERE key = ?")
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(|(value,)| {
            serde_json::from_str(&value)
                .map_err(|error| SyntaraError::Storage(format!("invalid setting {key}: {error}")))
        })
        .transpose()
    }

    pub async fn set_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        sqlx::query(
            "INSERT INTO settings (key, value, updated_at) VALUES (?, ?, ?)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        )
        .bind(key)
        .bind(value.to_string())
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn all_settings(&self) -> Result<serde_json::Map<String, serde_json::Value>> {
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT key, value FROM settings ORDER BY key")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        let mut map = serde_json::Map::new();
        for (key, value) in rows {
            map.insert(
                key,
                serde_json::from_str(&value).unwrap_or(serde_json::Value::String(value)),
            );
        }
        Ok(map)
    }

    /// Validate a backup without modifying it. Opens read-only/immutable,
    /// checks SQLite integrity and verifies that the VEXELYN schema exists.
    pub async fn verify_backup(path: &Path) -> Result<()> {
        if !path.exists() {
            return Err(SyntaraError::NotFound(format!(
                "backup not found: {}",
                path.display()
            )));
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .read_only(true)
            .immutable(true);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .map_err(db_err)?;
        let integrity: String = sqlx::query_scalar("PRAGMA integrity_check")
            .fetch_one(&pool)
            .await
            .map_err(db_err)?;
        if integrity != "ok" {
            pool.close().await;
            return Err(SyntaraError::Validation(format!(
                "backup integrity check failed: {integrity}"
            )));
        }
        let tables: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('agents','missions','workflows','audit_events')",
        )
        .fetch_one(&pool)
        .await
        .map_err(db_err)?;
        if tables < 4 {
            pool.close().await;
            return Err(SyntaraError::Validation(
                "backup does not contain the VEXELYN schema".to_owned(),
            ));
        }
        pool.close().await;
        Ok(())
    }

    pub async fn backup_to(&self, path: &Path) -> Result<()> {
        if path.exists() {
            return Err(SyntaraError::Conflict(format!(
                "backup target already exists: {}",
                path.display()
            )));
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let sql = format!(
            "VACUUM INTO '{}'",
            path.display().to_string().replace('\'', "''")
        );
        sqlx::query(&sql)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn migrates_and_creates_one_workspace() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let again = db.ensure_workspace("Test").await.unwrap();
        assert_eq!(workspace.id, again.id);
        assert_eq!(db.first_workspace().await.unwrap().unwrap().name, "Test");
    }

    #[tokio::test]
    async fn agent_messages_can_be_read_and_marked() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::connect(&dir.path().join("syntara.db"))
            .await
            .unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        db.save_agent_message(
            "m1",
            &workspace.id.to_string(),
            "user",
            "agent-1",
            None,
            "hello",
        )
        .await
        .unwrap();
        let messages = db.list_agent_messages("agent-1", 10).await.unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0]["body"], "hello");
        assert_eq!(messages[0]["read"], false);
        assert_eq!(db.mark_agent_messages_read("agent-1").await.unwrap(), 1);
        let messages = db.list_agent_messages("agent-1", 10).await.unwrap();
        assert_eq!(messages[0]["read"], true);
    }

    #[tokio::test]
    async fn backup_can_be_verified_read_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("syntara.db");
        let db = Database::connect(&path).await.unwrap();
        db.ensure_workspace("Test").await.unwrap();
        let backup = dir.path().join("backup.db");
        db.backup_to(&backup).await.unwrap();
        Database::verify_backup(&backup).await.unwrap();
        let bad = dir.path().join("bad.db");
        std::fs::write(&bad, b"not a database").unwrap();
        assert!(Database::verify_backup(&bad).await.is_err());
    }

    #[tokio::test]
    async fn settings_round_trip() {
        let db = Database::connect_memory().await.unwrap();
        db.set_setting("theme", &serde_json::json!("dark"))
            .await
            .unwrap();
        assert_eq!(
            db.get_setting("theme").await.unwrap(),
            Some(serde_json::json!("dark"))
        );
    }
    #[tokio::test]
    async fn legacy_conversation_is_assigned_to_initial_branch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("legacy.db");
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .foreign_keys(true);
        let pool = SqlitePool::connect_with(options).await.unwrap();
        for sql in [
            include_str!("../migrations/0001_init.sql"),
            include_str!("../migrations/0002_notification_channels.sql"),
            include_str!("../migrations/0003_notification_deliveries.sql"),
            include_str!("../migrations/0004_agent_messages.sql"),
            include_str!("../migrations/0005_attachments.sql"),
        ] {
            sqlx::raw_sql(sql).execute(&pool).await.unwrap();
        }
        let now = "2026-11-28T10:00:00Z";
        sqlx::query(
            "INSERT INTO workspaces (id,name,created_at,updated_at) VALUES ('w1','Legacy',?,?)",
        )
        .bind(now)
        .bind(now)
        .execute(&pool)
        .await
        .unwrap();
        let conversation = serde_json::json!({
            "id":"c1","workspace_id":"w1","agent_id":"a1","title":"Legacy conversation",
            "created_at":now,"updated_at":now,"message_count":2
        });
        sqlx::query("INSERT INTO conversations (id,workspace_id,agent_id,title,data,created_at,updated_at) VALUES ('c1','w1','a1','Legacy conversation',?,?,?)")
            .bind(conversation.to_string()).bind(now).bind(now).execute(&pool).await.unwrap();
        for (id, role, content) in [
            ("m1", "user", "legacy question"),
            ("m2", "assistant", "legacy answer"),
        ] {
            let data = serde_json::json!({
                "id":id,"conversation_id":"c1","role":role,"content":content,
                "metadata":null,"created_at":now
            });
            sqlx::query("INSERT INTO messages (id,conversation_id,role,content,data,created_at) VALUES (?, 'c1', ?, ?, ?, ?)")
                .bind(id).bind(role).bind(content).bind(data.to_string()).bind(now)
                .execute(&pool).await.unwrap();
        }
        let db = Database { pool };
        db.migrate().await.unwrap();
        let initial: (String, String) =
            sqlx::query_as("SELECT id, conversation_id FROM branches WHERE conversation_id = 'c1'")
                .fetch_one(db.pool())
                .await
                .unwrap();
        assert_eq!(initial.0, "initial-c1");
        let active: (String,) =
            sqlx::query_as("SELECT active_branch_id FROM conversations WHERE id = 'c1'")
                .fetch_one(db.pool())
                .await
                .unwrap();
        assert_eq!(active.0, "initial-c1");
        let messages: Vec<(String, String)> = sqlx::query_as(
            "SELECT id, branch_id FROM messages WHERE conversation_id = 'c1' ORDER BY created_at",
        )
        .fetch_all(db.pool())
        .await
        .unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].1, "initial-c1");
        assert_eq!(messages[1].1, "initial-c1");
        assert_eq!(
            db.list_messages(&syntara_domain::ids::ConversationId::from("c1"), 10)
                .await
                .unwrap()
                .len(),
            2
        );
    }
}
