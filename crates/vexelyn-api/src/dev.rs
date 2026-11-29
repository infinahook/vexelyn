//! Developer integration backend: confined Git helpers and a Cargo job runner.
//!
//! Every request names a workspace directory. It is canonicalized and must live
//! under one of `security.allowed_file_roots` (falling back to `$HOME`), so no
//! subprocess can escape the configured roots through `..` or a symlink.
//!
//! Git commands are spawned with an argv vector (never `sh -c`), a fixed
//! environment and a hard 10 second timeout that is enforced by polling
//! `try_wait` on a blocking task. Captured streams are capped at 512 KiB.
//!
//! The Cargo runner only accepts the fixed [`CargoTask`] vocabulary; arbitrary
//! cargo arguments are impossible by construction. Jobs are owned by a module
//! level [`CargoManager`], so `AppState` does not need to change.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::json;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use uuid::Uuid;
use vexelyn_domain::config::AppConfig;

/// Hard timeout applied to every Git subprocess.
pub const GIT_TIMEOUT: Duration = Duration::from_secs(10);
/// Byte cap for one captured stream (Git) or for the combined Cargo output.
pub const STREAM_CAP: usize = 512 * 1024;
/// Upper bound on parsed compiler diagnostics returned to the UI.
pub const DIAGNOSTIC_CAP: usize = 200;
/// Maximum number of Cargo jobs kept in memory.
const MAX_RETAINED_JOBS: usize = 200;
/// Sleep between `try_wait` polls.
const POLL_INTERVAL: Duration = Duration::from_millis(25);

/// Error type used by the developer endpoints. Serializes as `{"error": "..."}`.
#[derive(Debug)]
pub struct DevError {
    pub status: StatusCode,
    pub message: String,
}

impl DevError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, message)
    }

    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl std::fmt::Display for DevError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.message)
    }
}

impl std::error::Error for DevError {}

impl IntoResponse for DevError {
    fn into_response(self) -> Response {
        (self.status, Json(json!({ "error": self.message }))).into_response()
    }
}

pub type DevResult<T> = Result<T, DevError>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Resolve the configured allowed roots to canonical paths.
pub fn allowed_roots(config: &AppConfig) -> Vec<PathBuf> {
    let configured = if config.security.allowed_file_roots.is_empty() {
        vec![
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(".")),
        ]
    } else {
        config.security.allowed_file_roots.clone()
    };
    configured
        .into_iter()
        .filter_map(|root| root.canonicalize().ok())
        .collect()
}

/// Canonicalize a requested workspace directory and require it to live inside
/// one of `roots` (which must already be canonical). Returns a 400 on failure.
pub fn resolve_workspace(roots: &[PathBuf], requested: &str) -> DevResult<PathBuf> {
    let requested = requested.trim();
    if requested.is_empty() {
        return Err(DevError::bad_request("path is required"));
    }
    if requested.contains('\0') {
        return Err(DevError::bad_request("path contains a NUL byte"));
    }
    let canonical = Path::new(requested).canonicalize().map_err(|error| {
        DevError::bad_request(format!(
            "workspace path is not accessible: {requested}: {error}"
        ))
    })?;
    if !canonical.is_dir() {
        return Err(DevError::bad_request(format!(
            "workspace path is not a directory: {}",
            canonical.display()
        )));
    }
    if roots.is_empty() {
        return Err(DevError::unavailable(
            "no allowed file roots are configured",
        ));
    }
    if !roots.iter().any(|root| canonical.starts_with(root)) {
        return Err(DevError::bad_request(format!(
            "path is outside the allowed roots: {}",
            canonical.display()
        )));
    }
    Ok(canonical)
}

fn is_executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn find_in_path(path: &OsStr, program: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|directory| !directory.as_os_str().is_empty())
        .map(|directory| directory.join(program))
        .find(|candidate| is_executable(candidate))
}

/// Locate an executable on `PATH` without spawning a shell.
pub fn which(program: &str) -> Option<PathBuf> {
    if program.contains('/') {
        let candidate = PathBuf::from(program);
        return is_executable(&candidate).then_some(candidate);
    }
    let path = std::env::var_os("PATH")?;
    find_in_path(&path, program)
}

