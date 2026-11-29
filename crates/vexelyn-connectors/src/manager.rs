use base64::Engine;
use chrono::{Duration, Utc};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration as StdDuration;
use url::Url;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::VaultItemId;
use vexelyn_runtime::tools::build_pinned_client;
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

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
pub struct OAuthConfig {
    pub authorization_url: String,
    pub token_url: String,
    pub client_id: String,
    #[serde(default)]
    pub client_secret_ref: Option<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub revocation_url: Option<String>,
    #[serde(default = "default_redirect")]
    pub redirect_uri: String,
}

fn default_redirect() -> String {
    "http://127.0.0.1:8787/api/v1/oauth/callback".to_owned()
}

impl OAuthConfig {
    fn validate(&self) -> Result<()> {
        for (label, value) in [
            ("authorization_url", &self.authorization_url),
            ("token_url", &self.token_url),
            ("redirect_uri", &self.redirect_uri),
        ] {
            let url = Url::parse(value).map_err(|_| {
                VexelynError::Validation(format!("OAuth {label} is not a valid URL"))
            })?;
            if !matches!(url.scheme(), "http" | "https") {
                return Err(VexelynError::Validation(format!(
                    "OAuth {label} must use http or https"
                )));
            }
        }
        if let Some(revocation_url) = &self.revocation_url {
            let url = Url::parse(revocation_url).map_err(|_| {
                VexelynError::Validation("OAuth revocation_url is not a valid URL".to_owned())
            })?;
            if !matches!(url.scheme(), "http" | "https") {
                return Err(VexelynError::Validation(
                    "OAuth revocation_url must use http or https".to_owned(),
                ));
            }
        }
        if self.client_id.trim().is_empty() {
            return Err(VexelynError::Validation(
                "OAuth client_id is required".to_owned(),
            ));
        }
        Ok(())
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
    /// When set with an auth_ref, the secret is sent in this header instead of
    /// `Authorization: Bearer`.
    #[serde(default)]
    pub auth_header: Option<String>,
    /// Minimum delay between two requests to this connector (0 = unlimited).
    #[serde(default)]
    pub min_interval_ms: u64,
    #[serde(default)]
    pub oauth: Option<OAuthConfig>,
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
            return Err(VexelynError::Validation(
                "connector name is required".to_owned(),
            ));
        }
        let url = Url::parse(&self.base_url).map_err(|_| {
            VexelynError::Validation("connector base_url is not a valid URL".to_owned())
        })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(VexelynError::Validation(
                "connector base_url must use http or https".to_owned(),
            ));
        }
        if url.username() != "" || url.password().is_some() {
            return Err(VexelynError::Validation(
                "credentials in connector URLs are not allowed".to_owned(),
            ));
        }
        if let Some(oauth) = &self.oauth {
            oauth.validate()?;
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
    pub oauth_configured: bool,
    pub oauth_connected: bool,
    pub oauth_authorization_url: Option<String>,
    pub oauth_scopes: Vec<String>,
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
            oauth_configured: config.oauth.is_some(),
            oauth_connected: config.oauth.is_some() && config.auth_ref.is_some(),
            oauth_authorization_url: config
                .oauth
                .as_ref()
                .map(|oauth| oauth.authorization_url.clone()),
            oauth_scopes: config
                .oauth
                .as_ref()
                .map(|oauth| oauth.scopes.clone())
                .unwrap_or_default(),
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
    throttle: tokio::sync::Mutex<HashMap<String, std::time::Instant>>,
    db: Database,
    vault: Arc<VaultService>,
    workspace_id: String,
    allow_private: bool,
    max_bytes: usize,
    oauth_states: tokio::sync::RwLock<HashMap<String, PendingOAuth>>,
}

