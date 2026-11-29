use std::sync::Arc;
use vexelyn_connectors::manager::{ConnectorConfig, ConnectorKind, ConnectorManager, OAuthConfig};
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

#[tokio::test]
async fn oauth_authorization_code_flow_stores_token_in_vault() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0u8; 2048];
        let _ = socket.read(&mut buffer).await;
        let body = r#"{"access_token":"local-access","refresh_token":"local-refresh","token_type":"Bearer","expires_in":3600,"scope":"read"}"#;
        let _ = socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", body.len(), body).as_bytes()).await;
    });

    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("OAuth").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    vault.initialize("test-passphrase").await.unwrap();
    vault.unlock("test-passphrase").await.unwrap();
    let manager = ConnectorManager::new(db, vault, workspace.id.to_string(), true);
    let config = ConnectorConfig {
        id: String::new(),
        name: "Local OAuth".to_owned(),
        kind: ConnectorKind::GenericHttp,
        base_url: "http://127.0.0.1:9".to_owned(),
        auth_ref: None,
        headers: Default::default(),
        auth_header: None,
        min_interval_ms: 0,
        oauth: Some(OAuthConfig {
            authorization_url: "http://127.0.0.1:9/authorize".to_owned(),
            token_url: format!("http://{address}/token"),
            client_id: "client".to_owned(),
            client_secret_ref: None,
            scopes: vec!["read".to_owned()],
            redirect_uri: "http://127.0.0.1:9/callback".to_owned(),
            revocation_url: None,
        }),
        enabled: true,
        status: "unconfigured".to_owned(),
        last_error: None,
    };
    let view = manager.create(config).await.unwrap();
    let start = manager.start_oauth(&view.id).await.unwrap();
    assert!(start.authorization_url.contains("code_challenge"));
    assert!(start.authorization_url.contains("state="));
    let completed = manager.complete_oauth(&start.state, "code").await.unwrap();
    assert_eq!(completed.status, "ready");
    assert!(completed.auth_configured);
    assert!(completed.oauth_connected);
}
