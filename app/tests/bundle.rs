//! The macOS package (F-O7-mac, F-O11-mac; ADR 0302, 0303, 0308) puts the programs where
//! `paths::Programs` looks for them. The build itself is `app/bundle/build-macos.sh`.

use std::path::{Path, PathBuf};

use ragoxide_app::paths::{LLAMA_SERVER_DIR, MACOS_RESOURCES_DIR, Programs};

fn app_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// The file name of `path` without the target triple the Tauri bundler expects in the
/// source of an `externalBin` (it strips it in the bundle).
fn stem(path: &str) -> &str {
    path.rsplit('/').next().unwrap()
}

/// Lays out a bundle the way the release configuration does and finds every program in
/// it through `Programs`, as the app does from `Contents/MacOS/<executable>`.
#[test]
fn the_release_configuration_puts_the_programs_where_the_app_looks() {
    let release = json(&app_dir().join("bundle").join("tauri.macos-release.json"));
    let bundle = &release["bundle"];
    assert_eq!(bundle["active"], true);

    let root = tempfile::tempdir().unwrap();
    let contents = root.path().join("RagOxide.app").join("Contents");
    let macos = contents.join("MacOS");
    let resources = contents.join(MACOS_RESOURCES_DIR);
    std::fs::create_dir_all(&macos).unwrap();
    // externalBin: next to the executable, under the file name of the source.
    let external: Vec<&str> = bundle["externalBin"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| stem(v.as_str().unwrap()))
        .collect();
    for name in &external {
        std::fs::write(macos.join(name), b"").unwrap();
    }
    // resources: below Contents/Resources at the target path.
    let mut targets = Vec::new();
    for (source, target) in bundle["resources"].as_object().unwrap() {
        let target = target.as_str().unwrap();
        targets.push(target.to_owned());
        if source.ends_with('/') {
            let dir = resources.join(target);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("llama-server"), b"").unwrap();
        } else {
            std::fs::create_dir_all(&resources).unwrap();
            std::fs::write(resources.join(target), b"").unwrap();
        }
    }

    let programs = Programs::for_os(&macos, "macos");
    assert!(programs.parse_worker.is_file(), "{external:?}");
    assert!(
        programs.watchdog.as_deref().unwrap().is_file(),
        "{external:?}"
    );
    assert!(programs.llama_server.is_file(), "{targets:?}");
    // MCP clients start ragoxide-mcp from next to the executable (F-O7-mac, ADR 0248).
    assert!(macos.join("ragoxide-mcp").is_file(), "{external:?}");
    assert!(targets.contains(&format!("{LLAMA_SERVER_DIR}/")));
    assert!(targets.contains(&"THIRD-PARTY-NOTICES.txt".to_owned()));

    // The names are those of the packages that build the programs (on macOS without
    // program suffix).
    assert_eq!(
        external,
        ["kb-parse-worker", "kb-llm-watchdog", "ragoxide-mcp"],
        "kb_parse::worker_file_name, kb_llm::watchdog_file_name, the program of kb-mcp"
    );
}

/// ADR 0302 and 0308: ad-hoc signature and macOS 14 in `tauri.conf.json`; the llama.cpp
/// archive needs 13.3 (`models.toml`), so 14 covers it.
#[test]
fn the_app_is_signed_ad_hoc_for_macos_14() {
    let config = json(&app_dir().join("tauri.conf.json"));
    let macos = &config["bundle"]["macOS"];
    assert_eq!(macos["signingIdentity"], "-");
    assert_eq!(macos["minimumSystemVersion"], "14.0");
    assert!(
        config["bundle"]["targets"]
            .as_array()
            .unwrap()
            .contains(&"app".into())
    );
}

