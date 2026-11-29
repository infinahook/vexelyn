use clap::Parser;
use std::path::PathBuf;
use tracing_subscriber::EnvFilter;
use vexelyn_domain::config::AppConfig;

#[derive(Parser, Debug)]
#[command(
    name = "vexelyn-server",
    version,
    about = "VEXELYN local-first AI agent server"
)]
struct Args {
    #[arg(long, env = "VEXELYN_CONFIG")]
    config: Option<PathBuf>,
    #[arg(long)]
    host: Option<String>,
    #[arg(long)]
    port: Option<u16>,
    #[arg(long)]
    no_open: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let mut config = AppConfig::load(args.config.as_deref())?;
    if let Some(host) = args.host {
        config.server.host = host;
    }
    if let Some(port) = args.port {
        config.server.port = port;
    }
    init_tracing(&config);
    config.validate()?;
    config.ensure_directories()?;
    let state = vexelyn_api::build_state(config).await?;
    let app = vexelyn_api::router(state.clone());
    let (_scheduler, shutdown) = vexelyn_api::spawn_scheduler(state.clone());
    let address = state.config.bind_address();
    let listener = tokio::net::TcpListener::bind(&address).await?;
    let url = state.config.base_url();
    tracing::info!(%url, version = vexelyn_domain::VERSION, "VEXELYN server ready");
    println!("VEXELYN {} — {}", vexelyn_domain::VERSION, url);
    println!(
        "Token: {}",
        state.config.storage.data_dir.join("api-token").display()
    );
    if !args.no_open && state.config.ui.open_browser {
        if let Err(error) = open_url(&url) {
            tracing::warn!(%error, "could not open the Studio");
        }
    }
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal(shutdown))
        .await?;
    state.terminals.close_all();
    state.browser.close_all().await;
    state.computer.close_all().await;
    state.mcp.close_all().await;
    state.plugins.close_all().await;
    tracing::info!("VEXELYN server stopped");
    Ok(())
}

fn init_tracing(config: &AppConfig) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(&config.telemetry.log_level));
    if config.telemetry.json_logs {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .try_init();
    } else {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(false)
            .try_init();
    }
}

async fn shutdown_signal(shutdown: tokio::sync::watch::Sender<bool>) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    let _ = shutdown.send(true);
    tracing::info!("shutdown requested");
}

fn open_url(url: &str) -> anyhow::Result<()> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(Into::into)
}
