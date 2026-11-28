//! Stable contracts between VEXELYN components.

use crate::agent::{Agent, AgentStatus};
use crate::computer::{
    BrowserAction, BrowserObservation, ComputerMode, ComputerSession, FileEntry,
};
use crate::error::Result;
use crate::ids::{AgentId, MissionId, ProviderId, ToolId};
use crate::mission::{Mission, MissionPlan, Task, TaskStatus};
use crate::policy::{ActionRequest, PolicyDecision};
use crate::provider::{
    CompletionRequest, CompletionResponse, CompletionStreamEvent, ModelInfo, ProviderCapabilities,
    ProviderKind,
};
use crate::tool::ToolOutcome;
use async_trait::async_trait;
use futures::stream::BoxStream;

#[async_trait]
pub trait ModelProvider: Send + Sync {
    fn id(&self) -> &ProviderId;
    fn kind(&self) -> ProviderKind;
    fn capabilities(&self) -> ProviderCapabilities;
    async fn list_models(&self) -> Result<Vec<ModelInfo>>;
    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse>;
    async fn stream(
        &self,
        request: CompletionRequest,
    ) -> Result<BoxStream<'static, Result<CompletionStreamEvent>>>;
    async fn health(&self) -> Result<()>;
}

/// A CLI or external agent process. Deliberately distinct from
/// [`ModelProvider`]: it has a binary, a version, an installation and a
/// process lifecycle, not a chat completions endpoint.
#[async_trait]
pub trait AgentDriver: Send + Sync {
    fn name(&self) -> &str;
    async fn detect(&self) -> Result<AgentDriverInfo>;
    async fn run(&self, request: AgentDriverRequest) -> Result<AgentDriverOutcome>;
    async fn cancel(&self, run_id: &str) -> Result<()>;
}

#[derive(Debug, Clone)]
pub struct AgentDriverInfo {
    pub name: String,
    pub available: bool,
    pub version: Option<String>,
    pub authenticated: bool,
    pub path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AgentDriverRequest {
    pub run_id: String,
    pub agent: Agent,
    pub mission_id: Option<MissionId>,
    pub prompt: String,
    pub cwd: Option<String>,
    pub timeout_seconds: u64,
}

#[derive(Debug, Clone)]
pub struct AgentDriverOutcome {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u64,
    pub cancelled: bool,
}

#[async_trait]
pub trait Tool: Send + Sync {
    fn id(&self) -> &ToolId;
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn parameters(&self) -> serde_json::Value;
    fn risk(&self) -> crate::policy::RiskLevel;
    fn idempotent(&self) -> bool;
    /// The server decides whether to call this. Implementations must still
    /// validate their own inputs.
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome>;
}

#[async_trait]
pub trait PolicyEngine: Send + Sync {
    async fn evaluate(&self, action: &ActionRequest) -> Result<PolicyDecision>;
}

#[async_trait]
pub trait ApprovalProvider: Send + Sync {
    async fn request(&self, action: &ActionRequest) -> Result<crate::policy::Approval>;
    async fn decide(
        &self,
        id: &crate::ids::ApprovalId,
        approved: bool,
        note: Option<String>,
    ) -> Result<crate::policy::Approval>;
}

#[async_trait]
pub trait MemoryStore: Send + Sync {
    async fn put(&self, memory: &crate::memory::Memory) -> Result<()>;
    async fn search(
        &self,
        query: &crate::memory::MemoryQuery,
    ) -> Result<Vec<crate::memory::SearchHit>>;
    async fn delete(&self, id: &crate::ids::MemoryId) -> Result<()>;
}

#[async_trait]
pub trait ConnectorDriver: Send + Sync {
    fn id(&self) -> &str;
    fn version(&self) -> &str;
    fn actions(&self) -> Vec<String>;
    async fn invoke(&self, action: &str, input: serde_json::Value) -> Result<serde_json::Value>;
}

#[async_trait]
pub trait SchedulerBackend: Send + Sync {
    async fn schedule(&self, schedule: crate::schedule::Schedule) -> Result<()>;
    async fn cancel(&self, id: &crate::ids::ScheduleId) -> Result<()>;
    async fn next_run(
        &self,
        id: &crate::ids::ScheduleId,
    ) -> Result<Option<chrono::DateTime<chrono::Utc>>>;
}

#[async_trait]
pub trait ComputerDriver: Send + Sync {
    fn mode(&self) -> ComputerMode;
    async fn create_session(&self, agent_id: &AgentId) -> Result<ComputerSession>;
    async fn stop_session(&self, session_id: &crate::ids::ComputerSessionId) -> Result<()>;
    async fn list_files(
        &self,
        session_id: &crate::ids::ComputerSessionId,
        path: &str,
    ) -> Result<Vec<FileEntry>>;
    async fn read_file(
        &self,
        session_id: &crate::ids::ComputerSessionId,
        path: &str,
    ) -> Result<Vec<u8>>;
    async fn write_file(
        &self,
        session_id: &crate::ids::ComputerSessionId,
        path: &str,
        bytes: &[u8],
    ) -> Result<()>;
}

#[async_trait]
pub trait BrowserDriver: Send + Sync {
    async fn open(&self, session_id: &str) -> Result<()>;
    async fn act(&self, session_id: &str, action: BrowserAction) -> Result<BrowserObservation>;
    async fn close(&self, session_id: &str) -> Result<()>;
}

/// Workflow nodes declare their contract and can be executed by the engine.
#[async_trait]
pub trait WorkflowNodeExecutor: Send + Sync {
    fn kind(&self) -> crate::workflow::NodeKind;
    fn validate(&self, config: &serde_json::Value) -> Result<()>;
    async fn execute(
        &self,
        context: &WorkflowContext,
        config: &serde_json::Value,
    ) -> Result<serde_json::Value>;
}

#[derive(Debug, Clone)]
pub struct WorkflowContext {
    pub run_id: crate::ids::WorkflowRunId,
    pub workflow_id: crate::ids::WorkflowId,
    pub workspace_id: crate::ids::WorkspaceId,
    pub input: serde_json::Value,
    pub variables: serde_json::Value,
    pub node_outputs: serde_json::Map<String, serde_json::Value>,
}

/// The orchestrator contract. Implementations may be LLM-driven, rule-driven
/// or hybrid, but must produce a validated task graph.
#[async_trait]
pub trait MissionPlanner: Send + Sync {
    async fn plan(&self, mission: &Mission, agents: &[Agent]) -> Result<MissionPlan>;
    async fn synthesize(
        &self,
        mission: &Mission,
        tasks: &[Task],
        outputs: &[serde_json::Value],
    ) -> Result<String>;
}

#[async_trait]
pub trait RuntimeControl: Send + Sync {
    async fn set_agent_status(&self, agent_id: &AgentId, status: AgentStatus) -> Result<()>;
    async fn set_task_status(&self, task_id: &crate::ids::TaskId, status: TaskStatus)
    -> Result<()>;
}
