//! Helpers shared by the integration tests: test models, chunks, temporary folders and
//! the folder of real models (`RAGOXIDE_TEST_APP_MODELS_DIR`, F-C2).

#![allow(dead_code)]

/// Writes a line straight to the standard error of the process, past the output capture
/// of the test harness, so that notes and measured values show in every run.
#[macro_export]
macro_rules! report {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use kb_core::mock::fixtures;
use kb_core::{
    Chunk, HardwareTier, ModelEntry, ModelFile, ModelManifest, ModelRole, ResolvedModel,
};
use kb_models::format::{
    Activation, EmbeddingFormat, RerankerFormat, RerankerOutput, embedding_format, reranker_format,
};
use kb_models::{OnnxEmbedder, OnnxReranker};
use sha2::{Digest, Sha256};

/// Name of the variable that points to the folder of real models.
pub const MODELS_VAR: &str = "RAGOXIDE_TEST_APP_MODELS_DIR";
/// Ids of the real models in `models.toml`.
pub const EMBEDDING_ID: &str = "embeddinggemma-2";
pub const RERANKER_ID: &str = "bge-reranker-v2-m3";
pub const FALLBACK_RERANKER_ID: &str = "gte-multilingual-reranker-base";

/// Folder of the test models of this package.
pub fn test_models() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join("models")
}

/// A model entry like in `models.toml`, without sources and checksums.
pub fn entry(id: &str, role: ModelRole, files: &[&str], dimension: Option<u32>) -> ModelEntry {
    ModelEntry {
        id: id.into(),
        name: id.into(),
        role,
        level: None,
        tiers: vec![HardwareTier::Supported],
        preference: 1,
        dimension,
        mtp_draft: None,
        mtp_tiers: Vec::new(),
        min_relevance: None,
        temperature: None,
        top_p: None,
        top_k: None,
        license: "Apache-2.0".into(),
        source: "test".into(),
        files: files
            .iter()
            .map(|p| ModelFile {
                path: (*p).into(),
                source: None,
                sha256: None,
                size_bytes: None,
            })
            .collect(),
    }
}

/// The test embedding model in `dir` (graph `model.onnx`, weights next to it).
pub fn tiny_embedding_model(dir: &Path, dimension: u32) -> ResolvedModel {
    ResolvedModel {
        entry: entry(
            "tiny-embedding",
            ModelRole::Embedding,
            &["model.onnx", "model.onnx_data", "tokenizer.json"],
            Some(dimension),
        ),
        dir: dir.to_path_buf(),
    }
}

/// The format of the real embedding model; the test model has the same inputs, outputs
/// and special tokens.
pub fn gemma_format() -> EmbeddingFormat {
    embedding_format(EMBEDDING_ID).expect("row of the embedding model")
}

/// The format of the real main reranker; the test reranker has the same inputs, output
/// and special tokens.
pub fn xlmr_format() -> RerankerFormat {
    reranker_format(RERANKER_ID).expect("row of the reranker")
}

/// A format with other characteristics than the main reranker (C41): pad id 0, token
/// type ids, output `[batch]`, maximum 128 tokens (query 32, heading 32).
pub fn bert_format() -> RerankerFormat {
    RerankerFormat {
        input_ids: "input_ids",
        attention_mask: "attention_mask",
        token_type_ids: Some("token_type_ids"),
        output: "logits",
        output_shape: RerankerOutput::Batch,
        activation: Activation::Sigmoid,
        pad_id: 0,
        special_tokens: &["[CLS]", "[SEP]"],
        heading_separator: " / ",
        heading_text_separator: "\n",
        max_tokens: 128,
        max_query_tokens: 32,
        max_heading_tokens: 32,
    }
}

pub fn tiny_embedder(threads: usize) -> OnnxEmbedder {
    tiny_embedder_dim(768, threads)
}

pub fn tiny_embedder_dim(dimension: u32, threads: usize) -> OnnxEmbedder {
    let dir = test_models().join("tiny-embedding");
    OnnxEmbedder::with_format(
        &tiny_embedding_model(&dir, dimension),
        threads,
        gemma_format(),
    )
    .expect("test embedding model")
}

pub fn tiny_reranker_model(dir: &Path) -> ResolvedModel {
    ResolvedModel {
        entry: entry(
            "tiny-reranker",
            ModelRole::Reranker,
            &["model.onnx", "tokenizer.json"],
            None,
        ),
        dir: dir.to_path_buf(),
    }
}

