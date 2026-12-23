//! What depends on the platform: the runtime of `llama-server` in the manifest and the
//! layers on the GPU.

use kb_core::{Error, ModelManifest, Result, RuntimeEntry, RuntimeFile};

/// The runtime of `llama-server` in the manifest per platform, as
/// `(std::env::consts::OS, std::env::consts::ARCH, runtime id)` (ADR 0304). A small table
/// instead of name patterns; a platform without a row has no supported server.
const SERVER_RUNTIMES: [(&str, &str, &str); 2] = [
    ("windows", "x86_64", "llama-server"),
    ("macos", "aarch64", "llama-server-macos-arm64"),
];

/// The id of the `llama-server` runtime in the manifest for the platform `os`/`arch`
/// (values of [`std::env::consts::OS`] and [`std::env::consts::ARCH`]); `None` for a
/// platform without a supported server.
pub fn server_runtime_id(os: &str, arch: &str) -> Option<&'static str> {
    SERVER_RUNTIMES
        .iter()
        .find(|(o, a, _)| *o == os && *a == arch)
        .map(|(_, _, id)| *id)
}

/// The `llama-server` runtime of the manifest for the platform `os`/`arch`.
/// `Error::Config` if the platform has no supported server or the manifest lacks the
/// runtime.
pub fn server_runtime<'a>(
    manifest: &'a ModelManifest,
    os: &str,
    arch: &str,
) -> Result<&'a RuntimeEntry> {
    let id = server_runtime_id(os, arch)
        .ok_or_else(|| Error::Config(format!("no llama-server runtime for {os} {arch}")))?;
    manifest
        .runtimes
        .iter()
        .find(|r| r.id == id)
        .ok_or_else(|| Error::Config(format!("the manifest has no runtime {id}")))
}

/// The `llama-server` runtime of the manifest for the platform this crate is built for.
pub fn server_runtime_for_target(manifest: &ModelManifest) -> Result<&RuntimeEntry> {
    server_runtime(manifest, std::env::consts::OS, std::env::consts::ARCH)
}

/// The program `llama-server` among the files of `runtime`: the file whose last path
/// part is `llama-server` with the program suffix of `os` (`.exe` on Windows). On Windows
/// it lies in the release archive and its path is relative to the folder the archive is
/// unpacked into; on macOS it is the program of the project's own build (ADR 0315) and
/// its path is relative to the folder the build puts it in.
pub fn server_file<'a>(runtime: &'a RuntimeEntry, os: &str) -> Option<&'a RuntimeFile> {
    let name = if os == "windows" {
        "llama-server.exe"
    } else {
        "llama-server"
    };
    runtime
        .files
        .iter()
        .find(|f| f.path.rsplit('/').next() == Some(name))
}

/// The value of `-ngl` and `-ngld` for `os`: all layers on the GPU through Metal on
/// macOS (ADR 0301; `all` is a value `b12359` knows), only the CPU elsewhere (ADR 0160).
/// Depends on the system built for, not on a GPU found at run time (F-F2-mac).
pub(crate) fn gpu_layers(os: &str) -> &'static str {
    if os == "macos" { "all" } else { "0" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_manifest() -> ModelManifest {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../models.toml");
        ModelManifest::from_toml_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    /// F-F12-mac: the archive per platform from the real `models.toml`.
    #[test]
    fn the_runtime_follows_the_platform() {
        let manifest = repo_manifest();
        let windows = server_runtime(&manifest, "windows", "x86_64").unwrap();
        assert_eq!(windows.id, "llama-server");
        assert_eq!(
            server_file(windows, "windows").unwrap().path,
            "llama-server.exe"
        );
        let mac = server_runtime(&manifest, "macos", "aarch64").unwrap();
        assert_eq!(mac.id, "llama-server-macos-arm64");
        assert_eq!(mac.version.as_deref(), Some("b12359"));
        // Windows: the program lies in a release archive of the same runtime, every file
        // with checksum.
        let archive = server_file(windows, "windows")
            .unwrap()
            .archive
            .as_ref()
            .unwrap();
        let asset = windows.files.iter().find(|f| &f.path == archive).unwrap();
        assert!(asset.source.is_some() && asset.sha256.is_some());
        assert!(windows.files.iter().all(|f| f.sha256.is_some()));
        // macOS (ADR 0315): the program of the own build, next to the pinned source
        // archive of the same commit; the program has no checksum (not reproducible).
        let server = server_file(mac, "macos").unwrap();
        assert_eq!(server.path, "llama-server");
        assert!(server.archive.is_none() && server.sha256.is_none());
        assert!(
            mac.source
                .contains("b1b770d90d94cad9e9ea5b993bdbc383a522fb28")
        );
        let source = mac
            .files
            .iter()
            .find(|f| f.path.ends_with(".tar.gz"))
            .unwrap();
        assert!(
            source
                .path
                .contains("b1b770d90d94cad9e9ea5b993bdbc383a522fb28")
        );
        assert!(source.sha256.is_some() && source.size_bytes.is_some());
        // No server for other platforms.
        for (os, arch) in [
            ("macos", "x86_64"),
            ("linux", "x86_64"),
            ("windows", "aarch64"),
        ] {
            assert_eq!(server_runtime_id(os, arch), None);
            assert!(matches!(
                server_runtime(&manifest, os, arch),
                Err(Error::Config(_))
            ));
        }
        // The platform of this build has a server if it is one of the two.
        let target = server_runtime_for_target(&manifest);
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") => assert_eq!(target.unwrap().id, "llama-server"),
            ("macos", "aarch64") => assert_eq!(target.unwrap().id, "llama-server-macos-arm64"),
            _ => assert!(target.is_err()),
        }
    }

    #[test]
    fn a_manifest_without_the_runtime_is_a_config_error() {
        let mut manifest = repo_manifest();
        manifest
            .runtimes
            .retain(|r| r.id != "llama-server-macos-arm64");
        let error = server_runtime(&manifest, "macos", "aarch64").unwrap_err();
        assert!(error.to_string().contains("llama-server-macos-arm64"));
    }

    /// F-F2-mac, ADR 0160: Metal on macOS, CPU only on Windows.
    #[test]
    fn gpu_layers_per_system() {
        assert_eq!(gpu_layers("macos"), "all");
        assert_eq!(gpu_layers("windows"), "0");
    }
}
