//! Test means of the package (F-J13): the mock knowledge base in two forms, recording
//! and gated doubles, failing components, generators for special phases and a raw JSON
//! client over an in-memory connection.
//!
//! Every test file includes this module and uses a part of it.
#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;

use futures::StreamExt;
use kb_core::mock::{
    Gate, MockAnswerer, MockChunker, MockEmbedder, MockFiles, MockGenerator, MockIndex,
    MockIngestor, MockParser, MockReranker, MockStore, MockTokenCounter, fixtures,
};
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerPhase, AnswerStream, Answerer, CancellationToken, Chat, ChatId,
    ChatSummary, ChatTurn, Chunk, Document, DocumentFormat, DocumentId, DocumentRecord,
    DocumentStatus, Embedder, Embedding, EmbeddingSpace, Error, ErrorKind, FileResult,
    GenerationEvent, GenerationRequest, GenerationStream, Generator, Index, IndexEntry, Ingestor,
    KnowledgeBase, PhaseProgress, PipelineConfig, ProgressCallback, Reranker, ScopeCallback,
    SearchHit, SearchRequest, Settings, SettingsUpdate, Store, SyncMode, UiLanguage, async_trait,
};
use kb_mcp::McpServer;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};

/// Folder of the test library; holds the [`FOLDER_MARK`] so that tests can check that no
/// path leaves the server (J35).
pub const FOLDER: &str = r"C:\Ablage-Ordnerkennung7Qz\Unterordner";

/// [`FOLDER`] as a path of the running platform (ADR 0298).
pub fn folder() -> PathBuf {
    kb_core::mock::fixtures::fixture_path(FOLDER)
}
/// A text that appears only in the folder names of the test library.
pub const FOLDER_MARK: &str = "Ordnerkennung7Qz";
/// Reply of the default answer model: cites the first two sources.
pub const REPLY: &str = "Jedes Gerät wird mindestens einmal jährlich geprüft [1]. Nach einem \
    Mangel folgt die erneute Prüfung innerhalb von vier Wochen [2].";
/// How long a test waits for an expected line at most.
pub const WAIT: Duration = Duration::from_secs(20);

/// Locks a mutex even if a panicking test poisoned it.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// An error of `kind` with `message`.
pub fn error_of(kind: ErrorKind, message: &str) -> Error {
    let m = message.to_owned();
    match kind {
        ErrorKind::Cancelled => Error::Cancelled,
        ErrorKind::NotFound => Error::NotFound(m),
        ErrorKind::UnsupportedFormat => Error::UnsupportedFormat(m),
        ErrorKind::InvalidInput => Error::InvalidInput(m),
        ErrorKind::Parse => Error::Parse(m),
        ErrorKind::Chunk => Error::Chunk(m),
        ErrorKind::Model => Error::Model(m),
        ErrorKind::EmbeddingMismatch => Error::EmbeddingMismatch(m),
        ErrorKind::Index => Error::Index(m),
        ErrorKind::Network => Error::Network(m),
        ErrorKind::StorageFull => Error::StorageFull(m),
        ErrorKind::ChecksumMismatch => Error::ChecksumMismatch(m),
        ErrorKind::ModelMissing => Error::ModelMissing(m),
        ErrorKind::Generator => Error::Generator(m),
        ErrorKind::Store => Error::Store(m),
        ErrorKind::Config => Error::Config(m),
        ErrorKind::Io => Error::Io(io::Error::other(m)),
        ErrorKind::ResourceBusy => Error::ResourceBusy(m),
    }
}

/// All 18 error kinds of `kb-core` Fassung 13; J28 checks `resource_busy` like every
/// other kind (ADR 0280, ADR 0288, N3). A new kind breaks the match in [`error_of`].
pub const ALL_KINDS: [ErrorKind; 18] = [
    ErrorKind::Cancelled,
    ErrorKind::NotFound,
    ErrorKind::UnsupportedFormat,
    ErrorKind::InvalidInput,
    ErrorKind::Parse,
    ErrorKind::Chunk,
    ErrorKind::Model,
    ErrorKind::EmbeddingMismatch,
    ErrorKind::Index,
    ErrorKind::Network,
    ErrorKind::StorageFull,
    ErrorKind::ChecksumMismatch,
    ErrorKind::ModelMissing,
    ErrorKind::Generator,
    ErrorKind::Store,
    ErrorKind::Config,
    ErrorKind::Io,
    ErrorKind::ResourceBusy,
];