/// Resolve `cargo` even when the server was started without `~/.cargo/bin` on
/// `PATH` (for example by systemd). Resolution order:
/// `$CARGO`, `PATH`, `$HOME/.cargo/bin/cargo`, then system prefixes.
fn resolve_cargo_from(
    cargo_env: Option<&OsStr>,
    path_env: Option<&OsStr>,
    home_env: Option<&OsStr>,
) -> Option<PathBuf> {
    if let Some(candidate) = cargo_env.map(PathBuf::from) {
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    if let Some(path) = path_env {
        if let Some(found) = find_in_path(path, "cargo") {
            return Some(found);
        }
    }
    if let Some(home) = home_env {
        let candidate = Path::new(home).join(".cargo").join("bin").join("cargo");
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    ["/usr/local/bin/cargo", "/usr/bin/cargo"]
        .iter()
        .map(PathBuf::from)
        .find(|candidate| is_executable(candidate))
}

pub fn resolve_cargo() -> Option<PathBuf> {
    resolve_cargo_from(
        std::env::var_os("CARGO").as_deref(),
        std::env::var_os("PATH").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
}

/// Captured output of a completed subprocess.
#[derive(Debug, Clone)]
pub struct Output {
    pub code: Option<i32>,
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

impl Output {
    /// stdout followed by stderr, trimmed. Both streams are real captured data.
    pub fn combined(&self) -> String {
        let mut text = String::new();
        let stdout = self.stdout.trim_end();
        let stderr = self.stderr.trim_end();
        if !stdout.is_empty() {
            text.push_str(stdout);
        }
        if !stderr.is_empty() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(stderr);
        }
        text.trim().to_owned()
    }
}

fn base_command(program: &Path, args: &[String], cwd: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .env("GIT_PAGER", "cat")
        .env("PAGER", "cat");
    command
}

fn read_stream(mut stream: impl Read) -> String {
    let mut bytes: Vec<u8> = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let remaining = STREAM_CAP.saturating_sub(bytes.len());
                if remaining == 0 {
                    // Keep draining so the child never blocks on a full pipe.
                    continue;
                }
                let take = read.min(remaining);
                bytes.extend_from_slice(&buffer[..take]);
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

fn run_command(
    program: &Path,
    args: &[String],
    cwd: &Path,
    timeout: Duration,
) -> DevResult<Output> {
    let mut command = base_command(program, args, cwd);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|error| {
        if error.kind() == std::io::ErrorKind::NotFound {
            DevError::unavailable(format!("{} not found on PATH", program.display()))
        } else {
            DevError::internal(format!("failed to start {}: {error}", program.display()))
        }
    })?;
    let stdout_thread = child
        .stdout
        .take()
        .map(|stream| std::thread::spawn(move || read_stream(stream)));
    let stderr_thread = child
        .stderr
        .take()
        .map(|stream| std::thread::spawn(move || read_stream(stream)));
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(DevError::internal(format!(
                    "failed to poll {}: {error}",
                    program.display()
                )));
            }
        }
    };
    let stdout = stdout_thread
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr_thread
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let success = !timed_out
        && status
            .as_ref()
            .map(|state| state.success())
            .unwrap_or(false);
    Ok(Output {
        code: status.and_then(|state| state.code()),
        success,
        stdout,
        stderr,
        timed_out,
    })
}

/// Run `git` inside `path` with the fixed environment and timeout.
pub async fn run_git(path: &Path, args: &[&str]) -> DevResult<Output> {
    let program = which("git").ok_or_else(|| DevError::unavailable("git not found on PATH"))?;
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let cwd = path.to_path_buf();
    tokio::task::spawn_blocking(move || run_command(&program, &args, &cwd, GIT_TIMEOUT))
        .await
        .map_err(|error| DevError::internal(format!("git worker failed: {error}")))?
}

/// Verify that `path` is inside a Git work tree.
pub async fn ensure_repo(path: &Path) -> DevResult<()> {
    let output = run_git(path, &["rev-parse", "--is-inside-work-tree"]).await?;
    if output.success && output.stdout.trim() == "true" {
        Ok(())
    } else {
        Err(DevError::not_found(format!(
            "not a git repository: {}",
            path.display()
        )))
    }
}

