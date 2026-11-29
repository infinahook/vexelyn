//! Artifact inventory derived from the real execution ledger.
//!
//! An artifact is a file that an agent actually wrote with `fs.write` in a
//! completed tool call. Nothing is registered speculatively: the file must
//! exist inside an allowed root at read time, and its size/hash are computed
//! from the file itself. Workspace isolation comes from the execution's
//! `workspace_id`, path confinement from `allowed_file_roots`.

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

use crate::routes::agents::execution_summary;

/// Largest file that is hashed (larger files report their size only).
pub const HASH_LIMIT_BYTES: u64 = 4 * 1024 * 1024;
/// Largest text preview returned to the UI.
pub const PREVIEW_LIMIT: usize = 64 * 1024;
/// Largest download served through the API.
pub const DOWNLOAD_LIMIT: u64 = 8 * 1024 * 1024;
/// Upper bound on the number of artifacts collected per request.
pub const MAX_ARTIFACTS: usize = 500;

#[derive(Debug, Clone, serde::Serialize)]
pub struct Artifact {
    pub id: String,
    pub name: String,
    pub path: String,
    pub media_type: String,
    pub size_bytes: u64,
    pub sha256: Option<String>,
    pub exists: bool,
    pub status: String,
    pub execution_id: String,
    pub mission_id: Option<String>,
    pub task_id: Option<String>,
    pub agent_id: Option<String>,
    pub workspace_id: String,
    pub created_at: DateTime<Utc>,
    pub text: bool,
}

fn artifact_id(execution_id: &str, path: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(execution_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(path.as_bytes());
    hex::encode(hasher.finalize())[..24].to_owned()
}

fn sha256_file(path: &Path) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() > HASH_LIMIT_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Some(hex::encode(hasher.finalize()))
}

fn looks_textual(media_type: &str) -> bool {
    media_type.starts_with("text/")
        || matches!(
            media_type,
            "application/json"
                | "application/xml"
                | "application/javascript"
                | "application/x-yaml"
                | "application/toml"
                | "application/x-sh"
                | "application/sql"
                | "image/svg+xml"
        )
}

/// Collect every file written by a successful `fs.write` tool call.
pub fn collect(
    executions: &[serde_json::Value],
    roots: &[PathBuf],
    workspace_id: &str,
) -> Vec<Artifact> {
    let canonical_roots: Vec<PathBuf> = roots
        .iter()
        .filter_map(|root| std::fs::canonicalize(root).ok())
        .collect();
    let mut artifacts = Vec::new();
    for data in executions {
        if data.get("workspace_id").and_then(|value| value.as_str()) != Some(workspace_id) {
            continue;
        }
        let summary = execution_summary(data);
        let execution_id = summary
            .get("id")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .to_owned();
        let created_at = summary
            .get("created_at")
            .and_then(|value| value.as_str())
            .and_then(|value| value.parse::<DateTime<Utc>>().ok())
            .unwrap_or_else(Utc::now);
        let mission_id = summary
            .get("mission_id")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        let task_id = summary
            .get("task_id")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        let agent_id = summary
            .get("agent_id")
            .and_then(|value| value.as_str())
            .map(str::to_owned);
        let Some(tools) = summary.get("tools").and_then(|value| value.as_array()) else {
            continue;
        };
        for tool in tools {
            if tool.get("tool").and_then(|value| value.as_str()) != Some("fs.write") {
                continue;
            }
            if tool.get("status").and_then(|value| value.as_str()) != Some("completed") {
                continue;
            }
            let Some(path) = tool
                .get("arguments")
                .and_then(|value| value.get("path"))
                .and_then(|value| value.as_str())
            else {
                continue;
            };
            let raw = PathBuf::from(path);
            let absolute = if raw.is_absolute() {
                raw
            } else {
                continue; // validated by the tool executor; unverifiable here
            };
            let Ok(canonical) = std::fs::canonicalize(&absolute) else {
                continue;
            };
            if !canonical_roots
                .iter()
                .any(|root| canonical.starts_with(root))
            {
                continue;
            }
            let metadata = std::fs::metadata(&canonical).ok();
            let size = metadata.as_ref().map(|meta| meta.len()).unwrap_or(0);
            let name = canonical
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("fichier")
                .to_owned();
            let media_type = mime_guess::from_path(&canonical)
                .first_or_octet_stream()
                .to_string();
            let path_text = canonical.display().to_string();
            artifacts.push(Artifact {
                id: artifact_id(&execution_id, &path_text),
                name,
                text: looks_textual(&media_type),
                media_type,
                size_bytes: size,
                sha256: sha256_file(&canonical),
                exists: metadata.is_some(),
                status: if metadata.is_some() {
                    "present".to_owned()
                } else {
                    "missing".to_owned()
                },
                path: path_text,
                execution_id: execution_id.clone(),
                mission_id: mission_id.clone(),
                task_id: task_id.clone(),
                agent_id: agent_id.clone(),
                workspace_id: workspace_id.to_owned(),
                created_at,
            });
            if artifacts.len() >= MAX_ARTIFACTS {
                return artifacts;
            }
        }
    }
    artifacts.sort_by_key(|artifact| std::cmp::Reverse(artifact.created_at));
    artifacts
}

