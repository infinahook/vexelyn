//! Security analysis API: local advisories, extension scans and persistence.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use std::collections::BTreeMap;
use std::sync::Arc;
use vexelyn_store::{AdvisoryRecord, SecurityScanRecord};

use crate::error::{ApiError, ApiResult};
use crate::routes::apps::set_quarantine;
use crate::security::{analyze, certification_level};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route(
            "/ecosystem/security/advisories",
            get(advisories).post(import_advisory),
        )
        .route(
            "/ecosystem/security/advisories/import",
            post(import_advisories),
        )
        .route("/ecosystem/apps/{id}/analyze", post(scan))
        .route("/ecosystem/apps/{id}/scans", get(scans))
        .route("/ecosystem/apps/{id}/scans/{scan_id}", get(scan_detail))
}

const MAX_FILES: usize = 200;
const MAX_FILE_BYTES: usize = 256 * 1024;
const MAX_TOTAL_BYTES: usize = 2 * 1024 * 1024;

fn validate_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.len() > 200 {
        return Err("file path must be 1..200 characters".to_owned());
    }
    if path.starts_with('/') || path.contains("..") || path.contains('\\') {
        return Err(format!("unsafe file path '{path}'"));
    }
    Ok(())
}

fn validate_bundle(
    files: &BTreeMap<String, String>,
    lockfiles: &BTreeMap<String, String>,
) -> Result<(), String> {
    if files.len() > MAX_FILES {
        return Err(format!("too many files (max {MAX_FILES})"));
    }
    let mut total = 0usize;
    for (path, content) in files.iter().chain(lockfiles.iter()) {
        validate_path(path)?;
        if content.len() > MAX_FILE_BYTES {
            return Err(format!("file '{path}' exceeds 256 KiB"));
        }
        total += content.len();
    }
    if total > MAX_TOTAL_BYTES {
        return Err("bundle exceeds 2 MiB".to_owned());
    }
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
struct AdvisoryRequest {
    #[serde(default)]
    source: Option<String>,
    ecosystem: String,
    package: String,
    range: String,
    severity: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    fixed: Option<String>,
}

fn validate_advisory(request: &AdvisoryRequest) -> Result<(String, String), String> {
    if request.package.trim().is_empty() || request.range.trim().is_empty() {
        return Err("package and range are required".to_owned());
    }
    let severity = request.severity.to_ascii_lowercase();
    if !matches!(severity.as_str(), "critical" | "high" | "medium" | "low") {
        return Err("severity must be critical, high, medium or low".to_owned());
    }
    if !matches!(
        request.ecosystem.as_str(),
        "npm" | "crates.io" | "pypi" | "*"
    ) {
        return Err("ecosystem must be npm, crates.io, pypi or *".to_owned());
    }
    Ok((severity, request.ecosystem.clone()))
}

#[derive(Debug, serde::Deserialize)]
struct BulkAdvisoriesRequest {
    advisories: Vec<AdvisoryRequest>,
}

async fn import_advisories(
    State(state): State<Arc<AppState>>,
    Json(request): Json<BulkAdvisoriesRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.advisories.len() > 10_000 {
        return Err(ApiError::bad_request("too many advisories (max 10000)"));
    }
    let mut imported = 0usize;
    let mut errors = Vec::new();
    for (index, advisory) in request.advisories.into_iter().enumerate() {
        match validate_advisory(&advisory) {
            Ok((severity, ecosystem)) => {
                let record = AdvisoryRecord {
                    id: format!(
                        "{}-{}",
                        advisory
                            .source
                            .clone()
                            .unwrap_or_else(|| "local".to_owned()),
                        uuid::Uuid::now_v7()
                    ),
                    source: advisory.source.unwrap_or_else(|| "local".to_owned()),
                    ecosystem,
                    package: advisory.package,
                    range: advisory.range,
                    severity,
                    summary: advisory.summary,
                    fixed: advisory.fixed,
                    created_at: Utc::now(),
                };
                state.db.save_advisory(&record).await?;
                imported += 1;
            }
            Err(error) => errors.push(format!("entry {index}: {error}")),
        }
    }
    Ok(Json(serde_json::json!({
        "imported": imported,
        "errors": errors,
        "note": "Import local (hors ligne) ; la responsabilité de la fraîcheur des avis reste à l'opérateur.",
    })))
}

async fn advisories(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "advisories": state.db.advisories().await?,
        "note": "Base locale (import hors ligne) ; aucune requête réseau n'est faite.",
    })))
}

