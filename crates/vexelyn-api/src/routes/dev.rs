//! HTTP routes for the developer integration backend.
//!
//! Every handler resolves the requested workspace through
//! [`crate::dev::resolve_workspace`], so path confinement happens before any
//! subprocess is spawned. Git mutations are limited to the explicitly allowed
//! actions; push, reset --hard, clean -fd and force flags are impossible.

use axum::body::Body;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;

use crate::dev::{self, CargoTask, DevError, DevResult};
use crate::state::AppState;

pub fn router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/dev/git", get(git))
        .route("/dev/git/diff", get(diff))
        .route("/dev/git/log", get(log))
        .route("/dev/git/action", post(action))
        .route("/dev/cargo", post(cargo_start))
        .route("/dev/cargo/jobs", get(jobs))
        .route("/dev/cargo/jobs/{id}", get(job).delete(cancel_job))
}

fn required_path(path: Option<&str>) -> DevResult<&str> {
    path.map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| DevError::bad_request("path is required"))
}

fn confined(state: &AppState, requested: &str) -> DevResult<PathBuf> {
    dev::resolve_workspace(&dev::allowed_roots(&state.config), requested)
}

fn invalid_query(rejection: QueryRejection) -> DevError {
    DevError::bad_request(format!("invalid query: {rejection}"))
}

fn invalid_json(rejection: JsonRejection) -> DevError {
    DevError::bad_request(format!("invalid JSON body: {rejection}"))
}

fn parse_bool_flag(value: Option<&str>, name: &str) -> DevResult<bool> {
    match value.map(str::trim) {
        None | Some("") | Some("false") | Some("0") => Ok(false),
        Some("true") | Some("1") => Ok(true),
        Some(other) => Err(DevError::bad_request(format!(
            "{name} must be 'true' or 'false' (got '{other}')"
        ))),
    }
}

fn cap_text(mut value: String, max: usize, suffix: &str) -> String {
    if value.len() <= max {
        return value;
    }
    let mut end = max;
    while end > 0 && !value.is_char_boundary(end) {
        end -= 1;
    }
    value.truncate(end);
    value.push_str(suffix);
    value
}

fn parse_limit(value: Option<&str>) -> DevResult<usize> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(30),
        Some(value) => value
            .parse::<usize>()
            .map(|limit| limit.clamp(1, 500))
            .map_err(|_| DevError::bad_request("limit must be an integer between 1 and 500")),
    }
}

fn validate_file(value: &str) -> DevResult<()> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(DevError::bad_request("file paths must not be empty"));
    }
    if trimmed.contains('\0') {
        return Err(DevError::bad_request("file path contains a NUL byte"));
    }
    if trimmed.len() > 4096 {
        return Err(DevError::bad_request("file path is too long"));
    }
    Ok(())
}

