//! Helpers of the tests over the real wiring: a test manifest over the small test models
//! of package C, an offline package with them, and the stand-in for `llama-server`
//! (F-O14).

#![allow(dead_code)]

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ragoxide_app::backend::EventSink;
use ragoxide_app::paths::{AppPaths, Programs};
use ragoxide_app::wiring::WiringConfig;
use sha2::{Digest, Sha256};

/// Variable naming the stand-in for `llama-server` (`kb-llm-fake-server`), F-O14. The CI
/// builds it with `cargo build -p kb-llm --bin kb-llm-fake-server` and sets the variable.
pub const FAKE_SERVER_VARIABLE: &str = "RAGOXIDE_TEST_FAKE_LLAMA_SERVER";

/// Id of the test answer model.
pub const GENERATOR_ID: &str = "test-generator";

/// Writes a line past the output capture of the test harness.
pub fn report(text: &str) {
    let _ = writeln!(std::io::stderr(), "{text}");
}

/// The stand-in for `llama-server`, or `None` with a visible note.
pub fn fake_server(test: &str) -> Option<PathBuf> {
    match std::env::var_os(FAKE_SERVER_VARIABLE) {
        Some(path) => Some(PathBuf::from(path)),
        None => {
            report(&format!(
                "übersprungen: {test} braucht die Variable {FAKE_SERVER_VARIABLE} (kb-llm-fake-server)"
            ));
            None
        }
    }
}

/// The small test models of package C.
pub fn test_models() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kb-models/testdata/models")
}

/// A file of the offline package: source, entry id and path in the entry.
struct PackageFile {
    source: PathBuf,
    id: &'static str,
    path: &'static str,
}

/// Parser roles with their test ids; the files are stand-ins that only the parser
/// would read.
const PARSER_MODELS: [(&str, &str); 4] = [
    ("layout", "test-layout"),
    ("table_structure", "test-tables"),
    ("ocr_detection", "test-ocr-detection"),
    ("ocr_recognition", "test-ocr-recognition"),
];

fn package_files(root: &Path, generator_model: &Path) -> Vec<PackageFile> {
    let models = test_models();
    let mut files: Vec<PackageFile> = PARSER_MODELS
        .iter()
        .map(|(role, id)| {
            let source = root.join(format!("{id}.onnx"));
            std::fs::write(&source, format!("stand-in for the {role} model")).unwrap();
            PackageFile {
                source,
                id,
                path: "model.onnx",
            }
        })
        .collect();
    files.extend([
        PackageFile {
            source: models.join("tiny-embedding/model.onnx"),
            id: "embeddinggemma-2",
            path: "model.onnx",
        },
        PackageFile {
            source: models.join("tiny-embedding/model.onnx_data"),
            id: "embeddinggemma-2",
            path: "model.onnx_data",
        },
        PackageFile {
            source: models.join("tiny-embedding/tokenizer.json"),
            id: "embeddinggemma-2",
            path: "tokenizer.json",
        },
        PackageFile {
            source: models.join("tiny-reranker/model.onnx"),
            id: "bge-reranker-v2-m3",
            path: "model.onnx",
        },
        PackageFile {
            source: models.join("tiny-reranker/tokenizer.json"),
            id: "bge-reranker-v2-m3",
            path: "tokenizer.json",
        },
        PackageFile {
            source: generator_model.to_path_buf(),
            id: GENERATOR_ID,
            path: "model.gguf",
        },
    ]);
    files
}

fn file_line(file: &PackageFile) -> String {
    let bytes = std::fs::read(&file.source).expect("test model file");
    let sha = Sha256::digest(&bytes);
    let hex: String = sha.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "[[models.files]]\npath = \"{}\"\nsha256 = \"{hex}\"\nsize_bytes = {}\n",
        file.path,
        bytes.len()
    )
}

/// A test setup: manifest over the test models (ids of the real models, so the format
/// table of package C applies) with `dimension`, and an offline package in `root`.
pub struct TestModels {
    /// Text of the test manifest.
    pub manifest: String,
    /// The offline package (`<id>/<path>`).
    pub package: PathBuf,
}

/// Writes the offline package below `root` and returns it with the test manifest.
pub fn test_models_in(root: &Path, dimension: u32) -> TestModels {
    std::fs::create_dir_all(root).unwrap();
    let generator_model = root.join("generator-model.gguf");
    std::fs::write(&generator_model, b"stand-in model for kb-llm-fake-server").unwrap();
    let files = package_files(root, &generator_model);
    let package = root.join("Offline-Paket");
    for file in &files {
        let target = package.join(file.id).join(file.path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&file.source, &target).unwrap();
    }
    let lines = |id: &str| -> String {
        files
            .iter()
            .filter(|f| f.id == id)
            .map(file_line)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let manifest = format!(
        r#"schema_version = 5

[[models]]
id = "embeddinggemma-2"
name = "test embedding"
role = "embedding"
tiers = ["supported", "below_minimum"]
preference = 1
dimension = {dimension}
license = "FSL-1.1-ALv2"
source = "test"

{embedding}
[[models]]
id = "bge-reranker-v2-m3"
name = "test reranker"
role = "reranker"
tiers = ["supported"]
preference = 1
min_relevance = 0.2
license = "FSL-1.1-ALv2"
source = "test"

{reranker}
[[models]]
id = "{GENERATOR_ID}"
name = "test answer model"
role = "generator"
level = "fast"
tiers = ["supported", "below_minimum"]
preference = 1
license = "FSL-1.1-ALv2"
source = "test"

{generator}
{parsers}"#,
        embedding = lines("embeddinggemma-2"),
        reranker = lines("bge-reranker-v2-m3"),
        generator = lines(GENERATOR_ID),
        parsers = PARSER_MODELS
            .iter()
            .map(|(role, id)| format!(
                "[[models]]\nid = \"{id}\"\nname = \"{id}\"\nrole = \"{role}\"\ntiers = [\"supported\", \"below_minimum\"]\npreference = 1\nlicense = \"FSL-1.1-ALv2\"\nsource = \"test\"\n\n{}",
                lines(id)
            ))
            .collect::<Vec<_>>()
            .join("\n"),
    );
    TestModels { manifest, package }
}

/// A wiring configuration over `data_dir` with the test manifest; `llama-server` is the
/// stand-in if given, otherwise a path that does not exist, as is the parse worker.
pub fn config(data_dir: &Path, manifest: &str, server: Option<PathBuf>) -> WiringConfig {
    let mut programs = Programs::in_folder(&data_dir.join("no-program-folder"));
    if let Some(server) = server {
        programs.llama_server = server;
    }
    WiringConfig {
        paths: AppPaths::new(data_dir),
        programs,
        manifest: manifest.to_owned(),
        threads: 2,
        idle_unload: Duration::from_secs(300),
    }
}

/// An event sink that drops everything.
pub fn no_events() -> EventSink {
    Arc::new(|_| {})
}

/// SHA-256 of every file below `dir`, by relative path, for "nothing changed".
pub fn tree_hashes(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&next) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap_or_default();
                let hex: String = Sha256::digest(&bytes)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                out.push((path.strip_prefix(dir).unwrap().to_path_buf(), hex));
            }
        }
    }
    out.sort();
    out
}
