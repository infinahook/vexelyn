use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

fn main() -> anyhow::Result<()> {
    let config = vexelyn_domain::config::AppConfig::load(None)?;
    let url = config.base_url();
    let token = config.storage.data_dir.join("api-token");
    if !healthy(&url) {
        let server = sibling("vexelyn-server")?;
        let log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(config.storage.data_dir.join("vexelyn.log"))?;
        Command::new(server)
            .arg("--no-open")
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log))
            .spawn()?;
        let mut ready = false;
        for _ in 0..60 {
            std::thread::sleep(Duration::from_millis(250));
            if healthy(&url) {
                ready = true;
                break;
            }
        }
        anyhow::ensure!(ready, "VEXELYN server did not become healthy");
    }
    anyhow::ensure!(token.exists(), "VEXELYN is not initialized");
    let profile = config.storage.data_dir.join("desktop-profile");
    std::fs::create_dir_all(&profile)?;
    for browser in [
        "chromium",
        "chromium-browser",
        "google-chrome",
        "microsoft-edge",
    ] {
        if which(browser).is_some() {
            Command::new(browser)
                .arg(format!("--app={url}"))
                .arg("--user-data-dir")
                .arg(&profile)
                .arg("--no-first-run")
                .arg("--no-default-browser-check")
                .spawn()?;
            return Ok(());
        }
    }
    Command::new("xdg-open").arg(&url).spawn()?;
    Ok(())
}

fn healthy(url: &str) -> bool {
    ureq_get(url).is_some()
}

fn ureq_get(url: &str) -> Option<String> {
    use std::io::{Read, Write};
    let without = url.trim_start_matches("http://");
    let (host, port) = without.split_once(':')?;
    let mut stream = std::net::TcpStream::connect((host, port.parse().ok()?)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    write!(
        stream,
        "GET /healthz HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    Some(response)
}

fn sibling(name: &str) -> anyhow::Result<PathBuf> {
    if let Ok(path) = std::env::var("VEXELYN_SERVER_BIN") {
        return Ok(PathBuf::from(path));
    }
    let current = std::env::current_exe()?;
    let candidate = current.with_file_name(name);
    if candidate.exists() {
        return Ok(candidate);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let local = PathBuf::from(home).join(".local/bin").join(name);
        if local.exists() {
            return Ok(local);
        }
    }
    anyhow::bail!("{name} not found")
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}
