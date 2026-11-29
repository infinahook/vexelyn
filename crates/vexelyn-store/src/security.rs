//! Security scans and locally imported advisories (offline-first).

use chrono::{DateTime, Utc};
use uuid::Uuid;
use vexelyn_domain::error::Result;

use crate::db::{Database, db_err, time};

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SecurityScanRecord {
    pub id: String,
    pub workspace_id: String,
    pub app_id: String,
    pub version: String,
    pub kind: String,
    pub checks: serde_json::Value,
    pub findings: serde_json::Value,
    pub score: f64,
    pub decision: String,
    pub tools: serde_json::Value,
    pub sources: serde_json::Value,
    pub limits_note: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AdvisoryRecord {
    pub id: String,
    pub source: String,
    pub ecosystem: String,
    pub package: String,
    pub range: String,
    pub severity: String,
    pub summary: String,
    pub fixed: Option<String>,
    pub created_at: DateTime<Utc>,
}

fn row_scan(row: &sqlx::sqlite::SqliteRow) -> SecurityScanRecord {
    use sqlx::Row;
    SecurityScanRecord {
        id: row.get("id"),
        workspace_id: row.get("workspace_id"),
        app_id: row.get("app_id"),
        version: row.get("version"),
        kind: row.get("kind"),
        checks: serde_json::from_str(&row.get::<String, _>("checks")).unwrap_or_default(),
        findings: serde_json::from_str(&row.get::<String, _>("findings")).unwrap_or_default(),
        score: row.get("score"),
        decision: row.get("decision"),
        tools: serde_json::from_str(&row.get::<String, _>("tools")).unwrap_or_default(),
        sources: serde_json::from_str(&row.get::<String, _>("sources")).unwrap_or_default(),
        limits_note: row.get("limits_note"),
        created_at: row
            .get::<String, _>("created_at")
            .parse()
            .unwrap_or_else(|_| Utc::now()),
    }
}

impl Database {
    pub async fn save_security_scan(&self, scan: &SecurityScanRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO security_scans
               (id, workspace_id, app_id, version, kind, checks, findings, score, decision, tools, sources, limits_note, created_at)
             VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind(&scan.id)
        .bind(&scan.workspace_id)
        .bind(&scan.app_id)
        .bind(&scan.version)
        .bind(&scan.kind)
        .bind(scan.checks.to_string())
        .bind(scan.findings.to_string())
        .bind(scan.score)
        .bind(&scan.decision)
        .bind(scan.tools.to_string())
        .bind(scan.sources.to_string())
        .bind(&scan.limits_note)
        .bind(time(scan.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn security_scans(&self, app_id: &str) -> Result<Vec<SecurityScanRecord>> {
        let rows = sqlx::query(
            "SELECT * FROM security_scans WHERE app_id = ? ORDER BY created_at DESC LIMIT 50",
        )
        .bind(app_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(rows.iter().map(row_scan).collect())
    }

    pub async fn get_security_scan(&self, id: &str) -> Result<SecurityScanRecord> {
        let row = sqlx::query("SELECT * FROM security_scans WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?;
        row.map(|row| row_scan(&row))
            .ok_or_else(|| vexelyn_domain::error::VexelynError::NotFound(format!("scan {id}")))
    }

    pub async fn save_advisory(&self, advisory: &AdvisoryRecord) -> Result<()> {
        sqlx::query(
            "INSERT INTO security_advisories
               (id, source, ecosystem, package, range, severity, summary, fixed, created_at)
             VALUES (?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
               source=excluded.source, ecosystem=excluded.ecosystem, package=excluded.package,
               range=excluded.range, severity=excluded.severity, summary=excluded.summary,
               fixed=excluded.fixed",
        )
        .bind(&advisory.id)
        .bind(&advisory.source)
        .bind(&advisory.ecosystem)
        .bind(&advisory.package)
        .bind(&advisory.range)
        .bind(&advisory.severity)
        .bind(&advisory.summary)
        .bind(&advisory.fixed)
        .bind(time(advisory.created_at))
        .execute(&self.pool)
        .await
        .map_err(db_err)?;
        Ok(())
    }

    pub async fn advisories(&self) -> Result<Vec<AdvisoryRecord>> {
        use sqlx::Row;
        let rows =
            sqlx::query("SELECT * FROM security_advisories ORDER BY created_at DESC LIMIT 500")
                .fetch_all(&self.pool)
                .await
                .map_err(db_err)?;
        Ok(rows
            .iter()
            .map(|row| AdvisoryRecord {
                id: row.get("id"),
                source: row.get("source"),
                ecosystem: row.get("ecosystem"),
                package: row.get("package"),
                range: row.get("range"),
                severity: row.get("severity"),
                summary: row.get("summary"),
                fixed: row.get("fixed"),
                created_at: row
                    .get::<String, _>("created_at")
                    .parse()
                    .unwrap_or_else(|_| Utc::now()),
            })
            .collect())
    }

    pub async fn new_advisory_id() -> String {
        Uuid::now_v7().to_string()
    }
}
