use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

use crate::state::AppState;
use crate::terminal::{TerminalError, TerminalEvent};
use chrono::Utc;
use vexelyn_domain::ids::WorkflowId;
use vexelyn_domain::workflow::{
    NodeKind, Position, Workflow, WorkflowEdge, WorkflowNode, WorkflowStatus,
};
use vexelyn_store::TerminalSessionFile;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/terminal/info", get(info))
        .route(
            "/terminal/sessions",
            get(list_sessions).post(create_session),
        )
        .route(
            "/terminal/sessions/{id}",
            patch(rename_session).delete(close_session),
        )
        .route("/terminal/sessions/{id}/replay", get(replay))
        .route("/terminal/history", get(history))
        .route(
            "/terminal/history/{id}",
            axum::routing::delete(delete_history),
        )
        .route("/terminal/history/commands", get(search_commands))
        .route("/terminal/workflows", post(create_workflow))
        .route("/terminal/ws", get(upgrade))
}

#[derive(Debug, Deserialize)]
struct WorkflowStep {
    command: String,
    cwd: Option<String>,
}

#[derive(Debug, Deserialize)]
struct WorkflowFromSteps {
    name: String,
    description: Option<String>,
    steps: Vec<WorkflowStep>,
}

fn workflow_error(status: StatusCode, message: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": message.into() }))).into_response()
}

/// Turn a sequence of typed commands into a draft workflow whose steps run
/// through `shell.exec` (policy-checked, approval-gated, audited). Shell
/// metacharacters are refused: composition belongs in explicit steps.
async fn create_workflow(
    State(state): State<Arc<AppState>>,
    Json(request): Json<WorkflowFromSteps>,
) -> Response {
    let name = request.name.trim();
    if name.is_empty() || name.len() > 120 {
        return workflow_error(
            StatusCode::BAD_REQUEST,
            "workflow name must be 1..120 characters",
        );
    }
    if request.steps.is_empty() || request.steps.len() > 20 {
        return workflow_error(StatusCode::BAD_REQUEST, "a workflow needs 1..20 steps");
    }
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let trigger_id = uuid::Uuid::now_v7().to_string();
    nodes.push(WorkflowNode {
        id: trigger_id.clone(),
        kind: NodeKind::ManualTrigger,
        name: "Déclenchement manuel".to_owned(),
        config: serde_json::json!({}),
        position: Position { x: 40.0, y: 120.0 },
        disabled: false,
        retries: 1,
        timeout_seconds: 300,
    });
    let mut previous = trigger_id;
    for (index, step) in request.steps.iter().enumerate() {
        let command = step.command.trim();
        if command.is_empty() {
            return workflow_error(StatusCode::BAD_REQUEST, "empty command in workflow steps");
        }
        if command
            .chars()
            .any(|c| matches!(c, '|' | '&' | ';' | '<' | '>' | '`' | '\n' | '\r'))
            || command.contains("$(")
        {
            return workflow_error(
                StatusCode::BAD_REQUEST,
                format!("step {index}: shell operators are not allowed, split it into steps"),
            );
        }
        let words = crate::terminal_ai::shell_words(command);
        let Some(program) = words.first() else {
            return workflow_error(StatusCode::BAD_REQUEST, "empty program");
        };
        if program.contains('/') && !std::path::Path::new(program).is_absolute() {
            return workflow_error(
                StatusCode::BAD_REQUEST,
                format!("step {index}: program path must be absolute"),
            );
        }
        let args = words[1..].to_vec();
        let node_id = uuid::Uuid::now_v7().to_string();
        let mut config = serde_json::json!({ "program": program, "args": args });
        if let Some(cwd) = step.cwd.as_deref().filter(|value| !value.trim().is_empty()) {
            config["cwd"] = serde_json::json!(cwd);
        }
        nodes.push(WorkflowNode {
            id: node_id.clone(),
            kind: NodeKind::ShellCommand,
            name: command.chars().take(80).collect(),
            config,
            position: Position {
                x: 260.0 + (index as f64) * 220.0,
                y: 120.0,
            },
            disabled: false,
            retries: 1,
            timeout_seconds: 300,
        });
        edges.push(WorkflowEdge {
            id: uuid::Uuid::now_v7().to_string(),
            source: previous.clone(),
            source_port: "out".to_owned(),
            target: node_id.clone(),
            target_port: "in".to_owned(),
            condition: None,
        });
        previous = node_id;
    }
    let now = Utc::now();
    let workflow = Workflow {
        id: WorkflowId::new(),
        workspace_id: state.workspace.id.clone(),
        name: name.to_owned(),
        description: request.description.unwrap_or_else(|| {
            "Workflow créé depuis le Terminal (commandes réelles, contrôlées par la politique)"
                .to_owned()
        }),
        version: 1,
        status: WorkflowStatus::Draft,
        nodes,
        edges,
        variables: serde_json::json!({}),
        permissions: Vec::new(),
        created_at: now,
        updated_at: now,
    };
    if let Err(error) = workflow.validate() {
        return workflow_error(StatusCode::BAD_REQUEST, error.to_string());
    }
    if let Err(error) = state.db.upsert_workflow(&workflow).await {
        return workflow_error(StatusCode::INTERNAL_SERVER_ERROR, error.to_string());
    }
    Json(serde_json::json!({
        "workflow": workflow,
        "steps": request.steps.len(),
        "note": "Brouillon : chaque étape est exécutée par shell.exec, donc soumise au PolicyEngine et aux approbations.",
    }))
    .into_response()
}

