//! The default crypto provider of rustls (ADR 0266, O51): after the start of the app a
//! TLS configuration can be built without naming a provider.

#[test]
fn a_client_configuration_builds_after_the_start() {
    ragoxide_app::install_crypto_provider();
    let provider = rustls::crypto::CryptoProvider::get_default().expect("default provider");
    assert!(
        provider
            .cipher_suites
            .iter()
            .any(|suite| format!("{suite:?}").contains("TLS13")),
        "aws-lc-rs offers TLS 1.3 suites"
    );
    let config = rustls::ClientConfig::builder()
        .with_root_certificates(rustls::RootCertStore::empty())
        .with_no_client_auth();
    assert!(!config.alpn_protocols.iter().any(Vec::is_empty));
}
