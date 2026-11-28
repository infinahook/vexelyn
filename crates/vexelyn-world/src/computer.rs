use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, RwLock};
use vexelyn_domain::computer::ComputerMode;
use vexelyn_domain::contracts::Tool;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::ToolId;
use vexelyn_domain::policy::RiskLevel;
use vexelyn_domain::tool::ToolOutcome;

#[derive(Debug, Clone)]
pub struct ComputerConfig {
    pub data_dir: PathBuf,
    pub width: u32,
    pub height: u32,
    pub max_sessions: usize,
    pub allow_host: bool,
    pub remote_host: Option<String>,
    pub remote_user: Option<String>,
    pub remote_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputerSessionView {
    pub id: String,
    pub display: String,
    pub width: u32,
    pub height: u32,
    pub mode: ComputerMode,
    pub created_at: DateTime<Utc>,
    pub url: String,
}

pub struct ComputerSession {
    pub id: String,
    pub display: String,
    pub width: u32,
    pub height: u32,
    pub mode: ComputerMode,
    pub profile: PathBuf,
    pub url: String,
    pub created_at: DateTime<Utc>,
    xvfb: Mutex<Option<Child>>,
    openbox: Mutex<Option<Child>>,
    chromium: Mutex<Option<Child>>,
    remote: Option<RemoteSession>,
}

#[derive(Debug, Clone)]
struct RemoteSession {
    host: String,
    user: String,
    port: u16,
    display: String,
    pids: Vec<u32>,
}

fn validate_remote_target(host: &str, user: &str) -> Result<()> {
    let valid_host = !host.is_empty()
        && !host.starts_with('-')
        && !host.contains(char::is_whitespace)
        && !host.contains(['/', ':', '@', '\\']);
    let valid_user = !user.is_empty()
        && !user.starts_with('-')
        && !user.contains(char::is_whitespace)
        && !user.contains(['@', ':', '/', '\\']);
    if valid_host && valid_user {
        Ok(())
    } else {
        Err(VexelynError::Validation(
            "invalid remote host or user; use a plain hostname and account name".to_owned(),
        ))
    }
}

async fn remote_ssh(remote: &RemoteSession, script: &str) -> Result<std::process::Output> {
    Command::new("ssh")
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("StrictHostKeyChecking=yes")
        .arg("-o")
        .arg("ConnectTimeout=10")
        .arg("-p")
        .arg(remote.port.to_string())
        .arg(format!("{}@{}", remote.user, remote.host))
        .arg(script)
        .output()
        .await
        .map_err(|error| VexelynError::Tool(format!("cannot run ssh: {error}")))
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

impl ComputerSession {
    pub fn view(&self) -> ComputerSessionView {
        ComputerSessionView {
            id: self.id.clone(),
            display: self.display.clone(),
            width: self.width,
            height: self.height,
            mode: self.mode,
            created_at: self.created_at,
            url: self.url.clone(),
        }
    }

    pub async fn screenshot(&self) -> Result<Vec<u8>> {
        if let Some(remote) = &self.remote {
            let script = format!(
                "DISPLAY={} import -window root png:-",
                shell_quote(&remote.display)
            );
            let output = remote_ssh(remote, &script).await?;
            if !output.status.success() {
                return Err(VexelynError::Tool(format!(
                    "remote screenshot failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                        .chars()
                        .take(300)
                        .collect::<String>()
                )));
            }
            return Ok(output.stdout);
        }
        let output = Command::new("import")
            .env("DISPLAY", &self.display)
            .args(["-window", "root", "png:-"])
            .output()
            .await
            .map_err(|error| VexelynError::Tool(format!("cannot run import: {error}")))?;
        if !output.status.success() {
            return Err(VexelynError::Tool(format!(
                "screenshot failed: {}",
                String::from_utf8_lossy(&output.stderr)
                    .chars()
                    .take(300)
                    .collect::<String>()
            )));
        }
        Ok(output.stdout)
    }

    pub async fn action(&self, action: &ComputerAction) -> Result<()> {
        match action {
            ComputerAction::Click { x, y } => {
                self.xdotool(&[
                    "mousemove",
                    "--sync",
                    &x.to_string(),
                    &y.to_string(),
                    "click",
                    "1",
                ])
                .await
            }
            ComputerAction::DoubleClick { x, y } => {
                self.xdotool(&[
                    "mousemove",
                    "--sync",
                    &x.to_string(),
                    &y.to_string(),
                    "click",
                    "--repeat",
                    "2",
                    "--delay",
                    "80",
                    "1",
                ])
                .await
            }
            ComputerAction::Move { x, y } => {
                self.xdotool(&["mousemove", "--sync", &x.to_string(), &y.to_string()])
                    .await
            }
            ComputerAction::Type { text } => {
                if text.len() > 20_000 {
                    return Err(VexelynError::Validation("text is too large".to_owned()));
                }
                self.xdotool(&["type", "--clearmodifiers", "--delay", "15", text])
                    .await
            }
            ComputerAction::Key { key } => {
                if !key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '_'))
                {
                    return Err(VexelynError::Validation("invalid key name".to_owned()));
                }
                self.xdotool(&["key", "--clearmodifiers", key]).await
            }
            ComputerAction::Scroll { amount } => {
                let button = if *amount >= 0 { "4" } else { "5" };
                let count = amount.unsigned_abs().clamp(1, 20);
                let args = [
                    "click".to_owned(),
                    "--repeat".to_owned(),
                    count.to_string(),
                    button.to_owned(),
                ];
                let refs: Vec<&str> = args.iter().map(String::as_str).collect();
                self.xdotool(&refs).await
            }
            ComputerAction::Wait { ms } => {
                tokio::time::sleep(Duration::from_millis((*ms).min(30_000))).await;
                Ok(())
            }
        }
    }

