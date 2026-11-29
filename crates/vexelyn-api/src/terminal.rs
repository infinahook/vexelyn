//! Terminal session manager.
//!
//! One PTY per session, kept alive across WebSocket detach/attach, with a
//! bounded replay ring so a reload does not lose the screen. The user shell is
//! a real shell under the server account: it is deliberately **not** filtered
//! by the PolicyEngine, unlike agent tool executions which go through
//! `AgentRuntime → PolicyEngine → ToolExecutor`.

use chrono::{DateTime, Utc};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;
use uuid::Uuid;
use vexelyn_domain::config::AppConfig;
use vexelyn_store::{Database, TerminalSessionFile};

/// Longest command line captured for history.
pub const MAX_COMMAND_LEN: usize = 4096;
/// How often a live session pushes its replay buffer to SQLite.
const PERSIST_EVERY: Duration = Duration::from_secs(30);

/// Frames broadcast from the PTY reader to every attached viewer.
#[derive(Debug, Clone)]
pub enum TerminalEvent {
    Output { seq: u64, bytes: Arc<Vec<u8>> },
    Exit,
}

/// Errors returned by session creation.
#[derive(Debug)]
pub enum TerminalError {
    Limit(usize),
    Invalid(String),
    Pty(String),
}

impl std::fmt::Display for TerminalError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Limit(max) => write!(formatter, "session limit reached ({max})"),
            Self::Invalid(message) => write!(formatter, "{message}"),
            Self::Pty(message) => write!(formatter, "pty error: {message}"),
        }
    }
}

impl std::error::Error for TerminalError {}

impl axum::response::IntoResponse for TerminalError {
    fn into_response(self) -> axum::response::Response {
        use axum::http::StatusCode;
        let (status, message) = match &self {
            Self::Limit(_) => (StatusCode::CONFLICT, self.to_string()),
            Self::Invalid(_) => (StatusCode::BAD_REQUEST, self.to_string()),
            Self::Pty(_) => (StatusCode::INTERNAL_SERVER_ERROR, self.to_string()),
        };
        (status, axum::Json(serde_json::json!({ "error": message }))).into_response()
    }
}

/// A PTY session. Cheap to share: every field is either immutable or guarded.
pub struct TerminalSession {
    pub id: String,
    pub workspace_id: String,
    pub shell: String,
    pub cwd: PathBuf,
    pub created_at: DateTime<Utc>,
    pub pid: Option<u32>,
    title: Mutex<String>,
    cols: AtomicU16,
    rows: AtomicU16,
    attached: AtomicUsize,
    alive: AtomicBool,
    seq: AtomicU64,
    ring: Mutex<Vec<u8>>,
    ring_cap: usize,
    pending_line: Mutex<String>,
    escape: Mutex<bool>,
    writer: Mutex<Box<dyn Write + Send>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    events: broadcast::Sender<TerminalEvent>,
    db: Database,
    persist: bool,
    runtime: tokio::runtime::Handle,
    last_persist: Mutex<Instant>,
}

/// Serializable session metadata. Never contains environment or argv.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SessionView {
    pub id: String,
    pub title: String,
    pub shell: String,
    pub cwd: String,
    pub cols: u16,
    pub rows: u16,
    pub created_at: DateTime<Utc>,
    pub attached: usize,
    pub alive: bool,
}

