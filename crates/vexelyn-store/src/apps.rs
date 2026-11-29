//! App Registry persistence: applications, their versions and lifecycle events.

use chrono::{DateTime, Utc};
use uuid::Uuid;
use vexelyn_domain::error::Result;

use crate::db::{Database, db_err, time};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AppRecord {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub vendor: String,
    pub version: String,
    pub kind: String,
    pub manifest: serde_json::Value,
    pub capabilities: Vec<String>,
    pub auth_kind: String,
    pub connector_id: Option<String>,
    pub extension_id: Option<String>,
    pub plugin_id: Option<String>,
    pub mcp_server_id: Option<String>,
    pub status: String,
    pub connection_state: String,
    pub last_error: Option<String>,
    pub favorite: bool,
    pub tags: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AppEvent {
    pub id: String,
    pub app_id: String,
    pub kind: String,
    pub detail: String,
    pub created_at: DateTime<Utc>,
}

fn row_app(row: &sqlx::sqlite::SqliteRow) -> AppRecord {
    use sqlx::Row;
    AppRecord {
        id: row.get("id"),
        workspace_id: row.get("workspace_id"),
        name: row.get("name"),
        description: row.get("description"),
        category: row.get("category"),
        vendor: row.get("vendor"),
        version: row.get("version"),
        kind: row.get("kind"),
        manifest: serde_json::from_str(&row.get::<String, _>("manifest"))
            .unwrap_or(serde_json::Value::Null),
        capabilities: serde_json::from_str(&row.get::<String, _>("capabilities"))
            .unwrap_or_default(),
        auth_kind: row.get("auth_kind"),
        connector_id: row.get("connector_id"),
        extension_id: row.get("extension_id"),
        plugin_id: row.get("plugin_id"),
        mcp_server_id: row.get("mcp_server_id"),
        status: row.get("status"),
        connection_state: row.get("connection_state"),
        last_error: row.get("last_error"),
        favorite: row.get::<i64, _>("favorite") != 0,
        tags: serde_json::from_str(&row.get::<String, _>("tags")).unwrap_or_default(),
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
    pub async fn save_app(&self, app: &AppRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO app_registry
               (id, workspace_id, name, description, category, vendor, version, kind, manifest,
                capabilities, auth_kind, connector_id, extension_id, plugin_id, mcp_server_id,
                status, connection_state, last_error, favorite, tags, created_at, updated_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
               name=excluded.name, description=excluded.description, category=excluded.category,
               vendor=excluded.vendor, version=excluded.version, kind=excluded.kind,
               manifest=excluded.manifest, capabilities=excluded.capabilities,
               auth_kind=excluded.auth_kind, connector_id=excluded.connector_id,
               extension_id=excluded.extension_id, plugin_id=excluded.plugin_id,
               mcp_server_id=excluded.mcp_server_id, status=excluded.status,
               connection_state=excluded.connection_state, last_error=excluded.last_error,
               favorite=excluded.favorite, tags=excluded.tags, updated_at=excluded.updated_at",
        )
        .bind(&app.id)
        .bind(&app.workspace_id)
        .bind(&app.name)
        .bind(&app.description)
        .bind(&app.category)
        .bind(&app.vendor)
        .bind(&app.version)
        .bind(&app.kind)
        .bind(app.manifest.to_string())
        .bind(serde_json::to_string(&app.capabilities).unwrap_or_else(|_| "[]".to_owned()))
        .bind(&app.auth_kind)
        .bind(&app.connector_id)
        .bind(&app.extension_id)
        .bind(&app.plugin_id)
        .bind(&app.mcp_server_id)
        .bind(&app.status)
        .bind(&app.connection_state)
        .bind(&app.last_error)
        .bind(i64::from(app.favorite))
        .bind(serde_json::to_string(&app.tags).unwrap_or_else(|_| "[]".to_owned()))
        .bind(time(app.created_at))
        .bind(time(app.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_app(&self, id: &str) -> Result<AppRecord> {
        let row = sqlx::query("SELECT * FROM app_registry WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(|row| row_app(&row))
            .ok_or_else(|| vexelyn_domain::error::VexelynError::NotFound(format!("app {id}")))
    }

    pub async fn list_apps(&self, workspace_id: &str) -> Result<Vec<AppRecord>> {
        let rows = sqlx::query(
            "SELECT * FROM app_registry WHERE workspace_id = ? ORDER BY favorite DESC, name ASC",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.iter().map(row_app).collect())
    }

    pub async fn delete_app(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM app_versions WHERE app_id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM app_events WHERE app_id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        sqlx::query("DELETE FROM app_registry WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn save_app_version(
        &self,
        app_id: &str,
        version: &str,
        manifest: &serde_json::Value,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO app_versions (app_id, version, manifest, created_at)
             VALUES (?,?,?,?) ON CONFLICT(app_id, version) DO NOTHING",
        )
        .bind(app_id)
        .bind(version)
        .bind(manifest.to_string())
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn app_versions(&self, app_id: &str) -> Result<Vec<serde_json::Value>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT version, manifest, created_at FROM app_versions WHERE app_id = ? ORDER BY created_at DESC",
        )
        .bind(app_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| {
                serde_json::json!({
                    "version": row.get::<String, _>("version"),
                    "manifest": serde_json::from_str::<serde_json::Value>(&row.get::<String, _>("manifest")).unwrap_or_default(),
                    "created_at": row.get::<String, _>("created_at"),
                })
            })
            .collect())
    }

    pub async fn add_app_event(&self, app_id: &str, kind: &str, detail: &str) -> Result<()> {
        sqlx::query(
            "INSERT INTO app_events (id, app_id, kind, detail, created_at) VALUES (?,?,?,?,?)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(app_id)
        .bind(kind)
        .bind(detail)
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn app_events(&self, app_id: &str, limit: i64) -> Result<Vec<AppEvent>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT * FROM app_events WHERE app_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(app_id)
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| AppEvent {
                id: row.get("id"),
                app_id: row.get("app_id"),
                kind: row.get("kind"),
                detail: row.get("detail"),
                created_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
            })
            .collect())
    }

    pub async fn recent_app_events(&self, workspace_id: &str, limit: i64) -> Result<Vec<AppEvent>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT e.* FROM app_events e JOIN app_registry a ON a.id = e.app_id
             WHERE a.workspace_id = ? ORDER BY e.created_at DESC LIMIT ?",
        )
        .bind(workspace_id)
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| AppEvent {
                id: row.get("id"),
                app_id: row.get("app_id"),
                kind: row.get("kind"),
                detail: row.get("detail"),
                created_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
            })
            .collect())
    }
}