/// The snake_case name of `kind`.
pub fn kind_name(kind: ErrorKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------------
// Recording answerer

/// One call of [`Answerer::ask`].
#[derive(Debug, Clone, PartialEq)]
pub struct AskCall {
    pub question: String,
    pub history: usize,
    pub level: AnswerLevel,
    pub language: UiLanguage,
}

/// Counts live answer streams; decrements when dropped.
struct LiveGuard(Arc<AtomicUsize>);

impl Drop for LiveGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// [`Answerer`] over [`MockAnswerer`] that records every search request, every `ask`
/// call and the events of every answer stream, and counts the live streams.
pub struct RecordingAnswerer {
    inner: Arc<dyn Answerer>,
    searches: Mutex<Vec<SearchRequest>>,
    asks: Mutex<Vec<AskCall>>,
    events: Arc<Mutex<Vec<Vec<AnswerEvent>>>>,
    live: Arc<AtomicUsize>,
}

impl RecordingAnswerer {
    pub fn new(inner: Arc<dyn Answerer>) -> Self {
        Self {
            inner,
            searches: Mutex::new(Vec::new()),
            asks: Mutex::new(Vec::new()),
            events: Arc::new(Mutex::new(Vec::new())),
            live: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn searches(&self) -> Vec<SearchRequest> {
        lock(&self.searches).clone()
    }

    pub fn asks(&self) -> Vec<AskCall> {
        lock(&self.asks).clone()
    }

    /// Number of calls of `search` and `ask` together.
    pub fn calls(&self) -> usize {
        lock(&self.searches).len() + lock(&self.asks).len()
    }

    /// The events of the answer stream of the `n`-th `ask` call so far.
    pub fn events(&self, n: usize) -> Vec<AnswerEvent> {
        lock(&self.events).get(n).cloned().unwrap_or_default()
    }

    /// Answer streams handed out and not dropped yet.
    pub fn live_streams(&self) -> usize {
        self.live.load(Ordering::SeqCst)
    }

    /// Waits until the stream of the `n`-th call has its `Done`; returns it.
    pub async fn done(&self, n: usize) -> kb_core::Answer {
        wait_for(|| {
            self.events(n).into_iter().find_map(|e| match e {
                AnswerEvent::Done { answer } => Some(answer),
                _ => None,
            })
        })
        .await
    }

    /// Waits until the stream of the `n`-th call reported `phase`.
    pub async fn phase(&self, n: usize, phase: AnswerPhase) {
        wait_for(|| {
            self.events(n)
                .iter()
                .any(|e| matches!(e, AnswerEvent::Status { phase: p, .. } if *p == phase))
                .then_some(())
        })
        .await;
    }

    /// Waits until there are `n` `ask` calls.
    pub async fn asked(&self, n: usize) {
        wait_for(|| (lock(&self.asks).len() >= n).then_some(())).await;
    }
}

#[async_trait]
impl Answerer for RecordingAnswerer {
    async fn search(
        &self,
        request: &SearchRequest,
        cancel: CancellationToken,
    ) -> kb_core::Result<Vec<SearchHit>> {
        lock(&self.searches).push(request.clone());
        self.inner.search(request, cancel).await
    }

    async fn ask(
        &self,
        question: &str,
        history: &[ChatTurn],
        level: AnswerLevel,
        language: UiLanguage,
        cancel: CancellationToken,
    ) -> kb_core::Result<AnswerStream> {
        let n = {
            let mut asks = lock(&self.asks);
            asks.push(AskCall {
                question: question.to_owned(),
                history: history.len(),
                level,
                language,
            });
            let mut events = lock(&self.events);
            events.push(Vec::new());
            events.len() - 1
        };
        let stream = self
            .inner
            .ask(question, history, level, language, cancel)
            .await?;
        self.live.fetch_add(1, Ordering::SeqCst);
        let guard = LiveGuard(Arc::clone(&self.live));
        let events = Arc::clone(&self.events);
        Ok(stream
            .map(move |item| {
                let _ = &guard;
                if let Ok(event) = &item
                    && let Some(list) = lock(&events).get_mut(n)
                {
                    list.push(event.clone());
                }
                item
            })
            .boxed())
    }
}

/// Polls `check` until it returns a value, for at most [`WAIT`]: first by yielding to
/// the runtime (timers on Windows tick only every 15 ms, which would blur the times of
/// J24 and J25), then every millisecond.
pub async fn wait_for<T>(mut check: impl FnMut() -> Option<T>) -> T {
    let deadline = std::time::Instant::now() + WAIT;
    let mut round = 0u32;
    loop {
        if let Some(value) = check() {
            return value;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "condition not reached in time"
        );
        round += 1;
        if round < 20_000 {
            tokio::task::yield_now().await;
        } else {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
}

// ---------------------------------------------------------------------------------
// Recording, gated and failing store

/// Which reads of the [`TestStore`] a gate or failure applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reads {
    /// `documents`, `document`, `document_by_path` and `content`.
    Library,
    /// `settings`.
    Settings,
}

/// A replaced library: records in the order of `documents()` and their contents.
struct Listing {
    records: Arc<Vec<DocumentRecord>>,
    by_id: HashMap<DocumentId, usize>,
    contents: HashMap<DocumentId, Arc<Document>>,
}

/// [`Store`] over [`MockStore`] that counts every writing call once armed, can make
/// reads wait for a gate or fail, and can replace the library with a large listing.
#[derive(Default)]
pub struct TestStore {
    inner: MockStore,
    armed: AtomicBool,
    writes: AtomicUsize,
    gates: Mutex<HashMap<&'static str, Gate>>,
    failures: Mutex<HashMap<&'static str, (ErrorKind, String)>>,
    listing: Mutex<Option<Arc<Listing>>>,
}

fn reads_key(reads: Reads) -> &'static str {
    match reads {
        Reads::Library => "library",
        Reads::Settings => "settings",
    }
}

impl TestStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// From now on every writing call counts.
    pub fn arm(&self) {
        self.armed.store(true, Ordering::SeqCst);
    }

    /// Writing calls since [`TestStore::arm`].
    pub fn writes(&self) -> usize {
        self.writes.load(Ordering::SeqCst)
    }

    /// Makes the `reads` wait for `gate`.
    pub fn gate(&self, reads: Reads, gate: Gate) {
        lock(&self.gates).insert(reads_key(reads), gate);
    }

    /// Makes the `reads` fail with `kind` and `message`; `None` heals them.
    pub fn fail(&self, reads: Reads, failure: Option<(ErrorKind, &str)>) {
        let mut failures = lock(&self.failures);
        match failure {
            Some((kind, message)) => {
                failures.insert(reads_key(reads), (kind, message.to_owned()));
            }
            None => {
                failures.remove(reads_key(reads));
            }
        }
    }

    /// Replaces the library with `records` (in this order) and `contents`.
    pub fn set_listing(&self, records: Vec<DocumentRecord>, contents: Vec<Document>) {
        let by_id = records
            .iter()
            .enumerate()
            .map(|(i, r)| (r.id.clone(), i))
            .collect();
        let contents = contents
            .into_iter()
            .map(|d| (d.source.document_id.clone(), Arc::new(d)))
            .collect();
        *lock(&self.listing) = Some(Arc::new(Listing {
            records: Arc::new(records),
            by_id,
            contents,
        }));
    }

    fn write(&self) {
        if self.armed.load(Ordering::SeqCst) {
            self.writes.fetch_add(1, Ordering::SeqCst);
        }
    }

    async fn read(&self, reads: Reads) -> kb_core::Result<()> {
        let gate = lock(&self.gates).get(reads_key(reads)).cloned();
        if let Some(gate) = gate {
            gate.passed().await;
        }
        let failure = lock(&self.failures).get(reads_key(reads)).cloned();
        match failure {
            Some((kind, message)) => Err(error_of(kind, &message)),
            None => Ok(()),
        }
    }

    fn listing(&self) -> Option<Arc<Listing>> {
        lock(&self.listing).clone()
    }
}

#[async_trait]
impl Store for TestStore {
    async fn upsert_document(&self, record: &DocumentRecord) -> kb_core::Result<()> {
        self.write();
        self.inner.upsert_document(record).await
    }

    async fn document(&self, id: &DocumentId) -> kb_core::Result<Option<DocumentRecord>> {
        self.read(Reads::Library).await?;
        if let Some(listing) = self.listing() {
            return Ok(listing.by_id.get(id).map(|&i| listing.records[i].clone()));
        }
        self.inner.document(id).await
    }

    async fn document_by_path(&self, path: &Path) -> kb_core::Result<Option<DocumentRecord>> {
        self.read(Reads::Library).await?;
        self.inner.document_by_path(path).await
    }

    async fn documents(&self) -> kb_core::Result<Vec<DocumentRecord>> {
        self.read(Reads::Library).await?;
        if let Some(listing) = self.listing() {
            return Ok(clone_in_parts(&listing.records).await);
        }
        self.inner.documents().await
    }

    async fn delete_document(&self, id: &DocumentId) -> kb_core::Result<()> {
        self.write();
        self.inner.delete_document(id).await
    }

    async fn save_content(&self, document: &Document) -> kb_core::Result<()> {
        self.write();
        self.inner.save_content(document).await
    }

    async fn content(&self, id: &DocumentId) -> kb_core::Result<Option<Document>> {
        self.read(Reads::Library).await?;
        if let Some(listing) = self.listing() {
            let Some(document) = listing.contents.get(id) else {
                return Ok(None);
            };
            return Ok(Some(Document {
                source: document.source.clone(),
                format: document.format,
                title: document.title.clone(),
                language: document.language.clone(),
                pages: document.pages.clone(),
                elements: clone_in_parts(&document.elements).await,
            }));
        }
        self.inner.content(id).await
    }

    async fn save_chat(&self, chat: &Chat) -> kb_core::Result<()> {
        self.write();
        self.inner.save_chat(chat).await
    }

    async fn chat(&self, id: &ChatId) -> kb_core::Result<Option<Chat>> {
        self.inner.chat(id).await
    }

    async fn chats(&self) -> kb_core::Result<Vec<ChatSummary>> {
        self.inner.chats().await
    }

    async fn delete_chat(&self, id: &ChatId) -> kb_core::Result<()> {
        self.write();
        self.inner.delete_chat(id).await
    }

    async fn settings(&self) -> kb_core::Result<Settings> {
        self.read(Reads::Settings).await?;
        self.inner.settings().await
    }

    async fn save_settings(&self, settings: &Settings) -> kb_core::Result<()> {
        self.write();
        self.inner.save_settings(settings).await
    }

    async fn update_settings(&self, update: SettingsUpdate) -> kb_core::Result<Settings> {
        self.write();
        self.inner.update_settings(update).await
    }
}

// ---------------------------------------------------------------------------------
// Query-time components with failures

/// [`Embedder`] over [`MockEmbedder`] whose query embedding can fail or wait for a
/// gate.
#[derive(Default)]
pub struct TestEmbedder {
    inner: MockEmbedder,
    failure: Mutex<Option<(ErrorKind, String)>>,
    gate: Mutex<Option<Gate>>,
}

impl TestEmbedder {
    pub fn fail(&self, failure: Option<(ErrorKind, &str)>) {
        *lock(&self.failure) = failure.map(|(k, m)| (k, m.to_owned()));
    }

    /// Makes query embeddings wait for `gate`; `None` lets them pass.
    pub fn gate(&self, gate: Option<Gate>) {
        *lock(&self.gate) = gate;
    }
}

#[async_trait]
impl Embedder for TestEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }

    async fn embed_query(&self, query: &str) -> kb_core::Result<Embedding> {
        let gate = lock(&self.gate).clone();
        if let Some(gate) = gate {
            gate.passed().await;
        }
        let failure = lock(&self.failure).clone();
        if let Some((kind, message)) = failure {
            return Err(error_of(kind, &message));
        }
        self.inner.embed_query(query).await
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> kb_core::Result<Vec<Embedding>> {
        self.inner.embed_documents(chunks, cancel).await
    }
}

/// [`Index`] over [`MockIndex`] whose search can fail or find nothing.
pub struct TestIndex {
    inner: MockIndex,
    failure: Mutex<Option<(ErrorKind, String)>>,
    hidden: AtomicBool,
}

impl TestIndex {
    pub fn new() -> Self {
        let pipeline = PipelineConfig::default();
        Self {
            inner: MockIndex::new(MockEmbedder::default().space(), pipeline.vector_weight),
            failure: Mutex::new(None),
            hidden: AtomicBool::new(false),
        }
    }

    pub fn fail(&self, failure: Option<(ErrorKind, &str)>) {
        *lock(&self.failure) = failure.map(|(k, m)| (k, m.to_owned()));
    }

    /// With `true` every search finds nothing.
    pub fn hide(&self, hidden: bool) {
        self.hidden.store(hidden, Ordering::SeqCst);
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }
}

#[async_trait]
impl Index for TestIndex {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }

    async fn add(&self, entries: &[IndexEntry]) -> kb_core::Result<()> {
        self.inner.add(entries).await
    }

    async fn delete_document(&self, id: &DocumentId) -> kb_core::Result<()> {
        self.inner.delete_document(id).await
    }

    async fn search(
        &self,
        request: &SearchRequest,
        embedding: &[f32],
    ) -> kb_core::Result<Vec<SearchHit>> {
        let failure = lock(&self.failure).clone();
        if let Some((kind, message)) = failure {
            return Err(error_of(kind, &message));
        }
        if self.hidden.load(Ordering::SeqCst) {
            return Ok(Vec::new());
        }
        let hits = self.inner.search(request, embedding).await;
        // Search and reranking get a poll each, like an index on disk (J04).
        tokio::task::yield_now().await;
        hits
    }
}

