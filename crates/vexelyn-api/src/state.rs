use crate::backups::BackupService;
use crate::terminal::TerminalManager;
use base64::Engine;
use rand::RngCore;
use rand::rngs::OsRng;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::broadcast;
use vexelyn_automation::scheduler::Scheduler;
use vexelyn_automation::workflow::WorkflowEngine;
use vexelyn_connectors::manager::ConnectorManager;
use vexelyn_domain::config::AppConfig;
use vexelyn_domain::error::Result;
use vexelyn_domain::events::EventEnvelope;
use vexelyn_domain::workspace::Workspace;
use vexelyn_mcp::manager::McpManager;
use vexelyn_notify::manager::NotificationManager;
use vexelyn_plugins::manager::PluginManager;
use vexelyn_plugins::marketplace::MarketplaceManager;
use vexelyn_runtime::agent::AgentRuntime;
use vexelyn_runtime::mission::MissionExecutor;
use vexelyn_runtime::provider::{ModelRouter, ProviderRegistry};
use vexelyn_runtime::tools::{NativeToolConfig, ToolExecutor, ToolRegistry, native_registry};
use vexelyn_store::Database;
use vexelyn_trust::{ApprovalService, AuditService, PolicyEngineService, VaultService};
use vexelyn_world::browser::{BrowserConfig, BrowserManager};
use vexelyn_world::computer::{ComputerConfig, ComputerManager};

pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: Database,
    pub workspace: Workspace,
    pub vault: Arc<VaultService>,
    pub policy: Arc<PolicyEngineService>,
    pub approvals: Arc<ApprovalService>,
    pub audit: AuditService,
    pub registry: Arc<ProviderRegistry>,
    pub router: Arc<ModelRouter>,
    pub tools: Arc<ToolExecutor>,
    pub agents: Arc<AgentRuntime>,
    pub missions: Arc<MissionExecutor>,
    pub workflows: Arc<WorkflowEngine>,
    pub scheduler: Arc<Scheduler>,
    pub browser: Arc<BrowserManager>,
    pub computer: Arc<ComputerManager>,
    pub mcp: Arc<McpManager>,
    pub connectors: Arc<ConnectorManager>,
    pub websockets: Arc<vexelyn_connectors::WebSocketManager>,
    pub ssh: Arc<vexelyn_connectors::SshManager>,
    pub plugins: Arc<PluginManager>,
    pub notifier: Arc<NotificationManager>,
    pub marketplace: Arc<MarketplaceManager>,
    pub backups: Arc<BackupService>,
    pub terminals: Arc<TerminalManager>,
    pub events: broadcast::Sender<EventEnvelope>,
    pub token: String,
    pub started_at: Instant,
}

impl AppState {
    pub async fn reload_providers(&self) -> Result<usize> {
        self.registry.rebuild(&self.db, &self.vault).await
    }

    pub async fn emit(&self, event: EventEnvelope) -> Result<()> {
        let stored = self.db.append_event(&event).await?;
        let _ = self.events.send(stored.clone());
        let notifier = self.notifier.clone();
        tokio::spawn(async move {
            notifier.dispatch(&stored).await;
        });
        Ok(())
    }
}

async fn auto_unlock_vault(vault: &VaultService) {
    if vault.is_unlocked().await {
        return;
    }
    let Some(passphrase) = vault_passphrase() else {
        return;
    };
    let passphrase = passphrase.trim_end_matches(['\r', '\n']);
    if passphrase.is_empty() {
        return;
    }
    match vault.unlock(passphrase).await {
        Ok(()) => tracing::info!("vault auto-unlocked from local credential"),
        Err(error) => tracing::warn!(%error, "vault auto-unlock failed"),
    }
}

fn vault_passphrase() -> Option<String> {
    if let Some(directory) = std::env::var_os("CREDENTIALS_DIRECTORY") {
        let path = std::path::Path::new(&directory).join("vexelyn-vault");
        if let Ok(value) = std::fs::read_to_string(path) {
            return Some(value);
        }
    }
    if let Some(path) = std::env::var_os("VEXELYN_VAULT_PASSPHRASE_FILE") {
        if let Ok(value) = std::fs::read_to_string(path) {
            return Some(value);
        }
    }
    std::env::var("VEXELYN_VAULT_PASSPHRASE").ok()
}

