//! SSH connector using the system OpenSSH client with strict host-key checking.
//! No TOFU: a host is usable only when its `known_hosts` entry is supplied and
//! a Vault-backed private key exists. Commands must match an explicit allow-list.

use chrono::Utc;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::VaultItemId;
use vexelyn_store::{Database, SshExecutionRecord, SshHostRecord};
use vexelyn_trust::VaultService;

pub struct SshManager {
    db: Database,
    vault: Arc<VaultService>,
    workspace_id: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SshExecution {
    pub exit_code: Option<i32>,
    pub duration_ms: u64,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

const MAX_OUTPUT: usize = 64 * 1024;

/// Exact commands or prefixes ending with `*`. Empty list denies everything.
pub fn command_allowed(allowed: &[String], command: &str) -> bool {
    allowed.iter().any(|entry| {
        if let Some(prefix) = entry.strip_suffix('*') {
            command.starts_with(prefix)
        } else {
            entry == command
        }
    })
}

fn tail(value: &[u8]) -> String {
    let start = value.len().saturating_sub(MAX_OUTPUT);
    String::from_utf8_lossy(&value[start..]).to_string()
}

impl SshManager {
    pub fn new(db: Database, vault: Arc<VaultService>, workspace_id: String) -> Self {
        Self {
            db,
            vault,
            workspace_id,
        }
    }

    pub async fn execute(&self, host_id: &str, command: &str) -> Result<SshExecution> {
        let host = self.db.get_ssh_host(host_id).await?;
        if host.workspace_id != self.workspace_id {
            return Err(VexelynError::Forbidden(
                "SSH host belongs to another workspace".to_owned(),
            ));
        }
        if host.known_hosts.trim().is_empty() {
            return Err(VexelynError::Forbidden(
                "no known_hosts entry configured; refusing to trust an unknown host".to_owned(),
            ));
        }
        let Some(key_ref) = host.key_ref.clone() else {
            return Err(VexelynError::Validation(
                "SSH host has no Vault-backed key".to_owned(),
            ));
        };
        let command = command.trim();
        if command.is_empty()
            || command.len() > 4096
            || command.contains('\n')
            || command.contains('\0')
        {
            return Err(VexelynError::Validation("invalid SSH command".to_owned()));
        }
        if host.allowed_commands.is_empty() {
            return Err(VexelynError::Forbidden(
                "no allowed commands configured for this SSH host".to_owned(),
            ));
        }
        if !command_allowed(&host.allowed_commands, command) {
            return Err(VexelynError::Forbidden(format!(
                "command '{command}' is not in the SSH allow-list"
            )));
        }

        let private_key = {
            let item = VaultItemId::from(key_ref.trim_start_matches("vault://"));
            self.vault.reveal(&item, "ssh", "ssh connector").await?
        };
        let directory = std::env::temp_dir().join(format!("vexelyn-ssh-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&directory)?;
        let key_path = directory.join("id_key");
        {
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&key_path)?;
            file.write_all(private_key.as_bytes())?;
            file.flush()?;
        }
        let known_hosts_path = directory.join("known_hosts");
        std::fs::write(&known_hosts_path, &host.known_hosts)?;

        let started = Instant::now();
        let outcome = tokio::time::timeout(
            Duration::from_secs(45),
            tokio::process::Command::new("ssh")
                .arg("-i")
                .arg(&key_path)
                .args(["-o", "BatchMode=yes"])
                .args(["-o", "StrictHostKeyChecking=yes"])
                .arg("-o")
                .arg(format!("UserKnownHostsFile={}", known_hosts_path.display()))
                .args(["-o", "IdentitiesOnly=yes"])
                .args(["-o", "ConnectTimeout=10"])
                .args(["-o", "ServerAliveInterval=5"])
                .args(["-o", "ServerAliveCountMax=2"])
                .args(["-o", "LogLevel=ERROR"])
                .arg("-p")
                .arg(host.port.to_string())
                .arg(format!("{}@{}", host.username, host.host))
                .arg(command)
                .kill_on_drop(true)
                .output(),
        )
        .await;
        let _ = std::fs::remove_dir_all(&directory);

        let execution = match outcome {
            Ok(Ok(output)) => SshExecution {
                exit_code: output.status.code(),
                duration_ms: started.elapsed().as_millis() as u64,
                success: output.status.success(),
                stdout: tail(&output.stdout),
                stderr: tail(&output.stderr),
            },
            Ok(Err(error)) => {
                let record = SshExecutionRecord {
                    id: uuid::Uuid::now_v7().to_string(),
                    host_id: host.id.clone(),
                    workspace_id: self.workspace_id.clone(),
                    command: command.to_owned(),
                    exit_code: None,
                    duration_ms: started.elapsed().as_millis() as i64,
                    success: false,
                    error: Some(error.to_string()),
                    stdout_tail: String::new(),
                    stderr_tail: String::new(),
                    created_at: Utc::now(),
                };
                let _ = self.db.save_ssh_execution(&record).await;
                return Err(VexelynError::Tool(format!(
                    "cannot start ssh client: {error}"
                )));
            }
            Err(_) => {
                let record = SshExecutionRecord {
                    id: uuid::Uuid::now_v7().to_string(),
                    host_id: host.id.clone(),
                    workspace_id: self.workspace_id.clone(),
                    command: command.to_owned(),
                    exit_code: None,
                    duration_ms: started.elapsed().as_millis() as i64,
                    success: false,
                    error: Some("SSH command timed out".to_owned()),
                    stdout_tail: String::new(),
                    stderr_tail: String::new(),
                    created_at: Utc::now(),
                };
                let _ = self.db.save_ssh_execution(&record).await;
                return Err(VexelynError::Tool("SSH command timed out".to_owned()));
            }
        };
        let record = SshExecutionRecord {
            id: uuid::Uuid::now_v7().to_string(),
            host_id: host.id.clone(),
            workspace_id: self.workspace_id.clone(),
            command: command.to_owned(),
            exit_code: execution.exit_code.map(i64::from),
            duration_ms: execution.duration_ms as i64,
            success: execution.success,
            error: if execution.success {
                None
            } else {
                Some(
                    execution
                        .stderr
                        .lines()
                        .next()
                        .unwrap_or("SSH failed")
                        .to_owned(),
                )
            },
            stdout_tail: execution.stdout.clone(),
            stderr_tail: execution.stderr.clone(),
            created_at: Utc::now(),
        };
        self.db.save_ssh_execution(&record).await?;
        Ok(execution)
    }

    pub async fn executions(&self, host_id: &str) -> Result<Vec<SshExecutionRecord>> {
        self.db.ssh_executions(host_id).await
    }
}

#[allow(dead_code)]
fn host_placeholder(_: &SshHostRecord) {}

#[allow(dead_code)]
fn path_placeholder(_: PathBuf) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allow_list_is_exact_or_prefix() {
        let allowed = vec!["uptime".to_owned(), "journalctl *".to_owned()];
        assert!(command_allowed(&allowed, "uptime"));
        assert!(command_allowed(&allowed, "journalctl -u vexelyn"));
        assert!(!command_allowed(&allowed, "uptime; rm -rf /"));
        assert!(!command_allowed(&allowed, "docker ps"));
        assert!(!command_allowed(&[], "uptime"));
    }
}
