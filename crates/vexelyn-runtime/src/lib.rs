//! VEXELYN runtime: model providers, tools, agent turns and mission execution.

pub mod agent;
pub mod capability;
pub mod cognitive;
pub mod context;
pub mod mission;
pub mod provider;
pub mod tools;

pub use agent::{AgentRunOutcome, AgentRuntime};
pub use mission::{MissionExecutor, MissionStart};
pub use provider::{AnthropicProvider, ModelRouter, OpenAiCompatibleProvider, ProviderRegistry};
pub use tools::{NativeToolConfig, ToolExecutor, ToolRegistry};