/// The build script takes the runtime that `kb-llm` picks for macOS on arm64 (ADR 0304)
/// and the source folders the release configuration names.
#[test]
fn the_build_script_follows_kb_llm_and_the_release_configuration() {
    let script = std::fs::read_to_string(app_dir().join("bundle").join("build-macos.sh")).unwrap();
    let id = kb_llm::server_runtime_id("macos", "aarch64").unwrap();
    assert!(script.contains(&format!("runtime_id={id}\n")), "{id}");
    assert!(script.contains("target_triple=aarch64-apple-darwin\n"));

    let release = json(&app_dir().join("bundle").join("tauri.macos-release.json"));
    for bin in release["bundle"]["externalBin"].as_array().unwrap() {
        let bin = bin.as_str().unwrap();
        assert!(bin.starts_with("../target/macos-bundle/bin/"), "{bin}");
    }
    for source in release["bundle"]["resources"].as_object().unwrap().keys() {
        assert!(source.starts_with("../target/macos-bundle/"), "{source}");
    }
    assert!(script.contains("\nout=$repo/target/macos-bundle\n"));
}

/// Runs the programs of a built app the way the app finds them (`Programs` from
/// `Contents/MacOS`): the parse worker converts a Markdown file, the watchdog starts
/// `llama-server --version` from `Contents/Resources/llama-server`, and `ragoxide-mcp`
/// answers `initialize`. Needs
/// `RAGOXIDE_TEST_APP_BUNDLE=<path>/RagOxide.app` (after `app/bundle/build-macos.sh`, or
/// in the mounted DMG); otherwise skipped.
#[test]
fn the_programs_of_a_built_app_run_from_the_bundle() {
    let Some(bundle) = std::env::var_os("RAGOXIDE_TEST_APP_BUNDLE") else {
        eprintln!("übersprungen: RAGOXIDE_TEST_APP_BUNDLE nicht gesetzt");
        return;
    };
    let programs = Programs::for_os(&Path::new(&bundle).join("Contents").join("MacOS"), "macos");

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("probe.md");
    std::fs::write(&file, "# Probe\n\nText aus dem Bundle.\n").unwrap();
    let reply = dir.path().join("reply.json");
    // Worker and watchdog end when their standard input ends (ADR 0303); it stays open
    // until they are done.
    let mut worker = std::process::Command::new(&programs.parse_worker)
        .arg(&file)
        .arg(&reply)
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let _lifeline = worker.stdin.take();
    let status = worker.wait().unwrap();
    assert!(status.success(), "{status}");
    let reply = std::fs::read_to_string(&reply).unwrap();
    assert!(reply.contains("Text aus dem Bundle"), "{reply}");

    let mut child = std::process::Command::new(programs.watchdog.as_ref().unwrap())
        .arg(&programs.llama_server)
        .arg("--version")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let _stdin = child.stdin.take();
    let output = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&output.stderr).into_owned()
        + &String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}: {text}", output.status);
    assert!(text.contains("build 12359"), "{text}");

    // ragoxide-mcp answers `initialize` itself while no app serves the channel (F-J15)
    // and ends with code 0 when its standard input ends.
    let mut mcp = std::process::Command::new(
        Path::new(&bundle)
            .join("Contents")
            .join("MacOS")
            .join("ragoxide-mcp"),
    )
    .stdin(std::process::Stdio::piped())
    .stdout(std::process::Stdio::piped())
    .spawn()
    .unwrap();
    {
        use std::io::Write;
        let mut stdin = mcp.stdin.take().unwrap();
        stdin
            .write_all(
                b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\
                  \"protocolVersion\":\"2025-11-25\",\"capabilities\":{},\
                  \"clientInfo\":{\"name\":\"probe\",\"version\":\"1\"}}}\n",
            )
            .unwrap();
    }
    let output = mcp.wait_with_output().unwrap();
    let answer = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{}", output.status);
    assert!(answer.contains("\"serverInfo\""), "{answer}");
}

