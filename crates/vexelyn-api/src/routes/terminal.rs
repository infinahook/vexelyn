use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::Mutex;

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/terminal/ws", get(upgrade))
        .route("/terminal/info", get(info))
}

async fn info() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "transport": "websocket",
        "url": "/api/v1/terminal/ws",
        "note": "Un PTY réel est créé par connexion. Aucune commande n'est simulée."
    }))
}

async fn upgrade(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> Response {
    ws.on_upgrade(move |socket| session(socket, state))
}

async fn session(mut socket: WebSocket, state: Arc<AppState>) {
    let pty_system = native_pty_system();
    let pair = match pty_system.openpty(PtySize {
        rows: 30,
        cols: 120,
        pixel_width: 0,
        pixel_height: 0,
    }) {
        Ok(pair) => pair,
        Err(error) => {
            let _ = socket
                .send(Message::Text(
                    format!("VEXELYN: cannot open PTY: {error}\r\n").into(),
                ))
                .await;
            return;
        }
    };
    let shell = state
        .config
        .computer
        .terminal_shell
        .clone()
        .or_else(|| std::env::var("SHELL").ok())
        .unwrap_or_else(|| "/bin/bash".to_owned());
    let mut command = CommandBuilder::new(&shell);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    let cwd = state
        .config
        .security
        .allowed_file_roots
        .first()
        .cloned()
        .or_else(|| std::env::var_os("HOME").map(std::path::PathBuf::from))
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    command.cwd(cwd);
    let mut child = match pair.slave.spawn_command(command) {
        Ok(child) => child,
        Err(error) => {
            let _ = socket
                .send(Message::Text(
                    format!("VEXELYN: cannot start shell: {error}\r\n").into(),
                ))
                .await;
            return;
        }
    };
    drop(pair.slave);
    let master = pair.master;
    let mut reader = match master.try_clone_reader() {
        Ok(reader) => reader,
        Err(error) => {
            let _ = socket
                .send(Message::Text(
                    format!("VEXELYN: cannot read PTY: {error}\r\n").into(),
                ))
                .await;
            return;
        }
    };
    let writer = match master.take_writer() {
        Ok(writer) => writer,
        Err(error) => {
            let _ = socket
                .send(Message::Text(
                    format!("VEXELYN: cannot write PTY: {error}\r\n").into(),
                ))
                .await;
            return;
        }
    };
    let writer = Arc::new(Mutex::new(writer));
    let (output_tx, mut output_rx) = tokio::sync::mpsc::unbounded_channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buffer = [0u8; 8192];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(size) => {
                    if output_tx.send(buffer[..size].to_vec()).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let master = Arc::new(Mutex::new(master));
    let _ = socket
        .send(Message::Text(
            format!(
                "VEXELYN terminal — PTY réel ({shell}). Les commandes s'exécutent sur cette machine sous votre compte.\r\n"
            )
            .into(),
        ))
        .await;
    loop {
        tokio::select! {
            output = output_rx.recv() => {
                match output {
                    Some(bytes) => {
                        let text = String::from_utf8_lossy(&bytes).to_string();
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    None => break,
                }
            }
            message = socket.recv() => {
                match message {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                            match value.get("type").and_then(|v| v.as_str()) {
                                Some("resize") => {
                                    let cols = value.get("cols").and_then(|v| v.as_u64()).unwrap_or(120).clamp(20, 400) as u16;
                                    let rows = value.get("rows").and_then(|v| v.as_u64()).unwrap_or(30).clamp(5, 200) as u16;
                                    if let Ok(master) = master.lock() {
                                        let _ = master.resize(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 });
                                    }
                                }
                                Some("input") => {
                                    if let Some(data) = value.get("data").and_then(|v| v.as_str()) {
                                        if let Ok(mut writer) = writer.lock() {
                                            let _ = writer.write_all(data.as_bytes());
                                            let _ = writer.flush();
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Binary(bytes))) => {
                        if let Ok(mut writer) = writer.lock() {
                            let _ = writer.write_all(&bytes);
                            let _ = writer.flush();
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}