pub fn find<'a>(artifacts: &'a [Artifact], id: &str) -> Option<&'a Artifact> {
    artifacts.iter().find(|artifact| artifact.id == id)
}

/// Read a bounded UTF-8 preview of a text artifact.
pub fn read_preview(path: &Path, limit: usize) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let end = bytes.len().min(limit);
    Some(String::from_utf8_lossy(&bytes[..end]).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn execution(workspace: &str, execution_id: &str, path: &str) -> serde_json::Value {
        serde_json::json!({
            "id": execution_id,
            "workspace_id": workspace,
            "agent_id": "agent-1",
            "mission_id": "mission-1",
            "task_id": "task-1",
            "prompt": "write the report",
            "created_at": "2026-11-29T10:00:00Z",
            "messages": [
                { "role": "assistant", "tool_calls": [
                    { "id": "call-1", "name": "fs__write", "arguments": { "path": path, "content": "hello" } }
                ]},
                { "role": "tool", "tool_call_id": "call-1", "content": "{\"ok\":true,\"output\":{\"path\":\"x\"}}" }
            ],
            "status": "completed"
        })
    }

    #[test]
    fn collects_only_confined_written_files() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("report.md");
        std::fs::write(&file, "# rapport\n").unwrap();
        let outside_dir = tempfile::tempdir().unwrap();
        let outside = outside_dir.path().join("secret.txt");
        std::fs::write(&outside, "nope").unwrap();
        let executions = vec![
            execution("ws-1", "exec-1", file.to_str().unwrap()),
            execution("ws-1", "exec-2", outside.to_str().unwrap()),
            execution("ws-2", "exec-3", file.to_str().unwrap()),
        ];
        let artifacts = collect(&executions, &[dir.path().to_path_buf()], "ws-1");
        assert_eq!(artifacts.len(), 1);
        assert_eq!(artifacts[0].name, "report.md");
        assert_eq!(artifacts[0].media_type, "text/markdown");
        assert!(artifacts[0].text);
        assert_eq!(artifacts[0].size_bytes, 10);
        assert!(artifacts[0].sha256.is_some());
        assert_eq!(artifacts[0].mission_id.as_deref(), Some("mission-1"));
    }

    #[test]
    fn failed_writes_are_not_artifacts() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("x.txt");
        std::fs::write(&file, "x").unwrap();
        let mut data = execution("ws-1", "exec-1", file.to_str().unwrap());
        data["messages"][1]["content"] = serde_json::json!("{\"error\":\"denied\"}");
        let artifacts = collect(&[data], &[dir.path().to_path_buf()], "ws-1");
        assert!(artifacts.is_empty());
    }
}
