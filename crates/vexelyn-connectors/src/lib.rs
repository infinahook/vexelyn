//! VEXELYN connectors: explicit registry entries and safe HTTP execution.

pub mod manager;
pub mod tools;
pub mod websocket;

pub use manager::{
    ConnectorConfig, ConnectorKind, ConnectorManager, ConnectorResponse, ConnectorView,
};
pub use tools::connector_tools;
pub use websocket::{WebSocketManager, WsConnectRequest, WsSessionView};