fn safe_ref_name(value: &str) -> bool {
    if value.is_empty()
        || value.len() > 255
        || value.starts_with('-')
        || value.starts_with('/')
        || value.ends_with('/')
        || value.ends_with('.')
        || value.ends_with(".lock")
        || value.contains("..")
        || value.contains("@{")
        || value.contains("//")
    {
        return false;
    }
    !value.chars().any(|character| {
        character.is_whitespace()
            || character.is_control()
            || matches!(character, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
    })
}

fn confirm_required(request: &ActionRequest, action: &str) -> DevResult<()> {
    if request.confirm {
        Ok(())
    } else {
        Err(DevError::bad_request(format!(
            "{action} requires confirm: true"
        )))
    }
}

#[derive(Debug, Deserialize)]
struct PathQuery {
    #[serde(default)]
    path: Option<String>,
}

async fn git(
    State(state): State<Arc<AppState>>,
    query: Result<Query<PathQuery>, QueryRejection>,
) -> DevResult<Json<dev::GitStatus>> {
    let Query(query) = query.map_err(invalid_query)?;
    let path = confined(&state, required_path(query.path.as_deref())?)?;
    let status = dev::git_status(&path).await?;
    Ok(Json(status))
}

#[derive(Debug, Deserialize)]
struct DiffQuery {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    staged: Option<String>,
}

async fn diff(
    State(state): State<Arc<AppState>>,
    query: Result<Query<DiffQuery>, QueryRejection>,
) -> DevResult<Response> {
    let Query(query) = query.map_err(invalid_query)?;
    let path = confined(&state, required_path(query.path.as_deref())?)?;
    let staged = parse_bool_flag(query.staged.as_deref(), "staged")?;
    let file = query
        .file
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(file) = file {
        validate_file(file)?;
    }
    dev::ensure_repo(&path).await?;
    let mut args: Vec<String> = vec![
        "diff".to_owned(),
        "--no-color".to_owned(),
        "--no-ext-diff".to_owned(),
    ];
    if staged {
        args.push("--cached".to_owned());
    }
    args.push("--".to_owned());
    if let Some(file) = file {
        args.push(file.to_owned());
    }
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = dev::run_git(&path, &arg_refs).await?;
    if !output.success {
        return Err(DevError::conflict(format!(
            "git diff failed: {}",
            output.stderr.trim()
        )));
    }
    let text = cap_text(output.stdout, 256 * 1024, "\n[diff truncated]\n");
    let mut response = Response::new(Body::from(text));
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(response)
}

#[derive(Debug, Deserialize)]
struct LogQuery {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    limit: Option<String>,
}

fn parse_commit_line(line: &str) -> Option<Value> {
    if line.is_empty() {
        return None;
    }
    let mut fields = line.splitn(5, '\u{1f}');
    let hash = fields.next()?;
    let short = fields.next()?;
    let author = fields.next()?;
    let date = fields.next()?;
    let subject = fields.next()?;
    Some(json!({
        "hash": hash,
        "short": short,
        "author": author,
        "date": date,
        "subject": subject,
    }))
}

async fn log(
    State(state): State<Arc<AppState>>,
    query: Result<Query<LogQuery>, QueryRejection>,
) -> DevResult<Json<Value>> {
    let Query(query) = query.map_err(invalid_query)?;
    let path = confined(&state, required_path(query.path.as_deref())?)?;
    let limit = parse_limit(query.limit.as_deref())?;
    dev::ensure_repo(&path).await?;
    let limit_arg = format!("--max-count={limit}");
    let output = dev::run_git(
        &path,
        &[
            "log",
            "--no-color",
            &limit_arg,
            "--format=%H%x1f%h%x1f%an%x1f%aI%x1f%s",
        ],
    )
    .await?;
    if !output.success {
        if output.stderr.contains("does not have any commits") {
            return Ok(Json(json!({ "commits": [] })));
        }
        return Err(DevError::conflict(format!(
            "git log failed: {}",
            output.stderr.trim()
        )));
    }
    let commits: Vec<Value> = output
        .stdout
        .lines()
        .filter_map(parse_commit_line)
        .collect();
    Ok(Json(json!({ "commits": commits })))
}

#[derive(Debug, Deserialize)]
struct ActionRequest {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    action: String,
    #[serde(default)]
    files: Vec<String>,
    #[serde(default)]
    args: Option<Vec<String>>,
    #[serde(default)]
    branch: Option<String>,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    confirm: bool,
}

struct PreparedAction {
    args: Vec<String>,
    files: Vec<String>,
    branch: Option<String>,
}

fn prepare_action(request: &ActionRequest) -> DevResult<PreparedAction> {
    let action = request.action.trim().to_ascii_lowercase();
    let mut files: Vec<String> = Vec::new();
    let mut branch: Option<String> = None;
    let args: Vec<String> = match action.as_str() {
        "stage" | "unstage" => {
            let candidates = if request.files.is_empty() {
                request.args.clone().unwrap_or_default()
            } else {
                request.files.clone()
            };
            if candidates.is_empty() {
                return Err(DevError::bad_request(format!(
                    "{action} requires at least one file"
                )));
            }
            for file in &candidates {
                validate_file(file)?;
            }
            files = candidates
                .into_iter()
                .map(|file| file.trim().to_owned())
                .collect();
            let mut command_args = vec![if action == "stage" {
                "add".to_owned()
            } else {
                "restore".to_owned()
            }];
            if action == "unstage" {
                command_args.push("--staged".to_owned());
            }
            command_args.push("--".to_owned());
            command_args.extend(files.iter().cloned());
            command_args
        }
        "stash" => {
            let mut command_args = vec!["stash".to_owned(), "push".to_owned()];
            if let Some(message) = request
                .message
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
            {
                if message.contains('\0') {
                    return Err(DevError::bad_request("stash message contains a NUL byte"));
                }
                if message.len() > 64 * 1024 {
                    return Err(DevError::bad_request("stash message is too long"));
                }
                command_args.push("-m".to_owned());
                command_args.push(message.to_owned());
            }
            command_args
        }
        "stash-pop" => {
            confirm_required(request, "stash-pop")?;
            vec!["stash".to_owned(), "pop".to_owned()]
        }
        "checkout" => {
            confirm_required(request, "checkout")?;
            let requested = request
                .branch
                .as_deref()
                .or_else(|| {
                    request
                        .args
                        .as_ref()
                        .and_then(|args| args.first())
                        .map(String::as_str)
                })
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| DevError::bad_request("checkout requires a branch"))?;
            if !safe_ref_name(requested) {
                return Err(DevError::bad_request(format!(
                    "invalid branch name: {requested}"
                )));
            }
            branch = Some(requested.to_owned());
            vec!["checkout".to_owned(), requested.to_owned()]
        }
        "commit" => {
            confirm_required(request, "commit")?;
            let message = request
                .message
                .as_deref()
                .map(str::trim)
                .unwrap_or_default();
            if message.is_empty() {
                return Err(DevError::bad_request("commit requires a non-empty message"));
            }
            if message.contains('\0') {
                return Err(DevError::bad_request("commit message contains a NUL byte"));
            }
            if message.len() > 64 * 1024 {
                return Err(DevError::bad_request("commit message is too long"));
            }
            vec!["commit".to_owned(), "-m".to_owned(), message.to_owned()]
        }
        other => {
            return Err(DevError::bad_request(format!(
                "unsupported git action '{other}'; allowed actions: stage, unstage, stash, stash-pop, checkout, commit"
            )));
        }
    };
    Ok(PreparedAction {
        args,
        files,
        branch,
    })
}

