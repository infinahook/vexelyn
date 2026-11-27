use std::path::PathBuf;
use syntara_plugins::manager::PluginManager;
use syntara_store::Database;

#[tokio::test]
async fn install_enable_start_and_call_example_plugin() {
    if std::process::Command::new("python3")
        .arg("--version")
        .output()
        .map(|output| !output.status.success())
        .unwrap_or(true)
    {
        return;
    }
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let data_dir =
        std::env::temp_dir().join(format!("syntara-plugin-test-{}", uuid::Uuid::now_v7()));
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/hello");
    let plugin = manager.install(&source).await.unwrap();
    assert_eq!(plugin.name, "hello");
    assert!(!plugin.enabled);
    let plugin = manager.enable(&plugin.id).await.unwrap();
    assert!(plugin.enabled);
    let plugin = manager.start(&plugin.id).await.unwrap();
    assert_eq!(plugin.status, "running");
    assert!(plugin.tools.iter().any(|tool| tool.name == "echo"));
    let result = manager
        .call(
            &plugin.id,
            "echo",
            serde_json::json!({"text": "bonjour plugin"}),
        )
        .await
        .unwrap();
    assert_eq!(result["content"][0]["text"], "bonjour plugin");
    manager.uninstall(&plugin.id).await.unwrap();
    let _ = std::fs::remove_dir_all(data_dir);
}

#[tokio::test]
async fn rejects_manifest_escape() {
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let data_dir =
        std::env::temp_dir().join(format!("syntara-plugin-test-{}", uuid::Uuid::now_v7()));
    let source = std::env::temp_dir().join(format!("syntara-plugin-src-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join("plugin.json"),
        r#"{"name":"bad","version":"0.1.0","entrypoint":"../escape.py"}"#,
    )
    .unwrap();
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());
    assert!(manager.install(&source).await.is_err());
    let _ = std::fs::remove_dir_all(source);
    let _ = std::fs::remove_dir_all(data_dir);
}
