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
    Email,
}

impl ChannelKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Webhook => "webhook",
            Self::Telegram => "telegram",
            Self::Email => "email",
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
    pub smtp_host: Option<String>,
    #[serde(default)]
    pub smtp_port: Option<u16>,
    #[serde(default)]
    pub smtp_username: Option<String>,
    #[serde(default)]
    pub smtp_password_ref: Option<String>,
    #[serde(default)]
    pub mail_from: Option<String>,
    #[serde(default)]
    pub mail_to: Option<String>,
    #[serde(default)]
    pub starttls: bool,
    #[serde(default)]
    pub retry_max_attempts: Option<u32>,
    #[serde(default)]
    pub retry_base_seconds: Option<u64>,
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
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub mail_from: Option<String>,
    pub mail_to: Option<String>,
    pub starttls: bool,
    pub retry_max_attempts: Option<u32>,
    pub retry_base_seconds: Option<u64>,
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
            smtp_host: config.smtp_host.clone(),
            smtp_port: config.smtp_port,
            mail_from: config.mail_from.clone(),
            mail_to: config.mail_to.clone(),
            starttls: config.starttls,
            retry_max_attempts: config.retry_max_attempts,
            retry_base_seconds: config.retry_base_seconds,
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
    retry_base_seconds: u64,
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
            retry_base_seconds: 30,
        }
    }

    pub fn with_retry_base(mut self, seconds: u64) -> Self {
        self.retry_base_seconds = seconds;
        self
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
            ChannelKind::Email => {
                if config.smtp_host.as_deref().unwrap_or_default().is_empty()
                    || config.mail_from.as_deref().unwrap_or_default().is_empty()
                    || config.mail_to.as_deref().unwrap_or_default().is_empty()
                {
                    return Err(SyntaraError::Validation(
                        "email requires smtp_host, mail_from and mail_to".to_owned(),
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
            let id = uuid::Uuid::now_v7().to_string();
            let now = chrono::Utc::now().to_rfc3339();
            if let Err(error) = self
                .db
                .save_delivery(
                    &id,
                    &channel.id,
                    &serde_json::to_value(event).unwrap_or_default(),
                    0,
                    &now,
                    "pending",
                    None,
                )
                .await
            {
                tracing::warn!(%error, "cannot enqueue notification");
            }
        }
    }

    pub async fn deliveries(&self) -> Result<Vec<serde_json::Value>> {
        self.db.list_deliveries(100).await
    }

    pub async fn retry_delivery(&self, id: &str) -> Result<()> {
        self.db.retry_delivery(id).await
    }

    pub async fn retry_failed_deliveries(&self) -> Result<u64> {
        self.db.retry_failed_deliveries().await
    }

    pub async fn archive_delivery(&self, id: &str) -> Result<()> {
        self.db.archive_delivery(id).await
    }

    pub async fn archive_failed_deliveries(&self) -> Result<u64> {
        self.db.archive_failed_deliveries().await
    }

    pub async fn process_due(&self) -> Result<usize> {
        let now = chrono::Utc::now().to_rfc3339();
        let due = self.db.list_due_deliveries(&now, 20).await?;
        let mut processed = 0;
        for delivery in due {
            let id = delivery
                .get("id")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned();
            let channel_id = delivery
                .get("channel_id")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned();
            let attempts = delivery
                .get("attempts")
                .and_then(|value| value.as_i64())
                .unwrap_or(0);
            let event: EventEnvelope = match delivery.get("event").cloned() {
                Some(value) => match serde_json::from_value(value) {
                    Ok(event) => event,
                    Err(_) => continue,
                },
                None => continue,
            };
            let channel = match self.db.get_notification_channel(&channel_id).await {
                Ok(value) => match serde_json::from_value::<ChannelConfig>(value) {
                    Ok(channel) => channel,
                    Err(_) => continue,
                },
                Err(_) => continue,
            };
            match self.send(&channel, &event).await {
                Ok(_) => {
                    self.db
                        .save_delivery(
                            &id,
                            &channel_id,
                            &serde_json::to_value(&event).unwrap_or_default(),
                            attempts + 1,
                            &chrono::Utc::now().to_rfc3339(),
                            "sent",
                            None,
                        )
                        .await?;
                }
                Err(error) => {
                    let next_attempts = attempts + 1;
                    let max_attempts = channel.retry_max_attempts.unwrap_or(5).clamp(1, 20);
                    let status = if next_attempts >= max_attempts as i64 {
                        "failed"
                    } else {
                        "pending"
                    };
                    let base = channel
                        .retry_base_seconds
                        .unwrap_or(self.retry_base_seconds);
                    let delay = base.saturating_mul(1u64 << attempts.clamp(0, 8) as u32);
                    let next = chrono::Utc::now() + chrono::Duration::seconds(delay as i64);
                    self.db
                        .save_delivery(
                            &id,
                            &channel_id,
                            &serde_json::to_value(&event).unwrap_or_default(),
                            next_attempts,
                            &next.to_rfc3339(),
                            status,
                            Some(&error.to_string()),
                        )
                        .await?;
                }
            }
            processed += 1;
        }
        Ok(processed)
    }

    pub async fn worker_loop(self: Arc<Self>, interval: std::time::Duration) {
        loop {
            tokio::time::sleep(interval).await;
            if let Err(error) = self.process_due().await {
                tracing::warn!(%error, "notification worker failed");
            }
        }
    }

    async fn send(&self, config: &ChannelConfig, event: &EventEnvelope) -> Result<u16> {
        match config.kind {
            ChannelKind::Webhook => self.send_webhook(config, event).await,
            ChannelKind::Telegram => self.send_telegram(config, event).await,
            ChannelKind::Email => self.send_email(config, event).await,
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

    async fn send_email(&self, config: &ChannelConfig, event: &EventEnvelope) -> Result<u16> {
        use lettre::message::header::ContentType;
        use lettre::transport::smtp::authentication::Credentials;
        use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

        let host = config
            .smtp_host
            .as_deref()
            .ok_or_else(|| SyntaraError::Validation("email channel has no smtp_host".to_owned()))?;
        let from = config
            .mail_from
            .as_deref()
            .ok_or_else(|| SyntaraError::Validation("email channel has no mail_from".to_owned()))?
            .parse()
            .map_err(|_| SyntaraError::Validation("invalid mail_from address".to_owned()))?;
        let to = config
            .mail_to
            .as_deref()
            .ok_or_else(|| SyntaraError::Validation("email channel has no mail_to".to_owned()))?
            .parse()
            .map_err(|_| SyntaraError::Validation("invalid mail_to address".to_owned()))?;
        let body = format!(
            "SYNTARA\n\nEvent: {}\nTime: {}\nPayload:\n{}\n",
            event.kind,
            event.timestamp.to_rfc3339(),
            serde_json::to_string_pretty(&event.payload).unwrap_or_default()
        );
        let email = Message::builder()
            .from(from)
            .to(to)
            .subject(format!("SYNTARA · {}", event.kind))
            .header(ContentType::TEXT_PLAIN)
            .body(body)
            .map_err(|error| SyntaraError::Tool(format!("cannot build email: {error}")))?;
        let port = config.smtp_port.unwrap_or(587);
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(host).port(port);
        if config.starttls {
            builder = builder.tls(lettre::transport::smtp::client::Tls::Required(
                lettre::transport::smtp::client::TlsParameters::new(host.to_owned()).map_err(
                    |error| SyntaraError::Tool(format!("SMTP TLS setup failed: {error}")),
                )?,
            ));
        }
        if let Some(username) = &config.smtp_username {
            let password = match &config.smtp_password_ref {
                Some(reference) => self
                    .vault
                    .reveal(
                        &VaultItemId::from(reference.trim_start_matches("vault://")),
                        "notifier",
                        "SMTP password",
                    )
                    .await?
                    .to_string(),
                None => String::new(),
            };
            builder = builder.credentials(Credentials::new(username.clone(), password));
        }
        let transport = builder.build();
        transport
            .send(email)
            .await
            .map_err(|error| SyntaraError::Tool(format!("SMTP delivery failed: {error}")))?;
        Ok(250)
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
