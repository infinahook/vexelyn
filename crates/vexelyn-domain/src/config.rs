use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 8787;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub public_url: Option<String>,
    #[serde(default)]
    pub cors_origins: Vec<String>,
    #[serde(default = "default_request_limit")]
    pub max_request_body_mb: usize,
}

fn default_request_limit() -> usize {
    32
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: DEFAULT_PORT,
            public_url: None,
            cors_origins: Vec::new(),
            max_request_body_mb: default_request_limit(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageConfig {
    pub data_dir: PathBuf,
    pub database_path: PathBuf,
    pub backups_dir: PathBuf,
    pub max_backups: u32,
    #[serde(default = "default_backup_interval_hours")]
    pub backup_interval_hours: u64,
}

fn default_backup_interval_hours() -> u64 {
    24
}

impl Default for StorageConfig {
    fn default() -> Self {
        let data = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("vexelyn");
        Self {
            database_path: data.join("vexelyn.db"),
            backups_dir: data.join("backups"),
            data_dir: data,
            max_backups: 10,
            backup_interval_hours: 24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalMode {
    /// Every write, execute and external effect asks.
    Strict,
    /// Reads and drafts are automatic; risky actions ask.
    #[default]
    Balanced,
    /// Only high-risk actions ask; every action remains policy-checked and audited.
    Autonomous,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub approval_mode: ApprovalMode,
    pub require_auth: bool,
    pub session_ttl_hours: u64,
    pub allowed_file_roots: Vec<PathBuf>,
    pub host_computer_enabled: bool,
    pub allow_private_http: bool,
    pub vault_auto_lock_minutes: u64,
    pub max_prompt_injection_chars: usize,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            approval_mode: ApprovalMode::Balanced,
            require_auth: true,
            session_ttl_hours: 72,
            allowed_file_roots: vec![dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))],
            host_computer_enabled: false,
            allow_private_http: false,
            vault_auto_lock_minutes: 15,
            max_prompt_injection_chars: 200_000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerConfig {
    pub default_mode: crate::computer::ComputerMode,
    pub browser_path: Option<PathBuf>,
    pub browser_headless: bool,
    pub terminal_shell: Option<String>,
    pub session_root: PathBuf,
    pub max_sessions: u32,
    #[serde(default)]
    pub remote_host: Option<String>,
    #[serde(default)]
    pub remote_user: Option<String>,
    #[serde(default = "default_remote_port")]
    pub remote_port: u16,
}

fn default_remote_port() -> u16 {
    22
}

impl Default for ComputerConfig {
    fn default() -> Self {
        let data = StorageConfig::default().data_dir;
        Self {
            default_mode: crate::computer::ComputerMode::Local,
            browser_path: None,
            browser_headless: true,
            terminal_shell: None,
            session_root: data.join("sessions"),
            max_sessions: 8,
            remote_host: None,
            remote_user: None,
            remote_port: 22,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    pub theme: Theme,
    pub language: String,
    pub open_browser: bool,
    pub reduced_motion: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            language: "fr".to_owned(),
            open_browser: true,
            reduced_motion: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetryConfig {
    pub log_level: String,
    pub json_logs: bool,
    pub retention_days: u32,
    pub expose_prometheus: bool,
}

impl Default for TelemetryConfig {
    fn default() -> Self {
        Self {
            log_level: "info".to_owned(),
            json_logs: false,
            retention_days: 30,
            expose_prometheus: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebConfig {
    #[serde(default)]
    pub searxng_url: Option<String>,
    #[serde(default = "default_web_results")]
    pub max_results: u8,
    #[serde(default = "default_web_cache")]
    pub cache_ttl_seconds: u64,
}

fn default_web_results() -> u8 {
    10
}
fn default_web_cache() -> u64 {
    300
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            searxng_url: None,
            max_results: default_web_results(),
            cache_ttl_seconds: default_web_cache(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppConfig {
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub security: SecurityConfig,
    #[serde(default)]
    pub computer: ComputerConfig,
    #[serde(default)]
    pub ui: UiConfig,
    #[serde(default)]
    pub telemetry: TelemetryConfig,
    #[serde(default)]
    pub web: WebConfig,
    #[serde(default)]
    pub terminal: TerminalConfig,
}

/// Terminal command center settings. Additive with defaults so existing
/// configuration files keep working unchanged.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TerminalConfig {
    /// Maximum concurrent PTY sessions kept alive by the server.
    #[serde(default = "default_terminal_sessions")]
    pub max_sessions: u32,
    /// Replay buffer size per session, in KiB.
    #[serde(default = "default_terminal_replay_kib")]
    pub replay_kib: u32,
    /// Shell used when a session does not request one. `None` uses $SHELL,
    /// then /bin/bash.
    #[serde(default)]
    pub shell: Option<String>,
    /// Default working directory. `None` uses the first allowed file root.
    #[serde(default)]
    pub default_cwd: Option<PathBuf>,
    /// Persist command history and replay buffers. Never stores environment.
    #[serde(default = "default_true")]
    pub persist_history: bool,
}

fn default_terminal_sessions() -> u32 {
    8
}
fn default_terminal_replay_kib() -> u32 {
    256
}
fn default_true() -> bool {
    true
}

impl Default for TerminalConfig {
    fn default() -> Self {
        Self {
            max_sessions: default_terminal_sessions(),
            replay_kib: default_terminal_replay_kib(),
            shell: None,
            default_cwd: None,
            persist_history: true,
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("vexelyn")
    }

    pub fn default_config_path() -> PathBuf {
        Self::config_dir().join("config.toml")
    }

    pub fn load(path: Option<&Path>) -> crate::Result<Self> {
        let path = path
            .map(Path::to_path_buf)
            .unwrap_or_else(Self::default_config_path);
        let mut config: Self = if path.exists() {
            let raw = std::fs::read_to_string(&path)?;
            toml::from_str(&raw).map_err(|error| {
                crate::VexelynError::Validation(format!(
                    "invalid config {}: {error}",
                    path.display()
                ))
            })?
        } else {
            Self::default()
        };
        config.apply_env();
        Ok(config)
    }

    pub fn apply_env(&mut self) {
        if let Ok(value) = std::env::var("VEXELYN_DATA_DIR") {
            let dir = PathBuf::from(value);
            self.storage.data_dir = dir.clone();
            self.storage.database_path = dir.join("vexelyn.db");
            self.storage.backups_dir = dir.join("backups");
            self.computer.session_root = dir.join("sessions");
        }
        if let Ok(value) = std::env::var("VEXELYN_BIND") {
            self.server.host = value;
        }
        if let Ok(value) = std::env::var("VEXELYN_PORT") {
            if let Ok(port) = value.parse() {
                self.server.port = port;
            }
        }
        if let Ok(value) = std::env::var("VEXELYN_LOG") {
            self.telemetry.log_level = value;
        }
        if let Ok(value) = std::env::var("VEXELYN_APPROVAL_MODE") {
            self.security.approval_mode = match value.as_str() {
                "strict" => ApprovalMode::Strict,
                "autonomous" => ApprovalMode::Autonomous,
                _ => ApprovalMode::Balanced,
            };
        }
    }

    pub fn ensure_directories(&self) -> crate::Result<()> {
        for dir in [
            &self.storage.data_dir,
            &self.storage.backups_dir,
            &self.computer.session_root,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        if let Some(parent) = self.storage.database_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Ok(())
    }

    pub fn validate(&self) -> crate::Result<()> {
        if self.server.port == 0 {
            return Err(crate::VexelynError::Validation(
                "server port cannot be zero".to_owned(),
            ));
        }
        if self.server.host != "127.0.0.1" && self.server.host != "localhost" {
            // Binding a public interface is allowed, but the caller must have
            // explicitly configured auth; never silently expose the Studio.
            if !self.security.require_auth {
                return Err(crate::VexelynError::Validation(
                    "non-loopback binding requires authentication".to_owned(),
                ));
            }
        }
        if self.storage.database_path.as_os_str().is_empty() {
            return Err(crate::VexelynError::Validation(
                "database path is required".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn bind_address(&self) -> String {
        format!("{}:{}", self.server.host, self.server.port)
    }

    pub fn base_url(&self) -> String {
        format!("http://{}", self.bind_address())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_loopback_and_auth() {
        let config = AppConfig::default();
        assert_eq!(config.server.host, "127.0.0.1");
        assert!(config.security.require_auth);
        assert!(!config.security.host_computer_enabled);
        assert!(config.validate().is_ok());
    }
}
