//! Helpers for runs with real models and the real `llama-server` (F-I12, ADR 0202),
//! shared by `tests/real_models.rs` and the measurement program `examples/measure.rs`:
//! the two variables, the checksums against `models.toml`, the 52 questions of the
//! embedding test with a `MockIndex` over their 357 passages and stored vectors, and
//! components that record their calls and times.

#![allow(dead_code)]

/// Writes a line straight to the standard error of the process, past the output capture
/// of the test harness, so that "übersprungen" shows in every run.
macro_rules! note {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr(), $($arg)*);
    }};
}

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use kb_core::mock::{MockIndex, fixtures};
use kb_core::{
    AnswerLevel, CancellationToken, Chunk, ChunkId, Embedder, Embedding, EmbeddingSpace,
    GenerationEvent, GenerationRequest, GenerationStream, Generator, HardwareTier, Index,
    IndexEntry, ModelManifest, Reranker, ResolvedModel, Result, SearchHit, SearchRequest,
    async_trait,
};
use kb_llm::{GeneratorConfig, LlamaGenerator};
use kb_models::{OnnxEmbedder, OnnxReranker};

/// Folder with the unpacked `llama-b12359-bin-win-cpu-x64.zip`.
pub const SERVER_VAR: &str = "RAGOXIDE_TEST_LLAMA_SERVER_DIR";
/// Model folder in the layout `<id>/<path>`.
pub const MODELS_VAR: &str = "RAGOXIDE_TEST_APP_MODELS_DIR";

pub const EMBEDDING_ID: &str = "embeddinggemma-2";
pub const RERANKER_ID: &str = "bge-reranker-v2-m3";
/// Optional: only for the comparison of ADR 0197 and ADR 0200.
pub const FALLBACK_RERANKER_ID: &str = "gte-multilingual-reranker-base";

/// Dimension of the stored vectors of the embedding test.
const DIMENSION: usize = 768;

/// The two folders of F-I12, both checked against `models.toml`.
#[derive(Debug, Clone)]
pub struct RealEnv {
    pub server_dir: PathBuf,
    pub models: PathBuf,
    pub manifest: ModelManifest,
    /// Answer levels whose model files are present (`Fast` always).
    pub levels: Vec<AnswerLevel>,
    /// Whether the optional second reranker is present.
    pub has_fallback_reranker: bool,
}

impl RealEnv {
    /// The checked folders, or `None` with a visible "übersprungen" naming the missing
    /// variable. A file that does not match `models.toml` panics with its name.
    pub fn get(test: &str) -> Option<Self> {
        let models = std::env::var_os(MODELS_VAR);
        let server_dir = std::env::var_os(SERVER_VAR);
        let (Some(models), Some(server_dir)) = (models.clone(), server_dir.clone()) else {
            let missing = if models.is_none() {
                MODELS_VAR
            } else {
                SERVER_VAR
            };
            note!("{test}: übersprungen, {missing} ist nicht gesetzt");
            return None;
        };
        let mut env = Self {
            server_dir: server_dir.into(),
            models: models.into(),
            manifest: repo_manifest(),
            levels: Vec::new(),
            has_fallback_reranker: false,
        };
        env.verify().unwrap_or_else(|e| panic!("{test}: {e}"));
        Some(env)
    }

    fn verify(&mut self) -> std::result::Result<(), String> {
        verify_server(&self.manifest, &self.server_dir)?;
        for id in [EMBEDDING_ID, RERANKER_ID] {
            verify_model(&self.manifest, &self.models, id)?;
        }
        self.has_fallback_reranker = self.models.join(FALLBACK_RERANKER_ID).exists();
        if self.has_fallback_reranker {
            verify_model(&self.manifest, &self.models, FALLBACK_RERANKER_ID)?;
        } else {
            note!("{FALLBACK_RERANKER_ID} fehlt im Modellordner, sein Teil entfällt");
        }
        for level in AnswerLevel::ALL {
            if verify_level(&self.manifest, &self.models, level)? {
                self.levels.push(level);
            } else if level == AnswerLevel::Fast {
                return Err(format!(
                    "the model of Fast with drafter is required in {MODELS_VAR}"
                ));
            } else {
                note!("Stufe {level:?} übersprungen, Modell nicht vorhanden");
            }
        }
        Ok(())
    }

