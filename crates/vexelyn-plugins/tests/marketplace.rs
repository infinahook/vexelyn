use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use rand::rngs::OsRng;
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use vexelyn_plugins::manager::{PluginManager, digest_directory};
use vexelyn_plugins::marketplace::MarketplaceManager;
use vexelyn_store::Database;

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
    let data = std::env::temp_dir().join(format!("vexelyn-mkt-{}", uuid::Uuid::now_v7()));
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

#[tokio::test]
async fn remote_catalog_requires_a_trusted_signature() {
    let signing = SigningKey::generate(&mut OsRng);
    let public = hex::encode(signing.verifying_key().to_bytes());
    let catalog = br#"{"plugins":[{"id":"hello","name":"hello","version":"0.1.0","description":"remote","url":"http://127.0.0.1:9/hello.tar.gz","sha256":"0000000000000000000000000000000000000000000000000000000000000000"}],"revocations":{"checksums":["1111111111111111111111111111111111111111111111111111111111111111"]}}"#;
    let signature =
        base64::engine::general_purpose::STANDARD.encode(signing.sign(catalog).to_bytes());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let signature_header = signature.clone();
    let body = catalog.to_vec();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0u8; 2048];
        let _ = socket.read(&mut buffer).await.unwrap();
        let response = format!(
            "HTTP/1.1 200 OK\r\nX-Vexelyn-Signature: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            signature_header,
            body.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        socket.write_all(&body).await.unwrap();
    });
    let data = std::env::temp_dir().join(format!("vexelyn-mkt-remote-{}", uuid::Uuid::now_v7()));
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let plugins = std::sync::Arc::new(PluginManager::new(
        db,
        workspace.id.to_string(),
        data.clone(),
    ));
    plugins.trust_key(&public).await.unwrap();
    let marketplace = MarketplaceManager::new(plugins.clone(), &data, true);
    let count = marketplace
        .refresh_catalog(&format!("http://127.0.0.1:{port}/catalog.json"))
        .await
        .unwrap();
    assert_eq!(count, 1);
    assert!(
        marketplace
            .list()
            .await
            .unwrap()
            .iter()
            .any(|entry| entry.id == "hello")
    );
    let revoked = plugins.revoked_checksums().await;
    assert!(
        revoked.contains(
            &"1111111111111111111111111111111111111111111111111111111111111111".to_owned()
        )
    );
    server.await.unwrap();
    let _ = std::fs::remove_dir_all(data);
}

#[tokio::test]
async fn remote_catalog_without_signature_is_rejected() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let body = br#"{"plugins":[]}"#.to_vec();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buffer = [0u8; 2048];
        let _ = socket.read(&mut buffer).await.unwrap();
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        socket.write_all(response.as_bytes()).await.unwrap();
        socket.write_all(&body).await.unwrap();
    });
    let data = std::env::temp_dir().join(format!("vexelyn-mkt-unsigned-{}", uuid::Uuid::now_v7()));
    let db = Database::connect_memory().await.unwrap();
    let workspace = db.ensure_workspace("Test").await.unwrap();
    let plugins = std::sync::Arc::new(PluginManager::new(
        db,
        workspace.id.to_string(),
        data.clone(),
    ));
    let marketplace = MarketplaceManager::new(plugins.clone(), &data, true);
    assert!(
        marketplace
            .refresh_catalog(&format!("http://127.0.0.1:{port}/catalog.json"))
            .await
            .is_err()
    );
    server.await.unwrap();
    let _ = std::fs::remove_dir_all(data);
}
