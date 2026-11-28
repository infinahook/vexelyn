use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use chrono::Utc;
use rand::RngCore;
use rand::rngs::OsRng;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use vexelyn_domain::error::{Result, VexelynError};
use vexelyn_domain::ids::VaultItemId;
use vexelyn_domain::vault::{VaultItem, VaultState, VaultStatus};
use vexelyn_store::Database;
use vexelyn_store::models::VaultRecord;
use zeroize::Zeroizing;

const SALT_KEY: &str = "vault.salt";
const VERIFIER_KEY: &str = "vault.verifier";
const VERIFIER_AAD: &str = "vexelyn-vault-check-v1";
const LEGACY_VERIFIER_AAD: &str = "syntara-vault-check-v1";

struct VaultStateInternal {
    key: Option<[u8; 32]>,
    last_activity: Instant,
}

pub struct VaultService {
    db: Database,
    state: Arc<RwLock<VaultStateInternal>>,
    auto_lock: Duration,
}

impl VaultService {
    pub fn new(db: Database, auto_lock_minutes: u64) -> Self {
        Self {
            db,
            state: Arc::new(RwLock::new(VaultStateInternal {
                key: None,
                last_activity: Instant::now(),
            })),
            auto_lock: Duration::from_secs(auto_lock_minutes.clamp(1, 1440) * 60),
        }
    }

