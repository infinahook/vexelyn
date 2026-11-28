use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use syntara_connectors::manager::{ConnectorConfig, ConnectorKind, OAuthConfig};
use syntara_domain::policy::{ActionRequest, PolicyDecision, RiskLevel};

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
struct RequestBody {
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

fn default_method() -> String {
    "GET".to_owned()
}

async fn request(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RequestBody>,
) -> ApiResult<Json<serde_json::Value>> {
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
        target: Some(id.clone()),
        risk: RiskLevel::ExternalCommunication,
        idempotency_key: None,
        context: serde_json::Value::Null,
    };
    match state.policy.evaluate_detailed(&action).await? {
        PolicyDecision::Deny { reason } => return Err(ApiError::forbidden(reason)),
        PolicyDecision::RequireApproval { reason, .. } => {
            if let Some(approval_id) = request.approval_id.as_deref() {
                let approval_id = syntara_domain::ids::ApprovalId::from(approval_id);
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
            &id,
            &request.method,
            &request.path,
            request.query,
            request.headers,
            request.body,
        )
        .await;
    if let Some(approval_id) = request.approval_id.as_deref() {
        let approval_id = syntara_domain::ids::ApprovalId::from(approval_id);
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
    Ok(Json(serde_json::json!({ "response": response })))
}

async fn capabilities(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let connector = state.connectors.get(&id).await?;
    let (state_name, reason, action) = if !connector.enabled {
        ("blocked", "connector is disabled", None)
    } else if connector.oauth_configured && !connector.oauth_connected {
        (
            "requires_user_action",
            "OAuth consent is required",
            Some("oauth"),
        )
    } else if !connector.auth_configured {
        (
            "requires_user_action",
            "authentication is not configured",
            Some("configure_auth"),
        )
    } else {
        (
            "unknown",
            "connector is configured but not functionally certified",
            None,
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
            "verified": false,
            "executable": false,
            "reason": reason,
            "required_action": action
        }]
    })))
}
