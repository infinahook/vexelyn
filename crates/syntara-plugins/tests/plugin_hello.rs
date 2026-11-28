use std::path::PathBuf;
use syntara_plugins::manager::PluginManager;
use syntara_store::Database;

#[tokio::test]
async fn install_enable_start_and_call_example_plugin() {
    if std::process::Command::new("bwrap")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| !status.success())
        .unwrap_or(true)
    {
        return;
    }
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
    unsafe { std::env::set_var("SYNTARA_TEST_SECRET", "must-not-leak") };
    let plugin = manager.start(&plugin.id).await.unwrap();
    assert_eq!(plugin.status, "running");
    let env = manager
        .call(&plugin.id, "env", serde_json::json!({}))
        .await
        .unwrap();
    assert_eq!(env["content"][0]["text"], "absent");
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
    unsafe { std::env::remove_var("SYNTARA_TEST_SECRET") };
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

#[tokio::test]
async fn sandbox_blocks_network_by_default() {
    if std::process::Command::new("bwrap")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| !status.success())
        .unwrap_or(true)
        || std::process::Command::new("python3")
            .arg("--version")
            .output()
            .map(|output| !output.status.success())
            .unwrap_or(true)
    {
        return;
    }
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let _ = stream;
        }
    });
    let source = std::env::temp_dir().join(format!("syntara-net-src-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(
        source.join("plugin.json"),
        format!(
            r#"{{"name":"netprobe","version":"0.1.0","entrypoint":"server.py","args":["{port}"],"permissions":[]}}"#
        ),
    )
    .unwrap();
    let script = source.join("server.py");
    std::fs::write(
        &script,
        r#"#!/usr/bin/env python3
import json, socket, sys
TOOLS=[{"name":"probe","description":"Probe localhost","inputSchema":{"type":"object","properties":{}}}]
def send(v):
    sys.stdout.write(json.dumps(v)+"\n"); sys.stdout.flush()
for line in sys.stdin:
    m=json.loads(line); i=m.get("id")
    if i is None: continue
    if m.get("method")=="initialize":
        send({"jsonrpc":"2.0","id":i,"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"netprobe","version":"0.1.0"}}})
    elif m.get("method")=="tools/list":
        send({"jsonrpc":"2.0","id":i,"result":{"tools":TOOLS}})
    elif m.get("method")=="tools/call":
        try:
            socket.create_connection(("127.0.0.1", int(sys.argv[1])), timeout=0.4).close()
            text="network-reachable"
        except Exception:
            text="network-blocked"
        send({"jsonrpc":"2.0","id":i,"result":{"content":[{"type":"text","text":text}]}})
"#,
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let data_dir = std::env::temp_dir().join(format!("syntara-net-data-{}", uuid::Uuid::now_v7()));
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());
    let plugin = manager.install(&source).await.unwrap();
    manager.enable(&plugin.id).await.unwrap();
    let plugin = manager.start(&plugin.id).await.unwrap();
    let result = manager
        .call(&plugin.id, "probe", serde_json::json!({}))
        .await
        .unwrap();
    assert_eq!(result["content"][0]["text"], "network-blocked");
    manager.uninstall(&plugin.id).await.unwrap();
    let _ = std::fs::remove_dir_all(source);
    let _ = std::fs::remove_dir_all(data_dir);
}