/// [`Ingestor`] that fails on every call and counts the calls (J18).
#[derive(Default)]
pub struct CountingIngestor {
    calls: AtomicUsize,
}

impl CountingIngestor {
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Ingestor for CountingIngestor {
    async fn sync(
        &self,
        _progress: ProgressCallback,
        _scope: ScopeCallback,
        _mode: SyncMode,
        _cancel: CancellationToken,
    ) -> kb_core::Result<Vec<FileResult>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(Error::Store("the MCP server must not ingest".into()))
    }

    async fn watch(
        &self,
        _progress: ProgressCallback,
        _scope: ScopeCallback,
        _cancel: CancellationToken,
    ) -> kb_core::Result<()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(Error::Store("the MCP server must not ingest".into()))
    }
}

// ---------------------------------------------------------------------------------
// Generators

fn phase(phase: AnswerPhase, progress: Option<PhaseProgress>) -> kb_core::Result<GenerationEvent> {
    Ok(GenerationEvent::Phase { phase, progress })
}

/// [`Generator`] that sends `ReadingSources`, `Writing` and one word and then waits for
/// its gate without looking at the token (the phase `writing`, F-J13).
pub struct WritingGenerator {
    pub gate: Gate,
}

#[async_trait]
impl Generator for WritingGenerator {
    fn check_level(&self, _level: AnswerLevel) -> kb_core::Result<()> {
        Ok(())
    }

