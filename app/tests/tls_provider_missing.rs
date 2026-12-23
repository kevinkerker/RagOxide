//! Counter-check of O51 (ADR 0266): without the call at the start, the app's program holds
//! two crypto providers of rustls (`ring` through the index, `aws-lc-rs` through the model
//! hub), and building a TLS configuration without naming one panics. Its own test
//! program, because the default provider is global to the process.

#[test]
fn without_the_call_at_start_building_a_configuration_panics() {
    let result = std::panic::catch_unwind(|| {
        let _ = rustls::ClientConfig::builder();
    });
    assert!(
        result.is_err(),
        "rustls chose a provider by itself; the call at start would not be needed"
    );
}
