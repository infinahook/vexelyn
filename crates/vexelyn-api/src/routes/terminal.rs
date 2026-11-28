use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use serde::Deserialize;
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::Mutex;

use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/terminal/ws", get(upgrade))
        .route("/terminal/info", get(info))
}

#[cfg(unix)]
fn kill_process_tree(pid: u32) {
    let mut stack = vec![pid];
    let mut seen = std::collections::HashSet::new();
    while let Some(current) = stack.pop() {
        if current <= 1 || !seen.insert(current) {
            continue;
        }
        let task_dir = format!("/proc/{current}/task");
        if let Ok(tasks) = std::fs::read_dir(&task_dir) {
            for task in tasks.flatten() {
                let children = task.path().join("children");
                if let Ok(contents) = std::fs::read_to_string(children) {
                    for child in contents.split_whitespace() {
                        if let Ok(child) = child.parse::<u32>() {
                            stack.push(child);
                        }
                    }
                }
            }
        }
        unsafe {
            libc::kill(current as i32, libc::SIGKILL);
        }
    }
}

async fn info() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "transport": "websocket",
        "url": "/api/v1/terminal/ws",
        "note": "Un PTY réel est créé par connexion. Aucune commande n'est simulée."
    }))
}

#[derive(Debug, Deserialize)]
struct TerminalQuery {
    cols: Option<u16>,
    rows: Option<u16>,
}

async fn upgrade(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
    Query(query): Query<TerminalQuery>,
) -> Response {
    let cols = query.cols.unwrap_or(120).clamp(20, 400);
    let rows = query.rows.unwrap_or(30).clamp(5, 200);
    ws.max_message_size(1024 * 1024)
        .on_upgrade(move |socket| session(socket, state, cols, rows))
}

async fn session(mut socket: WebSocket, state: Arc<AppState>, cols: u16, rows: u16) {
    let pty_system = native_pty_system();
    let pair = match pty_system.openpty(PtySize {
        rows,
        cols,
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
    let child_pid = child.process_id();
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
    loop {
        tokio::select! {
            output = output_rx.recv() => {
                match output {
                    Some(bytes) => {
                        if socket.send(Message::Binary(bytes.into())).await.is_err() {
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
    #[cfg(unix)]
    if let Some(pid) = child_pid {
        // Kill descendants first (background jobs can have their own process
        // group), then the session group and the shell itself.
        kill_process_tree(pid);
        unsafe {
            libc::kill(-(pid as i32), libc::SIGHUP);
            libc::kill(-(pid as i32), libc::SIGKILL);
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}