pub fn tiny_reranker(threads: usize) -> OnnxReranker {
    let dir = test_models().join("tiny-reranker");
    OnnxReranker::with_format(&tiny_reranker_model(&dir), threads, xlmr_format())
        .expect("test reranker")
}

pub fn tiny_bert_reranker(threads: usize) -> OnnxReranker {
    let dir = test_models().join("tiny-reranker-bert");
    let model = ResolvedModel {
        entry: entry(
            "tiny-reranker-bert",
            ModelRole::Reranker,
            &["model.onnx", "tokenizer.json"],
            None,
        ),
        dir,
    };
    OnnxReranker::with_format(&model, threads, bert_format()).expect("test reranker (BERT)")
}

/// A chunk with `text` and `heading_path`, otherwise a fixture chunk.
pub fn chunk(text: &str, heading: &[&str]) -> Chunk {
    let mut chunk = fixtures::chunks().remove(0);
    chunk.text = text.into();
    chunk.provenance.heading_path = heading.iter().map(|h| (*h).to_string()).collect();
    chunk.language = Some("de".into());
    chunk
}

/// A temporary folder below the target folder of the tests, removed on drop (also when
/// the test panics). Nothing is left in the temp folder of the system.
pub fn temp_dir() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("kb-models-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .expect("temporary folder")
}

/// Copies the files of a test model into `target`.
pub fn copy_model(name: &str, target: &Path) {
    let source = test_models().join(name);
    for item in std::fs::read_dir(&source).expect("test model folder") {
        let item = item.unwrap();
        std::fs::copy(item.path(), target.join(item.file_name())).unwrap();
    }
}

/// Some chunks with German text, heading paths of different lengths and one without.
pub fn sample_chunks(n: usize) -> Vec<Chunk> {
    let texts = [
        "Die Würde des Menschen ist unantastbar.",
        "Jeder hat das Recht auf Leben und körperliche Unversehrtheit.",
        "Alle Menschen sind vor dem Gesetz gleich.",
        "Die Freiheit des Glaubens und des Gewissens ist unverletzlich.",
        "Das Brief-, Post- und Fernmeldegeheimnis ist unverletzlich.",
    ];
    (0..n)
        .map(|i| {
            let heading: Vec<String> = (0..i % 3).map(|h| format!("Abschnitt {h}.{i}")).collect();
            let heading: Vec<&str> = heading.iter().map(String::as_str).collect();
            chunk(&format!("{} ({i})", texts[i % texts.len()]), &heading)
        })
        .collect()
}

/// CPU load of the whole machine in percent, mean of three samples over about two to
/// three seconds (Windows through PowerShell, macOS through `top`). `None` if it cannot
/// be read.
pub fn cpu_load() -> Option<f64> {
    if cfg!(target_os = "macos") {
        return cpu_load_top();
    }
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(1..3 | ForEach-Object { (Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average; Start-Sleep -Milliseconds 700 } | Measure-Object -Average).Average",
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .replace(',', ".")
        .parse()
        .ok()
}

/// Mean busy share of three one-second samples of `top` ("CPU usage: … idle"); its first
/// sample has no span and is left out.
fn cpu_load_top() -> Option<f64> {
    let output = std::process::Command::new("top")
        .args(["-l", "4", "-n", "0", "-s", "1"])
        .output()
        .ok()?;
    let busy: Vec<f64> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|l| l.starts_with("CPU usage:"))
        .skip(1)
        .filter_map(|l| {
            let idle = l.split(',').find(|p| p.contains("idle"))?;
            let idle: f64 = idle
                .trim()
                .trim_end_matches("idle")
                .trim()
                .trim_end_matches('%')
                .parse()
                .ok()?;
            Some(100.0 - idle)
        })
        .collect();
    (!busy.is_empty()).then(|| busy.iter().sum::<f64>() / busy.len() as f64)
}

// ------------------------------------------------------------------ real models

/// The folder of real models, its files checked against `models.toml`, or `None` with a
/// visible note when the variable is not set (C32).
pub fn real_models(test: &str) -> Option<PathBuf> {
    let Some(dir) = std::env::var_os(MODELS_VAR) else {
        report!(
            "übersprungen: {test} braucht die Variable {MODELS_VAR} (Ordner der echten Modelle)"
        );
        return None;
    };
    let dir = PathBuf::from(dir);
    static CHECKED: OnceLock<Result<(), String>> = OnceLock::new();
    let checked = CHECKED.get_or_init(|| verify_real_models(&dir));
    if let Err(message) = checked {
        panic!("{MODELS_VAR}: {message}");
    }
    Some(dir)
}