    async fn count_tokens(&self, _level: AnswerLevel, text: &str) -> kb_core::Result<usize> {
        // The answerer counts a growing prompt once per source; each count gets a poll
        // of its own, like a real model that counts over the network (J04).
        tokio::task::yield_now().await;
        Ok(text.split_whitespace().count())
    }

    async fn generate(
        &self,
        _request: GenerationRequest,
        _cancel: CancellationToken,
    ) -> kb_core::Result<GenerationStream> {
        let gate = self.gate.clone();
        let head = futures::stream::iter(vec![
            phase(
                AnswerPhase::ReadingSources,
                Some(PhaseProgress { done: 1, total: 1 }),
            ),
            phase(AnswerPhase::Writing, None),
            Ok(GenerationEvent::Text("Teil ".into())),
        ]);
        let tail = futures::stream::once(async move { gate.passed().await })
            .filter_map(|()| async { None });
        Ok(head.chain(tail).boxed())
    }
}

/// [`Generator`] with a reply of any size in a few large pieces.
pub struct BigGenerator {
    pub reply: String,
}

#[async_trait]
impl Generator for BigGenerator {
    fn check_level(&self, _level: AnswerLevel) -> kb_core::Result<()> {
        Ok(())
    }

    async fn count_tokens(&self, _level: AnswerLevel, text: &str) -> kb_core::Result<usize> {
        // The answerer counts a growing prompt once per source; each count gets a poll
        // of its own, like a real model that counts over the network (J04).
        tokio::task::yield_now().await;
        Ok(text.split_whitespace().count())
    }

