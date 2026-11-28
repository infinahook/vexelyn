use crate::provider::Route;
use crate::tools::ToolRegistry;
use sha2::{Digest, Sha256};
use syntara_domain::agent::Agent;
use syntara_domain::ecosystem::ExtensionStatus;
use syntara_domain::error::{Result, SyntaraError};
use syntara_domain::ids::WorkspaceId;
use syntara_store::Database;

#[derive(Debug, Clone, serde::Serialize)]
pub struct CapabilityDecision {
    pub capability: String,
    pub permission: String,
    pub declared: bool,
    pub verified: bool,
    pub available: bool,
    pub authorized: bool,
    pub executable: bool,
    pub reason: String,
    pub source: String,
}

const VERIFICATION_TTL_HOURS: i64 = 24;

fn capability_fingerprint(
    extension: &syntara_domain::ecosystem::ExtensionRecord,
    capability: &str,
    tool: &str,
) -> String {
    let canonical = serde_json::json!({
        "extension_id": extension.manifest.id,
        "extension_version": extension.manifest.version,
        "manifest_version": extension.manifest.manifest_version,
        "capability": capability,
        "tool": tool,
        "runtime_version": syntara_domain::VERSION,
        "capabilities": extension.manifest.capabilities,
        "permissions": extension.manifest.permissions,
        "dependencies": extension.manifest.dependencies,
    });
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&canonical).unwrap_or_default())
    )
}

pub struct CapabilityResolver<'a> {
    db: &'a Database,
    workspace_id: &'a WorkspaceId,
    tools: &'a ToolRegistry,
}

impl<'a> CapabilityResolver<'a> {
    pub fn new(db: &'a Database, workspace_id: &'a WorkspaceId, tools: &'a ToolRegistry) -> Self {
        Self {
            db,
            workspace_id,
            tools,
        }
    }

    pub async fn verify_tool_capability(
        &self,
        extension_id: &str,
        capability: &str,
        tool: &str,
    ) -> Result<CapabilityDecision> {
        let extension = self
            .db
            .get_extension(self.workspace_id.as_str(), extension_id)
            .await?;
        let declared = extension
            .manifest
            .capabilities
            .iter()
            .any(|item| item == capability);
        let available = self.tools.get(tool).is_some();
        let active = extension.status == ExtensionStatus::Active;
        let verified = declared && available && active;
        let reason = if !declared {
            "capability is not declared"
        } else if !active {
            "extension is not active"
        } else if !available {
            "runtime tool is missing"
        } else {
            "tool registered and extension active"
        };
        let fingerprint = capability_fingerprint(&extension, capability, tool);
        let expires_at =
            (chrono::Utc::now() + chrono::Duration::hours(VERIFICATION_TTL_HOURS)).to_rfc3339();
        self.db
            .record_capability_verification(
                self.workspace_id.as_str(),
                extension_id,
                capability,
                verified,
                "runtime-registry",
                (!verified).then_some(reason),
                Some(syntara_domain::VERSION),
                &fingerprint,
                Some(&expires_at),
                "structural",
            )
            .await?;
        Ok(CapabilityDecision {
            capability: capability.to_owned(),
            permission: tool_capability(tool)
                .map(|(_, p)| p.to_owned())
                .unwrap_or_else(|| "tool.use".to_owned()),
            declared,
            verified,
            available,
            authorized: false,
            executable: false,
            reason: reason.to_owned(),
            source: format!("extension:{extension_id}"),
        })
    }

