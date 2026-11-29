//! Chromium CDP smoke test for the Studio Ecosystem page (real server + app).

use std::time::Duration;

fn chromium_binary() -> String {
    for candidate in ["google-chrome", "chromium", "chromium-browser"] {
        if std::process::Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok()
        {
            return candidate.to_owned();
        }
    }
    "chromium".to_owned()
}

async fn wait_for_cdp(port: u16) -> bool {
    let client = reqwest::Client::new();
    for _ in 0..60 {
        if let Ok(response) = client
            .get(format!("http://127.0.0.1:{port}/json/version"))
            .timeout(Duration::from_millis(300))
            .send()
            .await
        {
            if response.status().is_success() {
                return true;
            }
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    false
}

#[tokio::test]
async fn studio_ecosystem_page_is_real_and_actions_work() {
    if std::process::Command::new(chromium_binary())
        .arg("--version")
        .output()
        .is_err()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut config = vexelyn_domain::config::AppConfig::default();
    config.storage.data_dir = dir.path().to_path_buf();
    config.storage.database_path = dir.path().join("vexelyn.db");
    config.storage.backups_dir = dir.path().join("backups");
    config.computer.session_root = dir.path().join("sessions");
    config.security.allowed_file_roots = vec![dir.path().to_path_buf()];
    config.security.allow_private_http = true;
    config.security.require_auth = false;
    config.ui.open_browser = false;
    let state = vexelyn_api::build_state(config).await.unwrap();
    let app = vexelyn_api::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let client = reqwest::Client::new();
    let created: serde_json::Value = client
        .post(format!("http://{address}/api/v1/ecosystem/apps/connector"))
        .json(&serde_json::json!({
            "name": "CDP app",
            "base_url": format!("http://{address}"),
            "test_path": "/healthz",
            "capabilities": [{ "id": "health", "method": "GET", "path": "/healthz" }]
        }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let app_id = created["app"]["id"].as_str().unwrap().to_owned();

    let debug_port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let mut browser = tokio::process::Command::new(chromium_binary())
        .args([
            "--headless=new",
            "--no-sandbox",
            "--disable-gpu",
            "--disable-dev-shm-usage",
            &format!("--user-data-dir={}", dir.path().join("profile").display()),
            &format!("--remote-debugging-port={debug_port}"),
            "about:blank",
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    assert!(
        wait_for_cdp(debug_port).await,
        "Chromium DevTools did not start"
    );
    let script =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/test/ecosystem_cdp.mjs");
    let output = tokio::process::Command::new("node")
        .arg(script)
        .arg(debug_port.to_string())
        .arg(format!("http://{address}/"))
        .arg(app_id)
        .output()
        .await
        .unwrap();
    let _ = browser.kill().await;
    assert!(
        output.status.success(),
        "CDP failed: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("ECOSYSTEM_CDP_OK"));
}
