use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use vexelyn_domain::config::AppConfig;

mod mcp_server;

#[derive(Parser, Debug)]
#[command(
    name = "vexelyn",
    version,
    about = "VEXELYN — local-first autonomous AI agents"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Start the local server in the background.
    Start {
        #[arg(long)]
        foreground: bool,
        #[arg(long)]
        port: Option<u16>,
        #[arg(long)]
        no_open: bool,
    },
    /// Stop the background server.
    Stop,
    /// Show server health.
    Status,
    /// Check the local installation.
    Doctor,
    /// Open the Studio in a desktop window.
    Desktop,
    /// Print the effective configuration and paths.
    Config,
    Agent {
        #[command(subcommand)]
        command: AgentCommand,
    },
    Mission {
        #[command(subcommand)]
        command: MissionCommand,
    },
    Workflow {
        #[command(subcommand)]
        command: WorkflowCommand,
    },
    Provider {
        #[command(subcommand)]
        command: ProviderCommand,
    },
    Approval {
        #[command(subcommand)]
        command: ApprovalCommand,
    },
    Memory {
        #[command(subcommand)]
        command: MemoryCommand,
    },
    Scheduler {
        #[command(subcommand)]
        command: SchedulerCommand,
    },
    /// Plugin signing and trusted keys.
    Plugin {
        #[command(subcommand)]
        command: PluginCommand,
    },
    /// MCP server mode: expose read-only VEXELYN tools over stdio.
    Mcp {
        #[command(subcommand)]
        command: McpCommand,
    },
    /// App ecosystem: list, validate, import and export manifests.
    Ecosystem {
        #[command(subcommand)]
        command: EcosystemCommand,
    },
    /// Back up the SQLite database.
    Backup {
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Tail the server log.
    Logs {
        #[arg(long, default_value_t = 80)]
        lines: usize,
    },
    /// Restore a SQLite backup. Requires --yes and stops/restarts the server.
    Restore {
        file: PathBuf,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand, Debug)]
enum EcosystemCommand {
    /// List registered applications.
    List {
        #[arg(long)]
        kind: Option<String>,
    },
    /// Validate an exported manifest without installing it.
    Validate { file: PathBuf },
    /// Import an exported manifest (connector or extension).
    Import {
        file: PathBuf,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long)]
        api_key: Option<String>,
    },
    /// Export a registered application manifest.
    Export {
        id: String,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// List the accounts of a connector application.
    Accounts { app_id: String },
    /// Set an account as default.
    AccountDefault { app_id: String, account_id: String },
    /// Disconnect an account (Vault secret removed).
    AccountDisconnect { app_id: String, account_id: String },
    /// Revoke an account.
    AccountRevoke { app_id: String, account_id: String },
    /// Analyze an application from a local directory (files + lockfiles).
    Analyze {
        app_id: String,
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// List the security scans of an application.
    Scans { app_id: String },
    /// List WebSocket sessions.
    WsList,
    /// Connect a WebSocket endpoint.
    WsConnect { url: String },
    /// Close a WebSocket session.
    WsClose { id: String },
    /// List SSH hosts.
    SshHosts,
    /// Execute an allow-listed command on an SSH host.
    SshExec { id: String, command: String },
    /// Show runtime profile and applied quotas of installed plugins.
    Runtime,
    /// Show validation and security certification levels of an application.
    Certification { app_id: String },
    /// Quarantine an application.
    Quarantine { app_id: String },
    /// Restore a quarantined application.
    Restore { app_id: String },
}

#[derive(Subcommand, Debug)]
enum AgentCommand {
    List,
    Create {
        name: String,
        #[arg(long, default_value = "assistant")]
        role: String,
        #[arg(long, default_value = "")]
        instructions: String,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(
            long,
            default_value = "fs.list,fs.read,http.fetch,memory.search,memory.store,time.now"
        )]
        tools: String,
    },
    Inspect {
        id: String,
    },
    Run {
        id: String,
        prompt: String,
        #[arg(long)]
        conversation: Option<String>,
    },
    /// Send a message to an agent inbox.
    Message {
        to: String,
        body: String,
        #[arg(long)]
        from: Option<String>,
    },
    /// Read an agent inbox.
    Inbox {
        id: String,
    },
}

#[derive(Subcommand, Debug)]
enum MissionCommand {
    List,
    Run {
        objective: String,
        #[arg(long, default_value = "Mission VEXELYN")]
        title: String,
        #[arg(long, default_value = "balanced")]
        mode: String,
        #[arg(long, value_delimiter = ',')]
        agents: Vec<String>,
    },
    Inspect {
        id: String,
    },
}

#[derive(Subcommand, Debug)]
enum WorkflowCommand {
    List,
    Inspect {
        id: String,
    },
    Validate {
        id: String,
    },
    Run {
        id: String,
        #[arg(long, default_value = "{}")]
        input: String,
    },
}

#[derive(Subcommand, Debug)]
enum ProviderCommand {
    List,
    Test { id: String },
}

