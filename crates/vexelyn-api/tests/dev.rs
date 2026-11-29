//! Integration tests for the developer integration backend.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;
use vexelyn_api::{AppState, build_state, router};
use vexelyn_domain::config::{AppConfig, ComputerConfig, SecurityConfig, StorageConfig, UiConfig};

struct Harness {
    state: Arc<AppState>,
    base: PathBuf,
    allowed: PathBuf,
}

async fn harness() -> Harness {
    let dir = tempfile::tempdir().expect("temp dir");
    let base = dir.path().to_path_buf();
    // Background workers keep using these paths; leak them for the test process.
    std::mem::forget(dir);
    let allowed = base.join("projects");
    std::fs::create_dir_all(&allowed).expect("allowed root");
    let config = AppConfig {
        storage: StorageConfig {
            data_dir: base.join("data"),
            database_path: base.join("vexelyn.db"),
            backups_dir: base.join("backups"),
            ..StorageConfig::default()
        },
        security: SecurityConfig {
            allowed_file_roots: vec![allowed.clone()],
            ..SecurityConfig::default()
        },
        computer: ComputerConfig {
            session_root: base.join("sessions"),
            ..ComputerConfig::default()
        },
        ui: UiConfig {
            open_browser: false,
            ..UiConfig::default()
        },
        ..AppConfig::default()
    };
    let state = build_state(config).await.expect("build state");
    Harness {
        state,
        base,
        allowed,
    }
}

