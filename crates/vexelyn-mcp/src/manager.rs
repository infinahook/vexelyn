use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use tokio::sync::RwLock;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::VaultItemId;
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

use crate::client::{McpClient, McpServerConfig, McpTool};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerView {
    pub id: String,
    pub name: String,
    pub transport: crate::client::McpTransport,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub endpoint: Option<String>,
    pub enabled: bool,
    pub status: String,
    pub env_keys: Vec<String>,
    pub tools: Vec<McpTool>,
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    pub last_error: Option<String>,
}

impl McpServerView {
    fn from_config(config: &McpServerConfig, connected: bool) -> Self {
        Self {
            id: config.id.clone(),
            name: config.name.clone(),
            transport: config.transport,
            command: config.command.clone(),
            args: config.args.clone(),
            endpoint: config.endpoint.clone(),
            enabled: config.enabled,
            status: if connected {
                config.status.clone()
            } else {
                "disconnected".to_owned()
            },
            env_keys: config.env.keys().cloned().collect(),
            tools: config.tools.clone(),
            allowed_tools: config.allowed_tools.clone(),
            last_error: config.last_error.clone(),
        }
    }
}

pub struct McpManager {
    db: Database,
    vault: Arc<VaultService>,
    workspace_id: String,
    clients: RwLock<HashMap<String, Arc<McpClient>>>,
}

impl McpManager {
    pub fn new(db: Database, vault: Arc<VaultService>, workspace_id: String) -> Self {
        Self {
            db,
            vault,
            workspace_id,
            clients: RwLock::new(HashMap::new()),
        }
    }

    pub async fn list(&self) -> Result<Vec<McpServerView>> {
        let values = self.db.list_mcp_servers().await?;
        let clients = self.clients.read().await;
        let mut views = Vec::new();
        for value in values {
            if let Ok(config) = serde_json::from_value::<McpServerConfig>(value) {
                views.push(McpServerView::from_config(
                    &config,
                    clients.contains_key(&config.id),
                ));
            }
        }
        Ok(views)
    }

    pub async fn create(&self, mut config: McpServerConfig) -> Result<McpServerView> {
        config.validate()?;
        if config.id.trim().is_empty() {
            config.id = uuid::Uuid::now_v7().to_string();
        }
        config.status = "disconnected".to_owned();
        config.tools.clear();
        config.last_error = None;
        self.save(&config).await?;
        Ok(McpServerView::from_config(&config, false))
    }

    pub async fn get(&self, id: &str) -> Result<McpServerView> {
        let value = self.db.get_mcp_server(id).await?;
        let config: McpServerConfig = serde_json::from_value(value)
            .map_err(|error| VexelynError::Storage(format!("invalid MCP config: {error}")))?;
        let connected = self.clients.read().await.contains_key(id);
        Ok(McpServerView::from_config(&config, connected))
    }

    async fn load_config(&self, id: &str) -> Result<McpServerConfig> {
        let value = self.db.get_mcp_server(id).await?;
        serde_json::from_value(value)
            .map_err(|error| VexelynError::Storage(format!("invalid MCP config: {error}")))
    }

    async fn save(&self, config: &McpServerConfig) -> Result<()> {
        self.db
            .save_mcp_server(
                &config.id,
                &self.workspace_id,
                &config.name,
                match config.transport {
                    crate::client::McpTransport::Stdio => "stdio",
                    crate::client::McpTransport::Http => "http",
                },
                config.endpoint.as_deref(),
                config.enabled,
                &config.status,
                &serde_json::to_value(config)?,
            )
            .await
    }

    async fn resolve_env(&self, config: &McpServerConfig) -> Result<BTreeMap<String, String>> {
        let mut env = BTreeMap::new();
        for (key, value) in &config.env {
            if let Some(reference) = value.strip_prefix("vault://") {
                let secret = self
                    .vault
                    .reveal(
                        &VaultItemId::from(reference),
                        "mcp",
                        &format!("MCP {}", config.name),
                    )
                    .await?;
                env.insert(key.clone(), secret.to_string());
            } else {
                env.insert(key.clone(), value.clone());
            }
        }
        Ok(env)
    }