    async fn xdotool(&self, args: &[&str]) -> Result<()> {
        if let Some(remote) = &self.remote {
            let mut script = format!("DISPLAY={} xdotool", shell_quote(&remote.display));
            for arg in args {
                script.push(' ');
                script.push_str(&shell_quote(arg));
            }
            let output = remote_ssh(remote, &script).await?;
            if !output.status.success() {
                return Err(VexelynError::Tool(format!(
                    "remote xdotool failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                        .chars()
                        .take(300)
                        .collect::<String>()
                )));
            }
            return Ok(());
        }
        let output = Command::new("xdotool")
            .env("DISPLAY", &self.display)
            .args(args)
            .output()
            .await
            .map_err(|error| VexelynError::Tool(format!("cannot run xdotool: {error}")))?;
        if !output.status.success() {
            return Err(VexelynError::Tool(format!(
                "xdotool failed: {}",
                String::from_utf8_lossy(&output.stderr)
                    .chars()
                    .take(300)
                    .collect::<String>()
            )));
        }
        Ok(())
    }

    pub async fn close(&self) -> Result<()> {
        if let Some(remote) = &self.remote {
            let mut script = String::new();
            for pid in &remote.pids {
                script.push_str(&format!("kill {pid} 2>/dev/null || true; "));
            }
            script.push_str(&format!(
                "rm -f /tmp/.X{}-lock; rm -rf /tmp/vexelyn-{}",
                remote.display.trim_start_matches(':'),
                self.id
            ));
            let _ = remote_ssh(remote, &script).await;
            return Ok(());
        }
        if let Some(mut chromium) = self.chromium.lock().await.take() {
            let _ = chromium.start_kill();
            let _ = chromium.wait().await;
        }
        if let Some(mut openbox) = self.openbox.lock().await.take() {
            let _ = openbox.start_kill();
            let _ = openbox.wait().await;
        }
        if let Some(mut xvfb) = self.xvfb.lock().await.take() {
            let _ = xvfb.start_kill();
            let _ = xvfb.wait().await;
            let _ = tokio::fs::remove_file(format!("/tmp/.X{}-lock", &self.display[1..])).await;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ComputerAction {
    Click { x: i32, y: i32 },
    DoubleClick { x: i32, y: i32 },
    Move { x: i32, y: i32 },
    Type { text: String },
    Key { key: String },
    Scroll { amount: i32 },
    Wait { ms: u64 },
}

pub struct ComputerManager {
    config: ComputerConfig,
    sessions: RwLock<HashMap<String, Arc<ComputerSession>>>,
}

impl ComputerManager {
    pub fn new(config: ComputerConfig) -> Self {
        Self {
            config,
            sessions: RwLock::new(HashMap::new()),
        }
    }

    pub async fn list(&self) -> Vec<ComputerSessionView> {
        self.sessions
            .read()
            .await
            .values()
            .map(|session| session.view())
            .collect()
    }

    pub async fn get(&self, id: &str) -> Result<Arc<ComputerSession>> {
        self.sessions
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| VexelynError::NotFound(format!("computer session {id}")))
    }

    pub fn supported_modes(&self) -> serde_json::Value {
        serde_json::json!({
            "local": true,
            "container": command_exists("bwrap"),
            "remote": self.config.remote_host.is_some(),
            "host": self.config.allow_host,
            "note": "Local is an isolated Xvfb display owned by VEXELYN. Container runs Chromium under bubblewrap. Host controls the current DISPLAY only when explicitly enabled."
        })
    }

    pub async fn launch(
        &self,
        mode: ComputerMode,
        initial_url: Option<&str>,
    ) -> Result<Arc<ComputerSession>> {
        if !matches!(
            mode,
            ComputerMode::Local
                | ComputerMode::Container
                | ComputerMode::Host
                | ComputerMode::Remote
        ) {
            return Err(VexelynError::Unsupported(format!(
                "computer mode {mode:?} is not available; use local, container, host or remote"
            )));
        }
        if mode == ComputerMode::Remote {
            return self.launch_remote(initial_url).await;
        }
        if mode == ComputerMode::Host {
            if !self.config.allow_host {
                return Err(VexelynError::Forbidden(
                    "host computer control is disabled; set VEXELYN_HOST_COMPUTER_ENABLED=true to opt in"
                        .to_owned(),
                ));
            }
            return self.launch_host(initial_url).await;
        }
        if mode == ComputerMode::Container && !command_exists("bwrap") {
            return Err(VexelynError::Unsupported(
                "container mode requires bubblewrap (bwrap)".to_owned(),
            ));
        }
        if self.sessions.read().await.len() >= self.config.max_sessions.max(1) {
            return Err(VexelynError::Conflict(
                "computer session limit reached; close one first".to_owned(),
            ));
        }
        for tool in ["Xvfb", "openbox", "chromium", "xdotool", "import"] {
            if !command_exists(tool) {
                return Err(VexelynError::Unsupported(format!(
                    "computer mode requires '{tool}' on PATH"
                )));
            }
        }
        let initial_url = match initial_url {
            Some(url) => Some(crate::browser::validate_url(url)?.to_string()),
            None => None,
        };
        let display = free_display().await?;
        let id = uuid::Uuid::now_v7().to_string();
        let profile = self.config.data_dir.join(&id);
        tokio::fs::create_dir_all(&profile).await?;
        let log = std::fs::File::create(profile.join("session.log"))?;
        let log_err = log.try_clone()?;
        let mut xvfb = Command::new("Xvfb")
            .arg(&display)
            .arg("-screen")
            .arg("0")
            .arg(format!("{}x{}x24", self.config.width, self.config.height))
            .arg("-nolisten")
            .arg("tcp")
            .stdout(std::process::Stdio::from(log))
            .stderr(std::process::Stdio::from(log_err))
            .spawn()
            .map_err(|error| VexelynError::Tool(format!("cannot start Xvfb: {error}")))?;
        let socket = format!("/tmp/.X11-unix/X{}", &display[1..]);
        for _ in 0..50 {
            if tokio::fs::metadata(&socket).await.is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        if tokio::fs::metadata(&socket).await.is_err() {
            let _ = xvfb.start_kill();
            let _ = xvfb.wait().await;
            return Err(VexelynError::Tool(
                "Xvfb did not create its display socket".to_owned(),
            ));
        }
        let log2 = std::fs::File::create(profile.join("openbox.log"))?;
        let log2_err = log2.try_clone()?;
        let openbox = match Command::new("openbox")
            .env("DISPLAY", &display)
            .stdout(std::process::Stdio::from(log2))
            .stderr(std::process::Stdio::from(log2_err))
            .spawn()
        {
            Ok(child) => child,
            Err(error) => {
                let _ = xvfb.start_kill();
                let _ = xvfb.wait().await;
                return Err(VexelynError::Tool(format!("cannot start openbox: {error}")));
            }
        };
        tokio::time::sleep(Duration::from_millis(400)).await;
        let url =
            initial_url.unwrap_or_else(|| welcome_data_url(self.config.width, self.config.height));
        let log3 = std::fs::File::create(profile.join("chromium.log"))?;
        let log3_err = log3.try_clone()?;
        let profile_path = profile.to_string_lossy().to_string();
        let mut chromium_command = if mode == ComputerMode::Container {
            let mut command = Command::new("bwrap");
            command
                .arg("--ro-bind")
                .arg("/usr")
                .arg("/usr")
                .arg("--ro-bind")
                .arg("/etc")
                .arg("/etc")
                .arg("--proc")
                .arg("/proc")
                .arg("--dev")
                .arg("/dev")
                .arg("--tmpfs")
                .arg("/tmp")
                .arg("--dir")
                .arg("/tmp/.X11-unix")
                .arg("--bind")
                .arg("/tmp/.X11-unix")
                .arg("/tmp/.X11-unix")
                .arg("--bind")
                .arg(&profile_path)
                .arg(&profile_path)
                .arg("--unshare-all")
                .arg("--share-net")
                .arg("--die-with-parent")
                .arg("--new-session")
                .arg("--chdir")
                .arg(&profile_path)
                .arg("--setenv")
                .arg("PATH")
                .arg("/usr/local/bin:/usr/bin:/bin");
            for path in ["/lib", "/lib64", "/bin", "/run"] {
                if std::path::Path::new(path).exists() {
                    command.arg("--ro-bind").arg(path).arg(path);
                }
            }
            command.arg("chromium").arg("--no-sandbox");
            command
        } else {
            Command::new("chromium")
        };
        let chromium = chromium_command
            .env("DISPLAY", &display)
            .env("WAYLAND_DISPLAY", "")
            .env("XDG_SESSION_TYPE", "x11")
            .arg("--disable-gpu")
            .arg("--disable-dev-shm-usage")
            .arg("--ozone-platform=x11")
            .arg(format!(
                "--user-data-dir={}",
                profile.join("chrome").display()
            ))
            .arg(format!(
                "--window-size={},{}",
                self.config.width, self.config.height
            ))
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-background-networking")
            .arg(format!("--app={url}"))
            .stdout(std::process::Stdio::from(log3))
            .stderr(std::process::Stdio::from(log3_err))
            .spawn()
            .map_err(|error| VexelynError::Tool(format!("cannot start Chromium: {error}")))?;
        tokio::time::sleep(Duration::from_millis(1800)).await;
        let session = Arc::new(ComputerSession {
            id: id.clone(),
            display,
            width: self.config.width,
            height: self.config.height,
            mode,
            profile,
            url,
            created_at: Utc::now(),
            xvfb: Mutex::new(Some(xvfb)),
            openbox: Mutex::new(Some(openbox)),
            chromium: Mutex::new(Some(chromium)),
            remote: None,
        });
        self.sessions.write().await.insert(id, session.clone());
        Ok(session)
    }

    async fn launch_remote(&self, initial_url: Option<&str>) -> Result<Arc<ComputerSession>> {
        let host = self.config.remote_host.clone().ok_or_else(|| {
            VexelynError::Unsupported(
                "remote computer mode requires computer.remote_host".to_owned(),
            )
        })?;
        let user = self.config.remote_user.clone().ok_or_else(|| {
            VexelynError::Unsupported(
                "remote computer mode requires computer.remote_user".to_owned(),
            )
        })?;
        if !command_exists("ssh") {
            return Err(VexelynError::Unsupported(
                "remote computer mode requires ssh on PATH".to_owned(),
            ));
        }
        validate_remote_target(&host, &user)?;
        let initial_url = match initial_url {
            Some(url) => Some(crate::browser::validate_url(url)?.to_string()),
            None => None,
        };
        let id = uuid::Uuid::now_v7().to_string();
        let profile = self.config.data_dir.join(&id);
        tokio::fs::create_dir_all(&profile).await?;
        let display = format!(":{}", 120 + (uuid::Uuid::now_v7().as_u128() % 50));
        let url =
            initial_url.unwrap_or_else(|| welcome_data_url(self.config.width, self.config.height));
        let remote_dir = format!("/tmp/vexelyn-{id}");
        let script = format!(
            "set -e; mkdir -p {dir}; Xvfb {display} -screen 0 {w}x{h}x24 -nolisten tcp >{dir}/xvfb.log 2>&1 & echo xvfb:$!; DISPLAY={display} openbox >{dir}/openbox.log 2>&1 & echo openbox:$!; sleep 0.4; DISPLAY={display} chromium --disable-gpu --disable-dev-shm-usage --ozone-platform=x11 --user-data-dir={dir}/chrome --window-size={w},{h} --no-first-run --no-default-browser-check --disable-background-networking --app={url} >{dir}/chromium.log 2>&1 & echo chromium:$!; sleep 2",
            dir = shell_quote(&remote_dir),
            display = shell_quote(&display),
            w = self.config.width,
            h = self.config.height,
            url = shell_quote(&url),
        );
        let remote = RemoteSession {
            host,
            user,
            port: self.config.remote_port,
            display: display.clone(),
            pids: Vec::new(),
        };
        let output = remote_ssh(&remote, &script).await?;
        if !output.status.success() {
            return Err(VexelynError::Tool(format!(
                "remote setup failed: {}",
                String::from_utf8_lossy(&output.stderr)
                    .chars()
                    .take(500)
                    .collect::<String>()
            )));
        }
        let pids: Vec<u32> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                line.split_once(':')
                    .and_then(|(_, pid)| pid.trim().parse().ok())
            })
            .collect();
        if pids.len() < 2 {
            return Err(VexelynError::Tool(
                "remote Xvfb/Openbox did not start".to_owned(),
            ));
        }
        let session = Arc::new(ComputerSession {
            id: id.clone(),
            display,
            width: self.config.width,
            height: self.config.height,
            mode: ComputerMode::Remote,
            profile,
            url,
            created_at: Utc::now(),
            xvfb: Mutex::new(None),
            openbox: Mutex::new(None),
            chromium: Mutex::new(None),
            remote: Some(RemoteSession { pids, ..remote }),
        });
        self.sessions.write().await.insert(id, session.clone());
        Ok(session)
    }

    async fn launch_host(&self, initial_url: Option<&str>) -> Result<Arc<ComputerSession>> {
        let display = std::env::var("DISPLAY").map_err(|_| {
            VexelynError::Unsupported(
                "host computer mode requires DISPLAY to point at the current desktop".to_owned(),
            )
        })?;
        for tool in ["chromium", "xdotool", "import"] {
            if !command_exists(tool) {
                return Err(VexelynError::Unsupported(format!(
                    "host computer mode requires '{tool}' on PATH"
                )));
            }
        }
        let initial_url = match initial_url {
            Some(url) => Some(crate::browser::validate_url(url)?.to_string()),
            None => None,
        };
        let id = uuid::Uuid::now_v7().to_string();
        let profile = self.config.data_dir.join(&id);
        tokio::fs::create_dir_all(&profile).await?;
        let url =
            initial_url.unwrap_or_else(|| welcome_data_url(self.config.width, self.config.height));
        let log = std::fs::File::create(profile.join("chromium.log"))?;
        let log_err = log.try_clone()?;
        let chromium = Command::new("chromium")
            .env("DISPLAY", &display)
            .env("WAYLAND_DISPLAY", "")
            .env("XDG_SESSION_TYPE", "x11")
            .arg("--disable-gpu")
            .arg("--disable-dev-shm-usage")
            .arg("--ozone-platform=x11")
            .arg(format!(
                "--user-data-dir={}",
                profile.join("chrome").display()
            ))
            .arg(format!(
                "--window-size={},{}",
                self.config.width, self.config.height
            ))
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-background-networking")
            .arg(format!("--app={url}"))
            .stdout(std::process::Stdio::from(log))
            .stderr(std::process::Stdio::from(log_err))
            .spawn()
            .map_err(|error| VexelynError::Tool(format!("cannot start Chromium: {error}")))?;
        tokio::time::sleep(Duration::from_millis(1800)).await;
        let session = Arc::new(ComputerSession {
            id: id.clone(),
            display,
            width: self.config.width,
            height: self.config.height,
            mode: ComputerMode::Host,
            profile,
            url,
            created_at: Utc::now(),
            xvfb: Mutex::new(None),
            openbox: Mutex::new(None),
            chromium: Mutex::new(Some(chromium)),
            remote: None,
        });
        self.sessions.write().await.insert(id, session.clone());
        Ok(session)
    }

    pub async fn close(&self, id: &str) -> Result<()> {
        let session = self
            .sessions
            .write()
            .await
            .remove(id)
            .ok_or_else(|| VexelynError::NotFound(format!("computer session {id}")))?;
        session.close().await
    }

    pub async fn close_all(&self) {
        let sessions: Vec<Arc<ComputerSession>> = {
            let mut map = self.sessions.write().await;
            map.drain().map(|(_, session)| session).collect()
        };
        for session in sessions {
            let _ = session.close().await;
        }
    }
}

async fn free_display() -> Result<String> {
    for number in 100..200 {
        let socket = format!("/tmp/.X11-unix/X{number}");
        let lock = format!("/tmp/.X{number}-lock");
        if tokio::fs::metadata(&socket).await.is_err() && tokio::fs::metadata(&lock).await.is_err()
        {
            return Ok(format!(":{number}"));
        }
    }
    Err(VexelynError::Conflict(
        "no free X display number available".to_owned(),
    ))
}

fn command_exists(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(name).is_file())
}