/// A single staged/unstaged/conflicted path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitFileStatus {
    pub path: String,
    pub status: String,
}

/// A local branch with its upstream divergence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitBranch {
    pub name: String,
    pub current: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
}

/// A configured remote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GitRemote {
    pub name: String,
    pub url: String,
}

/// Parsed `git status` model returned by `GET /dev/git`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct GitStatus {
    pub is_repo: bool,
    pub branch: Option<String>,
    pub head_short: Option<String>,
    pub head_subject: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub clean: bool,
    pub staged: Vec<GitFileStatus>,
    pub unstaged: Vec<GitFileStatus>,
    pub untracked: Vec<String>,
    pub conflicted: Vec<GitFileStatus>,
    pub stash_count: usize,
    pub branches: Vec<GitBranch>,
    pub remotes: Vec<GitRemote>,
}

#[derive(Debug, Default)]
struct Porcelain {
    branch: Option<String>,
    ahead: u32,
    behind: u32,
    staged: Vec<GitFileStatus>,
    unstaged: Vec<GitFileStatus>,
    untracked: Vec<String>,
    conflicted: Vec<GitFileStatus>,
}

fn split_xy_and_path(rest: &str, fields: usize) -> Option<(&str, &str)> {
    let mut parts = rest.splitn(fields, ' ');
    let xy = parts.next()?;
    // After `xy` the last item holds the (possibly space containing) path.
    let path = parts.nth(fields.checked_sub(2)?)?;
    Some((xy, path))
}

fn parse_changed(rest: &str, fields: usize, data: &mut Porcelain) {
    let Some((xy, path)) = split_xy_and_path(rest, fields) else {
        return;
    };
    let path = path.split('\t').next().unwrap_or(path);
    let path = unquote_path(path);
    let mut chars = xy.chars();
    let staged_status = chars.next().unwrap_or('.');
    let unstaged_status = chars.next().unwrap_or('.');
    if staged_status != '.' && staged_status != ' ' {
        data.staged.push(GitFileStatus {
            path: path.clone(),
            status: staged_status.to_string(),
        });
    }
    if unstaged_status != '.' && unstaged_status != ' ' {
        data.unstaged.push(GitFileStatus {
            path,
            status: unstaged_status.to_string(),
        });
    }
}

