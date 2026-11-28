//! SYNTARA domain: business types, contracts and errors.
//!
//! This crate has no I/O and no runtime. Everything here must remain testable
//! without a database, a network or a GUI.

pub mod agent;
pub mod computer;
pub mod config;
pub mod contracts;
pub mod conversation;
pub mod ecosystem;
pub mod error;
pub mod events;
pub mod ids;
pub mod memory;
pub mod mission;
pub mod notification;
pub mod policy;
pub mod provider;
pub mod schedule;
pub mod tool;
pub mod untrusted;
pub mod vault;
pub mod workflow;
pub mod workspace;

pub use error::{Result, SyntaraError};

/// Current product version, injected from the workspace manifest.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Product name, used by the CLI, API and desktop shell.
pub const PRODUCT: &str = "SYNTARA";
/// One-letter-ish mark used by text-only contexts.
pub const MARK: &str = "S";