    async fn salt(&self) -> Result<[u8; 16]> {
        if let Some(value) = self.db.get_setting(SALT_KEY).await? {
            let text = value.as_str().ok_or_else(|| {
                VexelynError::Storage("vault salt setting is not a string".to_owned())
            })?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text)
                .map_err(|_| VexelynError::Storage("vault salt is not valid base64".to_owned()))?;
            if bytes.len() != 16 {
                return Err(VexelynError::Storage(
                    "vault salt has wrong length".to_owned(),
                ));
            }
            let mut salt = [0u8; 16];
            salt.copy_from_slice(&bytes);
            return Ok(salt);
        }
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        self.db
            .set_setting(
                SALT_KEY,
                &serde_json::Value::String(base64::engine::general_purpose::STANDARD.encode(salt)),
            )
            .await?;
        Ok(salt)
    }

    async fn derive_key(passphrase: &str, salt: &[u8; 16]) -> Result<[u8; 32]> {
        if passphrase.chars().count() < 8 {
            return Err(VexelynError::Validation(
                "vault passphrase must contain at least 8 characters".to_owned(),
            ));
        }
        let params = Params::new(19_456, 2, 1, Some(32))
            .map_err(|error| VexelynError::Internal(format!("argon2 params: {error}")))?;
        let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
        let mut key = [0u8; 32];
        argon
            .hash_password_into(passphrase.as_bytes(), salt, &mut key)
            .map_err(|error| VexelynError::Internal(format!("argon2: {error}")))?;
        Ok(key)
    }

    pub async fn is_initialized(&self) -> Result<bool> {
        Ok(self.db.get_setting(VERIFIER_KEY).await?.is_some())
    }

    pub async fn initialize(&self, passphrase: &str) -> Result<()> {
        if self.is_initialized().await? {
            return Err(VexelynError::Conflict(
                "vault is already initialized; unlock it instead".to_owned(),
            ));
        }
        let salt = self.salt().await?;
        let key = Self::derive_key(passphrase, &salt).await?;
        let nonce = random_nonce();
        let ciphertext = encrypt(&key, &nonce, VERIFIER_AAD.as_bytes(), b"vexelyn")?;
        let verifier = base64::engine::general_purpose::STANDARD
            .encode([nonce.as_slice(), ciphertext.as_slice()].concat());
        self.db
            .set_setting(VERIFIER_KEY, &serde_json::Value::String(verifier))
            .await?;
        let mut state = self.state.write().await;
        state.key = Some(key);
        state.last_activity = Instant::now();
        Ok(())
    }

    pub async fn unlock(&self, passphrase: &str) -> Result<()> {
        let verifier = self
            .db
            .get_setting(VERIFIER_KEY)
            .await?
            .ok_or_else(|| VexelynError::Conflict("vault is not initialized".to_owned()))?;
        let encoded = verifier
            .as_str()
            .ok_or_else(|| VexelynError::Storage("vault verifier is invalid".to_owned()))?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(|_| VexelynError::Storage("vault verifier is invalid".to_owned()))?;
        if bytes.len() < 24 + 16 {
            return Err(VexelynError::Storage(
                "vault verifier is invalid".to_owned(),
            ));
        }
        let (nonce_bytes, ciphertext) = bytes.split_at(24);
        let salt = self.salt().await?;
        let key = Self::derive_key(passphrase, &salt).await?;
        let nonce = XNonce::from_slice(nonce_bytes);
        open(&key, nonce, VERIFIER_AAD.as_bytes(), ciphertext)
            .or_else(|_| open(&key, nonce, LEGACY_VERIFIER_AAD.as_bytes(), ciphertext))
            .map_err(|_| VexelynError::Unauthorized("vault passphrase is incorrect".to_owned()))?;
        let mut state = self.state.write().await;
        state.key = Some(key);
        state.last_activity = Instant::now();
        Ok(())
    }

    pub async fn lock(&self) {
        let mut state = self.state.write().await;
        if let Some(mut key) = state.key.take() {
            use zeroize::Zeroize;
            key.zeroize();
        }
    }

    pub async fn is_unlocked(&self) -> bool {
        self.state.read().await.key.is_some()
    }

    async fn ensure_unlocked(&self) -> Result<[u8; 32]> {
        let mut state = self.state.write().await;
        if state.key.is_some() && state.last_activity.elapsed() > self.auto_lock {
            if let Some(mut key) = state.key.take() {
                use zeroize::Zeroize;
                key.zeroize();
            }
        }
        let key = state
            .key
            .as_ref()
            .copied()
            .ok_or_else(|| VexelynError::Unauthorized("vault is locked".to_owned()))?;
        state.last_activity = Instant::now();
        Ok(key)
    }

    pub async fn status(&self) -> Result<VaultStatus> {
        let items = self.db.list_vault_items().await?;
        let state = self.state.read().await;
        Ok(VaultStatus {
            state: if state.key.is_some() {
                VaultState::Unlocked
            } else {
                VaultState::Locked
            },
            items: items.len() as u64,
            auto_lock_minutes: self.auto_lock.as_secs() / 60,
            last_used_at: items.iter().filter_map(|item| item.last_used_at).max(),
        })
    }

    pub async fn put(
        &self,
        workspace_id: &vexelyn_domain::ids::WorkspaceId,
        name: &str,
        kind: &str,
        secret: &str,
        metadata: serde_json::Value,
    ) -> Result<VaultItem> {
        if name.trim().is_empty() {
            return Err(VexelynError::Validation(
                "vault item name is required".to_owned(),
            ));
        }
        if secret.is_empty() {
            return Err(VexelynError::Validation(
                "vault secret cannot be empty".to_owned(),
            ));
        }
        let key = self.ensure_unlocked().await?;
        let id = VaultItemId::new();
        let aad = format!("{id}:{kind}");
        let nonce = random_nonce();
        let ciphertext = encrypt(&key, &nonce, aad.as_bytes(), secret.as_bytes())?;
        let salt = self.salt().await?;
        let now = Utc::now();
        let record = VaultRecord {
            id: id.clone(),
            workspace_id: workspace_id.clone(),
            name: name.to_owned(),
            kind: kind.to_owned(),
            ciphertext,
            nonce: nonce.to_vec(),
            salt: salt.to_vec(),
            metadata: metadata.clone(),
            created_at: now,
            updated_at: now,
            last_used_at: None,
        };
        self.db.put_vault_item(&record).await?;
        self.db
            .log_vault_access(Some(&id), "user", "put", true)
            .await?;
        crate::audit::AuditService::new(self.db.clone())
            .record(
                workspace_id,
                "vault.item_created",
                "user",
                "vault.put",
                Some(&id.to_string()),
                Some("allowed"),
                serde_json::json!({ "name": name, "kind": kind }),
            )
            .await?;
        Ok(VaultItem {
            id,
            workspace_id: workspace_id.clone(),
            name: name.to_owned(),
            kind: kind.to_owned(),
            metadata,
            created_at: now,
            updated_at: now,
            last_used_at: None,
        })
    }

    /// Resolve a secret for an authorized operation. Callers must never place
    /// the returned value in a model prompt, log or SSE event.
    /// Re-encrypt an existing item in place. Used for OAuth token refresh; the
    /// item id and metadata stay stable.
    pub async fn update_secret(
        &self,
        id: &VaultItemId,
        secret: &str,
        actor: &str,
    ) -> Result<VaultItem> {
        if secret.is_empty() {
            return Err(VexelynError::Validation(
                "vault secret cannot be empty".to_owned(),
            ));
        }
        let key = self.ensure_unlocked().await?;
        let mut record = self.db.get_vault_record(id).await?;
        let aad = format!("{}:{}", record.id, record.kind);
        let nonce = random_nonce();
        record.ciphertext = encrypt(&key, &nonce, aad.as_bytes(), secret.as_bytes())?;
        record.nonce = nonce.to_vec();
        record.updated_at = Utc::now();
        self.db.put_vault_item(&record).await?;
        self.db
            .log_vault_access(Some(id), actor, "update", true)
            .await?;
        crate::audit::AuditService::new(self.db.clone())
            .record(
                &record.workspace_id,
                "vault.item_updated",
                actor,
                "vault.update",
                Some(&id.to_string()),
                Some("allowed"),
                serde_json::json!({ "name": record.name, "kind": record.kind }),
            )
            .await?;
        Ok(VaultItem {
            id: record.id,
            workspace_id: record.workspace_id,
            name: record.name,
            kind: record.kind,
            metadata: record.metadata,
            created_at: record.created_at,
            updated_at: record.updated_at,
            last_used_at: record.last_used_at,
        })
    }

    pub async fn reveal(
        &self,
        id: &VaultItemId,
        actor: &str,
        purpose: &str,
    ) -> Result<Zeroizing<String>> {
        let key = self.ensure_unlocked().await?;
        let record = self.db.get_vault_record(id).await?;
        let aad = format!("{}:{}", record.id, record.kind);
        if record.nonce.len() != 24 {
            return Err(VexelynError::Storage(
                "vault nonce has wrong length".to_owned(),
            ));
        }
        let nonce = XNonce::from_slice(&record.nonce);
        let plaintext = open(&key, nonce, aad.as_bytes(), &record.ciphertext)
            .map_err(|_| VexelynError::Internal("vault decryption failed".to_owned()))?;
        let value = String::from_utf8(plaintext)
            .map_err(|_| VexelynError::Internal("vault value is not UTF-8".to_owned()))?;
        self.db.touch_vault_item(id).await?;
        self.db
            .log_vault_access(Some(id), actor, "reveal", true)
            .await?;
        crate::audit::AuditService::new(self.db.clone())
            .record(
                &record.workspace_id,
                "vault.secret_used",
                actor,
                "vault.reveal",
                Some(&id.to_string()),
                Some("allowed"),
                serde_json::json!({ "purpose": purpose, "name": record.name }),
            )
            .await?;
        Ok(Zeroizing::new(value))
    }

    pub async fn list(&self) -> Result<Vec<VaultItem>> {
        self.db.list_vault_items().await
    }

    pub async fn delete(&self, id: &VaultItemId, actor: &str) -> Result<()> {
        let record = self.db.get_vault_record(id).await?;
        self.db.delete_vault_item(id).await?;
        self.db
            .log_vault_access(Some(id), actor, "delete", true)
            .await?;
        crate::audit::AuditService::new(self.db.clone())
            .record(
                &record.workspace_id,
                "vault.item_deleted",
                actor,
                "vault.delete",
                Some(&id.to_string()),
                Some("allowed"),
                serde_json::json!({ "name": record.name }),
            )
            .await?;
        Ok(())
    }
}

