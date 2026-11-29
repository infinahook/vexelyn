use std::collections::BTreeMap;
use vexelyn_mcp::client::{McpServerConfig, McpTransport};
use vexelyn_mcp::manager::McpManager;
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

#[tokio::test]
async fn stdio_mcp_initialize_list_and_call() {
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
    let vault = std::sync::Arc::new(VaultService::new(db.clone(), 15));
    let manager = McpManager::new(db.clone(), vault, workspace.id.to_string());
    let fixture =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/mock_mcp.py");
    let config = McpServerConfig {
        id: String::new(),
        name: "mock".to_owned(),
        transport: McpTransport::Stdio,
        command: Some("python3".to_owned()),
        args: vec![fixture.to_string_lossy().to_string()],
        cwd: None,
        env: BTreeMap::new(),
        endpoint: None,
        enabled: true,
        status: String::new(),
        tools: Vec::new(),
        allowed_tools: Vec::new(),
        last_error: None,
    };
    let created = manager.create(config).await.unwrap();
    assert_eq!(created.status, "disconnected");
    let connected = manager.connect(&created.id).await.unwrap();
    assert_eq!(connected.status, "connected");
    assert!(connected.tools.iter().any(|tool| tool.name == "echo"));

    let result = manager
        .call(&created.id, "echo", serde_json::json!({"text": "bonjour"}))
        .await
        .unwrap();
    assert_eq!(result["content"][0]["text"], "bonjour");

    let result = manager
        .call(&created.id, "sum", serde_json::json!({"a": 2, "b": 3}))
        .await
        .unwrap();
    assert_eq!(result["content"][0]["text"], "5");

    let resources = manager.resources(&created.id).await.unwrap();
    assert_eq!(resources.len(), 1);
    assert_eq!(resources[0]["uri"], "mock://note");
    assert_eq!(resources[0]["mimeType"], "text/plain");

    let prompts = manager.prompts(&created.id).await.unwrap();
    assert_eq!(prompts.len(), 1);
    assert_eq!(prompts[0]["name"], "summarize");

    let content = manager
        .read_resource(&created.id, "mock://note")
        .await
        .unwrap();
    assert_eq!(content["contents"][0]["text"], "contenu de mock://note");
    assert_eq!(content["contents"][0]["mimeType"], "text/plain");

    let prompt = manager
        .get_prompt(
            &created.id,
            "summarize",
            serde_json::json!({"text": "bonjour"}),
        )
        .await
        .unwrap();
    assert!(
        prompt["messages"][0]["content"]["text"]
            .as_str()
            .unwrap()
            .contains("bonjour")
    );

    manager.disconnect(&created.id).await.unwrap();
    assert!(manager.resources(&created.id).await.is_err());
    assert!(manager.prompts(&created.id).await.is_err());
    manager.close_all().await;
}

#[tokio::test]
async fn rejects_invalid_stdio_config() {
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = std::sync::Arc::new(VaultService::new(db.clone(), 15));
    let manager = McpManager::new(db, vault, workspace.id.to_string());
    let mut config = McpServerConfig {
        id: String::new(),
        name: "bad".to_owned(),
        transport: McpTransport::Stdio,
        command: None,
        args: Vec::new(),
        cwd: None,
        env: BTreeMap::new(),
        endpoint: None,
        enabled: true,
        status: String::new(),
        tools: Vec::new(),
        allowed_tools: Vec::new(),
        last_error: None,
    };
    assert!(manager.create(config.clone()).await.is_err());
    config.command = Some("python3".to_owned());
    config.env.insert("BAD KEY".to_owned(), "x".to_owned());
    assert!(manager.create(config).await.is_err());
}