impl TerminalSession {
    pub fn title(&self) -> String {
        self.title
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    pub fn rename(&self, value: &str) {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed.len() > 120 {
            return;
        }
        if let Ok(mut title) = self.title.lock() {
            *title = trimmed.to_owned();
        }
    }

    pub fn is_alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    pub fn attached(&self) -> usize {
        self.attached.load(Ordering::SeqCst)
    }

    pub fn attach(&self) -> broadcast::Receiver<TerminalEvent> {
        self.attached.fetch_add(1, Ordering::SeqCst);
        self.events.subscribe()
    }

    pub fn detach(&self) {
        let previous = self.attached.fetch_sub(1, Ordering::SeqCst);
        if previous == 0 {
            self.attached.store(0, Ordering::SeqCst);
        }
        self.persist_ring();
    }

    /// Ring snapshot and the highest sequence number it contains.
    pub fn snapshot(&self) -> (u64, Vec<u8>) {
        let seq = self.seq.load(Ordering::SeqCst);
        let bytes = self
            .ring
            .lock()
            .map(|ring| ring.clone())
            .unwrap_or_default();
        (seq, bytes)
    }

    pub fn write_input(&self, data: &[u8]) {
        if let Ok(mut writer) = self.writer.lock() {
            let _ = writer.write_all(data);
            let _ = writer.flush();
        }
        self.capture_commands(data);
    }

    pub fn resize(&self, cols: u16, rows: u16) {
        let cols = cols.clamp(20, 400);
        let rows = rows.clamp(5, 200);
        self.cols.store(cols, Ordering::SeqCst);
        self.rows.store(rows, Ordering::SeqCst);
        if let Ok(master) = self.master.lock() {
            let _ = master.resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            });
        }
        let db = self.db.clone();
        let id = self.id.clone();
        self.runtime.spawn(async move {
            let _ = db
                .terminal_touch_session(&id, None, None, Some(cols), Some(rows), None)
                .await;
        });
    }

    /// Real current directory of the shell process, when the OS exposes it.
    pub fn live_cwd(&self) -> Option<PathBuf> {
        let pid = self.pid?;
        std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
    }

    pub fn view(&self) -> SessionView {
        SessionView {
            id: self.id.clone(),
            title: self.title(),
            shell: self.shell.clone(),
            cwd: self
                .live_cwd()
                .unwrap_or_else(|| self.cwd.clone())
                .display()
                .to_string(),
            cols: self.cols.load(Ordering::SeqCst),
            rows: self.rows.load(Ordering::SeqCst),
            created_at: self.created_at,
            attached: self.attached(),
            alive: self.is_alive(),
        }
    }

    fn push_output(&self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let seq = self.seq.fetch_add(1, Ordering::SeqCst) + 1;
        if let Ok(mut ring) = self.ring.lock() {
            ring.extend_from_slice(data);
            if ring.len() > self.ring_cap {
                let excess = ring.len() - self.ring_cap;
                ring.drain(..excess);
            }
        }
        let _ = self.events.send(TerminalEvent::Output {
            seq,
            bytes: Arc::new(data.to_vec()),
        });
        let due = self
            .last_persist
            .lock()
            .map(|last| last.elapsed() >= PERSIST_EVERY)
            .unwrap_or(false);
        if due {
            if let Ok(mut last) = self.last_persist.lock() {
                *last = Instant::now();
            }
            self.persist_ring();
        }
    }

    pub fn persist_ring(&self) {
        if !self.persist {
            return;
        }
        let (_, bytes) = self.snapshot();
        let db = self.db.clone();
        let id = self.id.clone();
        self.runtime.spawn(async move {
            let _ = db.terminal_save_recording(&id, &bytes).await;
        });
    }

    /// Track the command line being typed so history is real, not reconstructed
    /// from rendered output.
    fn capture_commands(&self, data: &[u8]) {
        let mut completed: Vec<String> = Vec::new();
        {
            let Ok(mut line) = self.pending_line.lock() else {
                return;
            };
            let Ok(mut escape) = self.escape.lock() else {
                return;
            };
            for byte in data {
                if *escape {
                    // Swallow CSI/SS3 sequences: they are editing, not text.
                    if (0x40..=0x7e).contains(byte) {
                        *escape = false;
                    }
                    continue;
                }
                match byte {
                    0x1b => *escape = true,
                    0x03 => line.clear(),
                    b'\r' | b'\n' => {
                        let command = line.trim().to_owned();
                        line.clear();
                        if !command.is_empty() {
                            completed.push(command.chars().take(MAX_COMMAND_LEN).collect());
                        }
                    }
                    0x7f | 0x08 => {
                        line.pop();
                    }
                    byte @ 0x20..=0x7e if line.len() < MAX_COMMAND_LEN => {
                        line.push(*byte as char);
                    }
                    _ => {}
                }
            }
        }
        for command in completed {
            let masked = mask_secrets(&command);
            let db = self.db.clone();
            let id = self.id.clone();
            self.runtime.spawn(async move {
                let _ = db.terminal_record_command(&id, &masked).await;
            });
        }
    }

    fn kill(&self) {
        self.alive.store(false, Ordering::SeqCst);
        #[cfg(unix)]
        if let Some(pid) = self.pid {
            kill_process_tree(pid);
        }
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.persist_ring();
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        // Only reap a process tree we still own: a recycled pid must never be
        // killed after the shell exited on its own.
        let owns_process = self.alive.swap(false, Ordering::SeqCst);
        #[cfg(unix)]
        if let Some(pid) = self.pid {
            if owns_process {
                kill_process_tree(pid);
            }
        }
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}

