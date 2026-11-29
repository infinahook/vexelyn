//! Local and remote signed marketplace. Remote catalogues only list signed
//! plugin archives; installation still goes through checksum, Ed25519 trust and
//! the plugin sandbox.

use flate2::read::GzDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_runtime::tools::build_pinned_client;

use crate::manager::{PluginManager, PluginView};

const MAX_CATALOG_BYTES: usize = 1024 * 1024;
const MAX_ARCHIVE_BYTES: usize = 20 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 50 * 1024 * 1024;
const MAX_ENTRIES: usize = 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub path: Option<PathBuf>,
    pub url: Option<String>,
    pub remote: bool,
    pub signed: bool,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RemoteEntry {
    id: String,
    name: String,
    version: String,
    #[serde(default)]
    description: String,
    url: String,
    sha256: String,
}

pub struct MarketplaceManager {
    root: PathBuf,
    plugins: Arc<PluginManager>,
    allow_private: bool,
    remote: RwLock<Vec<RemoteEntry>>,
}

impl MarketplaceManager {
    pub fn new(plugins: Arc<PluginManager>, data_dir: &Path, allow_private: bool) -> Self {
        Self {
            root: data_dir.join("marketplace"),
            plugins,
            allow_private,
            remote: RwLock::new(Vec::new()),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub async fn list(&self) -> Result<Vec<MarketplaceEntry>> {
        let installed: std::collections::HashSet<String> = self
            .plugins
            .list()
            .await?
            .into_iter()
            .map(|plugin| plugin.name)
            .collect();
        let mut entries = self.local_entries(&installed)?;
        for remote in self.remote.read().await.iter() {
            entries.push(MarketplaceEntry {
                id: remote.id.clone(),
                name: remote.name.clone(),
                version: remote.version.clone(),
                description: remote.description.clone(),
                path: None,
                url: Some(remote.url.clone()),
                remote: true,
                signed: true,
                installed: installed.contains(&remote.name),
            });
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    fn local_entries(
        &self,
        installed: &std::collections::HashSet<String>,
    ) -> Result<Vec<MarketplaceEntry>> {
        if !self.root.exists() {
            return Ok(Vec::new());
        }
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
                path: Some(path.clone()),
                url: None,
                remote: false,
                signed: path.join("plugin.sig").is_file(),
                installed: installed.contains(&name),
            });
        }
        Ok(entries)
    }

    pub async fn refresh_catalog(&self, url: &str) -> Result<usize> {
        let (client, url) = build_pinned_client(url, self.allow_private).await?;
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|error| VexelynError::Tool(format!("catalog request failed: {error}")))?;
        if !response.status().is_success() {
            return Err(VexelynError::Tool(format!(
                "catalog returned HTTP {}",
                response.status()
            )));
        }
        let signature = response
            .headers()
            .get("x-vexelyn-signature")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| {
                VexelynError::Forbidden(
                    "remote catalog requires an X-Vexelyn-Signature header".to_owned(),
                )
            })?;
        let bytes = response
            .bytes()
            .await
            .map_err(|error| VexelynError::Tool(format!("catalog read failed: {error}")))?;
        if bytes.len() > MAX_CATALOG_BYTES {
            return Err(VexelynError::Validation("catalog exceeds 1 MiB".to_owned()));
        }
        self.plugins
            .verify_external(&bytes, signature.trim())
            .await
            .map_err(|error| {
                VexelynError::Forbidden(format!("catalog signature rejected: {error}"))
            })?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|error| VexelynError::Validation(format!("invalid catalog JSON: {error}")))?;
        if let Some(revocations) = value.get("revocations") {
            if let Some(keys) = revocations.get("keys").and_then(|value| value.as_array()) {
                for key in keys.iter().filter_map(|value| value.as_str()) {
                    self.plugins.revoke_key(key).await?;
                }
            }
            if let Some(checksums) = revocations
                .get("checksums")
                .and_then(|value| value.as_array())
            {
                for checksum in checksums.iter().filter_map(|value| value.as_str()) {
                    self.plugins.revoke_checksum(checksum).await?;
                }
            }
        }
        let raw_entries = value
            .get("plugins")
            .and_then(|value| value.as_array())
            .cloned()
            .or_else(|| value.as_array().cloned())
            .ok_or_else(|| {
                VexelynError::Validation("catalog must be an array or {plugins:[...]}".to_owned())
            })?;
        let mut entries = Vec::new();
        for raw in raw_entries {
            let entry: RemoteEntry = serde_json::from_value(raw).map_err(|error| {
                VexelynError::Validation(format!("invalid catalog entry: {error}"))
            })?;
            validate_remote_entry(&entry)?;
            entries.push(entry);
        }
        let count = entries.len();
        *self.remote.write().await = entries;
        Ok(count)
    }

    pub async fn install(&self, id: &str) -> Result<PluginView> {
        if id.contains('/') || id.contains('\\') || id.contains("..") {
            return Err(VexelynError::Validation(
                "invalid marketplace id".to_owned(),
            ));
        }
        let local = self.root.join(id);
        if local.exists() {
            let canonical_root = self.root.canonicalize().map_err(|error| {
                VexelynError::Validation(format!("marketplace directory is unavailable: {error}"))
            })?;
            let canonical = local.canonicalize().map_err(|error| {
                VexelynError::Validation(format!("marketplace entry is unavailable: {error}"))
            })?;
            if !canonical.starts_with(&canonical_root) || !canonical.is_dir() {
                return Err(VexelynError::Forbidden(
                    "marketplace entry escapes the marketplace root".to_owned(),
                ));
            }
            let plugin = self.plugins.install(&canonical).await?;
            if !plugin.signed {
                let _ = self.plugins.uninstall(&plugin.id).await;
                return Err(VexelynError::Forbidden(
                    "marketplace requires a signed plugin".to_owned(),
                ));
            }
            return Ok(plugin);
        }
        let remote = self
            .remote
            .read()
            .await
            .iter()
            .find(|entry| entry.id == id)
            .cloned()
            .ok_or_else(|| VexelynError::NotFound(format!("marketplace entry {id}")))?;
        self.install_remote(&remote).await
    }

    async fn install_remote(&self, entry: &RemoteEntry) -> Result<PluginView> {
        let (client, url) = build_pinned_client(&entry.url, self.allow_private).await?;
        let response = client
            .get(url)
            .send()
            .await
            .map_err(|error| VexelynError::Tool(format!("plugin download failed: {error}")))?;
        if !response.status().is_success() {
            return Err(VexelynError::Tool(format!(
                "plugin download returned HTTP {}",
                response.status()
            )));
        }
        let bytes = response
            .bytes()
            .await
            .map_err(|error| VexelynError::Tool(format!("plugin download read failed: {error}")))?;
        if bytes.len() > MAX_ARCHIVE_BYTES {
            return Err(VexelynError::Validation(
                "plugin archive exceeds 20 MiB".to_owned(),
            ));
        }
        let digest = hex::encode(Sha256::digest(&bytes));
        if digest != entry.sha256.to_ascii_lowercase() {
            return Err(VexelynError::Forbidden(
                "plugin archive checksum does not match the catalog".to_owned(),
            ));
        }
        let temp = self
            .root
            .parent()
            .unwrap_or(&self.root)
            .join(format!("marketplace-tmp-{}", uuid::Uuid::now_v7()));
        tokio::fs::create_dir_all(&temp).await?;
        extract_archive(&bytes, &temp)?;
        let plugin_dir = find_plugin_dir(&temp).ok_or_else(|| {
            VexelynError::Validation("archive does not contain plugin.json".to_owned())
        })?;
        let result = self.plugins.install(&plugin_dir).await;
        let _ = tokio::fs::remove_dir_all(&temp).await;
        let plugin = result?;
        if !plugin.signed {
            let _ = self.plugins.uninstall(&plugin.id).await;
            return Err(VexelynError::Forbidden(
                "remote marketplace requires a signed plugin".to_owned(),
            ));
        }
        Ok(plugin)
    }
}

