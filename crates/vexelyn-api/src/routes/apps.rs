//! App Ecosystem Engine API: registry, connector app creation, OpenAPI builder,
//! extension/MCP/plugin registration, lifecycle and capability bridge.

use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use std::sync::Arc;
use uuid::Uuid;
use vexelyn_connectors::manager::{ConnectorConfig, ConnectorKind, OAuthConfig};
use vexelyn_domain::ecosystem::{
    ExtensionManifest, ExtensionRecord, ExtensionStatus, validate_manifest,
};
use vexelyn_domain::ids::VaultItemId;
use vexelyn_store::AppRecord;

use crate::app_manifest::{ValidationFacts, find_plaintext_secret, parse_openapi, validate_app};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/ecosystem/apps", get(list))
        .route("/ecosystem/apps/events", get(events))
        .route("/ecosystem/apps/connector", post(create_connector))
        .route("/ecosystem/apps/from-openapi", post(create_from_openapi))
        .route("/ecosystem/apps/extension", post(register_extension))
        .route("/ecosystem/apps/plugin", post(register_plugin))
        .route("/ecosystem/apps/mcp", post(register_mcp))
        .route("/ecosystem/apps/{id}", get(inspect))
        .route("/ecosystem/apps/{id}/capabilities", get(capabilities))
        .route("/ecosystem/apps/{id}/test", post(test))
        .route("/ecosystem/apps/{id}/oauth/start", post(oauth_start))
        .route("/ecosystem/apps/{id}/graphql", post(graphql))
        .route(
            "/ecosystem/apps/{id}/accounts",
            get(list_accounts).post(add_account),
        )
        .route(
            "/ecosystem/apps/{id}/accounts/{account_id}",
            axum::routing::delete(remove_account),
        )
        .route(
            "/ecosystem/apps/{id}/accounts/{account_id}/oauth/start",
            post(account_oauth_start),
        )
        .route(
            "/ecosystem/apps/{id}/accounts/{account_id}/default",
            post(account_default),
        )
        .route(
            "/ecosystem/apps/{id}/accounts/{account_id}/disconnect",
            post(account_disconnect),
        )
        .route(
            "/ecosystem/apps/{id}/accounts/{account_id}/revoke",
            post(account_revoke),
        )
        .route("/ecosystem/apps/{id}/oauth/refresh", post(oauth_refresh))
        .route("/ecosystem/apps/{id}/oauth/revoke", post(oauth_revoke))
        .route(
            "/ecosystem/apps/{id}/allowed-tools",
            post(set_allowed_tools),
        )
        .route("/ecosystem/apps/{id}/verify", post(verify))
        .route("/ecosystem/apps/{id}/validations", get(validations))
        .route("/ecosystem/intelligence", get(intelligence))
        .route("/ecosystem/apps/{id}/enable", post(enable))
        .route("/ecosystem/apps/{id}/disable", post(disable))
        .route("/ecosystem/apps/{id}/favorite", post(toggle_favorite))
        .route("/ecosystem/apps/{id}/uninstall", post(uninstall))
        .route("/ecosystem/apps/{id}/quarantine", post(quarantine))
        .route("/ecosystem/apps/{id}/restore", post(restore))
        .route("/ecosystem/apps/{id}/export", get(export_app))
        .route("/ecosystem/apps/import", post(import_app))
        .route("/ecosystem/apps/validate", post(validate_document))
        .route("/ecosystem/apps/export", get(export_all))
        .route("/ecosystem/apps/import-bulk", post(import_bulk))
        .route("/ecosystem/discover", get(discover))
        .route("/ecosystem/discover/{id}/install", post(discover_install))
        .route("/ecosystem/overview", get(overview))
}

#[derive(Debug, serde::Deserialize)]
struct ListQuery {
    #[serde(default)]
    q: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    status: String,
    #[serde(default)]
    favorite: bool,
}

#[derive(Debug, serde::Deserialize)]
struct CapabilityInput {
    id: String,
    method: String,
    path: String,
    #[serde(default)]
    description: String,
}

