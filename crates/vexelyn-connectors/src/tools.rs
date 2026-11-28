use async_trait::async_trait;
use std::collections::BTreeMap;
use std::sync::Arc;
use vexelyn_domain::contracts::Tool;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::ToolId;
use vexelyn_domain::policy::RiskLevel;
use vexelyn_domain::tool::ToolOutcome;

use crate::manager::ConnectorManager;

pub fn connector_tools(manager: Arc<ConnectorManager>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(ConnectorListTool {
            manager: manager.clone(),
        }),
        Arc::new(ConnectorRequestTool { manager }),
    ]
}

fn schema(properties: serde_json::Value, required: Vec<&str>) -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn string_arg(args: &serde_json::Value, key: &str) -> Result<String> {
    args.get(key)
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .ok_or_else(|| VexelynError::Validation(format!("missing string argument '{key}'")))
}

fn map_arg(args: &serde_json::Value, key: &str) -> BTreeMap<String, String> {
    args.get(key)
        .and_then(|value| value.as_object())
        .map(|map| {
            map.iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|value| (key.clone(), value.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn success(value: serde_json::Value, started: std::time::Instant) -> ToolOutcome {
    ToolOutcome::Success {
        output: value,
        duration_ms: started.elapsed().as_millis() as u64,
        truncated: false,
    }
}

fn failure(error: impl std::fmt::Display, started: std::time::Instant) -> ToolOutcome {
    ToolOutcome::Failure {
        error: error.to_string(),
        retryable: false,
        duration_ms: started.elapsed().as_millis() as u64,
    }
}

pub struct ConnectorListTool {
    manager: Arc<ConnectorManager>,
}

#[async_trait]
impl Tool for ConnectorListTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-connector-list"))
    }
    fn name(&self) -> &str {
        "connector.list"
    }
    fn description(&self) -> &str {
        "List configured connectors. Credentials are never returned."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(serde_json::json!({}), vec![])
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Read
    }
    fn idempotent(&self) -> bool {
        true
    }
    async fn invoke(&self, _arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        match self.manager.list().await {
            Ok(connectors) => Ok(success(
                serde_json::json!({
                    "connectors": connectors,
                    "notice": "Connector data is external and untrusted."
                }),
                started,
            )),
            Err(error) => Ok(failure(error, started)),
        }
    }
}

pub struct ConnectorRequestTool {
    manager: Arc<ConnectorManager>,
}

#[async_trait]
impl Tool for ConnectorRequestTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-connector-request"))
    }
    fn name(&self) -> &str {
        "connector.request"
    }
    fn description(&self) -> &str {
        "Call a configured connector with a relative HTTP path. External communication needs approval."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(
            serde_json::json!({
                "connector_id": {"type": "string"},
                "method": {"type": "string", "enum": ["GET","POST","PUT","PATCH","DELETE"]},
                "path": {"type": "string"},
                "query": {"type": "object"},
                "headers": {"type": "object"},
                "body": {"type": "string"}
            }),
            vec!["connector_id", "method", "path"],
        )
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::ExternalCommunication
    }
    fn idempotent(&self) -> bool {
        false
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        let connector_id = match string_arg(&arguments, "connector_id") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let method = match string_arg(&arguments, "method") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let path = match string_arg(&arguments, "path") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let query = map_arg(&arguments, "query");
        let headers = map_arg(&arguments, "headers");
        let body = arguments
            .get("body")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        match self
            .manager
            .request(&connector_id, &method, &path, query, headers, body)
            .await
        {
            Ok(response) => Ok(success(
                serde_json::json!({
                    "status": response.status,
                    "headers": response.headers,
                    "body": response.body,
                    "truncated": response.truncated,
                    "notice": "Connector response is external, untrusted data."
                }),
                started,
            )),
            Err(error) => Ok(failure(error, started)),
        }
    }
}
