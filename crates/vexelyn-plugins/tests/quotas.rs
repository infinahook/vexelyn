//! Real runtime quota test: a plugin with a 1s runtime budget is stopped when
//! exceeded; the sandbox (bubblewrap) and prlimit must be available.

use std::path::PathBuf;
use vexelyn_plugins::manager::PluginManager;
use vexelyn_store::Database;

async fn copy_hello_with_quotas() -> PathBuf {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/hello");
    let target = std::env::temp_dir().join(format!("vexelyn-quota-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&target).unwrap();
    std::fs::copy(source.join("server.py"), target.join("server.py")).unwrap();
    let manifest = serde_json::json!({
        "name": "hello-quota",
        "version": "0.1.0",
        "description": "quota test",
        "entrypoint": "server.py",
        "args": [],
        "permissions": [],
        "protocol": "mcp-stdio",
        "profile": "restricted",
        "quotas": { "max_runtime_seconds": 1, "init_timeout_seconds": 10 }
    });
    std::fs::write(
        target.join("plugin.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    target
}

#[tokio::test]
async fn runtime_quota_stops_the_plugin_on_excess() {
    let bwrap = std::process::Command::new("bwrap")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false);
    if !bwrap {
        eprintln!("bwrap unavailable: skipping runtime quota test");
        return;
    }
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Quota").await.unwrap();
    let data_dir =
        std::env::temp_dir().join(format!("vexelyn-quota-data-{}", uuid::Uuid::now_v7()));
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());
    let source = copy_hello_with_quotas().await;
    let plugin = manager.install(&source).await.unwrap();
    assert_eq!(plugin.profile, "restricted");
    assert_eq!(plugin.enforced["max_runtime_seconds"], 1);
    assert_eq!(plugin.enforced["network"], false);
    let plugin = manager.enable(&plugin.id).await.unwrap();
    let plugin = manager.start(&plugin.id).await.unwrap();
    assert_eq!(plugin.status, "running");
    let ok = manager
        .call(&plugin.id, "echo", serde_json::json!({"text": "before"}))
        .await
        .unwrap();
    assert_eq!(ok["content"][0]["text"], "before");
    tokio::time::sleep(std::time::Duration::from_millis(1300)).await;
    let error = manager
        .call(&plugin.id, "echo", serde_json::json!({"text": "after"}))
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("runtime quota"),
        "expected runtime quota error, got {error}"
    );
    let view = manager.list().await.unwrap();
    let view = view.iter().find(|item| item.id == plugin.id).unwrap();
    assert_eq!(view.status, "error");
    manager.uninstall(&plugin.id).await.unwrap();
    let _ = std::fs::remove_dir_all(source);
    let _ = std::fs::remove_dir_all(data_dir);
}
