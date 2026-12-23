//! One version for the workspace and the app (F-O11, O29).

#[test]
fn the_tauri_configuration_has_the_workspace_version() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tauri.conf.json");
    let config: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(config["version"], env!("CARGO_PKG_VERSION"));
}
