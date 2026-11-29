use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::Mutex;
use vexelyn_domain::error::{Result, VexelynError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    #[default]
    Stdio,
    Http,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub id: String,
    pub name: String,
    pub transport: McpTransport,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub cwd: Option<String>,
    /// Values may be literal or `vault://<item-id>` references. The API never
    /// returns the values, only the keys.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub tools: Vec<McpTool>,
    /// Optional allow-list of tool names; empty means all discovered tools.
    #[serde(default)]
    pub allowed_tools: Vec<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

impl McpServerConfig {
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(VexelynError::Validation(
                "MCP server name is required".to_owned(),
            ));
        }
        match self.transport {
            McpTransport::Stdio => {
                if self.command.as_deref().unwrap_or("").trim().is_empty() {
                    return Err(VexelynError::Validation(
                        "stdio MCP server requires a command".to_owned(),
                    ));
                }
            }
            McpTransport::Http => {
                let endpoint = self.endpoint.as_deref().unwrap_or("");
                let url = url::Url::parse(endpoint).map_err(|_| {
                    VexelynError::Validation("MCP HTTP endpoint is not a valid URL".to_owned())
                })?;
                if !matches!(url.scheme(), "http" | "https") {
                    return Err(VexelynError::Validation(
                        "MCP HTTP endpoint must use http or https".to_owned(),
                    ));
                }
            }
        }
        for key in self.env.keys() {
            if !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err(VexelynError::Validation(format!(
                    "invalid environment variable name: {key}"
                )));
            }
        }
        Ok(())
    }
}

struct StdioIo {
    child: Mutex<Child>,
    stdin: Mutex<ChildStdin>,
    stdout: Mutex<BufReader<ChildStdout>>,
}

pub struct McpClient {
    pub config: McpServerConfig,
    stdio: Option<StdioIo>,
    http: Option<reqwest::Client>,
    next_id: AtomicU64,
}

