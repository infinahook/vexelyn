//! VEXELYN trust boundary: deterministic policy, one-use approvals, an
//! encrypted vault and a tamper-evident audit chain.

pub mod approvals;
pub mod audit;
pub mod policy;
pub mod vault;

pub use approvals::ApprovalService;
pub use audit::AuditService;
pub use policy::PolicyEngineService;
pub use vault::VaultService;