    /// Path of the server executable in its release folder.
    pub fn server(&self) -> PathBuf {
        if cfg!(windows) {
            self.server_dir.join("llama-server.exe")
        } else {
            self.server_dir.join("llama-server")
        }
    }

    /// The entry of `id` with its folder.
    pub fn model(&self, id: &str) -> ResolvedModel {
        let entry = self
            .manifest
            .models
            .iter()
            .find(|m| m.id == id)
            .unwrap_or_else(|| panic!("{id} in models.toml"))
            .clone();
        ResolvedModel {
            entry,
            dir: self.models.join(id),
        }
    }

    pub fn embedder(&self, threads: usize) -> OnnxEmbedder {
        OnnxEmbedder::new(&self.model(EMBEDDING_ID), threads).expect("real embedder")
    }

    pub fn reranker(&self, id: &str, threads: usize) -> OnnxReranker {
        OnnxReranker::new(&self.model(id), threads).expect("real reranker")
    }

    /// The generator of package F on `Supported` with `context` tokens.
    pub fn generator(&self, context: u32, threads: u32) -> LlamaGenerator {
        let config = GeneratorConfig::new(
            self.manifest.clone(),
            &self.models,
            HardwareTier::Supported,
            context,
            self.server(),
            threads,
        );
        LlamaGenerator::new(config).expect("real generator")
    }
}

/// The manifest of the repository.
pub fn repo_manifest() -> ModelManifest {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../models.toml");
    ModelManifest::from_toml_str(&std::fs::read_to_string(path).expect("models.toml"))
        .expect("valid models.toml")
}

fn hash_cache() -> &'static Mutex<HashMap<PathBuf, String>> {
    static CACHE: std::sync::OnceLock<Mutex<HashMap<PathBuf, String>>> = std::sync::OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// SHA-256 of a file as lowercase hex, by a system tool (much faster than a hash in a
/// test build without optimisation); each file once per process.
pub fn sha256(path: &Path) -> std::io::Result<String> {
    if let Some(hash) = hash_cache().lock().unwrap().get(path) {
        return Ok(hash.clone());
    }
    if !path.is_file() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "no file"));
    }
    let hash = sha256_by_tool(path)?;
    hash_cache()
        .lock()
        .unwrap()
        .insert(path.to_path_buf(), hash.clone());
    Ok(hash)
}

#[cfg(windows)]
fn sha256_by_tool(path: &Path) -> std::io::Result<String> {
    let output = Command::new("certutil")
        .arg("-hashfile")
        .arg(path)
        .arg("SHA256")
        .output()?;
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.replace(' ', "").to_ascii_lowercase())
        .find(|line| line.len() == 64 && line.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| std::io::Error::other("certutil printed no SHA-256"))
}

#[cfg(not(windows))]
fn sha256_by_tool(path: &Path) -> std::io::Result<String> {
    let output = Command::new("shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .next()
        .map(str::to_ascii_lowercase)
        .filter(|hash| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| std::io::Error::other("shasum printed no SHA-256"))
}

fn verify_file(path: &Path, expected: &str) -> std::result::Result<(), String> {
    let actual = sha256(path).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    if actual == expected {
        Ok(())
    } else {
        Err(format!(
            "{} does not match models.toml: SHA-256 {actual}, expected {expected}",
            path.display()
        ))
    }
}

/// Checks the server files that `models.toml` lists inside the release archive.
fn verify_server(manifest: &ModelManifest, dir: &Path) -> std::result::Result<(), String> {
    let runtime = manifest
        .runtimes
        .iter()
        .find(|r| r.id == "llama-server")
        .ok_or("no runtime llama-server in models.toml")?;
    for file in runtime.files.iter().filter(|f| f.archive.is_some()) {
        let expected = file
            .sha256
            .as_deref()
            .ok_or("runtime file without checksum")?;
        verify_file(&dir.join(&file.path), expected)?;
    }
    Ok(())
}

fn file_path(dir: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(dir.to_path_buf(), |p, part| p.join(part))
}

/// Checks every file of the model `id`.
fn verify_model(manifest: &ModelManifest, dir: &Path, id: &str) -> std::result::Result<(), String> {
    let entry = manifest
        .models
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("{id} not in models.toml"))?;
    for file in &entry.files {
        let expected = file
            .sha256
            .as_deref()
            .ok_or_else(|| format!("{id}/{}: no checksum in models.toml", file.path))?;
        verify_file(&file_path(&dir.join(id), &file.path), expected)?;
    }
    Ok(())
}