fn parse_porcelain_v2(text: &str) -> Porcelain {
    let mut data = Porcelain::default();
    for line in text.lines() {
        if let Some(header) = line.strip_prefix("# ") {
            let mut fields = header.splitn(2, ' ');
            let key = fields.next().unwrap_or_default();
            let value = fields.next().unwrap_or_default();
            match key {
                "branch.head" => {
                    if !value.is_empty() && value != "(detached)" {
                        data.branch = Some(value.to_owned());
                    }
                }
                "branch.ab" => {
                    for token in value.split_whitespace() {
                        if let Some(number) = token.strip_prefix('+') {
                            data.ahead = number.parse().unwrap_or(0);
                        } else if let Some(number) = token.strip_prefix('-') {
                            data.behind = number.parse().unwrap_or(0);
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("1 ") {
            parse_changed(rest, 8, &mut data);
        } else if let Some(rest) = line.strip_prefix("2 ") {
            parse_changed(rest, 9, &mut data);
        } else if let Some(rest) = line.strip_prefix("u ") {
            if let Some((xy, path)) = split_xy_and_path(rest, 10) {
                data.conflicted.push(GitFileStatus {
                    path: unquote_path(path),
                    status: xy.to_owned(),
                });
            }
        } else if let Some(path) = line.strip_prefix("? ") {
            data.untracked.push(unquote_path(path));
        }
    }
    data
}

fn unquote_path(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'"' || bytes[bytes.len() - 1] != b'"' {
        return value.to_owned();
    }
    let inner = &value[1..value.len() - 1];
    let mut output = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }
        match chars.next() {
            Some('n') => output.push('\n'),
            Some('t') => output.push('\t'),
            Some('r') => output.push('\r'),
            Some('"') => output.push('"'),
            Some('\\') => output.push('\\'),
            Some(digit @ '0'..='7') => {
                let mut value = digit.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    match chars.next() {
                        Some(next @ '0'..='7') => {
                            value = value * 8 + next.to_digit(8).unwrap_or(0);
                        }
                        _ => break,
                    }
                }
                if let Some(character) = char::from_u32(value) {
                    output.push(character);
                }
            }
            Some(other) => output.push(other),
            None => break,
        }
    }
    output
}

fn parse_branches(text: &str) -> Vec<GitBranch> {
    text.lines()
        .filter_map(|line| {
            let marker = line.chars().next()?;
            if marker != '*' && marker != '+' && marker != ' ' && marker != '\t' {
                return None;
            }
            let after_marker = line[marker.len_utf8()..].trim_start();
            let name = after_marker.split_whitespace().next()?;
            if name.starts_with('(') {
                return None;
            }
            let mut upstream = None;
            let mut ahead = 0u32;
            let mut behind = 0u32;
            if let (Some(start), Some(end)) = (line.find('['), line.rfind(']')) {
                if end > start {
                    let inside = &line[start + 1..end];
                    let (upstream_name, flags) = inside.split_once(':').unwrap_or((inside, ""));
                    let upstream_name = upstream_name.trim();
                    if !upstream_name.is_empty() {
                        upstream = Some(upstream_name.to_owned());
                    }
                    for flag in flags.split(',') {
                        let flag = flag.trim();
                        if let Some(number) = flag.strip_prefix("ahead ") {
                            ahead = number.trim().parse().unwrap_or(0);
                        } else if let Some(number) = flag.strip_prefix("behind ") {
                            behind = number.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
            Some(GitBranch {
                name: name.to_owned(),
                current: marker == '*',
                upstream,
                ahead,
                behind,
            })
        })
        .collect()
}

fn parse_remotes(text: &str) -> Vec<GitRemote> {
    let mut remotes: Vec<GitRemote> = Vec::new();
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let (Some(name), Some(url)) = (fields.next(), fields.next()) else {
            continue;
        };
        if remotes.iter().any(|remote| remote.name == name) {
            continue;
        }
        remotes.push(GitRemote {
            name: name.to_owned(),
            url: url.to_owned(),
        });
    }
    remotes
}

/// Build the parsed status model. Read-only: no mutating Git command is run.
pub async fn git_status(path: &Path) -> DevResult<GitStatus> {
    let probe = run_git(path, &["rev-parse", "--is-inside-work-tree"]).await?;
    if !probe.success || probe.stdout.trim() != "true" {
        return Ok(GitStatus::default());
    }
    let porcelain = run_git(path, &["status", "--porcelain=v2", "--branch"]).await?;
    let mut status = GitStatus {
        is_repo: true,
        ..GitStatus::default()
    };
    if porcelain.success {
        let parsed = parse_porcelain_v2(&porcelain.stdout);
        status.branch = parsed.branch;
        status.ahead = parsed.ahead;
        status.behind = parsed.behind;
        status.staged = parsed.staged;
        status.unstaged = parsed.unstaged;
        status.untracked = parsed.untracked;
        status.conflicted = parsed.conflicted;
    } else {
        return Err(DevError::conflict(format!(
            "git status failed: {}",
            porcelain.stderr.trim()
        )));
    }
    let head = run_git(path, &["log", "-1", "--no-color", "--format=%h%x1f%s"]).await?;
    if head.success {
        let line = head.stdout.trim_end_matches(['\r', '\n']);
        let mut fields = line.splitn(2, '\u{1f}');
        let short = fields.next().unwrap_or_default();
        let subject = fields.next().unwrap_or_default();
        if !short.is_empty() {
            status.head_short = Some(short.to_owned());
        }
        if !subject.is_empty() {
            status.head_subject = Some(subject.to_owned());
        }
    }
    let stash = run_git(path, &["stash", "list", "--format=%gd"]).await?;
    if stash.success {
        status.stash_count = stash
            .stdout
            .lines()
            .filter(|line| !line.trim().is_empty())
            .count();
    }
    let branches = run_git(path, &["branch", "--no-color", "-vv"]).await?;
    if branches.success {
        status.branches = parse_branches(&branches.stdout);
    }
    let remotes = run_git(path, &["remote", "-v"]).await?;
    if remotes.success {
        status.remotes = parse_remotes(&remotes.stdout);
    }
    status.clean = status.staged.is_empty()
        && status.unstaged.is_empty()
        && status.untracked.is_empty()
        && status.conflicted.is_empty();
    Ok(status)
}

/// A compiler diagnostic location parsed from Cargo output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub file: String,
    pub line: u64,
    pub column: u64,
    pub raw: String,
}

fn looks_like_file(value: &str) -> bool {
    if value.is_empty() || value.contains("://") || value.chars().any(char::is_whitespace) {
        return false;
    }
    if value.contains('/') || value.contains('\\') {
        return true;
    }
    let Some((stem, extension)) = value.rsplit_once('.') else {
        return false;
    };
    if stem.is_empty() || extension.is_empty() {
        return false;
    }
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "rs" | "toml"
            | "lock"
            | "md"
            | "json"
            | "js"
            | "mjs"
            | "cjs"
            | "ts"
            | "tsx"
            | "jsx"
            | "py"
            | "c"
            | "h"
            | "cc"
            | "cpp"
            | "hpp"
            | "go"
            | "java"
            | "css"
            | "html"
            | "yml"
            | "yaml"
            | "sh"
            | "sql"
    )
}

fn location_in(line: &str) -> Option<(String, u64, u64)> {
    for (index, _) in line.match_indices(':') {
        let prefix = &line[..index];
        let rest = &line[index + 1..];
        let mut fields = rest.splitn(2, ':');
        let Some(line_text) = fields.next() else {
            continue;
        };
        let Some(tail) = fields.next() else {
            continue;
        };
        if line_text.is_empty() || !line_text.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let column_text: String = tail
            .chars()
            .take_while(|character| character.is_ascii_digit())
            .collect();
        if column_text.is_empty() {
            continue;
        }
        let file = prefix.split_whitespace().last().unwrap_or(prefix);
        let file = file.trim_matches(|character| {
            matches!(
                character,
                '`' | '\'' | '"' | '(' | ')' | '[' | ']' | '<' | '>'
            )
        });
        if !looks_like_file(file) {
            continue;
        }
        let (Ok(line_number), Ok(column)) = (line_text.parse::<u64>(), column_text.parse::<u64>())
        else {
            continue;
        };
        if line_number == 0 || column == 0 {
            continue;
        }
        return Some((file.to_owned(), line_number, column));
    }
    None
}

/// Best-effort, deduplicated extraction of `file:line:column` occurrences.
pub fn parse_diagnostics(text: &str) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut seen: HashSet<(String, u64, u64)> = HashSet::new();
    for raw in text.lines() {
        if diagnostics.len() >= DIAGNOSTIC_CAP {
            break;
        }
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((file, line, column)) = location_in(trimmed) {
            if seen.insert((file.clone(), line, column)) {
                diagnostics.push(Diagnostic {
                    file,
                    line,
                    column,
                    raw: trimmed.to_owned(),
                });
            }
        }
    }
    diagnostics
}

/// Replace `\r\n` and lone `\r` with `\n` so each output line is preserved.
fn normalize_output(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[derive(Debug, Default)]
struct OutputBuffer {
    bytes: VecDeque<u8>,
    truncated: bool,
}

impl OutputBuffer {
    fn append(&mut self, chunk: &[u8]) {
        let remaining = STREAM_CAP.saturating_sub(self.bytes.len());
        if remaining == 0 {
            self.truncated = true;
            return;
        }
        let take = chunk.len().min(remaining);
        self.bytes.extend(chunk[..take].iter().copied());
        if take < chunk.len() {
            self.truncated = true;
        }
    }

    fn len(&self) -> usize {
        self.bytes.len()
    }

    fn full_text(&self) -> String {
        let bytes: Vec<u8> = self.bytes.iter().copied().collect();
        normalize_output(&String::from_utf8_lossy(&bytes))
    }

    fn tail_from(&self, offset: usize) -> (String, usize, usize) {
        let start = offset.min(self.bytes.len());
        let bytes: Vec<u8> = self.bytes.iter().skip(start).copied().collect();
        (
            normalize_output(&String::from_utf8_lossy(&bytes)),
            start,
            self.bytes.len(),
        )
    }
}

/// Fixed task vocabulary accepted by the Cargo runner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CargoTask {
    Check,
    Build,
    BuildRelease,
    Test,
    Fmt,
    FmtCheck,
    Clippy,
    Doc,
}

impl CargoTask {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "check" => Some(Self::Check),
            "build" => Some(Self::Build),
            "build-release" => Some(Self::BuildRelease),
            "test" => Some(Self::Test),
            "fmt" => Some(Self::Fmt),
            "fmt-check" => Some(Self::FmtCheck),
            "clippy" => Some(Self::Clippy),
            "doc" => Some(Self::Doc),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Build => "build",
            Self::BuildRelease => "build-release",
            Self::Test => "test",
            Self::Fmt => "fmt",
            Self::FmtCheck => "fmt-check",
            Self::Clippy => "clippy",
            Self::Doc => "doc",
        }
    }

    /// Real cargo argv for this fixed task. No caller supplied arguments.
    pub fn argv(self) -> &'static [&'static str] {
        match self {
            Self::Check => &["check"],
            Self::Build => &["build"],
            Self::BuildRelease => &["build", "--release"],
            Self::Test => &["test"],
            Self::Fmt => &["fmt"],
            Self::FmtCheck => &["fmt", "--check"],
            Self::Clippy => &["clippy", "--all-targets"],
            Self::Doc => &["doc", "--no-deps"],
        }
    }
}