impl Harness {
    async fn raw(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Vec<u8>) {
        let mut builder = Request::builder().method(method).uri(uri).header(
            header::AUTHORIZATION,
            format!("Bearer {}", self.state.token),
        );
        let body = match body {
            Some(value) => {
                builder = builder.header(header::CONTENT_TYPE, "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = router(self.state.clone())
            .oneshot(builder.body(body).expect("request"))
            .await
            .expect("response");
        let status = response.status();
        let bytes = to_bytes(response.into_body(), 8 * 1024 * 1024)
            .await
            .expect("body");
        (status, bytes.to_vec())
    }

    async fn request(&self, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
        let (status, bytes) = self.raw(method, uri, body).await;
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }

    fn repo(&self, name: &str) -> PathBuf {
        let path = self.allowed.join(name);
        std::fs::create_dir_all(&path).expect("repo dir");
        path
    }
}

fn encode_path(path: &Path) -> String {
    let mut encoded = String::new();
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .env("GIT_AUTHOR_NAME", "Vexelyn Test")
        .env("GIT_AUTHOR_EMAIL", "test@vexelyn.invalid")
        .env("GIT_COMMITTER_NAME", "Vexelyn Test")
        .env("GIT_COMMITTER_EMAIL", "test@vexelyn.invalid")
        .output()
        .expect("git command");
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn init_repo(dir: &Path) {
    std::fs::create_dir_all(dir).expect("repo dir");
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "Vexelyn Test"]);
    git(dir, &["config", "user.email", "test@vexelyn.invalid"]);
}

#[tokio::test]
async fn git_status_log_and_diff_roundtrip() {
    let harness = harness().await;
    let repo = harness.repo("sample");
    init_repo(&repo);
    std::fs::write(repo.join("hello.txt"), "hello\n").expect("write hello");
    git(&repo, &["add", "hello.txt"]);
    git(&repo, &["commit", "-q", "-m", "initial hello"]);

    let git_uri = format!("/api/v1/dev/git?path={}", encode_path(&repo));
    let (status, value) = harness.request("GET", &git_uri, None).await;
    assert_eq!(status, StatusCode::OK, "status body: {value}");
    assert_eq!(value["is_repo"], true);
    assert_eq!(value["branch"], "main");
    assert_eq!(value["clean"], true);
    assert_eq!(value["head_subject"], "initial hello");
    assert_eq!(value["stash_count"], 0);
    assert_eq!(value["branches"][0]["name"], "main");
    assert_eq!(value["branches"][0]["current"], true);

    let log_uri = format!("/api/v1/dev/git/log?path={}", encode_path(&repo));
    let (status, value) = harness.request("GET", &log_uri, None).await;
    assert_eq!(status, StatusCode::OK, "log body: {value}");
    let commits = value["commits"].as_array().expect("commits array");
    assert_eq!(commits.len(), 1);
    assert_eq!(commits[0]["subject"], "initial hello");
    assert_eq!(commits[0]["author"], "Vexelyn Test");
    assert!(
        commits[0]["hash"].as_str().map(str::len) == Some(40),
        "unexpected hash: {}",
        commits[0]["hash"]
    );

    std::fs::write(repo.join("hello.txt"), "hello world\n").expect("modify hello");
    let (status, value) = harness.request("GET", &git_uri, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["clean"], false);
    let unstaged = value["unstaged"].as_array().expect("unstaged array");
    assert_eq!(unstaged.len(), 1);
    assert_eq!(unstaged[0]["path"], "hello.txt");
    assert_eq!(unstaged[0]["status"], "M");

    let diff_uri = format!(
        "/api/v1/dev/git/diff?path={}&file=hello.txt",
        encode_path(&repo)
    );
    let (status, bytes) = harness.raw("GET", &diff_uri, None).await;
    assert_eq!(status, StatusCode::OK);
    let diff = String::from_utf8_lossy(&bytes);
    assert!(diff.contains("hello.txt"), "diff: {diff}");
    assert!(diff.contains("+hello world"), "diff: {diff}");
    assert!(diff.contains("-hello"), "diff: {diff}");
}

#[tokio::test]
async fn path_outside_allowed_roots_is_rejected() {
    let harness = harness().await;
    let outside = harness.base.join("outside");
    std::fs::create_dir_all(&outside).expect("outside dir");

    let uri = format!("/api/v1/dev/git?path={}", encode_path(&outside));
    let (status, value) = harness.request("GET", &uri, None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {value}");
    assert!(
        value["error"]
            .as_str()
            .map(|error| error.contains("outside the allowed roots"))
            .unwrap_or(false),
        "unexpected error body: {value}"
    );

    let traversal = harness.allowed.join("..").join("outside");
    let uri = format!("/api/v1/dev/git?path={}", encode_path(&traversal));
    let (status, _) = harness.request("GET", &uri, None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn commit_requires_confirmation_and_creates_commit() {
    let harness = harness().await;
    let repo = harness.repo("work");
    init_repo(&repo);
    std::fs::write(repo.join("notes.txt"), "draft\n").expect("write notes");

    let path = repo.to_string_lossy().into_owned();
    let (status, value) = harness
        .request(
            "POST",
            "/api/v1/dev/git/action",
            Some(json!({
                "path": path,
                "action": "stage",
                "files": ["notes.txt"],
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "stage body: {value}");
    assert_eq!(value["ok"], true);

    let (status, value) = harness
        .request(
            "POST",
            "/api/v1/dev/git/action",
            Some(json!({
                "path": path,
                "action": "commit",
                "message": "add notes",
            })),
        )
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "body: {value}");
    assert!(
        value["error"]
            .as_str()
            .map(|error| error.contains("confirm"))
            .unwrap_or(false),
        "unexpected error body: {value}"
    );

    let (status, value) = harness
        .request(
            "POST",
            "/api/v1/dev/git/action",
            Some(json!({
                "path": path,
                "action": "commit",
                "message": "add notes",
                "confirm": true,
            })),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "commit body: {value}");
    assert_eq!(value["ok"], true);
    assert!(
        git(&repo, &["log", "--oneline"]).contains("add notes"),
        "commit message missing from git log"
    );

    let (status, value) = harness.request("GET", "/api/v1/audit?limit=20", None).await;
    assert_eq!(status, StatusCode::OK, "audit body: {value}");
    let events = value["events"].as_array().expect("audit events");
    assert!(
        events
            .iter()
            .any(|event| event["action"] == "dev.git.commit"),
        "mutating git action was not audited: {value}"
    );
}

#[tokio::test]
async fn non_repository_workspace_is_reported_without_panicking() {
    let harness = harness().await;
    let plain = harness.allowed.join("plain");
    std::fs::create_dir_all(&plain).expect("plain dir");

    let uri = format!("/api/v1/dev/git?path={}", encode_path(&plain));
    let (status, value) = harness.request("GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK, "body: {value}");
    assert_eq!(value["is_repo"], false);
    assert_eq!(value["branches"].as_array().map(Vec::len), Some(0));

    let diff_uri = format!("/api/v1/dev/git/diff?path={}", encode_path(&plain));
    let (status, value) = harness.request("GET", &diff_uri, None).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "body: {value}");
    assert!(
        value["error"]
            .as_str()
            .map(|error| error.contains("not a git repository"))
            .unwrap_or(false),
        "unexpected error body: {value}"
    );
}

#[tokio::test]
async fn cargo_check_runs_and_reports_real_output() {
    if vexelyn_api::dev::resolve_cargo().is_none() {
        eprintln!("skipping cargo integration test: cargo could not be resolved");
        return;
    }

    let harness = harness().await;
    let crate_dir = harness.allowed.join("mini");
    std::fs::create_dir_all(crate_dir.join("src")).expect("crate src dir");
    std::fs::write(
        crate_dir.join("Cargo.toml"),
        "[package]\nname = \"mini\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n",
    )
    .expect("Cargo.toml");
    std::fs::write(
        crate_dir.join("src/main.rs"),
        "fn main() {\n    println!(\"mini\");\n}\n",
    )
    .expect("main.rs");

    let path = crate_dir.to_string_lossy().into_owned();
    let (status, value) = harness
        .request(
            "POST",
            "/api/v1/dev/cargo",
            Some(json!({ "path": path, "task": "check" })),
        )
        .await;
    assert_eq!(status, StatusCode::ACCEPTED, "body: {value}");
    let id = value["job"]["id"].as_str().expect("job id").to_owned();

    let mut collected = String::new();
    let mut offset = 0usize;
    let mut finished: Option<Value> = None;
    for _ in 0..600 {
        let uri = format!("/api/v1/dev/cargo/jobs/{id}?offset={offset}");
        let (status, value) = harness.request("GET", &uri, None).await;
        assert_eq!(status, StatusCode::OK, "job body: {value}");
        if let Some(chunk) = value["output"].as_str() {
            collected.push_str(chunk);
        }
        offset = value["next_offset"].as_u64().unwrap_or(offset as u64) as usize;
        if value["job"]["status"].as_str() != Some("running") {
            finished = Some(value);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let finished = finished.expect("cargo job finished within 60 seconds");
    assert_eq!(
        finished["job"]["status"], "succeeded",
        "cargo output: {collected}"
    );
    assert_eq!(finished["job"]["exit_code"], 0, "cargo output: {collected}");
    assert!(
        !collected.trim().is_empty(),
        "expected real cargo stdout/stderr"
    );
    assert!(
        collected.contains("Checking")
            || collected.contains("Checked")
            || collected.contains("Finished"),
        "unexpected cargo output: {collected}"
    );
    assert!(
        finished["diagnostics"].is_array(),
        "diagnostics missing: {finished}"
    );
}

#[tokio::test]
async fn unknown_cargo_job_returns_not_found() {
    let harness = harness().await;
    let (status, value) = harness
        .request("DELETE", "/api/v1/dev/cargo/jobs/does-not-exist", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "body: {value}");
    assert!(
        value["error"]
            .as_str()
            .map(|error| error.contains("not found"))
            .unwrap_or(false),
        "unexpected error body: {value}"
    );

    let (status, _) = harness
        .request("GET", "/api/v1/dev/cargo/jobs/does-not-exist", None)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
