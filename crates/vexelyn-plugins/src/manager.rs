use base64::Engine;
use chrono::{DateTime, Utc};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_mcp::client::{McpServerConfig, McpTool, McpTransport};
use vexelyn_store::Database;

const ALLOWED_PERMISSIONS: &[&str] = &[
    "network",
    "filesystem:read",
    "filesystem:write",
    "secrets",
    "computer",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginManifest {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    pub entrypoint: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default = "default_protocol")]
    pub protocol: String,
    /// Security profile: restricted, standard, trusted or development.
    #[serde(default = "default_profile")]
    pub profile: String,
    #[serde(default)]
    pub quotas: PluginQuotas,
}

fn default_profile() -> String {
    "standard".to_owned()
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PluginQuotas {
    #[serde(default)]
    pub max_memory_mb: Option<u64>,
    #[serde(default)]
    pub max_cpu_seconds: Option<u64>,
    #[serde(default)]
    pub init_timeout_seconds: Option<u64>,
    #[serde(default)]
    pub max_runtime_seconds: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectiveQuotas {
    pub profile: String,
    pub max_memory_mb: Option<u64>,
    pub max_cpu_seconds: Option<u64>,
    pub init_timeout_seconds: u64,
    pub max_runtime_seconds: Option<u64>,
    pub network: bool,
    pub writable_files: bool,
}

pub fn effective_quotas(manifest: &PluginManifest) -> EffectiveQuotas {
    let profile = manifest.profile.as_str();
    let (memory, cpu, init, runtime, network, writable) = match profile {
        "restricted" => (Some(192), Some(30), 10, Some(300), false, false),
        "trusted" => (Some(1024), Some(600), 20, None, true, true),
        "development" => (Some(1024), Some(300), 20, None, true, true),
        _ => (Some(512), Some(300), 15, None, true, true),
    };
    EffectiveQuotas {
        profile: if matches!(profile, "restricted" | "trusted" | "development") {
            profile.to_owned()
        } else {
            "standard".to_owned()
        },
        max_memory_mb: manifest.quotas.max_memory_mb.or(memory),
        max_cpu_seconds: manifest.quotas.max_cpu_seconds.or(cpu),
        init_timeout_seconds: manifest.quotas.init_timeout_seconds.unwrap_or(init),
        max_runtime_seconds: manifest.quotas.max_runtime_seconds.or(runtime),
        network: network
            && manifest
                .permissions
                .iter()
                .any(|permission| permission == "network"),
        writable_files: writable
            && manifest
                .permissions
                .iter()
                .any(|permission| permission == "filesystem:write"),
    }
}

fn default_protocol() -> String {
    "mcp-stdio".to_owned()
}

impl PluginManifest {
    fn validate(&self) -> Result<()> {
        if self.name.is_empty()
            || !self
                .name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        {
            return Err(VexelynError::Validation(
                "plugin name must contain only letters, digits, '-', '_' or '.'".to_owned(),
            ));
        }
        if self.version.trim().is_empty() {
            return Err(VexelynError::Validation(
                "plugin version is required".to_owned(),
            ));
        }
        if !matches!(
            self.profile.as_str(),
            "restricted" | "standard" | "trusted" | "development"
        ) {
            return Err(VexelynError::Validation(format!(
                "unknown plugin profile '{}'",
                self.profile
            )));
        }
        if let Some(value) = self.quotas.max_memory_mb {
            if !(16..=8192).contains(&value) {
                return Err(VexelynError::Validation(
                    "max_memory_mb must be between 16 and 8192".to_owned(),
                ));
            }
        }
        if let Some(value) = self.quotas.max_cpu_seconds {
            if !(1..=3600).contains(&value) {
                return Err(VexelynError::Validation(
                    "max_cpu_seconds must be between 1 and 3600".to_owned(),
                ));
            }
        }
        if let Some(value) = self.quotas.max_runtime_seconds {
            if !(1..=86_400).contains(&value) {
                return Err(VexelynError::Validation(
                    "max_runtime_seconds must be between 1 and 86400".to_owned(),
                ));
            }
        }
        if self.protocol != "mcp-stdio" {
            return Err(VexelynError::Unsupported(format!(
                "plugin protocol '{}' is not supported; use mcp-stdio",
                self.protocol
            )));
        }
        let entrypoint = Path::new(&self.entrypoint);
        if entrypoint.is_absolute()
            || entrypoint
                .components()
                .any(|component| matches!(component, std::path::Component::ParentDir))
        {
            return Err(VexelynError::Validation(
                "plugin entrypoint must be a relative path without '..'".to_owned(),
            ));
        }
        for permission in &self.permissions {
            if !ALLOWED_PERMISSIONS.contains(&permission.as_str()) {
                return Err(VexelynError::Validation(format!(
                    "unknown plugin permission: {permission}"
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginRecord {
    pub id: String,
    pub manifest: PluginManifest,
    pub install_dir: PathBuf,
    pub checksum: String,
    #[serde(default)]
    pub signed: bool,
    #[serde(default)]
    pub signer: Option<String>,
    pub enabled: bool,
    pub status: String,
    pub tools: Vec<McpTool>,
    pub last_error: Option<String>,
    pub installed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginView {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub permissions: Vec<String>,
    pub enabled: bool,
    pub status: String,
    pub tools: Vec<McpTool>,
    pub last_error: Option<String>,
    pub installed_at: DateTime<Utc>,
    pub checksum: String,
    pub signed: bool,
    pub signer: Option<String>,
    #[serde(default)]
    pub revoked: bool,
    pub sandbox: String,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub quotas: serde_json::Value,
    #[serde(default)]
    pub enforced: serde_json::Value,
}

impl PluginView {
    fn from_record(record: &PluginRecord, running: bool) -> Self {
        Self {
            id: record.id.clone(),
            name: record.manifest.name.clone(),
            version: record.manifest.version.clone(),
            description: record.manifest.description.clone(),
            permissions: record.manifest.permissions.clone(),
            enabled: record.enabled,
            status: if running {
                "running".to_owned()
            } else if record.enabled {
                record.status.clone()
            } else {
                "disabled".to_owned()
            },
            tools: record.tools.clone(),
            last_error: record.last_error.clone(),
            installed_at: record.installed_at,
            checksum: record.checksum.clone(),
            signed: record.signed,
            signer: record.signer.clone(),
            revoked: false,
            sandbox: if sandbox_available() {
                "bubblewrap".to_owned()
            } else {
                "unavailable".to_owned()
            },
            profile: record.manifest.profile.clone(),
            quotas: serde_json::to_value(&record.manifest.quotas).unwrap_or_default(),
            enforced: {
                let effective = effective_quotas(&record.manifest);
                serde_json::json!({
                    "profile": effective.profile,
                    "max_memory_mb": effective.max_memory_mb,
                    "max_cpu_seconds": effective.max_cpu_seconds,
                    "init_timeout_seconds": effective.init_timeout_seconds,
                    "max_runtime_seconds": effective.max_runtime_seconds,
                    "network": effective.network,
                    "writable_files": effective.writable_files,
                    "mechanism": "prlimit + bubblewrap namespaces",
                })
            },
        }
    }
}

pub struct PluginManager {
    runtime_deadlines: tokio::sync::Mutex<std::collections::HashMap<String, std::time::Instant>>,
    watchdog_self: std::sync::OnceLock<std::sync::Weak<PluginManager>>,
    db: Database,
    workspace_id: String,
    data_dir: PathBuf,
    clients: RwLock<HashMap<String, Arc<vexelyn_mcp::client::McpClient>>>,
    trusted_keys: RwLock<Vec<String>>,
    revoked_keys: RwLock<Vec<String>>,
    revoked_checksums: RwLock<Vec<String>>,
}

impl PluginManager {
    pub fn new(db: Database, workspace_id: String, data_dir: PathBuf) -> Self {
        let data_dir = data_dir.join("plugins");
        let trusted_keys = std::fs::read_to_string(data_dir.join("trusted-keys.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default();
        let revoked_keys = std::fs::read_to_string(data_dir.join("revoked-keys.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default();
        let revoked_checksums = std::fs::read_to_string(data_dir.join("revoked-checksums.json"))
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
            .unwrap_or_default();
        Self {
            runtime_deadlines: tokio::sync::Mutex::new(std::collections::HashMap::new()),
            watchdog_self: std::sync::OnceLock::new(),
            db,
            workspace_id,
            data_dir,
            clients: RwLock::new(HashMap::new()),
            trusted_keys: RwLock::new(trusted_keys),
            revoked_keys: RwLock::new(revoked_keys),
            revoked_checksums: RwLock::new(revoked_checksums),
        }
    }

    pub async fn list(&self) -> Result<Vec<PluginView>> {
        let values = self.db.list_plugins().await?;
        let clients = self.clients.read().await;
        let revoked = self.revoked_keys.read().await;
        let revoked_sums = self.revoked_checksums.read().await;
        let mut views: Vec<PluginView> = values
            .into_iter()
            .filter_map(|value| serde_json::from_value::<PluginRecord>(value).ok())
            .map(|record| PluginView::from_record(&record, clients.contains_key(&record.id)))
            .collect();
        for view in &mut views {
            view.revoked = revoked_sums.contains(&view.checksum)
                || view
                    .signer
                    .as_ref()
                    .is_some_and(|signer| revoked.contains(signer));
        }
        Ok(views)
    }

    pub async fn trusted_keys(&self) -> Vec<String> {
        self.trusted_keys.read().await.clone()
    }

    pub async fn revoked_keys(&self) -> Vec<String> {
        self.revoked_keys.read().await.clone()
    }

    pub async fn revoked_checksums(&self) -> Vec<String> {
        self.revoked_checksums.read().await.clone()
    }

    pub async fn revoke_checksum(&self, checksum: &str) -> Result<()> {
        let checksum = normalize_checksum(checksum)?;
        let mut revoked = self.revoked_checksums.write().await;
        if !revoked.contains(&checksum) {
            revoked.push(checksum);
            self.persist_key_list("revoked-checksums.json", &revoked)
                .await?;
        }
        Ok(())
    }

    pub async fn unrevoke_checksum(&self, checksum: &str) -> Result<()> {
        let checksum = normalize_checksum(checksum)?;
        let mut revoked = self.revoked_checksums.write().await;
        revoked.retain(|existing| existing != &checksum);
        self.persist_key_list("revoked-checksums.json", &revoked)
            .await
    }

    pub async fn revoke_key(&self, public_key: &str) -> Result<()> {
        let key = normalize_public_key(public_key)?;
        let mut revoked = self.revoked_keys.write().await;
        if !revoked.contains(&key) {
            revoked.push(key);
            self.persist_key_list("revoked-keys.json", &revoked).await?;
        }
        Ok(())
    }

    pub async fn unrevoke_key(&self, public_key: &str) -> Result<()> {
        let key = normalize_public_key(public_key)?;
        let mut revoked = self.revoked_keys.write().await;
        revoked.retain(|existing| existing != &key);
        self.persist_key_list("revoked-keys.json", &revoked).await
    }

    async fn persist_key_list(&self, file: &str, keys: &[String]) -> Result<()> {
        tokio::fs::create_dir_all(&self.data_dir).await?;
        let path = self.data_dir.join(file);
        tokio::fs::write(&path, serde_json::to_vec_pretty(keys)?).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub async fn trust_key(&self, public_key: &str) -> Result<()> {
        let key = normalize_public_key(public_key)?;
        if self.revoked_keys.read().await.contains(&key) {
            return Err(VexelynError::Forbidden(
                "plugin key is revoked; unrevoke it before trusting".to_owned(),
            ));
        }
        let mut keys = self.trusted_keys.write().await;
        if !keys.contains(&key) {
            keys.push(key);
            self.persist_trusted_keys(&keys).await?;
        }
        Ok(())
    }

    pub async fn untrust_key(&self, public_key: &str) -> Result<()> {
        let key = normalize_public_key(public_key)?;
        let mut keys = self.trusted_keys.write().await;
        keys.retain(|existing| existing != &key);
        self.persist_trusted_keys(&keys).await
    }

    async fn persist_trusted_keys(&self, keys: &[String]) -> Result<()> {
        self.persist_key_list("trusted-keys.json", keys).await
    }

    pub async fn verify_external(&self, message: &[u8], encoded: &str) -> Result<String> {
        self.verify_detached(message, encoded).await
    }

    async fn verify_detached(&self, message: &[u8], encoded: &str) -> Result<String> {
        let raw = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|_| VexelynError::Validation("plugin.sig is not valid base64".to_owned()))?;
        let signature = Signature::from_slice(&raw)
            .map_err(|_| VexelynError::Validation("plugin.sig has the wrong length".to_owned()))?;
        let keys = self.trusted_keys.read().await;
        if keys.is_empty() {
            return Err(VexelynError::Forbidden(
                "plugin is signed but no trusted plugin key is configured".to_owned(),
            ));
        }
        for key in keys.iter() {
            if self.revoked_keys.read().await.contains(key) {
                continue;
            }
            let bytes = hex::decode(key)
                .map_err(|_| VexelynError::Internal("invalid trusted key".to_owned()))?;
            let array: [u8; 32] = bytes
                .try_into()
                .map_err(|_| VexelynError::Internal("invalid trusted key".to_owned()))?;
            let verifying = VerifyingKey::from_bytes(&array)
                .map_err(|_| VexelynError::Internal("invalid trusted key".to_owned()))?;
            if verifying.verify(message, &signature).is_ok() {
                return Ok(key.clone());
            }
        }
        Err(VexelynError::Forbidden(
            "plugin signature does not match any trusted key".to_owned(),
        ))
    }

    pub async fn install(&self, source: &Path) -> Result<PluginView> {
        let source = source.canonicalize().map_err(|error| {
            VexelynError::Validation(format!("plugin source is not accessible: {error}"))
        })?;
        if !source.is_dir() {
            return Err(VexelynError::Validation(
                "plugin source must be a directory".to_owned(),
            ));
        }
        let manifest_path = source.join("plugin.json");
        let raw_manifest = std::fs::read_to_string(&manifest_path).map_err(|error| {
            VexelynError::Validation(format!("cannot read plugin.json: {error}"))
        })?;
        let manifest: PluginManifest = serde_json::from_str(&raw_manifest)
            .map_err(|error| VexelynError::Validation(format!("invalid plugin.json: {error}")))?;
        manifest.validate()?;
        let source_entry = source.join(&manifest.entrypoint);
        let entry = source_entry.canonicalize().map_err(|error| {
            VexelynError::Validation(format!("plugin entrypoint is not accessible: {error}"))
        })?;
        if !entry.starts_with(&source) || !entry.is_file() {
            return Err(VexelynError::Forbidden(
                "plugin entrypoint escapes the plugin directory".to_owned(),
            ));
        }
        let checksum = checksum(&manifest_path, &entry)?;
        if self.revoked_checksums.read().await.contains(&checksum) {
            return Err(VexelynError::Forbidden(
                "plugin artifact checksum is revoked".to_owned(),
            ));
        }
        let signature_path = source.join("plugin.sig");
        let (signed, signer) = if signature_path.exists() {
            let signature = std::fs::read_to_string(&signature_path)?;
            let signer = self
                .verify_detached(checksum.as_bytes(), signature.trim())
                .await?;
            (true, Some(signer))
        } else {
            (false, None)
        };
        let id = uuid::Uuid::now_v7().to_string();
        let install_dir = self.data_dir.join(&id);
        if install_dir.starts_with(&source) {
            return Err(VexelynError::Validation(
                "cannot install a plugin into its own source directory".to_owned(),
            ));
        }
        tokio::fs::create_dir_all(&install_dir).await?;
        copy_dir(&source, &install_dir)?;
        let installed_entry = install_dir.join(&manifest.entrypoint);
        if !installed_entry.is_file() {
            let _ = tokio::fs::remove_dir_all(&install_dir).await;
            return Err(VexelynError::Validation(
                "installed plugin entrypoint is missing".to_owned(),
            ));
        }
        let record = PluginRecord {
            id,
            manifest,
            install_dir,
            checksum,
            signed,
            signer,
            enabled: false,
            status: "installed".to_owned(),
            tools: Vec::new(),
            last_error: None,
            installed_at: Utc::now(),
        };
        self.save(&record).await?;
        Ok(PluginView::from_record(&record, false))
    }

    pub async fn get(&self, id: &str) -> Result<PluginView> {
        let record = self.load(id).await?;
        let running = self.clients.read().await.contains_key(id);
        let revoked = self.revoked_keys.read().await;
        let revoked_sums = self.revoked_checksums.read().await;
        let mut view = PluginView::from_record(&record, running);
        view.revoked = revoked_sums.contains(&record.checksum)
            || record
                .signer
                .as_ref()
                .is_some_and(|signer| revoked.contains(signer));
        Ok(view)
    }

    async fn load(&self, id: &str) -> Result<PluginRecord> {
        let value = self.db.get_plugin(id).await?;
        serde_json::from_value(value)
            .map_err(|error| VexelynError::Storage(format!("invalid plugin: {error}")))
    }

    async fn save(&self, record: &PluginRecord) -> Result<()> {
        self.db
            .save_plugin(
                &record.id,
                &self.workspace_id,
                &record.manifest.name,
                &record.manifest.version,
                record.enabled,
                &record.status,
                &serde_json::to_value(record)?,
            )
            .await
    }

    pub async fn enable(&self, id: &str) -> Result<PluginView> {
        let mut record = self.load(id).await?;
        record.enabled = true;
        record.status = "installed".to_owned();
        self.save(&record).await?;
        Ok(PluginView::from_record(&record, false))
    }

    pub async fn disable(&self, id: &str) -> Result<PluginView> {
        if let Some(client) = self.clients.write().await.remove(id) {
            let _ = client.close().await;
        }
        let mut record = self.load(id).await?;
        record.enabled = false;
        record.status = "disabled".to_owned();
        self.save(&record).await?;
        Ok(PluginView::from_record(&record, false))
    }

    /// Arm the autonomous runtime watchdog (called once the manager lives in an
    /// Arc, e.g. in AppState). Without it, runtime limits are only checked on
    /// calls, which is explicitly reported in the plugin view.
    pub fn enable_autonomous_watchdog(self: &Arc<Self>) {
        let _ = self.watchdog_self.set(Arc::downgrade(self));
    }

    async fn stop_expired(&self, id: &str) {
        let expired = {
            let mut deadlines = self.runtime_deadlines.lock().await;
            match deadlines.get(id).copied() {
                Some(deadline) if std::time::Instant::now() >= deadline => {
                    deadlines.remove(id);
                    true
                }
                _ => false,
            }
        };
        if !expired {
            return;
        }
        if let Some(client) = self.clients.write().await.remove(id) {
            let _ = client.close().await;
        }
        if let Ok(mut record) = self.load(id).await {
            if record.status == "running" {
                record.status = "error".to_owned();
                record.last_error =
                    Some("max_runtime_seconds quota exceeded (autonomous watchdog)".to_owned());
                let _ = self.save(&record).await;
            }
        }
    }

    pub async fn start(&self, id: &str) -> Result<PluginView> {
        let mut record = self.load(id).await?;
        if !record.enabled {
            return Err(VexelynError::Conflict(
                "enable the plugin before starting it".to_owned(),
            ));
        }
        verify_checksum(&record)?;
        if self
            .revoked_checksums
            .read()
            .await
            .contains(&record.checksum)
        {
            return Err(VexelynError::Forbidden(
                "plugin artifact checksum is revoked".to_owned(),
            ));
        }
        if let Some(signer) = &record.signer {
            if self.revoked_keys.read().await.contains(signer) {
                return Err(VexelynError::Forbidden(
                    "plugin signer key is revoked".to_owned(),
                ));
            }
        }
        if !sandbox_available() {
            return Err(VexelynError::Unsupported(
                "bubblewrap (bwrap) is required to start plugins; refusing to run one unsandboxed"
                    .to_owned(),
            ));
        }
        let (command, args) = sandbox_command(&record)?;
        let config = McpServerConfig {
            id: record.id.clone(),
            name: record.manifest.name.clone(),
            transport: McpTransport::Stdio,
            command: Some(command),
            args,
            cwd: Some(record.install_dir.to_string_lossy().to_string()),
            env: Default::default(),
            endpoint: None,
            enabled: true,
            status: "running".to_owned(),
            tools: Vec::new(),
            allowed_tools: Vec::new(),
            last_error: None,
        };
        let init_timeout = effective_quotas(&record.manifest).init_timeout_seconds;
        let client = match tokio::time::timeout(
            std::time::Duration::from_secs(init_timeout),
            vexelyn_mcp::client::McpClient::connect(config, Default::default()),
        )
        .await
        {
            Err(_) => {
                record.status = "error".to_owned();
                record.last_error = Some("plugin initialization timeout".to_owned());
                self.save(&record).await?;
                return Err(VexelynError::Tool(
                    "plugin initialization timeout".to_owned(),
                ));
            }
            Ok(Ok(client)) => client,
            Ok(Err(error)) => {
                record.status = "error".to_owned();
                record.last_error = Some(error.to_string());
                self.save(&record).await?;
                return Err(error);
            }
        };
        let tools = match client.list_tools().await {
            Ok(tools) => tools,
            Err(error) => {
                let _ = client.close().await;
                record.status = "error".to_owned();
                record.last_error = Some(error.to_string());
                self.save(&record).await?;
                return Err(error);
            }
        };
        record.tools = tools.clone();
        record.status = "running".to_owned();
        record.last_error = None;
        self.save(&record).await?;
        self.clients
            .write()
            .await
            .insert(record.id.clone(), Arc::new(client));
        if let Some(seconds) = effective_quotas(&record.manifest).max_runtime_seconds {
            self.runtime_deadlines.lock().await.insert(
                record.id.clone(),
                std::time::Instant::now() + std::time::Duration::from_secs(seconds),
            );
            if let Some(weak) = self.watchdog_self.get() {
                if let Some(manager) = weak.upgrade() {
                    let plugin_id = record.id.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
                        manager.stop_expired(&plugin_id).await;
                    });
                }
            }
        }
        Ok(PluginView::from_record(&record, true))
    }

    pub async fn stop(&self, id: &str) -> Result<PluginView> {
        self.runtime_deadlines.lock().await.remove(id);
        if let Some(client) = self.clients.write().await.remove(id) {
            let _ = client.close().await;
        }
        let mut record = self.load(id).await?;
        record.status = "installed".to_owned();
        self.save(&record).await?;
        Ok(PluginView::from_record(&record, false))
    }

    pub async fn call(
        &self,
        id: &str,
        tool: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let client = self
            .clients
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| VexelynError::Conflict("plugin is not running".to_owned()))?;
        let exceeded = {
            let deadlines = self.runtime_deadlines.lock().await;
            deadlines
                .get(id)
                .map(|deadline| std::time::Instant::now() >= *deadline)
                .unwrap_or(false)
        };
        if exceeded {
            {
                self.runtime_deadlines.lock().await.remove(id);
                let _ = self.clients.write().await.remove(id);
                let _ = client.close().await;
                let mut record = self.load(id).await?;
                record.status = "error".to_owned();
                record.last_error = Some("max_runtime_seconds quota exceeded".to_owned());
                self.save(&record).await?;
                return Err(VexelynError::Forbidden(
                    "plugin runtime quota exceeded; plugin stopped".to_owned(),
                ));
            }
        }
        client.call_tool(tool, arguments).await
    }

    pub async fn uninstall(&self, id: &str) -> Result<()> {
        if let Some(client) = self.clients.write().await.remove(id) {
            let _ = client.close().await;
        }
        let record = self.load(id).await?;
        if record.install_dir.starts_with(&self.data_dir) {
            let _ = tokio::fs::remove_dir_all(&record.install_dir).await;
        }
        self.db.delete_plugin(id).await
    }

    pub async fn close_all(&self) {
        let clients: Vec<Arc<vexelyn_mcp::client::McpClient>> = {
            let mut map = self.clients.write().await;
            map.drain().map(|(_, client)| client).collect()
        };
        for client in clients {
            let _ = client.close().await;
        }
    }
}

fn sandbox_available() -> bool {
    std::process::Command::new("bwrap")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn sandbox_command(record: &PluginRecord) -> Result<(String, Vec<String>)> {
    let dir = record.install_dir.to_string_lossy().to_string();
    let entry = record
        .install_dir
        .join(&record.manifest.entrypoint)
        .to_string_lossy()
        .to_string();
    let mut args = vec![
        "--ro-bind".to_owned(),
        "/usr".to_owned(),
        "/usr".to_owned(),
        "--ro-bind".to_owned(),
        "/etc".to_owned(),
        "/etc".to_owned(),
        "--proc".to_owned(),
        "/proc".to_owned(),
        "--dev".to_owned(),
        "/dev".to_owned(),
        "--tmpfs".to_owned(),
        "/tmp".to_owned(),
        "--die-with-parent".to_owned(),
        "--new-session".to_owned(),
        "--unshare-all".to_owned(),
        "--clearenv".to_owned(),
        "--cap-drop".to_owned(),
        "ALL".to_owned(),
        "--setenv".to_owned(),
        "HOME".to_owned(),
        "/tmp".to_owned(),
        "--setenv".to_owned(),
        "TMPDIR".to_owned(),
        "/tmp".to_owned(),
        "--chdir".to_owned(),
        dir.clone(),
        "--setenv".to_owned(),
        "PATH".to_owned(),
        "/usr/local/bin:/usr/bin:/bin".to_owned(),
    ];
    for path in ["/lib", "/lib64", "/bin"] {
        if std::path::Path::new(path).exists() {
            args.push("--ro-bind".to_owned());
            args.push(path.to_owned());
            args.push(path.to_owned());
        }
    }
    let effective = effective_quotas(&record.manifest);
    if effective.network {
        args.push("--share-net".to_owned());
    }
    if effective.writable_files {
        args.push("--bind".to_owned());
        args.push(dir);
        args.push(record.install_dir.to_string_lossy().to_string());
    } else {
        args.push("--ro-bind".to_owned());
        args.push(dir);
        args.push(record.install_dir.to_string_lossy().to_string());
    }
    args.push(entry);
    args.extend(record.manifest.args.clone());
    let limits = quota_prefix(&effective);
    if limits.is_empty() {
        return Ok(("bwrap".to_owned(), args));
    }
    let mut wrapped = limits;
    wrapped.extend(args);
    Ok(("prlimit".to_owned(), wrapped))
}

fn quota_prefix(effective: &EffectiveQuotas) -> Vec<String> {
    let mut limits = Vec::new();
    if let Some(memory) = effective.max_memory_mb {
        limits.push(format!("--as={}", memory.saturating_mul(1024 * 1024)));
    }
    if let Some(cpu) = effective.max_cpu_seconds {
        limits.push(format!("--cpu={cpu}"));
    }
    if !limits.is_empty() {
        limits.push("--".to_owned());
        limits.push("bwrap".to_owned());
    }
    limits
}

pub fn digest_directory(directory: &Path) -> Result<String> {
    let manifest_path = directory.join("plugin.json");
    let raw = std::fs::read_to_string(&manifest_path)
        .map_err(|error| VexelynError::Validation(format!("cannot read plugin.json: {error}")))?;
    let manifest: PluginManifest = serde_json::from_str(&raw)
        .map_err(|error| VexelynError::Validation(format!("invalid plugin.json: {error}")))?;
    manifest.validate()?;
    let entry = directory
        .join(&manifest.entrypoint)
        .canonicalize()
        .map_err(|error| {
            VexelynError::Validation(format!("plugin entrypoint is not accessible: {error}"))
        })?;
    if !entry.starts_with(directory) {
        return Err(VexelynError::Forbidden(
            "plugin entrypoint escapes the plugin directory".to_owned(),
        ));
    }
    checksum(&manifest_path, &entry)
}

fn normalize_checksum(checksum: &str) -> Result<String> {
    let checksum = checksum.trim().to_ascii_lowercase();
    if checksum.len() != 64
        || hex::decode(&checksum)
            .map(|bytes| bytes.len() != 32)
            .unwrap_or(true)
    {
        return Err(VexelynError::Validation(
            "plugin checksum must be 64 hex characters".to_owned(),
        ));
    }
    Ok(checksum)
}

fn normalize_public_key(public_key: &str) -> Result<String> {
    let key = public_key.trim().to_ascii_lowercase();
    if key.len() != 64
        || hex::decode(&key)
            .map(|bytes| bytes.len() != 32)
            .unwrap_or(true)
    {
        return Err(VexelynError::Validation(
            "plugin public key must be 64 hex characters".to_owned(),
        ));
    }
    Ok(key)
}

fn checksum(manifest: &Path, entry: &Path) -> Result<String> {
    let mut hasher = Sha256::new();
    hasher.update(std::fs::read(manifest)?);
    hasher.update([0u8]);
    hasher.update(std::fs::read(entry)?);
    Ok(hex::encode(hasher.finalize()))
}

fn verify_checksum(record: &PluginRecord) -> Result<()> {
    let manifest = record.install_dir.join("plugin.json");
    let entry = record.install_dir.join(&record.manifest.entrypoint);
    let actual = checksum(&manifest, &entry)?;
    if actual != record.checksum {
        return Err(VexelynError::Forbidden(
            "plugin files changed after installation; reinstall the plugin".to_owned(),
        ));
    }
    Ok(())
}

fn copy_dir(source: &Path, target: &Path) -> Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target_path = target.join(entry.file_name());
        if file_type.is_symlink() {
            return Err(VexelynError::Forbidden(
                "plugin source contains a symbolic link".to_owned(),
            ));
        }
        if file_type.is_dir() {
            std::fs::create_dir_all(&target_path)?;
            copy_dir(&entry.path(), &target_path)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &target_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod quota_tests {
    use super::*;

    fn make_manifest(profile: &str, permissions: &[&str], quotas: PluginQuotas) -> PluginManifest {
        PluginManifest {
            name: "quota-plugin".to_owned(),
            version: "1.0.0".to_owned(),
            description: String::new(),
            entrypoint: "main.py".to_owned(),
            args: Vec::new(),
            permissions: permissions
                .iter()
                .map(|value| (*value).to_owned())
                .collect(),
            protocol: "mcp-stdio".to_owned(),
            profile: profile.to_owned(),
            quotas,
        }
    }

    #[test]
    fn restricted_profile_denies_network_and_write() {
        let effective = effective_quotas(&make_manifest(
            "restricted",
            &["network", "filesystem:write"],
            PluginQuotas::default(),
        ));
        assert_eq!(effective.max_memory_mb, Some(192));
        assert_eq!(effective.max_cpu_seconds, Some(30));
        assert_eq!(effective.max_runtime_seconds, Some(300));
        assert!(!effective.network);
        assert!(!effective.writable_files);
    }

    #[test]
    fn explicit_quotas_override_profile_defaults() {
        let effective = effective_quotas(&make_manifest(
            "standard",
            &["network"],
            PluginQuotas {
                max_memory_mb: Some(1024),
                max_cpu_seconds: Some(60),
                init_timeout_seconds: Some(5),
                max_runtime_seconds: Some(10),
            },
        ));
        assert_eq!(effective.profile, "standard");
        assert_eq!(effective.max_memory_mb, Some(1024));
        assert_eq!(effective.max_cpu_seconds, Some(60));
        assert_eq!(effective.init_timeout_seconds, 5);
        assert_eq!(effective.max_runtime_seconds, Some(10));
        assert!(effective.network);
    }

    #[test]
    fn quota_prefix_builds_prlimit_arguments() {
        let effective = effective_quotas(&make_manifest(
            "standard",
            &[],
            PluginQuotas {
                max_memory_mb: Some(64),
                max_cpu_seconds: Some(15),
                init_timeout_seconds: None,
                max_runtime_seconds: None,
            },
        ));
        let prefix = quota_prefix(&effective);
        assert_eq!(prefix[0], "--as=67108864");
        assert_eq!(prefix[1], "--cpu=15");
        assert_eq!(prefix[2], "--");
        assert_eq!(prefix[3], "bwrap");
    }

    #[test]
    fn invalid_quotas_are_rejected() {
        let manifest = make_manifest(
            "standard",
            &[],
            PluginQuotas {
                max_memory_mb: Some(4),
                ..PluginQuotas::default()
            },
        );
        assert!(manifest.validate().is_err());
        let manifest = make_manifest("super-admin", &[], PluginQuotas::default());
        assert!(manifest.validate().is_err());
    }
}
