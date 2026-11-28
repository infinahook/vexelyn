use crate::ids::ToolId;
use crate::policy::RiskLevel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ToolSource {
    #[default]
    Native,
    Connector,
    Mcp,
    Plugin,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDescriptor {
    pub id: ToolId,
    pub name: String,
    pub description: String,
    /// JSON Schema Draft 2020-12 for the input object.
    pub parameters: serde_json::Value,
    pub risk: RiskLevel,
    pub permissions: Vec<String>,
    pub idempotent: bool,
    pub timeout_seconds: u64,
    pub source: ToolSource,
    pub enabled: bool,
}

impl ToolDescriptor {
    pub fn validate(&self) -> crate::Result<()> {
        if self.name.trim().is_empty()
            || !self
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
        {
            return Err(crate::VexelynError::Validation(
                "tool name must be a non-empty ascii identifier".to_owned(),
            ));
        }
        if !self.parameters.is_object() {
            return Err(crate::VexelynError::Validation(
                "tool parameters must be a JSON object schema".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInvocation {
    pub tool: String,
    pub arguments: serde_json::Value,
    #[serde(default)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ToolOutcome {
    Success {
        output: serde_json::Value,
        duration_ms: u64,
        truncated: bool,
    },
    Failure {
        error: String,
        retryable: bool,
        duration_ms: u64,
    },
}