/// Owns every live session for the server instance.
pub struct TerminalManager {
    db: Database,
    workspace_id: String,
    max_sessions: usize,
    ring_cap: usize,
    shell: Option<String>,
    default_cwd: Option<PathBuf>,
    roots: Vec<PathBuf>,
    persist: bool,
    sessions: Mutex<HashMap<String, Arc<TerminalSession>>>,
}

impl TerminalManager {
    pub fn new(db: Database, workspace_id: String, config: &AppConfig) -> Self {
        let roots = if config.security.allowed_file_roots.is_empty() {
            vec![home_dir()]
        } else {
            config.security.allowed_file_roots.clone()
        };
        let max_sessions = config.terminal.max_sessions.clamp(1, 32) as usize;
        let ring_cap = (config.terminal.replay_kib.clamp(16, 4096) as usize) * 1024;
        Self {
            db,
            workspace_id,
            max_sessions,
            ring_cap,
            shell: config.terminal.shell.clone(),
            default_cwd: config.terminal.default_cwd.clone(),
            roots,
            persist: config.terminal.persist_history,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub fn max_sessions(&self) -> usize {
        self.max_sessions
    }

    pub fn list(&self) -> Vec<SessionView> {
        let Ok(sessions) = self.sessions.lock() else {
            return Vec::new();
        };
        let mut views: Vec<SessionView> = sessions.values().map(|session| session.view()).collect();
        views.sort_by_key(|view| view.created_at);
        views
    }

    pub fn get(&self, id: &str) -> Option<Arc<TerminalSession>> {
        self.sessions
            .lock()
            .ok()
            .and_then(|sessions| sessions.get(id).cloned())
    }

    pub fn create(
        &self,
        shell: Option<&str>,
        cwd: Option<&Path>,
        title: Option<&str>,
        cols: u16,
        rows: u16,
    ) -> Result<Arc<TerminalSession>, TerminalError> {
        {
            let sessions = self
                .sessions
                .lock()
                .map_err(|_| TerminalError::Pty("session lock poisoned".to_owned()))?;
            if sessions.len() >= self.max_sessions {
                return Err(TerminalError::Limit(self.max_sessions));
            }
        }
        let shell = resolve_shell(shell, self.shell.as_deref())?;
        let cwd = self.resolve_cwd(cwd)?;
        let cols = cols.clamp(20, 400);
        let rows = rows.clamp(5, 200);
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| TerminalError::Pty("no async runtime".to_owned()))?;
        let pair = native_pty_system()
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|error| TerminalError::Pty(error.to_string()))?;
        let mut command = CommandBuilder::new(&shell);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.cwd(&cwd);
        let child = pair
            .slave
            .spawn_command(command)
            .map_err(|error| TerminalError::Pty(error.to_string()))?;
        drop(pair.slave);
        let pid = child.process_id();
        let master = pair.master;
        let reader = master
            .try_clone_reader()
            .map_err(|error| TerminalError::Pty(error.to_string()))?;
        let writer = master
            .take_writer()
            .map_err(|error| TerminalError::Pty(error.to_string()))?;
        let id = Uuid::now_v7().to_string();
        let created_at = Utc::now();
        let title = title
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| default_title(&cwd));
        let (events, _) = broadcast::channel(1024);
        let session = Arc::new(TerminalSession {
            id: id.clone(),
            workspace_id: self.workspace_id.clone(),
            shell: shell.clone(),
            cwd: cwd.clone(),
            created_at,
            pid,
            title: Mutex::new(title.clone()),
            cols: AtomicU16::new(cols),
            rows: AtomicU16::new(rows),
            attached: AtomicUsize::new(0),
            alive: AtomicBool::new(true),
            seq: AtomicU64::new(0),
            ring: Mutex::new(Vec::with_capacity(self.ring_cap.min(64 * 1024))),
            ring_cap: self.ring_cap,
            pending_line: Mutex::new(String::new()),
            escape: Mutex::new(false),
            writer: Mutex::new(writer),
            master: Mutex::new(master),
            child: Mutex::new(child),
            events,
            db: self.db.clone(),
            persist: self.persist,
            runtime,
            last_persist: Mutex::new(Instant::now()),
        });
        if self.persist {
            let file = TerminalSessionFile {
                id: id.clone(),
                workspace_id: self.workspace_id.clone(),
                title: title.clone(),
                shell: shell.clone(),
                cwd: cwd.display().to_string(),
                cols,
                rows,
                status: "open".to_owned(),
                created_at,
                updated_at: created_at,
                closed_at: None,
            };
            let db = self.db.clone();
            session.runtime.spawn(async move {
                let _ = db.terminal_open_session(&file).await;
            });
        }
        {
            let mut sessions = self
                .sessions
                .lock()
                .map_err(|_| TerminalError::Pty("session lock poisoned".to_owned()))?;
            sessions.insert(id, session.clone());
        }
        // Reader thread: append to the ring, fan out, notice exit.
        let weak = Arc::downgrade(&session);
        let reader_session = session.clone();
        std::thread::Builder::new()
            .name(format!(
                "vx-pty-{}",
                &reader_session.id[..8.min(reader_session.id.len())]
            ))
            .spawn(move || {
                let mut reader = reader;
                let mut buffer = [0u8; 8192];
                loop {
                    match reader.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(size) => {
                            let Some(session) = weak.upgrade() else {
                                break;
                            };
                            session.push_output(&buffer[..size]);
                        }
                        Err(_) => break,
                    }
                }
                if let Some(session) = weak.upgrade() {
                    session.alive.store(false, Ordering::SeqCst);
                    let _ = session.events.send(TerminalEvent::Exit);
                    session.persist_ring();
                }
            })
            .map_err(|error| TerminalError::Pty(error.to_string()))?;
        Ok(session)
    }

    /// Close and remove a session. Returns false when the id is unknown.
    pub fn close(&self, id: &str) -> bool {
        let session = self
            .sessions
            .lock()
            .ok()
            .and_then(|mut sessions| sessions.remove(id));
        let Some(session) = session else {
            return false;
        };
        session.kill();
        let db = self.db.clone();
        let session_id = id.to_owned();
        session.runtime.spawn(async move {
            let _ = db.terminal_close_session(&session_id).await;
        });
        true
    }

    pub fn close_all(&self) {
        let sessions: Vec<Arc<TerminalSession>> = self
            .sessions
            .lock()
            .map(|mut map| map.drain().map(|(_, session)| session).collect())
            .unwrap_or_default();
        for session in sessions {
            session.kill();
        }
    }

    pub fn shells(&self) -> Vec<String> {
        KNOWN_SHELLS
            .iter()
            .filter_map(|name| find_in_path(name))
            .map(|path| path.display().to_string())
            .collect()
    }

    fn resolve_cwd(&self, requested: Option<&Path>) -> Result<PathBuf, TerminalError> {
        let candidate = requested
            .map(Path::to_path_buf)
            .or_else(|| self.default_cwd.clone())
            .or_else(|| self.roots.first().cloned())
            .unwrap_or_else(home_dir);
        let canonical = std::fs::canonicalize(&candidate).map_err(|_| {
            TerminalError::Invalid(format!(
                "working directory not found: {}",
                candidate.display()
            ))
        })?;
        if !canonical.is_dir() {
            return Err(TerminalError::Invalid(format!(
                "not a directory: {}",
                canonical.display()
            )));
        }
        let allowed = self
            .roots
            .iter()
            .filter_map(|root| std::fs::canonicalize(root).ok())
            .any(|root| canonical.starts_with(root));
        if !allowed {
            return Err(TerminalError::Invalid(format!(
                "working directory outside allowed roots: {}",
                canonical.display()
            )));
        }
        Ok(canonical)
    }
}

