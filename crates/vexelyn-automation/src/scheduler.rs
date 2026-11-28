use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;
use tokio::sync::watch;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::events::{EventEnvelope, EventLevel, kind};
use vexelyn_domain::ids::{MissionId, WorkspaceId};
use vexelyn_domain::mission::{Mission, MissionMode};
use vexelyn_domain::notification::{Notification, NotificationCategory, NotificationLevel};
use vexelyn_domain::schedule::{Schedule, ScheduleKind, normalize_cron};
use vexelyn_runtime::mission::{MissionExecutor, MissionOutcome, MissionStart};
use vexelyn_store::Database;

use crate::workflow::{WorkflowEngine, WorkflowOutcome};

pub struct Scheduler {
    db: Database,
    workflows: Arc<WorkflowEngine>,
    missions: Arc<MissionExecutor>,
    events: broadcast::Sender<EventEnvelope>,
    workspace_id: WorkspaceId,
}

impl Scheduler {
    pub fn new(
        db: Database,
        workflows: Arc<WorkflowEngine>,
        missions: Arc<MissionExecutor>,
        events: broadcast::Sender<EventEnvelope>,
        workspace_id: WorkspaceId,
    ) -> Self {
        Self {
            db,
            workflows,
            missions,
            events,
            workspace_id,
        }
    }

