//! SYNTARA automation: deterministic workflow execution and scheduling.

pub mod catalog;
pub mod scheduler;
pub mod workflow;

pub use catalog::{NodeDescriptor, catalog};
pub use scheduler::Scheduler;
pub use workflow::{WorkflowEngine, WorkflowOutcome};