impl std::fmt::Display for CargoTask {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

/// Serialized summary of a Cargo job.
#[derive(Debug, Clone, Serialize)]
pub struct CargoJobView {
    pub id: String,
    pub path: String,
    pub task: CargoTask,
    pub status: JobStatus,
    pub exit_code: Option<i32>,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub output_bytes: usize,
    pub truncated: bool,
}

/// One page of output plus parsed diagnostics.
#[derive(Debug, Clone)]
pub struct JobOutput {
    pub output: String,
    pub offset: usize,
    pub next_offset: usize,
    pub diagnostics: Vec<Diagnostic>,
    pub truncated: bool,
}

/// A single Cargo invocation tracked by the module level manager.
pub struct CargoJob {
    pub id: String,
    pub path: PathBuf,
    pub task: CargoTask,
    pub started_at: DateTime<Utc>,
    status: Mutex<JobStatus>,
    exit_code: Mutex<Option<i32>>,
    finished_at: Mutex<Option<DateTime<Utc>>>,
    output: Mutex<OutputBuffer>,
    child: Mutex<Option<Child>>,
}

impl CargoJob {
    fn new(path: PathBuf, task: CargoTask) -> Self {
        Self {
            id: Uuid::now_v7().to_string(),
            path,
            task,
            started_at: Utc::now(),
            status: Mutex::new(JobStatus::Running),
            exit_code: Mutex::new(None),
            finished_at: Mutex::new(None),
            output: Mutex::new(OutputBuffer::default()),
            child: Mutex::new(None),
        }
    }