fn random_nonce() -> [u8; 24] {
    let mut nonce = [0u8; 24];
    OsRng.fill_bytes(&mut nonce);
    nonce
}

fn encrypt(key: &[u8; 32], nonce: &[u8; 24], aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    cipher
        .encrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| VexelynError::Internal("vault encryption failed".to_owned()))
}

fn open(key: &[u8; 32], nonce: &XNonce, aad: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| VexelynError::Unauthorized("vault authentication failed".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn vault_encrypts_and_requires_the_right_passphrase() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let vault = VaultService::new(db, 15);
        vault.initialize("correct horse battery").await.unwrap();
        let item = vault
            .put(
                &workspace.id,
                "OpenAI",
                "api_key",
                "sk-secret-value",
                serde_json::json!({}),
            )
            .await
            .unwrap();
        let value = vault.reveal(&item.id, "test", "unit").await.unwrap();
        assert_eq!(value.as_str(), "sk-secret-value");
        vault.lock().await;
        assert!(vault.reveal(&item.id, "test", "unit").await.is_err());
        assert!(vault.unlock("wrong password").await.is_err());
        vault.unlock("correct horse battery").await.unwrap();
        assert!(vault.reveal(&item.id, "test", "unit").await.is_ok());
    }

    #[tokio::test]
    async fn stored_ciphertext_does_not_contain_plaintext() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let vault = VaultService::new(db.clone(), 15);
        vault.initialize("correct horse battery").await.unwrap();
        let item = vault
            .put(
                &workspace.id,
                "K",
                "api_key",
                "PLAINTEXT-UNIQUE",
                serde_json::json!({}),
            )
            .await
            .unwrap();
        let record = db.get_vault_record(&item.id).await.unwrap();
        assert!(
            !record
                .ciphertext
                .windows(16)
                .any(|w| w == b"PLAINTEXT-UNIQUE")
        );
    }

    #[tokio::test]
    async fn empty_secret_is_rejected() {
        let db = Database::connect_memory().await.unwrap();
        let workspace = db.ensure_workspace("Test").await.unwrap();
        let vault = VaultService::new(db, 15);
        vault.initialize("correct horse battery").await.unwrap();
        assert!(
            vault
                .put(&workspace.id, "K", "api_key", "", serde_json::json!({}))
                .await
                .is_err()
        );
    }
}