    async fn generate(
        &self,
        _request: GenerationRequest,
        _cancel: CancellationToken,
    ) -> kb_core::Result<GenerationStream> {
        let mut items = vec![
            phase(AnswerPhase::ReadingSources, None),
            phase(AnswerPhase::Writing, None),
        ];
        let mut rest = self.reply.as_str();
        while !rest.is_empty() {
            let mut cut = rest.len().min(64 * 1024);
            while !rest.is_char_boundary(cut) {
                cut += 1;
            }
            items.push(Ok(GenerationEvent::Text(rest[..cut].to_owned())));
            rest = &rest[cut..];
        }
        Ok(futures::stream::iter(items).boxed())
    }
}

/// Copies a long list a part at a time and yields in between, like a store that reads
/// from disk: the large listing of J04 does not hold the executor in the test double.
async fn clone_in_parts<T: Clone>(items: &[T]) -> Vec<T> {
    let mut copy = Vec::with_capacity(items.len());
    for part in items.chunks(4096) {
        copy.extend_from_slice(part);
        tokio::task::yield_now().await;
    }
    copy
}

/// [`Generator`] that waits `delay` (tokio time) before it starts the inner one.
pub struct SlowGenerator {
    pub inner: Arc<dyn Generator>,
    pub delay: Duration,
}

#[async_trait]
impl Generator for SlowGenerator {
    fn check_level(&self, level: AnswerLevel) -> kb_core::Result<()> {
        self.inner.check_level(level)
    }

    async fn count_tokens(&self, level: AnswerLevel, text: &str) -> kb_core::Result<usize> {
        self.inner.count_tokens(level, text).await
    }

    async fn generate(
        &self,
        request: GenerationRequest,
        cancel: CancellationToken,
    ) -> kb_core::Result<GenerationStream> {
        tokio::time::sleep(self.delay).await;
        self.inner.generate(request, cancel).await
    }
}

// ---------------------------------------------------------------------------------
// The mock knowledge base

/// The fixture documents of `kb-core/testdata`, optionally with `mark` appended to the
/// text of every element.
pub fn fixture_documents(mark: Option<&str>) -> BTreeMap<String, Document> {
    let mut documents = fixtures::documents();
    if let Some(mark) = mark {
        for document in documents.values_mut() {
            for element in &mut document.elements {
                element.text.push(' ');
                element.text.push_str(mark);
            }
        }
    }
    documents
}

/// A built mock knowledge base and its recording parts.
pub struct Kit {
    pub kb: KnowledgeBase,
    pub server: McpServer,
    pub answerer: Arc<RecordingAnswerer>,
    pub store: Arc<TestStore>,
    pub index: Arc<TestIndex>,
    pub embedder: Arc<TestEmbedder>,
    pub ingestor: Arc<CountingIngestor>,
    pub files: Arc<MockFiles>,
}

/// How to build a [`Kit`].
pub struct Options {
    reranker: bool,
    generator: Arc<dyn Generator>,
    query_embedder: Option<Arc<dyn Embedder>>,
    documents: BTreeMap<String, Document>,
    folder: PathBuf,
    language: UiLanguage,
    level: AnswerLevel,
    config: PipelineConfig,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            reranker: true,
            generator: Arc::new(MockGenerator::new(REPLY)),
            query_embedder: None,
            documents: fixture_documents(None),
            folder: folder(),
            language: UiLanguage::German,
            level: AnswerLevel::Fast,
            config: PipelineConfig::default(),
        }
    }
}

impl Options {
    pub fn new() -> Self {
        Self::default()
    }

    /// No documents: an empty index.
    pub fn empty(mut self) -> Self {
        self.documents.clear();
        self
    }

    /// The second form of the mock knowledge base: without reranker.
    pub fn without_reranker(mut self) -> Self {
        self.reranker = false;
        self
    }

    pub fn generator(mut self, generator: Arc<dyn Generator>) -> Self {
        self.generator = generator;
        self
    }

    /// The embedder the answerer uses for queries (ingestion uses a plain one).
    pub fn query_embedder(mut self, embedder: Arc<dyn Embedder>) -> Self {
        self.query_embedder = Some(embedder);
        self
    }

    pub fn documents(mut self, documents: BTreeMap<String, Document>) -> Self {
        self.documents = documents;
        self
    }

    pub fn language(mut self, language: UiLanguage) -> Self {
        self.language = language;
        self
    }

    /// The saved `Settings::answer_level`.
    pub fn level(mut self, level: AnswerLevel) -> Self {
        self.level = level;
        self
    }

    pub fn config(mut self, config: PipelineConfig) -> Self {
        self.config = config;
        self
    }

