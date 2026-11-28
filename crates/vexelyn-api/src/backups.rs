use chrono::Utc;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use vexelyn_domain::error::Result;
use vexelyn_store::Database;

pub struct BackupService {
    db: Database,
    dir: PathBuf,
    max_backups: usize,
}

impl BackupService {
    pub fn new(db: Database, dir: PathBuf, max_backups: u32) -> Self {
        Self {
            db,
            dir,
            max_backups: max_backups.max(1) as usize,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub async fn run_once(&self) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.dir)?;
        let stamp = Utc::now().format("%Y%m%d-%H%M%S-%3f");
        let path = self.dir.join(format!("auto-{stamp}.db"));
        self.db.backup_to(&path).await?;
        self.prune()?;
        Ok(path)
    }

    pub fn list(&self) -> Result<Vec<serde_json::Value>> {
        if !self.dir.exists() {
            return Ok(Vec::new());
        }
        let mut files: Vec<(PathBuf, u64, String)> = Vec::new();
        for item in std::fs::read_dir(&self.dir)? {
            let item = item?;
            let path = item.path();
            if path.extension().and_then(|value| value.to_str()) != Some("db") {
                continue;
            }
            let metadata = item.metadata()?;
            let modified = metadata
                .modified()
                .ok()
                .map(|value| chrono::DateTime::<Utc>::from(value).to_rfc3339())
                .unwrap_or_default();
            files.push((path, metadata.len(), modified));
        }
        files.sort_by(|a, b| b.2.cmp(&a.2));
        Ok(files
            .into_iter()
            .map(|(path, size, modified)| {
                serde_json::json!({
                    "name": path.file_name().and_then(|value| value.to_str()).unwrap_or_default(),
                    "size": size,
                    "modified_at": modified,
                })
            })
            .collect())
    }

    fn prune(&self) -> Result<()> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.dir)?
            .filter_map(|item| item.ok())
            .map(|item| item.path())
            .filter(|path| path.extension().and_then(|value| value.to_str()) == Some("db"))
            .collect();
        files.sort();
        while files.len() > self.max_backups {
            if let Some(oldest) = files.first().cloned() {
                std::fs::remove_file(oldest)?;
                files.remove(0);
            }
        }
        Ok(())
    }

    pub async fn worker_loop(self: Arc<Self>, hours: u64) {
        if hours == 0 {
            return;
        }
        loop {
            tokio::time::sleep(Duration::from_secs(hours.saturating_mul(3600))).await;
            if let Err(error) = self.run_once().await {
                tracing::warn!(%error, "automatic backup failed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn backup_prunes_to_retention() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::connect(&dir.path().join("vexelyn.db"))
            .await
            .unwrap();
        let service = BackupService::new(db, dir.path().join("backups"), 2);
        for _ in 0..3 {
            service.run_once().await.unwrap();
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        let backups = service.list().unwrap();
        assert_eq!(backups.len(), 2);
    }
}