/// ADR 0315: the build script of llama-server uses the pinned commit, the CMake switches
/// that `models.toml` lists, and no web interface and no TLS.
#[test]
fn the_llama_server_build_follows_models_toml() {
    let script =
        std::fs::read_to_string(app_dir().join("bundle").join("build-llama-server.sh")).unwrap();
    let manifest = std::fs::read_to_string(app_dir().join("..").join("models.toml")).unwrap();

    let in_script: Vec<String> = script
        .split("switches=(\n")
        .nth(1)
        .unwrap()
        .split("\n)")
        .next()
        .unwrap()
        .split_whitespace()
        .map(|s| s.trim_start_matches("-D").to_owned())
        .collect();
    let in_manifest: Vec<String> = manifest
        .split("with these CMake switches")
        .nth(1)
        .unwrap()
        .split("# and only the target")
        .next()
        .unwrap()
        .split_whitespace()
        .filter(|w| w.contains('='))
        .map(str::to_owned)
        .collect();
    assert_eq!(in_script, in_manifest);
    for wanted in [
        "GGML_METAL=ON",
        "LLAMA_BUILD_UI=OFF",
        "LLAMA_USE_PREBUILT_UI=OFF",
        "LLAMA_OPENSSL=OFF",
        "GGML_NATIVE=OFF",
        "CMAKE_OSX_ARCHITECTURES=arm64",
        "CMAKE_OSX_DEPLOYMENT_TARGET=14.0",
    ] {
        assert!(in_script.iter().any(|s| s == wanted), "{wanted}");
    }

    let manifest = kb_core::ModelManifest::from_toml_str(&manifest).unwrap();
    let runtime = kb_llm::server_runtime(&manifest, "macos", "aarch64").unwrap();
    let commit = runtime.source.rsplit('/').next().unwrap();
    assert!(script.contains(&format!("commit={commit}\n")), "{commit}");
    assert!(
        runtime
            .files
            .iter()
            .any(|f| f.path == format!("llama.cpp-{commit}.tar.gz") && f.sha256.is_some())
    );
}

/// The list of files of the `.app` in `app/BERICHT.md` (O23-mac): the table below the
/// heading [`FILE_LIST`] names every program of the release configuration. With
/// `RAGOXIDE_TEST_APP_FILES=<path>/app-files.sha256` of a build, it must hold exactly
/// the files and hashes of that build (copy `app-files.md` of the build into the report).
#[test]
fn the_file_list_in_the_report_names_every_program_and_matches_the_build() {
    const FILE_LIST: &str = "Dateien der `.app` (O23-mac, aktueller Bau";
    let report = std::fs::read_to_string(app_dir().join("BERICHT.md")).unwrap();
    let start = report.find(FILE_LIST).expect("file list in app/BERICHT.md");
    let listed: Vec<(String, String)> = report[start..]
        .lines()
        .skip_while(|line| !line.starts_with('|'))
        .take_while(|line| line.starts_with('|'))
        .skip(2)
        .map(|line| {
            let cells: Vec<&str> = line
                .split('|')
                .map(|c| c.trim().trim_matches('`'))
                .collect();
            (cells[1].to_owned(), cells[3].to_owned())
        })
        .collect();
    let release = json(&app_dir().join("bundle").join("tauri.macos-release.json"));
    for bin in release["bundle"]["externalBin"].as_array().unwrap() {
        let name = format!("Contents/MacOS/{}", stem(bin.as_str().unwrap()));
        assert!(
            listed.iter().any(|(path, _)| *path == name),
            "{name} missing in the file list of app/BERICHT.md"
        );
    }
    let Some(files) = std::env::var_os("RAGOXIDE_TEST_APP_FILES") else {
        eprintln!("Hashes übersprungen: RAGOXIDE_TEST_APP_FILES nicht gesetzt");
        return;
    };
    let built: Vec<(String, String)> = std::fs::read_to_string(files)
        .unwrap()
        .lines()
        .map(|line| {
            let (hash, file) = line.split_once("  ").unwrap();
            (
                file.trim_start_matches("RagOxide.app/").to_owned(),
                hash.to_owned(),
            )
        })
        .collect();
    assert_eq!(
        listed, built,
        "file list of app/BERICHT.md against the build"
    );
}
