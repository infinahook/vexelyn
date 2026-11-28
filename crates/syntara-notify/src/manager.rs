use serde::{Deserialize, Serialize};
use std::sync::Arc;
use syntara_domain::error::{Result, SyntaraError};
use syntara_domain::events::EventEnvelope;
use syntara_domain::ids::{VaultItemId, WorkspaceId};
use syntara_runtime::tools::build_pinned_client;
use syntara_store::Database;
use syntara_trust::VaultService;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelKind {
    Webhook,
    Telegram,
}

impl ChannelKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webhook => "webhook",
            Self::Telegram => "telegram",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelConfig {
    pub id: String,
    pub name: String,
    pub kind: ChannelKind,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub token_ref: Option<String>,
    #[serde(default)]
    pub chat_id: Option<String>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelView {
    pub id: String,
    pub name: String,
    pub kind: ChannelKind,
    pub url: String,
    pub auth_configured: bool,
    pub chat_id: Option<String>,
    pub events: Vec<String>,
    pub enabled: bool,
}

impl ChannelView {
    fn from_config(config: &ChannelConfig) -> Self {
        Self {
            id: config.id.clone(),
            name: config.name.clone(),
            kind: config.kind,
            url: config.url.clone(),
            auth_configured: config.token_ref.is_some(),
            chat_id: config.chat_id.clone(),
            events: config.events.clone(),
            enabled: config.enabled,
        }
    }
}

pub struct NotificationManager {
    db: Database,
    vault: Arc<VaultService>,
    workspace_id: WorkspaceId,
    allow_private: bool,
}

impl NotificationManager {
    pub fn new(
        db: Database,
        vault: Arc<VaultService>,
        workspace_id: WorkspaceId,
        allow_private: bool,
    ) -> Self {
        Self {
            db,
            vault,
            workspace_id,
            allow_private,
        }
    }

    pub async fn list(&self) -> Result<Vec<ChannelView>> {
        let values = self.db.list_notification_channels().await?;
        Ok(values
            .into_iter()
            .filter_map(|value| serde_json::from_value::<ChannelConfig>(value).ok())
            .map(|config| ChannelView::from_config(&config))
            .collect())
    }

    pub async fn create(&self, mut config: ChannelConfig) -> Result<ChannelView> {
        if config.name.trim().is_empty() {
            return Err(SyntaraError::Validation(
                "notification channel name is required".to_owned(),
            ));
        }
        if config.id.trim().is_empty() {
            config.id = uuid::Uuid::now_v7().to_string();
        }
        if config.events.is_empty() {
            config.events = vec![
                "mission.completed".to_owned(),
                "mission.failed".to_owned(),
                "approval.requested".to_owned(),
                "workflow.completed".to_owned(),
            ];
        }
        match config.kind {
            ChannelKind::Webhook => {
                if config.url.trim().is_empty() {
                    return Err(SyntaraError::Validation(
                        "webhook URL is required".to_owned(),
                    ));
                }
            }
            ChannelKind::Telegram => {
                if config.token_ref.is_none() || config.chat_id.is_none() {
                    return Err(SyntaraError::Validation(
                        "Telegram requires a Vault token and chat_id".to_owned(),
                    ));
                }
            }
        }
        self.save(&config).await?;
        Ok(ChannelView::from_config(&config))
    }

    async fn save(&self, config: &ChannelConfig) -> Result<()> {
        self.db
            .save_notification_channel(
                &config.id,
                &self.workspace_id.to_string(),
                &config.name,
                config.kind.as_str(),
                config.enabled,
                &serde_json::to_value(config)?,
            )
            .await
    }

    async fn load(&self, id: &str) -> Result<ChannelConfig> {
        let value = self.db.get_notification_channel(id).await?;
        serde_json::from_value(value)
            .map_err(|error| SyntaraError::Storage(format!("invalid channel: {error}")))
    }

    pub async fn delete(&self, id: &str) -> Result<()> {
        self.db.delete_notification_channel(id).await
    }

    pub async fn test(&self, id: &str) -> Result<u16> {
        let config = self.load(id).await?;
        let event = EventEnvelope::new(
            self.workspace_id.clone(),
            "notification.test",
            serde_json::json!({ "message": "SYNTARA notification test" }),
        );
        self.send(&config, &event).await
    }

    pub async fn dispatch(&self, event: &EventEnvelope) {
        let channels = match self.db.list_notification_channels().await {
            Ok(values) => values
                .into_iter()
                .filter_map(|value| serde_json::from_value::<ChannelConfig>(value).ok())
                .collect::<Vec<_>>(),
            Err(error) => {
                tracing::warn!(%error, "cannot list notification channels");
                return;
            }
        };
        for channel in channels {
            if !channel.enabled || !matches_event(&channel.events, &event.kind) {
                continue;
            }
            if let Err(error) = self.send(&channel, event).await {
                tracing::warn!(channel = %channel.name, %error, "notification delivery failed");
            }
        }
    }

    async fn send(&self, config: &ChannelConfig, event: &EventEnvelope) -> Result<u16> {
        match config.kind {
            ChannelKind::Webhook => self.send_webhook(config, event).await,
            ChannelKind::Telegram => self.send_telegram(config, event).await,
        }
    }

    async fn send_webhook(&self, config: &ChannelConfig, event: &EventEnvelope) -> Result<u16> {
        let (client, url) = build_pinned_client(&config.url, self.allow_private).await?;
        let mut request = client
            .post(url)
            .header("X-Syntara-Event", &event.kind)
            .json(&serde_json::json!({
                "product": "SYNTARA",
                "event": event,
            }));
        if let Some(reference) = &config.token_ref {
            let token = self
                .vault
                .reveal(
                    &VaultItemId::from(reference.trim_start_matches("vault://")),
                    "notifier",
                    "notification channel",
                )
                .await?;
            request = request.bearer_auth(token.to_string());
        }
        let response = request
            .send()
            .await
            .map_err(|error| SyntaraError::Tool(format!("webhook failed: {error}")))?;
        if !response.status().is_success() {
            return Err(SyntaraError::Tool(format!(
                "webhook returned HTTP {}",
                response.status()
            )));
        }
        Ok(response.status().as_u16())
    }

    async fn send_telegram(&self, config: &ChannelConfig, event: &EventEnvelope) -> Result<u16> {
        let reference = config
            .token_ref
            .as_ref()
            .ok_or_else(|| SyntaraError::Validation("Telegram channel has no token".to_owned()))?;
        let token = self
            .vault
            .reveal(
                &VaultItemId::from(reference.trim_start_matches("vault://")),
                "notifier",
                "Telegram bot token",
            )
            .await?;
        let chat_id = config.chat_id.as_ref().ok_or_else(|| {
            SyntaraError::Validation("Telegram channel has no chat_id".to_owned())
        })?;
        let (client, _) =
            build_pinned_client("https://api.telegram.org", self.allow_private).await?;
        let response = client
            .post(format!(
                "https://api.telegram.org/bot{}/sendMessage",
                token.trim()
            ))
            .form(&[
                ("chat_id", chat_id.as_str()),
                (
                    "text",
                    &format!(
                        "SYNTARA\n{} · {}\n{}",
                        event.kind,
                        event.timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
                        serde_json::to_string(&event.payload).unwrap_or_default()
                    ),
                ),
            ])
            .send()
            .await
            .map_err(|error| SyntaraError::Tool(format!("Telegram failed: {error}")))?;
        if !response.status().is_success() {
            return Err(SyntaraError::Tool(format!(
                "Telegram returned HTTP {}",
                response.status()
            )));
        }
        Ok(response.status().as_u16())
    }
}

fn matches_event(patterns: &[String], kind: &str) -> bool {
    patterns.iter().any(|pattern| {
        pattern == "*"
            || pattern == kind
            || pattern
                .strip_suffix('*')
                .is_some_and(|prefix| kind.starts_with(prefix))
    })
}
