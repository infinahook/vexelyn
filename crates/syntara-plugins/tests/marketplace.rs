use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use rand::rngs::OsRng;
use std::path::PathBuf;
use syntara_plugins::manager::{PluginManager, digest_directory};
use syntara_plugins::marketplace::MarketplaceManager;
use syntara_store::Database;

fn package(root: &std::path::Path, name: &str, signing: Option<&SigningKey>) -> PathBuf {
    let dir = root.join("marketplace").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let origin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../plugins/hello");
    std::fs::copy(origin.join("plugin.json"), dir.join("plugin.json")).unwrap();
    std::fs::copy(origin.join("server.py"), dir.join("server.py")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(
            dir.join("server.py"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
    }
    if let Some(signing) = signing {
        let checksum = digest_directory(&dir).unwrap();
        let signature = base64::engine::general_purpose::STANDARD
            .encode(signing.sign(checksum.as_bytes()).to_bytes());
        std::fs::write(dir.join("plugin.sig"), signature).unwrap();
    }
    dir
}

#[tokio::test]
async fn marketplace_installs_only_signed_plugins() {
    let data = std::env::temp_dir().join(format!("syntara-mkt-{}", uuid::Uuid::now_v7()));
    std::fs::create_dir_all(&data).unwrap();
    let signing = SigningKey::generate(&mut OsRng);
    let public = hex::encode(signing.verifying_key().to_bytes());
    let signed_dir = package(&data, "hello-signed", Some(&signing));
    let unsigned_dir = package(&data, "hello-unsigned", None);
    let _ = (signed_dir, unsigned_dir);
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let plugins = std::sync::Arc::new(PluginManager::new(
        db,
        workspace.id.to_string(),
        data.clone(),
    ));
    plugins.trust_key(&public).await.unwrap();
    let marketplace = MarketplaceManager::new(plugins.clone(), &data, true);
    let entries = marketplace.list().await.unwrap();
    assert_eq!(entries.len(), 2);
    assert!(
        entries
            .iter()
            .any(|entry| entry.id == "hello-signed" && entry.signed)
    );
    let installed = marketplace.install("hello-signed").await.unwrap();
    assert!(installed.signed);
    assert!(marketplace.install("hello-unsigned").await.is_err());
    plugins.uninstall(&installed.id).await.unwrap();
    let _ = std::fs::remove_dir_all(data);
}