impl McpClient {
    pub async fn connect(config: McpServerConfig, env: BTreeMap<String, String>) -> Result<Self> {
        config.validate()?;
        let (stdio, http) = match config.transport {
            McpTransport::Stdio => {
                let command = config.command.clone().unwrap_or_default();
                let mut command_builder = Command::new(&command);
                command_builder.args(&config.args).envs(&env);
                if let Some(cwd) = &config.cwd {
                    command_builder.current_dir(cwd);
                }
                command_builder
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);
                let mut child = command_builder.spawn().map_err(|error| {
                    VexelynError::Tool(format!("cannot start MCP server '{command}': {error}"))
                })?;
                let stdin = child
                    .stdin
                    .take()
                    .ok_or_else(|| VexelynError::Tool("MCP stdin unavailable".to_owned()))?;
                let stdout = child
                    .stdout
                    .take()
                    .ok_or_else(|| VexelynError::Tool("MCP stdout unavailable".to_owned()))?;
                (
                    Some(StdioIo {
                        child: Mutex::new(child),
                        stdin: Mutex::new(stdin),
                        stdout: Mutex::new(BufReader::new(stdout)),
                    }),
                    None,
                )
            }
            McpTransport::Http => {
                let client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(60))
                    .build()
                    .map_err(|error| VexelynError::Internal(format!("HTTP client: {error}")))?;
                (None, Some(client))
            }
        };
        let client = Self {
            config,
            stdio,
            http,
            next_id: AtomicU64::new(0),
        };
        client.initialize().await?;
        Ok(client)
    }

    async fn initialize(&self) -> Result<()> {
        let result = self
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": { "name": "vexelyn", "version": vexelyn_domain::VERSION }
                }),
            )
            .await?;
        let _ = result;
        self.notify("notifications/initialized", json!({})).await?;
        Ok(())
    }

    pub async fn list_tools(&self) -> Result<Vec<McpTool>> {
        let result = self.request("tools/list", json!({})).await?;
        let items = result
            .get("tools")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();
        let mut tools = Vec::new();
        for item in items {
            let Some(name) = item.get("name").and_then(|value| value.as_str()) else {
                continue;
            };
            tools.push(McpTool {
                name: name.to_owned(),
                description: item
                    .get("description")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_owned(),
                input_schema: item
                    .get("inputSchema")
                    .cloned()
                    .unwrap_or_else(|| json!({"type":"object"})),
            });
        }
        Ok(tools)
    }

    pub async fn list_resources(&self) -> Result<Vec<Value>> {
        let result = self.request("resources/list", json!({})).await?;
        Ok(result
            .get("resources")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default())
    }

    pub async fn read_resource(&self, uri: &str) -> Result<Value> {
        self.request("resources/read", json!({ "uri": uri })).await
    }

    pub async fn get_prompt(&self, name: &str, arguments: Value) -> Result<Value> {
        self.request(
            "prompts/get",
            json!({ "name": name, "arguments": arguments }),
        )
        .await
    }

    pub async fn list_prompts(&self) -> Result<Vec<Value>> {
        let result = self.request("prompts/list", json!({})).await?;
        Ok(result
            .get("prompts")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default())
    }

    pub async fn call_tool(&self, name: &str, arguments: Value) -> Result<Value> {
        let result = self
            .request(
                "tools/call",
                json!({ "name": name, "arguments": arguments }),
            )
            .await?;
        Ok(result)
    }

    async fn notify(&self, method: &str, params: Value) -> Result<()> {
        let message = json!({ "jsonrpc": "2.0", "method": method, "params": params });
        if let Some(stdio) = &self.stdio {
            let mut stdin = stdio.stdin.lock().await;
            stdin
                .write_all(format!("{message}\n").as_bytes())
                .await
                .map_err(|error| VexelynError::Tool(format!("MCP notify failed: {error}")))?;
            stdin
                .flush()
                .await
                .map_err(|error| VexelynError::Tool(format!("MCP flush failed: {error}")))?;
        }
        Ok(())
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        if let Some(stdio) = &self.stdio {
            let mut stdin = stdio.stdin.lock().await;
            stdin
                .write_all(format!("{message}\n").as_bytes())
                .await
                .map_err(|error| VexelynError::Tool(format!("MCP write failed: {error}")))?;
            stdin
                .flush()
                .await
                .map_err(|error| VexelynError::Tool(format!("MCP flush failed: {error}")))?;
            drop(stdin);
            let mut stdout = stdio.stdout.lock().await;
            let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
            loop {
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                if remaining.is_zero() {
                    return Err(VexelynError::Timeout(format!("MCP {method} timed out")));
                }
                let mut line = String::new();
                let read = tokio::time::timeout(remaining, stdout.read_line(&mut line))
                    .await
                    .map_err(|_| VexelynError::Timeout(format!("MCP {method} timed out")))?
                    .map_err(|error| VexelynError::Tool(format!("MCP read failed: {error}")))?;
                if read == 0 {
                    return Err(VexelynError::Tool("MCP server closed stdout".to_owned()));
                }
                let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                    continue;
                };
                if value.get("id").and_then(|value| value.as_u64()) != Some(id) {
                    continue;
                }
                if let Some(error) = value.get("error") {
                    return Err(VexelynError::Tool(format!(
                        "MCP error: {}",
                        error
                            .get("message")
                            .and_then(|value| value.as_str())
                            .unwrap_or("unknown")
                    )));
                }
                return Ok(value.get("result").cloned().unwrap_or(Value::Null));
            }
        }
        if let Some(http) = &self.http {
            let endpoint = self.config.endpoint.as_deref().ok_or_else(|| {
                VexelynError::Validation("MCP HTTP endpoint is missing".to_owned())
            })?;
            let response = http
                .post(endpoint)
                .header("Accept", "application/json, text/event-stream")
                .json(&message)
                .send()
                .await
                .map_err(|error| VexelynError::Tool(format!("MCP HTTP request failed: {error}")))?;
            let text = response.text().await.unwrap_or_default();
            let json_text = text
                .lines()
                .find_map(|line| line.strip_prefix("data:").map(str::trim))
                .unwrap_or(text.trim());
            let value: Value = serde_json::from_str(json_text).map_err(|error| {
                VexelynError::Tool(format!("invalid MCP HTTP response: {error}"))
            })?;
            if let Some(error) = value.get("error") {
                return Err(VexelynError::Tool(format!(
                    "MCP error: {}",
                    error
                        .get("message")
                        .and_then(|value| value.as_str())
                        .unwrap_or("unknown")
                )));
            }
            return Ok(value.get("result").cloned().unwrap_or(Value::Null));
        }
        Err(VexelynError::Internal(
            "MCP client has no transport".to_owned(),
        ))
    }

    pub async fn close(&self) -> Result<()> {
        if let Some(stdio) = &self.stdio {
            let mut child = stdio.child.lock().await;
            let _ = child.start_kill();
            let _ = child.wait().await;
        }
        Ok(())
    }
}