impl Database {
    pub async fn save_app_validation(
        &self,
        app_id: &str,
        level: &str,
        checks: &serde_json::Value,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO app_validations (id, app_id, level, checks, created_at) VALUES (?,?,?,?,?)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(app_id)
        .bind(level)
        .bind(checks.to_string())
        .bind(time(Utc::now()))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn app_validations(&self, app_id: &str) -> Result<Vec<serde_json::Value>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT level, checks, created_at FROM app_validations WHERE app_id = ? ORDER BY created_at DESC LIMIT 20",
        )
        .bind(app_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| {
                serde_json::json!({
                    "level": row.get::<String, _>("level"),
                    "checks": serde_json::from_str::<serde_json::Value>(&row.get::<String, _>("checks")).unwrap_or_default(),
                    "created_at": row.get::<String, _>("created_at"),
                })
            })
            .collect())
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AppDraft {
    pub id: String,
    pub workspace_id: String,
    pub kind: String,
    pub request: serde_json::Value,
    pub manifest: serde_json::Value,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Database {
    pub async fn save_app_draft(&self, draft: &AppDraft) -> Result<()> {
        sqlx::query(
            "INSERT INTO app_drafts (id, workspace_id, kind, request, manifest, status, created_at, updated_at)
             VALUES (?,?,?,?,?,?,?,?)",
        )
        .bind(&draft.id)
        .bind(&draft.workspace_id)
        .bind(&draft.kind)
        .bind(draft.request.to_string())
        .bind(draft.manifest.to_string())
        .bind(&draft.status)
        .bind(time(draft.created_at))
        .bind(time(draft.updated_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn get_app_draft(&self, id: &str) -> Result<AppDraft> {
        use sqlx::Row;
        let row = sqlx::query("SELECT * FROM app_drafts WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        let row = row
            .ok_or_else(|| vexelyn_domain::error::VexelynError::NotFound(format!("draft {id}")))?;
        Ok(AppDraft {
            id: row.get("id"),
            workspace_id: row.get("workspace_id"),
            kind: row.get("kind"),
            request: serde_json::from_str(&row.get::<String, _>("request")).unwrap_or_default(),
            manifest: serde_json::from_str(&row.get::<String, _>("manifest")).unwrap_or_default(),
            status: row.get("status"),
            created_at: row
                .get::<String, _>("created_at")
                .parse()
                .unwrap_or_else(|_| Utc::now()),
            updated_at: row
                .get::<String, _>("updated_at")
                .parse()
                .unwrap_or_else(|_| Utc::now()),
        })
    }

    pub async fn list_app_drafts(&self, workspace_id: &str) -> Result<Vec<AppDraft>> {
        use sqlx::Row;
        let rows = sqlx::query(
            "SELECT * FROM app_drafts WHERE workspace_id = ? ORDER BY created_at DESC LIMIT 100",
        )
        .bind(workspace_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| AppDraft {
                id: row.get("id"),
                workspace_id: row.get("workspace_id"),
                kind: row.get("kind"),
                request: serde_json::from_str(&row.get::<String, _>("request")).unwrap_or_default(),
                manifest: serde_json::from_str(&row.get::<String, _>("manifest"))
                    .unwrap_or_default(),
                status: row.get("status"),
                created_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
                updated_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
            })
            .collect())
    }

    pub async fn set_app_draft_status(&self, id: &str, status: &str) -> Result<()> {
        sqlx::query("UPDATE app_drafts SET status = ?, updated_at = ? WHERE id = ?")
            .bind(status)
            .bind(time(Utc::now()))
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AppAccount {
    pub id: String,
    pub app_id: String,
    pub label: String,
    pub connector_id: String,
    pub remote_account_id: Option<String>,
    pub display_name: Option<String>,
    pub owner: Option<String>,
    pub scopes: Vec<String>,
    pub connected_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub status: String,
    pub is_default: bool,
    pub revoked_at: Option<DateTime<Utc>>,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl Database {
    pub async fn save_app_account(&self, account: &AppAccount) -> Result<()> {
        let scopes = serde_json::to_string(&account.scopes).unwrap_or_else(|_| "[]".to_owned());
        sqlx::query(
            "INSERT INTO app_accounts
               (id, app_id, label, connector_id, remote_account_id, display_name, owner, scopes,
                connected_at, expires_at, status, is_default, revoked_at, last_error, created_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
               label=excluded.label, remote_account_id=excluded.remote_account_id,
               display_name=excluded.display_name, owner=excluded.owner, scopes=excluded.scopes,
               connected_at=excluded.connected_at, expires_at=excluded.expires_at,
               status=excluded.status, is_default=excluded.is_default,
               revoked_at=excluded.revoked_at, last_error=excluded.last_error",
        )
        .bind(&account.id)
        .bind(&account.app_id)
        .bind(&account.label)
        .bind(&account.connector_id)
        .bind(&account.remote_account_id)
        .bind(&account.display_name)
        .bind(&account.owner)
        .bind(&scopes)
        .bind(account.connected_at.map(time))
        .bind(account.expires_at.map(time))
        .bind(&account.status)
        .bind(i64::from(account.is_default))
        .bind(account.revoked_at.map(time))
        .bind(&account.last_error)
        .bind(time(account.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    fn row_account(row: &sqlx::sqlite::SqliteRow) -> AppAccount {
        use sqlx::Row;
        AppAccount {
            id: row.get("id"),
            app_id: row.get("app_id"),
            label: row.get("label"),
            connector_id: row.get("connector_id"),
            remote_account_id: row.get("remote_account_id"),
            display_name: row.get("display_name"),
            owner: row.get("owner"),
            scopes: serde_json::from_str(&row.get::<String, _>("scopes")).unwrap_or_default(),
            connected_at: row
                .get::<Option<String>, _>("connected_at")
                .and_then(|value| value.parse().ok()),
            expires_at: row
                .get::<Option<String>, _>("expires_at")
                .and_then(|value| value.parse().ok()),
            status: row.get("status"),
            is_default: row.get::<i64, _>("is_default") != 0,
            revoked_at: row
                .get::<Option<String>, _>("revoked_at")
                .and_then(|value| value.parse().ok()),
            last_error: row.get("last_error"),
            created_at: row
                .get::<String, _>("created_at")
                .parse()
                .unwrap_or_else(|_| Utc::now()),
        }
    }

    pub async fn list_app_accounts(&self, app_id: &str) -> Result<Vec<AppAccount>> {
        let rows = sqlx::query(
            "SELECT * FROM app_accounts WHERE app_id = ? ORDER BY is_default DESC, created_at ASC",
        )
        .bind(app_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.iter().map(Self::row_account).collect())
    }

    pub async fn get_app_account(&self, id: &str) -> Result<AppAccount> {
        use sqlx::Row;
        let row = sqlx::query("SELECT * FROM app_accounts WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(|row| Self::row_account(&row))
            .ok_or_else(|| vexelyn_domain::error::VexelynError::NotFound(format!("account {id}")))
    }

    pub async fn set_default_app_account(&self, app_id: &str, account_id: &str) -> Result<()> {
        sqlx::query("UPDATE app_accounts SET is_default = 0 WHERE app_id = ?")
            .bind(app_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        sqlx::query("UPDATE app_accounts SET is_default = 1 WHERE id = ? AND app_id = ?")
            .bind(account_id)
            .bind(app_id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    pub async fn delete_app_account(&self, id: &str) -> Result<()> {
        sqlx::query("DELETE FROM app_accounts WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }
}