fn validate_remote_entry(entry: &RemoteEntry) -> Result<()> {
    if entry.id.is_empty()
        || !entry
            .id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(VexelynError::Validation("invalid catalog id".to_owned()));
    }
    if entry.name.trim().is_empty() || entry.version.trim().is_empty() {
        return Err(VexelynError::Validation(
            "catalog entry name/version required".to_owned(),
        ));
    }
    if entry.sha256.len() != 64 || hex::decode(&entry.sha256).is_err() {
        return Err(VexelynError::Validation(
            "catalog sha256 must be 64 hex characters".to_owned(),
        ));
    }
    let url = url::Url::parse(&entry.url)
        .map_err(|_| VexelynError::Validation("catalog URL is invalid".to_owned()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(VexelynError::Validation(
            "catalog URL must use http or https".to_owned(),
        ));
    }
    Ok(())
}

/// Package a validated plugin directory as a deterministic tar.gz archive and
/// return its SHA-256. Only regular files are included; the directory is
/// re-validated before packaging.
pub fn package_directory(directory: &Path, output: &Path) -> Result<String> {
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    let canonical = directory.canonicalize().map_err(|error| {
        VexelynError::Validation(format!("cannot access plugin directory: {error}"))
    })?;
    crate::manager::digest_directory(&canonical)?;
    let mut files = Vec::new();
    collect_files(&canonical, &canonical, &mut files)?;
    files.sort();
    let output_canonical = output.to_path_buf();
    files.retain(|(_, absolute)| absolute != &output_canonical);
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = std::fs::File::create(output)?;
    let encoder = GzEncoder::new(file, Compression::default());
    let mut archive = tar::Builder::new(encoder);
    for (relative, absolute) in &files {
        let metadata = std::fs::metadata(absolute)?;
        if !metadata.is_file() || metadata.len() > MAX_ARCHIVE_BYTES as u64 {
            continue;
        }
        let _ = metadata;
        let mut handle = std::fs::File::open(absolute)?;
        archive.append_file(relative, &mut handle)?;
    }
    let encoder = archive.into_inner()?;
    encoder
        .finish()
        .map_err(|error| VexelynError::Storage(format!("cannot write package: {error}")))?;
    let mut hasher = Sha256::new();
    hasher.update(std::fs::read(output)?);
    Ok(hex::encode(hasher.finalize()))
}

