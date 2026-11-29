//! AI-assisted app builder: strict extraction/validation of a manifest proposed
//! by a model. The model never installs anything; installation stays explicit.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DraftManifest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub base_url: String,
    #[serde(default)]
    pub auth_kind: String,
    pub capabilities: Vec<DraftCapability>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DraftCapability {
    pub id: String,
    pub method: String,
    pub path: String,
    #[serde(default)]
    pub description: String,
}

/// Extract the first JSON object from a model answer (plain or fenced).
pub fn extract_json(content: &str) -> Result<serde_json::Value, String> {
    let mut text = content.trim();
    if let Some(start) = text.find("```") {
        let after = &text[start + 3..];
        let after = after.strip_prefix("json").unwrap_or(after);
        if let Some(end) = after.find("```") {
            text = &after[..end];
        }
    }
    let start = text
        .find('{')
        .ok_or_else(|| "no JSON object in the answer".to_owned())?;
    let end = text
        .rfind('}')
        .ok_or_else(|| "unterminated JSON object".to_owned())?;
    if end <= start {
        return Err("empty JSON object".to_owned());
    }
    serde_json::from_str(&text[start..=end]).map_err(|error| format!("invalid JSON: {error}"))
}

pub fn validate_draft(value: &serde_json::Value) -> Result<DraftManifest, String> {
    let manifest: DraftManifest = serde_json::from_value(value.clone())
        .map_err(|error| format!("manifest shape: {error}"))?;
    if manifest.name.trim().is_empty() {
        return Err("name is required".to_owned());
    }
    if !(manifest.base_url.starts_with("http://") || manifest.base_url.starts_with("https://")) {
        return Err("base_url must be an http(s) URL".to_owned());
    }
    if manifest.capabilities.is_empty() {
        return Err("at least one capability is required".to_owned());
    }
    if manifest.capabilities.len() > 50 {
        return Err("at most 50 capabilities are allowed".to_owned());
    }
    let mut seen = std::collections::HashSet::new();
    for capability in &manifest.capabilities {
        if capability.id.trim().is_empty() {
            return Err("capability id is required".to_owned());
        }
        if !seen.insert(capability.id.clone()) {
            return Err(format!("duplicate capability id '{}'", capability.id));
        }
        if !matches!(
            capability.method.to_ascii_uppercase().as_str(),
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE"
        ) {
            return Err(format!(
                "capability '{}' has an unsupported method '{}'",
                capability.id, capability.method
            ));
        }
        if !capability.path.starts_with('/') || capability.path.contains("://") {
            return Err(format!(
                "capability '{}' path must be relative and start with '/'",
                capability.id
            ));
        }
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> serde_json::Value {
        serde_json::json!({
            "name": "Notes API", "description": "notes",
            "base_url": "https://notes.example.test/v1",
            "capabilities": [
                { "id": "list_notes", "method": "GET", "path": "/notes" },
                { "id": "create_note", "method": "POST", "path": "/notes", "description": "Crée" }
            ]
        })
    }

    #[test]
    fn extracts_fenced_and_plain_json() {
        assert_eq!(
            extract_json("noise").unwrap_err(),
            "no JSON object in the answer"
        );
        let fenced = format!("Voici le manifeste:\n```json\n{}\n```\nFin.", valid());
        assert_eq!(extract_json(&fenced).unwrap(), valid());
        assert_eq!(extract_json(&valid().to_string()).unwrap(), valid());
    }

    #[test]
    fn validates_manifest_strictly() {
        let manifest = validate_draft(&valid()).unwrap();
        assert_eq!(manifest.name, "Notes API");
        assert_eq!(manifest.capabilities.len(), 2);

        let mut broken = valid();
        broken["base_url"] = serde_json::json!("ftp://example.test");
        assert!(validate_draft(&broken).unwrap_err().contains("http"));
        let mut duplicate = valid();
        duplicate["capabilities"][1]["id"] = serde_json::json!("list_notes");
        assert!(
            validate_draft(&duplicate)
                .unwrap_err()
                .contains("duplicate")
        );
        let mut absolute = valid();
        absolute["capabilities"][0]["path"] = serde_json::json!("https://evil.test/notes");
        assert!(validate_draft(&absolute).unwrap_err().contains("relative"));
    }

    #[test]
    fn rejects_empty_capabilities() {
        let mut empty = valid();
        empty["capabilities"] = serde_json::json!([]);
        assert!(validate_draft(&empty).unwrap_err().contains("at least one"));
    }
}
