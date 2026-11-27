use crate::ids::NotificationId;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NotificationCategory {
    #[default]
    System,
    Mission,
    Approval,
    Security,
    Schedule,
    Resource,
    Budget,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NotificationLevel {
    #[default]
    Info,
    Success,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: NotificationId,
    pub workspace_id: crate::ids::WorkspaceId,
    pub category: NotificationCategory,
    pub level: NotificationLevel,
    pub title: String,
    pub body: String,
    pub read: bool,
    pub payload: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

impl Notification {
    pub fn new(
        workspace_id: crate::ids::WorkspaceId,
        category: NotificationCategory,
        level: NotificationLevel,
        title: impl Into<String>,
        body: impl Into<String>,
    ) -> Self {
        Self {
            id: NotificationId::new(),
            workspace_id,
            category,
            level,
            title: title.into(),
            body: body.into(),
            read: false,
            payload: serde_json::Value::Null,
            created_at: Utc::now(),
        }
    }
}
