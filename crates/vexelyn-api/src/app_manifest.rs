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

// ------------------------------------------------------------ validation

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationFacts {
    pub kind: String,
    pub manifest_valid: bool,
    pub has_plaintext_secret: bool,
    pub auth_required: bool,
    pub credential_present: bool,
    pub connected: bool,
    pub signed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ValidationCheck {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ValidationOutcome {
    pub level: String,
    pub checks: Vec<ValidationCheck>,
}

fn check(id: &str, label: &str, passed: bool, detail: impl Into<String>) -> ValidationCheck {
    ValidationCheck {
        id: id.to_owned(),
        label: label.to_owned(),
        passed,
        detail: detail.into(),
    }
}

/// Deterministic certification ladder. A level is never granted above the
/// checks that actually passed:
/// unverified → manifest_validated → security_checked → integration_tested →
/// certified (signature required; only plugins/extensions can be signed).
pub fn validate_app(facts: &ValidationFacts) -> ValidationOutcome {
    let mut checks = vec![check(
        "manifest",
        "Manifeste valide",
        facts.manifest_valid,
        if facts.manifest_valid {
            "identité, version et capacités présentes"
        } else {
            "manifeste incomplet ou invalide"
        },
    )];
    if !facts.manifest_valid {
        return ValidationOutcome {
            level: "unverified".to_owned(),
            checks,
        };
    }
    let mut level = "manifest_validated";
    let secret_check = check(
        "no_plaintext_secret",
        "Aucun secret en clair",
        !facts.has_plaintext_secret,
        if facts.has_plaintext_secret {
            "un secret semble présent dans le manifeste"
        } else {
            "références Vault uniquement"
        },
    );
    let credential_check = check(
        "credential",
        "Authentification configurée",
        !facts.auth_required || facts.credential_present,
        if facts.auth_required && !facts.credential_present {
            "authentification requise mais aucune référence Vault"
        } else if facts.auth_required {
            "référence Vault présente"
        } else {
            "aucune authentification requise"
        },
    );
    let security_passed = secret_check.passed && credential_check.passed;
    checks.push(secret_check);
    checks.push(credential_check);
    if !security_passed {
        return ValidationOutcome {
            level: level.to_owned(),
            checks,
        };
    }
    level = "security_checked";
    let integration = check(
        "integration",
        "Intégration réellement testée",
        facts.connected,
        if facts.connected {
            "connexion ou exécution vérifiée à l'instant"
        } else {
            "aucune connexion/exécution réelle vérifiée"
        },
    );
    checks.push(integration);
    if !facts.connected {
        return ValidationOutcome {
            level: level.to_owned(),
            checks,
        };
    }
    level = "integration_tested";
    let signature = check(
        "signature",
        "Signature vérifiée",
        facts.signed,
        if facts.signed {
            "extension signée par une clé de confiance"
        } else {
            "aucune signature vérifiée (extension/connecteur non signé)"
        },
    );
    checks.push(signature);
    if facts.signed && matches!(facts.kind.as_str(), "plugin" | "extension") {
        level = "certified";
    }
    ValidationOutcome {
        level: level.to_owned(),
        checks,
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;

    fn facts() -> ValidationFacts {
        ValidationFacts {
            kind: "connector".to_owned(),
            manifest_valid: true,
            has_plaintext_secret: false,
            auth_required: false,
            credential_present: true,
            connected: true,
            signed: false,
        }
    }

    #[test]
    fn invalid_manifest_stays_unverified() {
        let mut facts = facts();
        facts.manifest_valid = false;
        assert_eq!(validate_app(&facts).level, "unverified");
    }

    #[test]
    fn plaintext_secret_blocks_security_level() {
        let mut facts = facts();
        facts.has_plaintext_secret = true;
        let outcome = validate_app(&facts);
        assert_eq!(outcome.level, "manifest_validated");
        assert!(
            !outcome
                .checks
                .iter()
                .find(|check| check.id == "no_plaintext_secret")
                .unwrap()
                .passed
        );
    }

    #[test]
    fn missing_credential_blocks_security_level() {
        let mut facts = facts();
        facts.auth_required = true;
        facts.credential_present = false;
        assert_eq!(validate_app(&facts).level, "manifest_validated");
    }

    #[test]
    fn untested_integration_caps_at_security_checked() {
        let mut facts = facts();
        facts.connected = false;
        assert_eq!(validate_app(&facts).level, "security_checked");
    }

    #[test]
    fn certified_requires_signature_and_signed_kind() {
        let mut facts = facts();
        facts.signed = true;
        facts.kind = "plugin".to_owned();
        assert_eq!(validate_app(&facts).level, "certified");
        facts.kind = "connector".to_owned();
        assert_eq!(validate_app(&facts).level, "integration_tested");
    }
}

/// Detect obvious plaintext secrets embedded in a manifest. Vault references
/// (`vault_ref`, `*_secret_ref`) are explicitly allowed.
pub fn find_plaintext_secret(manifest: &serde_json::Value) -> bool {
    fn walk(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Object(map) => map.iter().any(|(key, value)| {
                let lower = key.to_ascii_lowercase();
                let allowed =
                    lower.ends_with("_ref") || lower == "vault_ref" || lower == "client_secret_ref";
                let sensitive = [
                    "api_key",
                    "apikey",
                    "token",
                    "secret",
                    "password",
                    "authorization",
                    "bearer",
                ]
                .iter()
                .any(|needle| lower.contains(needle));
                if sensitive && !allowed {
                    if let Some(text) = value.as_str() {
                        if !text.trim().is_empty() {
                            return true;
                        }
                    }
                }
                walk(value)
            }),
            serde_json::Value::Array(items) => items.iter().any(walk),
            _ => false,
        }
    }
    walk(manifest)
}