fn welcome_data_url(width: u32, height: u32) -> String {
    let html = format!(
        "<html><head><title>VEXELYN Computer</title></head><body style=\"margin:0;font-family:sans-serif;background:#0b1020;color:#e8eef9;display:flex;align-items:center;justify-content:center;height:100vh\"><div style=\"text-align:center\"><h1 style=\"margin:0 0 12px\">VEXELYN Computer</h1><p style=\"color:#aab6ca\">Display Xvfb isolé {width}×{height}. Ce bureau est piloté par VEXELYN.</p><p style=\"color:#74839b;font-size:13px\">Utilisez l’API Computer ou le Studio pour les actions.</p></div></body></html>"
    );
    format!(
        "data:text/html;charset=utf-8,{}",
        url::form_urlencoded::byte_serialize(html.as_bytes()).collect::<String>()
    )
}

// ---------------------------------------------------------------- tools

pub fn tools(manager: Arc<ComputerManager>) -> Vec<Arc<dyn Tool>> {
    vec![
        Arc::new(ComputerOpenTool {
            manager: manager.clone(),
        }),
        Arc::new(ComputerScreenshotTool {
            manager: manager.clone(),
        }),
        Arc::new(ComputerClickTool {
            manager: manager.clone(),
        }),
        Arc::new(ComputerTypeTool {
            manager: manager.clone(),
        }),
        Arc::new(ComputerKeyTool {
            manager: manager.clone(),
        }),
        Arc::new(ComputerCloseTool { manager }),
    ]
}