    pub fn status(&self) -> JobStatus {
        *lock(&self.status)
    }

    pub fn exit_code(&self) -> Option<i32> {
        *lock(&self.exit_code)
    }

    pub fn finished_at(&self) -> Option<DateTime<Utc>> {
        *lock(&self.finished_at)
    }

    pub fn view(&self) -> CargoJobView {
        let (output_bytes, truncated) = {
            let output = lock(&self.output);
            (output.len(), output.truncated)
        };
        CargoJobView {
            id: self.id.clone(),
            path: self.path.to_string_lossy().into_owned(),
            task: self.task,
            status: self.status(),
            exit_code: self.exit_code(),
            started_at: self.started_at,
            finished_at: self.finished_at(),
            output_bytes,
            truncated,
        }
    }

    /// Output from a byte `offset`, plus diagnostics parsed from the whole run.
    pub fn output_from(&self, offset: usize) -> JobOutput {
        let output = lock(&self.output);
        let (text, start, next_offset) = output.tail_from(offset);
        let diagnostics = parse_diagnostics(&output.full_text());
        JobOutput {
            output: text,
            offset: start,
            next_offset,
            diagnostics,
            truncated: output.truncated,
        }
    }

    fn append_output(&self, chunk: &[u8]) {
        lock(&self.output).append(chunk);
    }