    pub async fn connect(&self, id: &str) -> Result<McpServerView> {
        let mut config = self.load_config(id).await?;
        let env = self.resolve_env(&config).await?;
        let client = match McpClient::connect(config.clone(), env).await {
            Ok(client) => client,
            Err(error) => {
                config.status = "error".to_owned();
                config.last_error = Some(error.to_string());
                self.save(&config).await?;
                return Err(error);
            }
        };
        let tools = match client.list_tools().await {
            Ok(tools) => tools,
            Err(error) => {
                let _ = client.close().await;
                config.status = "error".to_owned();
                config.last_error = Some(error.to_string());
                self.save(&config).await?;
                return Err(error);
            }
        };
        let previous = config.tools.clone();
        let schema_changed = !previous.is_empty()
            && previous
                .iter()
                .map(|tool| (&tool.name, &tool.input_schema))
                .collect::<Vec<_>>()
                != tools
                    .iter()
                    .map(|tool| (&tool.name, &tool.input_schema))
                    .collect::<Vec<_>>();
        config.status = "connected".to_owned();
        config.tools = tools.clone();
        config.last_error = schema_changed.then(|| {
            "MCP tool schema changed; prior capability proofs must be re-verified".to_owned()
        });
        self.save(&config).await?;
        self.clients
            .write()
            .await
            .insert(config.id.clone(), Arc::new(client));
        Ok(McpServerView::from_config(&config, true))
    }

    pub async fn disconnect(&self, id: &str) -> Result<McpServerView> {
        if let Some(client) = self.clients.write().await.remove(id) {
            let _ = client.close().await;
        }
        let mut config = self.load_config(id).await?;
        config.status = "disconnected".to_owned();
        self.save(&config).await?;
        Ok(McpServerView::from_config(&config, false))
    }

    pub async fn delete(&self, id: &str) -> Result<()> {
        let _ = self.disconnect(id).await;
        self.db.delete_mcp_server(id).await
    }

    pub async fn set_allowed_tools(&self, id: &str, tools: Vec<String>) -> Result<McpServerView> {
        let mut config = self.load_config(id).await?;
        let mut tools: Vec<String> = tools
            .into_iter()
            .map(|tool| tool.trim().to_owned())
            .filter(|tool| !tool.is_empty())
            .collect();
        tools.sort();
        tools.dedup();
        config.allowed_tools = tools;
        self.save(&config).await?;
        Ok(McpServerView::from_config(
            &config,
            self.clients.read().await.contains_key(&config.id),
        ))
    }

    pub async fn resources(&self, id: &str) -> Result<Vec<serde_json::Value>> {
        let client =
            self.clients.read().await.get(id).cloned().ok_or_else(|| {
                VexelynError::Conflict(format!("MCP server {id} is not connected"))
            })?;
        client.list_resources().await
    }

    pub async fn prompts(&self, id: &str) -> Result<Vec<serde_json::Value>> {
        let client =
            self.clients.read().await.get(id).cloned().ok_or_else(|| {
                VexelynError::Conflict(format!("MCP server {id} is not connected"))
            })?;
        client.list_prompts().await
    }

    pub async fn read_resource(&self, id: &str, uri: &str) -> Result<serde_json::Value> {
        let client = self.client(id).await?;
        client.read_resource(uri).await
    }

    pub async fn get_prompt(
        &self,
        id: &str,
        name: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let client = self.client(id).await?;
        client.get_prompt(name, arguments).await
    }

    async fn client(&self, id: &str) -> Result<Arc<McpClient>> {
        self.clients
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| VexelynError::Conflict(format!("MCP server {id} is not connected")))
    }

    pub async fn call(
        &self,
        id: &str,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let config = self.load_config(id).await?;
        if !config.allowed_tools.is_empty()
            && !config.allowed_tools.iter().any(|allowed| allowed == tool)
        {
            return Err(VexelynError::Forbidden(format!(
                "MCP tool '{tool}' is not allowed on server '{id}'"
            )));
        }
        let client =
            self.clients.read().await.get(id).cloned().ok_or_else(|| {
                VexelynError::Conflict(format!("MCP server {id} is not connected"))
            })?;
        client.call_tool(tool, arguments).await
    }

    pub async fn close_all(&self) {
        let clients: Vec<Arc<McpClient>> = {
            let mut map = self.clients.write().await;
            map.drain().map(|(_, client)| client).collect()
        };
        for client in clients {
            let _ = client.close().await;
        }
    }

    pub async fn environment_keys(&self, id: &str) -> Result<Vec<String>> {
        Ok(self.load_config(id).await?.env.keys().cloned().collect())
    }
}