async fn info(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "transport": "websocket",
        "url": "/api/v1/terminal/ws",
        "max_sessions": state.terminals.max_sessions(),
        "shells": state.terminals.shells(),
        "replay_kib": state.config.terminal.replay_kib,
        "persist_history": state.config.terminal.persist_history,
        "user_shell_filtered": false,
        "note": "Vrai PTY sous votre compte. Le shell utilisateur n'est pas filtré par le PolicyEngine ; les exécutions des agents le sont et restent séparées."
    }))
}

#[derive(Debug, Deserialize)]
struct TerminalQuery {
    session: Option<String>,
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
    let session = match query.session {
        Some(id) => match state.terminals.get(&id) {
            Some(session) => session,
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    Json(serde_json::json!({ "error": "unknown terminal session" })),
                )
                    .into_response();
            }
        },
        None => match state.terminals.create(None, None, None, cols, rows) {
            Ok(session) => session,
            Err(error) => return error.into_response(),
        },
    };
    ws.max_message_size(1024 * 1024)
        .on_upgrade(move |socket| socket_loop(socket, session, cols, rows))
}

async fn socket_loop(
    mut socket: WebSocket,
    session: Arc<crate::terminal::TerminalSession>,
    cols: u16,
    rows: u16,
) {
    session.resize(cols, rows);
    let mut receiver = session.attach();
    let (mut skip_until, snapshot) = session.snapshot();
    if !snapshot.is_empty() && socket.send(Message::Binary(snapshot.into())).await.is_err() {
        session.detach();
        return;
    }
    let _ = socket
        .send(Message::Text(
            serde_json::json!({
                "type": "attached",
                "session_id": session.id,
                "title": session.title(),
                "cols": cols,
                "rows": rows,
            })
            .to_string()
            .into(),
        ))
        .await;
    loop {
        tokio::select! {
            event = receiver.recv() => {
                match event {
                    Ok(TerminalEvent::Output { seq, bytes }) => {
                        if seq <= skip_until { continue; }
                        if socket.send(Message::Binary((*bytes).clone().into())).await.is_err() { break; }
                    }
                    Ok(TerminalEvent::Exit) => {
                        let _ = socket.send(Message::Text(
                            "\r\n\x1b[90m[processus terminé — reconnectez-vous ou ouvrez une nouvelle session]\x1b[0m\r\n".into()
                        )).await;
                        break;
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        // Slow viewer: resynchronise from the ring buffer instead of
                        // silently dropping output.
                        let (seq, snapshot) = session.snapshot();
                        if !snapshot.is_empty() && socket.send(Message::Binary(snapshot.into())).await.is_err() { break; }
                        skip_until = seq;
                    }
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            message = socket.recv() => {
                match message {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
                            match value.get("type").and_then(|v| v.as_str()) {
                                Some("resize") => {
                                    let cols = value.get("cols").and_then(|v| v.as_u64()).unwrap_or(cols as u64) as u16;
                                    let rows = value.get("rows").and_then(|v| v.as_u64()).unwrap_or(rows as u64) as u16;
                                    session.resize(cols, rows);
                                }
                                Some("input") => {
                                    if let Some(data) = value.get("data").and_then(|v| v.as_str()) {
                                        session.write_input(data.as_bytes());
                                    }
                                }
                                Some("ping") => {
                                    let _ = socket.send(Message::Text(
                                        serde_json::json!({ "type": "pong", "alive": session.is_alive() }).to_string().into()
                                    )).await;
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Binary(bytes))) => session.write_input(&bytes),
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(30)) => {
                if !session.is_alive() { break; }
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() { break; }
            }
        }
    }
    session.detach();
}

#[derive(Debug, Deserialize, Default)]
struct CreateRequest {
    shell: Option<String>,
    cwd: Option<String>,
    title: Option<String>,
    cols: Option<u16>,
    rows: Option<u16>,
}

async fn create_session(
    State(state): State<Arc<AppState>>,
    request: Option<Json<CreateRequest>>,
) -> Result<Json<serde_json::Value>, TerminalError> {
    let request = request.map(|Json(request)| request).unwrap_or_default();
    let cwd = request.cwd.map(PathBuf::from);
    let session = state.terminals.create(
        request.shell.as_deref(),
        cwd.as_deref(),
        request.title.as_deref(),
        request.cols.unwrap_or(120),
        request.rows.unwrap_or(30),
    )?;
    // Persist synchronously so a rename issued immediately after creation
    // always updates an existing row instead of racing the insert.
    let view = session.view();
    if state.config.terminal.persist_history {
        let file = TerminalSessionFile {
            id: view.id.clone(),
            workspace_id: state.workspace.id.to_string(),
            title: view.title.clone(),
            shell: view.shell.clone(),
            cwd: view.cwd.clone(),
            cols: view.cols,
            rows: view.rows,
            status: "open".to_owned(),
            created_at: view.created_at,
            updated_at: view.created_at,
            closed_at: None,
        };
        let _ = state.db.terminal_open_session(&file).await;
    }
    Ok(Json(serde_json::json!({
        "session": session.view(),
        "ws": format!("/api/v1/terminal/ws?session={}", session.id),
    })))
}

async fn list_sessions(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "sessions": state.terminals.list(),
        "max_sessions": state.terminals.max_sessions(),
    }))
}