    /// Mark the job cancelled and kill the child. Returns false when the job
    /// already reached a terminal state.
    pub fn cancel(&self) -> bool {
        {
            let mut status = lock(&self.status);
            if *status != JobStatus::Running {
                return false;
            }
            *status = JobStatus::Cancelled;
        }
        {
            let mut finished_at = lock(&self.finished_at);
            if finished_at.is_none() {
                *finished_at = Some(Utc::now());
            }
        }
        if let Some(child) = lock(&self.child).as_mut() {
            let _ = child.kill();
        }
        true
    }
}

fn finish_job(job: &CargoJob, status: JobStatus, code: Option<i32>) {
    {
        let mut current = lock(&job.status);
        if *current == JobStatus::Running {
            *current = status;
        }
    }
    if code.is_some() {
        let mut exit_code = lock(&job.exit_code);
        if exit_code.is_none() {
            *exit_code = code;
        }
    }
    let mut finished_at = lock(&job.finished_at);
    if finished_at.is_none() {
        *finished_at = Some(Utc::now());
    }
}

fn read_into_job(mut stream: impl Read, job: &CargoJob) {
    let mut buffer = [0u8; 8192];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => job.append_output(&buffer[..read]),
        }
    }
}

fn run_cargo_job(job: Arc<CargoJob>, program: PathBuf) {
    let args: Vec<String> = job.task.argv().iter().map(|arg| arg.to_string()).collect();
    let mut command = base_command(&program, &args, &job.path);
    command
        .env("CARGO_TERM_COLOR", "never")
        .env("CARGO_TERM_PROGRESS_WHEN", "never")
        .env("RUST_BACKTRACE", "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let message = format!("failed to start cargo: {error}\n");
            job.append_output(message.as_bytes());
            finish_job(&job, JobStatus::Failed, None);
            return;
        }
    };
    // Both streams feed the same bounded buffer so compiler diagnostics and
    // test output are preserved exactly as emitted (line endings normalised).
    if let Some(stdout) = child.stdout.take() {
        let watcher = job.clone();
        std::thread::spawn(move || read_into_job(stdout, &watcher));
    }
    if let Some(stderr) = child.stderr.take() {
        let watcher = job.clone();
        std::thread::spawn(move || read_into_job(stderr, &watcher));
    }
    *lock(&job.child) = Some(child);
    if job.status() == JobStatus::Cancelled {
        if let Some(child) = lock(&job.child).as_mut() {
            let _ = child.kill();
        }
    }
    let mut code = None;
    loop {
        let waited = {
            let mut child = lock(&job.child);
            match child.as_mut() {
                Some(child) => child.try_wait(),
                None => Ok(None),
            }
        };
        match waited {
            Ok(Some(status)) => {
                code = status.code();
                break;
            }
            Ok(None) => std::thread::sleep(POLL_INTERVAL),
            Err(error) => {
                let message = format!("failed to poll cargo: {error}\n");
                job.append_output(message.as_bytes());
                break;
            }
        }
    }
    lock(&job.child).take();
    let status = if code == Some(0) && job.status() != JobStatus::Cancelled {
        JobStatus::Succeeded
    } else {
        JobStatus::Failed
    };
    finish_job(&job, status, code);
}

type JobMap = Arc<Mutex<HashMap<String, Arc<CargoJob>>>>;

/// Module owned Cargo job registry. Kept out of `AppState` on purpose.
pub struct CargoManager {
    jobs: JobMap,
}

