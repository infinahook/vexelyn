//! Local WebSocket engine test: connect, send/receive, limits, SSRF refusal.

use futures::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio_tungstenite::tungstenite::Message;
use vexelyn_connectors::websocket::{WebSocketManager, WsConnectRequest};
use vexelyn_store::Database;
use vexelyn_trust::VaultService;

#[allow(clippy::result_large_err)]
async fn header_echo_server() -> (std::net::SocketAddr, tokio::sync::mpsc::Receiver<String>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, receiver) = tokio::sync::mpsc::channel(4);
    tokio::spawn(async move {
        let Ok((stream, _)) = listener.accept().await else {
            return;
        };
        let callback =
            |request: &tokio_tungstenite::tungstenite::handshake::server::Request,
             response: tokio_tungstenite::tungstenite::handshake::server::Response| {
                let host = request
                    .headers()
                    .get("host")
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or_default()
                    .to_owned();
                let _ = sender.try_send(host);
                Ok(response)
            };
        let Ok(mut socket) = tokio_tungstenite::accept_hdr_async(stream, callback).await else {
            return;
        };
        while let Some(Ok(message)) = socket.next().await {
            if let Message::Text(text) = message {
                let _ = socket.send(Message::Text(text)).await;
            }
        }
    });
    (address, receiver)
}

async fn echo_server() -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
                    return;
                };
                while let Some(Ok(message)) = socket.next().await {
                    if let Message::Text(text) = message {
                        let _ = socket.send(Message::Text(text)).await;
                    }
                }
            });
        }
    });
    address
}

async fn new_manager(allow_private: bool) -> (WebSocketManager, Database) {
    let db = Database::connect_memory().await.unwrap();
    let vault = Arc::new(VaultService::new(db.clone(), 15));
    (
        WebSocketManager::new(db.clone(), vault, "ws-test".to_owned(), allow_private),
        db,
    )
}

#[tokio::test]
async fn connect_send_receive_limits_close_and_ssrf() {
    let address = echo_server().await;
    let url = format!("ws://{address}");
    let (manager, db) = new_manager(true).await;
    let view = manager
        .connect(WsConnectRequest {
            app_id: Some("app-1".to_owned()),
            url: url.clone(),
            headers: Default::default(),
            auth_ref: None,
            max_message_bytes: 1024,
            heartbeat_secs: 30,
        })
        .await
        .unwrap();
    assert_eq!(view.status, "connected");
    assert_eq!(view.app_id.as_deref(), Some("app-1"));

    manager.send(&view.id, "hello".to_owned()).await.unwrap();
    let (messages, view) = manager.receive(&view.id, 2000, 10).await.unwrap();
    assert!(
        messages.iter().any(|message| message["data"] == "hello"),
        "{messages:?}"
    );
    assert_eq!(view.messages_sent, 1);
    assert_eq!(view.messages_received, 1);

    let too_big = "x".repeat(2048);
    let error = manager.send(&view.id, too_big).await.unwrap_err();
    assert!(error.to_string().contains("max_message_bytes"), "{error}");

    let persisted = db.get_ws_session(&view.id).await.unwrap();
    assert_eq!(persisted.status, "connected");
    assert_eq!(persisted.messages_sent, 1);

    let closed = manager.close(&view.id).await.unwrap();
    assert_eq!(closed.status, "closed");
    assert!(closed.closed_at.is_some());
    let persisted = db.get_ws_session(&view.id).await.unwrap();
    assert_eq!(persisted.status, "closed");
    assert!(manager.get(&view.id).await.is_err());

    // Private destinations are refused when the configuration forbids them.
    let (strict, _) = new_manager(false).await;
    let error = strict
        .connect(WsConnectRequest {
            app_id: None,
            url,
            headers: Default::default(),
            auth_ref: None,
            max_message_bytes: 1024,
            heartbeat_secs: 30,
        })
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("private or forbidden"),
        "{error}"
    );
}

#[tokio::test]
async fn connection_is_pinned_to_validated_address_and_keeps_the_host_header() {
    let (address, mut hosts) = header_echo_server().await;
    let (manager, _) = new_manager(true).await;
    let view = manager
        .connect(WsConnectRequest {
            app_id: None,
            // localhost resolves to several addresses; the engine must connect to
            // a validated address while keeping the original Host header.
            url: format!("ws://localhost:{}", address.port()),
            headers: Default::default(),
            auth_ref: None,
            max_message_bytes: 1024,
            heartbeat_secs: 30,
        })
        .await
        .unwrap();
    assert_eq!(view.status, "connected");
    let host = tokio::time::timeout(std::time::Duration::from_secs(2), hosts.recv())
        .await
        .expect("host header captured")
        .unwrap_or_default();
    assert!(
        host.starts_with("localhost:"),
        "Host header must preserve the requested host: {host}"
    );
    manager.send(&view.id, "pinned".to_owned()).await.unwrap();
    let (messages, _) = manager.receive(&view.id, 2000, 5).await.unwrap();
    assert!(messages.iter().any(|message| message["data"] == "pinned"));
    manager.close(&view.id).await.unwrap();
}

#[tokio::test]
async fn reconnect_revalidates_and_replaces_the_session() {
    let address = echo_server().await;
    let (manager, _) = new_manager(true).await;
    let view = manager
        .connect(WsConnectRequest {
            app_id: None,
            url: format!("ws://{address}"),
            headers: Default::default(),
            auth_ref: None,
            max_message_bytes: 1024,
            heartbeat_secs: 30,
        })
        .await
        .unwrap();
    let reconnected = manager.reconnect(&view.id).await.unwrap();
    assert_eq!(reconnected.status, "connected");
    assert_ne!(reconnected.id, view.id);
    assert_eq!(reconnected.reconnect_attempts, 1);
    manager.close(&reconnected.id).await.unwrap();
}
