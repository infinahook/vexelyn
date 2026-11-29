use crate::ids::{WorkflowId, WorkflowRunId, WorkspaceId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowStatus {
    #[default]
    Draft,
    Active,
    Disabled,
    Archived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    #[default]
    ManualTrigger,
    ScheduleTrigger,
    CronTrigger,
    WebhookTrigger,
    EventTrigger,
    FileTrigger,
    AiAgent,
    Llm,
    AgentTeam,
    AiRouter,
    Embedding,
    Classification,
    Extraction,
    Summarize,
    If,
    Switch,
    Merge,
    Loop,
    Iterator,
    Filter,
    Wait,
    Delay,
    Retry,
    ErrorHandler,
    Json,
    Transform,
    Set,
    Map,
    Database,
    ReadFile,
    WriteFile,
    Search,
    HttpRequest,
    /// Run one program with arguments on the server (policy-checked and
    /// approval-gated through the ToolExecutor, exactly like `shell.exec`).
    ShellCommand,
    Gmail,
    Calendar,
    Github,
    Slack,
    Discord,
    Notion,
    Webhook,
    Mcp,
    Approval,
    PermissionCheck,
    SecretReference,
    AuditEvent,
}

impl NodeKind {
    pub fn is_trigger(self) -> bool {
        matches!(
            self,
            Self::ManualTrigger
                | Self::ScheduleTrigger
                | Self::CronTrigger
                | Self::WebhookTrigger
                | Self::EventTrigger
                | Self::FileTrigger
        )
    }

    pub fn category(self) -> &'static str {
        use NodeKind::*;
        match self {
            ManualTrigger | ScheduleTrigger | CronTrigger | WebhookTrigger | EventTrigger
            | FileTrigger => "trigger",
            AiAgent | Llm | AgentTeam | AiRouter | Embedding | Classification | Extraction
            | Summarize => "ai",
            If | Switch | Merge | Loop | Iterator | Filter | Wait | Delay | Retry
            | ErrorHandler => "logic",
            Json | Transform | Set | Map | Database | ReadFile | WriteFile | Search
            | HttpRequest | ShellCommand => "data",
            Gmail | Calendar | Github | Slack | Discord | Notion | Webhook | Mcp => "app",
            Approval | PermissionCheck | SecretReference | AuditEvent => "security",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowNode {
    pub id: String,
    pub kind: NodeKind,
    pub name: String,
    #[serde(default)]
    pub config: serde_json::Value,
    #[serde(default)]
    pub position: Position,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default = "default_retries")]
    pub retries: u32,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u64,
}

fn default_retries() -> u32 {
    1
}

fn default_timeout() -> u64 {
    300
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowEdge {
    pub id: String,
    pub source: String,
    pub source_port: String,
    pub target: String,
    pub target_port: String,
    #[serde(default)]
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workflow {
    pub id: WorkflowId,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub description: String,
    pub version: u32,
    pub status: WorkflowStatus,
    pub nodes: Vec<WorkflowNode>,
    pub edges: Vec<WorkflowEdge>,
    pub variables: serde_json::Value,
    pub permissions: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Workflow {
    pub fn validate(&self) -> crate::Result<()> {
        if self.name.trim().is_empty() {
            return Err(crate::VexelynError::Validation(
                "workflow name is required".to_owned(),
            ));
        }
        if self.nodes.is_empty() {
            return Err(crate::VexelynError::Validation(
                "workflow must contain at least one node".to_owned(),
            ));
        }
        validate_graph(&self.nodes, &self.edges)
    }
}

pub fn validate_graph(nodes: &[WorkflowNode], edges: &[WorkflowEdge]) -> crate::Result<()> {
    use std::collections::{HashMap, HashSet, VecDeque};
    if nodes.is_empty() {
        return Err(crate::VexelynError::Validation(
            "workflow has no nodes".to_owned(),
        ));
    }
    let mut ids = HashSet::new();
    for node in nodes {
        if node.id.trim().is_empty() {
            return Err(crate::VexelynError::Validation(
                "node id cannot be empty".to_owned(),
            ));
        }
        if !ids.insert(node.id.as_str()) {
            return Err(crate::VexelynError::Validation(format!(
                "duplicate node id {}",
                node.id
            )));
        }
    }
    let mut indegree: HashMap<&str, usize> = nodes.iter().map(|n| (n.id.as_str(), 0)).collect();
    let mut outgoing: HashMap<&str, Vec<&str>> = HashMap::new();
    for edge in edges {
        if !ids.contains(edge.source.as_str()) || !ids.contains(edge.target.as_str()) {
            return Err(crate::VexelynError::Validation(format!(
                "edge {} references an unknown node",
                edge.id
            )));
        }
        *indegree.get_mut(edge.target.as_str()).expect("node exists") += 1;
        outgoing
            .entry(edge.source.as_str())
            .or_default()
            .push(edge.target.as_str());
    }
    if !nodes.iter().any(|n| n.kind.is_trigger()) {
        return Err(crate::VexelynError::Validation(
            "workflow requires at least one trigger node".to_owned(),
        ));
    }
    let mut queue: VecDeque<&str> = indegree
        .iter()
        .filter(|(_, degree)| **degree == 0)
        .map(|(id, _)| *id)
        .collect();
    let mut visited = 0usize;
    while let Some(id) = queue.pop_front() {
        visited += 1;
        if let Some(next) = outgoing.get(id) {
            for target in next {
                let degree = indegree.get_mut(target).expect("node exists");
                *degree -= 1;
                if *degree == 0 {
                    queue.push_back(target);
                }
            }
        }
    }
    if visited != nodes.len() {
        return Err(crate::VexelynError::Validation(
            "workflow graph contains a cycle".to_owned(),
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum WorkflowRunStatus {
    #[default]
    Pending,
    Running,
    WaitingApproval,
    Completed,
    Failed,
    Cancelled,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowRun {
    pub id: WorkflowRunId,
    pub workflow_id: WorkflowId,
    pub workspace_id: WorkspaceId,
    pub status: WorkflowRunStatus,
    pub trigger: String,
    pub input: serde_json::Value,
    pub output: Option<serde_json::Value>,
    #[serde(default)]
    pub state: serde_json::Value,
    pub error: Option<String>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    #[default]
    Pending,
    Running,
    WaitingApproval,
    Completed,
    Failed,
    Skipped,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowStep {
    pub id: String,
    pub run_id: WorkflowRunId,
    pub node_id: String,
    pub node_name: String,
    pub status: StepStatus,
    pub input: serde_json::Value,
    pub output: Option<serde_json::Value>,
    pub error: Option<String>,
    pub attempt: u32,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub duration_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, kind: NodeKind) -> WorkflowNode {
        WorkflowNode {
            id: id.to_owned(),
            kind,
            name: id.to_owned(),
            config: serde_json::Value::Null,
            position: Position::default(),
            disabled: false,
            retries: 1,
            timeout_seconds: 60,
        }
    }

    fn edge(source: &str, target: &str) -> WorkflowEdge {
        WorkflowEdge {
            id: format!("{source}-{target}"),
            source: source.to_owned(),
            source_port: "main".to_owned(),
            target: target.to_owned(),
            target_port: "main".to_owned(),
            condition: None,
        }
    }

    #[test]
    fn graph_without_trigger_is_invalid() {
        let nodes = vec![node("a", NodeKind::Llm)];
        assert!(validate_graph(&nodes, &[]).is_err());
    }

    #[test]
    fn graph_cycle_is_rejected() {
        let nodes = vec![
            node("t", NodeKind::ManualTrigger),
            node("a", NodeKind::Llm),
            node("b", NodeKind::Llm),
        ];
        let edges = vec![edge("t", "a"), edge("a", "b"), edge("b", "a")];
        assert!(validate_graph(&nodes, &edges).is_err());
    }
}
