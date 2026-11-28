use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use rand::rngs::OsRng;
use std::path::PathBuf;
use syntara_plugins::manager::{PluginManager, digest_directory};
use syntara_store::Database;

fn example_source() -> PathBuf {
    let source = std::env::temp_dir().join(format!("syntara-signed-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&source).unwrap();
    let origin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/hello");
    std::fs::copy(origin.join("plugin.json"), source.join("plugin.json")).unwrap();
    std::fs::copy(origin.join("server.py"), source.join("server.py")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            source.join("server.py"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    source
}

#[tokio::test]
async fn signed_plugin_requires_and_verifies_a_trusted_key() {
    let source = example_source();
    let signing = SigningKey::generate(&mut OsRng);
    let public = hex::encode(signing.verifying_key().to_bytes());
    let checksum = digest_directory(&source).unwrap();
    let signature = base64::engine::general_purpose::STANDARD
        .encode(signing.sign(checksum.as_bytes()).to_bytes());
    std::fs::write(source.join("plugin.sig"), signature).unwrap();

    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let data_dir =
        std::env::temp_dir().join(format!("syntara-signed-data-{}", uuid::Uuid::now_v7()));
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());

    let error = manager.install(&source).await.unwrap_err();
    assert!(error.to_string().contains("trusted"));

    manager.trust_key(&public).await.unwrap();
    let plugin = manager.install(&source).await.unwrap();
    assert!(plugin.signed);
    assert_eq!(plugin.signer.as_deref(), Some(public.as_str()));

    manager.uninstall(&plugin.id).await.unwrap();
    let _ = std::fs::remove_dir_all(source);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[tokio::test]
async fn tampered_signature_is_rejected() {
    let source = example_source();
    let signing = SigningKey::generate(&mut OsRng);
    let public = hex::encode(signing.verifying_key().to_bytes());
    let checksum = digest_directory(&source).unwrap();
    let signature = base64::engine::general_purpose::STANDARD
        .encode(signing.sign(checksum.as_bytes()).to_bytes());
    std::fs::write(source.join("plugin.sig"), format!("{signature}\ninvalid")).unwrap();

    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let data_dir =
        std::env::temp_dir().join(format!("syntara-signed-data-{}", uuid::Uuid::now_v7()));
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());
    manager.trust_key(&public).await.unwrap();
    assert!(manager.install(&source).await.is_err());

    let _ = std::fs::remove_dir_all(source);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[tokio::test]
async fn revoked_signer_cannot_start_an_installed_plugin() {
    let source = example_source();
    let signing = SigningKey::generate(&mut OsRng);
    let public = hex::encode(signing.verifying_key().to_bytes());
    let checksum = digest_directory(&source).unwrap();
    let signature = base64::engine::general_purpose::STANDARD
        .encode(signing.sign(checksum.as_bytes()).to_bytes());
    std::fs::write(source.join("plugin.sig"), signature).unwrap();
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let data_dir = std::env::temp_dir().join(format!("syntara-revoked-{}", uuid::Uuid::now_v7()));
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());
    manager.trust_key(&public).await.unwrap();
    let plugin = manager.install(&source).await.unwrap();
    manager.enable(&plugin.id).await.unwrap();
    manager.revoke_key(&public).await.unwrap();
    let error = manager.start(&plugin.id).await.unwrap_err();
    assert!(error.to_string().contains("revoked"));
    assert!(manager.trust_key(&public).await.is_err());
    manager.uninstall(&plugin.id).await.unwrap();
    let _ = std::fs::remove_dir_all(source);
    let _ = std::fs::remove_dir_all(data_dir);
}

#[tokio::test]
async fn revoked_artifact_cannot_install_or_start() {
    let source = example_source();
    let signing = SigningKey::generate(&mut OsRng);
    let public = hex::encode(signing.verifying_key().to_bytes());
    let checksum = digest_directory(&source).unwrap();
    let signature = base64::engine::general_purpose::STANDARD
        .encode(signing.sign(checksum.as_bytes()).to_bytes());
    std::fs::write(source.join("plugin.sig"), signature).unwrap();
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let data_dir =
        std::env::temp_dir().join(format!("syntara-revoked-sum-{}", uuid::Uuid::now_v7()));
    let manager = PluginManager::new(db, workspace.id.to_string(), data_dir.clone());
    manager.trust_key(&public).await.unwrap();
    let plugin = manager.install(&source).await.unwrap();
    manager.enable(&plugin.id).await.unwrap();
    manager.revoke_checksum(&plugin.checksum).await.unwrap();
    assert!(manager.start(&plugin.id).await.is_err());
    assert!(manager.install(&source).await.is_err());
    manager.unrevoke_checksum(&plugin.checksum).await.unwrap();
    manager.uninstall(&plugin.id).await.unwrap();
    let _ = std::fs::remove_dir_all(source);
    let _ = std::fs::remove_dir_all(data_dir);
}
