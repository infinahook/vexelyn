use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use syntara_domain::error::{Result, SyntaraError};
use syntara_domain::ids::VaultItemId;
use syntara_runtime::tools::build_pinned_client;
use syntara_store::Database;
use syntara_trust::VaultService;
use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorKind {
    #[default]
    GenericHttp,
    Github,
    Gitlab,
    Slack,
    Notion,
    Gmail,
    Calendar,
    Webhook,
}

impl ConnectorKind {
    pub fn default_base_url(self) -> Option<&'static str> {
        Some(match self {
            Self::GenericHttp | Self::Webhook => return None,
            Self::Github => "https://api.github.com",
            Self::Gitlab => "https://gitlab.com/api/v4",
            Self::Slack => "https://slack.com/api",
            Self::Notion => "https://api.notion.com/v1",
            Self::Gmail | Self::Calendar => "https://www.googleapis.com",
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::GenericHttp => "generic_http",
            Self::Github => "github",
            Self::Gitlab => "gitlab",
            Self::Slack => "slack",
            Self::Notion => "notion",
            Self::Gmail => "gmail",
            Self::Calendar => "calendar",
            Self::Webhook => "webhook",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorConfig {
    pub id: String,
    pub name: String,
    pub kind: ConnectorKind,
    pub base_url: String,
    #[serde(default)]
    pub auth_ref: Option<String>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub last_error: Option<String>,
}

impl ConnectorConfig {
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(SyntaraError::Validation(
                "connector name is required".to_owned(),
            ));
        }
        let url = Url::parse(&self.base_url).map_err(|_| {
            SyntaraError::Validation("connector base_url is not a valid URL".to_owned())
        })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(SyntaraError::Validation(
                "connector base_url must use http or https".to_owned(),
            ));
        }
        if url.username() != "" || url.password().is_some() {
            return Err(SyntaraError::Validation(
                "credentials in connector URLs are not allowed".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorView {
    pub id: String,
    pub name: String,
    pub kind: ConnectorKind,
    pub base_url: String,
    pub auth_configured: bool,
    pub header_keys: Vec<String>,
    pub enabled: bool,
    pub status: String,
    pub last_error: Option<String>,
    pub actions: Vec<String>,
}

impl ConnectorView {
    fn from_config(config: &ConnectorConfig) -> Self {
        Self {
            id: config.id.clone(),
            name: config.name.clone(),
            kind: config.kind,
            base_url: config.base_url.clone(),
            auth_configured: config.auth_ref.is_some(),
            header_keys: config.headers.keys().cloned().collect(),
            enabled: config.enabled,
            status: config.status.clone(),
            last_error: config.last_error.clone(),
            actions: vec!["http.request".to_owned()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: String,
    pub truncated: bool,
}

pub struct ConnectorManager {
    db: Database,
    vault: Arc<VaultService>,
    workspace_id: String,
    allow_private: bool,
    max_bytes: usize,
}

impl ConnectorManager {
    pub fn new(
        db: Database,
        vault: Arc<VaultService>,
        workspace_id: String,
        allow_private: bool,
    ) -> Self {
        Self {
            db,
            vault,
            workspace_id,
            allow_private,
            max_bytes: 2 * 1024 * 1024,
        }
    }

    pub async fn list(&self) -> Result<Vec<ConnectorView>> {
        let values = self.db.list_connectors().await?;
        Ok(values
            .into_iter()
            .filter_map(|value| serde_json::from_value::<ConnectorConfig>(value).ok())
            .map(|config| ConnectorView::from_config(&config))
            .collect())
    }

    pub async fn create(&self, mut config: ConnectorConfig) -> Result<ConnectorView> {
        if config.id.trim().is_empty() {
            config.id = uuid::Uuid::now_v7().to_string();
        }
        if config.base_url.trim().is_empty() {
            config.base_url = config
                .kind
                .default_base_url()
                .ok_or_else(|| {
                    SyntaraError::Validation("connector base_url is required".to_owned())
                })?
                .to_owned();
        }
        config.validate()?;
        config.status = "unconfigured".to_owned();
        config.last_error = None;
        self.save(&config).await?;
        Ok(ConnectorView::from_config(&config))
    }

    pub async fn get(&self, id: &str) -> Result<ConnectorView> {
        Ok(ConnectorView::from_config(&self.load(id).await?))
    }

    async fn load(&self, id: &str) -> Result<ConnectorConfig> {
        let value = self.db.get_connector(id).await?;
        serde_json::from_value(value)
            .map_err(|error| SyntaraError::Storage(format!("invalid connector: {error}")))
    }

    async fn save(&self, config: &ConnectorConfig) -> Result<()> {
        self.db
            .save_connector(
                &config.id,
                &self.workspace_id,
                &config.name,
                config.kind.as_str(),
                config.enabled,
                &config.status,
                &serde_json::to_value(config)?,
            )
            .await
    }

    pub async fn delete(&self, id: &str) -> Result<()> {
        self.db.delete_connector(id).await
    }

    async fn auth_token(&self, config: &ConnectorConfig) -> Result<Option<String>> {
        let Some(reference) = &config.auth_ref else {
            return Ok(None);
        };
        let id = reference.trim_start_matches("vault://");
        let token = self
            .vault
            .reveal(
                &VaultItemId::from(id),
                "connector",
                &format!("connector {}", config.name),
            )
            .await?;
        Ok(Some(token.to_string()))
    }

    pub async fn test(&self, id: &str) -> Result<ConnectorResponse> {
        let mut config = self.load(id).await?;
        match self
            .request_config(&config, "GET", "", BTreeMap::new(), BTreeMap::new(), None)
            .await
        {
            Ok(response) => {
                config.status = if (200..400).contains(&response.status) {
                    "ready".to_owned()
                } else {
                    "error".to_owned()
                };
                config.last_error = if response.status >= 400 {
                    Some(format!("HTTP {}", response.status))
                } else {
                    None
                };
                self.save(&config).await?;
                Ok(response)
            }
            Err(error) => {
                config.status = "error".to_owned();
                config.last_error = Some(error.to_string());
                self.save(&config).await?;
                Err(error)
            }
        }
    }

    pub async fn request(
        &self,
        id: &str,
        method: &str,
        path: &str,
        query: BTreeMap<String, String>,
        headers: BTreeMap<String, String>,
        body: Option<String>,
    ) -> Result<ConnectorResponse> {
        let config = self.load(id).await?;
        self.request_config(&config, method, path, query, headers, body)
            .await
    }

    async fn request_config(
        &self,
        config: &ConnectorConfig,
        method: &str,
        path: &str,
        query: BTreeMap<String, String>,
        headers: BTreeMap<String, String>,
        body: Option<String>,
    ) -> Result<ConnectorResponse> {
        if !config.enabled {
            return Err(SyntaraError::Conflict(format!(
                "connector '{}' is disabled",
                config.name
            )));
        }
        if path.contains("://") {
            return Err(SyntaraError::Forbidden(
                "connector path must be relative to the configured base URL".to_owned(),
            ));
        }
        let base = Url::parse(&config.base_url)
            .map_err(|error| SyntaraError::Validation(format!("invalid connector URL: {error}")))?;
        let relative = if path.is_empty() { "" } else { path };
        let joined = base.join(relative).map_err(|error| {
            SyntaraError::Validation(format!("invalid connector path: {error}"))
        })?;
        if joined.host_str() != base.host_str() || joined.scheme() != base.scheme() {
            return Err(SyntaraError::Forbidden(
                "connector path escapes the configured host".to_owned(),
            ));
        }
        let mut url = joined;
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(&key, &value);
            }
        }
        let (client, url) = build_pinned_client(url.as_str(), self.allow_private).await?;
        let method = reqwest::Method::from_bytes(method.to_ascii_uppercase().as_bytes())
            .map_err(|_| SyntaraError::Validation("invalid HTTP method".to_owned()))?;
        let mut request = client.request(method, url);
        if let Some(token) = self.auth_token(config).await? {
            request = request.bearer_auth(token);
        }
        if config.kind == ConnectorKind::Github {
            request = request
                .header("Accept", "application/vnd.github+json")
                .header("X-GitHub-Api-Version", "2022-11-28");
        }
        if config.kind == ConnectorKind::Notion {
            request = request.header("Notion-Version", "2022-06-28");
        }
        for (key, value) in config.headers.iter().chain(headers.iter()) {
            let lower = key.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "host" | "content-length" | "connection" | "transfer-encoding"
            ) {
                continue;
            }
            if value.contains('\n') || value.contains('\r') {
                return Err(SyntaraError::Validation(
                    "HTTP header value contains a newline".to_owned(),
                ));
            }
            request = request.header(key, value);
        }
        if let Some(body) = body {
            if body.len() > self.max_bytes {
                return Err(SyntaraError::Validation(
                    "request body too large".to_owned(),
                ));
            }
            request = request.body(body);
        }
        let response = request
            .send()
            .await
            .map_err(|error| SyntaraError::Tool(format!("connector request failed: {error}")))?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(key, value)| {
                (
                    key.to_string(),
                    value.to_str().unwrap_or("<binary>").to_owned(),
                )
            })
            .collect();
        let mut bytes = Vec::new();
        let mut stream = response.bytes_stream();
        use futures::StreamExt;
        let mut truncated = false;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk
                .map_err(|error| SyntaraError::Tool(format!("connector read failed: {error}")))?;
            if bytes.len() + chunk.len() > self.max_bytes {
                let room = self.max_bytes.saturating_sub(bytes.len());
                bytes.extend_from_slice(&chunk[..room]);
                truncated = true;
                break;
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok(ConnectorResponse {
            status,
            headers,
            body: String::from_utf8_lossy(&bytes).to_string(),
            truncated,
        })
    }
}
