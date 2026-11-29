use std::collections::BTreeMap;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vexelyn_connectors::manager::{ConnectorConfig, ConnectorKind, ConnectorManager, OAuthConfig};
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

#[tokio::test]
async fn oauth_pkce_exchanges_code_and_uses_bearer_token() {
    let token_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let token_port = token_listener.local_addr().unwrap().port();
    let resource_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let resource_port = resource_listener.local_addr().unwrap().port();

    let token_server = tokio::spawn(async move {
        let (mut socket, _) = token_listener.accept().await.unwrap();
        let mut buffer = vec![0u8; 8192];
        let read = socket.read(&mut buffer).await.unwrap();
        let request = String::from_utf8_lossy(&buffer[..read]).to_string();
        assert!(request.contains("grant_type=authorization_code"));
        assert!(request.contains("code_verifier="));
        let body = r#"{"access_token":"access-123","token_type":"Bearer","expires_in":3600,"refresh_token":"refresh-1"}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        socket.write_all(response.as_bytes()).await.unwrap();
    });

    let resource_server = tokio::spawn(async move {
        let (mut socket, _) = resource_listener.accept().await.unwrap();
        let mut buffer = vec![0u8; 4096];
        let read = socket.read(&mut buffer).await.unwrap();
        let request = String::from_utf8_lossy(&buffer[..read]).to_string();
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer access-123")
        );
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
    vault.initialize("correct horse battery").await.unwrap();
    let manager = ConnectorManager::new(db, vault, workspace.id.to_string(), true);
    let oauth = OAuthConfig {
        authorization_url: format!("http://127.0.0.1:{token_port}/authorize"),
        token_url: format!("http://127.0.0.1:{token_port}/token"),
        client_id: "client".to_owned(),
        client_secret_ref: None,
        scopes: vec!["read".to_owned()],
        redirect_uri: "http://127.0.0.1:8787/api/v1/oauth/callback".to_owned(),
        revocation_url: None,
    };
    let config = ConnectorConfig {
        id: String::new(),
        name: "oauth".to_owned(),
        kind: ConnectorKind::GenericHttp,
        base_url: format!("http://127.0.0.1:{resource_port}"),
        auth_ref: None,
        headers: BTreeMap::new(),
        auth_header: None,
        min_interval_ms: 0,
        oauth: Some(oauth),
        enabled: true,
        status: String::new(),
        last_error: None,
    };
    let created = manager.create(config).await.unwrap();
    assert!(created.oauth_configured);
    let start = manager.start_oauth(&created.id).await.unwrap();
    assert!(
        start
            .authorization_url
            .contains("code_challenge_method=S256")
    );
    assert!(start.authorization_url.contains("state="));
    let view = manager
        .complete_oauth(&start.state, "code-1")
        .await
        .unwrap();
    assert!(view.oauth_connected);
    assert!(view.auth_configured);
    let response = manager
        .request(
            &created.id,
            "GET",
            "/data",
            BTreeMap::new(),
            BTreeMap::new(),
            None,
        )
        .await
        .unwrap();
    assert_eq!(response.status, 200);
    token_server.await.unwrap();
    resource_server.await.unwrap();
}