fn manifest() -> ModelManifest {
    ModelManifest::from_toml_str(include_str!("../../../models.toml")).expect("models.toml")
}

/// The entry of `id` from `models.toml` with `dir/<id>` as folder.
pub fn real_model(dir: &Path, id: &str) -> ResolvedModel {
    let entry = manifest()
        .models
        .into_iter()
        .find(|m| m.id == id)
        .unwrap_or_else(|| panic!("{id} in models.toml"));
    ResolvedModel {
        entry,
        dir: dir.join(id),
    }
}

/// Whether the folder holds the fallback reranker. Without its folder its part of C41
/// is not testable (and reported so); a folder with wrong files fails the tests.
pub fn has_fallback(dir: &Path) -> bool {
    dir.join(FALLBACK_RERANKER_ID).exists()
}

fn verify_real_models(dir: &Path) -> Result<(), String> {
    for id in [EMBEDDING_ID, RERANKER_ID, FALLBACK_RERANKER_ID] {
        if id == FALLBACK_RERANKER_ID && !has_fallback(dir) {
            continue;
        }
        let model = real_model(dir, id);
        for file in &model.entry.files {
            let path = file
                .path
                .split('/')
                .fold(model.dir.clone(), |p, part| p.join(part));
            let expected = file
                .sha256
                .as_deref()
                .ok_or_else(|| format!("{id}/{}: no checksum in models.toml", file.path))?;
            let actual = sha256(&path).map_err(|e| format!("{id}/{}: {e}", file.path))?;
            if actual != expected {
                return Err(format!(
                    "{id}/{}: SHA-256 {actual} does not match models.toml ({expected})",
                    file.path
                ));
            }
        }
    }
    Ok(())
}

fn sha256(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1 << 20];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

/// One passage or question of the embedding test.
pub struct Passage {
    pub id: String,
    pub heading: String,
    pub text: String,
}

pub struct Question {
    pub text: String,
    pub relevant: Vec<String>,
}

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("kb-index")
        .join("testdata")
        .join("embedding-test")
}

fn jsonl(name: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(testdata().join(name))
        .expect("test data of the embedding test")
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("JSON line"))
        .collect()
}

pub fn passages() -> Vec<Passage> {
    jsonl("passages.jsonl")
        .into_iter()
        .map(|v| Passage {
            id: v["id"].as_str().unwrap().into(),
            heading: v["heading"].as_str().unwrap().into(),
            text: v["text"].as_str().unwrap().into(),
        })
        .collect()
}

pub fn questions() -> Vec<Question> {
    jsonl("questions.jsonl")
        .into_iter()
        .map(|v| Question {
            text: v["q"].as_str().unwrap().into(),
            relevant: v["rel"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r.as_str().unwrap().to_string())
                .collect(),
        })
        .collect()
}

/// A passage as chunk: heading split at " / ", language `de`.
pub fn passage_chunk(passage: &Passage) -> Chunk {
    let heading: Vec<&str> = passage.heading.split(" / ").collect();
    chunk(&passage.text, &heading)
}

/// Stored vectors of the embedding test (`passages.f32`, `questions.f32`), 768 each.
pub fn stored_vectors(name: &str) -> Vec<Vec<f32>> {
    let bytes = std::fs::read(testdata().join(name)).expect("vector file");
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect::<Vec<_>>()
        .chunks(768)
        .map(<[f32]>::to_vec)
        .collect()
}

pub fn cosine(a: &[f32], b: &[f32]) -> f64 {
    let dot: f64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| f64::from(*x) * f64::from(*y))
        .sum();
    let na: f64 = a.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt();
    dot / (na * nb)
}

pub fn norm(v: &[f32]) -> f64 {
    v.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>().sqrt()
}

/// Ranks of `vectors` by cosine to `query`, best first.
pub fn ranking(query: &[f32], vectors: &[Vec<f32>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..vectors.len()).collect();
    let scores: Vec<f64> = vectors.iter().map(|v| cosine(query, v)).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    order
}

/// Ids of passages by index.
pub fn passage_index(passages: &[Passage]) -> HashMap<String, usize> {
    passages
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.clone(), i))
        .collect()
}