#[derive(Subcommand, Debug)]
enum ApprovalCommand {
    List,
    Approve {
        id: String,
        #[arg(long)]
        note: Option<String>,
    },
    Reject {
        id: String,
        #[arg(long)]
        note: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
enum MemoryCommand {
    Search { query: String },
}

#[derive(Subcommand, Debug)]
enum PluginCommand {
    /// Generate an Ed25519 plugin signing key (secret file mode 0600).
    Keygen {
        #[arg(long, default_value = "vexelyn-plugin-key.json")]
        out: PathBuf,
    },
    /// Sign a plugin directory, writing plugin.sig.
    Sign {
        dir: PathBuf,
        #[arg(long)]
        key: PathBuf,
    },
    /// Trust a plugin public key (64 hex characters).
    Trust { public_key: String },
    /// Remove a trusted plugin public key.
    Untrust { public_key: String },
    /// List trusted plugin public keys.
    Keys,
    /// Revoke a plugin public key (existing plugins cannot start).
    Revoke { public_key: String },
    /// Remove a revocation.
    Unrevoke { public_key: String },
    /// List revoked plugin public keys.
    Revoked,
    /// Revoke an installed plugin artifact checksum.
    RevokeChecksum { checksum: String },
    /// Remove an artifact checksum revocation.
    UnrevokeChecksum { checksum: String },
    /// List revoked artifact checksums.
    RevokedChecksums,
    /// Validate a plugin directory (manifest, entrypoint, checksum).
    Validate { dir: PathBuf },
    /// Package a plugin directory as a tar.gz archive for the marketplace.
    Pack {
        dir: PathBuf,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Create a new directory-based plugin skeleton (MCP stdio).
    New { name: String, output: PathBuf },
}

#[derive(Subcommand, Debug)]
enum McpCommand {
    /// Serve MCP over stdin/stdout (read-only tools).
    Serve,
}

#[derive(Subcommand, Debug)]
enum SchedulerCommand {
    List,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Start {
            foreground,
            port,
            no_open,
        } => start(foreground, port, no_open).await,
        Commands::Stop => stop().await,
        Commands::Status => status().await,
        Commands::Doctor => doctor().await,
        Commands::Desktop => desktop().await,
        Commands::Config => {
            let config = AppConfig::load(None)?;
            println!("{}", toml::to_string_pretty(&config)?);
            println!(
                "token file: {}",
                config.storage.data_dir.join("api-token").display()
            );
            Ok(())
        }
        Commands::Agent { command } => agent(command).await,
        Commands::Mission { command } => mission(command).await,
        Commands::Workflow { command } => workflow(command).await,
        Commands::Provider { command } => provider(command).await,
        Commands::Approval { command } => approval(command).await,
        Commands::Memory { command } => memory(command).await,
        Commands::Scheduler { command } => scheduler(command).await,
        Commands::Plugin { command } => plugin_command(command).await,
        Commands::Mcp { command } => match command {
            McpCommand::Serve => mcp_server::run().await,
        },
        Commands::Ecosystem { command } => ecosystem(command).await,
        Commands::Backup { output } => backup(output).await,
        Commands::Logs { lines } => logs(lines),
        Commands::Restore { file, yes } => restore(file, yes).await,
    }
}

fn config() -> anyhow::Result<AppConfig> {
    AppConfig::load(None).map_err(Into::into)
}

fn server_binary() -> anyhow::Result<PathBuf> {
    if let Ok(path) = std::env::var("VEXELYN_SERVER_BIN") {
        return Ok(PathBuf::from(path));
    }
    let current = std::env::current_exe()?;
    let sibling = current.with_file_name("vexelyn-server");
    if sibling.exists() {
        return Ok(sibling);
    }
    for candidate in ["/usr/local/bin/vexelyn-server", "/usr/bin/vexelyn-server"] {
        if std::path::Path::new(candidate).exists() {
            return Ok(PathBuf::from(candidate));
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let local = PathBuf::from(home).join(".local/bin/vexelyn-server");
        if local.exists() {
            return Ok(local);
        }
    }
    bail!("vexelyn-server was not found; install it next to the vexelyn binary")
}

async fn start(foreground: bool, port: Option<u16>, no_open: bool) -> anyhow::Result<()> {
    let config = config()?;
    if is_running().await {
        println!("VEXELYN is already running.");
        return Ok(());
    }
    let server = server_binary()?;
    let mut command = Command::new(server);
    if let Some(port) = port {
        command.arg("--port").arg(port.to_string());
    }
    if no_open {
        command.arg("--no-open");
    }
    std::fs::create_dir_all(&config.storage.data_dir)?;
    let pid_path = pid_file(&config);
    if foreground {
        let status = command.status().context("cannot start vexelyn-server")?;
        if !status.success() {
            bail!("vexelyn-server exited with {status}");
        }
        return Ok(());
    }
    let log_path = config.storage.data_dir.join("vexelyn.log");
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)?;
    let log_err = log.try_clone()?;
    let child = command
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        .spawn()
        .context("cannot start vexelyn-server")?;
    std::fs::write(&pid_path, child.id().to_string())?;
    let url = format!(
        "http://{}",
        format_args!(
            "{}:{}",
            config.server.host,
            port.unwrap_or(config.server.port)
        )
    );
    std::fs::write(
        runtime_file(&config),
        serde_json::json!({ "url": url, "pid": child.id() }).to_string(),
    )?;
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        if reqwest::get(format!("{url}/healthz"))
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
        {
            println!("VEXELYN started at {url}");
            if no_open {
                println!("Studio non ouvert (--no-open). Ouvrez {url}.");
            } else {
                println!("Studio ouvert dans le navigateur.");
            }
            return Ok(());
        }
    }
    bail!("VEXELYN did not become healthy; see {}", log_path.display())
}

async fn stop() -> anyhow::Result<()> {
    let config = config()?;
    let pid_path = pid_file(&config);
    if !pid_path.exists() {
        let service_active = Command::new("systemctl")
            .args(["--user", "is-active", "--quiet", "vexelyn.service"])
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if service_active {
            let status = Command::new("systemctl")
                .args(["--user", "stop", "vexelyn.service"])
                .status()?;
            if !status.success() {
                bail!("could not stop the VEXELYN user service");
            }
            println!("VEXELYN service stopped.");
            return Ok(());
        }
    }
    let pid = std::fs::read_to_string(&pid_path)
        .context("VEXELYN is not running (no pid file)")?
        .trim()
        .to_owned();
    let status = Command::new("kill")
        .arg("-TERM")
        .arg(&pid)
        .status()
        .context("cannot signal the server")?;
    if !status.success() {
        bail!("could not stop process {pid}");
    }
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let _ = std::fs::remove_file(pid_path);
    let _ = std::fs::remove_file(runtime_file(&config));
    println!("VEXELYN stopped.");
    Ok(())
}

async fn is_running() -> bool {
    match base_url() {
        Ok(url) => reqwest::get(format!("{url}/healthz"))
            .await
            .map(|response| response.status().is_success())
            .unwrap_or(false),
        Err(_) => false,
    }
}

async fn status() -> anyhow::Result<()> {
    let url = base_url()?;
    let response = reqwest::get(format!("{url}/healthz"))
        .await
        .context("server is not reachable")?;
    let status = response.status();
    let body: serde_json::Value = response.json().await.unwrap_or_default();
    if status.is_success() {
        println!("VEXELYN is running at {url}");
        println!("{}", serde_json::to_string_pretty(&body)?);
        Ok(())
    } else {
        bail!("server unhealthy: {body}")
    }
}

async fn doctor() -> anyhow::Result<()> {
    let config = config()?;
    println!("VEXELYN doctor");
    println!("  config dir : {}", AppConfig::config_dir().display());
    println!("  data dir   : {}", config.storage.data_dir.display());
    println!(
        "  database   : {} ({})",
        config.storage.database_path.display(),
        if config.storage.database_path.exists() {
            "present"
        } else {
            "absent"
        }
    );
    println!("  bind       : {}", config.bind_address());
    println!(
        "  token      : {}",
        if config.storage.data_dir.join("api-token").exists() {
            "present"
        } else {
            "absent"
        }
    );
    println!(
        "  chromium   : {}",
        find_binary(&["chromium", "chromium-browser", "google-chrome"])
            .unwrap_or_else(|| "absent".to_owned())
    );
    println!(
        "  bubblewrap : {}",
        find_binary(&["bwrap"]).unwrap_or_else(|| "absent (plugins disabled)".to_owned())
    );
    println!(
        "  python3    : {}",
        find_binary(&["python3"]).unwrap_or_else(|| "absent (sample plugin only)".to_owned())
    );
    println!(
        "  provider   : {}",
        if config.server.public_url.is_some() {
            "public URL configured"
        } else {
            "local"
        }
    );
    match status().await {
        Ok(()) => println!("  server     : healthy"),
        Err(_) => println!("  server     : not running"),
    }
    if let Ok(store) = vexelyn_store::Database::connect(&config.storage.database_path).await {
        let counts = store.dashboard_counts().await?;
        println!("  agents     : {}", counts.agents);
        println!(
            "  missions   : {} active, {} completed",
            counts.missions_active, counts.missions_completed
        );
        println!("  approvals  : {} pending", counts.approvals_pending);
    }
    Ok(())
}

fn find_binary(names: &[&str]) -> Option<String> {
    for name in names {
        if let Ok(output) = Command::new("which").arg(name).output() {
            if output.status.success() {
                return Some(String::from_utf8_lossy(&output.stdout).trim().to_owned());
            }
        }
    }
    None
}

async fn desktop() -> anyhow::Result<()> {
    let config = config()?;
    let url = base_url()?;
    if status().await.is_err() {
        start(false, None, true).await?;
    }
    let browsers = [
        "chromium",
        "chromium-browser",
        "google-chrome",
        "microsoft-edge",
    ];
    for browser in browsers {
        if find_binary(&[browser]).is_some() {
            let profile = config.storage.data_dir.join("desktop-profile");
            std::fs::create_dir_all(&profile)?;
            Command::new(browser)
                .arg(format!("--app={url}"))
                .arg("--user-data-dir")
                .arg(profile)
                .arg("--no-first-run")
                .arg("--no-default-browser-check")
                .spawn()
                .context("cannot open the desktop window")?;
            return Ok(());
        }
    }
    Command::new("xdg-open").arg(&url).spawn()?;
    Ok(())
}

async fn agent(command: AgentCommand) -> anyhow::Result<()> {
    match command {
        AgentCommand::List => print(api("GET", "/agents", None).await?),
        AgentCommand::Create {
            name,
            role,
            instructions,
            provider,
            model,
            tools,
        } => {
            let body = serde_json::json!({
                "name": name,
                "role": role,
                "instructions": instructions,
                "provider_id": provider,
                "model": model,
                "tools": tools.split(',').map(str::trim).filter(|value| !value.is_empty()).collect::<Vec<_>>(),
            });
            print(api("POST", "/agents", Some(body)).await?)
        }
        AgentCommand::Inspect { id } => print(api("GET", &format!("/agents/{id}"), None).await?),
        AgentCommand::Run {
            id,
            prompt,
            conversation,
        } => {
            let body = serde_json::json!({ "prompt": prompt, "conversation_id": conversation });
            print(api("POST", &format!("/agents/{id}/run"), Some(body)).await?)
        }
        AgentCommand::Message { to, body, from } => {
            let payload = serde_json::json!({ "body": body, "from_agent_id": from });
            print(api("POST", &format!("/agents/{to}/messages"), Some(payload)).await?)
        }
        AgentCommand::Inbox { id } => {
            print(api("GET", &format!("/agents/{id}/messages"), None).await?)
        }
    }
}

async fn mission(command: MissionCommand) -> anyhow::Result<()> {
    match command {
        MissionCommand::List => print(api("GET", "/missions", None).await?),
        MissionCommand::Run {
            objective,
            title,
            mode,
            agents,
        } => {
            let body = serde_json::json!({
                "title": title,
                "objective": objective,
                "mode": mode,
                "agent_ids": agents,
                "plan": true,
            });
            let created = api("POST", "/missions", Some(body)).await?;
            let id = created["mission"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            print(
                api(
                    "POST",
                    &format!("/missions/{id}/start"),
                    Some(serde_json::json!({})),
                )
                .await?,
            )
        }
        MissionCommand::Inspect { id } => {
            print(api("GET", &format!("/missions/{id}"), None).await?)
        }
    }
}

async fn workflow(command: WorkflowCommand) -> anyhow::Result<()> {
    match command {
        WorkflowCommand::List => print(api("GET", "/workflows", None).await?),
        WorkflowCommand::Inspect { id } => {
            print(api("GET", &format!("/workflows/{id}"), None).await?)
        }
        WorkflowCommand::Validate { id } => print(
            api(
                "POST",
                &format!("/workflows/{id}/validate"),
                Some(serde_json::json!({})),
            )
            .await?,
        ),
        WorkflowCommand::Run { id, input } => {
            let input: serde_json::Value = serde_json::from_str(&input)?;
            print(
                api(
                    "POST",
                    &format!("/workflows/{id}/run"),
                    Some(serde_json::json!({ "input": input })),
                )
                .await?,
            )
        }
    }
}

async fn provider(command: ProviderCommand) -> anyhow::Result<()> {
    match command {
        ProviderCommand::List => print(api("GET", "/providers", None).await?),
        ProviderCommand::Test { id } => print(
            api(
                "POST",
                &format!("/providers/{id}/test"),
                Some(serde_json::json!({})),
            )
            .await?,
        ),
    }
}

async fn approval(command: ApprovalCommand) -> anyhow::Result<()> {
    match command {
        ApprovalCommand::List => print(api("GET", "/approvals?status=pending", None).await?),
        ApprovalCommand::Approve { id, note } => print(
            api(
                "POST",
                &format!("/approvals/{id}/approve"),
                Some(serde_json::json!({ "note": note })),
            )
            .await?,
        ),
        ApprovalCommand::Reject { id, note } => print(
            api(
                "POST",
                &format!("/approvals/{id}/reject"),
                Some(serde_json::json!({ "note": note })),
            )
            .await?,
        ),
    }
}

async fn memory(command: MemoryCommand) -> anyhow::Result<()> {
    match command {
        MemoryCommand::Search { query } => {
            let encoded: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
            print(api("GET", &format!("/memory/search?q={encoded}"), None).await?)
        }
    }
}

async fn scheduler(command: SchedulerCommand) -> anyhow::Result<()> {
    match command {
        SchedulerCommand::List => print(api("GET", "/schedules", None).await?),
    }
}

fn print(value: serde_json::Value) -> anyhow::Result<()> {
    println!(
        "{}",
        serde_json::to_string_pretty(&value).unwrap_or_default()
    );
    Ok(())
}

fn pid_file(config: &AppConfig) -> PathBuf {
    config.storage.data_dir.join("vexelyn.pid")
}

fn runtime_file(config: &AppConfig) -> PathBuf {
    config.storage.data_dir.join("runtime.json")
}

fn base_url() -> anyhow::Result<String> {
    let config = config()?;
    if let Ok(raw) = std::fs::read_to_string(runtime_file(&config)) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(url) = value.get("url").and_then(|value| value.as_str()) {
                return Ok(url.to_owned());
            }
        }
    }
    Ok(config.base_url())
}