async fn import_advisory(
    State(state): State<Arc<AppState>>,
    Json(request): Json<AdvisoryRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request.package.trim().is_empty() || request.range.trim().is_empty() {
        return Err(ApiError::bad_request("package and range are required"));
    }
    let severity = request.severity.to_ascii_lowercase();
    if !matches!(severity.as_str(), "critical" | "high" | "medium" | "low") {
        return Err(ApiError::bad_request(
            "severity must be critical, high, medium or low",
        ));
    }
    if !matches!(
        request.ecosystem.as_str(),
        "npm" | "crates.io" | "pypi" | "*"
    ) {
        return Err(ApiError::bad_request(
            "ecosystem must be npm, crates.io, pypi or *",
        ));
    }
    let record = AdvisoryRecord {
        id: format!(
            "{}-{}",
            request.source.clone().unwrap_or_else(|| "local".to_owned()),
            uuid::Uuid::now_v7()
        ),
        source: request.source.unwrap_or_else(|| "local".to_owned()),
        ecosystem: request.ecosystem,
        package: request.package,
        range: request.range,
        severity,
        summary: request.summary,
        fixed: request.fixed,
        created_at: Utc::now(),
    };
    state.db.save_advisory(&record).await?;
    Ok(Json(serde_json::json!({ "advisory": record })))
}

#[derive(Debug, serde::Deserialize, Default)]
struct AnalyzeRequest {
    #[serde(default)]
    files: BTreeMap<String, String>,
    #[serde(default)]
    lockfiles: BTreeMap<String, String>,
    #[serde(default = "default_true")]
    auto_quarantine: bool,
}

fn default_true() -> bool {
    true
}

async fn scan(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<AnalyzeRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    validate_bundle(&request.files, &request.lockfiles).map_err(ApiError::bad_request)?;
    let advisories = state.db.advisories().await?;
    let report = analyze(
        &app.manifest,
        &request.files,
        &request.lockfiles,
        &advisories,
    );
    let scan = SecurityScanRecord {
        id: uuid::Uuid::now_v7().to_string(),
        workspace_id: app.workspace_id.clone(),
        app_id: app.id.clone(),
        version: app.version.clone(),
        kind: app.kind.clone(),
        checks: serde_json::to_value(&report.checks).unwrap_or_default(),
        findings: serde_json::to_value(&report.findings).unwrap_or_default(),
        score: report.score,
        decision: report.decision.clone(),
        tools: serde_json::to_value(&report.tools).unwrap_or_default(),
        sources: serde_json::to_value(&report.sources).unwrap_or_default(),
        limits_note: report.limits.clone(),
        created_at: Utc::now(),
    };
    state.db.save_security_scan(&scan).await?;
    let signed = app
        .manifest
        .get("signed")
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let level = certification_level(&report, signed);
    app.manifest["security"] = serde_json::json!({
        "scan_id": scan.id,
        "score": report.score,
        "decision": report.decision,
        "level": level,
        "critical": report.findings.iter().any(|finding| finding.severity == "critical"),
        "high": report.findings.iter().any(|finding| finding.severity == "high"),
        "at": Utc::now(),
    });
    app.updated_at = Utc::now();
    state.db.save_app(&app).await?;
    state
        .db
        .add_app_event(
            &app.id,
            "analyzed",
            &format!("{} (score {:.0})", report.decision, report.score),
        )
        .await?;
    let mut quarantined = false;
    if request.auto_quarantine && report.decision == "block" {
        let Json(_) = set_quarantine(state.clone(), app.id.to_string(), true).await?;
        quarantined = true;
        app = state.db.get_app(&id).await?;
    }
    Ok(Json(serde_json::json!({
        "app": app,
        "scan": scan,
        "score": report.score,
        "decision": report.decision,
        "findings": report.findings,
        "checks": report.checks,
        "tools": report.tools,
        "sources": report.sources,
        "limits": report.limits,
        "quarantined": quarantined,
    })))
}

async fn scans(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    Ok(Json(serde_json::json!({
        "app_id": id,
        "scans": state.db.security_scans(&id).await?,
    })))
}

async fn scan_detail(
    State(state): State<Arc<AppState>>,
    Path((id, scan_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let scan = state.db.get_security_scan(&scan_id).await?;
    if scan.app_id != app.id {
        return Err(ApiError::not_found("scan not found for this app"));
    }
    Ok(Json(serde_json::json!({ "scan": scan })))
}
