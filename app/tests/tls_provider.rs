//! The default crypto provider of rustls (ADR 0266, O51): after the start of the app
//! (`wiring::wire`, which `run` uses) a TLS configuration can be built without naming a
//! provider. Its own test program, because the default provider is global to the process.

mod common;

use ragoxide_app::wiring::{Components, wire};

#[tokio::test(flavor = "multi_thread")]
async fn a_client_configuration_builds_after_the_start() {
    let root = tempfile::tempdir().unwrap();
    let models = common::test_models_in(root.path(), 768);
    let wired = wire(
        common::config(&root.path().join("data"), &models.manifest, None),
        Components::default(),
        common::no_events(),
    )
    .await
    .unwrap();
    let result = std::panic::catch_unwind(|| {
        rustls::ClientConfig::builder()
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth()
    });
    assert!(
        result.is_ok(),
        "no default provider after the start: wire must install one"
    );
    let provider = rustls::crypto::CryptoProvider::get_default().expect("default provider");
    assert!(
        provider
            .cipher_suites
            .iter()
            .any(|suite| format!("{suite:?}").contains("TLS13"))
    );
    wired.shutdown().await;
}