/// Whether the files of `level` on `Supported` are present (`Ok(false)` if not all
/// are), and if so, whether they match `models.toml`.
fn verify_level(
    manifest: &ModelManifest,
    dir: &Path,
    level: AnswerLevel,
) -> std::result::Result<bool, String> {
    let entry = manifest
        .answer_model(HardwareTier::Supported, level)
        .ok_or("level not offered")?;
    let folder = dir.join(&entry.id);
    if !entry
        .files
        .iter()
        .all(|f| file_path(&folder, &f.path).is_file())
    {
        return Ok(false);
    }
    for file in &entry.files {
        verify_file(
            &file_path(&folder, &file.path),
            file.sha256.as_deref().unwrap_or(""),
        )?;
    }
    Ok(true)
}

/// Process ids of running `llama-server` processes.
pub fn server_pids() -> Vec<u32> {
    #[cfg(windows)]
    {
        let output = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq llama-server.exe", "/FO", "CSV", "/NH"])
            .output()
            .expect("tasklist");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|l| l.split("\",\"").nth(1))
            .filter_map(|p| p.trim_matches('"').parse().ok())
            .collect()
    }
    #[cfg(not(windows))]
    {
        let output = Command::new("pgrep")
            .args(["-x", "llama-server"])
            .output()
            .expect("pgrep");
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|p| p.trim().parse().ok())
            .collect()
    }
}

