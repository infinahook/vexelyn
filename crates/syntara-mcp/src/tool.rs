use async_trait::async_trait;
use sha2::Digest;
use std::sync::Arc;
use std::time::Instant;
use syntara_domain::contracts::Tool;
use syntara_domain::error::Result;
use syntara_domain::ids::ToolId;
use syntara_domain::ids::WorkspaceId;
use syntara_domain::policy::RiskLevel;
use syntara_domain::tool::ToolOutcome;
use syntara_store::Database;

use crate::manager::McpManager;

/// Agent-facing MCP gateway. Execution is mediated by ToolExecutor policy and
/// approvals; this tool never bypasses those controls.
pub struct McpCallTool {
    mcp: Arc<McpManager>,
    db: Database,
    workspace_id: WorkspaceId,
}

impl McpCallTool {
    pub fn new(mcp: Arc<McpManager>, db: Database, workspace_id: WorkspaceId) -> Self {
        Self {
            mcp,
            db,
            workspace_id,
        }
    }
}

#[async_trait]
impl Tool for McpCallTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-mcp-call"))
    }
    fn name(&self) -> &str {
        "mcp.call"
    }
    fn description(&self) -> &str {
        "Call a tool exposed by a connected MCP server. Requires policy approval and a connected server."
    }
    fn parameters(&self) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "server": {"type": "string", "description": "Configured MCP server id"},
                "tool": {"type": "string", "description": "MCP tool name"},
                "arguments": {"type": "object", "description": "Tool arguments"}
            },
            "required": ["server", "tool"],
            "additionalProperties": false
        })
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Execute
    }
    fn idempotent(&self) -> bool {
        false
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = Instant::now();
        let Some(server) = arguments.get("server").and_then(|value| value.as_str()) else {
            return Ok(ToolOutcome::Failure {
                error: "server is required".to_owned(),
                retryable: false,
                duration_ms: started.elapsed().as_millis() as u64,
            });
        };
        let Some(tool) = arguments.get("tool").and_then(|value| value.as_str()) else {
            return Ok(ToolOutcome::Failure {
                error: "tool is required".to_owned(),
                retryable: false,
                duration_ms: started.elapsed().as_millis() as u64,
            });
        };
        let call_arguments = arguments
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));
        let server_view = match self.mcp.get(server).await {
            Ok(view) => view,
            Err(error) => {
                return Ok(ToolOutcome::Failure {
                    error: error.to_string(),
                    retryable: false,
                    duration_ms: started.elapsed().as_millis() as u64,
                });
            }
        };
        let Some(definition) = server_view
            .tools
            .iter()
            .find(|candidate| candidate.name == tool)
        else {
            return Ok(ToolOutcome::Failure {
                error: format!("MCP tool '{tool}' is not discovered"),
                retryable: false,
                duration_ms: started.elapsed().as_millis() as u64,
            });
        };
        let fingerprint =
            format!("{:x}", sha2::Sha256::digest(serde_json::to_vec(&serde_json::json!({
            "server": server_view.id, "tool": definition.name, "schema": definition.input_schema
        })).unwrap_or_default()));
        let capability = format!("mcp.{}.{}", server_view.id, definition.name);
        let history = match self
            .db
            .list_capability_history(
                self.workspace_id.as_str(),
                &format!("mcp:{}", server_view.id),
                &capability,
            )
            .await
        {
            Ok(history) => history,
            Err(error) => {
                return Ok(ToolOutcome::Failure {
                    error: error.to_string(),
                    retryable: false,
                    duration_ms: started.elapsed().as_millis() as u64,
                });
            }
        };
        let verified = history.first().is_some_and(|entry| {
            entry["state"] == "verified"
                && entry["fingerprint"] == fingerprint
                && entry["expires_at"]
                    .as_str()
                    .and_then(|value| chrono::DateTime::parse_from_rfc3339(value).ok())
                    .is_some_and(|value| value > chrono::Utc::now())
        });
        if !verified {
            return Ok(ToolOutcome::Failure {
                error: "MCP tool has no valid functional verification proof".to_owned(),
                retryable: false,
                duration_ms: started.elapsed().as_millis() as u64,
            });
        }
        match self.mcp.call(server, tool, call_arguments).await {
            Ok(output) => Ok(ToolOutcome::Success {
                output,
                duration_ms: started.elapsed().as_millis() as u64,
                truncated: false,
            }),
            Err(error) => Ok(ToolOutcome::Failure {
                error: error.to_string(),
                retryable: false,
                duration_ms: started.elapsed().as_millis() as u64,
            }),
        }
    }
}
