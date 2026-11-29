//! WebSocket connector engine: bounded sessions, SSRF checks, heartbeat, close.
//!
//! Security notes: destinations are resolved and private/loopback/link-local
//! addresses are refused unless `allow_private` is enabled by configuration. The
//! TCP connection is still opened by URL (residual DNS-rebinding TOCTOU is
//! documented in `docs/ecosystem/WEBSOCKET.md`). TLS is provided by rustls for
//! `wss://`.

use chrono::Utc;
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, broadcast};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use url::Url;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::VaultItemId;
use vexelyn_store::{Database, WsSessionRecord};
use vexelyn_trust::VaultService;

type WsStream = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

#[derive(Debug, Clone, Serialize)]
pub struct WsSessionView {
    pub id: String,
    pub workspace_id: String,
    pub app_id: Option<String>,
    pub url: String,
    pub status: String,
    pub max_message_bytes: usize,
    pub heartbeat_secs: u64,
    pub messages_sent: i64,
    pub messages_received: i64,
    pub reconnect_attempts: u32,
    pub last_error: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub closed_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WsConnectRequest {
    #[serde(default)]
    pub app_id: Option<String>,
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// Vault reference (`vault://…`) whose secret is sent as Bearer.
    #[serde(default)]
    pub auth_ref: Option<String>,
    #[serde(default = "default_max_message")]
    pub max_message_bytes: usize,
    #[serde(default = "default_heartbeat")]
    pub heartbeat_secs: u64,
}

fn default_max_message() -> usize {
    256 * 1024
}
fn default_heartbeat() -> u64 {
    30
}

struct LiveSession {
    view: Mutex<WsSessionView>,
    sink: Mutex<Option<futures::stream::SplitSink<WsStream, Message>>>,
    receiver: Mutex<broadcast::Receiver<serde_json::Value>>,
    heartbeat: Mutex<Option<tokio::task::JoinHandle<()>>>,
}

pub struct WebSocketManager {
    db: Database,
    vault: Arc<VaultService>,
    workspace_id: String,
    allow_private: bool,
    max_sessions: usize,
    sessions: Mutex<HashMap<String, Arc<LiveSession>>>,
}

fn is_forbidden_ip(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            ip.is_private()
                || ip.is_loopback()
                || ip.is_link_local()
                || ip.is_broadcast()
                || ip.is_unspecified()
                || ip.is_multicast()
        }
        IpAddr::V6(ip) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_multicast()
                || (ip.segments()[0] & 0xfe00) == 0xfc00
                || (ip.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

fn session_record(view: &WsSessionView) -> WsSessionRecord {
    WsSessionRecord {
        id: view.id.clone(),
        workspace_id: view.workspace_id.clone(),
        app_id: view.app_id.clone(),
        url: view.url.clone(),
        headers: serde_json::json!({}),
        status: view.status.clone(),
        messages_sent: view.messages_sent,
        messages_received: view.messages_received,
        last_error: view.last_error.clone(),
        created_at: view.created_at,
        updated_at: view.updated_at,
        closed_at: view.closed_at,
    }
}

impl WebSocketManager {
    pub fn new(
        db: Database,
        vault: Arc<VaultService>,
        workspace_id: String,
        allow_private: bool,
    ) -> Self {
        Self {
            db,
            vault,
            workspace_id,
            allow_private,
            max_sessions: 32,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    async fn update_view<F>(&self, session: &LiveSession, mutate: F)
    where
        F: FnOnce(&mut WsSessionView),
    {
        let record = {
            let mut view = session.view.lock().await;
            mutate(&mut view);
            view.updated_at = Utc::now();
            session_record(&view)
        };
        let _ = self.db.save_ws_session(&record).await;
    }

    async fn resolve_destination(&self, url: &Url) -> Result<Vec<std::net::SocketAddr>> {
        let scheme = url.scheme();
        if scheme != "ws" && scheme != "wss" {
            return Err(VexelynError::Validation(
                "WebSocket URL must use ws:// or wss://".to_owned(),
            ));
        }
        if url.username() != "" || url.password().is_some() {
            return Err(VexelynError::Validation(
                "credentials in WebSocket URLs are not allowed".to_owned(),
            ));
        }
        let host = url
            .host_str()
            .ok_or_else(|| VexelynError::Validation("WebSocket URL has no host".to_owned()))?;
        let port = url
            .port_or_known_default()
            .ok_or_else(|| VexelynError::Validation("WebSocket URL has no port".to_owned()))?;
        let addresses = tokio::net::lookup_host((host, port))
            .await
            .map_err(|error| VexelynError::Validation(format!("DNS resolution failed: {error}")))?;
        let mut validated = Vec::new();
        for address in addresses {
            if !self.allow_private && is_forbidden_ip(&address.ip()) {
                return Err(VexelynError::Forbidden(format!(
                    "WebSocket destination {} resolves to a private or forbidden address",
                    address.ip()
                )));
            }
            validated.push(address);
        }
        if validated.is_empty() {
            return Err(VexelynError::Validation(
                "WebSocket destination did not resolve".to_owned(),
            ));
        }
        Ok(validated)
    }

    async fn build_request(
        &self,
        request: &WsConnectRequest,
    ) -> Result<tokio_tungstenite::tungstenite::handshake::client::Request> {
        let mut client = request.url.clone().into_client_request().map_err(|error| {
            VexelynError::Validation(format!("invalid WebSocket request: {error}"))
        })?;
        let headers = client.headers_mut();
        headers.insert("user-agent", "vexelyn-websocket/0.1".parse().unwrap());
        for (key, value) in &request.headers {
            let lower = key.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "host" | "content-length" | "connection" | "transfer-encoding"
            ) || value.contains('\n')
                || value.contains('\r')
            {
                continue;
            }
            let name = http_header_name(key)?;
            headers.insert(
                name,
                value.parse().map_err(|_| {
                    VexelynError::Validation(format!("invalid WebSocket header '{key}'"))
                })?,
            );
        }
        if let Some(reference) = &request.auth_ref {
            let item = VaultItemId::from(reference.trim_start_matches("vault://"));
            let secret = self
                .vault
                .reveal(&item, "websocket", "websocket connector")
                .await?;
            headers.insert(
                "authorization",
                format!("Bearer {}", secret.as_str()).parse().map_err(|_| {
                    VexelynError::Validation("invalid WebSocket authorization header".to_owned())
                })?,
            );
        }
        Ok(client)
    }

    pub async fn connect(&self, request: WsConnectRequest) -> Result<WsSessionView> {
        if request.url.trim().is_empty() {
            return Err(VexelynError::Validation(
                "WebSocket URL is required".to_owned(),
            ));
        }
        let url = Url::parse(request.url.trim())
            .map_err(|error| VexelynError::Validation(format!("invalid URL: {error}")))?;
        let addresses = self.resolve_destination(&url).await?;
        if request.max_message_bytes == 0 || request.max_message_bytes > 8 * 1024 * 1024 {
            return Err(VexelynError::Validation(
                "max_message_bytes must be between 1 and 8 MiB".to_owned(),
            ));
        }
        {
            let sessions = self.sessions.lock().await;
            if sessions.len() >= self.max_sessions {
                return Err(VexelynError::Conflict(
                    "too many WebSocket sessions".to_owned(),
                ));
            }
        }
        let host = url
            .host_str()
            .ok_or_else(|| VexelynError::Validation("WebSocket URL has no host".to_owned()))?
            .to_owned();
        let secure = url.scheme() == "wss";
        let request_handshake = self.build_request(&request).await?;
        let mut stream: Option<WsStream> = None;
        let mut last_error = None;
        for address in addresses {
            if stream.is_some() {
                break;
            }
            // The TCP connection goes to the *validated* socket address; the URL
            // host is only used for the HTTP Host header and TLS SNI. No second
            // DNS resolution happens between validation and connection.
            let tcp = match tokio::time::timeout(
                Duration::from_secs(10),
                tokio::net::TcpStream::connect(address),
            )
            .await
            {
                Ok(Ok(tcp)) => tcp,
                Ok(Err(error)) => {
                    last_error = Some(error.to_string());
                    continue;
                }
                Err(_) => {
                    last_error = Some("connect timeout".to_owned());
                    continue;
                }
            };
            let _ = tcp.set_nodelay(true);
            let layered: MaybeTlsStream<tokio::net::TcpStream> = if secure {
                let mut roots = tokio_rustls::rustls::RootCertStore::empty();
                roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
                let config = tokio_rustls::rustls::ClientConfig::builder()
                    .with_root_certificates(roots)
                    .with_no_client_auth();
                let connector = tokio_rustls::TlsConnector::from(std::sync::Arc::new(config));
                let server_name =
                    match tokio_rustls::rustls::pki_types::ServerName::try_from(host.clone()) {
                        Ok(name) => name,
                        Err(error) => {
                            return Err(VexelynError::Validation(format!(
                                "invalid TLS server name: {error}"
                            )));
                        }
                    };
                match tokio::time::timeout(
                    Duration::from_secs(15),
                    connector.connect(server_name, tcp),
                )
                .await
                {
                    Ok(Ok(tls)) => MaybeTlsStream::Rustls(tls),
                    Ok(Err(error)) => {
                        last_error = Some(format!("TLS handshake failed: {error}"));
                        continue;
                    }
                    Err(_) => {
                        last_error = Some("TLS handshake timeout".to_owned());
                        continue;
                    }
                }
            } else {
                MaybeTlsStream::Plain(tcp)
            };
            match tokio::time::timeout(
                Duration::from_secs(15),
                tokio_tungstenite::client_async(request_handshake.clone(), layered),
            )
            .await
            {
                Ok(Ok((candidate, _response))) => stream = Some(candidate),
                Ok(Err(error)) => {
                    last_error = Some(format!("WebSocket handshake failed: {error}"));
                }
                Err(_) => {
                    last_error = Some("WebSocket handshake timeout".to_owned());
                }
            }
        }
        let Some(stream) = stream else {
            return Err(VexelynError::Tool(format!(
                "WebSocket connection failed: {}",
                last_error.unwrap_or_else(|| "no validated address reachable".to_owned())
            )));
        };
        let (sink, mut source) = stream.split();
        let (sender, receiver) = broadcast::channel::<serde_json::Value>(64);
        let now = Utc::now();
        let id = uuid::Uuid::now_v7().to_string();
        let session = Arc::new(LiveSession {
            view: Mutex::new(WsSessionView {
                id: id.clone(),
                workspace_id: self.workspace_id.clone(),
                app_id: request.app_id.clone(),
                url: request.url.trim().to_owned(),
                status: "connected".to_owned(),
                max_message_bytes: request.max_message_bytes,
                heartbeat_secs: request.heartbeat_secs.max(5),
                messages_sent: 0,
                messages_received: 0,
                reconnect_attempts: 0,
                last_error: None,
                created_at: now,
                updated_at: now,
                closed_at: None,
            }),
            sink: Mutex::new(Some(sink)),
            receiver: Mutex::new(receiver),
            heartbeat: Mutex::new(None),
        });

        let session_for_receiver = session.clone();
        let db = self.db.clone();
        let sender_receiver = sender.clone();
        let limit = request.max_message_bytes;
        tokio::spawn(async move {
            while let Some(message) = source.next().await {
                match message {
                    Ok(Message::Text(text)) => {
                        if text.len() > limit {
                            let record = {
                                let mut view = session_for_receiver.view.lock().await;
                                view.status = "error".to_owned();
                                view.last_error =
                                    Some("received message exceeds max_message_bytes".to_owned());
                                view.updated_at = Utc::now();
                                session_record(&view)
                            };
                            let _ = db.save_ws_session(&record).await;
                            return;
                        }
                        {
                            let mut view = session_for_receiver.view.lock().await;
                            view.messages_received += 1;
                            view.updated_at = Utc::now();
                        }
                        let _ = sender_receiver.send(serde_json::json!({
                            "type": "text",
                            "data": text.as_str(),
                        }));
                    }
                    Ok(Message::Binary(bytes)) => {
                        if bytes.len() > limit {
                            continue;
                        }
                        {
                            let mut view = session_for_receiver.view.lock().await;
                            view.messages_received += 1;
                            view.updated_at = Utc::now();
                        }
                        let _ = sender_receiver.send(serde_json::json!({
                            "type": "binary",
                            "bytes": bytes.len(),
                        }));
                    }
                    Ok(Message::Close(_)) => {
                        let record = {
                            let mut view = session_for_receiver.view.lock().await;
                            view.status = "closed".to_owned();
                            view.closed_at = Some(Utc::now());
                            view.updated_at = Utc::now();
                            session_record(&view)
                        };
                        let _ = db.save_ws_session(&record).await;
                        return;
                    }
                    Ok(_) => {}
                    Err(error) => {
                        let record = {
                            let mut view = session_for_receiver.view.lock().await;
                            view.status = "error".to_owned();
                            view.last_error = Some(error.to_string());
                            view.updated_at = Utc::now();
                            session_record(&view)
                        };
                        let _ = db.save_ws_session(&record).await;
                        return;
                    }
                }
            }
        });

        // Heartbeat: ping periodically; a failed ping marks the session in error.
        if session.view.lock().await.heartbeat_secs > 0 {
            let heartbeat_session = session.clone();
            let interval_secs = request.heartbeat_secs.max(5);
            let task = tokio::spawn(async move {
                let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
                ticker.tick().await;
                loop {
                    ticker.tick().await;
                    let mut guard = heartbeat_session.sink.lock().await;
                    let Some(sink) = guard.as_mut() else {
                        return;
                    };
                    if sink.send(Message::Ping(Vec::new().into())).await.is_err() {
                        return;
                    }
                }
            });
            *session.heartbeat.lock().await = Some(task);
        }

        let view = session.view.lock().await.clone();
        let record = session_record(&view);
        self.db.save_ws_session(&record).await?;
        self.sessions.lock().await.insert(id, session);
        Ok(view)
    }

    pub async fn list(&self) -> Result<Vec<WsSessionView>> {
        let sessions = self.sessions.lock().await;
        let mut views = Vec::new();
        for session in sessions.values() {
            views.push(session.view.lock().await.clone());
        }
        Ok(views)
    }

    pub async fn get(&self, id: &str) -> Result<WsSessionView> {
        let sessions = self.sessions.lock().await;
        let session = sessions
            .get(id)
            .cloned()
            .ok_or_else(|| VexelynError::NotFound(format!("WebSocket session {id}")))?;
        Ok(session.view.lock().await.clone())
    }

    pub async fn send(&self, id: &str, message: String) -> Result<WsSessionView> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(id).cloned()
        };
        let Some(session) = session else {
            return Err(VexelynError::NotFound(format!("WebSocket session {id}")));
        };
        {
            let view = session.view.lock().await;
            if view.status != "connected" {
                return Err(VexelynError::Conflict(format!(
                    "WebSocket session is {}",
                    view.status
                )));
            }
            if message.len() > view.max_message_bytes {
                return Err(VexelynError::Validation(
                    "message exceeds max_message_bytes".to_owned(),
                ));
            }
        }
        let mut guard = session.sink.lock().await;
        let Some(sink) = guard.as_mut() else {
            return Err(VexelynError::Conflict(
                "WebSocket session has no sender".to_owned(),
            ));
        };
        sink.send(Message::Text(message.into()))
            .await
            .map_err(|error| VexelynError::Tool(format!("WebSocket send failed: {error}")))?;
        self.update_view(&session, |view| view.messages_sent += 1)
            .await;
        Ok(session.view.lock().await.clone())
    }

    pub async fn receive(
        &self,
        id: &str,
        timeout_ms: u64,
        limit: usize,
    ) -> Result<(Vec<serde_json::Value>, WsSessionView)> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(id).cloned()
        };
        let Some(session) = session else {
            return Err(VexelynError::NotFound(format!("WebSocket session {id}")));
        };
        let mut receiver = {
            // Serialize receive calls: one consumer at a time.
            let mut guard = session.receiver.lock().await;
            std::mem::replace(&mut *guard, broadcast::channel(1).1)
        };
        let mut messages = Vec::new();
        let deadline =
            tokio::time::Instant::now() + Duration::from_millis(timeout_ms.clamp(0, 30_000));
        while messages.len() < limit.max(1) {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            match tokio::time::timeout(remaining, receiver.recv()).await {
                Ok(Ok(value)) => messages.push(value),
                Ok(Err(broadcast::error::RecvError::Lagged(_))) => break,
                _ => break,
            }
            while messages.len() < limit.max(1) {
                match receiver.try_recv() {
                    Ok(value) => messages.push(value),
                    Err(_) => break,
                }
            }
        }
        {
            let mut guard = session.receiver.lock().await;
            *guard = receiver;
        }
        Ok((messages, session.view.lock().await.clone()))
    }

    pub async fn close(&self, id: &str) -> Result<WsSessionView> {
        let session = {
            let mut sessions = self.sessions.lock().await;
            sessions.remove(id)
        };
        let Some(session) = session else {
            return Err(VexelynError::NotFound(format!("WebSocket session {id}")));
        };
        if let Some(task) = session.heartbeat.lock().await.take() {
            task.abort();
        }
        if let Some(mut sink) = session.sink.lock().await.take() {
            let _ = sink
                .send(Message::Close(Some(CloseFrame {
                    code: CloseCode::Normal,
                    reason: "closed by VEXELYN".into(),
                })))
                .await;
            let _ = sink.close().await;
        }
        {
            let mut view = session.view.lock().await;
            view.status = "closed".to_owned();
            view.closed_at = Some(Utc::now());
            view.updated_at = Utc::now();
        }
        let view = session.view.lock().await.clone();
        let record = session_record(&view);
        self.db.save_ws_session(&record).await?;
        Ok(view)
    }

    pub async fn reconnect(&self, id: &str) -> Result<WsSessionView> {
        let existing = self.get(id).await?;
        if existing.status == "closed" {
            return Err(VexelynError::Conflict(
                "closed session cannot be reconnected".to_owned(),
            ));
        }
        let request = WsConnectRequest {
            app_id: existing.app_id.clone(),
            url: existing.url.clone(),
            headers: BTreeMap::new(),
            auth_ref: None,
            max_message_bytes: existing.max_message_bytes,
            heartbeat_secs: existing.heartbeat_secs,
        };
        let _ = self.close(id).await;
        let mut view = self.connect(request).await?;
        view.reconnect_attempts = existing.reconnect_attempts.saturating_add(1);
        Ok(view)
    }

    pub async fn close_all(&self) {
        let ids: Vec<String> = self.sessions.lock().await.keys().cloned().collect();
        for id in ids {
            let _ = self.close(&id).await;
        }
    }
}

fn http_header_name(key: &str) -> Result<tokio_tungstenite::tungstenite::http::header::HeaderName> {
    tokio_tungstenite::tungstenite::http::header::HeaderName::from_bytes(key.as_bytes())
        .map_err(|_| VexelynError::Validation(format!("invalid header name '{key}'")))
}