/// Waits up to 10 s until no `llama-server` runs; panics otherwise.
pub fn assert_no_server_left() {
    let begin = Instant::now();
    while !server_pids().is_empty() {
        assert!(
            begin.elapsed() < Duration::from_secs(10),
            "a llama-server is still running"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

// ------------------------------------------------------------ the 52 questions

/// One passage of the embedding test.
pub struct Passage {
    pub id: String,
    pub heading: String,
    pub text: String,
}

/// One question with its relevant (`rel`) and wrong (`neg`) passages.
pub struct Question {
    pub text: String,
    pub relevant: Vec<String>,
    pub wrong: Vec<String>,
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

fn strings(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

pub fn passages() -> Vec<Passage> {
    jsonl("passages.jsonl")
        .into_iter()
        .map(|v| Passage {
            id: v["id"].as_str().expect("id").into(),
            heading: v["heading"].as_str().unwrap_or_default().into(),
            text: v["text"].as_str().expect("text").into(),
        })
        .collect()
}

pub fn questions() -> Vec<Question> {
    jsonl("questions.jsonl")
        .into_iter()
        .map(|v| Question {
            text: v["q"].as_str().expect("q").into(),
            relevant: strings(&v["rel"]),
            wrong: strings(&v["neg"]),
        })
        .collect()
}

/// Stored passage vectors (`passages.f32`), 768 each.
pub fn passage_vectors() -> Vec<Vec<f32>> {
    let bytes = std::fs::read(testdata().join("passages.f32")).expect("vector file");
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect::<Vec<_>>()
        .chunks(DIMENSION)
        .map(<[f32]>::to_vec)
        .collect()
}

/// A chunk with `text` and the heading path from `heading` split at " / ", language
/// `de`, number `ordinal` in the test document.
pub fn chunk(ordinal: u32, text: &str, heading: &str) -> Chunk {
    let mut chunk = fixtures::chunks().remove(0);
    chunk.id = ChunkId::new(chunk.document_id(), ordinal);
    chunk.text = text.into();
    chunk.language = Some("de".into());
    chunk.provenance.heading_path = heading.split(" / ").map(str::to_owned).collect();
    chunk
}

/// The index of the measurement: a `MockIndex` with `vector_weight` 0.5 over the 357
/// passages and their stored vectors, plus the passage id of every chunk id.
pub struct TestIndex {
    pub index: Arc<MockIndex>,
    pub passage_of: HashMap<ChunkId, String>,
    pub chunks: HashMap<String, Chunk>,
}

pub fn passage_index(space: EmbeddingSpace) -> TestIndex {
    let passages = passages();
    let vectors = passage_vectors();
    assert_eq!(passages.len(), vectors.len(), "one vector per passage");
    let index = Arc::new(MockIndex::new(space, 0.5));
    let mut passage_of = HashMap::new();
    let mut chunks = HashMap::new();
    let mut entries = Vec::new();
    for (i, (passage, vector)) in passages.iter().zip(vectors).enumerate() {
        let chunk = chunk(i as u32, &passage.text, &passage.heading);
        passage_of.insert(chunk.id.clone(), passage.id.clone());
        chunks.insert(passage.id.clone(), chunk.clone());
        entries.push(IndexEntry {
            chunk,
            embedding: vector,
        });
    }
    futures::executor::block_on(index.add(&entries)).expect("passages into the index");
    TestIndex {
        index,
        passage_of,
        chunks,
    }
}

/// An index of `n` full chunks for the time measurement: each chunk joins following
/// passages up to about `chars` characters (about 400 tokens of the embedding model at
/// 1,600), with the vector of its first passage.
pub fn full_chunk_index(space: EmbeddingSpace, n: usize, chars: usize) -> Arc<MockIndex> {
    let passages = passages();
    let vectors = passage_vectors();
    let index = Arc::new(MockIndex::new(space, 0.5));
    let mut entries = Vec::new();
    let mut next = 0;
    for i in 0..n {
        let first = next % passages.len();
        let mut text = String::new();
        while text.chars().count() < chars {
            text.push_str(&passages[next % passages.len()].text);
            text.push('\n');
            next += 1;
        }
        entries.push(IndexEntry {
            chunk: chunk(i as u32, text.trim_end(), &passages[first].heading),
            embedding: vectors[first].clone(),
        });
    }
    futures::executor::block_on(index.add(&entries)).expect("chunks into the index");
    index
}

// ------------------------------------------------------------ recording components

/// Durations of the calls of one kind.
#[derive(Default)]
pub struct Calls(Mutex<Vec<Duration>>);

impl Calls {
    pub fn record(&self, duration: Duration) {
        self.0.lock().unwrap().push(duration);
    }

    pub fn take(&self) -> Vec<Duration> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

/// Embedder that measures `embed_query`.
pub struct TimedEmbedder {
    pub inner: Arc<dyn Embedder>,
    pub calls: Calls,
}

#[async_trait]
impl Embedder for TimedEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }

    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        let time = Instant::now();
        let result = self.inner.embed_query(query).await;
        self.calls.record(time.elapsed());
        result
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        self.inner.embed_documents(chunks, cancel).await
    }
}

/// Index that measures `search`.
pub struct TimedIndex {
    pub inner: Arc<dyn Index>,
    pub calls: Calls,
}

#[async_trait]
impl Index for TimedIndex {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }

    async fn add(&self, entries: &[IndexEntry]) -> Result<()> {
        self.inner.add(entries).await
    }

    async fn delete_document(&self, id: &kb_core::DocumentId) -> Result<()> {
        self.inner.delete_document(id).await
    }

    async fn search(&self, request: &SearchRequest, embedding: &[f32]) -> Result<Vec<SearchHit>> {
        let time = Instant::now();
        let result = self.inner.search(request, embedding).await;
        self.calls.record(time.elapsed());
        result
    }
}

/// Reranker that measures `rerank`.
pub struct TimedReranker {
    pub inner: Arc<dyn Reranker>,
    pub calls: Calls,
}

#[async_trait]
impl Reranker for TimedReranker {
    async fn rerank(
        &self,
        query: &str,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<f32>> {
        let time = Instant::now();
        let result = self.inner.rerank(query, chunks, cancel).await;
        self.calls.record(time.elapsed());
        result
    }
}

/// Generator that records its requests and measures `count_tokens`.
pub struct RecordingGenerator {
    pub inner: Arc<dyn Generator>,
    pub counts: Calls,
    pub requests: Mutex<Vec<GenerationRequest>>,
}

impl RecordingGenerator {
    pub fn new(inner: Arc<dyn Generator>) -> Self {
        Self {
            inner,
            counts: Calls::default(),
            requests: Mutex::new(Vec::new()),
        }
    }

    pub fn take_requests(&self) -> Vec<GenerationRequest> {
        std::mem::take(&mut *self.requests.lock().unwrap())
    }
}

#[async_trait]
impl Generator for RecordingGenerator {
    fn check_level(&self, level: AnswerLevel) -> Result<()> {
        self.inner.check_level(level)
    }

    async fn count_tokens(&self, level: AnswerLevel, text: &str) -> Result<usize> {
        let time = Instant::now();
        let result = self.inner.count_tokens(level, text).await;
        self.counts.record(time.elapsed());
        result
    }

    async fn generate(
        &self,
        request: GenerationRequest,
        cancel: CancellationToken,
    ) -> Result<GenerationStream> {
        self.requests.lock().unwrap().push(request.clone());
        self.inner.generate(request, cancel).await
    }
}

/// Prompt tokens of `request` as the server reads them (with chat template): the
/// largest `total` of its `ReadingSources` progress. The stream is read to its end.
pub async fn prompt_total(generator: &dyn Generator, request: GenerationRequest) -> Option<u32> {
    let mut stream = generator
        .generate(request, CancellationToken::new())
        .await
        .expect("generation starts");
    let mut total = None;
    while let Some(item) = stream.next().await {
        if let GenerationEvent::Phase {
            progress: Some(p), ..
        } = item.expect("generation runs")
        {
            total = Some(total.unwrap_or(0).max(p.total));
        }
    }
    total
}

// ------------------------------------------------------------ statistics

pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

pub fn median(values: &[f64]) -> f64 {
    quantile(values, 0.5)
}

/// Quantile by the nearest rank; NaN for an empty list.
pub fn quantile(values: &[f64], q: f64) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let rank = ((q * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

/// Processor name of this machine.
pub fn processor() -> String {
    #[cfg(windows)]
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_Processor).Name",
        ])
        .output();
    #[cfg(target_os = "macos")]
    let output = Command::new("sysctl")
        .args(["-n", "machdep.cpu.brand_string"])
        .output();
    #[cfg(not(any(windows, target_os = "macos")))]
    let output = Command::new("sh")
        .args(["-c", "grep -m1 'model name' /proc/cpuinfo | cut -d: -f2"])
        .output();
    output
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_else(|_| "unbekannt".into())
}

/// Load of the machine before a run: CPU load in percent (Windows) or the load average
/// of one minute (elsewhere).
pub fn system_load() -> String {
    #[cfg(windows)]
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "(Get-CimInstance Win32_Processor | Measure-Object -Property LoadPercentage -Average).Average",
        ])
        .output()
        .map(|o| format!("{} % CPU", String::from_utf8_lossy(&o.stdout).trim()));
    #[cfg(not(windows))]
    let output = Command::new("sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .map(|o| format!("Load {}", String::from_utf8_lossy(&o.stdout).trim()));
    output.unwrap_or_else(|_| "unbekannt".into())
}
