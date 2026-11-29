use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use std::collections::HashSet;
use std::sync::Arc;
use vexelyn_domain::ecosystem::{
    ExtensionDependency, ExtensionManifest, ExtensionPermission, ExtensionRecord, ExtensionStatus,
    PermissionStatus, validate_manifest,
};
use vexelyn_domain::policy::{ActionRequest, PolicyDecision, RiskLevel};
use vexelyn_trust::audit::AuditService;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/ecosystem/extensions", get(list).post(register))
        .route("/ecosystem/extensions/{id}", get(inspect).delete(uninstall))
        .route("/ecosystem/extensions/{id}/validate", post(validate))
        .route("/ecosystem/extensions/{id}/activate", post(activate))
        .route("/ecosystem/extensions/{id}/disable", post(disable))
        .route("/ecosystem/capabilities", get(capabilities))
        .route("/agents/{id}/capabilities", get(agent_capabilities))
        .route(
            "/ecosystem/capabilities/{capability}/providers",
            get(capability_providers),
        )
        .route("/ecosystem/extensions/{id}/permissions", get(permissions))
        .route(
            "/ecosystem/extensions/{id}/capabilities",
            get(extension_capabilities),
        )
        .route(
            "/ecosystem/extensions/{id}/capabilities/{capability}/verify",
            post(verify_capability),
        )
        .route(
            "/ecosystem/extensions/{id}/capabilities/{capability}/history",
            get(capability_history),
        )
        .route(
            "/ecosystem/extensions/{id}/permissions/request",
            post(request_permission),
        )
        .route(
            "/ecosystem/permissions/{id}/revoke",
            post(revoke_permission),
        )
}

async fn list(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "extensions": state.db.list_extensions(state.workspace.id.as_str()).await?
    })))
}

async fn register(
    State(state): State<Arc<AppState>>,
    Json(manifest): Json<ExtensionManifest>,
) -> ApiResult<Json<ExtensionRecord>> {
    validate_manifest(&manifest).map_err(ApiError::bad_request)?;
    if state
        .db
        .get_extension(state.workspace.id.as_str(), &manifest.id)
        .await
        .is_ok()
    {
        return Err(ApiError::conflict(
            "extension id already exists in this workspace",
        ));
    }
    let now = Utc::now();
    let record = ExtensionRecord {
        workspace_id: state.workspace.id.to_string(),
        manifest,
        status: ExtensionStatus::Registered,
        validation_error: None,
        created_at: now,
        updated_at: now,
    };
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    Ok(Json(
        state
            .db
            .get_extension(state.workspace.id.as_str(), &id)
            .await?,
    ))
}

