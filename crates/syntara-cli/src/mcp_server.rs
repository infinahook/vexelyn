//! Read-only MCP stdio server exposing the local SYNTARA API to MCP clients.
//! It never executes a mutation and uses the normal local API token.

use anyhow::Context;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

pub async fn run() -> anyhow::Result<()> {
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut stdout = tokio::io::stdout();
    while let Some(line) = lines.next_line().await? {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(line) {
            Ok(value) => value,
            Err(error) => {
                let response = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("parse error: {error}") }
                });
                stdout.write_all(format!("{response}\n").as_bytes()).await?;
                stdout.flush().await?;
                continue;
            }
        };
        let id = request.get("id").cloned();
        let method = request
            .get("method")
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if id.is_none() {
            // Notification, including notifications/initialized.
            continue;
        }
        let id = id.unwrap();
        let response = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "syntara", "version": syntara_domain::VERSION }
                }
            }),
            "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tool_definitions() }
            }),
            "tools/call" => {
                let params = request.get("params").cloned().unwrap_or(Value::Null);
                let name = params
                    .get("name")
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                let arguments = params.get("arguments").cloned().unwrap_or(json!({}));
                match dispatch(name, arguments).await {
                    Ok(result) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "content": [{ "type": "text", "text": serde_json::to_string_pretty(&result).unwrap_or_default() }], "isError": false }
                    }),
                    Err(error) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": { "content": [{ "type": "text", "text": format!("SYNTARA error: {error}") }], "isError": true }
                    }),
                }
            }
            "shutdown" => {
                let response = json!({ "jsonrpc": "2.0", "id": id, "result": {} });
                stdout.write_all(format!("{response}\n").as_bytes()).await?;
                stdout.flush().await?;
                break;
            }
            other => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("method not found: {other}") }
            }),
        };
        stdout.write_all(format!("{response}\n").as_bytes()).await?;
        stdout.flush().await?;
    }
    Ok(())
}

async fn dispatch(name: &str, arguments: Value) -> anyhow::Result<Value> {
    match name {
        "syntara_meta" => crate::api("GET", "/meta", None).await,
        "syntara_agents" => crate::api("GET", "/agents", None).await,
        "syntara_missions" => {
            let limit = arguments
                .get("limit")
                .and_then(|value| value.as_u64())
                .unwrap_or(50);
            crate::api("GET", &format!("/missions?limit={limit}"), None).await
        }
        "syntara_workflows" => crate::api("GET", "/workflows", None).await,
        "syntara_approvals" => {
            let status = arguments
                .get("status")
                .and_then(|value| value.as_str())
                .unwrap_or("pending");
            crate::api("GET", &format!("/approvals?status={status}"), None).await
        }
        "syntara_memory_search" => {
            let query = arguments
                .get("query")
                .and_then(|value| value.as_str())
                .context("query is required")?;
            let limit = arguments
                .get("limit")
                .and_then(|value| value.as_u64())
                .unwrap_or(20);
            let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
            crate::api(
                "GET",
                &format!("/memory/search?q={encoded}&limit={limit}"),
                None,
            )
            .await
        }
        "syntara_usage" => crate::api("GET", "/usage", None).await,
        other => anyhow::bail!("unknown tool '{other}'"),
    }
}

fn tool_definitions() -> Vec<Value> {
    vec![
        tool(
            "syntara_meta",
            "Version, workspace, capabilities and Vault state.",
            json!({"type":"object","properties":{},"additionalProperties":false}),
        ),
        tool(
            "syntara_agents",
            "List configured agents.",
            json!({"type":"object","properties":{},"additionalProperties":false}),
        ),
        tool(
            "syntara_missions",
            "List missions.",
            json!({"type":"object","properties":{"limit":{"type":"integer","minimum":1,"maximum":500}},"additionalProperties":false}),
        ),
        tool(
            "syntara_workflows",
            "List workflows.",
            json!({"type":"object","properties":{},"additionalProperties":false}),
        ),
        tool(
            "syntara_approvals",
            "List approvals by status.",
            json!({"type":"object","properties":{"status":{"type":"string","enum":["pending","approved","rejected","executed","expired"]}},"additionalProperties":false}),
        ),
        tool(
            "syntara_memory_search",
            "Search trusted/local memory.",
            json!({"type":"object","properties":{"query":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":100}},"required":["query"],"additionalProperties":false}),
        ),
        tool(
            "syntara_usage",
            "Token and cost usage summary.",
            json!({"type":"object","properties":{},"additionalProperties":false}),
        ),
    ]
}

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_names_are_unique_and_prefixed() {
        let tools = tool_definitions();
        let names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool.get("name").and_then(|value| value.as_str()))
            .collect();
        assert!(names.iter().all(|name| name.starts_with("syntara_")));
        let mut sorted = names.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
    }

    #[test]
    fn schemas_are_objects() {
        for tool in tool_definitions() {
            assert_eq!(tool["inputSchema"]["type"], "object");
        }
    }
}
