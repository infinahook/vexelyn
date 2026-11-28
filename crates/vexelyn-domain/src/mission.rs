use crate::ids::{AgentId, MissionId, TaskId, WorkspaceId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MissionMode {
    Fast,
    #[default]
    Balanced,
    Deep,
    Research,
    Precision,
    Economical,
    Custom,
}

impl MissionMode {
    pub fn max_parallel_tasks(self) -> usize {
        match self {
            Self::Fast => 4,
            Self::Balanced => 4,
            Self::Deep => 3,
            Self::Research => 5,
            Self::Precision => 2,
            Self::Economical => 2,
            Self::Custom => 4,
        }
    }

    pub fn requires_cross_check(self) -> bool {
        matches!(self, Self::Deep | Self::Research | Self::Precision)
    }

    pub fn planning_temperature(self) -> f32 {
        match self {
            Self::Fast => 0.1,
            Self::Balanced => 0.2,
            Self::Deep => 0.35,
            Self::Research => 0.3,
            Self::Precision => 0.0,
            Self::Economical => 0.1,
            Self::Custom => 0.2,
        }
    }

    /// A short, explicit instruction injected into the planner prompt so the
    /// mode changes behaviour rather than being a label.
    pub fn planner_directive(self) -> &'static str {
        match self {
            Self::Fast => {
                "Minimize steps and latency. Prefer one capable agent and no cross-check."
            }
            Self::Balanced => {
                "Balance quality and cost. Use parallel independent tasks when useful."
            }
            Self::Deep => {
                "Decompose deeply, verify each major claim, and allocate a reviewer task."
            }
            Self::Research => {
                "Prefer multiple sources, record provenance, and produce a cited synthesis."
            }
            Self::Precision => {
                "Prefer deterministic steps, explicit checks, and a verification task."
            }
            Self::Economical => {
                "Minimize token use. Avoid redundant tasks and prefer cheap models."
            }
            Self::Custom => "Follow the mission's custom budget and strategy fields exactly.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MissionStatus {
    #[default]
    Planning,
    Ready,
    Running,
    WaitingApproval,
    Paused,
    Completed,
    Failed,
    Cancelled,
    Archived,
}

impl MissionStatus {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::Archived
        )
    }

    pub fn can_start(self) -> bool {
        matches!(self, Self::Planning | Self::Ready | Self::Paused)
    }

    pub fn transition(self, next: Self) -> crate::Result<Self> {
        use MissionStatus::*;
        let allowed = match self {
            Planning => matches!(next, Ready | Failed | Cancelled),
            Ready => matches!(next, Running | Paused | Cancelled),
            Running => matches!(
                next,
                WaitingApproval | Paused | Completed | Failed | Cancelled
            ),
            WaitingApproval => matches!(next, Running | Paused | Failed | Cancelled),
            Paused => matches!(next, Ready | Running | Cancelled),
            Completed | Failed | Cancelled => matches!(next, Archived),
            Archived => false,
        };
        if allowed {
            Ok(next)
        } else {
            Err(crate::VexelynError::Conflict(format!(
                "invalid mission transition {self:?} -> {next:?}"
            )))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskPriority {
    Low,
    #[default]
    Normal,
    High,
    Critical,
}

impl TaskPriority {
    pub fn weight(self) -> i64 {
        match self {
            Self::Low => 0,
            Self::Normal => 10,
            Self::High => 20,
            Self::Critical => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    #[default]
    Pending,
    Ready,
    Running,
    WaitingApproval,
    Completed,
    Failed,
    Cancelled,
    Blocked,
    Skipped,
    Uncertain,
}

impl TaskStatus {
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::Skipped | Self::Uncertain
        )
    }

    pub fn is_running(self) -> bool {
        matches!(self, Self::Running | Self::WaitingApproval)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub mission_id: MissionId,
    pub workspace_id: WorkspaceId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<TaskId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_id: Option<AgentId>,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub budget_used_usd: f64,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub dependencies: Vec<TaskId>,
    pub inputs: serde_json::Value,
    pub expected_output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<serde_json::Value>,
    pub attempts: u32,
    pub max_attempts: u32,
    pub idempotent: bool,
    pub timeout_seconds: u64,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Task {
    pub fn is_ready(&self, completed: &[TaskId]) -> bool {
        self.status == TaskStatus::Pending
            && self
                .dependencies
                .iter()
                .all(|dep| completed.iter().any(|done| done == dep))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionPlan {
    pub tasks: Vec<Task>,
    pub rationale: String,
    pub estimated_tokens: u64,
    pub estimated_cost_usd: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationState {
    Verified,
    Unverified,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskVerification {
    pub task_id: TaskId,
    pub state: VerificationState,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissionReport {
    pub summary: String,
    pub outputs: Vec<TaskReport>,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub verification: Vec<TaskVerification>,
    pub usage: crate::provider::Usage,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskReport {
    pub task_id: TaskId,
    pub title: String,
    pub status: TaskStatus,
    pub output: Option<serde_json::Value>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mission {
    pub id: MissionId,
    pub workspace_id: WorkspaceId,
    pub title: String,
    pub objective: String,
    pub mode: MissionMode,
    pub status: MissionStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orchestrator_agent_id: Option<AgentId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<MissionPlan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report: Option<MissionReport>,
    pub budget_usd: f64,
    pub max_parallel: usize,
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<DateTime<Utc>>,
}

impl Mission {
    pub fn new(
        workspace_id: WorkspaceId,
        title: impl Into<String>,
        objective: impl Into<String>,
        mode: MissionMode,
    ) -> Self {
        let now = Utc::now();
        Self {
            id: MissionId::new(),
            workspace_id,
            title: title.into(),
            objective: objective.into(),
            mode,
            status: MissionStatus::Planning,
            orchestrator_agent_id: None,
            plan: None,
            report: None,
            budget_usd: 5.0,
            max_parallel: mode.max_parallel_tasks(),
            metadata: serde_json::Value::Null,
            created_at: now,
            started_at: None,
            completed_at: None,
        }
    }

    pub fn validate(&self) -> crate::Result<()> {
        if self.objective.trim().is_empty() {
            return Err(crate::VexelynError::Validation(
                "mission objective is required".to_owned(),
            ));
        }
        if self.max_parallel == 0 || self.max_parallel > 32 {
            return Err(crate::VexelynError::Validation(
                "max_parallel must be between 1 and 32".to_owned(),
            ));
        }
        if self.budget_usd < 0.0 {
            return Err(crate::VexelynError::Validation(
                "budget cannot be negative".to_owned(),
            ));
        }
        Ok(())
    }
}

/// Validate a task graph: unique ids, known dependencies, no cycles.
pub fn validate_task_graph(tasks: &[Task]) -> crate::Result<()> {
    use std::collections::{HashMap, HashSet, VecDeque};
    if tasks.is_empty() {
        return Err(crate::VexelynError::Validation(
            "a mission plan must contain at least one task".to_owned(),
        ));
    }
    let mut by_id = HashMap::new();
    for task in tasks {
        if by_id.insert(task.id.clone(), task).is_some() {
            return Err(crate::VexelynError::Validation(
                "duplicate task id in plan".to_owned(),
            ));
        }
    }
    for task in tasks {
        for dep in &task.dependencies {
            if !by_id.contains_key(dep) {
                return Err(crate::VexelynError::Validation(format!(
                    "task {} depends on unknown task {}",
                    task.id, dep
                )));
            }
            if dep == &task.id {
                return Err(crate::VexelynError::Validation(
                    "task cannot depend on itself".to_owned(),
                ));
            }
        }
    }
    let mut indegree: HashMap<&TaskId, usize> = tasks
        .iter()
        .map(|task| (&task.id, task.dependencies.len()))
        .collect();
    let mut queue: VecDeque<&TaskId> = indegree
        .iter()
        .filter(|(_, degree)| **degree == 0)
        .map(|(id, _)| *id)
        .collect();
    let mut visited = HashSet::new();
    while let Some(id) = queue.pop_front() {
        visited.insert(id.clone());
        for task in tasks.iter().filter(|task| task.dependencies.contains(id)) {
            let degree = indegree.get_mut(&task.id).expect("indegree exists");
            *degree -= 1;
            if *degree == 0 {
                queue.push_back(&task.id);
            }
        }
    }
    if visited.len() != tasks.len() {
        return Err(crate::VexelynError::Validation(
            "task graph contains a cycle".to_owned(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(name: &str, deps: Vec<TaskId>) -> Task {
        Task {
            id: TaskId::new(),
            mission_id: MissionId::new(),
            workspace_id: WorkspaceId::new(),
            parent_id: None,
            agent_id: None,
            title: name.to_owned(),
            description: String::new(),
            required_capabilities: Vec::new(),
            model: None,
            permissions: Vec::new(),
            budget_used_usd: 0.0,
            status: TaskStatus::Pending,
            priority: TaskPriority::Normal,
            dependencies: deps,
            inputs: serde_json::Value::Null,
            expected_output: String::new(),
            output: None,
            attempts: 0,
            max_attempts: 2,
            idempotent: true,
            timeout_seconds: 300,
            created_at: Utc::now(),
            started_at: None,
            completed_at: None,
            error: None,
        }
    }

    #[test]
    fn detects_cycles() {
        let a = task("a", vec![]);
        let b = task("b", vec![a.id.clone()]);
        let mut a = a;
        a.dependencies = vec![b.id.clone()];
        assert!(validate_task_graph(&[a, b]).is_err());
    }

    #[test]
    fn accepts_dag() {
        let a = task("a", vec![]);
        let b = task("b", vec![a.id.clone()]);
        assert!(validate_task_graph(&[a, b]).is_ok());
    }
}