impl CargoManager {
    pub fn new() -> Self {
        Self {
            jobs: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn insert(&self, job: Arc<CargoJob>) {
        let mut jobs = lock(&self.jobs);
        jobs.insert(job.id.clone(), job);
        prune(&mut jobs);
    }

    pub fn get(&self, id: &str) -> Option<Arc<CargoJob>> {
        lock(&self.jobs).get(id).cloned()
    }

    /// Newest first, bounded to 50 entries.
    pub fn list(&self) -> Vec<Arc<CargoJob>> {
        let mut jobs: Vec<Arc<CargoJob>> = lock(&self.jobs).values().cloned().collect();
        jobs.sort_by_key(|job| Reverse(job.started_at));
        jobs.truncate(50);
        jobs
    }
}

impl Default for CargoManager {
    fn default() -> Self {
        Self::new()
    }
}

fn prune(jobs: &mut HashMap<String, Arc<CargoJob>>) {
    if jobs.len() <= MAX_RETAINED_JOBS {
        return;
    }
    let mut finished: Vec<(DateTime<Utc>, String)> = jobs
        .values()
        .filter(|job| job.status() != JobStatus::Running)
        .map(|job| (job.started_at, job.id.clone()))
        .collect();
    finished.sort_by_key(|entry| entry.0);
    for (_, id) in finished {
        if jobs.len() <= MAX_RETAINED_JOBS {
            break;
        }
        jobs.remove(&id);
    }
}

static CARGO_MANAGER: LazyLock<CargoManager> = LazyLock::new(CargoManager::new);

pub fn cargo_manager() -> &'static CargoManager {
    &CARGO_MANAGER
}

/// Spawn a Cargo job on a blocking task and return its handle immediately.
pub fn start_cargo_job(path: PathBuf, task: CargoTask) -> DevResult<Arc<CargoJob>> {
    let program =
        resolve_cargo().ok_or_else(|| DevError::unavailable("cargo not found on PATH"))?;
    let job = Arc::new(CargoJob::new(path, task));
    cargo_manager().insert(job.clone());
    let runner = job.clone();
    std::mem::drop(tokio::task::spawn_blocking(move || {
        run_cargo_job(runner, program);
    }));
    Ok(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_cargo_from_home_when_path_has_no_cargo() {
        let Some(home) = std::env::var_os("HOME") else {
            eprintln!("skipping cargo fallback test: HOME is not set");
            return;
        };
        let fallback = PathBuf::from(&home).join(".cargo/bin/cargo");
        if !is_executable(&fallback) {
            eprintln!(
                "skipping cargo fallback test: {} is absent",
                fallback.display()
            );
            return;
        }
        // Inject an empty PATH instead of mutating the process environment,
        // which is unsafe in edition 2024 and racy with parallel tests.
        let empty = std::env::temp_dir().join(format!("vexelyn-empty-path-{}", Uuid::now_v7()));
        if std::fs::create_dir_all(&empty).is_err() {
            eprintln!("skipping cargo fallback test: cannot create a temp directory");
            return;
        }
        let resolved = resolve_cargo_from(None, Some(empty.as_os_str()), Some(&home));
        let _ = std::fs::remove_dir(&empty);
        assert_eq!(resolved.as_deref(), Some(fallback.as_path()));
    }

    #[test]
    fn parses_porcelain_v2_entries() {
        let text = "# branch.head main\n# branch.ab +2 -1\n1 M. N... 100644 100644 100644 aaa bbb src/main.rs\n1 .M N... 100644 100644 100644 aaa bbb spaced name.txt\n? new.txt\n";
        let data = parse_porcelain_v2(text);
        assert_eq!(data.branch.as_deref(), Some("main"));
        assert_eq!(data.ahead, 2);
        assert_eq!(data.behind, 1);
        assert_eq!(data.staged.len(), 1);
        assert_eq!(data.unstaged.len(), 1);
        assert_eq!(data.staged[0].path, "src/main.rs");
        assert_eq!(data.unstaged[0].path, "spaced name.txt");
        assert_eq!(data.untracked, vec!["new.txt".to_owned()]);
    }

    #[test]
    fn parses_diagnostics_once_and_ignores_clock_times() {
        let text = "error: bad\n  --> src/main.rs:12:3\n  --> src/main.rs:12:3\nthread 'x' panicked at src/lib.rs:4:5:\n12:34:56 note\n";
        let diagnostics = parse_diagnostics(text);
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics[0].file, "src/main.rs");
        assert_eq!(diagnostics[0].line, 12);
        assert_eq!(diagnostics[0].column, 3);
        assert_eq!(diagnostics[1].file, "src/lib.rs");
    }
}
