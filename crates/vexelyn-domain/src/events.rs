use crate::ids::{AgentId, EventId, MissionId, TaskId, WorkspaceId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EventLevel {
    Debug,
    #[default]
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventEnvelope {
    pub id: EventId,
    pub sequence: u64,
    pub timestamp: DateTime<Utc>,
    pub workspace_id: WorkspaceId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mission_id: Option<MissionId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<TaskId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub kind: String,
    pub level: EventLevel,
    pub correlation_id: String,
    pub payload: serde_json::Value,
}

impl EventEnvelope {
    pub fn new(
        workspace_id: WorkspaceId,
        kind: impl Into<String>,
        payload: serde_json::Value,
    ) -> Self {
        Self {
            id: EventId::new(),
            sequence: 0,
            timestamp: Utc::now(),
            workspace_id,
            mission_id: None,
            task_id: None,
            agent_id: None,
            kind: kind.into(),
            level: EventLevel::Info,
            correlation_id: uuid::Uuid::now_v7().to_string(),
            payload,
        }
    }

    pub fn with_mission(mut self, mission_id: MissionId) -> Self {
        self.correlation_id = mission_id.to_string();
        self.mission_id = Some(mission_id);
        self
    }

    pub fn with_task(mut self, task_id: TaskId) -> Self {
        self.task_id = Some(task_id);
        self
    }

    pub fn with_agent(mut self, agent_id: AgentId) -> Self {
        self.agent_id = Some(agent_id);
        self
    }

    pub fn with_level(mut self, level: EventLevel) -> Self {
        self.level = level;
        self
    }
}

pub mod kind {
    pub const AGENT_CREATED: &str = "agent.created";
    pub const AGENT_UPDATED: &str = "agent.updated";
    pub const AGENT_STATUS: &str = "agent.status";
    pub const MISSION_CREATED: &str = "mission.created";
    pub const MISSION_PLANNED: &str = "mission.planned";
    pub const MISSION_STARTED: &str = "mission.started";
    pub const MISSION_COMPLETED: &str = "mission.completed";
    pub const MISSION_FAILED: &str = "mission.failed";
    pub const TASK_STATUS: &str = "task.status";
    pub const TOOL_STARTED: &str = "tool.started";
    pub const TOOL_COMPLETED: &str = "tool.completed";
    pub const APPROVAL_REQUESTED: &str = "approval.requested";
    pub const APPROVAL_DECIDED: &str = "approval.decided";
    pub const APPROVAL_EXECUTED: &str = "approval.executed";
    pub const POLICY_DECISION: &str = "policy.decision";
    pub const PROVIDER_STATUS: &str = "provider.status";
    pub const WORKFLOW_STARTED: &str = "workflow.started";
    pub const WORKFLOW_STEP: &str = "workflow.step";
    pub const WORKFLOW_COMPLETED: &str = "workflow.completed";
    pub const SECURITY_ALERT: &str = "security.alert";
    pub const STREAM_DELTA: &str = "stream.delta";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn correlation_follows_mission() {
        let mission = MissionId::new();
        let event = EventEnvelope::new(
            WorkspaceId::new(),
            kind::MISSION_STARTED,
            serde_json::json!({}),
        )
        .with_mission(mission.clone());
        assert_eq!(event.correlation_id, mission.to_string());
    }
}