    /// Builds the knowledge base like `app/src/mock.rs`, ingests the documents and arms
    /// the store.
    pub async fn build(self) -> Kit {
        let files = Arc::new(MockFiles::new());
        for name in self.documents.keys() {
            files
                .add_file(&self.folder.join(name))
                .expect("mock file can be added");
        }
        let embedder = Arc::new(TestEmbedder::default());
        let index = Arc::new(TestIndex::new());
        let store = Arc::new(TestStore::new());
        let tokens = Arc::new(MockTokenCounter);
        let seeding = Arc::new(MockIngestor::new(
            Arc::new(MockParser::with_documents(self.documents)),
            Arc::new(MockChunker::new(
                tokens,
                self.config.chunk_max_tokens as usize,
            )),
            Arc::new(MockEmbedder::default()),
            Arc::clone(&index) as Arc<dyn Index>,
            Arc::clone(&store) as Arc<dyn Store>,
            Arc::clone(&files),
        ));
        let query_embedder = self
            .query_embedder
            .unwrap_or_else(|| Arc::clone(&embedder) as Arc<dyn Embedder>);
        let reranker: Option<Arc<dyn Reranker>> = if self.reranker {
            Some(Arc::new(MockReranker))
        } else {
            None
        };
        let answerer = Arc::new(RecordingAnswerer::new(Arc::new(MockAnswerer::new(
            query_embedder,
            Arc::clone(&index) as Arc<dyn Index>,
            reranker,
            self.generator,
            self.config,
        ))));
        let seed = KnowledgeBase::new(
            seeding,
            Arc::clone(&answerer) as Arc<dyn Answerer>,
            Arc::clone(&store) as Arc<dyn Store>,
        );
        seed.add_folder(&self.folder)
            .await
            .expect("folder can be added");
        seed.sync(
            Arc::new(|_| {}),
            Arc::new(|_| {}),
            SyncMode::Normal,
            CancellationToken::new(),
        )
        .await
        .expect("mock library syncs");
        let (language, level) = (self.language, self.level);
        store
            .update_settings(Box::new(move |s| {
                s.ui_language = language;
                s.answer_level = level;
                Ok(())
            }))
            .await
            .expect("settings can be saved");
        drop(seed);
        let ingestor = Arc::new(CountingIngestor::default());
        let kb = KnowledgeBase::new(
            Arc::clone(&ingestor) as Arc<dyn Ingestor>,
            Arc::clone(&answerer) as Arc<dyn Answerer>,
            Arc::clone(&store) as Arc<dyn Store>,
        );
        store.arm();
        Kit {
            server: McpServer::new(kb.clone()),
            kb,
            answerer,
            store,
            index,
            embedder,
            ingestor,
            files,
        }
    }
}

/// A document of `format` with `elements` at `FOLDER\name`.
pub fn document(
    name: &str,
    format: kb_core::DocumentFormat,
    elements: Vec<kb_core::Element>,
) -> Document {
    let path = folder().join(name);
    let id = DocumentId::new(format!(
        "doc-{}",
        Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unnamed")
    ));
    Document {
        source: kb_core::SourceFile::new(id, &path, "0".repeat(64)).expect("valid source"),
        format,
        title: None,
        language: Some("de".into()),
        pages: Vec::new(),
        elements,
    }
}

/// `n` records in `FOLDER`: every 25th queued, the one after it failed (with a path
/// in its message), the others indexed; every second with a title.
pub fn many_records(n: usize) -> Vec<DocumentRecord> {
    (0..n)
        .map(|i| {
            let status = match i % 25 {
                0 => DocumentStatus::Queued,
                1 => DocumentStatus::Failed {
                    kind: ErrorKind::Parse,
                    message: format!(r"parser error: {FOLDER}\datei-{i:05}.pdf"),
                },
                _ => DocumentStatus::Indexed {
                    chunks: (i % 7) as u32,
                },
            };
            DocumentRecord {
                id: DocumentId::new(format!("doc-{i:05}")),
                path: folder().join(format!("datei-{i:05}.pdf")),
                format: DocumentFormat::Pdf,
                title: (i % 2 == 0).then(|| format!("Titel {i}")),
                content_hash: None,
                size_bytes: None,
                modified_at: None,
                status,
            }
        })
        .collect()
}

/// A plain text element.
pub fn text_element(text: &str, anchors: Vec<kb_core::Anchor>) -> kb_core::Element {
    kb_core::Element {
        kind: kb_core::ElementKind::Text,
        text: text.into(),
        anchors,
    }
}

// ---------------------------------------------------------------------------------
// Raw JSON client

/// A client speaking raw JSON lines; keeps notifications and answers it has not been
/// asked for yet.
pub struct Client {
    reader: Box<dyn tokio::io::AsyncBufRead + Unpin + Send>,
    writer: Box<dyn AsyncWrite + Unpin + Send>,
    next_id: i64,
    pending: VecDeque<Value>,
    /// Every notification received so far, in order.
    pub notifications: Vec<Value>,
    /// Every raw line received so far (for checks over all output).
    pub raw: Vec<Vec<u8>>,
    keep_raw: bool,
}

impl Client {
    pub fn new<R, W>(reader: R, writer: W) -> Self
    where
        R: AsyncRead + Unpin + Send + 'static,
        W: AsyncWrite + Unpin + Send + 'static,
    {
        Self {
            reader: Box::new(BufReader::with_capacity(1 << 20, reader)),
            writer: Box::new(writer),
            next_id: 0,
            pending: VecDeque::new(),
            notifications: Vec::new(),
            raw: Vec::new(),
            keep_raw: false,
        }
    }

    /// Keeps every received raw line in [`Client::raw`].
    pub fn keep_raw(&mut self) {
        self.keep_raw = true;
    }

    pub async fn send_raw(&mut self, line: &[u8]) {
        self.writer.write_all(line).await.expect("write to server");
        self.writer.write_all(b"\n").await.expect("write to server");
        self.writer.flush().await.expect("flush to server");
    }

