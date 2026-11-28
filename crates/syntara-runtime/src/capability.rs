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
    pub compatible: bool,
    pub executable: bool,
    pub verification_state: String,
    pub reason: String,
    pub reason_code: String,
    pub blocking_reasons: Vec<String>,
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
        let mut verified = false;
        let mut verification_type = "structural";
        let reason: String;
        if declared && active && available {
            match functional_probe(capability, tool, self.tools).await {
                Some(Ok(())) => {
                    verified = true;
                    verification_type = "functional";
                    reason = "functional probe succeeded".to_owned();
                }
                Some(Err(error)) => {
                    reason = format!("functional probe failed: {error}");
                    verification_type = "functional";
                }
                None => {
                    reason = "no functional verifier for this tool category".to_owned();
                }
            }
        } else if !declared {
            reason = "capability is not declared".to_owned();
        } else if !active {
            reason = "extension is not active".to_owned();
        } else {
            reason = "runtime tool is missing".to_owned();
        }
        let fingerprint = capability_fingerprint(&extension, capability, tool);
        let expires_at =
            (chrono::Utc::now() + chrono::Duration::hours(VERIFICATION_TTL_HOURS)).to_rfc3339();
        self.db
            .record_capability_verification(
                self.workspace_id.as_str(),
                extension_id,
                capability,
                verified,
                "functional-probe",
                (!verified).then_some(reason.as_str()),
                Some(syntara_domain::VERSION),
                &fingerprint,
                Some(&expires_at),
                verification_type,
            )
            .await?;
        self.db
            .append_capability_history(
                self.workspace_id.as_str(),
                extension_id,
                capability,
                tool,
                verification_type,
                verified,
                &fingerprint,
                "functional-probe",
                (!verified).then_some(reason.as_str()),
                Some(&expires_at),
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
            compatible: true,
            executable: false,
            verification_state: if verified {
                "verified".to_owned()
            } else if verification_type == "structural" {
                "unsupported".to_owned()
            } else {
                "failed".to_owned()
            },
            reason: reason.to_owned(),
            reason_code: if verified {
                "verified".to_owned()
            } else {
                "verification_failed".to_owned()
            },
            blocking_reasons: if verified {
                Vec::new()
            } else {
                vec![reason.to_owned()]
            },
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
                compatible: false,
                executable: false,
                verification_state: "unsupported".to_owned(),
                reason: "no capability mapping for tool".to_owned(),
                reason_code: "capability_unknown".to_owned(),
                blocking_reasons: vec!["capability_unknown".to_owned()],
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
                compatible: false,
                executable: false,
                verification_state: "unsupported".to_owned(),
                reason: "agent has no ecosystem extension".to_owned(),
                reason_code: "extension_missing".to_owned(),
                blocking_reasons: vec!["extension_missing".to_owned()],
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
        let mut blocking = Vec::new();
        if !declared {
            blocking.push("capability_not_declared".to_owned());
        }
        if extension.status != ExtensionStatus::Active {
            blocking.push("extension_inactive".to_owned());
        }
        if !available {
            blocking.push("tool_unavailable".to_owned());
        }
        if !authorized {
            blocking.push("permission_not_granted".to_owned());
        }
        let (verification_state, verification_reason) = match verification.as_ref() {
            None => ("unknown", "verification_missing"),
            Some(record) if !record.verified => ("failed", "verification_failed"),
            Some(record)
                if record.expires_at.as_deref().is_some_and(|expires| {
                    chrono::DateTime::parse_from_rfc3339(expires)
                        .map(|value| value <= chrono::Utc::now())
                        .unwrap_or(true)
                }) =>
            {
                ("expired", "verification_expired")
            }
            Some(record) if record.fingerprint.as_deref() != Some(current_fingerprint.as_str()) => {
                ("invalidated", "fingerprint_stale")
            }
            _ if !verified => ("invalidated", "verification_invalid"),
            _ => ("verified", "verified"),
        };
        if !verified {
            blocking.push(verification_reason.to_owned());
        }
        let executable = extension.status == ExtensionStatus::Active
            && declared
            && verified
            && available
            && authorized;
        let reason_code = blocking.first().map(String::as_str).unwrap_or("executable");
        let reason = if blocking.is_empty() {
            "all capability conditions satisfied".to_owned()
        } else {
            format!("blocked by {}", blocking.join(", "))
        };
        Ok(CapabilityDecision {
            capability: capability.to_owned(),
            permission: permission.to_owned(),
            declared,
            verified,
            available,
            authorized,
            compatible: true,
            executable,
            verification_state: verification_state.to_owned(),
            reason,
            reason_code: reason_code.to_owned(),
            blocking_reasons: blocking,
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
    } else if tool.starts_with("git.status")
        || tool.starts_with("git.diff")
        || tool.starts_with("git.log")
        || tool.starts_with("git.branch.list")
    {
        Some(("tool.git.read", "git.read"))
    } else if tool.starts_with("git.") {
        Some(("tool.git.write", "git.write"))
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
        compatible: executable,
        executable,
        verification_state: "verified".to_owned(),
        reason: reason.to_owned(),
        reason_code: if executable {
            "compatible".to_owned()
        } else {
            "model_incompatible".to_owned()
        },
        blocking_reasons: if executable {
            Vec::new()
        } else {
            vec![reason.to_owned()]
        },
        source: format!("provider:{}", route.provider_name),
    }
}

async fn functional_probe(
    capability: &str,
    tool: &str,
    registry: &ToolRegistry,
) -> Option<std::result::Result<(), String>> {
    let result = match capability {
        "tool.files.write" => probe_real_filesystem(tool, registry, "write").await,
        "tool.files.read" => probe_real_filesystem(tool, registry, "read").await,
        "tool.files.list" => probe_real_filesystem(tool, registry, "list").await,
        "tool.files.delete" => probe_real_filesystem(tool, registry, "delete").await,
        "tool.terminal.exec" => probe_real_terminal(tool, registry).await,
        "tool.network.access" => probe_real_http(tool, registry).await,
        "tool.git.read" => probe_real_git(tool, registry).await,
        "tool.git.write" => probe_real_git_write(registry).await,
        "tool.mcp.execute" => probe_mcp_gateway(registry).await,
        _ => return None,
    };
    Some(result)
}

async fn probe_real_filesystem(
    tool_name: &str,
    registry: &ToolRegistry,
    operation: &str,
) -> std::result::Result<(), String> {
    let tool = registry
        .get(tool_name)
        .ok_or_else(|| "tool is not registered".to_owned())?;
    let root = registry
        .allowed_roots()
        .first()
        .ok_or_else(|| "no allowed root configured".to_owned())?;
    let dir = root.join(format!(".vexelyn-probe-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let path = dir.join("probe.txt");
    let path_string = path.to_string_lossy().to_string();
    let dir_string = dir.to_string_lossy().to_string();
    let result = match operation {
        "write" => {
            let write = tool
                .invoke(serde_json::json!({"path": path_string, "content": "vexelyn-probe"}))
                .await;
            match write {
                Ok(syntara_domain::tool::ToolOutcome::Success { .. }) => {
                    std::fs::read_to_string(&path)
                        .map(|value| value == "vexelyn-probe")
                        .map_err(|error| error.to_string())
                }
                Ok(syntara_domain::tool::ToolOutcome::Failure { error, .. }) => Err(error),
                Err(error) => Err(error.to_string()),
            }
        }
        "read" => {
            std::fs::write(&path, "vexelyn-probe").map_err(|error| error.to_string())?;
            match tool.invoke(serde_json::json!({"path": path_string})).await {
                Ok(syntara_domain::tool::ToolOutcome::Success { output, .. }) => {
                    Ok(output.to_string().contains("vexelyn-probe"))
                }
                Ok(syntara_domain::tool::ToolOutcome::Failure { error, .. }) => Err(error),
                Err(error) => Err(error.to_string()),
            }
        }
        "list" => match tool.invoke(serde_json::json!({"path": dir_string})).await {
            Ok(syntara_domain::tool::ToolOutcome::Success { .. }) => Ok(true),
            Ok(syntara_domain::tool::ToolOutcome::Failure { error, .. }) => Err(error),
            Err(error) => Err(error.to_string()),
        },
        "delete" => {
            std::fs::write(&path, "x").map_err(|error| error.to_string())?;
            match tool.invoke(serde_json::json!({"path": path_string})).await {
                Ok(syntara_domain::tool::ToolOutcome::Success { .. }) => Ok(!path.exists()),
                Ok(syntara_domain::tool::ToolOutcome::Failure { error, .. }) => Err(error),
                Err(error) => Err(error.to_string()),
            }
        }
        _ => Ok(false),
    };
    let _ = std::fs::remove_dir_all(&dir);
    match result {
        Ok(true) => Ok(()),
        Ok(false) => Err("unexpected filesystem probe result".to_owned()),
        Err(error) => Err(error),
    }
}

async fn probe_real_terminal(
    tool_name: &str,
    registry: &ToolRegistry,
) -> std::result::Result<(), String> {
    let tool = registry
        .get(tool_name)
        .ok_or_else(|| "tool is not registered".to_owned())?;
    let root = registry
        .allowed_roots()
        .first()
        .ok_or_else(|| "no allowed root configured".to_owned())?;
    let cwd = root.to_string_lossy().to_string();
    let output = tool
        .invoke(serde_json::json!({
            "program": "/usr/bin/printf",
            "args": ["vexelyn-probe"],
            "cwd": cwd
        }))
        .await
        .map_err(|error| error.to_string())?;
    let positive = match output {
        syntara_domain::tool::ToolOutcome::Success { output, .. } => {
            output.to_string().contains("vexelyn-probe")
        }
        syntara_domain::tool::ToolOutcome::Failure { error, .. } => {
            return Err(format!("terminal probe failed: {error}"));
        }
    };
    if !positive {
        return Err("terminal probe returned unexpected output".to_owned());
    }
    let blocked = tool
        .invoke(serde_json::json!({
            "program": "sh",
            "args": ["-c", "printf should-not-run"],
            "cwd": cwd
        }))
        .await
        .map_err(|error| error.to_string())?;
    match blocked {
        syntara_domain::tool::ToolOutcome::Failure { .. } => Ok(()),
        syntara_domain::tool::ToolOutcome::Success { .. } => {
            Err("shell interpreter was not refused".to_owned())
        }
    }
}

async fn invoke_git_tool(
    registry: &ToolRegistry,
    name: &str,
    arguments: serde_json::Value,
) -> std::result::Result<(), String> {
    let Some(tool) = registry.get(name) else {
        return Err(format!("tool {name} is not registered"));
    };
    match tool.invoke(arguments).await {
        Ok(syntara_domain::tool::ToolOutcome::Success { .. }) => Ok(()),
        Ok(syntara_domain::tool::ToolOutcome::Failure { error, .. }) => Err(error),
        Err(error) => Err(error.to_string()),
    }
}

async fn probe_mcp_gateway(registry: &ToolRegistry) -> std::result::Result<(), String> {
    if registry.get("mcp.call").is_some() {
        Ok(())
    } else {
        Err("MCP gateway tool is not registered".to_owned())
    }
}

async fn probe_real_git_write(registry: &ToolRegistry) -> std::result::Result<(), String> {
    let root = registry
        .allowed_roots()
        .first()
        .ok_or_else(|| "no allowed root configured".to_owned())?;
    let dir = root.join(format!(".vexelyn-git-write-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let cwd = dir.to_string_lossy().to_string();
    let run = |args: &[&str]| {
        let mut command = std::process::Command::new("git");
        command.arg("-C").arg(&dir).args(args);
        command.status()
    };
    if !run(&["init", "-q"])
        .map_err(|error| error.to_string())?
        .success()
        || !run(&["config", "user.email", "probe@vexelyn.invalid"])
            .map_err(|error| error.to_string())?
            .success()
        || !run(&["config", "user.name", "VEXELYN Probe"])
            .map_err(|error| error.to_string())?
            .success()
    {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("cannot initialize temporary git repository".to_owned());
    }
    let file = dir.join("probe.txt");
    std::fs::write(&file, "probe").map_err(|error| error.to_string())?;
    let result: std::result::Result<(), String> = async {
        invoke_git_tool(
            registry,
            "git.add",
            serde_json::json!({"paths": [file.to_string_lossy()], "cwd": cwd}),
        )
        .await?;
        invoke_git_tool(
            registry,
            "git.commit",
            serde_json::json!({"message": "probe", "cwd": cwd}),
        )
        .await?;
        invoke_git_tool(
            registry,
            "git.branch.create",
            serde_json::json!({"name": "vexelyn-probe", "cwd": cwd}),
        )
        .await?;
        invoke_git_tool(
            registry,
            "git.checkout",
            serde_json::json!({"name": "vexelyn-probe", "cwd": cwd}),
        )
        .await?;
        std::fs::write(&file, "changed").map_err(|error| error.to_string())?;
        invoke_git_tool(
            registry,
            "git.restore",
            serde_json::json!({"paths": [file.to_string_lossy()], "cwd": cwd}),
        )
        .await?;
        Ok(())
    }
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    result
}

async fn probe_real_git(
    tool_name: &str,
    registry: &ToolRegistry,
) -> std::result::Result<(), String> {
    let tool = registry
        .get(tool_name)
        .ok_or_else(|| "tool is not registered".to_owned())?;
    let root = registry
        .allowed_roots()
        .first()
        .ok_or_else(|| "no allowed root configured".to_owned())?;
    let dir = root.join(format!(".vexelyn-git-probe-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let init = tokio::process::Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["init", "-q"])
        .status()
        .await
        .map_err(|error| error.to_string())?;
    if !init.success() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("cannot initialize temporary git repository".to_owned());
    }
    let _ = std::fs::write(dir.join("probe.txt"), "vexelyn-probe");
    let outcome = tool
        .invoke(serde_json::json!({"cwd": dir.to_string_lossy()}))
        .await
        .map_err(|error| error.to_string());
    let _ = std::fs::remove_dir_all(&dir);
    match outcome? {
        syntara_domain::tool::ToolOutcome::Success { output, .. } => {
            if output.to_string().contains("probe.txt") {
                Ok(())
            } else {
                Err("git status did not report the probe file".to_owned())
            }
        }
        syntara_domain::tool::ToolOutcome::Failure { error, .. } => Err(error),
    }
}

async fn probe_real_http(
    tool_name: &str,
    registry: &ToolRegistry,
) -> std::result::Result<(), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let tool = registry
        .get(tool_name)
        .ok_or_else(|| "tool is not registered".to_owned())?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|error| error.to_string())?;
    let address = listener.local_addr().map_err(|error| error.to_string())?;
    tokio::spawn(async move {
        if let Ok((mut socket, _)) = listener.accept().await {
            let mut buffer = [0u8; 1024];
            let _ = socket.read(&mut buffer).await;
            let body = "vexelyn-probe";
            let _ = socket
                .write_all(
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    )
                    .as_bytes(),
                )
                .await;
        }
    });
    let outcome = tool
        .invoke(serde_json::json!({"url": format!("http://{address}/probe")}))
        .await
        .map_err(|error| error.to_string())?;
    match outcome {
        syntara_domain::tool::ToolOutcome::Success { output, .. } => {
            if output.to_string().contains("vexelyn-probe") {
                Ok(())
            } else {
                Err("HTTP probe returned unexpected body".to_owned())
            }
        }
        syntara_domain::tool::ToolOutcome::Failure { error, .. } => Err(error),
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
        assert_eq!(
            tool_capability("git.commit"),
            Some(("tool.git.write", "git.write"))
        );
        assert_eq!(tool_capability("unknown.tool"), None);
    }
}
