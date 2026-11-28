//! VEXELYN MCP client. External tools are untrusted capabilities: they are
//! discovered explicitly and every call passes through the policy engine.

pub mod client;
pub mod manager;
pub mod tool;
pub mod tools;

pub use client::{McpClient, McpServerConfig, McpTool, McpTransport};
pub use manager::{McpManager, McpServerView};
pub use tools::mcp_tools;