fn mask_token(token: &str) -> String {
    let mut value = token.to_owned();
    if let Some(scheme_end) = value.find("://").map(|index| index + 3) {
        if let Some(at) = value[scheme_end..]
            .find('@')
            .map(|offset| scheme_end + offset)
        {
            if at > scheme_end {
                value.replace_range(scheme_end..at, "***");
            }
        }
    }
    for key in [
        "access_token=",
        "api_key=",
        "apikey=",
        "password=",
        "secret=",
        "token=",
    ] {
        let lower = value.to_ascii_lowercase();
        let Some(position) = lower.find(key) else {
            continue;
        };
        let start = position + key.len();
        let end = value[start..]
            .find(['&', ',', ';', ')', ']'])
            .map(|offset| start + offset)
            .unwrap_or(value.len());
        if end > start {
            value.replace_range(start..end, "***");
        }
    }
    value
}

fn mask_output(text: &str) -> String {
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            line.split_whitespace()
                .map(mask_token)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    cap_text(lines.join("\n"), 16 * 1024, "\n[output truncated]")
}

async fn action(
    State(state): State<Arc<AppState>>,
    body: Result<Json<ActionRequest>, JsonRejection>,
) -> DevResult<Json<Value>> {
    let Json(request) = body.map_err(invalid_json)?;
    let path = confined(&state, required_path(request.path.as_deref())?)?;
    let prepared = prepare_action(&request)?;
    dev::ensure_repo(&path).await?;
    let arg_refs: Vec<&str> = prepared.args.iter().map(String::as_str).collect();
    let output = dev::run_git(&path, &arg_refs).await?;
    let combined = mask_output(&output.combined());
    let action_name = request.action.trim().to_ascii_lowercase();
    let mut details = json!({
        "action": action_name,
        "success": output.success,
        "exit_code": output.code,
    });
    if !prepared.files.is_empty() {
        details["files"] = json!(prepared.files);
    }
    if let Some(branch) = &prepared.branch {
        details["branch"] = json!(branch);
    }
    let decision = if output.success { "allowed" } else { "failed" };
    if let Err(error) = state
        .audit
        .record(
            &state.workspace.id,
            "dev.git.action",
            "api",
            &format!("dev.git.{action_name}"),
            Some(&path.to_string_lossy()),
            Some(decision),
            details,
        )
        .await
    {
        tracing::warn!(%error, "failed to record developer git audit event");
    }
    if !output.success {
        let message = if output.timed_out {
            format!(
                "git {action_name} timed out after {}s",
                dev::GIT_TIMEOUT.as_secs()
            )
        } else if combined.is_empty() {
            format!("git {action_name} failed")
        } else {
            format!("git {action_name} failed: {combined}")
        };
        return Err(DevError::conflict(message));
    }
    Ok(Json(json!({ "ok": true, "output": combined })))
}

