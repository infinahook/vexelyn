use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vexelyn_domain::events::EventEnvelope;
use vexelyn_notify::manager::{ChannelConfig, ChannelKind, NotificationManager};
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

#[tokio::test]
async fn webhook_channel_delivers_an_event() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = vec![0u8; 8192];
        let read = socket.read(&mut buffer).await.unwrap();
        let request = String::from_utf8_lossy(&buffer[..read]).to_string();
        assert!(
            request
                .to_ascii_lowercase()
                .contains("x-vexelyn-event: notification.test")
        );
        assert!(request.contains("VEXELYN"));
        let body = r#"{"ok":true}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        socket.write_all(response.as_bytes()).await.unwrap();
    });
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    let manager = NotificationManager::new(db, vault, workspace.id, true);
    let channel = manager
        .create(ChannelConfig {
            id: String::new(),
            name: "local".to_owned(),
            kind: ChannelKind::Webhook,
            url: format!("http://127.0.0.1:{port}/hook"),
            token_ref: None,
            chat_id: None,
            smtp_host: None,
            smtp_port: None,
            smtp_username: None,
            smtp_password_ref: None,
            mail_from: None,
            mail_to: None,
            starttls: false,
            retry_max_attempts: None,
            retry_base_seconds: None,
            events: vec!["*".to_owned()],
            enabled: true,
        })
        .await
        .unwrap();
    let status = manager.test(&channel.id).await.unwrap();
    assert_eq!(status, 200);
    server.await.unwrap();
}

#[tokio::test]
async fn failed_delivery_is_retried_and_succeeds() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        for attempt in 0..2 {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = vec![0u8; 8192];
            let _ = socket.read(&mut buffer).await.unwrap();
            let status = if attempt == 0 {
                "500 Internal Server Error"
            } else {
                "200 OK"
            };
            let response =
                format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            socket.write_all(response.as_bytes()).await.unwrap();
        }
    });
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    let manager =
        NotificationManager::new(db, vault, workspace.id.clone(), true).with_retry_base(0);
    let _channel = manager
        .create(ChannelConfig {
            id: String::new(),
            name: "retry".to_owned(),
            kind: ChannelKind::Webhook,
            url: format!("http://127.0.0.1:{port}/hook"),
            token_ref: None,
            chat_id: None,
            smtp_host: None,
            smtp_port: None,
            smtp_username: None,
            smtp_password_ref: None,
            mail_from: None,
            mail_to: None,
            starttls: false,
            retry_max_attempts: None,
            retry_base_seconds: None,
            events: vec!["mission.completed".to_owned()],
            enabled: true,
        })
        .await
        .unwrap();
    let event = EventEnvelope::new(
        workspace.id,
        "mission.completed",
        serde_json::json!({"mission_id": "test"}),
    );
    manager.dispatch(&event).await;
    assert_eq!(manager.process_due().await.unwrap(), 1);
    let first = manager.deliveries().await.unwrap();
    assert_eq!(first[0]["status"], "pending");
    assert_eq!(first[0]["attempts"], 1);
    let id = first[0]["id"].as_str().unwrap().to_owned();
    manager.retry_delivery(&id).await.unwrap();
    let reset = manager.deliveries().await.unwrap();
    assert_eq!(reset[0]["attempts"], 0);
    assert_eq!(manager.process_due().await.unwrap(), 1);
    let second = manager.deliveries().await.unwrap();
    assert_eq!(second[0]["status"], "sent");
    server.await.unwrap();
}

#[tokio::test]
async fn per_channel_retry_limit_is_respected() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = vec![0u8; 8192];
        let _ = socket.read(&mut buffer).await.unwrap();
        socket
            .write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
    });
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    let manager =
        NotificationManager::new(db, vault, workspace.id.clone(), true).with_retry_base(0);
    let channel = manager
        .create(ChannelConfig {
            id: String::new(),
            name: "once".to_owned(),
            kind: ChannelKind::Webhook,
            url: format!("http://127.0.0.1:{port}/hook"),
            token_ref: None,
            chat_id: None,
            smtp_host: None,
            smtp_port: None,
            smtp_username: None,
            smtp_password_ref: None,
            mail_from: None,
            mail_to: None,
            starttls: false,
            retry_max_attempts: Some(1),
            retry_base_seconds: Some(0),
            events: vec!["*".to_owned()],
            enabled: true,
        })
        .await
        .unwrap();
    let event = EventEnvelope::new(workspace.id, "mission.completed", serde_json::json!({}));
    manager.dispatch(&event).await;
    assert_eq!(manager.process_due().await.unwrap(), 1);
    let deliveries = manager.deliveries().await.unwrap();
    assert_eq!(deliveries[0]["status"], "failed");
    assert_eq!(deliveries[0]["attempts"], 1);
    assert_eq!(manager.retry_failed_deliveries().await.unwrap(), 1);
    let reset = manager.deliveries().await.unwrap();
    assert_eq!(reset[0]["status"], "pending");
    assert_eq!(reset[0]["attempts"], 0);
    let _ = channel;
    server.await.unwrap();
}

#[tokio::test]
async fn failed_delivery_can_be_archived() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = vec![0u8; 8192];
        let _ = socket.read(&mut buffer).await.unwrap();
        socket
            .write_all(b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
    });
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    let manager =
        NotificationManager::new(db, vault, workspace.id.clone(), true).with_retry_base(0);
    let _channel = manager
        .create(ChannelConfig {
            id: String::new(),
            name: "archive".to_owned(),
            kind: ChannelKind::Webhook,
            url: format!("http://127.0.0.1:{port}/hook"),
            token_ref: None,
            chat_id: None,
            smtp_host: None,
            smtp_port: None,
            smtp_username: None,
            smtp_password_ref: None,
            mail_from: None,
            mail_to: None,
            starttls: false,
            retry_max_attempts: Some(1),
            retry_base_seconds: Some(0),
            events: vec!["*".to_owned()],
            enabled: true,
        })
        .await
        .unwrap();
    let event = EventEnvelope::new(workspace.id, "mission.failed", serde_json::json!({}));
    manager.dispatch(&event).await;
    assert_eq!(manager.process_due().await.unwrap(), 1);
    assert_eq!(manager.archive_failed_deliveries().await.unwrap(), 1);
    let deliveries = manager.deliveries().await.unwrap();
    assert_eq!(deliveries[0]["status"], "archived");
    assert_eq!(manager.process_due().await.unwrap(), 0);
    server.await.unwrap();
}
