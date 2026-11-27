//! SYNTARA plugins. A plugin is a local directory with a manifest and an MCP
//! stdio server. Installation is explicit, checksummed, and never auto-runs.

pub mod manager;
pub mod tools;

pub use manager::{PluginManager, PluginManifest, PluginView};
pub use tools::plugin_tools;