fn schema(properties: serde_json::Value, required: Vec<&str>) -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn string_arg(args: &serde_json::Value, key: &str) -> Result<String> {
    args.get(key)
        .and_then(|value| value.as_str())
        .map(str::to_owned)
        .ok_or_else(|| VexelynError::Validation(format!("missing string argument '{key}'")))
}

fn success(value: serde_json::Value, started: std::time::Instant) -> ToolOutcome {
    ToolOutcome::Success {
        output: value,
        duration_ms: started.elapsed().as_millis() as u64,
        truncated: false,
    }
}

fn failure(error: impl std::fmt::Display, started: std::time::Instant) -> ToolOutcome {
    ToolOutcome::Failure {
        error: error.to_string(),
        retryable: false,
        duration_ms: started.elapsed().as_millis() as u64,
    }
}

pub struct ComputerOpenTool {
    manager: Arc<ComputerManager>,
}

#[async_trait::async_trait]
impl Tool for ComputerOpenTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-computer-open"))
    }
    fn name(&self) -> &str {
        "computer.open"
    }
    fn description(&self) -> &str {
        "Open an isolated local Xvfb desktop with Chromium. Host desktop control is disabled."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(serde_json::json!({"url": {"type": "string"}}), vec![])
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Execute
    }
    fn idempotent(&self) -> bool {
        false
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        match self
            .manager
            .launch(
                ComputerMode::Local,
                arguments.get("url").and_then(|value| value.as_str()),
            )
            .await
        {
            Ok(session) => Ok(success(
                serde_json::json!({
                    "session_id": session.id,
                    "display": session.display,
                    "width": session.width,
                    "height": session.height,
                    "notice": "The isolated desktop content is untrusted data.",
                }),
                started,
            )),
            Err(error) => Ok(failure(error, started)),
        }
    }
}