/// Shells accepted without explicit configuration.
const KNOWN_SHELLS: [&str; 9] = [
    "bash", "zsh", "fish", "sh", "dash", "ksh", "mksh", "nu", "elvish",
];

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// Resolve the shell for a session. Arbitrary commands are refused: the
/// request may only name a known shell, or exactly the configured shell.
fn resolve_shell(
    requested: Option<&str>,
    configured: Option<&str>,
) -> Result<String, TerminalError> {
    let candidate = requested
        .map(str::to_owned)
        .or_else(|| configured.map(str::to_owned))
        .or_else(|| std::env::var("SHELL").ok())
        .unwrap_or_else(|| "/bin/bash".to_owned());
    let candidate = candidate.trim();
    if candidate.is_empty() || candidate.chars().any(|c| c.is_whitespace()) {
        return Err(TerminalError::Invalid("invalid shell".to_owned()));
    }
    let path = if candidate.contains('/') {
        PathBuf::from(candidate)
    } else {
        find_in_path(candidate)
            .ok_or_else(|| TerminalError::Invalid(format!("shell not found: {candidate}")))?
    };
    let canonical = std::fs::canonicalize(&path)
        .map_err(|_| TerminalError::Invalid(format!("shell not found: {candidate}")))?;
    if !executable(&canonical) {
        return Err(TerminalError::Invalid(format!(
            "shell is not executable: {}",
            canonical.display()
        )));
    }
    let name = canonical
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    let configured_match = configured
        .and_then(|value| std::fs::canonicalize(value).ok())
        .map(|value| value == canonical)
        .unwrap_or(false);
    if !configured_match && !KNOWN_SHELLS.contains(&name) {
        return Err(TerminalError::Invalid(format!(
            "shell not allowed: {name} (configure terminal.shell to allow a custom shell)"
        )));
    }
    Ok(canonical.display().to_string())
}