    pub async fn run_forever(self: Arc<Self>, mut shutdown: watch::Receiver<bool>) {
        loop {
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(10)) => {
                    if let Err(error) = self.tick().await {
                        tracing::warn!(%error, "scheduler tick failed");
                    }
                }
                _ = shutdown.changed() => {
                    if *shutdown.borrow() {
                        tracing::info!("scheduler stopping");
                        break;
                    }
                }
            }
        }
    }

    /// Run every schedule that is due and return the number processed.
    pub async fn tick(&self) -> Result<usize> {
        let now = Utc::now();
        let due = self.db.due_schedules(now).await?;
        let mut processed = 0;
        for mut schedule in due {
            if !schedule.enabled {
                continue;
            }
            let next = next_run(&schedule, now)?;
            schedule.last_run_at = Some(now);
            schedule.next_run_at = next;
            if next.is_none() {
                schedule.enabled = false;
            }
            let outcome = self.fire(&schedule).await;
            match outcome {
                Ok(message) => {
                    schedule.last_status = Some("ok".to_owned());
                    self.notify(
                        "Planification exécutée",
                        &format!("{} : {}", schedule.name, message),
                        NotificationLevel::Success,
                    )
                    .await?;
                }
                Err(error) => {
                    schedule.last_status = Some(format!("error: {error}"));
                    self.notify(
                        "Échec de planification",
                        &format!("{} : {}", schedule.name, error),
                        NotificationLevel::Error,
                    )
                    .await?;
                    let _ = self.events.send(
                        EventEnvelope::new(
                            self.workspace_id.clone(),
                            kind::SECURITY_ALERT,
                            serde_json::json!({
                                "schedule_id": schedule.id,
                                "error": error.to_string(),
                            }),
                        )
                        .with_level(EventLevel::Error),
                    );
                }
            }
            schedule.updated_at = Utc::now();
            self.db.upsert_schedule(&schedule).await?;
            processed += 1;
        }
        Ok(processed)
    }

    async fn fire(&self, schedule: &Schedule) -> Result<String> {
        match schedule.target_kind.as_str() {
            "workflow" => {
                let id = vexelyn_domain::ids::WorkflowId::from(schedule.target_id.as_str());
                match self.workflows.run(&id, schedule.payload.clone()).await? {
                    WorkflowOutcome::Completed { run, .. } => {
                        Ok(format!("workflow {} terminé", run.id))
                    }
                    WorkflowOutcome::WaitingApproval { run, .. } => {
                        Ok(format!("workflow {} en attente d'approbation", run.id))
                    }
                    WorkflowOutcome::Failed { error, .. } => Err(VexelynError::Tool(error)),
                }
            }
            "mission" => {
                let id = MissionId::from(schedule.target_id.as_str());
                let mission = self.db.get_mission(&id).await?;
                let mission = if mission.status.is_terminal() {
                    let mut copy = Mission::new(
                        self.workspace_id.clone(),
                        format!("{} (planifié)", mission.title),
                        mission.objective,
                        mission.mode,
                    );
                    copy.metadata = schedule.payload.clone();
                    self.db.upsert_mission(&copy).await?;
                    copy
                } else {
                    mission
                };
                let agent_ids = schedule
                    .payload
                    .get("agent_ids")
                    .and_then(|value| value.as_array())
                    .map(|values| {
                        values
                            .iter()
                            .filter_map(|value| value.as_str())
                            .map(vexelyn_domain::ids::AgentId::from)
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                if mission.plan.is_none() {
                    let planned = self
                        .missions
                        .plan(MissionStart {
                            mission_id: mission.id.clone(),
                            agent_ids,
                            orchestrator_agent_id: mission.orchestrator_agent_id.clone(),
                        })
                        .await?;
                    match self.missions.start(&planned.id).await? {
                        MissionOutcome::Completed { mission, .. } => {
                            Ok(format!("mission {} terminée", mission.id))
                        }
                        MissionOutcome::WaitingApproval { mission_id, .. } => {
                            Ok(format!("mission {mission_id} en attente d'approbation"))
                        }
                        MissionOutcome::Failed { error, .. } => Err(VexelynError::Tool(error)),
                        MissionOutcome::Cancelled { mission_id } => {
                            Ok(format!("mission {mission_id} annulée"))
                        }
                    }
                } else {
                    match self.missions.start(&mission.id).await? {
                        MissionOutcome::Completed { mission, .. } => {
                            Ok(format!("mission {} terminée", mission.id))
                        }
                        MissionOutcome::WaitingApproval { mission_id, .. } => {
                            Ok(format!("mission {mission_id} en attente d'approbation"))
                        }
                        MissionOutcome::Failed { error, .. } => Err(VexelynError::Tool(error)),
                        MissionOutcome::Cancelled { mission_id } => {
                            Ok(format!("mission {mission_id} annulée"))
                        }
                    }
                }
            }
            other => Err(VexelynError::Unsupported(format!(
                "scheduler target kind '{other}' is not supported"
            ))),
        }
    }

    async fn notify(&self, title: &str, body: &str, level: NotificationLevel) -> Result<()> {
        let notification = Notification::new(
            self.workspace_id.clone(),
            NotificationCategory::Schedule,
            level,
            title,
            body,
        );
        self.db.insert_notification(&notification).await?;
        let _ = self.events.send(
            EventEnvelope::new(
                self.workspace_id.clone(),
                "notification.created",
                serde_json::json!({ "notification": notification }),
            )
            .with_level(match level {
                NotificationLevel::Error | NotificationLevel::Critical => EventLevel::Error,
                NotificationLevel::Warning => EventLevel::Warning,
                _ => EventLevel::Info,
            }),
        );
        Ok(())
    }
}

pub fn next_run(schedule: &Schedule, now: DateTime<Utc>) -> Result<Option<DateTime<Utc>>> {
    match schedule.kind {
        ScheduleKind::Cron => {
            let tz: Tz = schedule.timezone.parse().unwrap_or(Tz::UTC);
            let local_now = now.with_timezone(&tz);
            let expression = normalize_cron(&schedule.expression);
            let parsed = cron::Schedule::from_str(&expression).map_err(|error| {
                VexelynError::Validation(format!("invalid cron expression: {error}"))
            })?;
            let next = parsed.after(&local_now).next();
            Ok(next.map(|value| value.with_timezone(&Utc)))
        }
        ScheduleKind::Once => {
            let when = DateTime::parse_from_rfc3339(&schedule.expression)
                .map_err(|error| VexelynError::Validation(format!("invalid instant: {error}")))?
                .with_timezone(&Utc);
            Ok((when > now).then_some(when))
        }
        ScheduleKind::Interval => {
            let seconds: i64 = schedule
                .expression
                .parse()
                .map_err(|_| VexelynError::Validation("invalid interval".to_owned()))?;
            Ok(Some(now + chrono::Duration::seconds(seconds.max(10))))
        }
        ScheduleKind::Event => Ok(None),
    }
}

pub fn parse_mode(value: Option<&str>) -> MissionMode {
    match value.unwrap_or("balanced") {
        "fast" => MissionMode::Fast,
        "deep" => MissionMode::Deep,
        "research" => MissionMode::Research,
        "precision" => MissionMode::Precision,
        "economical" => MissionMode::Economical,
        "custom" => MissionMode::Custom,
        _ => MissionMode::Balanced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;
    use vexelyn_domain::ids::ScheduleId;

    fn schedule(kind: ScheduleKind, expression: &str) -> Schedule {
        Schedule {
            id: ScheduleId::new(),
            workspace_id: WorkspaceId::new(),
            name: "test".to_owned(),
            kind,
            expression: expression.to_owned(),
            timezone: "Europe/Zurich".to_owned(),
            enabled: true,
            target_kind: "workflow".to_owned(),
            target_id: "w".to_owned(),
            payload: serde_json::Value::Null,
            next_run_at: None,
            last_run_at: None,
            last_status: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn cron_next_run_is_in_the_future() {
        let now = Utc::now();
        let next = next_run(&schedule(ScheduleKind::Cron, "0 8 * * *"), now)
            .unwrap()
            .unwrap();
        assert!(next > now);
    }

    #[test]
    fn interval_is_at_least_ten_seconds() {
        let now = Utc::now();
        let next = next_run(&schedule(ScheduleKind::Interval, "1"), now)
            .unwrap()
            .unwrap();
        assert!(next >= now + ChronoDuration::seconds(10));
    }

    #[test]
    fn past_once_is_disabled() {
        let now = Utc::now();
        let past = (now - ChronoDuration::hours(1)).to_rfc3339();
        assert!(
            next_run(&schedule(ScheduleKind::Once, &past), now)
                .unwrap()
                .is_none()
        );
    }
}