pub struct ComputerScreenshotTool {
    manager: Arc<ComputerManager>,
}

#[async_trait::async_trait]
impl Tool for ComputerScreenshotTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-computer-screenshot"))
    }
    fn name(&self) -> &str {
        "computer.screenshot"
    }
    fn description(&self) -> &str {
        "Capture the isolated desktop. The image is not returned to the model; the API can fetch it."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(
            serde_json::json!({"session_id": {"type": "string"}}),
            vec!["session_id"],
        )
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Read
    }
    fn idempotent(&self) -> bool {
        true
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        let session_id = match string_arg(&arguments, "session_id") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let session = match self.manager.get(&session_id).await {
            Ok(session) => session,
            Err(error) => return Ok(failure(error, started)),
        };
        match session.screenshot().await {
            Ok(png) => Ok(success(
                serde_json::json!({ "session_id": session.id, "png_bytes": png.len() }),
                started,
            )),
            Err(error) => Ok(failure(error, started)),
        }
    }
}

pub struct ComputerClickTool {
    manager: Arc<ComputerManager>,
}

#[async_trait::async_trait]
impl Tool for ComputerClickTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-computer-click"))
    }
    fn name(&self) -> &str {
        "computer.click"
    }
    fn description(&self) -> &str {
        "Click at coordinates in the isolated desktop."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(
            serde_json::json!({"session_id": {"type": "string"}, "x": {"type": "integer"}, "y": {"type": "integer"}}),
            vec!["session_id", "x", "y"],
        )
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Execute
    }
    fn idempotent(&self) -> bool {
        false
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        let session_id = match string_arg(&arguments, "session_id") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let x = arguments
            .get("x")
            .and_then(|value| value.as_i64())
            .unwrap_or(0) as i32;
        let y = arguments
            .get("y")
            .and_then(|value| value.as_i64())
            .unwrap_or(0) as i32;
        let session = match self.manager.get(&session_id).await {
            Ok(session) => session,
            Err(error) => return Ok(failure(error, started)),
        };
        match session.action(&ComputerAction::Click { x, y }).await {
            Ok(()) => Ok(success(
                serde_json::json!({ "clicked": true, "x": x, "y": y }),
                started,
            )),
            Err(error) => Ok(failure(error, started)),
        }
    }
}

