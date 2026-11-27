//! SYNTARA connectors: explicit registry entries and safe HTTP execution.

pub mod manager;
pub mod tools;

pub use manager::{
    ConnectorConfig, ConnectorKind, ConnectorManager, ConnectorResponse, ConnectorView,
};
pub use tools::connector_tools;
