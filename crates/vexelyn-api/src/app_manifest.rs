//! Deterministic OpenAPI → app capability extraction used by the App Builder.
//!
//! No model is required: the builder produces a manifest from the document, the
//! user reviews it, and installation remains an explicit API call.

use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ParsedApp {
    pub name: String,
    pub version: String,
    pub base_url: Option<String>,
    pub capabilities: Vec<ParsedCapability>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ParsedCapability {
    pub id: String,
    pub method: String,
    pub path: String,
    #[serde(default)]
    pub description: String,
}

const MAX_CAPABILITIES: usize = 50;
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

fn normalize_id(method: &str, path: &str) -> String {
    let mut id = format!("{method}_{}", path.trim_matches('/').replace('/', "_"));
    id = id
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    while id.contains("__") {
        id = id.replace("__", "_");
    }
    id.trim_matches('_').to_owned()
}

/// Parse a minimal, real subset of OpenAPI 3.x: `info`, `servers[0].url` and
/// `paths.<path>.<method>`. Unsupported methods and malformed entries are
/// skipped; a document without any operation is rejected.
pub fn parse_openapi(document: &serde_json::Value) -> Result<ParsedApp, String> {
    if !document.is_object() {
        return Err("the OpenAPI document must be a JSON object".to_owned());
    }
    let info = document.get("info").unwrap_or(&serde_json::Value::Null);
    let name = info
        .get("title")
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("Generated connector")
        .to_owned();
    let version = info
        .get("version")
        .and_then(|value| value.as_str())
        .unwrap_or("0.1.0")
        .to_owned();
    let base_url = document
        .get("servers")
        .and_then(|servers| servers.as_array())
        .and_then(|servers| servers.first())
        .and_then(|server| server.get("url"))
        .and_then(|value| value.as_str())
        .filter(|value| value.starts_with("http://") || value.starts_with("https://"))
        .map(|value| value.trim_end_matches('/').to_owned());
    let paths = document
        .get("paths")
        .and_then(|value| value.as_object())
        .ok_or_else(|| "the OpenAPI document has no paths object".to_owned())?;
    let mut capabilities = Vec::new();
    for (path, item) in paths {
        if capabilities.len() >= MAX_CAPABILITIES {
            break;
        }
        let Some(operations) = item.as_object() else {
            continue;
        };
        for method in METHODS {
            if capabilities.len() >= MAX_CAPABILITIES {
                break;
            }
            let Some(operation) = operations.get(method) else {
                continue;
            };
            if !path.starts_with('/') {
                continue;
            }
            let id = operation
                .get("operationId")
                .and_then(|value| value.as_str())
                .map(|value| value.trim())
                .filter(|value| !value.is_empty())
                .map(|value| value.to_owned())
                .unwrap_or_else(|| normalize_id(method, path));
            let description = operation
                .get("summary")
                .and_then(|value| value.as_str())
                .or_else(|| {
                    operation
                        .get("description")
                        .and_then(|value| value.as_str())
                })
                .unwrap_or("")
                .to_owned();
            capabilities.push(ParsedCapability {
                id,
                method: method.to_ascii_uppercase(),
                path: path.clone(),
                description,
            });
        }
    }
    if capabilities.is_empty() {
        return Err("no supported operation (GET/POST/PUT/PATCH/DELETE) found in paths".to_owned());
    }
    Ok(ParsedApp {
        name,
        version,
        base_url,
        capabilities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document() -> serde_json::Value {
        serde_json::json!({
            "openapi": "3.0.0",
            "info": { "title": "Notes API", "version": "1.2.0" },
            "servers": [{ "url": "https://notes.example.test/v1/" }],
            "paths": {
                "/notes": {
                    "get": { "summary": "List notes", "operationId": "list_notes" },
                    "post": { "summary": "Create note" }
                },
                "/notes/{id}": {
                    "get": { "description": "Read one note" },
                    "head": { "summary": "ignored" }
                }
            }
        })
    }

    #[test]
    fn parses_real_paths_methods_and_base_url() {
        let parsed = parse_openapi(&document()).unwrap();
        assert_eq!(parsed.name, "Notes API");
        assert_eq!(parsed.version, "1.2.0");
        assert_eq!(
            parsed.base_url.as_deref(),
            Some("https://notes.example.test/v1")
        );
        assert_eq!(parsed.capabilities.len(), 3);
        assert_eq!(parsed.capabilities[0].id, "list_notes");
        assert_eq!(parsed.capabilities[0].method, "GET");
        assert_eq!(parsed.capabilities[0].path, "/notes");
        assert!(
            parsed
                .capabilities
                .iter()
                .any(|capability| capability.method == "POST")
        );
        assert!(
            parsed
                .capabilities
                .iter()
                .any(|capability| capability.id == "get_notes_id")
        );
    }

    #[test]
    fn rejects_documents_without_operations() {
        let error = parse_openapi(&serde_json::json!({ "info": {}, "paths": {} })).unwrap_err();
        assert!(error.contains("no supported operation"));
        let error = parse_openapi(&serde_json::json!([])).unwrap_err();
        assert!(error.contains("JSON object"));
    }

    #[test]
    fn skips_malformed_paths() {
        let parsed = parse_openapi(&serde_json::json!({
            "paths": { "notes": { "get": {} }, "/ok": { "get": {} } }
        }))
        .unwrap();
        assert_eq!(parsed.capabilities.len(), 1);
        assert_eq!(parsed.capabilities[0].path, "/ok");
    }
}
