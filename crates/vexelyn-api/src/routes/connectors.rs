use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use sha2::Digest;
use std::collections::BTreeMap;
use std::sync::Arc;
use vexelyn_connectors::manager::{ConnectorConfig, ConnectorKind, OAuthConfig};
use vexelyn_domain::policy::{ActionRequest, PolicyDecision, RiskLevel};

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/connectors", get(list).post(create))
        .route("/connectors/kinds", get(kinds))
        .route("/connectors/{id}", get(inspect).delete(delete))
        .route("/connectors/{id}/test", post(test))
        .route("/connectors/{id}/oauth/start", post(oauth_start))
        .route("/connectors/{id}/request", post(request))
        .route(
            "/connectors/{id}/capabilities/verify",
            post(verify_capability),
        )
        .route("/connectors/{id}/capabilities", get(capabilities))
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "connectors": state.connectors.list().await? }),
    ))
}

async fn kinds() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "kinds": [
            {"kind":"generic_http","base_url":null},
            {"kind":"github","base_url":"https://api.github.com"},
            {"kind":"gitlab","base_url":"https://gitlab.com/api/v4"},
            {"kind":"slack","base_url":"https://slack.com/api"},
            {"kind":"notion","base_url":"https://api.notion.com/v1"},
            {"kind":"gmail","base_url":"https://www.googleapis.com"},
            {"kind":"calendar","base_url":"https://www.googleapis.com"},
            {"kind":"webhook","base_url":null}
        ]
    }))
}

#[derive(Debug, Deserialize)]
struct CreateConnector {
    name: String,
    #[serde(default)]
    kind: ConnectorKind,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    auth_ref: Option<String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    oauth: Option<OAuthConfig>,
    #[serde(default = "default_enabled")]
    enabled: bool,
}

fn default_enabled() -> bool {
    true
}

async fn create(
    State(state): State<Arc<AppState>>,
    Json(request): Json<CreateConnector>,
) -> ApiResult<Json<serde_json::Value>> {
    let config = ConnectorConfig {
        id: String::new(),
        name: request.name,
        kind: request.kind,
        base_url: request.base_url,
        auth_ref: request.auth_ref,
        headers: request.headers,
        auth_header: None,
        min_interval_ms: 0,
        oauth: request.oauth,
        enabled: request.enabled,
        status: "unconfigured".to_owned(),
        last_error: None,
    };
    let view = state.connectors.create(config).await?;
    Ok(Json(serde_json::json!({ "connector": view })))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(
        serde_json::json!({ "connector": state.connectors.get(&id).await? }),
    ))
}

async fn delete(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state.connectors.delete(&id).await?;
    Ok(Json(serde_json::json!({ "deleted": true })))
}

async fn oauth_start(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let start = state.connectors.start_oauth(&id).await?;
    Ok(Json(serde_json::json!({ "oauth": start })))
}

async fn test(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let response = state.connectors.test(&id).await.map_err(|error| {
        ApiError::new(
            axum::http::StatusCode::BAD_GATEWAY,
            "connector_test_failed",
            error.to_string(),
        )
    })?;
    Ok(Json(serde_json::json!({ "response": response })))
}

#[derive(Debug, Deserialize)]
pub(crate) struct RequestBody {
    #[serde(default = "default_method")]
    pub(crate) method: String,
    #[serde(default)]
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) query: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) headers: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) body: Option<String>,
    #[serde(default)]
    pub(crate) approval_id: Option<String>,
}

fn default_method() -> String {
    "GET".to_owned()
}

async fn request(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RequestBody>,
) -> ApiResult<Json<serde_json::Value>> {
    execute_request(&state, &id, request).await.map(Json)
}

pub(crate) async fn execute_request(
    state: &AppState,
    id: &str,
    request: RequestBody,
) -> ApiResult<serde_json::Value> {
    let action = ActionRequest {
        action: "connector.request".to_owned(),
        tool: "connector.request".to_owned(),
        agent_id: None,
        mission_id: None,
        task_id: None,
        params: serde_json::json!({
            "connector": id, "method": request.method, "path": request.path,
            "query": request.query, "headers": request.headers, "body": request.body
        }),
        target: Some(id.to_owned()),
        risk: RiskLevel::ExternalCommunication,
        idempotency_key: None,
        context: serde_json::Value::Null,
    };
    match state.policy.evaluate_detailed(&action).await? {
        PolicyDecision::Deny { reason } => return Err(ApiError::forbidden(reason)),
        PolicyDecision::RequireApproval { reason, .. } => {
            if let Some(approval_id) = request.approval_id.as_deref() {
                let approval_id = vexelyn_domain::ids::ApprovalId::from(approval_id);
                let approval = state
                    .approvals
                    .authorize_execution(&approval_id, &action)
                    .await?;
                if approval.workspace_id != state.workspace.id {
                    return Err(ApiError::forbidden("approval belongs to another workspace"));
                }
            } else {
                let approval = state
                    .approvals
                    .request(&state.workspace.id, &action, reason.clone())
                    .await?;
                return Err(ApiError::new(
                    axum::http::StatusCode::CONFLICT,
                    "approval_required",
                    format!("{reason}; approval_id={}", approval.id),
                ));
            }
        }
        PolicyDecision::Allow => {}
    }
    let result = state
        .connectors
        .request(
            id,
            &request.method,
            &request.path,
            request.query,
            request.headers,
            request.body,
        )
        .await;
    if let Some(approval_id) = request.approval_id.as_deref() {
        let approval_id = vexelyn_domain::ids::ApprovalId::from(approval_id);
        match &result {
            Ok(value) => {
                state
                    .approvals
                    .mark_executed(
                        &approval_id,
                        serde_json::to_value(value).unwrap_or(serde_json::Value::Null),
                    )
                    .await?
            }
            Err(error) => {
                state
                    .approvals
                    .mark_failed(&approval_id, &error.to_string())
                    .await?
            }
        };
    }
    let response = result?;
    Ok(serde_json::json!({ "response": response }))
}

