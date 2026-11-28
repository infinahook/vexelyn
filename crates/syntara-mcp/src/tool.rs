use async_trait::async_trait;
use std::sync::Arc;
use std::time::Instant;
use syntara_domain::contracts::Tool;
use syntara_domain::error::Result;
use syntara_domain::ids::ToolId;
use syntara_domain::policy::RiskLevel;
use syntara_domain::tool::ToolOutcome;

use crate::manager::McpManager;

/// Agent-facing MCP gateway. Execution is mediated by ToolExecutor policy and
/// approvals; this tool never bypasses those controls.
pub struct McpCallTool {
    mcp: Arc<McpManager>,
}

impl McpCallTool {
    pub fn new(mcp: Arc<McpManager>) -> Self {
        Self { mcp }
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
