use crate::ids::{AgentId, ComputerSessionId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ComputerMode {
    /// Local sandbox directory + restricted process environment.
    #[default]
    Local,
    /// Docker or Podman container. Requires an available runtime.
    Container,
    /// A remote host over SSH.
    Remote,
    /// The user's real desktop. Disabled by default and always approval-gated.
    Host,
}

impl ComputerMode {
    pub fn risk(self) -> crate::policy::RiskLevel {
        match self {
            Self::Local => crate::policy::RiskLevel::Write,
            Self::Container => crate::policy::RiskLevel::Execute,
            Self::Remote => crate::policy::RiskLevel::Execute,
            Self::Host => crate::policy::RiskLevel::SystemControl,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    #[default]
    Creating,
    Ready,
    Busy,
    Paused,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerSession {
    pub id: ComputerSessionId,
    pub agent_id: AgentId,
    pub mode: ComputerMode,
    pub status: SessionStatus,
    pub root: String,
    pub display: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped_at: Option<DateTime<Utc>>,
    pub metadata: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<DateTime<Utc>>,
    pub readonly: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BrowserAction {
    Navigate { url: String },
    Back,
    Forward,
    Reload,
    Click { selector: String },
    Type { selector: String, text: String },
    Press { key: String },
    Scroll { x: f64, y: f64 },
    Screenshot,
    Dom { selector: Option<String> },
    Evaluate { expression: String },
    Tabs,
    NewTab { url: Option<String> },
    CloseTab { id: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserObservation {
    pub url: String,
    pub title: String,
    pub text: Option<String>,
    pub screenshot_png_base64: Option<String>,
    pub dom: Option<String>,
    pub tabs: Vec<BrowserTab>,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserTab {
    pub id: String,
    pub url: String,
    pub title: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TerminalInfo {
    pub id: String,
    pub session_id: ComputerSessionId,
    pub shell: String,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub created_at: DateTime<Utc>,
}
