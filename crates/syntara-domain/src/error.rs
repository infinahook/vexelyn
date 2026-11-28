use serde::{Deserialize, Serialize};
use std::fmt;

/// Every fallible VEXELYN operation returns this error type.
#[derive(Debug, thiserror::Error)]
pub enum SyntaraError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("conflict: {0}")]
    Conflict(String),
    #[error("unauthorized: {0}")]
    Unauthorized(String),
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("policy denied the action: {0}")]
    PolicyDenied(String),
    #[error("approval required: {0}")]
    ApprovalRequired(String),
    #[error("approval is invalid or expired: {0}")]
    ApprovalInvalid(String),
    #[error("provider error: {0}")]
    Provider(String),
    #[error("tool error: {0}")]
    Tool(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("operation timed out: {0}")]
    Timeout(String),
    #[error("operation cancelled")]
    Cancelled,
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("internal error: {0}")]
    Internal(String),
}

impl SyntaraError {
    /// Stable machine-readable code returned by the HTTP API.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotFound(_) => "not_found",
            Self::Validation(_) => "validation_error",
            Self::Conflict(_) => "conflict",
            Self::Unauthorized(_) => "unauthorized",
            Self::Forbidden(_) => "forbidden",
            Self::PolicyDenied(_) => "policy_denied",
            Self::ApprovalRequired(_) => "approval_required",
            Self::ApprovalInvalid(_) => "approval_invalid",
            Self::Provider(_) => "provider_error",
            Self::Tool(_) => "tool_error",
            Self::Storage(_) => "storage_error",
            Self::Timeout(_) => "timeout",
            Self::Cancelled => "cancelled",
            Self::Unsupported(_) => "unsupported",
            Self::Internal(_) => "internal_error",
        }
    }

    pub fn status_code(&self) -> u16 {
        match self {
            Self::NotFound(_) => 404,
            Self::Validation(_) => 422,
            Self::Conflict(_) => 409,
            Self::Unauthorized(_) => 401,
            Self::Forbidden(_) => 403,
            Self::PolicyDenied(_) => 403,
            Self::ApprovalRequired(_) => 202,
            Self::ApprovalInvalid(_) => 409,
            Self::Provider(_) | Self::Tool(_) => 502,
            Self::Storage(_) | Self::Internal(_) => 500,
            Self::Timeout(_) => 504,
            Self::Cancelled => 499,
            Self::Unsupported(_) => 501,
        }
    }
}

impl From<serde_json::Error> for SyntaraError {
    fn from(value: serde_json::Error) -> Self {
        Self::Validation(value.to_string())
    }
}

impl From<std::io::Error> for SyntaraError {
    fn from(value: std::io::Error) -> Self {
        Self::Internal(value.to_string())
    }
}

pub type Result<T> = std::result::Result<T, SyntaraError>;

/// Serializable API error body.
#[derive(Debug, Serialize, Deserialize)]
pub struct ErrorBody {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
    pub request_id: String,
}

impl fmt::Display for ErrorBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}
