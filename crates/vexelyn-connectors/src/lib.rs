//! VEXELYN connectors: explicit registry entries and safe HTTP execution.

pub mod manager;
pub mod ssh;
pub mod tools;
pub mod websocket;

pub use manager::{
    ConnectorConfig, ConnectorKind, ConnectorManager, ConnectorResponse, ConnectorView,
};
pub use ssh::{SshManager, command_allowed};
pub use tools::connector_tools;
pub use websocket::{WebSocketManager, WsConnectRequest, WsSessionView};
