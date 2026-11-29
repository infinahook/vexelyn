use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vexelyn_connectors::manager::{ConnectorConfig, ConnectorKind, ConnectorManager};
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

#[tokio::test]
async fn requests_a_local_connector_only_when_private_http_is_allowed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0u8; 4096];
        let read = socket.read(&mut buffer).await.unwrap();
        let request = String::from_utf8_lossy(&buffer[..read]).to_string();
        assert!(request.starts_with("GET /hello?x=1 "));
        let body = r#"{"ok":true}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        socket.write_all(response.as_bytes()).await.unwrap();
    });

    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    let manager = ConnectorManager::new(db, vault, workspace.id.to_string(), true);
    let config = ConnectorConfig {
        id: String::new(),
        name: "local".to_owned(),
        kind: ConnectorKind::GenericHttp,
        base_url: format!("http://127.0.0.1:{port}"),
        auth_ref: None,
        headers: BTreeMap::new(),
        auth_header: None,
        min_interval_ms: 0,
        oauth: None,
        enabled: true,
        status: String::new(),
        last_error: None,
    };
    let created = manager.create(config).await.unwrap();
    let result = manager
        .request(
            &created.id,
            "GET",
            "/hello",
            BTreeMap::from([("x".to_owned(), "1".to_owned())]),
            BTreeMap::new(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(result.status, 200);
    assert!(result.body.contains("\"ok\":true"));
    server.await.unwrap();
}

#[tokio::test]
async fn private_targets_are_blocked_by_default() {
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    let manager = ConnectorManager::new(db, vault, workspace.id.to_string(), false);
    let config = ConnectorConfig {
        id: String::new(),
        name: "private".to_owned(),
        kind: ConnectorKind::GenericHttp,
        base_url: "http://127.0.0.1:9".to_owned(),
        auth_ref: None,
        headers: BTreeMap::new(),
        auth_header: None,
        min_interval_ms: 0,
        oauth: None,
        enabled: true,
        status: String::new(),
        last_error: None,
    };
    let created = manager.create(config).await.unwrap();
    let error = manager
        .request(
            &created.id,
            "GET",
            "/",
            BTreeMap::new(),
            BTreeMap::new(),
            None,
        )
        .await
        .unwrap_err();
    assert!(error.to_string().contains("private") || error.to_string().contains("forbidden"));
}