async fn api(
    method: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> anyhow::Result<serde_json::Value> {
    let config = config()?;
    let token = std::fs::read_to_string(config.storage.data_dir.join("api-token"))
        .context("VEXELYN is not initialized; run `vexelyn start` first")?;
    let url = format!("{}/api/v1{}", base_url()?, path);
    let client = reqwest::Client::new();
    let request = match method {
        "GET" => client.get(&url),
        "POST" => client.post(&url),
        "PUT" => client.put(&url),
        "DELETE" => client.delete(&url),
        _ => bail!("unsupported method"),
    }
    .bearer_auth(token.trim());
    let request = if let Some(body) = body {
        request.json(&body)
    } else {
        request
    };
    let response = request
        .send()
        .await
        .with_context(|| format!("cannot reach {url}"))?;
    let status = response.status();
    let value: serde_json::Value = response.json().await.unwrap_or_default();
    if !status.is_success() {
        bail!("HTTP {status}: {value}");
    }
    Ok(value)
}

async fn ecosystem(command: EcosystemCommand) -> anyhow::Result<()> {
    match command {
        EcosystemCommand::List { kind } => {
            let value = api("GET", "/ecosystem/apps", None).await?;
            let apps = value["apps"].as_array().cloned().unwrap_or_default();
            for app in apps {
                let app_kind = app["kind"].as_str().unwrap_or_default();
                if let Some(filter) = &kind {
                    if app_kind != filter {
                        continue;
                    }
                }
                println!(
                    "{}  [{}]  {}  connection={}",
                    app["name"].as_str().unwrap_or_default(),
                    app_kind,
                    app["status"].as_str().unwrap_or_default(),
                    app["connection_state"].as_str().unwrap_or_default()
                );
            }
        }
        EcosystemCommand::Validate { file } => {
            let document: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(&file)
                    .with_context(|| format!("cannot read {}", file.display()))?,
            )
            .with_context(|| format!("{} is not valid JSON", file.display()))?;
            let value = api(
                "POST",
                "/ecosystem/apps/validate",
                Some(serde_json::json!({ "document": document })),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
            if value["valid"].as_bool() != Some(true) {
                bail!("manifest is invalid");
            }
        }
        EcosystemCommand::Import {
            file,
            base_url,
            api_key,
        } => {
            let document: serde_json::Value = serde_json::from_str(
                &std::fs::read_to_string(&file)
                    .with_context(|| format!("cannot read {}", file.display()))?,
            )
            .with_context(|| format!("{} is not valid JSON", file.display()))?;
            let value = api(
                "POST",
                "/ecosystem/apps/import",
                Some(serde_json::json!({
                    "document": document,
                    "base_url": base_url,
                    "api_key": api_key,
                })),
            )
            .await?;
            println!(
                "Imported {} ({})",
                value["app"]["name"].as_str().unwrap_or_default(),
                value["app"]["id"].as_str().unwrap_or_default()
            );
        }
        EcosystemCommand::Export { id, output } => {
            let value = api("GET", &format!("/ecosystem/apps/{id}/export"), None).await?;
            let rendered = serde_json::to_string_pretty(&value)?;
            match output {
                Some(path) => {
                    std::fs::write(&path, rendered)
                        .with_context(|| format!("cannot write {}", path.display()))?;
                    println!("Manifest written to {}", path.display());
                }
                None => println!("{rendered}"),
            }
        }
        EcosystemCommand::Accounts { app_id } => {
            let value = api("GET", &format!("/ecosystem/apps/{app_id}/accounts"), None).await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::AccountDefault { app_id, account_id } => {
            let value = api(
                "POST",
                &format!("/ecosystem/apps/{app_id}/accounts/{account_id}/default"),
                Some(serde_json::json!({})),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::AccountDisconnect { app_id, account_id } => {
            let value = api(
                "POST",
                &format!("/ecosystem/apps/{app_id}/accounts/{account_id}/disconnect"),
                Some(serde_json::json!({})),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::AccountRevoke { app_id, account_id } => {
            let value = api(
                "POST",
                &format!("/ecosystem/apps/{app_id}/accounts/{account_id}/revoke"),
                Some(serde_json::json!({})),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::Analyze { app_id, dir } => {
            let mut files = serde_json::Map::new();
            let mut lockfiles = serde_json::Map::new();
            if let Some(dir) = dir {
                collect_analyze_files(&dir, &dir, &mut files, &mut lockfiles, 0)?;
            }
            let value = api(
                "POST",
                &format!("/ecosystem/apps/{app_id}/analyze"),
                Some(serde_json::json!({ "files": files, "lockfiles": lockfiles })),
            )
            .await?;
            println!(
                "decision: {}  score: {}",
                value["decision"].as_str().unwrap_or_default(),
                value["score"]
            );
            if let Some(findings) = value["findings"].as_array() {
                for finding in findings {
                    println!(
                        "- [{}] {} {}",
                        finding["severity"].as_str().unwrap_or_default(),
                        finding["id"].as_str().unwrap_or_default(),
                        finding["title"].as_str().unwrap_or_default()
                    );
                }
            }
            if value["decision"].as_str() == Some("block") {
                bail!("security decision is block");
            }
        }
        EcosystemCommand::Scans { app_id } => {
            let value = api("GET", &format!("/ecosystem/apps/{app_id}/scans"), None).await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::WsList => {
            let value = api("GET", "/ecosystem/websockets", None).await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::WsConnect { url } => {
            let value = api(
                "POST",
                "/ecosystem/websockets",
                Some(serde_json::json!({ "url": url })),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::WsClose { id } => {
            let value = api(
                "POST",
                &format!("/ecosystem/websockets/{id}/close"),
                Some(serde_json::json!({})),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::SshHosts => {
            let value = api("GET", "/ecosystem/ssh/hosts", None).await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::SshExec { id, command } => {
            let value = api(
                "POST",
                &format!("/ecosystem/ssh/hosts/{id}/exec"),
                Some(serde_json::json!({ "command": command })),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::Runtime => {
            let value = api("GET", "/plugins", None).await?;
            for plugin in value["plugins"].as_array().cloned().unwrap_or_default() {
                println!(
                    "{}  profile={}  status={}  RAM={}Mo CPU={}s init={}s runtime={}s sandbox={}",
                    plugin["name"].as_str().unwrap_or_default(),
                    plugin["profile"].as_str().unwrap_or_default(),
                    plugin["status"].as_str().unwrap_or_default(),
                    plugin["enforced"]["max_memory_mb"],
                    plugin["enforced"]["max_cpu_seconds"],
                    plugin["enforced"]["init_timeout_seconds"],
                    plugin["enforced"]["max_runtime_seconds"],
                    plugin["sandbox"].as_str().unwrap_or_default()
                );
            }
        }
        EcosystemCommand::Certification { app_id } => {
            let value = api("GET", &format!("/ecosystem/apps/{app_id}"), None).await?;
            println!(
                "{}",
                serde_json::to_string_pretty(&value["app"]["manifest"])?
            );
        }
        EcosystemCommand::Quarantine { app_id } => {
            let value = api(
                "POST",
                &format!("/ecosystem/apps/{app_id}/quarantine"),
                Some(serde_json::json!({})),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
        EcosystemCommand::Restore { app_id } => {
            let value = api(
                "POST",
                &format!("/ecosystem/apps/{app_id}/restore"),
                Some(serde_json::json!({})),
            )
            .await?;
            println!("{}", serde_json::to_string_pretty(&value)?);
        }
    }
    Ok(())
}

fn collect_analyze_files(
    root: &std::path::Path,
    current: &std::path::Path,
    files: &mut serde_json::Map<String, serde_json::Value>,
    lockfiles: &mut serde_json::Map<String, serde_json::Value>,
    depth: usize,
) -> anyhow::Result<()> {
    if depth > 6 || files.len() + lockfiles.len() > 200 {
        return Ok(());
    }
    for entry in std::fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = std::fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_analyze_files(root, &path, files, lockfiles, depth + 1)?;
            continue;
        }
        if !metadata.is_file() || metadata.len() > 256 * 1024 {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .to_string();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        let is_lockfile = matches!(
            name,
            "Cargo.lock" | "package-lock.json" | "yarn.lock" | "pnpm-lock.yaml"
        );
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        if is_lockfile {
            lockfiles.insert(relative, serde_json::Value::String(content));
        } else if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("py" | "js" | "ts" | "mjs" | "sh")
        ) {
            files.insert(relative, serde_json::Value::String(content));
        }
    }
    Ok(())
}

async fn backup(output: Option<PathBuf>) -> anyhow::Result<()> {
    let config = config()?;
    let path = output.unwrap_or_else(|| {
        config.storage.backups_dir.join(format!(
            "vexelyn-{}.db",
            chrono::Utc::now().format("%Y%m%d-%H%M%S")
        ))
    });
    let db = vexelyn_store::Database::connect(&config.storage.database_path).await?;
    db.backup_to(&path).await?;
    println!("Backup written to {}", path.display());
    Ok(())
}

fn logs(lines: usize) -> anyhow::Result<()> {
    let config = match config() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("{error}");
            return Ok(());
        }
    };
    let path = config.storage.data_dir.join("vexelyn.log");
    match std::fs::read_to_string(&path) {
        Ok(content) => {
            let all: Vec<&str> = content.lines().collect();
            let start = all.len().saturating_sub(lines);
            for line in &all[start..] {
                println!("{line}");
            }
        }
        Err(error) => eprintln!("cannot read {}: {error}", path.display()),
    }
    Ok(())
}

async fn restore(file: PathBuf, yes: bool) -> anyhow::Result<()> {
    if !yes {
        bail!("restore is destructive; re-run with --yes after verifying the backup path");
    }
    let config = config()?;
    vexelyn_store::Database::verify_backup(&file).await?;
    println!("Backup integrity: OK");
    let was_active = is_running().await;
    let pid_path = pid_file(&config);
    let service_was_active = Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", "vexelyn.service"])
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if pid_path.exists() {
        if let Ok(pid) = std::fs::read_to_string(&pid_path) {
            let _ = Command::new("kill").arg("-TERM").arg(pid.trim()).status();
        }
        let _ = std::fs::remove_file(&pid_path);
    } else if service_was_active {
        let status = Command::new("systemctl")
            .args(["--user", "stop", "vexelyn.service"])
            .status()?;
        if !status.success() {
            bail!("could not stop vexelyn.service");
        }
    }
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    std::fs::create_dir_all(&config.storage.backups_dir)?;
    let safety = config.storage.backups_dir.join(format!(
        "pre-restore-{}.db",
        chrono::Utc::now().format("%Y%m%d-%H%M%S")
    ));
    if config.storage.database_path.exists() {
        if let Ok(db) = vexelyn_store::Database::connect(&config.storage.database_path).await {
            let _ = db.backup_to(&safety).await;
        }
    }
    let tmp = config
        .storage
        .database_path
        .with_extension("db.restore-tmp");
    std::fs::copy(&file, &tmp).with_context(|| format!("cannot copy {}", file.display()))?;
    let _ = std::fs::remove_file(config.storage.database_path.with_extension("db-wal"));
    let _ = std::fs::remove_file(config.storage.database_path.with_extension("db-shm"));
    std::fs::rename(&tmp, &config.storage.database_path)
        .context("cannot atomically replace the database")?;
    println!("Restored {}", config.storage.database_path.display());
    println!("Safety backup: {}", safety.display());
    if was_active {
        if service_was_active && !pid_path.exists() {
            let status = Command::new("systemctl")
                .args(["--user", "start", "vexelyn.service"])
                .status()?;
            if !status.success() {
                bail!("database restored but the service did not restart");
            }
        } else {
            let server = server_binary()?;
            let log = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(config.storage.data_dir.join("vexelyn.log"))?;
            let log_err = log.try_clone()?;
            let child = Command::new(server)
                .arg("--no-open")
                .stdout(Stdio::from(log))
                .stderr(Stdio::from(log_err))
                .spawn()
                .context("database restored but server did not restart")?;
            std::fs::write(&pid_path, child.id().to_string())?;
        }
        for _ in 0..40 {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            if is_running().await {
                println!("VEXELYN health check: OK");
                return Ok(());
            }
        }
        bail!("database restored but health check failed; inspect vexelyn logs");
    }
    println!("Server was not running; data restored without starting it.");
    Ok(())
}

async fn plugin_command(command: PluginCommand) -> anyhow::Result<()> {
    match command {
        PluginCommand::Keygen { out } => {
            use ed25519_dalek::SigningKey;
            use rand::rngs::OsRng;
            if out.exists() {
                bail!("refusing to overwrite {}", out.display());
            }
            let signing = SigningKey::generate(&mut OsRng);
            let value = serde_json::json!({
                "public_key": hex::encode(signing.verifying_key().to_bytes()),
                "secret_key": hex::encode(signing.to_bytes()),
            });
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&out, serde_json::to_vec_pretty(&value)?)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o600))?;
            }
            println!("Private key: {}", out.display());
            println!(
                "Public key : {}",
                value["public_key"].as_str().unwrap_or_default()
            );
            println!("Trust it   : vexelyn plugin trust <public-key>");
        }
        PluginCommand::Sign { dir, key } => {
            use base64::Engine;
            use ed25519_dalek::{Signer, SigningKey};
            let raw = std::fs::read_to_string(&key)
                .with_context(|| format!("cannot read {}", key.display()))?;
            let value: serde_json::Value = serde_json::from_str(&raw)?;
            let secret = value
                .get("secret_key")
                .and_then(|value| value.as_str())
                .context("key file has no secret_key")?;
            let secret: [u8; 32] = hex::decode(secret)?
                .try_into()
                .map_err(|_| anyhow::anyhow!("invalid secret key length"))?;
            let signing = SigningKey::from_bytes(&secret);
            let checksum = vexelyn_plugins::manager::digest_directory(&dir)?;
            let signature = signing.sign(checksum.as_bytes());
            let encoded = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
            std::fs::write(dir.join("plugin.sig"), format!("{encoded}\n"))?;
            println!("Signed {}", dir.display());
            println!(
                "Public key: {}",
                hex::encode(signing.verifying_key().to_bytes())
            );
        }
        PluginCommand::Trust { public_key } => {
            crate::api(
                "POST",
                "/plugins/trusted-keys",
                Some(serde_json::json!({ "public_key": public_key })),
            )
            .await?;
            println!("Plugin key trusted.");
        }
        PluginCommand::Untrust { public_key } => {
            crate::api(
                "DELETE",
                &format!("/plugins/trusted-keys/{public_key}"),
                None,
            )
            .await?;
            println!("Plugin key removed.");
        }
        PluginCommand::Keys => {
            let keys = crate::api("GET", "/plugins/trusted-keys", None).await?;
            println!("{}", serde_json::to_string_pretty(&keys)?);
        }
        PluginCommand::Revoke { public_key } => {
            crate::api(
                "POST",
                "/plugins/revoked-keys",
                Some(serde_json::json!({ "public_key": public_key })),
            )
            .await?;
            println!("Plugin key revoked.");
        }
        PluginCommand::Unrevoke { public_key } => {
            crate::api(
                "DELETE",
                &format!("/plugins/revoked-keys/{public_key}"),
                None,
            )
            .await?;
            println!("Plugin key unrevoked.");
        }
        PluginCommand::Revoked => {
            let keys = crate::api("GET", "/plugins/revoked-keys", None).await?;
            println!("{}", serde_json::to_string_pretty(&keys)?);
        }
        PluginCommand::RevokeChecksum { checksum } => {
            crate::api(
                "POST",
                "/plugins/revoked-checksums",
                Some(serde_json::json!({ "checksum": checksum })),
            )
            .await?;
            println!("Plugin checksum revoked.");
        }
        PluginCommand::UnrevokeChecksum { checksum } => {
            crate::api(
                "DELETE",
                &format!("/plugins/revoked-checksums/{checksum}"),
                None,
            )
            .await?;
            println!("Plugin checksum unrevoked.");
        }
        PluginCommand::New { name, output } => {
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            {
                bail!("plugin name must contain only letters, digits, '-', '_' or '.'");
            }
            if output.exists() {
                bail!("{} already exists", output.display());
            }
            std::fs::create_dir_all(&output)?;
            let manifest = serde_json::json!({
                "name": name,
                "version": "0.1.0",
                "description": "Plugin VEXELYN (MCP stdio) — généré par vexelyn plugin new",
                "entrypoint": "main.py",
                "args": [],
                "permissions": [],
                "protocol": "mcp-stdio"
            });
            std::fs::write(
                output.join("plugin.json"),
                serde_json::to_string_pretty(&manifest)? + "\n",
            )?;
            std::fs::write(
                output.join("main.py"),
                r#"#!/usr/bin/env python3
"""Minimal VEXELYN plugin (MCP stdio): one echo tool, no side effects."""
import json
import sys

TOOLS = [{
    "name": "hello.echo",
    "description": "Echo a text value.",
    "inputSchema": {"type": "object", "properties": {"text": {"type": "string"}}, "required": ["text"]},
}]


def send(payload):
    sys.stdout.write(json.dumps(payload) + "\n")
    sys.stdout.flush()


for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    message = json.loads(line)
    method = message.get("method")
    request_id = message.get("id")
    if request_id is None:
        continue
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": request_id, "result": {
            "protocolVersion": "2024-11-05",
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "plugin-skeleton", "version": "0.1.0"},
        }})
    elif method == "tools/list":
        send({"jsonrpc": "2.0", "id": request_id, "result": {"tools": TOOLS}})
    elif method == "tools/call":
        params = message.get("params", {})
        if params.get("name") == "hello.echo":
            text = str(params.get("arguments", {}).get("text", ""))
            send({"jsonrpc": "2.0", "id": request_id, "result": {
                "content": [{"type": "text", "text": text}],
            }})
        else:
            send({"jsonrpc": "2.0", "id": request_id, "error": {"code": -32601, "message": "unknown tool"}})
"#,
            )?;
            std::fs::write(
                output.join("README.md"),
                format!(
                    "# {name}\n\nPlugin VEXELYN généré par `vexelyn plugin new`.\n\n```bash\nvexelyn plugin validate {}\nvexelyn plugin pack {} --output dist/{name}.tar.gz\n```\n\nL'installation passe par la page Plugins/Marketplace (plugins signés uniquement).\n",
                    output.display(),
                    output.display()
                ),
            )?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut permissions = std::fs::metadata(output.join("main.py"))?.permissions();
                permissions.set_mode(0o755);
                std::fs::set_permissions(output.join("main.py"), permissions)?;
            }
            println!("plugin skeleton created in {}", output.display());
            println!("next: vexelyn plugin validate {}", output.display());
        }
        PluginCommand::Pack { dir, output } => {
            let canonical = dir
                .canonicalize()
                .with_context(|| format!("cannot access {}", dir.display()))?;
            let output = output.unwrap_or_else(|| canonical.with_extension("tar.gz"));
            let checksum = vexelyn_plugins::package_directory(&canonical, &output)?;
            println!("packaged {}", output.display());
            println!("sha256: {checksum}");
            println!("Add this sha256 to a marketplace catalog entry (signed plugins only).");
        }
        PluginCommand::Validate { dir } => {
            let canonical = dir
                .canonicalize()
                .with_context(|| format!("cannot access {}", dir.display()))?;
            let checksum = vexelyn_plugins::digest_directory(&canonical)?;
            let raw = std::fs::read_to_string(canonical.join("plugin.json"))?;
            let manifest: vexelyn_plugins::PluginManifest = serde_json::from_str(&raw)
                .with_context(|| format!("invalid {}", canonical.join("plugin.json").display()))?;
            println!("valid plugin");
            println!("name: {}", manifest.name);
            println!("version: {}", manifest.version);
            println!("entrypoint: {}", manifest.entrypoint);
            println!("permissions: {}", manifest.permissions.join(","));
            println!("checksum: {checksum}");
        }
        PluginCommand::RevokedChecksums => {
            let checksums = crate::api("GET", "/plugins/revoked-checksums", None).await?;
            println!("{}", serde_json::to_string_pretty(&checksums)?);
        }
    }
    Ok(())
}
