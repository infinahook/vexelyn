use std::sync::Arc;
use syntara_notify::manager::{ChannelConfig, ChannelKind, NotificationManager};
use syntara_store::Database;
use syntara_trust::VaultService;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

#[tokio::test]
async fn email_channel_delivers_through_smtp() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        socket.write_all(b"220 local ESMTP\r\n").await.unwrap();
        let (reader, mut writer) = socket.split();
        let mut reader = BufReader::new(reader);
        let mut in_data = false;
        let mut body = String::new();
        let mut line = String::new();
        loop {
            line.clear();
            let read = reader.read_line(&mut line).await.unwrap();
            if read == 0 {
                break;
            }
            if in_data {
                if line.trim_end() == "." {
                    writer.write_all(b"250 queued\r\n").await.unwrap();
                    in_data = false;
                    continue;
                }
                body.push_str(&line);
                continue;
            }
            let upper = line.to_ascii_uppercase();
            if upper.starts_with("EHLO") || upper.starts_with("HELO") {
                writer.write_all(b"250-local\r\n250 OK\r\n").await.unwrap();
            } else if upper.starts_with("MAIL FROM") || upper.starts_with("RCPT TO") {
                writer.write_all(b"250 OK\r\n").await.unwrap();
            } else if upper.starts_with("DATA") {
                in_data = true;
                writer.write_all(b"354 end with .\r\n").await.unwrap();
            } else if upper.starts_with("QUIT") {
                writer.write_all(b"221 bye\r\n").await.unwrap();
                break;
            } else {
                writer.write_all(b"250 OK\r\n").await.unwrap();
            }
        }
        assert!(body.contains("VEXELYN"));
        assert!(body.contains("notification.test"));
    });

    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    let manager = NotificationManager::new(db, vault, workspace.id, true);
    let channel = manager
        .create(ChannelConfig {
            id: String::new(),
            name: "mail".to_owned(),
            kind: ChannelKind::Email,
            url: String::new(),
            token_ref: None,
            chat_id: None,
            smtp_host: Some("127.0.0.1".to_owned()),
            smtp_port: Some(port),
            smtp_username: None,
            smtp_password_ref: None,
            mail_from: Some("syntara@example.test".to_owned()),
            mail_to: Some("user@example.test".to_owned()),
            starttls: false,
            retry_max_attempts: None,
            retry_base_seconds: None,
            events: vec!["*".to_owned()],
            enabled: true,
        })
        .await
        .unwrap();
    let status = manager.test(&channel.id).await.unwrap();
    assert_eq!(status, 250);
    server.await.unwrap();
}