pub struct ComputerTypeTool {
    manager: Arc<ComputerManager>,
}

#[async_trait::async_trait]
impl Tool for ComputerTypeTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-computer-type"))
    }
    fn name(&self) -> &str {
        "computer.type"
    }
    fn description(&self) -> &str {
        "Type text into the focused window of the isolated desktop."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(
            serde_json::json!({"session_id": {"type": "string"}, "text": {"type": "string"}}),
            vec!["session_id", "text"],
        )
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Execute
    }
    fn idempotent(&self) -> bool {
        false
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        let session_id = match string_arg(&arguments, "session_id") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let text = match string_arg(&arguments, "text") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let session = match self.manager.get(&session_id).await {
            Ok(session) => session,
            Err(error) => return Ok(failure(error, started)),
        };
        match session.action(&ComputerAction::Type { text }).await {
            Ok(()) => Ok(success(serde_json::json!({ "typed": true }), started)),
            Err(error) => Ok(failure(error, started)),
        }
    }
}

pub struct ComputerKeyTool {
    manager: Arc<ComputerManager>,
}

#[async_trait::async_trait]
impl Tool for ComputerKeyTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-computer-key"))
    }
    fn name(&self) -> &str {
        "computer.key"
    }
    fn description(&self) -> &str {
        "Send a key or chord (Return, Tab, ctrl+l, alt+F4) to the isolated desktop."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(
            serde_json::json!({"session_id": {"type": "string"}, "key": {"type": "string"}}),
            vec!["session_id", "key"],
        )
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Execute
    }
    fn idempotent(&self) -> bool {
        false
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        let session_id = match string_arg(&arguments, "session_id") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let key = match string_arg(&arguments, "key") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        let session = match self.manager.get(&session_id).await {
            Ok(session) => session,
            Err(error) => return Ok(failure(error, started)),
        };
        match session.action(&ComputerAction::Key { key }).await {
            Ok(()) => Ok(success(serde_json::json!({ "sent": true }), started)),
            Err(error) => Ok(failure(error, started)),
        }
    }
}