async fn validate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    let mut record = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    match check_dependencies(&state, &record.manifest).await {
        Ok(()) => {
            record.status = ExtensionStatus::Validated;
            record.validation_error = None;
        }
        Err(error) => {
            record.status = ExtensionStatus::Failed;
            record.validation_error = Some(error.clone());
            state.db.save_extension(&record).await?;
            return Err(ApiError::bad_request(error));
        }
    }
    record.updated_at = Utc::now();
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn activate(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    let mut record = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    check_dependencies(&state, &record.manifest)
        .await
        .map_err(ApiError::bad_request)?;
    record.status = ExtensionStatus::Active;
    record.validation_error = None;
    record.updated_at = Utc::now();
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn disable(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionRecord>> {
    let mut record = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    record.status = ExtensionStatus::Disabled;
    record.updated_at = Utc::now();
    state.db.save_extension(&record).await?;
    Ok(Json(record))
}

async fn uninstall(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    state
        .db
        .delete_extension(state.workspace.id.as_str(), &id)
        .await?;
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

async fn capabilities(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let extensions = state
        .db
        .list_extensions(state.workspace.id.as_str())
        .await?;
    let mut capabilities = std::collections::BTreeMap::new();
    for extension in extensions {
        for capability in &extension.manifest.capabilities {
            capabilities
                .entry(capability.clone())
                .or_insert_with(Vec::new)
                .push(serde_json::json!({
                    "extension_id": extension.manifest.id,
                    "status": extension.status,
                    "verified": false
                }));
        }
    }
    Ok(Json(serde_json::json!({ "capabilities": capabilities })))
}

async fn capability_providers(
    State(state): State<Arc<AppState>>,
    Path(capability): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let extensions = state
        .db
        .list_extensions(state.workspace.id.as_str())
        .await?;
    let providers: Vec<_> = extensions
        .into_iter()
        .filter(|extension| extension.manifest.capabilities.contains(&capability))
        .map(|extension| {
            serde_json::json!({
                "extension_id": extension.manifest.id,
                "name": extension.manifest.name,
                "status": extension.status,
                "verified": false
            })
        })
        .collect();
    Ok(Json(
        serde_json::json!({ "capability": capability, "providers": providers }),
    ))
}

async fn check_dependencies(state: &AppState, manifest: &ExtensionManifest) -> Result<(), String> {
    let all = state
        .db
        .list_extensions(state.workspace.id.as_str())
        .await
        .map_err(|error| error.to_string())?;
    for dependency in &manifest.dependencies {
        if !dependency.required {
            continue;
        }
        let Some(record) = all
            .iter()
            .find(|record| record.manifest.id == dependency.id)
        else {
            return Err(format!("missing dependency '{}'", dependency.id));
        };
        if record.status == ExtensionStatus::Disabled {
            return Err(format!("dependency '{}' is disabled", dependency.id));
        }
        if let Some(required) = &dependency.version {
            if &record.manifest.version != required {
                return Err(format!(
                    "dependency '{}' version {} does not match required {}",
                    dependency.id, record.manifest.version, required
                ));
            }
        }
    }
    detect_cycle(manifest, &all)?;
    Ok(())
}

fn detect_cycle(manifest: &ExtensionManifest, all: &[ExtensionRecord]) -> Result<(), String> {
    fn visit(
        id: &str,
        all: &[ExtensionRecord],
        visiting: &mut HashSet<String>,
        done: &mut HashSet<String>,
    ) -> Result<(), String> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id.to_owned()) {
            return Err(format!("dependency cycle involving '{id}'"));
        }
        if let Some(record) = all.iter().find(|record| record.manifest.id == id) {
            for dependency in &record.manifest.dependencies {
                if dependency.required {
                    visit(&dependency.id, all, visiting, done)?;
                }
            }
        }
        visiting.remove(id);
        done.insert(id.to_owned());
        Ok(())
    }
    let mut visiting = HashSet::new();
    let mut done = HashSet::new();
    visiting.insert(manifest.id.clone());
    for dependency in &manifest.dependencies {
        if dependency.required {
            visit(&dependency.id, all, &mut visiting, &mut done)?;
        }
    }
    Ok(())
}

#[allow(dead_code)]
fn default_dependency(id: &str) -> ExtensionDependency {
    ExtensionDependency {
        id: id.to_owned(),
        version: None,
        required: true,
    }
}

async fn permissions(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    Ok(Json(serde_json::json!({
        "permissions": state.db.list_extension_permissions(state.workspace.id.as_str(), &id).await?
    })))
}

#[derive(Debug, serde::Deserialize)]
struct PermissionRequest {
    permission: String,
    #[serde(default = "default_scope")]
    scope: String,
}

fn default_scope() -> String {
    "workspace".to_owned()
}

async fn request_permission(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<PermissionRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let extension = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    if !extension.manifest.permissions.contains(&request.permission) {
        return Err(ApiError::bad_request(
            "permission is not declared by this extension manifest",
        ));
    }
    let risk = match request.permission.as_str() {
        "files.read" | "memory.read" | "network.search" => RiskLevel::Read,
        "files.write" | "memory.write" | "workspace.access" => RiskLevel::Write,
        "terminal.exec" => RiskLevel::Execute,
        "network.access" | "external.resource" => RiskLevel::ExternalCommunication,
        "browser.access" | "provider.use" | "tool.use" => RiskLevel::Execute,
        "mission.execute" => RiskLevel::Execute,
        _ => RiskLevel::Modify,
    };
    let action = ActionRequest {
        action: "ecosystem.permission".to_owned(),
        tool: format!("ecosystem.{}", request.permission),
        agent_id: None,
        mission_id: None,
        task_id: None,
        params: serde_json::json!({"extension_id": id, "permission": request.permission}),
        target: Some(id.clone()),
        risk,
        idempotency_key: None,
        context: serde_json::json!({"source": "ecosystem"}),
    };
    let decision = state.policy.evaluate_detailed(&action).await?;
    let now = Utc::now();
    let (status, reason) = match decision {
        PolicyDecision::Allow => (PermissionStatus::Granted, "policy allowed".to_owned()),
        PolicyDecision::Deny { reason } => {
            let permission = ExtensionPermission {
                id: uuid::Uuid::now_v7().to_string(),
                workspace_id: state.workspace.id.to_string(),
                extension_id: id,
                permission: request.permission,
                status: PermissionStatus::Denied,
                scope: request.scope,
                reason: reason.clone(),
                created_at: now,
                expires_at: None,
            };
            state.db.save_extension_permission(&permission).await?;
            return Err(ApiError::forbidden(reason));
        }
        PolicyDecision::RequireApproval { reason, .. } => {
            let approval = state
                .approvals
                .request(&state.workspace.id, &action, reason.clone())
                .await?;
            AuditService::new(state.db.clone())
                .record(
                    &state.workspace.id,
                    "permission.approval_requested",
                    "ecosystem",
                    "permission.approval_requested",
                    Some(&approval.id.to_string()),
                    Some("pending"),
                    serde_json::json!({
                        "extension_id": id,
                        "permission": request.permission,
                        "reason": reason
                    }),
                )
                .await?;
            return Ok(Json(serde_json::json!({
                "status": "approval_required",
                "approval": approval,
                "extension_id": id,
                "permission": request.permission
            })));
        }
    };
    let permission = ExtensionPermission {
        id: uuid::Uuid::now_v7().to_string(),
        workspace_id: state.workspace.id.to_string(),
        extension_id: id,
        permission: request.permission,
        status,
        scope: request.scope,
        reason: reason.clone(),
        created_at: now,
        expires_at: None,
    };
    state.db.save_extension_permission(&permission).await?;
    AuditService::new(state.db.clone())
        .record(
            &state.workspace.id,
            "permission.granted",
            "ecosystem",
            "permission.granted",
            Some(&permission.id),
            Some("allowed"),
            serde_json::json!({"extension_id": permission.extension_id, "permission": permission.permission, "reason": reason}),
        )
        .await?;
    Ok(Json(
        serde_json::json!({ "status": "granted", "permission": permission }),
    ))
}

async fn revoke_permission(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<ExtensionPermission>> {
    let mut permission = state.db.get_extension_permission(&id).await?;
    if permission.workspace_id != state.workspace.id.to_string() {
        return Err(ApiError::forbidden(
            "permission belongs to another workspace",
        ));
    }
    permission.status = PermissionStatus::Revoked;
    permission.reason = "revoked by operator".to_owned();
    state.db.save_extension_permission(&permission).await?;
    AuditService::new(state.db.clone())
        .record(
            &state.workspace.id,
            "permission.revoked",
            "ecosystem",
            "permission.revoked",
            Some(&permission.id),
            Some("allowed"),
            serde_json::json!({"extension_id": permission.extension_id, "permission": permission.permission}),
        )
        .await?;
    Ok(Json(permission))
}

pub async fn grant_permission_from_approval(
    state: &AppState,
    approval: &vexelyn_domain::policy::Approval,
) -> ApiResult<Option<ExtensionPermission>> {
    if approval.action != "ecosystem.permission" {
        return Ok(None);
    }
    if approval.workspace_id != state.workspace.id {
        return Err(ApiError::forbidden("approval belongs to another workspace"));
    }
    let extension_id = approval
        .params
        .get("extension_id")
        .and_then(|value| value.as_str())
        .ok_or_else(|| ApiError::bad_request("approval has no extension_id"))?;
    let permission_name = approval
        .params
        .get("permission")
        .and_then(|value| value.as_str())
        .ok_or_else(|| ApiError::bad_request("approval has no permission"))?;
    let extension = state
        .db
        .get_extension(state.workspace.id.as_str(), extension_id)
        .await?;
    if extension.status != ExtensionStatus::Active {
        return Err(ApiError::conflict("extension is no longer active"));
    }
    if !extension
        .manifest
        .permissions
        .iter()
        .any(|item| item == permission_name)
    {
        return Err(ApiError::bad_request("permission is no longer declared"));
    }
    let now = Utc::now();
    let permission = ExtensionPermission {
        id: uuid::Uuid::now_v7().to_string(),
        workspace_id: state.workspace.id.to_string(),
        extension_id: extension_id.to_owned(),
        permission: permission_name.to_owned(),
        status: PermissionStatus::Granted,
        scope: "workspace".to_owned(),
        reason: format!(
            "approved by {}",
            approval.decided_by.as_deref().unwrap_or("user")
        ),
        created_at: now,
        expires_at: None,
    };
    state.db.save_extension_permission(&permission).await?;
    AuditService::new(state.db.clone())
        .record(
            &state.workspace.id,
            "permission.approval_granted",
            "ecosystem",
            "permission.approval_granted",
            Some(&approval.id.to_string()),
            Some("allowed"),
            serde_json::json!({
                "extension_id": extension_id,
                "permission": permission_name
            }),
        )
        .await?;
    Ok(Some(permission))
}

#[derive(Debug, serde::Deserialize)]
struct VerifyCapabilityRequest {
    tool: String,
}

async fn verify_capability(
    State(state): State<Arc<AppState>>,
    Path((id, capability)): Path<(String, String)>,
    Json(request): Json<VerifyCapabilityRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let extension = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    if !extension
        .manifest
        .capabilities
        .iter()
        .any(|item| item == &capability)
    {
        return Err(ApiError::bad_request(
            "capability is not declared by this extension",
        ));
    }
    let resolver = vexelyn_runtime::capability::CapabilityResolver::new(
        &state.db,
        &state.workspace.id,
        state.tools.registry(),
    );
    let decision = resolver
        .verify_tool_capability(&id, &capability, &request.tool)
        .await?;
    AuditService::new(state.db.clone())
        .record(
            &state.workspace.id,
            "capability.verification",
            "ecosystem",
            &capability,
            Some(&id),
            Some(if decision.verified {
                "verified"
            } else {
                "failed"
            }),
            serde_json::json!({"tool": request.tool, "reason": decision.reason}),
        )
        .await?;
    Ok(Json(serde_json::json!({ "decision": decision })))
}

async fn extension_capabilities(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let extension = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    let mut capabilities = Vec::new();
    for capability in &extension.manifest.capabilities {
        let verification = state
            .db
            .capability_verification(state.workspace.id.as_str(), &id, capability)
            .await?;
        let state = match verification.as_ref() {
            None => "unknown",
            Some(record) if record.verified => "verified",
            Some(record)
                if record
                    .error
                    .as_deref()
                    .is_some_and(|error| error.contains("no functional verifier")) =>
            {
                "unsupported"
            }
            Some(_) => "failed",
        };
        capabilities.push(serde_json::json!({
            "capability": capability,
            "declared": true,
            "state": state,
            "verification": verification,
            "extension_status": extension.status
        }));
    }
    Ok(Json(serde_json::json!({ "capabilities": capabilities })))
}

async fn capability_history(
    State(state): State<Arc<AppState>>,
    Path((id, capability)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let extension = state
        .db
        .get_extension(state.workspace.id.as_str(), &id)
        .await?;
    if !extension
        .manifest
        .capabilities
        .iter()
        .any(|item| item == &capability)
    {
        return Err(ApiError::not_found(
            "capability is not declared by this extension",
        ));
    }
    Ok(Json(serde_json::json!({
        "capability": capability,
        "history": state.db.list_capability_history(state.workspace.id.as_str(), &id, &capability).await?
    })))
}

async fn agent_capabilities(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let agent = state
        .db
        .get_agent(&vexelyn_domain::ids::AgentId::from(id))
        .await?;
    let resolver = vexelyn_runtime::capability::CapabilityResolver::new(
        &state.db,
        &state.workspace.id,
        state.tools.registry(),
    );
    let mut decisions = Vec::new();
    for tool in &agent.tools {
        let decision = resolver.resolve_tool(&agent, tool).await?;
        let risk = state
            .tools
            .registry()
            .get(tool)
            .map(|descriptor| descriptor.risk())
            .unwrap_or(vexelyn_domain::policy::RiskLevel::Execute);
        let action = vexelyn_domain::policy::ActionRequest {
            action: tool.clone(),
            tool: tool.clone(),
            agent_id: Some(agent.id.clone()),
            mission_id: None,
            task_id: None,
            params: serde_json::json!({}),
            target: None,
            risk,
            idempotency_key: None,
            context: serde_json::Value::Null,
        };
        let policy = state.tools.policy_preview(&action, &agent.tools).await;
        let mut value = serde_json::to_value(decision)
            .map_err(|error| ApiError::bad_request(error.to_string()))?;
        let (policy_allowed, approval_required, policy_reason) = match policy {
            Ok(vexelyn_domain::policy::PolicyDecision::Allow) => (true, false, None),
            Ok(vexelyn_domain::policy::PolicyDecision::RequireApproval { reason, .. }) => {
                (false, true, Some(reason))
            }
            Ok(vexelyn_domain::policy::PolicyDecision::Deny { reason }) => {
                (false, false, Some(reason))
            }
            Err(error) => (false, false, Some(error.to_string())),
        };
        if let Some(object) = value.as_object_mut() {
            object.insert(
                "policy_allowed".to_owned(),
                serde_json::json!(policy_allowed),
            );
            object.insert(
                "approval_required".to_owned(),
                serde_json::json!(approval_required),
            );
            object.insert("approval_granted".to_owned(), serde_json::json!(false));
            object.insert("policy_reason".to_owned(), serde_json::json!(policy_reason));
        }
        decisions.push(value);
    }
    let applications: Vec<serde_json::Value> = state
        .db
        .list_apps(state.workspace.id.as_str())
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|app| app.connection_state == "connected" && app.status != "disabled")
        .map(|app| {
            let capabilities: Vec<serde_json::Value> = app
                .manifest
                .get("capabilities")
                .and_then(|value| value.as_array())
                .map(|items| {
                    items
                        .iter()
                        .map(|item| {
                            serde_json::json!({
                                "id": item.get("id").cloned().unwrap_or_default(),
                                "method": item.get("method").cloned().unwrap_or_default(),
                                "path": item.get("path").cloned().unwrap_or_default(),
                                "tool": "connector.request",
                                "connector_id": app.connector_id,
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            serde_json::json!({
                "id": app.id,
                "name": app.name,
                "kind": app.kind,
                "status": app.status,
                "connected": true,
                "capabilities": capabilities,
            })
        })
        .collect();
    Ok(Json(serde_json::json!({
        "agent_id": agent.id,
        "workspace_id": state.workspace.id,
        "capabilities": decisions,
        "applications": applications,
    })))
}
