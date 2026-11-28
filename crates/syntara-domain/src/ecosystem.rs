use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionKind {
    Agent,
    Skill,
    Tool,
    Provider,
    Connector,
    Plugin,
    McpServer,
    McpClient,
    Workflow,
    Integration,
    DesktopExtension,
    SystemExtension,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Compatibility {
    #[serde(default)]
    pub syntara_min: Option<String>,
    #[serde(default)]
    pub syntara_max: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionDependency {
    pub id: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default = "default_required")]
    pub required: bool,
}

fn default_required() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entrypoint {
    pub kind: String,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionManifest {
    #[serde(default = "default_manifest_version")]
    pub manifest_version: String,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    #[serde(rename = "type")]
    pub kind: ExtensionKind,
    #[serde(default)]
    pub compatibility: Compatibility,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub dependencies: Vec<ExtensionDependency>,
    #[serde(default)]
    pub entrypoint: Option<Entrypoint>,
}

fn default_manifest_version() -> String {
    "1".to_owned()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionStatus {
    Registered,
    Validated,
    Active,
    Disabled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionRecord {
    pub workspace_id: String,
    pub manifest: ExtensionManifest,
    pub status: ExtensionStatus,
    pub validation_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub const KNOWN_PERMISSIONS: &[&str] = &[
    "files.read",
    "files.write",
    "workspace.access",
    "terminal.exec",
    "network.access",
    "git.read",
    "git.write",
    "network.search",
    "browser.access",
    "provider.use",
    "tool.use",
    "memory.read",
    "memory.write",
    "external.resource",
    "mission.execute",
];

pub fn parse_version(value: &str) -> Option<(u64, u64, u64)> {
    let mut parts = value.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn validate_manifest(manifest: &ExtensionManifest) -> Result<(), String> {
    if manifest.manifest_version != "1" {
        return Err(format!(
            "unsupported manifest_version '{}'",
            manifest.manifest_version
        ));
    }
    if manifest.id.len() < 3 || manifest.id.len() > 128 {
        return Err("extension id must be 3..128 characters".to_owned());
    }
    if !manifest
        .id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
    {
        return Err("extension id must use lowercase letters, digits, '.', '-' or '_'".to_owned());
    }
    if manifest.name.trim().is_empty() {
        return Err("extension name is required".to_owned());
    }
    let version = parse_version(&manifest.version)
        .ok_or_else(|| format!("invalid extension version '{}'", manifest.version))?;
    if let Some(min) = &manifest.compatibility.syntara_min {
        let min =
            parse_version(min).ok_or_else(|| format!("invalid syntara_min version '{min}'"))?;
        let current = parse_version(crate::VERSION).unwrap_or((0, 0, 0));
        if current < min {
            return Err(format!(
                "extension requires VEXELYN >= {} (current {})",
                manifest.compatibility.syntara_min.as_deref().unwrap_or(""),
                crate::VERSION
            ));
        }
    }
    let _ = version;
    for permission in &manifest.permissions {
        if !KNOWN_PERMISSIONS.contains(&permission.as_str()) {
            return Err(format!("unknown permission '{permission}'"));
        }
    }
    if manifest
        .capabilities
        .iter()
        .any(|capability| capability.trim().is_empty())
    {
        return Err("capability names cannot be empty".to_owned());
    }
    for dependency in &manifest.dependencies {
        if dependency.id == manifest.id {
            return Err("extension cannot depend on itself".to_owned());
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionStatus {
    Granted,
    Denied,
    Revoked,
    PendingApproval,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionPermission {
    pub id: String,
    pub workspace_id: String,
    pub extension_id: String,
    pub permission: String,
    pub status: PermissionStatus,
    pub scope: String,
    pub reason: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}