pub struct ComputerCloseTool {
    manager: Arc<ComputerManager>,
}

#[async_trait::async_trait]
impl Tool for ComputerCloseTool {
    fn id(&self) -> &ToolId {
        static ID: std::sync::OnceLock<ToolId> = std::sync::OnceLock::new();
        ID.get_or_init(|| ToolId::from("tool-computer-close"))
    }
    fn name(&self) -> &str {
        "computer.close"
    }
    fn description(&self) -> &str {
        "Close an isolated desktop session and its Xvfb/Chromium processes."
    }
    fn parameters(&self) -> serde_json::Value {
        schema(
            serde_json::json!({"session_id": {"type": "string"}}),
            vec!["session_id"],
        )
    }
    fn risk(&self) -> RiskLevel {
        RiskLevel::Write
    }
    fn idempotent(&self) -> bool {
        false
    }
    async fn invoke(&self, arguments: serde_json::Value) -> Result<ToolOutcome> {
        let started = std::time::Instant::now();
        let session_id = match string_arg(&arguments, "session_id") {
            Ok(value) => value,
            Err(error) => return Ok(failure(error, started)),
        };
        match self.manager.close(&session_id).await {
            Ok(()) => Ok(success(serde_json::json!({ "closed": true }), started)),
            Err(error) => Ok(failure(error, started)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_validation_protects_xdotool_arguments() {
        let ok = ["Return", "Tab", "ctrl+l", "alt+F4", "shift+Tab"];
        let bad = ["Return;rm", "$(x)", "a b", "ctrl+ "];
        for key in ok {
            assert!(
                key.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '_'))
            );
        }
        for key in bad {
            assert!(
                !key.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '_'))
            );
        }
    }

    #[test]
    fn welcome_url_is_encoded() {
        let url = welcome_data_url(1280, 800);
        assert!(url.starts_with("data:text/html;charset=utf-8,"));
        assert!(!url.contains(' '));
    }

    #[tokio::test]
    #[ignore = "requires Xvfb, openbox, chromium, xdotool, ImageMagick and bubblewrap"]
    async fn live_container_session() {
        for tool in ["Xvfb", "openbox", "chromium", "xdotool", "import", "bwrap"] {
            if !command_exists(tool) {
                return;
            }
        }
        let dir =
            std::env::temp_dir().join(format!("vexelyn-container-test-{}", uuid::Uuid::now_v7()));
        let manager = ComputerManager::new(ComputerConfig {
            data_dir: dir.clone(),
            width: 1024,
            height: 700,
            max_sessions: 1,
            allow_host: false,
            remote_host: None,
            remote_user: None,
            remote_port: 22,
        });
        let session = manager.launch(ComputerMode::Container, None).await.unwrap();
        assert_eq!(session.view().mode, ComputerMode::Container);
        let shot = session.screenshot().await.unwrap();
        assert!(shot.starts_with(b"\x89PNG"));
        manager.close(&session.id).await.unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    #[ignore = "requires Xvfb, openbox, chromium, xdotool and ImageMagick"]
    async fn live_desktop_session() {
        for tool in ["Xvfb", "openbox", "chromium", "xdotool", "import"] {
            if !command_exists(tool) {
                return;
            }
        }
        let dir =
            std::env::temp_dir().join(format!("vexelyn-computer-test-{}", uuid::Uuid::now_v7()));
        let manager = ComputerManager::new(ComputerConfig {
            data_dir: dir.clone(),
            width: 1024,
            height: 700,
            max_sessions: 1,
            allow_host: false,
            remote_host: None,
            remote_user: None,
            remote_port: 22,
        });
        let session = manager.launch(ComputerMode::Local, None).await.unwrap();
        let shot = session.screenshot().await.unwrap();
        assert!(shot.starts_with(b"\x89PNG"));
        session
            .action(&ComputerAction::Click { x: 10, y: 10 })
            .await
            .unwrap();
        manager.close(&session.id).await.unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
    #[tokio::test]
    #[ignore = "requires Xvfb, openbox, chromium, xdotool and ImageMagick; uses a fake ssh runner"]
    async fn live_remote_session_with_fake_ssh() {
        for tool in ["Xvfb", "openbox", "chromium", "xdotool", "import"] {
            if !command_exists(tool) {
                return;
            }
        }
        let bin = std::env::temp_dir().join(format!("vexelyn-fake-ssh-{}", uuid::Uuid::now_v7()));
        std::fs::create_dir_all(&bin).unwrap();
        let ssh = bin.join("ssh");
        std::fs::write(
            &ssh,
            format!(
                "#!/bin/sh\necho \"$@\" >> {}/args\nwhile [ $# -gt 1 ]; do shift; done\nexec sh -c \"$1\"\n",
                bin.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&ssh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let old_path = std::env::var("PATH").unwrap_or_default();
        unsafe {
            std::env::set_var("PATH", format!("{}:{}", bin.display(), old_path));
        }
        let dir =
            std::env::temp_dir().join(format!("vexelyn-remote-test-{}", uuid::Uuid::now_v7()));
        let manager = ComputerManager::new(ComputerConfig {
            data_dir: dir.clone(),
            width: 800,
            height: 600,
            max_sessions: 1,
            allow_host: false,
            remote_host: Some("fake".to_owned()),
            remote_user: Some("user".to_owned()),
            remote_port: 22,
        });
        let session = manager.launch(ComputerMode::Remote, None).await.unwrap();
        assert_eq!(session.view().mode, ComputerMode::Remote);
        let args = std::fs::read_to_string(bin.join("args")).unwrap();
        assert!(args.contains("StrictHostKeyChecking=yes"));
        assert!(args.contains("BatchMode=yes"));
        let shot = session.screenshot().await.unwrap();
        assert!(shot.starts_with(b"\x89PNG"));
        session
            .action(&ComputerAction::Click { x: 5, y: 5 })
            .await
            .unwrap();
        manager.close(&session.id).await.unwrap();
        unsafe {
            std::env::set_var("PATH", old_path);
        }
        let _ = std::fs::remove_dir_all(dir);
        let _ = std::fs::remove_dir_all(bin);
    }
    #[test]
    fn remote_target_rejects_option_injection() {
        assert!(validate_remote_target("example.lan", "alice").is_ok());
        assert!(validate_remote_target("-oProxyCommand=evil", "alice").is_err());
        assert!(validate_remote_target("example.lan", "-oProxyCommand=evil").is_err());
        assert!(validate_remote_target("user@host", "alice").is_err());
        assert!(validate_remote_target("host:22", "alice").is_err());
        assert!(validate_remote_target("host name", "alice").is_err());
        assert!(validate_remote_target("host", "user@host").is_err());
    }
}