    pub async fn resolve_tool(&self, agent: &Agent, tool: &str) -> Result<CapabilityDecision> {
        let Some((capability, permission)) = tool_capability(tool) else {
            return Ok(CapabilityDecision {
                capability: format!("tool.{tool}"),
                permission: "tool.use".to_owned(),
                declared: false,
                verified: false,
                available: self.tools.get(tool).is_some(),
                authorized: false,
                executable: false,
                reason: "no capability mapping for tool".to_owned(),
                source: "agent".to_owned(),
            });
        };
        let Some(extension_id) = agent.ecosystem_extension_id.as_deref() else {
            return Ok(CapabilityDecision {
                capability: capability.to_owned(),
                permission: permission.to_owned(),
                declared: false,
                verified: false,
                available: self.tools.get(tool).is_some(),
                authorized: false,
                executable: false,
                reason: "agent has no ecosystem extension".to_owned(),
                source: "agent".to_owned(),
            });
        };
        let extension = self
            .db
            .get_extension(self.workspace_id.as_str(), extension_id)
            .await?;
        let declared = extension
            .manifest
            .capabilities
            .iter()
            .any(|item| item == capability)
            || extension
                .manifest
                .permissions
                .iter()
                .any(|item| item == permission);
        let available = self.tools.get(tool).is_some();
        let authorized = self
            .db
            .list_extension_permissions(self.workspace_id.as_str(), extension_id)
            .await?
            .into_iter()
            .any(|record| {
                record.permission == permission
                    && record.status == syntara_domain::ecosystem::PermissionStatus::Granted
                    && record
                        .expires_at
                        .map(|value| value > chrono::Utc::now())
                        .unwrap_or(true)
            });
        let current_fingerprint = capability_fingerprint(&extension, capability, tool);
        let verification = self
            .db
            .capability_verification(self.workspace_id.as_str(), extension_id, capability)
            .await?;
        let verified = verification.as_ref().is_some_and(|record| {
            record.verified
                && record.fingerprint.as_deref() == Some(current_fingerprint.as_str())
                && record.expires_at.as_deref().is_some_and(|expires| {
                    chrono::DateTime::parse_from_rfc3339(expires)
                        .map(|value| value > chrono::Utc::now())
                        .unwrap_or(false)
                })
        });
        let executable = extension.status == ExtensionStatus::Active
            && declared
            && verified
            && available
            && authorized;
        let reason = if !declared {
            "capability is not declared".to_owned()
        } else if extension.status != ExtensionStatus::Active {
            "extension is not active".to_owned()
        } else if !verified {
            "capability is not verified".to_owned()
        } else if !available {
            "runtime tool is unavailable".to_owned()
        } else if !authorized {
            "permission is not granted".to_owned()
        } else {
            "all capability conditions satisfied".to_owned()
        };
        Ok(CapabilityDecision {
            capability: capability.to_owned(),
            permission: permission.to_owned(),
            declared,
            verified,
            available,
            authorized,
            executable,
            reason,
            source: format!("extension:{extension_id}"),
        })
    }
}

pub fn tool_capability(tool: &str) -> Option<(&'static str, &'static str)> {
    if tool == "fs.read" || tool == "fs.list" {
        Some(("tool.files.read", "files.read"))
    } else if tool == "fs.write" || tool == "fs.delete" {
        Some(("tool.files.write", "files.write"))
    } else if tool == "shell.exec" {
        Some(("tool.terminal.exec", "terminal.exec"))
    } else if tool.starts_with("http.") || tool == "connector.request" {
        Some(("tool.network.access", "network.access"))
    } else if tool.starts_with("mcp.") || tool.starts_with("plugin.") {
        Some(("tool.mcp.execute", "tool.use"))
    } else {
        None
    }
}

pub fn require_executable(decision: &CapabilityDecision) -> Result<()> {
    if decision.executable {
        Ok(())
    } else {
        Err(SyntaraError::Forbidden(format!(
            "capability '{}' denied: {}",
            decision.capability, decision.reason
        )))
    }
}

pub fn resolve_model_capabilities(
    agent: &Agent,
    route: &Route,
    needs_tools: bool,
    needs_vision: bool,
) -> CapabilityDecision {
    let requires_streaming = agent
        .required_capabilities
        .iter()
        .any(|capability| capability == "streaming");
    let tools_ok = !needs_tools || route.info.capabilities.tool_calling;
    let vision_ok = !needs_vision || route.info.capabilities.vision;
    let streaming_ok = !requires_streaming || route.info.capabilities.streaming;
    let executable = tools_ok && vision_ok && streaming_ok;
    let reason = if !tools_ok {
        "model does not support tool calling"
    } else if !vision_ok {
        "model does not support vision"
    } else if !streaming_ok {
        "model does not support streaming"
    } else {
        "model capabilities satisfy requirements"
    };
    CapabilityDecision {
        capability: "model.text".to_owned(),
        permission: "provider.use".to_owned(),
        declared: true,
        verified: true,
        available: true,
        authorized: true,
        executable,
        reason: reason.to_owned(),
        source: format!("provider:{}", route.provider_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_capabilities_are_explicit_and_unknown_tools_have_none() {
        assert_eq!(
            tool_capability("fs.write"),
            Some(("tool.files.write", "files.write"))
        );
        assert_eq!(
            tool_capability("fs.read"),
            Some(("tool.files.read", "files.read"))
        );
        assert_eq!(
            tool_capability("shell.exec"),
            Some(("tool.terminal.exec", "terminal.exec"))
        );
        assert_eq!(
            tool_capability("http.fetch"),
            Some(("tool.network.access", "network.access"))
        );
        assert_eq!(
            tool_capability("mcp.call"),
            Some(("tool.mcp.execute", "tool.use"))
        );
        assert_eq!(tool_capability("unknown.tool"), None);
    }
}
