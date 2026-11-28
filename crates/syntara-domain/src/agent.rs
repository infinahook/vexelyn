use crate::ids::{AgentId, WorkspaceId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    #[default]
    Created,
    Configured,
    Idle,
    Ready,
    Running,
    Waiting,
    Paused,
    Failed,
    Cancelling,
    Stopped,
    Archived,
}

impl AgentStatus {
    pub fn can_accept_work(self) -> bool {
        matches!(self, Self::Idle | Self::Ready)
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Failed | Self::Stopped | Self::Archived)
    }

    /// Explicit state machine. A transition that is not listed is rejected.
    pub fn transition(self, next: Self) -> crate::Result<Self> {
        use AgentStatus::*;
        let allowed = match self {
            Created => matches!(next, Configured | Archived | Failed),
            Configured => matches!(next, Idle | Ready | Archived | Failed),
            Idle => matches!(next, Ready | Running | Paused | Archived | Stopped | Failed),
            Ready => matches!(next, Running | Paused | Idle | Archived | Stopped | Failed),
            Running => matches!(
                next,
                Waiting | Paused | Idle | Ready | Failed | Cancelling | Stopped
            ),
            Waiting => matches!(next, Running | Paused | Failed | Cancelling | Stopped),
            Paused => matches!(next, Idle | Ready | Running | Archived | Stopped),
            Failed => matches!(next, Ready | Idle | Archived),
            Cancelling => matches!(next, Stopped | Failed),
            Stopped => matches!(next, Ready | Idle | Archived),
            Archived => false,
        };
        if allowed {
            Ok(next)
        } else {
            Err(crate::SyntaraError::Conflict(format!(
                "invalid agent transition {self:?} -> {next:?}"
            )))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutonomyLevel {
    AskEveryAction,
    #[default]
    Balanced,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelParameters {
    pub temperature: f32,
    pub top_p: f32,
    pub max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
    pub frequency_penalty: f32,
    pub presence_penalty: f32,
}

impl Default for ModelParameters {
    fn default() -> Self {
        Self {
            temperature: 0.3,
            top_p: 1.0,
            max_tokens: 4096,
            reasoning_effort: None,
            frequency_penalty: 0.0,
            presence_penalty: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentLimits {
    pub max_steps: u32,
    pub max_tool_calls: u32,
    pub max_tokens: u64,
    pub max_cost_usd: f64,
    pub timeout_seconds: u64,
    pub autonomy: AutonomyLevel,
}

impl Default for AgentLimits {
    fn default() -> Self {
        Self {
            max_steps: 24,
            max_tool_calls: 40,
            max_tokens: 200_000,
            max_cost_usd: 2.0,
            timeout_seconds: 900,
            autonomy: AutonomyLevel::Balanced,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AgentStats {
    pub missions_run: u64,
    pub tasks_completed: u64,
    pub tasks_failed: u64,
    pub tokens_input: u64,
    pub tokens_output: u64,
    pub estimated_cost_usd: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_active_at: Option<DateTime<Utc>>,
}

/// A persistent agent definition. Runtime state is derived from executions and
/// is never trusted as the sole source of truth after a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ModelSelectionMode {
    #[default]
    Inherit,
    Fixed,
    Automatic,
    Quality,
    Speed,
    Economy,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelReference {
    pub provider_id: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelProfile {
    pub id: String,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub mode: ModelSelectionMode,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub fallback_models: Vec<ModelReference>,
    pub required_capabilities: Vec<String>,
    pub min_context: u64,
    pub prefer_local: bool,
    pub parameters: Option<ModelParameters>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: AgentId,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub description: String,
    pub avatar: String,
    pub version: u32,
    pub role: String,
    pub personality: String,
    pub instructions: String,
    pub goals: Vec<String>,
    pub skills: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default)]
    pub model_mode: ModelSelectionMode,
    #[serde(default)]
    pub fallback_models: Vec<ModelReference>,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_profile_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ecosystem_extension_id: Option<String>,
    #[serde(default)]
    pub parameters_explicit: bool,
    #[serde(default)]
    pub parameter_overrides: Vec<String>,
    pub parameters: ModelParameters,
    pub tools: Vec<String>,
    pub connectors: Vec<String>,
    pub permissions: Vec<String>,
    pub memory_scopes: Vec<String>,
    pub limits: AgentLimits,
    pub status: AgentStatus,
    #[serde(default)]
    pub builtin: bool,
    pub stats: AgentStats,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<DateTime<Utc>>,
}

impl Agent {
    pub fn new(workspace_id: WorkspaceId, name: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: AgentId::new(),
            workspace_id,
            name: name.into(),
            description: String::new(),
            avatar: "S".to_owned(),
            version: 1,
            role: "assistant".to_owned(),
            personality: String::new(),
            instructions: String::new(),
            goals: Vec::new(),
            skills: Vec::new(),
            provider_id: None,
            model: None,
            model_mode: ModelSelectionMode::Inherit,
            fallback_models: Vec::new(),
            required_capabilities: Vec::new(),
            model_profile_id: None,
            ecosystem_extension_id: None,
            parameters_explicit: false,
            parameter_overrides: Vec::new(),
            parameters: ModelParameters::default(),
            tools: Vec::new(),
            connectors: Vec::new(),
            permissions: Vec::new(),
            memory_scopes: vec!["agent".to_owned()],
            limits: AgentLimits::default(),
            status: AgentStatus::Created,
            builtin: false,
            stats: AgentStats::default(),
            created_at: now,
            updated_at: now,
            archived_at: None,
        }
    }

    pub fn validate(&self) -> crate::Result<()> {
        if self.name.trim().is_empty() || self.name.len() > 120 {
            return Err(crate::SyntaraError::Validation(
                "agent name must be between 1 and 120 characters".to_owned(),
            ));
        }
        if self.instructions.len() > 100_000 {
            return Err(crate::SyntaraError::Validation(
                "agent instructions exceed 100k characters".to_owned(),
            ));
        }
        if !(0.0..=2.0).contains(&self.parameters.temperature) {
            return Err(crate::SyntaraError::Validation(
                "temperature must be between 0 and 2".to_owned(),
            ));
        }
        if self.limits.max_steps == 0 || self.limits.max_steps > 500 {
            return Err(crate::SyntaraError::Validation(
                "max_steps must be between 1 and 500".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn activate(&mut self) -> crate::Result<()> {
        self.validate()?;
        let next = match self.status {
            AgentStatus::Created | AgentStatus::Configured => AgentStatus::Ready,
            AgentStatus::Failed | AgentStatus::Stopped => AgentStatus::Ready,
            AgentStatus::Paused => AgentStatus::Idle,
            other => other,
        };
        self.status = self.status.transition(next)?;
        self.updated_at = Utc::now();
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentTeam {
    pub id: crate::ids::TeamId,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub description: String,
    pub orchestrator_id: AgentId,
    pub member_ids: Vec<AgentId>,
    pub rules: String,
    pub shared_memory: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_state_machine_rejects_archived_restart() {
        assert!(
            AgentStatus::Archived
                .transition(AgentStatus::Running)
                .is_err()
        );
    }

    #[test]
    fn agent_requires_a_name() {
        let mut agent = Agent::new(WorkspaceId::new(), "  ");
        assert!(agent.validate().is_err());
        agent.name = "Researcher".to_owned();
        assert!(agent.validate().is_ok());
    }
}