#[derive(Debug, Deserialize)]
struct CargoRequest {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    task: String,
}

async fn cargo_start(
    State(state): State<Arc<AppState>>,
    body: Result<Json<CargoRequest>, JsonRejection>,
) -> DevResult<(StatusCode, Json<Value>)> {
    let Json(request) = body.map_err(invalid_json)?;
    let path = confined(&state, required_path(request.path.as_deref())?)?;
    let task = CargoTask::parse(&request.task).ok_or_else(|| {
        DevError::bad_request(format!(
            "unsupported cargo task '{}'; allowed tasks: check, build, build-release, test, fmt, fmt-check, clippy, doc",
            request.task
        ))
    })?;
    let job = dev::start_cargo_job(path, task)?;
    Ok((StatusCode::ACCEPTED, Json(json!({ "job": job.view() }))))
}

async fn jobs() -> Json<Value> {
    let jobs: Vec<dev::CargoJobView> = dev::cargo_manager()
        .list()
        .iter()
        .map(|job| job.view())
        .collect();
    Json(json!({ "jobs": jobs }))
}

#[derive(Debug, Deserialize)]
struct JobQuery {
    #[serde(default)]
    offset: Option<String>,
}

fn parse_offset(value: Option<&str>) -> DevResult<usize> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(0),
        Some(value) => value
            .parse::<usize>()
            .map_err(|_| DevError::bad_request("offset must be a non-negative integer")),
    }
}

async fn job(
    AxumPath(id): AxumPath<String>,
    query: Result<Query<JobQuery>, QueryRejection>,
) -> DevResult<Json<Value>> {
    let Query(query) = query.map_err(invalid_query)?;
    let offset = parse_offset(query.offset.as_deref())?;
    let job = dev::cargo_manager()
        .get(&id)
        .ok_or_else(|| DevError::not_found(format!("cargo job not found: {id}")))?;
    let page = job.output_from(offset);
    Ok(Json(json!({
        "job": job.view(),
        "output": page.output,
        "offset": page.offset,
        "next_offset": page.next_offset,
        "diagnostics": page.diagnostics,
        "truncated": page.truncated,
    })))
}

async fn cancel_job(AxumPath(id): AxumPath<String>) -> DevResult<Json<Value>> {
    let job = dev::cargo_manager()
        .get(&id)
        .ok_or_else(|| DevError::not_found(format!("cargo job not found: {id}")))?;
    if !job.cancel() {
        return Err(DevError::conflict(
            "cargo job is no longer running; it cannot be cancelled",
        ));
    }
    Ok(Json(json!({
        "ok": true,
        "cancelled": true,
        "job": job.view(),
    })))
}
