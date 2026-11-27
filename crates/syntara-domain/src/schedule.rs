use crate::ids::{ScheduleId, WorkspaceId};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleKind {
    #[default]
    Cron,
    Once,
    Interval,
    Event,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub id: ScheduleId,
    pub workspace_id: WorkspaceId,
    pub name: String,
    pub kind: ScheduleKind,
    /// Five-field cron expression for `Cron`; RFC 3339 instant for `Once`;
    /// seconds for `Interval`.
    pub expression: String,
    pub timezone: String,
    pub enabled: bool,
    pub target_kind: String,
    pub target_id: String,
    pub payload: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_run_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_run_at: Option<DateTime<Utc>>,
    pub last_status: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Accept the common five-field cron syntax by adding a zero seconds field.
/// Six- and seven-field expressions are passed through unchanged.
pub fn normalize_cron(expression: &str) -> String {
    let fields = expression.split_whitespace().count();
    if fields == 5 {
        format!("0 {expression}")
    } else {
        expression.to_owned()
    }
}

impl Schedule {
    pub fn validate(&self) -> crate::Result<()> {
        if self.name.trim().is_empty() {
            return Err(crate::SyntaraError::Validation(
                "schedule name is required".to_owned(),
            ));
        }
        if self.target_id.trim().is_empty() {
            return Err(crate::SyntaraError::Validation(
                "schedule target_id is required".to_owned(),
            ));
        }
        match self.kind {
            ScheduleKind::Cron => {
                normalize_cron(&self.expression)
                    .parse::<cron::Schedule>()
                    .map_err(|error| {
                        crate::SyntaraError::Validation(format!("invalid cron expression: {error}"))
                    })?;
            }
            ScheduleKind::Once => {
                DateTime::parse_from_rfc3339(&self.expression).map_err(|error| {
                    crate::SyntaraError::Validation(format!("invalid RFC 3339 instant: {error}"))
                })?;
            }
            ScheduleKind::Interval => {
                let seconds: u64 = self.expression.parse().map_err(|_| {
                    crate::SyntaraError::Validation(
                        "interval schedule requires a number of seconds".to_owned(),
                    )
                })?;
                if seconds < 10 {
                    return Err(crate::SyntaraError::Validation(
                        "interval must be at least 10 seconds".to_owned(),
                    ));
                }
            }
            ScheduleKind::Event => {
                if self.expression.trim().is_empty() {
                    return Err(crate::SyntaraError::Validation(
                        "event schedule requires an event name".to_owned(),
                    ));
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_cron_is_rejected() {
        let mut schedule = Schedule {
            id: ScheduleId::new(),
            workspace_id: WorkspaceId::new(),
            name: "nightly".to_owned(),
            kind: ScheduleKind::Cron,
            expression: "not a cron".to_owned(),
            timezone: "Europe/Zurich".to_owned(),
            enabled: true,
            target_kind: "mission".to_owned(),
            target_id: "m".to_owned(),
            payload: serde_json::Value::Null,
            next_run_at: None,
            last_run_at: None,
            last_status: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        assert!(schedule.validate().is_err());
        schedule.expression = "0 8 * * *".to_owned();
        assert!(schedule.validate().is_ok());
    }
}