    pub async fn send(&mut self, message: &Value) {
        self.send_raw(message.to_string().as_bytes()).await;
    }

    /// Closes the sending side (the server sees the end of its input): shuts it down
    /// and drops it, which closes the stdin of a child process.
    pub async fn close(&mut self) {
        let _ = self.writer.shutdown().await;
        self.writer = Box::new(tokio::io::sink());
    }

    /// The next raw line within `limit`; `None` on timeout or end of stream.
    pub async fn read_line(&mut self, limit: Duration) -> Option<Vec<u8>> {
        let mut line = Vec::new();
        match tokio::time::timeout(limit, self.reader.read_until(b'\n', &mut line)).await {
            Ok(Ok(0)) | Err(_) => None,
            Ok(Ok(_)) => {
                if self.keep_raw {
                    self.raw.push(line.clone());
                }
                Some(line)
            }
            Ok(Err(error)) => panic!("read from server failed: {error}"),
        }
    }

    /// The next message within `limit` (notifications included).
    pub async fn next(&mut self, limit: Duration) -> Option<Value> {
        if let Some(message) = self.pending.pop_front() {
            return Some(message);
        }
        let line = self.read_line(limit).await?;
        assert_eq!(line.last(), Some(&b'\n'), "every line ends with a newline");
        let message: Value = serde_json::from_slice(&line).expect("every line is JSON");
        assert_eq!(message["jsonrpc"], "2.0", "every message is JSON-RPC 2.0");
        // J35: no folder of the library in a successful result, resource or cursor.
        if let Some(result) = message.get("result")
            && result.get("isError") != Some(&Value::Bool(true))
        {
            assert!(
                !result.to_string().contains(FOLDER_MARK),
                "a successful result names a folder: {result}"
            );
        }
        if message.get("method").is_some() && message.get("id").is_none() {
            self.notifications.push(message.clone());
        }
        Some(message)
    }

    pub fn new_id(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }

    /// Sends a request and returns its id.
    pub async fn start(&mut self, method: &str, params: Value) -> Value {
        let id = json!(self.new_id());
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
        id
    }

    /// Waits for the answer to `id`, keeping other messages for later.
    pub async fn wait(&mut self, id: &Value) -> Value {
        let mut kept = Vec::new();
        let found = loop {
            let message = match self.pending.pop_front() {
                Some(message) => message,
                None => match self.next(WAIT).await {
                    Some(message) => message,
                    None => panic!("no answer to request {id}"),
                },
            };
            let is_answer = message.get("method").is_none() && message.get("id") == Some(id);
            if is_answer {
                break message;
            }
            if message.get("method").is_none() || message.get("id").is_some() {
                kept.push(message);
            }
        };
        self.pending.extend(kept);
        found
    }

    /// Sends a request and waits for its answer.
    pub async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.start(method, params).await;
        self.wait(&id).await
    }

    /// Calls a tool and returns its result (panics on a JSON-RPC error).
    pub async fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let answer = self
            .request("tools/call", json!({"name": name, "arguments": arguments}))
            .await;
        tool_result(answer)
    }

    /// Sends `notifications/cancelled` for `id`.
    pub async fn cancel(&mut self, id: &Value) {
        self.send(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/cancelled",
            "params": {"requestId": id, "reason": "test"}
        }))
        .await;
    }

    /// Reads for `period` and returns every message mentioning `id` (as answer id or as
    /// progress token).
    pub async fn about(&mut self, id: &Value, period: Duration) -> Vec<Value> {
        let deadline = tokio::time::Instant::now() + period;
        let mut found = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() {
                break;
            }
            let Some(message) = self.next(left).await else {
                break;
            };
            let mentions =
                message.get("id") == Some(id) || message["params"]["progressToken"] == *id;
            if mentions {
                found.push(message);
            } else if message.get("method").is_none() {
                self.pending.push_back(message);
            }
        }
        found
    }

    /// The handshake of 2025-11-25.
    pub async fn initialize(&mut self) -> Value {
        let answer = self
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": {"name": "test", "version": "1"}
                }),
            )
            .await;
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
            .await;
        answer
    }
}

/// The `result` of a tool answer; panics on a JSON-RPC error.
pub fn tool_result(answer: Value) -> Value {
    assert!(
        answer.get("error").is_none(),
        "tool call gave a protocol error: {answer}"
    );
    answer["result"].clone()
}