struct PendingOAuth {
    connector_id: String,
    verifier: String,
    redirect_uri: String,
    created_at: std::time::Instant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TokenSet {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    token_type: String,
    #[serde(default)]
    scope: String,
    #[serde(default)]
    expires_at: Option<chrono::DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthStart {
    pub authorization_url: String,
    pub state: String,
}

impl ConnectorManager {
    pub fn new(
        db: Database,
        vault: Arc<VaultService>,
        workspace_id: String,
        allow_private: bool,
    ) -> Self {
        Self {
            throttle: tokio::sync::Mutex::new(HashMap::new()),
            db,
            vault,
            workspace_id,
            allow_private,
            max_bytes: 2 * 1024 * 1024,
            oauth_states: tokio::sync::RwLock::new(HashMap::new()),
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
                    VexelynError::Validation("connector base_url is required".to_owned())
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
            .map_err(|error| VexelynError::Storage(format!("invalid connector: {error}")))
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

    pub async fn start_oauth(&self, id: &str) -> Result<OAuthStart> {
        let config = self.load(id).await?;
        let oauth = config.oauth.as_ref().ok_or_else(|| {
            VexelynError::Validation("connector has no OAuth configuration".to_owned())
        })?;
        oauth.validate()?;
        let mut verifier_bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut verifier_bytes);
        let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(verifier_bytes);
        let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(Sha256::digest(verifier.as_bytes()));
        let mut state_bytes = [0u8; 24];
        rand::rngs::OsRng.fill_bytes(&mut state_bytes);
        let state = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(state_bytes);
        let mut url = Url::parse(&oauth.authorization_url).map_err(|error| {
            VexelynError::Validation(format!("invalid authorization URL: {error}"))
        })?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("response_type", "code");
            query.append_pair("client_id", &oauth.client_id);
            query.append_pair("redirect_uri", &oauth.redirect_uri);
            query.append_pair("state", &state);
            query.append_pair("code_challenge", &challenge);
            query.append_pair("code_challenge_method", "S256");
            if !oauth.scopes.is_empty() {
                query.append_pair("scope", &oauth.scopes.join(" "));
            }
        }
        self.oauth_states.write().await.insert(
            state.clone(),
            PendingOAuth {
                connector_id: id.to_owned(),
                verifier,
                redirect_uri: oauth.redirect_uri.clone(),
                created_at: std::time::Instant::now(),
            },
        );
        Ok(OAuthStart {
            authorization_url: url.to_string(),
            state,
        })
    }

    pub async fn complete_oauth(&self, state: &str, code: &str) -> Result<ConnectorView> {
        let pending = self
            .oauth_states
            .write()
            .await
            .remove(state)
            .ok_or_else(|| {
                VexelynError::ApprovalInvalid("unknown or expired OAuth state".to_owned())
            })?;
        if pending.created_at.elapsed() > StdDuration::from_secs(600) {
            return Err(VexelynError::ApprovalInvalid(
                "OAuth state expired".to_owned(),
            ));
        }
        let mut config = self.load(&pending.connector_id).await?;
        let oauth = config.oauth.clone().ok_or_else(|| {
            VexelynError::Validation("connector has no OAuth configuration".to_owned())
        })?;
        let token = self
            .exchange_code(&oauth, code, &pending.verifier, &pending.redirect_uri)
            .await?;
        let token_json = serde_json::to_string(&token)?;
        let workspace = vexelyn_domain::ids::WorkspaceId::from(self.workspace_id.clone());
        let item = if let Some(reference) = &config.auth_ref {
            self.vault
                .update_secret(
                    &VaultItemId::from(reference.trim_start_matches("vault://")),
                    &token_json,
                    "oauth",
                )
                .await?
        } else {
            self.vault
                .put(
                    &workspace,
                    &format!("OAuth {}", config.name),
                    "oauth_token",
                    &token_json,
                    serde_json::json!({ "connector_id": config.id }),
                )
                .await?
        };
        config.auth_ref = Some(format!("vault://{}", item.id));
        config.status = "ready".to_owned();
        config.last_error = None;
        self.save(&config).await?;
        Ok(ConnectorView::from_config(&config))
    }

    async fn exchange_code(
        &self,
        oauth: &OAuthConfig,
        code: &str,
        verifier: &str,
        redirect_uri: &str,
    ) -> Result<TokenSet> {
        let mut form = vec![
            ("grant_type".to_owned(), "authorization_code".to_owned()),
            ("code".to_owned(), code.to_owned()),
            ("redirect_uri".to_owned(), redirect_uri.to_owned()),
            ("client_id".to_owned(), oauth.client_id.clone()),
            ("code_verifier".to_owned(), verifier.to_owned()),
        ];
        if let Some(secret) = self.client_secret(oauth).await? {
            form.push(("client_secret".to_owned(), secret));
        }
        self.token_request(&oauth.token_url, form).await
    }

    async fn refresh(&self, oauth: &OAuthConfig, refresh_token: &str) -> Result<TokenSet> {
        let mut form = vec![
            ("grant_type".to_owned(), "refresh_token".to_owned()),
            ("refresh_token".to_owned(), refresh_token.to_owned()),
            ("client_id".to_owned(), oauth.client_id.clone()),
        ];
        if let Some(secret) = self.client_secret(oauth).await? {
            form.push(("client_secret".to_owned(), secret));
        }
        self.token_request(&oauth.token_url, form).await
    }

    async fn client_secret(&self, oauth: &OAuthConfig) -> Result<Option<String>> {
        match &oauth.client_secret_ref {
            Some(reference) => Ok(Some(
                self.vault
                    .reveal(
                        &VaultItemId::from(reference.trim_start_matches("vault://")),
                        "oauth",
                        "OAuth client secret",
                    )
                    .await?
                    .to_string(),
            )),
            None => Ok(None),
        }
    }

    async fn token_request(
        &self,
        token_url: &str,
        form: Vec<(String, String)>,
    ) -> Result<TokenSet> {
        let (client, url) = build_pinned_client(token_url, self.allow_private).await?;
        let response =
            client.post(url).form(&form).send().await.map_err(|error| {
                VexelynError::Tool(format!("OAuth token request failed: {error}"))
            })?;
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(VexelynError::Tool(format!(
                "OAuth token endpoint returned HTTP {status}: {}",
                body.chars().take(300).collect::<String>()
            )));
        }
        let value: serde_json::Value = serde_json::from_str(&body).map_err(|error| {
            VexelynError::Tool(format!("invalid OAuth token response: {error}"))
        })?;
        let access_token = value
            .get("access_token")
            .and_then(|value| value.as_str())
            .ok_or_else(|| VexelynError::Tool("OAuth response has no access_token".to_owned()))?;
        let expires_in = value.get("expires_in").and_then(|value| value.as_i64());
        let expires_at = expires_in.map(|seconds| Utc::now() + Duration::seconds(seconds));
        Ok(TokenSet {
            access_token: access_token.to_owned(),
            refresh_token: value
                .get("refresh_token")
                .and_then(|value| value.as_str())
                .map(str::to_owned),
            token_type: value
                .get("token_type")
                .and_then(|value| value.as_str())
                .unwrap_or("Bearer")
                .to_owned(),
            scope: value
                .get("scope")
                .and_then(|value| value.as_str())
                .unwrap_or("")
                .to_owned(),
            expires_at,
        })
    }

    async fn auth_token(&self, config: &ConnectorConfig) -> Result<Option<String>> {
        let Some(reference) = &config.auth_ref else {
            return Ok(None);
        };
        let id = VaultItemId::from(reference.trim_start_matches("vault://"));
        let raw = self
            .vault
            .reveal(&id, "connector", &format!("connector {}", config.name))
            .await?;
        let Ok(mut token) = serde_json::from_str::<TokenSet>(&raw) else {
            return Ok(Some(raw.to_string()));
        };
        let needs_refresh = token
            .expires_at
            .is_some_and(|expiry| expiry <= Utc::now() + Duration::seconds(30));
        if needs_refresh {
            let oauth = config.oauth.as_ref().ok_or_else(|| {
                VexelynError::ApprovalInvalid(
                    "OAuth token expired and no OAuth config exists".to_owned(),
                )
            })?;
            let refresh_token = token.refresh_token.clone().ok_or_else(|| {
                VexelynError::ApprovalInvalid(
                    "OAuth token expired and no refresh token exists".to_owned(),
                )
            })?;
            let mut refreshed = self.refresh(oauth, &refresh_token).await?;
            if refreshed.refresh_token.is_none() {
                refreshed.refresh_token = Some(refresh_token);
            }
            self.vault
                .update_secret(&id, &serde_json::to_string(&refreshed)?, "oauth")
                .await?;
            token = refreshed;
        }
        Ok(Some(token.access_token))
    }

    /// Delete the stored credential without contacting the provider.
    pub async fn forget_auth(&self, id: &str) -> Result<ConnectorView> {
        let mut config = self.load(id).await?;
        if let Some(reference) = config.auth_ref.clone() {
            let item = VaultItemId::from(reference.trim_start_matches("vault://"));
            let _ = self
                .vault
                .delete(&item, &format!("connector {}", config.name))
                .await;
        }
        config.auth_ref = None;
        self.save(&config).await?;
        Ok(ConnectorView::from_config(&config))
    }

    /// Revoke the OAuth grant (provider endpoint when configured) and delete the
    /// Vault secret. The connector returns to the unconfigured state.
    pub async fn revoke_oauth(&self, id: &str) -> Result<ConnectorView> {
        let mut config = self.load(id).await?;
        let oauth = config.oauth.clone().ok_or_else(|| {
            VexelynError::Validation("connector has no OAuth configuration".to_owned())
        })?;
        let reference = config.auth_ref.clone().ok_or_else(|| {
            VexelynError::Conflict("connector has no OAuth token to revoke".to_owned())
        })?;
        let item = VaultItemId::from(reference.trim_start_matches("vault://"));
        let raw = self
            .vault
            .reveal(&item, "connector", &format!("connector {}", config.name))
            .await?;
        if let Some(revocation_url) = oauth.revocation_url.clone() {
            let token = serde_json::from_str::<TokenSet>(&raw)
                .map(|token| token.access_token)
                .unwrap_or(raw.to_string());
            let client = reqwest::Client::builder()
                .timeout(StdDuration::from_secs(15))
                .build()
                .map_err(|error| VexelynError::Provider(error.to_string()))?;
            let response = client
                .post(revocation_url)
                .form(&[("token", token), ("client_id", oauth.client_id.clone())])
                .send()
                .await
                .map_err(|error| {
                    VexelynError::Provider(format!("OAuth revocation failed: {error}"))
                })?;
            if !response.status().is_success() {
                return Err(VexelynError::Provider(format!(
                    "OAuth revocation endpoint returned HTTP {}",
                    response.status().as_u16()
                )));
            }
        }
        self.vault
            .delete(&item, &format!("connector {}", config.name))
            .await?;
        config.auth_ref = None;
        config.status = "unconfigured".to_owned();
        config.last_error = None;
        self.save(&config).await?;
        Ok(ConnectorView::from_config(&config))
    }

    /// Force a token refresh using the stored refresh token (explicit action).
    pub async fn refresh_oauth(&self, id: &str) -> Result<ConnectorView> {
        let mut config = self.load(id).await?;
        let oauth = config.oauth.clone().ok_or_else(|| {
            VexelynError::Validation("connector has no OAuth configuration".to_owned())
        })?;
        let reference = config.auth_ref.clone().ok_or_else(|| {
            VexelynError::Conflict("connector has no OAuth token to refresh".to_owned())
        })?;
        let item = VaultItemId::from(reference.trim_start_matches("vault://"));
        let raw = self
            .vault
            .reveal(&item, "connector", &format!("connector {}", config.name))
            .await?;
        let token: TokenSet = serde_json::from_str(&raw).map_err(|_| {
            VexelynError::Conflict("stored OAuth token is not refreshable".to_owned())
        })?;
        let refresh_token = token.refresh_token.clone().ok_or_else(|| {
            VexelynError::Conflict("no refresh token is stored for this connector".to_owned())
        })?;
        let mut refreshed = self.refresh(&oauth, &refresh_token).await?;
        if refreshed.refresh_token.is_none() {
            refreshed.refresh_token = Some(refresh_token);
        }
        self.vault
            .update_secret(&item, &serde_json::to_string(&refreshed)?, "oauth")
            .await?;
        config.status = "ready".to_owned();
        config.last_error = None;
        self.save(&config).await?;
        Ok(ConnectorView::from_config(&config))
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
            return Err(VexelynError::Conflict(format!(
                "connector '{}' is disabled",
                config.name
            )));
        }
        if config.min_interval_ms > 0 {
            let mut throttle = self.throttle.lock().await;
            let now = std::time::Instant::now();
            if let Some(last) = throttle.get(&config.id) {
                let elapsed = now.duration_since(*last).as_millis() as u64;
                if elapsed < config.min_interval_ms {
                    return Err(VexelynError::Tool(format!(
                        "connector '{}' rate limited: retry in {} ms",
                        config.name,
                        config.min_interval_ms - elapsed
                    )));
                }
            }
            throttle.insert(config.id.clone(), now);
        }
        if path.contains("://") {
            return Err(VexelynError::Forbidden(
                "connector path must be relative to the configured base URL".to_owned(),
            ));
        }
        let base = Url::parse(&config.base_url)
            .map_err(|error| VexelynError::Validation(format!("invalid connector URL: {error}")))?;
        let relative = if path.is_empty() { "" } else { path };
        let joined = base.join(relative).map_err(|error| {
            VexelynError::Validation(format!("invalid connector path: {error}"))
        })?;
        if joined.host_str() != base.host_str() || joined.scheme() != base.scheme() {
            return Err(VexelynError::Forbidden(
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
            .map_err(|_| VexelynError::Validation("invalid HTTP method".to_owned()))?;
        let token = self.auth_token(config).await?;
        if let Some(body) = &body {
            if body.len() > self.max_bytes {
                return Err(VexelynError::Validation(
                    "request body too large".to_owned(),
                ));
            }
        }
        let retryable = matches!(method.as_str(), "GET" | "HEAD");
        let attempts: usize = if retryable { 3 } else { 1 };
        let mut response = None;
        let mut last_error = None;
        for attempt in 0..attempts {
            let mut request = client.request(method.clone(), url.clone());
            if let Some(token) = &token {
                match config.auth_header.as_deref() {
                    Some(header)
                        if !header.trim().is_empty()
                            && !header.contains('\n')
                            && !header.contains('\r') =>
                    {
                        request = request.header(header, token.clone());
                    }
                    Some(_) => {
                        return Err(VexelynError::Validation(
                            "connector auth header is invalid".to_owned(),
                        ));
                    }
                    None => {
                        request = request.bearer_auth(token.clone());
                    }
                }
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
                    return Err(VexelynError::Validation(
                        "HTTP header value contains a newline".to_owned(),
                    ));
                }
                request = request.header(key, value);
            }
            if let Some(body) = &body {
                request = request.body(body.clone());
            }
            match request.send().await {
                Ok(candidate) => {
                    let status = candidate.status().as_u16();
                    if retryable && attempt + 1 < attempts && matches!(status, 502..=504) {
                        tokio::time::sleep(std::time::Duration::from_millis(
                            100 * (attempt as u64 + 1),
                        ))
                        .await;
                        continue;
                    }
                    response = Some(candidate);
                    break;
                }
                Err(error) => {
                    last_error = Some(error);
                    if retryable && attempt + 1 < attempts {
                        tokio::time::sleep(std::time::Duration::from_millis(
                            100 * (attempt as u64 + 1),
                        ))
                        .await;
                        continue;
                    }
                }
            }
        }
        let response = response.ok_or_else(|| {
            VexelynError::Tool(format!(
                "connector request failed: {}",
                last_error
                    .map(|error| error.to_string())
                    .unwrap_or_else(|| "no response".to_owned())
            ))
        })?;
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
                .map_err(|error| VexelynError::Tool(format!("connector read failed: {error}")))?;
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

impl ConnectorManager {
    /// Enable/disable a connector without touching any other field.
    pub async fn set_enabled(&self, id: &str, enabled: bool) -> Result<ConnectorView> {
        let mut config = self.load(id).await?;
        config.enabled = enabled;
        config.status = if enabled {
            config.status
        } else {
            "disabled".to_owned()
        };
        self.save(&config).await?;
        Ok(ConnectorView::from_config(&config))
    }

    /// Point a connector at a Vault secret (API key or OAuth token set).
    pub async fn set_auth_ref(&self, id: &str, auth_ref: Option<String>) -> Result<ConnectorView> {
        let mut config = self.load(id).await?;
        config.auth_ref = auth_ref;
        self.save(&config).await?;
        Ok(ConnectorView::from_config(&config))
    }
}