#[derive(Debug, Deserialize)]
struct RenameRequest {
    title: String,
}

async fn rename_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Json(request): Json<RenameRequest>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let Some(session) = state.terminals.get(&id) else {
        return Err(StatusCode::NOT_FOUND);
    };
    session.rename(&request.title);
    let title = session.title();
    let _ = state
        .db
        .terminal_touch_session(&id, Some(&title), None, None, None, None)
        .await;
    Ok(Json(serde_json::json!({ "session": session.view() })))
}

async fn close_session(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    // Persist the final screen before the process disappears so a closed
    // session stays replayable immediately, not after a background flush.
    if let Some(session) = state.terminals.get(&id) {
        let (_, bytes) = session.snapshot();
        if !bytes.is_empty() {
            let _ = state.db.terminal_save_recording(&id, &bytes).await;
        }
    }
    let live = state.terminals.close(&id);
    let _ = state.db.terminal_close_session(&id).await;
    Json(serde_json::json!({ "closed": true, "session_id": id, "live": live }))
}

#[derive(Debug, Deserialize)]
struct ReplayQuery {
    limit: Option<usize>,
}

async fn replay(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<ReplayQuery>,
) -> Result<Response, StatusCode> {
    let limit = query
        .limit
        .unwrap_or(256 * 1024)
        .clamp(1024, 4 * 1024 * 1024);
    let (bytes, live) = match state.terminals.get(&id) {
        Some(session) => {
            let (_, snapshot) = session.snapshot();
            (snapshot, true)
        }
        None => match state.db.terminal_recording(&id).await {
            Ok(Some(bytes)) => (bytes, false),
            Ok(None) => return Err(StatusCode::NOT_FOUND),
            Err(_) => return Err(StatusCode::INTERNAL_SERVER_ERROR),
        },
    };
    let start = bytes.len().saturating_sub(limit);
    let body = String::from_utf8_lossy(&bytes[start..]).to_string();
    let mut response = body.into_response();
    response.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response.headers_mut().insert(
        "x-vexelyn-session-live",
        axum::http::HeaderValue::from_static(if live { "true" } else { "false" }),
    );
    Ok(response)
}

#[derive(Debug, Deserialize)]
struct HistoryQuery {
    limit: Option<i64>,
}

async fn history(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HistoryQuery>,
) -> Json<serde_json::Value> {
    let limit = query.limit.unwrap_or(50);
    let sessions = match state
        .db
        .terminal_sessions(&state.workspace.id.to_string(), limit)
        .await
    {
        Ok(sessions) => sessions,
        Err(error) => {
            return Json(serde_json::json!({ "error": error.to_string(), "sessions": [] }));
        }
    };
    let mut entries = Vec::new();
    for session in sessions {
        let size = state
            .db
            .terminal_recording_size(&session.id)
            .await
            .unwrap_or(None);
        entries.push(serde_json::json!({
            "id": session.id,
            "title": session.title,
            "shell": session.shell,
            "cwd": session.cwd,
            "cols": session.cols,
            "rows": session.rows,
            "status": session.status,
            "created_at": session.created_at,
            "updated_at": session.updated_at,
            "closed_at": session.closed_at,
            "recording_bytes": size.unwrap_or(0),
            "live": state.terminals.get(&session.id).is_some(),
        }));
    }
    Json(serde_json::json!({ "sessions": entries }))
}

async fn delete_history(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let _ = state.terminals.close(&id);
    let result = state.db.terminal_delete_session(&id).await;
    Json(serde_json::json!({ "deleted": result.is_ok(), "session_id": id }))
}

#[derive(Debug, Deserialize)]
struct CommandQuery {
    q: Option<String>,
    session: Option<String>,
    limit: Option<i64>,
}

async fn search_commands(
    State(state): State<Arc<AppState>>,
    Query(query): Query<CommandQuery>,
) -> Json<serde_json::Value> {
    let limit = query.limit.unwrap_or(100);
    let result = match (query.session, query.q) {
        (Some(session), _) => state.db.terminal_commands(&session, limit).await,
        (None, Some(text)) if !text.trim().is_empty() => {
            state
                .db
                .terminal_search_commands(&state.workspace.id.to_string(), &text, limit)
                .await
        }
        _ => {
            state
                .db
                .terminal_search_commands(&state.workspace.id.to_string(), "", limit)
                .await
        }
    };
    match result {
        Ok(commands) => Json(serde_json::json!({ "commands": commands })),
        Err(error) => Json(serde_json::json!({ "commands": [], "error": error.to_string() })),
    }
}