/// The text of the first content of a tool result.
pub fn text(result: &Value) -> String {
    result["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// The `resource_link` contents of a tool result.
pub fn links(result: &Value) -> Vec<Value> {
    result["content"]
        .as_array()
        .map(|c| {
            c.iter()
                .filter(|item| item["type"] == "resource_link")
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// The error kind of a tool result with `isError`.
pub fn error_kind(result: &Value) -> String {
    assert_eq!(
        result["isError"], true,
        "expected an error result: {result}"
    );
    result["structuredContent"]["error"]["kind"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// Connects a raw client to `server` over an in-memory connection; the server runs as
/// a task of the current runtime.
pub fn connect(server: &McpServer) -> (Client, tokio::task::JoinHandle<io::Result<()>>) {
    let (client_end, server_end) = tokio::io::duplex(1 << 22);
    let (server_read, server_write) = tokio::io::split(server_end);
    let server = server.clone();
    let task =
        tokio::spawn(async move { server.serve_connection(server_read, server_write).await });
    let (client_read, client_write) = tokio::io::split(client_end);
    (Client::new(client_read, client_write), task)
}

// ---------------------------------------------------------------------------------
// Output schemas

/// Checks `structured` against the `outputSchema` of `tool` (J07).
pub fn assert_schema(tool: &str, structured: &Value) {
    static VALIDATORS: OnceLock<HashMap<String, jsonschema::Validator>> = OnceLock::new();
    let validators = VALIDATORS.get_or_init(|| {
        kb_mcp::tools()
            .into_iter()
            .map(|t| {
                let name = t["name"].as_str().unwrap_or_default().to_owned();
                let validator =
                    jsonschema::validator_for(&t["outputSchema"]).expect("output schema compiles");
                (name, validator)
            })
            .collect()
    });
    let validator = validators.get(tool).expect("known tool");
    if let Err(error) = validator.validate(structured) {
        panic!(
            "structuredContent of {tool} does not match its outputSchema: {error}\n{structured}"
        );
    }
}

/// Calls a tool, checks its structured content against the schema and returns the
/// result.
pub async fn checked_tool(client: &mut Client, name: &str, arguments: Value) -> Value {
    let result = client.tool(name, arguments).await;
    assert_schema(name, &result["structuredContent"]);
    result
}

// ---------------------------------------------------------------------------------
// Protocol versions (J33), shared by the in-memory, stdio and program tests

/// The stateless protocol version.
pub const MODERN: &str = "2026-07-28";

/// `_meta` of a request after 2026-07-28.
pub fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"}
    })
}

/// The expected tool list, written down in the test (J07).
pub fn expected_tools() -> Value {
    serde_json::from_str(include_str!("../data/tools.json")).expect("expected tool list is JSON")
}

/// A flow after 2025-11-25 with a handshake; returns the address of the first resource.
pub async fn flow_2025(client: &mut Client) -> String {
    let init = client.initialize().await;
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
    let tools = client.request("tools/list", json!({})).await;
    assert!(tools["result"].get("resultType").is_none());
    assert_eq!(tools["result"]["tools"], expected_tools());
    let call = client
        .tool(
            "search",
            json!({"query": "Prüfplan Messmittel", "limit": 1}),
        )
        .await;
    assert_eq!(call["isError"], false, "{call}");
    let list = client.request("resources/list", json!({})).await;
    let uri = list["result"]["resources"][0]["uri"]
        .as_str()
        .unwrap()
        .to_owned();
    let read = client.request("resources/read", json!({"uri": uri})).await;
    assert_eq!(read["result"]["contents"][0]["uri"], uri);
    let missing = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-nothing"}),
        )
        .await;
    assert_eq!(missing["error"]["code"], -32002);
    uri
}

/// A flow after 2026-07-28 without a handshake, the version in `_meta`.
pub async fn flow_2026(client: &mut Client, uri: &str) {
    let discover = client
        .request("server/discover", json!({"_meta": modern_meta()}))
        .await;
    let result = &discover["result"];
    assert_eq!(result["supportedVersions"], json!([MODERN, "2025-11-25"]));
    assert_eq!(result["resultType"], "complete");
    assert_eq!(
        result["capabilities"],
        json!({"tools": {}, "resources": {}})
    );
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "ragoxide"
    );
    let tools = client
        .request("tools/list", json!({"_meta": modern_meta()}))
        .await;
    assert_eq!(tools["result"]["resultType"], "complete");
    assert_eq!(tools["result"]["tools"], expected_tools());
    let call = client
        .request(
            "tools/call",
            json!({"name": "search", "arguments": {"query": "Prüfplan Messmittel"}, "_meta": modern_meta()}),
        )
        .await;
    assert_eq!(call["result"]["resultType"], "complete");
    assert_eq!(call["result"]["isError"], false);
    let list = client
        .request("resources/list", json!({"_meta": modern_meta()}))
        .await;
    assert_eq!(list["result"]["resultType"], "complete");
    let read = client
        .request(
            "resources/read",
            json!({"uri": uri, "_meta": modern_meta()}),
        )
        .await;
    assert_eq!(read["result"]["resultType"], "complete");
    let missing = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-nothing", "_meta": modern_meta()}),
        )
        .await;
    assert_eq!(missing["error"]["code"], -32602);
}

/// An unsupported version is an error, and the connection stays.
pub async fn unsupported_versions(client: &mut Client) {
    let mut meta = modern_meta();
    meta["io.modelcontextprotocol/protocolVersion"] = json!("2099-01-01");
    for method in ["server/discover", "tools/list", "tools/call"] {
        let answer = client.request(method, json!({"_meta": meta})).await;
        assert_eq!(answer["error"]["code"], -32022, "{method}: {answer}");
        assert_eq!(answer["error"]["data"]["requested"], "2099-01-01");
        assert_eq!(
            answer["error"]["data"]["supported"],
            json!([MODERN, "2025-11-25"])
        );
    }
    let init = client
        .request(
            "initialize",
            json!({"protocolVersion": "2099-01-01", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
        )
        .await;
    assert_eq!(init["result"]["protocolVersion"], "2025-11-25");
    assert!(
        client
            .request("tools/list", json!({}))
            .await
            .get("result")
            .is_some()
    );
}