#[derive(Debug, serde::Deserialize)]
struct ConnectorAppRequest {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: String,
    base_url: String,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    capabilities: Vec<CapabilityInput>,
    #[serde(default)]
    test_path: Option<String>,
    #[serde(default)]
    auth_kind: Option<String>,
    #[serde(default)]
    api_key_header: Option<String>,
    #[serde(default)]
    min_interval_ms: u64,
    #[serde(default)]
    graphql_path: Option<String>,
    #[serde(default)]
    oauth: Option<OAuthRequest>,
    #[serde(default)]
    vendor: String,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct OAuthRequest {
    authorization_url: String,
    token_url: String,
    client_id: String,
    #[serde(default)]
    client_secret: Option<String>,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    redirect_uri: Option<String>,
    #[serde(default)]
    revocation_url: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct OpenApiRequest {
    document: serde_json::Value,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    api_key: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct ExtensionAppRequest {
    manifest: ExtensionManifest,
    #[serde(default)]
    category: String,
}

#[derive(Debug, serde::Deserialize)]
struct PluginAppRequest {
    plugin_id: String,
}

#[derive(Debug, serde::Deserialize)]
struct McpAppRequest {
    server_id: String,
}

fn normalize_category(value: &str) -> String {
    let trimmed = value.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        "other".to_owned()
    } else {
        trimmed
    }
}

/// MCP capabilities keep their real description and JSON schema, and are only
/// executable when the server is connected.
fn mcp_capability_list(
    manifest: &serde_json::Value,
    connected: bool,
    allowed: &[String],
) -> Vec<serde_json::Value> {
    manifest
        .get("tools")
        .and_then(|value| value.as_array())
        .map(|tools| {
            tools
                .iter()
                .filter_map(|tool| {
                    let name = tool.get("name").and_then(|value| value.as_str())?;
                    let allowed_by_server = allowed.is_empty() || allowed.iter().any(|item| item == name);
                    Some(serde_json::json!({
                        "id": name,
                        "description": tool.get("description").cloned().unwrap_or_default(),
                        "input_schema": tool.get("input_schema").cloned().unwrap_or(serde_json::Value::Null),
                        "tool": "mcp.call",
                        "executable": connected && allowed_by_server,
                        "allowed": allowed_by_server,
                        "reason": if !allowed_by_server {
                            "outil non autorisé par l'allow-list du serveur"
                        } else if connected { "serveur MCP connecté" } else { "serveur MCP non connecté" },
                    }))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn validate_capabilities(capabilities: &[CapabilityInput]) -> ApiResult<()> {
    if capabilities.is_empty() {
        return Err(ApiError::bad_request(
            "at least one capability is required (id, method, path)",
        ));
    }
    if capabilities.len() > 50 {
        return Err(ApiError::bad_request("at most 50 capabilities are allowed"));
    }
    let mut seen = std::collections::HashSet::new();
    for capability in capabilities {
        let id = capability.id.trim();
        if id.is_empty() {
            return Err(ApiError::bad_request("capability id is required"));
        }
        if !seen.insert(id.to_owned()) {
            return Err(ApiError::conflict(format!(
                "duplicate capability id '{id}'"
            )));
        }
        let method = capability.method.to_ascii_uppercase();
        if !matches!(method.as_str(), "GET" | "POST" | "PUT" | "PATCH" | "DELETE") {
            return Err(ApiError::bad_request(format!(
                "capability '{id}' has an unsupported method '{method}'"
            )));
        }
        if !capability.path.starts_with('/') || capability.path.contains("://") {
            return Err(ApiError::bad_request(format!(
                "capability '{id}' path must be relative and start with '/'"
            )));
        }
    }
    Ok(())
}

async fn persist_app(state: &AppState, app: &AppRecord) -> ApiResult<()> {
    state.db.save_app(app).await?;
    state
        .db
        .save_app_version(&app.id, &app.version, &app.manifest)
        .await?;
    Ok(())
}

async fn list(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ListQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let workspace = state.workspace.id.as_str();
    let apps = state.db.list_apps(workspace).await?;
    let needle = query.q.trim().to_ascii_lowercase();
    let filtered: Vec<&AppRecord> = apps
        .iter()
        .filter(|app| {
            (needle.is_empty()
                || app.name.to_ascii_lowercase().contains(&needle)
                || app.description.to_ascii_lowercase().contains(&needle)
                || app.tags.iter().any(|tag| tag.contains(&needle)))
                && (query.kind.is_empty() || app.kind == query.kind)
                && (query.status.is_empty() || app.status == query.status)
                && (!query.favorite || app.favorite)
        })
        .collect();
    Ok(Json(serde_json::json!({
        "apps": filtered,
        "count": filtered.len(),
        "total": apps.len(),
    })))
}

async fn events(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    Ok(Json(serde_json::json!({
        "events": state.db.recent_app_events(state.workspace.id.as_str(), 50).await?
    })))
}

pub(crate) async fn create_connector_from_json(
    state: Arc<AppState>,
    body: serde_json::Value,
) -> ApiResult<Json<serde_json::Value>> {
    let request: ConnectorAppRequest = serde_json::from_value(body)
        .map_err(|error| ApiError::bad_request(format!("invalid connector manifest: {error}")))?;
    create_connector(State(state), Json(request)).await
}

async fn inspect(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let versions = state.db.app_versions(&id).await?;
    let events = state.db.app_events(&id, 50).await?;
    Ok(Json(serde_json::json!({
        "app": app,
        "versions": versions,
        "events": events,
    })))
}

async fn capabilities(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let connected = app.connection_state == "connected";
    let mut capabilities = Vec::new();
    match app.kind.as_str() {
        "connector" => {
            let declared: Vec<CapabilityInput> = app
                .manifest
                .get("capabilities")
                .cloned()
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default();
            let blocked = matches!(app.status.as_str(), "quarantined" | "disabled");
            for capability in declared {
                capabilities.push(serde_json::json!({
                    "id": capability.id,
                    "method": capability.method,
                    "path": capability.path,
                    "description": capability.description,
                    "tool": "connector.request",
                    "executable": connected && !blocked,
                    "reason": if blocked {
                        "application en quarantaine ou désactivée".to_owned()
                    } else if connected {
                        "connected connector; call connector.request with this connector_id".to_owned()
                    } else {
                        "app is not connected".to_owned()
                    },
                }));
            }
        }
        "extension" => {
            for capability in &app.capabilities {
                capabilities.push(serde_json::json!({
                    "id": capability,
                    "tool": "ecosystem extension capability",
                    "executable": app.status != "disabled" && app.status != "quarantined",
                    "reason": "verify with /ecosystem/extensions/{id}/capabilities before execution",
                }));
            }
        }
        "plugin" => {
            for capability in &app.capabilities {
                capabilities.push(serde_json::json!({
                    "id": capability,
                    "tool": "plugin.invoke",
                    "executable": app.status != "disabled" && app.status != "quarantined",
                }));
            }
        }
        "mcp" => {
            let connected = app.connection_state == "connected";
            let allowed = app
                .manifest
                .get("allowed_tools")
                .and_then(|value| value.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_owned))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for capability in mcp_capability_list(&app.manifest, connected, &allowed) {
                capabilities.push(capability);
            }
        }
        _ => {}
    }
    Ok(Json(serde_json::json!({
        "app_id": app.id,
        "kind": app.kind,
        "connected": connected,
        "capabilities": capabilities,
    })))
}

async fn create_connector(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ConnectorAppRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    validate_capabilities(&request.capabilities)?;
    if request.name.trim().is_empty() {
        return Err(ApiError::bad_request("app name is required"));
    }
    let test_path = request.test_path.unwrap_or_default();
    if !test_path.is_empty() && (!test_path.starts_with('/') || test_path.contains("://")) {
        return Err(ApiError::bad_request("test_path must be relative"));
    }
    let app_id = Uuid::now_v7().to_string();
    let vault_ref = match request
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(secret) => {
            let item = state
                .vault
                .put(
                    &state.workspace.id,
                    &format!("App {}", request.name.trim()),
                    "api_key",
                    secret,
                    serde_json::json!({ "app_id": app_id }),
                )
                .await?;
            Some(format!("vault://{}", item.id))
        }
        None => None,
    };
    let mut oauth_config: Option<OAuthConfig> = None;
    if let Some(request_oauth) = request.oauth.clone() {
        let client_secret_ref = match request_oauth
            .client_secret
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            Some(secret) => {
                let item = state
                    .vault
                    .put(
                        &state.workspace.id,
                        &format!("OAuth client {}", request.name.trim()),
                        "oauth_client_secret",
                        secret,
                        serde_json::json!({ "app_id": app_id }),
                    )
                    .await?;
                Some(format!("vault://{}", item.id))
            }
            None => None,
        };
        oauth_config = Some(OAuthConfig {
            authorization_url: request_oauth.authorization_url,
            token_url: request_oauth.token_url,
            client_id: request_oauth.client_id,
            client_secret_ref,
            scopes: request_oauth.scopes,
            revocation_url: request_oauth.revocation_url,
            redirect_uri: request_oauth
                .redirect_uri
                .unwrap_or_else(|| "http://127.0.0.1:8787/api/v1/oauth/callback".to_owned()),
        });
    }
    let connector = state
        .connectors
        .create(ConnectorConfig {
            id: String::new(),
            name: request.name.trim().to_owned(),
            kind: ConnectorKind::GenericHttp,
            base_url: request.base_url.trim().to_owned(),
            auth_ref: vault_ref.clone(),
            headers: Default::default(),
            auth_header: request
                .api_key_header
                .clone()
                .map(|header| header.trim().to_owned())
                .filter(|header| !header.is_empty()),
            min_interval_ms: request.min_interval_ms,
            oauth: oauth_config.clone(),
            enabled: true,
            status: "unconfigured".to_owned(),
            last_error: None,
        })
        .await?;
    let now = Utc::now();
    let version = request.version.unwrap_or_else(|| "1.0.0".to_owned());
    let auth_kind = request.auth_kind.clone().unwrap_or_else(|| {
        if oauth_config.is_some() {
            "oauth".to_owned()
        } else if vault_ref.is_some() {
            "api_key".to_owned()
        } else {
            "none".to_owned()
        }
    });
    let manifest = serde_json::json!({
        "kind": "connector",
        "base_url": request.base_url.trim(),
        "auth": {
            "kind": auth_kind,
            "header": request.api_key_header,
            "oauth": oauth_config.as_ref().map(|oauth| serde_json::json!({
                "authorization_url": oauth.authorization_url,
                "token_url": oauth.token_url,
                "client_id": oauth.client_id,
                "scopes": oauth.scopes,
                "client_secret_ref": oauth.client_secret_ref,
            })),
        },
        "vault_ref": vault_ref,
        "test_path": test_path,
        "min_interval_ms": request.min_interval_ms,
        "graphql_path": request.graphql_path,
        "capabilities": request.capabilities.iter().map(|capability| serde_json::json!({
            "id": capability.id,
            "method": capability.method.to_ascii_uppercase(),
            "path": capability.path,
            "description": capability.description,
        })).collect::<Vec<_>>(),
    });
    let app = AppRecord {
        id: app_id,
        workspace_id: state.workspace.id.to_string(),
        name: request.name.trim().to_owned(),
        description: request.description,
        category: normalize_category(&request.category),
        vendor: request.vendor,
        version,
        kind: "connector".to_owned(),
        manifest,
        capabilities: request
            .capabilities
            .iter()
            .map(|capability| capability.id.clone())
            .collect(),
        auth_kind: auth_kind.clone(),
        connector_id: Some(connector.id.clone()),
        extension_id: None,
        plugin_id: None,
        mcp_server_id: None,
        status: "installed".to_owned(),
        connection_state: "disconnected".to_owned(),
        last_error: None,
        favorite: false,
        tags: request.tags,
        created_at: now,
        updated_at: now,
    };
    persist_app(&state, &app).await?;
    let _ = state
        .db
        .add_app_event(&app.id, "installed", "REST connector registered")
        .await;
    Ok(Json(serde_json::json!({
        "app": app,
        "connector": connector,
        "active": true,
        "note": "Appel réel via l'outil connector.request (SSRF/approbations/politiques existants).",
    })))
}

async fn create_from_openapi(
    State(state): State<Arc<AppState>>,
    Json(request): Json<OpenApiRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let parsed = parse_openapi(&request.document).map_err(ApiError::bad_request)?;
    let base_url = request
        .base_url
        .clone()
        .or(parsed.base_url.clone())
        .ok_or_else(|| {
            ApiError::bad_request("no server URL in the document; provide base_url explicitly")
        })?;
    let capabilities: Vec<CapabilityInput> = parsed
        .capabilities
        .iter()
        .map(|capability| CapabilityInput {
            id: capability.id.clone(),
            method: capability.method.clone(),
            path: capability.path.clone(),
            description: capability.description.clone(),
        })
        .collect();
    let connector_request = ConnectorAppRequest {
        name: request.name.unwrap_or(parsed.name.clone()),
        description: format!(
            "Connecteur généré depuis une documentation OpenAPI ({})",
            parsed.version
        ),
        category: "developer".to_owned(),
        base_url,
        api_key: request.api_key,
        capabilities,
        test_path: None,
        auth_kind: None,
        api_key_header: None,
        min_interval_ms: 0,
        graphql_path: None,
        oauth: None,
        vendor: String::new(),
        version: Some(parsed.version.clone()),
        tags: vec!["generated".to_owned(), "openapi".to_owned()],
    };
    let Json(created) = create_connector(State(state), Json(connector_request)).await?;
    Ok(Json(serde_json::json!({
        "generated": true,
        "app": created["app"],
        "connector": created["connector"],
        "capabilities": created["app"]["capabilities"],
        "note": "Manifeste généré puis installé explicitement; aucune activation implicite d'un autre composant.",
    })))
}

async fn register_extension(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ExtensionAppRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = register_extension_app(&state, request.manifest, &request.category).await?;
    Ok(Json(serde_json::json!({ "app": app })))
}

async fn register_extension_app(
    state: &AppState,
    manifest: ExtensionManifest,
    category: &str,
) -> ApiResult<AppRecord> {
    validate_manifest(&manifest).map_err(ApiError::bad_request)?;
    let workspace = state.workspace.id.as_str();
    if state
        .db
        .get_extension(workspace, &manifest.id)
        .await
        .is_ok()
    {
        return Err(ApiError::conflict("extension id already exists"));
    }
    let now = Utc::now();
    state
        .db
        .save_extension(&ExtensionRecord {
            workspace_id: workspace.to_owned(),
            manifest: manifest.clone(),
            status: ExtensionStatus::Registered,
            validation_error: None,
            created_at: now,
            updated_at: now,
        })
        .await?;
    let app = AppRecord {
        id: Uuid::now_v7().to_string(),
        workspace_id: workspace.to_owned(),
        name: manifest.name.clone(),
        description: manifest.description.clone(),
        category: normalize_category(category),
        vendor: String::new(),
        version: manifest.version.clone(),
        kind: "extension".to_owned(),
        manifest: serde_json::to_value(&manifest).unwrap_or_default(),
        capabilities: manifest.capabilities.clone(),
        auth_kind: "none".to_owned(),
        connector_id: None,
        extension_id: Some(manifest.id.clone()),
        plugin_id: None,
        mcp_server_id: None,
        status: "installed".to_owned(),
        connection_state: "disconnected".to_owned(),
        last_error: None,
        favorite: false,
        tags: Vec::new(),
        created_at: now,
        updated_at: now,
    };
    persist_app(state, &app).await?;
    let _ = state
        .db
        .add_app_event(&app.id, "installed", "extension manifest registered")
        .await;
    Ok(app)
}

async fn register_plugin(
    State(state): State<Arc<AppState>>,
    Json(request): Json<PluginAppRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let plugin = state
        .plugins
        .list()
        .await?
        .into_iter()
        .find(|plugin| plugin.id == request.plugin_id)
        .ok_or_else(|| ApiError::not_found("plugin not installed"))?;
    let app = plugin_app(&state, &plugin).await?;
    persist_app(&state, &app).await?;
    let _ = state
        .db
        .add_app_event(&app.id, "installed", "isolated plugin registered")
        .await;
    Ok(Json(serde_json::json!({ "app": app })))
}

async fn register_mcp(
    State(state): State<Arc<AppState>>,
    Json(request): Json<McpAppRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let server = state
        .mcp
        .list()
        .await?
        .into_iter()
        .find(|server| server.id == request.server_id || server.name == request.server_id)
        .ok_or_else(|| ApiError::not_found("MCP server not found"))?;
    let now = Utc::now();
    let app = AppRecord {
        id: Uuid::now_v7().to_string(),
        workspace_id: state.workspace.id.to_string(),
        name: server.name.clone(),
        description: format!("Serveur MCP ({:?})", server.transport),
        category: "mcp".to_owned(),
        vendor: String::new(),
        version: "1.0.0".to_owned(),
        kind: "mcp".to_owned(),
        manifest: serde_json::json!({
            "kind": "mcp",
            "server_id": server.id,
            "transport": server.transport,
            "tools": server.tools,
            "allowed_tools": server.allowed_tools,
        }),
        capabilities: server.tools.iter().map(|tool| tool.name.clone()).collect(),
        auth_kind: "none".to_owned(),
        connector_id: None,
        extension_id: None,
        plugin_id: None,
        mcp_server_id: Some(server.id.clone()),
        status: if server.enabled {
            "installed".to_owned()
        } else {
            "disabled".to_owned()
        },
        connection_state: if server.status == "connected" {
            "connected".to_owned()
        } else {
            "disconnected".to_owned()
        },
        last_error: server.last_error.clone(),
        favorite: false,
        tags: Vec::new(),
        created_at: now,
        updated_at: now,
    };
    persist_app(&state, &app).await?;
    let _ = state
        .db
        .add_app_event(&app.id, "installed", "MCP server registered")
        .await;
    Ok(Json(serde_json::json!({ "app": app })))
}

#[derive(Debug, serde::Deserialize)]
struct AllowedToolsRequest {
    #[serde(default)]
    tools: Vec<String>,
}

async fn set_allowed_tools(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<AllowedToolsRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    if app.kind != "mcp" {
        return Err(ApiError::bad_request(
            "allowed tools can only be set on MCP apps",
        ));
    }
    let Some(server_id) = app.mcp_server_id.clone() else {
        return Err(ApiError::bad_request("app has no MCP server"));
    };
    let server = state
        .mcp
        .set_allowed_tools(&server_id, request.tools.clone())
        .await?;
    app.manifest["allowed_tools"] = serde_json::json!(server.allowed_tools);
    app.updated_at = Utc::now();
    state.db.save_app(&app).await?;
    state
        .db
        .add_app_event(
            &app.id,
            "allow_list_updated",
            &format!("{} outil(s)", server.allowed_tools.len()),
        )
        .await?;
    Ok(Json(serde_json::json!({
        "app": app,
        "server": server,
        "note": "Liste vide = tous les outils découverts sont autorisés; sinon seuls les noms listés passent.",
    })))
}

#[derive(Debug, serde::Deserialize)]
struct GraphqlRequest {
    query: String,
    #[serde(default)]
    variables: serde_json::Value,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    approval_id: Option<String>,
}

async fn graphql(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<GraphqlRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let Some(connector_id) = app.connector_id.clone() else {
        return Err(ApiError::bad_request("not a connector app"));
    };
    let path = request
        .path
        .or_else(|| {
            app.manifest
                .get("graphql_path")
                .and_then(|value| value.as_str())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "/graphql".to_owned());
    if !path.starts_with('/') || path.contains("://") {
        return Err(ApiError::bad_request("graphql path must be relative"));
    }
    let body = serde_json::json!({
        "query": request.query,
        "variables": request.variables,
    })
    .to_string();
    let mut headers = std::collections::BTreeMap::new();
    headers.insert("content-type".to_owned(), "application/json".to_owned());
    let result = crate::routes::connectors::execute_request(
        &state,
        &connector_id,
        crate::routes::connectors::RequestBody {
            method: "POST".to_owned(),
            path,
            query: Default::default(),
            headers,
            body: Some(body),
            approval_id: request.approval_id,
        },
    )
    .await?;
    state
        .db
        .add_app_event(&app.id, "graphql", "requête GraphQL exécutée")
        .await?;
    Ok(Json(serde_json::json!({
        "app_id": app.id,
        "result": result,
    })))
}

async fn oauth_revoke(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let Some(connector_id) = app.connector_id.clone() else {
        return Err(ApiError::bad_request("not a connector app"));
    };
    let connector = state.connectors.revoke_oauth(&connector_id).await?;
    app.connection_state = "disconnected".to_owned();
    app.status = "installed".to_owned();
    app.last_error = None;
    app.updated_at = Utc::now();
    state.db.save_app(&app).await?;
    state
        .db
        .add_app_event(&app.id, "revoked", "OAuth grant revoked")
        .await?;
    Ok(Json(serde_json::json!({
        "connector": connector,
        "revoked": true,
        "app": app,
        "note": "Grant révoqué (si le provider expose une URL de révocation) et secret supprimé du Vault.",
    })))
}

async fn oauth_refresh(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let Some(connector_id) = app.connector_id.clone() else {
        return Err(ApiError::bad_request("not a connector app"));
    };
    let connector = state.connectors.refresh_oauth(&connector_id).await?;
    Ok(Json(serde_json::json!({
        "connector": connector,
        "refreshed": true,
        "note": "Le nouveau token reste dans le Vault ; seul son statut est renvoyé.",
    })))
}

async fn oauth_start(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let Some(connector_id) = app.connector_id.clone() else {
        return Err(ApiError::bad_request("not a connector app"));
    };
    let start = state.connectors.start_oauth(&connector_id).await?;
    Ok(Json(serde_json::json!({
        "authorization_url": start.authorization_url,
        "state": start.state,
        "note": "Ouvrez l'URL dans le navigateur ; le callback existant termine l'échange et stocke le token dans le Vault. Aucun secret n'est renvoyé ici.",
    })))
}

async fn test(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let Some(connector_id) = app.connector_id.clone() else {
        return Err(ApiError::bad_request(
            "only connector apps can be tested from here",
        ));
    };
    let test_path = app
        .manifest
        .get("test_path")
        .and_then(|value| value.as_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("/")
        .to_owned();
    match state
        .connectors
        .request(
            &connector_id,
            "GET",
            &test_path,
            Default::default(),
            Default::default(),
            None,
        )
        .await
    {
        Ok(response) if !(200..400).contains(&response.status) => {
            app.connection_state = "failed".to_owned();
            app.status = "failed".to_owned();
            app.last_error = Some(format!("HTTP {}", response.status));
            app.updated_at = Utc::now();
            state.db.save_app(&app).await?;
            state
                .db
                .add_app_event(&app.id, "test_failed", &format!("HTTP {}", response.status))
                .await?;
            Ok(Json(serde_json::json!({
                "app": app,
                "ok": false,
                "error": format!("HTTP {}", response.status),
                "response": { "status": response.status, "body_preview": response.body.chars().take(500).collect::<String>() },
            })))
        }
        Ok(response) => {
            app.connection_state = "connected".to_owned();
            app.status = "connected".to_owned();
            app.last_error = None;
            app.updated_at = Utc::now();
            state.db.save_app(&app).await?;
            state
                .db
                .add_app_event(&app.id, "connected", &format!("HTTP {}", response.status))
                .await?;
            Ok(Json(serde_json::json!({
                "app": app,
                "ok": true,
                "response": { "status": response.status, "truncated": response.truncated, "headers": response.headers, "body_preview": response.body.chars().take(500).collect::<String>() },
            })))
        }
        Err(error) => {
            app.connection_state = "failed".to_owned();
            app.status = "failed".to_owned();
            app.last_error = Some(error.to_string());
            app.updated_at = Utc::now();
            state.db.save_app(&app).await?;
            state
                .db
                .add_app_event(&app.id, "test_failed", &error.to_string())
                .await?;
            Ok(Json(serde_json::json!({
                "app": app,
                "ok": false,
                "error": error.to_string(),
            })))
        }
    }
}

async fn enable(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    set_enabled(state, id, true).await
}

async fn disable(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    set_enabled(state, id, false).await
}

async fn set_enabled(
    state: Arc<AppState>,
    id: String,
    enabled: bool,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    match app.kind.as_str() {
        "connector" => {
            if let Some(connector_id) = &app.connector_id {
                state.connectors.set_enabled(connector_id, enabled).await?;
            }
        }
        "extension" => {
            if let Some(extension_id) = &app.extension_id {
                let mut record = state
                    .db
                    .get_extension(state.workspace.id.as_str(), extension_id)
                    .await?;
                record.status = if enabled {
                    ExtensionStatus::Active
                } else {
                    ExtensionStatus::Disabled
                };
                record.updated_at = Utc::now();
                state.db.save_extension(&record).await?;
            }
        }
        "plugin" => {
            if let Some(plugin_id) = &app.plugin_id {
                if enabled {
                    state.plugins.enable(plugin_id).await?;
                } else {
                    state.plugins.disable(plugin_id).await?;
                }
            }
        }
        // MCP servers are enabled/disabled from their dedicated section; the
        // app row mirrors the state without a second control plane.
        "mcp" => {}
        _ => {}
    }
    app.status = if enabled { "installed" } else { "disabled" }.to_owned();
    app.connection_state = if enabled {
        app.connection_state
    } else {
        "disconnected".to_owned()
    };
    app.updated_at = Utc::now();
    state.db.save_app(&app).await?;
    let _ = state
        .db
        .add_app_event(&app.id, if enabled { "enabled" } else { "disabled" }, "")
        .await;
    Ok(Json(serde_json::json!({ "app": app })))
}

async fn toggle_favorite(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    app.favorite = !app.favorite;
    app.updated_at = Utc::now();
    state.db.save_app(&app).await?;
    Ok(Json(serde_json::json!({ "app": app })))
}

#[derive(Debug, serde::Deserialize)]
struct AddAccountRequest {
    label: String,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    remote_account_id: Option<String>,
    #[serde(default)]
    display_name: Option<String>,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    make_default: bool,
}

async fn list_accounts(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let accounts = state.db.list_app_accounts(&id).await?;
    let mut items = Vec::new();
    for mut account in accounts {
        let connector = state.connectors.get(&account.connector_id).await.ok();
        if account.status != "revoked" {
            let derived = match &connector {
                None => "missing",
                Some(view) if view.auth_configured || !view.oauth_configured => "connected",
                Some(_) => "disconnected",
            };
            if derived != account.status {
                account.status = derived.to_owned();
                if derived == "connected" && account.connected_at.is_none() {
                    account.connected_at = Some(Utc::now());
                }
                state.db.save_app_account(&account).await?;
            }
        }
        items.push(serde_json::json!({
            "account": account,
            "connector": connector,
        }));
    }
    Ok(Json(serde_json::json!({
        "app_id": id,
        "accounts": items,
        "count": items.len(),
        "note": "Chaque compte possède son propre connecteur et sa propre référence Vault.",
    })))
}

fn oauth_from_manifest(
    manifest: &serde_json::Value,
) -> Option<vexelyn_connectors::manager::OAuthConfig> {
    let oauth = manifest.get("auth")?.get("oauth")?;
    Some(vexelyn_connectors::manager::OAuthConfig {
        authorization_url: oauth.get("authorization_url")?.as_str()?.to_owned(),
        token_url: oauth.get("token_url")?.as_str()?.to_owned(),
        client_id: oauth.get("client_id")?.as_str()?.to_owned(),
        client_secret_ref: oauth
            .get("client_secret_ref")
            .and_then(|value| value.as_str())
            .map(str::to_owned),
        scopes: oauth
            .get("scopes")
            .and_then(|value| value.as_array())
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default(),
        revocation_url: oauth
            .get("revocation_url")
            .and_then(|value| value.as_str())
            .map(str::to_owned),
        redirect_uri: "http://127.0.0.1:8787/api/v1/oauth/callback".to_owned(),
    })
}

async fn add_account(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<AddAccountRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    if app.kind != "connector" || app.connector_id.is_none() {
        return Err(ApiError::bad_request(
            "accounts can only be added to connector apps",
        ));
    }
    if request.label.trim().is_empty() {
        return Err(ApiError::bad_request("account label is required"));
    }
    let base_url = app
        .manifest
        .get("base_url")
        .and_then(|value| value.as_str())
        .ok_or_else(|| ApiError::bad_request("app has no base_url"))?
        .to_owned();
    let auth_ref = match request
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(secret) => {
            let item = state
                .vault
                .put(
                    &state.workspace.id,
                    &format!("Account {} — {}", request.label.trim(), app.name),
                    "api_key",
                    secret,
                    serde_json::json!({ "app_id": app.id, "label": request.label }),
                )
                .await?;
            Some(format!("vault://{}", item.id))
        }
        None => None,
    };
    let connector = state
        .connectors
        .create(ConnectorConfig {
            id: String::new(),
            name: format!("{} ({})", app.name, request.label.trim()),
            kind: ConnectorKind::GenericHttp,
            base_url,
            auth_ref,
            headers: Default::default(),
            auth_header: app
                .manifest
                .get("auth")
                .and_then(|auth| auth.get("header"))
                .and_then(|value| value.as_str())
                .map(str::to_owned),
            min_interval_ms: app
                .manifest
                .get("min_interval_ms")
                .and_then(|value| value.as_u64())
                .unwrap_or(0),
            oauth: oauth_from_manifest(&app.manifest),
            enabled: true,
            status: "unconfigured".to_owned(),
            last_error: None,
        })
        .await?;
    let account = vexelyn_store::AppAccount {
        id: Uuid::now_v7().to_string(),
        app_id: app.id.to_string(),
        label: request.label.trim().to_owned(),
        connector_id: connector.id.clone(),
        remote_account_id: request.remote_account_id.clone(),
        display_name: request
            .display_name
            .clone()
            .or_else(|| Some(request.label.trim().to_owned())),
        owner: Some(state.workspace.name.clone()),
        scopes: request.scopes.clone(),
        connected_at: if connector.auth_configured {
            Some(Utc::now())
        } else {
            None
        },
        expires_at: None,
        status: if connector.auth_configured {
            "connected".to_owned()
        } else {
            "disconnected".to_owned()
        },
        is_default: request.make_default,
        revoked_at: None,
        last_error: None,
        created_at: Utc::now(),
    };
    state.db.save_app_account(&account).await?;
    if request.make_default {
        state
            .db
            .set_default_app_account(&app.id, &account.id)
            .await?;
    }
    state
        .db
        .add_app_event(&app.id, "account_added", &account.label)
        .await?;
    Ok(Json(serde_json::json!({
        "account": account,
        "connector": connector,
        "note": "Compte créé avec son propre connecteur ; authentifiez-le via OAuth ou une clé dédiée.",
    })))
}

async fn account_oauth_start(
    State(state): State<Arc<AppState>>,
    Path((id, account_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let account = state.db.get_app_account(&account_id).await?;
    if account.app_id != app.id {
        return Err(ApiError::not_found("account not found for this app"));
    }
    let start = state.connectors.start_oauth(&account.connector_id).await?;
    Ok(Json(serde_json::json!({
        "account": account,
        "authorization_url": start.authorization_url,
        "state": start.state,
        "note": "Le callback OAuth existant termine l'échange pour ce compte.",
    })))
}

async fn account_default(
    State(state): State<Arc<AppState>>,
    Path((id, account_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let account = state.db.get_app_account(&account_id).await?;
    if account.app_id != app.id {
        return Err(ApiError::not_found("account not found for this app"));
    }
    state
        .db
        .set_default_app_account(&app.id, &account.id)
        .await?;
    state
        .db
        .add_app_event(&app.id, "account_default", &account.label)
        .await?;
    Ok(Json(serde_json::json!({
        "default": true,
        "account_id": account.id,
    })))
}

async fn account_disconnect(
    State(state): State<Arc<AppState>>,
    Path((id, account_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let mut account = state.db.get_app_account(&account_id).await?;
    if account.app_id != app.id {
        return Err(ApiError::not_found("account not found for this app"));
    }
    let _ = state.connectors.forget_auth(&account.connector_id).await;
    account.status = "disconnected".to_owned();
    account.last_error = None;
    state.db.save_app_account(&account).await?;
    state
        .db
        .add_app_event(&app.id, "account_disconnected", &account.label)
        .await?;
    Ok(Json(serde_json::json!({
        "account": account,
        "note": "Secret supprimé du Vault ; les credentials ne sont plus utilisables.",
    })))
}

async fn account_revoke(
    State(state): State<Arc<AppState>>,
    Path((id, account_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let mut account = state.db.get_app_account(&account_id).await?;
    if account.app_id != app.id {
        return Err(ApiError::not_found("account not found for this app"));
    }
    let revoked = state.connectors.revoke_oauth(&account.connector_id).await;
    let message = match revoked {
        Ok(_) => "grant révoqué chez le provider".to_owned(),
        Err(error) => {
            let _ = state.connectors.forget_auth(&account.connector_id).await;
            format!("révocation provider indisponible ({error}) ; secret Vault supprimé")
        }
    };
    account.status = "revoked".to_owned();
    account.revoked_at = Some(Utc::now());
    account.last_error = Some(message.clone());
    state.db.save_app_account(&account).await?;
    state
        .db
        .add_app_event(&app.id, "account_revoked", &account.label)
        .await?;
    Ok(Json(serde_json::json!({
        "account": account,
        "revoked": true,
        "detail": message,
    })))
}

async fn remove_account(
    State(state): State<Arc<AppState>>,
    Path((id, account_id)): Path<(String, String)>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let account = state.db.get_app_account(&account_id).await?;
    if account.app_id != app.id {
        return Err(ApiError::not_found("account not found for this app"));
    }
    let _ = state.connectors.forget_auth(&account.connector_id).await;
    let _ = state.connectors.delete(&account.connector_id).await;
    state.db.delete_app_account(&account.id).await?;
    state
        .db
        .add_app_event(&app.id, "account_removed", &account.label)
        .await?;
    Ok(Json(serde_json::json!({
        "removed": true,
        "account": account,
        "note": "Connecteur du compte supprimé et secret Vault du compte effacé.",
    })))
}

async fn quarantine(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    set_quarantine(state, id, true).await
}

async fn restore(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    set_quarantine(state, id, false).await
}

pub(crate) async fn set_quarantine(
    state: Arc<AppState>,
    id: String,
    quarantined: bool,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    match app.kind.as_str() {
        "connector" => {
            if let Some(connector_id) = &app.connector_id {
                state
                    .connectors
                    .set_enabled(connector_id, !quarantined)
                    .await?;
            }
        }
        "extension" => {
            if let Some(extension_id) = &app.extension_id {
                let mut record = state
                    .db
                    .get_extension(state.workspace.id.as_str(), extension_id)
                    .await?;
                record.status = if quarantined {
                    ExtensionStatus::Disabled
                } else {
                    ExtensionStatus::Active
                };
                record.updated_at = Utc::now();
                state.db.save_extension(&record).await?;
            }
        }
        "plugin" => {
            if let Some(plugin_id) = &app.plugin_id {
                if quarantined {
                    state.plugins.disable(plugin_id).await?;
                } else {
                    state.plugins.enable(plugin_id).await?;
                }
            }
        }
        _ => {}
    }
    app.status = if quarantined {
        "quarantined".to_owned()
    } else {
        "installed".to_owned()
    };
    if quarantined {
        app.connection_state = "disconnected".to_owned();
    }
    app.updated_at = Utc::now();
    state.db.save_app(&app).await?;
    state
        .db
        .add_app_event(
            &app.id,
            if quarantined {
                "quarantined"
            } else {
                "restored"
            },
            "",
        )
        .await?;
    Ok(Json(serde_json::json!({
        "app": app,
        "quarantined": quarantined,
    })))
}

async fn uninstall(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let mut note = "application désenregistrée".to_owned();
    if let Some(connector_id) = &app.connector_id {
        state.connectors.delete(connector_id).await?;
        note = "connecteur et application supprimés".to_owned();
    } else if let Some(extension_id) = &app.extension_id {
        state
            .db
            .delete_extension(state.workspace.id.as_str(), extension_id)
            .await?;
        note = "extension et application supprimées".to_owned();
    } else if let Some(plugin_id) = &app.plugin_id {
        state.plugins.uninstall(plugin_id).await?;
        note = "plugin désinstallé et application désenregistrée".to_owned();
    } else if app.mcp_server_id.is_some() {
        note = "application désenregistrée; le serveur MCP reste géré dans sa section".to_owned();
    }
    if let Some(vault_ref) = app
        .manifest
        .get("vault_ref")
        .and_then(|value| value.as_str())
        .map(str::to_owned)
    {
        let item_id = VaultItemId::from(vault_ref.trim_start_matches("vault://"));
        let _ = state.vault.delete(&item_id, "app uninstall").await;
        note.push_str("; credential Vault de l'application supprimé");
    }
    state.db.delete_app(&app.id).await?;
    Ok(Json(
        serde_json::json!({ "removed": true, "app_id": app.id, "note": note }),
    ))
}

async fn discover(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let entries = state.marketplace.list().await?;
    let installed_apps = state.db.list_apps(state.workspace.id.as_str()).await?;
    let registered: Vec<String> = installed_apps
        .iter()
        .filter_map(|app| app.plugin_id.clone())
        .collect();
    let items: Vec<serde_json::Value> = entries
        .iter()
        .map(|entry| {
            serde_json::json!({
                "id": entry.id,
                "name": entry.name,
                "version": entry.version,
                "description": entry.description,
                "remote": entry.remote,
                "signed": entry.signed,
                "installed": entry.installed,
                "registered_as_app": registered.iter().any(|id| id == &entry.id),
                "install_allowed": entry.signed,
                "reason": if entry.signed { "signature disponible" } else { "installation refusée : plugin non signé" },
            })
        })
        .collect();
    Ok(Json(serde_json::json!({
        "entries": items,
        "count": items.len(),
        "marketplace_root": state.marketplace.root().display().to_string(),
        "note": "Catalogue local + dépôts distants rafraîchis explicitement; seuls les plugins signés sont installables.",
    })))
}

async fn discover_install(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let plugin = state.marketplace.install(&id).await?;
    let existing = state
        .db
        .list_apps(state.workspace.id.as_str())
        .await?
        .into_iter()
        .find(|app| app.plugin_id.as_deref() == Some(plugin.id.as_str()));
    if let Some(app) = existing {
        return Ok(Json(serde_json::json!({
            "plugin": plugin,
            "app": app,
            "already_registered": true,
        })));
    }
    let app = plugin_app(&state, &plugin).await?;
    persist_app(&state, &app).await?;
    let _ = state
        .db
        .add_app_event(
            &app.id,
            "installed",
            "marketplace plugin installed and registered",
        )
        .await;
    Ok(Json(serde_json::json!({
        "plugin": plugin,
        "app": app,
        "already_registered": false,
    })))
}

async fn plugin_app(
    state: &AppState,
    plugin: &vexelyn_plugins::manager::PluginView,
) -> ApiResult<AppRecord> {
    let now = Utc::now();
    Ok(AppRecord {
        id: Uuid::now_v7().to_string(),
        workspace_id: state.workspace.id.to_string(),
        name: plugin.name.clone(),
        description: plugin.description.clone(),
        category: "plugin".to_owned(),
        vendor: String::new(),
        version: plugin.version.clone(),
        kind: "plugin".to_owned(),
        manifest: serde_json::json!({
            "kind": "plugin",
            "plugin_id": plugin.id,
            "sandbox": plugin.sandbox,
            "checksum": plugin.checksum,
            "signed": plugin.signed,
            "signer": plugin.signer,
        }),
        capabilities: plugin.tools.iter().map(|tool| tool.name.clone()).collect(),
        auth_kind: "none".to_owned(),
        connector_id: None,
        extension_id: None,
        plugin_id: Some(plugin.id.clone()),
        mcp_server_id: None,
        status: if plugin.enabled {
            "installed".to_owned()
        } else {
            "disabled".to_owned()
        },
        connection_state: if plugin.enabled {
            "connected".to_owned()
        } else {
            "disconnected".to_owned()
        },
        last_error: plugin.last_error.clone(),
        favorite: false,
        tags: Vec::new(),
        created_at: now,
        updated_at: now,
    })
}

async fn verify(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let mut app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    let kind = app.kind.clone();
    let manifest_valid = match kind.as_str() {
        "connector" => {
            app.manifest
                .get("base_url")
                .and_then(|v| v.as_str())
                .map(|url| url.starts_with("http://") || url.starts_with("https://"))
                .unwrap_or(false)
                && app
                    .manifest
                    .get("capabilities")
                    .and_then(|v| v.as_array())
                    .map(|items| !items.is_empty())
                    .unwrap_or(false)
        }
        "extension" => serde_json::from_value::<vexelyn_domain::ecosystem::ExtensionManifest>(
            app.manifest.clone(),
        )
        .map(|manifest| validate_manifest(&manifest).is_ok())
        .unwrap_or(false),
        "plugin" | "mcp" => app.manifest.is_object(),
        _ => false,
    };
    let auth_required = app
        .manifest
        .get("auth")
        .and_then(|auth| auth.get("kind"))
        .and_then(|kind| kind.as_str())
        .map(|kind| kind != "none")
        .unwrap_or(false);
    let credential_present = app
        .manifest
        .get("vault_ref")
        .and_then(|value| value.as_str())
        .map(|value| !value.is_empty())
        .unwrap_or(false);
    let mut connected = false;
    let mut signed = false;
    match kind.as_str() {
        "connector" => {
            if let Some(connector_id) = app.connector_id.clone() {
                let test_path = app
                    .manifest
                    .get("test_path")
                    .and_then(|value| value.as_str())
                    .filter(|value| !value.is_empty())
                    .unwrap_or("/")
                    .to_owned();
                if let Ok(response) = state
                    .connectors
                    .request(
                        &connector_id,
                        "GET",
                        &test_path,
                        Default::default(),
                        Default::default(),
                        None,
                    )
                    .await
                {
                    connected = (200..400).contains(&response.status);
                }
                app.connection_state = if connected {
                    "connected".to_owned()
                } else {
                    "failed".to_owned()
                };
                if connected {
                    app.status = "installed".to_owned();
                    app.last_error = None;
                } else {
                    app.status = "failed".to_owned();
                    app.last_error = Some("integration probe failed".to_owned());
                }
            }
        }
        "plugin" => {
            if let Some(plugin_id) = app.plugin_id.clone() {
                if let Some(plugin) =
                    state.plugins.list().await.ok().and_then(|plugins| {
                        plugins.into_iter().find(|plugin| plugin.id == plugin_id)
                    })
                {
                    connected = plugin.enabled && plugin.status == "running";
                    signed = plugin.signed;
                }
            }
        }
        "mcp" => {
            if let Some(server_id) = app.mcp_server_id.clone() {
                connected = state
                    .mcp
                    .list()
                    .await
                    .ok()
                    .and_then(|servers| servers.into_iter().find(|server| server.id == server_id))
                    .map(|server| server.status == "connected")
                    .unwrap_or(false);
            }
        }
        _ => {}
    }
    let facts = ValidationFacts {
        kind: kind.clone(),
        manifest_valid,
        has_plaintext_secret: find_plaintext_secret(&app.manifest),
        auth_required,
        credential_present,
        connected,
        signed,
    };
    let outcome = validate_app(&facts);
    let checks = serde_json::to_value(&outcome.checks).unwrap_or_default();
    state
        .db
        .save_app_validation(&app.id, &outcome.level, &checks)
        .await?;
    app.manifest["validation"] = serde_json::json!({
        "level": outcome.level,
        "at": Utc::now(),
        "checks": outcome.checks,
    });
    app.updated_at = Utc::now();
    state.db.save_app(&app).await?;
    state
        .db
        .add_app_event(&app.id, "verified", &outcome.level)
        .await?;
    Ok(Json(serde_json::json!({
        "app": app,
        "level": outcome.level,
        "checks": outcome.checks,
        "note": "Niveau calculé uniquement à partir des contrôles réellement passés.",
    })))
}

async fn validations(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    Ok(Json(serde_json::json!({
        "app_id": app.id,
        "validations": state.db.app_validations(&id).await?,
    })))
}

async fn export_app(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> ApiResult<Json<serde_json::Value>> {
    let app = state.db.get_app(&id).await?;
    if app.workspace_id != state.workspace.id.as_str() {
        return Err(ApiError::not_found("app not found"));
    }
    Ok(Json(serde_json::json!({
        "format": "vexelyn.app/v1",
        "exported_at": Utc::now(),
        "app": {
            "id": app.id,
            "name": app.name,
            "description": app.description,
            "category": app.category,
            "vendor": app.vendor,
            "version": app.version,
            "kind": app.kind,
            "auth_kind": app.auth_kind,
            "capabilities": app.capabilities,
            "tags": app.tags,
        },
        "manifest": app.manifest,
        "note": "Aucun secret : le manifeste ne contient que des références Vault (vault://…).",
    })))
}

#[derive(Debug, serde::Deserialize)]
struct ImportRequest {
    document: serde_json::Value,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
}

fn validate_document_value(document: &serde_json::Value) -> (Vec<String>, Vec<String>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    if document.get("format").and_then(|value| value.as_str()) != Some("vexelyn.app/v1") {
        errors.push("format must be 'vexelyn.app/v1'".to_owned());
    }
    let Some(app) = document.get("app") else {
        errors.push("missing app metadata".to_owned());
        return (errors, warnings);
    };
    let kind = app
        .get("kind")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    if !matches!(kind, "connector" | "extension") {
        errors.push(format!(
            "kind '{kind}' is not importable (install plugin/MCP first)"
        ));
    }
    if app
        .get("name")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .is_none()
    {
        errors.push("app.name is required".to_owned());
    }
    let manifest = document.get("manifest").unwrap_or(&serde_json::Value::Null);
    match kind {
        "connector" => {
            if !manifest
                .get("base_url")
                .and_then(|value| value.as_str())
                .map(|url| url.starts_with("http://") || url.starts_with("https://"))
                .unwrap_or(false)
            {
                errors.push("manifest.base_url must be an http(s) URL".to_owned());
            }
            match manifest.get("capabilities").and_then(|value| {
                serde_json::from_value::<Vec<CapabilityInput>>(value.clone()).ok()
            }) {
                Some(capabilities) => {
                    if let Err(error) = validate_capabilities(&capabilities) {
                        errors.push(error.message);
                    }
                    for capability in &capabilities {
                        match capability.method.to_ascii_uppercase().as_str() {
                            "DELETE" => warnings.push(format!(
                                "capability '{}' uses DELETE (action destructive)",
                                capability.id
                            )),
                            "PUT" | "PATCH" => warnings.push(format!(
                                "capability '{}' writes data ({})",
                                capability.id,
                                capability.method.to_ascii_uppercase()
                            )),
                            _ => {}
                        }
                    }
                }
                None => errors.push("manifest.capabilities is invalid".to_owned()),
            }
        }
        "extension" => match serde_json::from_value::<ExtensionManifest>(manifest.clone()) {
            Ok(manifest) => {
                if let Err(error) = validate_manifest(&manifest) {
                    errors.push(error);
                }
                for permission in &manifest.permissions {
                    if permission.contains("write")
                        || permission.contains("terminal")
                        || permission.contains("network")
                        || permission.contains("delete")
                    {
                        warnings.push(format!("permission sensible : {permission}"));
                    }
                }
            }
            Err(error) => errors.push(format!("invalid extension manifest: {error}")),
        },
        _ => {}
    }
    (errors, warnings)
}

async fn validate_document(
    Json(request): Json<ImportRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let (errors, warnings) = validate_document_value(&request.document);
    Ok(Json(serde_json::json!({
        "valid": errors.is_empty(),
        "errors": errors,
        "warnings": warnings,
        "note": "Validation seule : aucune installation, aucun accès réseau.",
    })))
}

async fn import_app(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ImportRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    let imported = import_document(&state, request.document, request.api_key, request.base_url)
        .await
        .map_err(ApiError::bad_request)?;
    Ok(Json(imported))
}

async fn import_document(
    state: &Arc<AppState>,
    document: serde_json::Value,
    api_key: Option<String>,
    base_url: Option<String>,
) -> Result<serde_json::Value, String> {
    if document.get("format").and_then(|value| value.as_str()) != Some("vexelyn.app/v1") {
        return Err("unsupported import format; expected vexelyn.app/v1".to_owned());
    }
    let app = document
        .get("app")
        .ok_or_else(|| "missing app metadata".to_owned())?;
    let kind = app
        .get("kind")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let manifest = document
        .get("manifest")
        .cloned()
        .ok_or_else(|| "missing manifest".to_owned())?;
    match kind {
        "connector" => {
            let capabilities = manifest
                .get("capabilities")
                .cloned()
                .ok_or_else(|| "connector manifest has no capabilities".to_owned())?;
            let base_url = base_url
                .or_else(|| {
                    manifest
                        .get("base_url")
                        .and_then(|value| value.as_str())
                        .map(str::to_owned)
                })
                .ok_or_else(|| "missing base_url".to_owned())?;
            let body = serde_json::json!({
                "name": app.get("name").cloned().unwrap_or_default(),
                "description": app.get("description").cloned().unwrap_or_default(),
                "category": app.get("category").cloned().unwrap_or_default(),
                "vendor": app.get("vendor").cloned().unwrap_or_default(),
                "version": app.get("version").cloned().unwrap_or_default(),
                "base_url": base_url,
                "api_key": api_key,
                "capabilities": capabilities,
                "test_path": manifest.get("test_path").cloned().unwrap_or_default(),
                "auth_kind": manifest
                    .get("auth")
                    .and_then(|auth| auth.get("kind"))
                    .cloned()
                    .unwrap_or(serde_json::json!("none")),
                "api_key_header": manifest
                    .get("auth")
                    .and_then(|auth| auth.get("header"))
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
                "min_interval_ms": manifest
                    .get("min_interval_ms")
                    .and_then(|value| value.as_u64())
                    .unwrap_or(0),
                "graphql_path": manifest.get("graphql_path").cloned().unwrap_or(serde_json::Value::Null),
                "tags": app.get("tags").cloned().unwrap_or_else(|| serde_json::json!([])),
            });
            let Json(created) = create_connector_from_json(state.clone(), body)
                .await
                .map_err(|error| error.message)?;
            Ok(serde_json::json!({
                "imported": true,
                "kind": "connector",
                "app": created["app"],
                "connector": created["connector"],
            }))
        }
        "extension" => {
            let manifest: ExtensionManifest = serde_json::from_value(manifest)
                .map_err(|error| format!("invalid extension manifest: {error}"))?;
            let category = app
                .get("category")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            let app = register_extension_app(state, manifest, category)
                .await
                .map_err(|error| error.message)?;
            Ok(serde_json::json!({
                "imported": true,
                "kind": "extension",
                "app": app,
            }))
        }
        other => Err(format!(
            "cannot import a '{other}' app: install the underlying plugin/MCP server first, then register it"
        )),
    }
}

async fn export_all(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let apps = state.db.list_apps(state.workspace.id.as_str()).await?;
    let mut documents = Vec::new();
    for app in apps {
        documents.push(serde_json::json!({
            "format": "vexelyn.app/v1",
            "app": {
                "id": app.id,
                "name": app.name,
                "description": app.description,
                "category": app.category,
                "vendor": app.vendor,
                "version": app.version,
                "kind": app.kind,
                "auth_kind": app.auth_kind,
                "capabilities": app.capabilities,
                "tags": app.tags,
            },
            "manifest": app.manifest,
        }));
    }
    Ok(Json(serde_json::json!({
        "format": "vexelyn.apps/v1",
        "exported_at": Utc::now(),
        "apps": documents,
        "count": documents.len(),
    })))
}

#[derive(Debug, serde::Deserialize)]
struct BulkImportRequest {
    document: serde_json::Value,
    #[serde(default)]
    api_key: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
}

async fn import_bulk(
    State(state): State<Arc<AppState>>,
    Json(request): Json<BulkImportRequest>,
) -> ApiResult<Json<serde_json::Value>> {
    if request
        .document
        .get("format")
        .and_then(|value| value.as_str())
        != Some("vexelyn.apps/v1")
    {
        return Err(ApiError::bad_request(
            "unsupported bulk format; expected vexelyn.apps/v1",
        ));
    }
    let documents = request
        .document
        .get("apps")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let mut imported = Vec::new();
    let mut skipped = Vec::new();
    for document in documents {
        match import_document(
            &state,
            document,
            request.api_key.clone(),
            request.base_url.clone(),
        )
        .await
        {
            Ok(value) => imported.push(value),
            Err(error) => skipped.push(error),
        }
    }
    Ok(Json(serde_json::json!({
        "imported": imported,
        "skipped": skipped,
        "imported_count": imported.len(),
        "skipped_count": skipped.len(),
    })))
}

async fn intelligence(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let apps = state.db.list_apps(state.workspace.id.as_str()).await?;
    let mut issues = Vec::new();
    let mut recommendations = Vec::new();
    for app in &apps {
        let auth_required = app
            .manifest
            .get("auth")
            .and_then(|auth| auth.get("kind"))
            .and_then(|kind| kind.as_str())
            .map(|kind| kind != "none")
            .unwrap_or(false);
        let credential_present = app
            .manifest
            .get("vault_ref")
            .and_then(|value| value.as_str())
            .map(|value| !value.is_empty())
            .unwrap_or(false);
        if app.status == "failed" {
            issues.push(serde_json::json!({
                "kind": "connection_failed", "app_id": app.id, "app": app.name,
                "detail": app.last_error.clone().unwrap_or_else(|| "connexion en échec".to_owned()),
            }));
        } else if app.kind == "connector" && app.connection_state != "connected" {
            issues.push(serde_json::json!({
                "kind": "connection_untested", "app_id": app.id, "app": app.name,
                "detail": "le connecteur n'a pas encore de connexion vérifiée",
            }));
            recommendations.push(serde_json::json!({
                "action": "test", "app_id": app.id, "app": app.name,
                "reason": "tester la connexion avant d'exposer ses capacités aux agents",
            }));
        }
        if auth_required && !credential_present {
            issues.push(serde_json::json!({
                "kind": "credential_missing", "app_id": app.id, "app": app.name,
                "detail": "authentification déclarée sans référence Vault",
            }));
            recommendations.push(serde_json::json!({
                "action": "configure", "app_id": app.id, "app": app.name,
                "reason": "configurer les credentials dans le Vault (aucun secret en clair)",
            }));
        }
        if app.capabilities.is_empty() {
            issues.push(serde_json::json!({
                "kind": "no_capabilities", "app_id": app.id, "app": app.name,
                "detail": "aucune capacité déclarée",
            }));
        }
    }
    if let Ok(entries) = state.marketplace.list().await {
        for entry in entries {
            if entry.signed && !entry.installed {
                recommendations.push(serde_json::json!({
                    "action": "install",
                    "source": "marketplace",
                    "app": entry.name,
                    "entry_id": entry.id,
                    "reason": "extension signée disponible dans le catalogue, non installée",
                }));
            }
        }
    }
    let mut coverage: Vec<String> = apps
        .iter()
        .filter(|app| app.connection_state == "connected")
        .flat_map(|app| app.capabilities.clone())
        .collect();
    coverage.sort();
    coverage.dedup();
    Ok(Json(serde_json::json!({
        "issues": issues,
        "recommendations": recommendations,
        "coverage": { "connected_capabilities": coverage.len(), "capabilities": coverage },
        "note": "Diagnostics explicables, sans installation ni privilège automatique.",
    })))
}

async fn overview(State(state): State<Arc<AppState>>) -> ApiResult<Json<serde_json::Value>> {
    let workspace = state.workspace.id.as_str();
    let apps = state.db.list_apps(workspace).await?;
    let connectors = state.connectors.list().await?;
    let extensions = state.db.list_extensions(workspace).await?;
    let plugins = state.plugins.list().await?;
    let mcp = state.mcp.list().await?;
    let count =
        |predicate: &dyn Fn(&AppRecord) -> bool| apps.iter().filter(|app| predicate(app)).count();
    Ok(Json(serde_json::json!({
        "apps": {
            "total": apps.len(),
            "installed": count(&|app| app.status == "installed"),
            "connected": count(&|app| app.connection_state == "connected"),
            "failed": count(&|app| app.status == "failed"),
            "disabled": count(&|app| app.status == "disabled"),
            "quarantined": count(&|app| app.status == "quarantined"),
            "connectors": count(&|app| app.kind == "connector"),
            "extensions": count(&|app| app.kind == "extension"),
            "plugins": count(&|app| app.kind == "plugin"),
            "mcp": count(&|app| app.kind == "mcp"),
        },
        "connectors": connectors.len(),
        "connector_errors": connectors.iter().filter(|connector| connector.status == "error").count(),
        "extensions": extensions.len(),
        "plugins": plugins.len(),
        "mcp_servers": mcp.len(),
        "mcp_connected": mcp.iter().filter(|server| server.status == "connected").count(),
        "recent_events": state.db.recent_app_events(workspace, 20).await?,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_capabilities_keep_schema_and_connection_state() {
        let manifest = serde_json::json!({
            "tools": [
                { "name": "read_file", "description": "Lit un fichier", "input_schema": { "type": "object" } },
                { "name": "list_files", "description": "Liste" }
            ]
        });
        let disconnected = mcp_capability_list(&manifest, false, &[]);
        assert_eq!(disconnected.len(), 2);
        assert_eq!(disconnected[0]["id"], "read_file");
        assert_eq!(disconnected[0]["tool"], "mcp.call");
        assert_eq!(disconnected[0]["executable"], false);
        assert_eq!(disconnected[0]["input_schema"]["type"], "object");
        assert_eq!(disconnected[1]["input_schema"], serde_json::Value::Null);
        let connected = mcp_capability_list(&manifest, true, &[]);
        assert!(
            connected
                .iter()
                .all(|capability| capability["executable"] == true)
        );
        let restricted = mcp_capability_list(&manifest, true, &["read_file".to_owned()]);
        assert_eq!(restricted[0]["executable"], true);
        assert_eq!(restricted[1]["executable"], false);
        assert_eq!(restricted[1]["allowed"], false);
        assert!(
            restricted[1]["reason"]
                .as_str()
                .unwrap()
                .contains("allow-list")
        );
        assert!(mcp_capability_list(&serde_json::json!({}), true, &[]).is_empty());
    }
}