fn collect_files(
    root: &Path,
    current: &Path,
    files: &mut Vec<(String, std::path::PathBuf)>,
) -> Result<()> {
    for entry in std::fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = std::fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(VexelynError::Forbidden(
                "plugin packages cannot contain symlinks".to_owned(),
            ));
        }
        if metadata.is_dir() {
            collect_files(root, &path, files)?;
        } else if metadata.is_file() {
            let relative = path
                .strip_prefix(root)
                .map_err(|_| VexelynError::Validation("invalid plugin path".to_owned()))?
                .to_string_lossy()
                .to_string();
            files.push((relative, path));
        }
    }
    Ok(())
}

fn extract_archive(bytes: &[u8], target: &Path) -> Result<()> {
    let decoder = GzDecoder::new(bytes);
    let mut archive = tar::Archive::new(decoder);
    let mut entries = 0usize;
    let mut total = 0u64;
    for entry in archive
        .entries()
        .map_err(|error| VexelynError::Validation(format!("invalid archive: {error}")))?
    {
        let mut entry = entry
            .map_err(|error| VexelynError::Validation(format!("invalid archive entry: {error}")))?;
        entries += 1;
        if entries > MAX_ENTRIES {
            return Err(VexelynError::Validation(
                "archive has too many entries".to_owned(),
            ));
        }
        let kind = entry.header().entry_type();
        if kind.is_symlink() || kind.is_hard_link() {
            return Err(VexelynError::Forbidden(
                "archive contains a link".to_owned(),
            ));
        }
        let path = entry
            .path()
            .map_err(|error| VexelynError::Validation(format!("invalid archive path: {error}")))?
            .to_path_buf();
        if path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        }) {
            return Err(VexelynError::Forbidden(
                "archive path escapes the extraction directory".to_owned(),
            ));
        }
        let size = entry.size();
        total = total.saturating_add(size);
        if total > MAX_EXTRACTED_BYTES {
            return Err(VexelynError::Validation(
                "archive expands beyond 50 MiB".to_owned(),
            ));
        }
        let unpacked = entry
            .unpack_in(target)
            .map_err(|error| VexelynError::Validation(format!("cannot extract: {error}")))?;
        if !unpacked {
            return Err(VexelynError::Forbidden(
                "archive entry escaped the extraction directory".to_owned(),
            ));
        }
    }
    Ok(())
}

fn find_plugin_dir(root: &Path) -> Option<PathBuf> {
    if root.join("plugin.json").is_file() {
        return Some(root.to_path_buf());
    }
    for item in std::fs::read_dir(root).ok()? {
        let item = item.ok()?;
        if item.file_type().ok()?.is_dir() && item.path().join("plugin.json").is_file() {
            return Some(item.path());
        }
    }
    None
}

#[cfg(test)]
mod package_tests {
    use super::*;

    #[test]
    fn packages_a_valid_plugin_and_matches_its_checksum() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("plugin.json"),
            serde_json::to_string(&serde_json::json!({
                "name": "echo-plugin", "version": "1.0.0", "entrypoint": "main.js",
                "permissions": ["filesystem:read"], "protocol": "mcp-stdio"
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(dir.path().join("main.js"), "console.log('demo');\n").unwrap();
        std::fs::write(dir.path().join("plugin.sig"), "signature").unwrap();
        let output = dir.path().join("dist").join("echo-plugin.tar.gz");
        let digest = package_directory(dir.path(), &output).unwrap();
        assert_eq!(digest.len(), 64);
        let bytes = std::fs::read(&output).unwrap();
        assert_eq!(
            digest,
            hex::encode(sha2::Sha256::digest(&bytes)),
            "returned checksum must match the archive"
        );
        let extracted = tempfile::tempdir().unwrap();
        extract_archive(&bytes, extracted.path()).unwrap();
        let packaged = find_plugin_dir(extracted.path()).expect("plugin.json in archive");
        assert!(packaged.join("main.js").exists());
        assert!(packaged.join("plugin.sig").exists());
    }

    #[test]
    fn refuses_symlinks_and_invalid_manifests() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("plugin.json"),
            serde_json::to_string(&serde_json::json!({
                "name": "echo-plugin", "version": "1.0.0", "entrypoint": "main.js",
                "protocol": "mcp-stdio"
            }))
            .unwrap(),
        )
        .unwrap();
        std::fs::write(dir.path().join("main.js"), "x").unwrap();
        std::os::unix::fs::symlink(dir.path().join("main.js"), dir.path().join("link.js")).unwrap();
        let error = package_directory(dir.path(), &dir.path().join("out.tar.gz")).unwrap_err();
        assert!(error.to_string().contains("symlink"), "{error}");

        std::fs::remove_file(dir.path().join("link.js")).unwrap();
        std::fs::write(dir.path().join("plugin.json"), "{}").unwrap();
        assert!(package_directory(dir.path(), &dir.path().join("out2.tar.gz")).is_err());
    }
}
