//! Local signed marketplace. Packages are directories placed under
//! `<data>/marketplace/<id>` with a `plugin.json` and `plugin.sig`. Installing
//! is explicit and only accepts signed plugins whose publisher key is trusted.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use syntara_domain::error::{Result, SyntaraError};

use crate::manager::{PluginManager, PluginView};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: PathBuf,
    pub signed: bool,
    pub installed: bool,
}

pub struct MarketplaceManager {
    root: PathBuf,
    plugins: Arc<PluginManager>,
}

impl MarketplaceManager {
    pub fn new(plugins: Arc<PluginManager>, data_dir: &Path) -> Self {
        Self {
            root: data_dir.join("marketplace"),
            plugins,
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub async fn list(&self) -> Result<Vec<MarketplaceEntry>> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
        let installed: std::collections::HashSet<String> = self
            .plugins
            .list()
            .await?
            .into_iter()
            .map(|plugin| plugin.name)
            .collect();
        let mut entries = Vec::new();
        for item in std::fs::read_dir(&self.root)? {
            let item = item?;
            if !item.file_type()?.is_dir() {
                continue;
            }
            let path = item.path();
            let manifest = path.join("plugin.json");
            if !manifest.is_file() {
                continue;
            }
            let raw = std::fs::read_to_string(&manifest)?;
            let value: serde_json::Value = match serde_json::from_str(&raw) {
                Ok(value) => value,
                Err(_) => continue,
            };
            let name = value
                .get("name")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned();
            if name.is_empty() {
                continue;
            }
            entries.push(MarketplaceEntry {
                id: item.file_name().to_string_lossy().to_string(),
                name: name.clone(),
                version: value
                    .get("version")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                description: value
                    .get("description")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_owned(),
                signed: path.join("plugin.sig").is_file(),
                installed: installed.contains(&name),
                path,
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    pub async fn install(&self, id: &str) -> Result<PluginView> {
        if id.contains('/') || id.contains('\\') || id.contains("..") {
            return Err(SyntaraError::Validation(
                "invalid marketplace id".to_owned(),
            ));
        }
        let path = self.root.join(id);
        let canonical_root = self.root.canonicalize().map_err(|error| {
            SyntaraError::Validation(format!("marketplace directory is unavailable: {error}"))
        })?;
        let canonical = path.canonicalize().map_err(|error| {
            SyntaraError::Validation(format!("marketplace entry is unavailable: {error}"))
        })?;
        if !canonical.starts_with(&canonical_root) || !canonical.is_dir() {
            return Err(SyntaraError::Forbidden(
                "marketplace entry escapes the marketplace root".to_owned(),
            ));
        }
        let plugin = self.plugins.install(&canonical).await?;
        if !plugin.signed {
            let _ = self.plugins.uninstall(&plugin.id).await;
            return Err(SyntaraError::Forbidden(
                "marketplace requires a signed plugin".to_owned(),
            ));
        }
        Ok(plugin)
    }
}