pub async fn build_state(config: AppConfig) -> Result<Arc<AppState>> {
    build_state_with_workspace(config, None).await
}

pub async fn build_state_with_workspace(
    config: AppConfig,
    selected_workspace: Option<Workspace>,
) -> Result<Arc<AppState>> {
    config.validate()?;
    config.ensure_directories()?;
    let db = Database::connect(&config.storage.database_path).await?;
    let workspace = match selected_workspace {
        Some(workspace) => workspace,
        None => db.ensure_workspace("Personal").await?,
    };
    let policy = Arc::new(PolicyEngineService::new(
        db.clone(),
        config.security.approval_mode,
        config.security.host_computer_enabled,
    ));
    policy.seed_builtin_policies(&workspace.id).await?;
    let approvals = Arc::new(ApprovalService::new(db.clone(), 30));
    let audit = AuditService::new(db.clone());
    let vault = Arc::new(VaultService::new(
        db.clone(),
        config.security.vault_auto_lock_minutes,
    ));
    let registry = Arc::new(ProviderRegistry::new());
    auto_unlock_vault(&vault).await;
    let _ = registry.rebuild(&db, &vault).await;
    let router = Arc::new(ModelRouter::new(registry.clone()));
    let allowed_roots = if config.security.allowed_file_roots.is_empty() {
        vec![dirs_home()]
    } else {
        config.security.allowed_file_roots.clone()
    };
    let tool_config = NativeToolConfig {
        workspace_id: workspace.id.clone(),
        allowed_roots: allowed_roots.clone(),
        allow_private_http: config.security.allow_private_http,
        searxng_url: config.web.searxng_url.clone(),
        ..Default::default()
    };
    let browser = Arc::new(BrowserManager::new(BrowserConfig::from_app(&config)));
    let computer = Arc::new(ComputerManager::new(ComputerConfig {
        data_dir: config.storage.data_dir.join("computer"),
        width: 1280,
        height: 800,
        max_sessions: config.computer.max_sessions as usize,
        allow_host: config.security.host_computer_enabled,
        remote_host: config.computer.remote_host.clone(),
        remote_user: config.computer.remote_user.clone(),
        remote_port: config.computer.remote_port,
    }));
    let mcp = Arc::new(McpManager::new(
        db.clone(),
        vault.clone(),
        workspace.id.to_string(),
    ));
    let connectors = Arc::new(ConnectorManager::new(
        db.clone(),
        vault.clone(),
        workspace.id.to_string(),
        config.security.allow_private_http,
    ));
    let websockets = Arc::new(vexelyn_connectors::WebSocketManager::new(
        db.clone(),
        vault.clone(),
        workspace.id.to_string(),
        config.security.allow_private_http,
    ));
    let ssh = Arc::new(vexelyn_connectors::SshManager::new(
        db.clone(),
        vault.clone(),
        workspace.id.to_string(),
    ));
    let plugins = Arc::new(PluginManager::new(
        db.clone(),
        workspace.id.to_string(),
        config.storage.data_dir.clone(),
    ));
    plugins.enable_autonomous_watchdog();
    let backups = Arc::new(BackupService::new(
        db.clone(),
        config.storage.backups_dir.clone(),
        config.storage.max_backups,
    ));
    let backup_worker = backups.clone();
    let backup_hours = config.storage.backup_interval_hours;
    tokio::spawn(async move {
        backup_worker.worker_loop(backup_hours).await;
    });
    let marketplace = Arc::new(MarketplaceManager::new(
        plugins.clone(),
        &config.storage.data_dir,
        config.security.allow_private_http,
    ));
    let notifier = Arc::new(NotificationManager::new(
        db.clone(),
        vault.clone(),
        workspace.id.clone(),
        config.security.allow_private_http,
    ));
    let notifier_worker = notifier.clone();
    tokio::spawn(async move {
        notifier_worker
            .worker_loop(std::time::Duration::from_secs(10))
            .await;
    });
    let mut tool_registry: ToolRegistry =
        native_registry(tool_config, db.clone(), Some(vault.clone()));
    for tool in vexelyn_world::browser::tools(browser.clone()) {
        tool_registry.register(tool);
    }
    for tool in vexelyn_world::computer::tools(computer.clone()) {
        tool_registry.register(tool);
    }
    for tool in vexelyn_mcp::mcp_tools(mcp.clone()) {
        tool_registry.register(tool);
    }
    for tool in vexelyn_connectors::connector_tools(connectors.clone()) {
        tool_registry.register(tool);
    }
    for tool in vexelyn_plugins::plugin_tools(plugins.clone()) {
        tool_registry.register(tool);
    }
    let delegate_handle = Arc::new(std::sync::OnceLock::new());
    tool_registry.register(std::sync::Arc::new(
        vexelyn_runtime::tools::AgentDelegateTool::new(db.clone(), delegate_handle.clone()),
    ));
    tool_registry.register(std::sync::Arc::new(vexelyn_mcp::tool::McpCallTool::new(
        mcp.clone(),
        db.clone(),
        workspace.id.clone(),
    )));
    let tools = Arc::new(ToolExecutor::new(
        Arc::new(tool_registry),
        policy.clone(),
        approvals.clone(),
        workspace.id.clone(),
    ));
    let (events, _) = broadcast::channel(4096);
    let agents = Arc::new(AgentRuntime::new(
        db.clone(),
        router.clone(),
        tools.clone(),
        approvals.clone(),
        workspace.id.clone(),
        events.clone(),
    ));
    let _ = delegate_handle.set(agents.clone());
    let missions = Arc::new(
        MissionExecutor::new(db.clone(), router.clone(), agents.clone(), events.clone())
            .with_roots(allowed_roots.clone()),
    );
    let workflows = Arc::new(WorkflowEngine::new(
        db.clone(),
        tools.clone(),
        router.clone(),
        agents.clone(),
        approvals.clone(),
        events.clone(),
        workspace.id.clone(),
    ));
    let scheduler = Arc::new(Scheduler::new(
        db.clone(),
        workflows.clone(),
        missions.clone(),
        events.clone(),
        workspace.id.clone(),
    ));
    let terminals = Arc::new(TerminalManager::new(
        db.clone(),
        workspace.id.to_string(),
        &config,
    ));
    let token = load_or_create_token(&config)?;
    let state = Arc::new(AppState {
        config: Arc::new(config),
        db,
        workspace,
        vault,
        policy,
        approvals,
        audit,
        registry,
        router,
        tools,
        agents,
        missions,
        workflows,
        scheduler,
        browser,
        computer,
        mcp,
        connectors,
        websockets,
        ssh,
        plugins,
        notifier,
        marketplace,
        backups,
        terminals,
        events,
        token,
        started_at: Instant::now(),
    });
    let _ = state
        .db
        .recover_interrupted_work()
        .await
        .map_err(|error| tracing::warn!(%error, "interrupted work recovery failed"));
    let _ = state
        .emit(EventEnvelope::new(
            state.workspace.id.clone(),
            "server.started",
            serde_json::json!({
                "version": vexelyn_domain::VERSION,
                "workspace": state.workspace.name,
            }),
        ))
        .await;
    Ok(state)
}

fn dirs_home() -> std::path::PathBuf {
    std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn load_or_create_token(config: &AppConfig) -> Result<String> {
    if let Ok(token) = std::env::var("VEXELYN_AUTH_TOKEN") {
        if token.len() >= 16 {
            return Ok(token);
        }
    }
    let path = config.storage.data_dir.join("api-token");
    if path.exists() {
        let token = std::fs::read_to_string(&path)?;
        let token = token.trim().to_owned();
        if token.len() >= 16 {
            return Ok(token);
        }
    }
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&path, &token)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn state_builds_in_a_temp_data_dir() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = AppConfig::default();
        config.storage.data_dir = dir.path().to_path_buf();
        config.storage.database_path = dir.path().join("vexelyn.db");
        config.storage.backups_dir = dir.path().join("backups");
        config.computer.session_root = dir.path().join("sessions");
        config.security.require_auth = true;
        let state = build_state(config).await.unwrap();
        assert_eq!(state.workspace.name, "Personal");
        assert!(state.token.len() >= 16);
        assert!(state.db.health().await.is_ok());
    }
}