async fn capabilities(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let connector = state.connectors.get(&id).await?;
    let fingerprint = format!(
        "{:x}",
        sha2::Sha256::digest(
            serde_json::to_vec(&serde_json::json!({
                "id": connector.id, "kind": connector.kind, "base_url": connector.base_url,
                "auth_configured": connector.auth_configured,
                "oauth_configured": connector.oauth_configured
            }))
            .unwrap_or_default()
        )
    );
    let history = state
        .db
        .list_capability_history(
            state.workspace.id.as_str(),
            &format!("connector:{}", connector.id),
            "connector.request",
        )
        .await?;
    let matching = history
        .first()
        .is_some_and(|entry| entry["state"] == "verified" && entry["fingerprint"] == fingerprint);
    let proof_expired = matching
        && !history.first().is_some_and(|entry| {
            entry["expires_at"]
                .as_str()
                .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
                .is_some_and(|value| value > chrono::Utc::now())
        });
    let (state_name, reason, action, verified) = if !connector.enabled {
        ("blocked", "connector is disabled".to_owned(), None, false)
    } else if connector.oauth_configured && !connector.oauth_connected {
        (
            "requires_user_action",
            "OAuth consent is required".to_owned(),
            Some("oauth"),
            false,
        )
    } else if matching && !proof_expired {
        (
            "verified",
            "functional connector probe succeeded; policy/approval still required".to_owned(),
            None,
            true,
        )
    } else if proof_expired {
        (
            "expired",
            "functional connector proof expired; re-verification required".to_owned(),
            None,
            false,
        )
    } else if !connector.auth_configured {
        (
            "requires_user_action",
            "authentication is not configured".to_owned(),
            Some("configure_auth"),
            false,
        )
    } else {
        (
            "unknown",
            "connector is configured but not functionally certified".to_owned(),
            None,
            false,
        )
    };
    Ok(Json(serde_json::json!({
        "connector": connector.id,
        "workspace": state.workspace.id,
        "capabilities": [{
            "capability": "connector.request",
            "configured": true,
            "auth_configured": connector.auth_configured,
            "oauth_connected": connector.oauth_connected,
            "state": state_name,
            "fingerprint": fingerprint,
            "verified": verified,
            "executable": false,
            "reason": reason,
            "required_action": action
        }]
    })))
}

#[derive(Debug, Deserialize)]
struct VerifyRequest {
    #[serde(default = "default_method")]
    method: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    query: BTreeMap<String, String>,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    approval_id: Option<String>,
}

async fn verify_capability(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<VerifyRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let connector = state.connectors.get(&id).await?;
    let fingerprint = format!(
        "{:x}",
        sha2::Sha256::digest(
            serde_json::to_vec(&serde_json::json!({
                "id": connector.id, "kind": connector.kind, "base_url": connector.base_url,
                "auth_configured": connector.auth_configured,
                "oauth_configured": connector.oauth_configured
            }))
            .unwrap_or_default()
        )
    );
    let call = execute_request(
        &state,
        &id,
        RequestBody {
            method: request.method,
            path: request.path,
            query: request.query,
            headers: request.headers,
            body: request.body,
            approval_id: request.approval_id,
        },
    )
    .await?;
    let expires = (chrono::Utc::now() + chrono::Duration::hours(24)).to_rfc3339();
    state
        .db
        .append_capability_history(
            state.workspace.id.as_str(),
            &format!("connector:{id}"),
            "connector.request",
            "connector.request",
            "functional",
            true,
            &fingerprint,
            "connector-probe",
            None,
            Some(&expires),
        )
        .await?;
    Ok(Json(serde_json::json!({
        "capability": "connector.request",
        "verified": true,
        "state": "verified",
        "fingerprint": fingerprint,
        "expires_at": expires,
        "result": call
    })))
}