fn default_title(cwd: &Path) -> String {
    let name = cwd
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .unwrap_or("terminal");
    name.to_owned()
}

/// Mask obvious secrets in a typed command before it is persisted.
pub fn mask_secrets(command: &str) -> String {
    const SENSITIVE: [&str; 12] = [
        "password",
        "passwd",
        "passphrase",
        "token",
        "secret",
        "api_key",
        "apikey",
        "access_key",
        "private_key",
        "client_secret",
        "credential",
        "auth",
    ];
    let mut masked: Vec<String> = Vec::new();
    let mut previous_was_bearer = false;
    for token in command.split_whitespace() {
        let trailing_quotes: String = token
            .chars()
            .rev()
            .take_while(|c| *c == '\'' || *c == '"')
            .collect();
        let trailing_quotes: String = trailing_quotes.chars().rev().collect();
        if previous_was_bearer && !token.is_empty() {
            masked.push(format!("***{trailing_quotes}"));
            previous_was_bearer = false;
            continue;
        }
        let lower = token.to_lowercase();
        if lower == "bearer" {
            previous_was_bearer = true;
            masked.push(token.to_owned());
            continue;
        }
        if let Some((key, _value)) = token.split_once('=') {
            let key_lower = key.trim_start_matches('-').to_lowercase();
            let sensitive = SENSITIVE.iter().any(|needle| key_lower.contains(needle));
            let uppercase = key.chars().any(|c| c.is_ascii_uppercase());
            if sensitive && (uppercase || key.starts_with('-')) {
                masked.push(format!("{key}=***"));
                continue;
            }
        }
        // Known credential prefixes: never store the value.
        let looks_like_credential = [
            "ghp_",
            "gho_",
            "ghs_",
            "ghu_",
            "github_pat_",
            "sk-",
            "xoxb-",
            "xoxp-",
            "AKIA",
        ]
        .iter()
        .any(|prefix| token.starts_with(prefix));
        if looks_like_credential {
            masked.push(format!("***{trailing_quotes}"));
            continue;
        }
        masked.push(token.to_owned());
    }
    masked.join(" ")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_assignments_and_flags() {
        assert_eq!(
            mask_secrets("export GITHUB_TOKEN=abc123def456"),
            "export GITHUB_TOKEN=***"
        );
        assert_eq!(
            mask_secrets("curl --header 'Authorization: Bearer zzz'"),
            "curl --header 'Authorization: Bearer ***'"
        );
        assert_eq!(
            mask_secrets("cat /home/user/Documents/deepseek-harness/vexelyn-main/Cargo.toml"),
            "cat /home/user/Documents/deepseek-harness/vexelyn-main/Cargo.toml"
        );
        assert_eq!(mask_secrets("ls -la"), "ls -la");
    }

    #[test]
    fn known_shells_resolve() {
        if find_in_path("bash").is_some() {
            assert!(resolve_shell(Some("bash"), None).is_ok());
        }
        assert!(resolve_shell(Some("cat /etc/passwd"), None).is_err());
        assert!(resolve_shell(Some("not-a-shell"), None).is_err());
    }
}
