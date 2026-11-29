//! VEXELYN plugins. A plugin is a local directory with a manifest and an MCP
//! stdio server. Installation is explicit, checksummed, and never auto-runs.

pub mod manager;
pub mod marketplace;
pub mod tools;

pub use manager::{PluginManager, PluginManifest, PluginView, digest_directory};
pub use marketplace::{MarketplaceEntry, MarketplaceManager, package_directory};
pub use tools::plugin_tools;
