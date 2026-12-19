//! Test doubles and helpers for the tests of `kb-cli` (F-N13).
#![allow(dead_code)]

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use kb_cli::{BuildRequest, Built, Console, Environment, Factory};
use kb_core::mock::{
    Gate, MockAnswerer, MockChunker, MockEmbedder, MockFiles, MockGenerator, MockIndex,
    MockIngestor, MockParser, MockReranker, MockStore, MockTokenCounter,
};
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerStream, Answerer, CancellationToken, Chat, ChatId, ChatSummary,
    ChatTurn, Chunk, Document, DocumentId, DocumentRecord, Embedder, Embedding, EmbeddingSpace,
    Error, FileResult, GenerationEvent, GenerationRequest, GenerationStream, Generator, Index,
    IngestEvent, Ingestor, KnowledgeBase, PipelineConfig, ProgressCallback, Result, ScopeCallback,
    ScopeEvent, SearchHit, SearchRequest, Settings, SettingsUpdate, Store, SyncMode, TokenCounter,
    UiLanguage, async_trait,
};

// ------------------------------------------------------------------- writers ---

/// A writer into a shared buffer.
#[derive(Clone, Default)]
pub struct Buffer(pub Arc<Mutex<Vec<u8>>>);

impl Buffer {
    pub fn bytes(&self) -> Vec<u8> {
        self.0.lock().unwrap().clone()
    }
    pub fn text(&self) -> String {
        String::from_utf8(self.bytes()).expect("UTF-8")
    }
}

impl Write for Buffer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A writer that needs `delay` for every write (a slow terminal or pipe).
#[derive(Clone)]
pub struct SlowWriter {
    pub buffer: Buffer,
    pub delay: Duration,
}

impl Write for SlowWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        std::thread::sleep(self.delay);
        self.buffer.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A writer whose reader went away after `accept` writes.
pub struct ClosedPipe {
    pub accept: usize,
    pub writes: Arc<AtomicUsize>,
}

impl Write for ClosedPipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.writes.fetch_add(1, Ordering::SeqCst) < self.accept {
            Ok(buf.len())
        } else {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// ----------------------------------------------------------------------- run ---

/// Output of a run.
#[derive(Debug)]
pub struct Ran {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Options of a run.
pub struct Setup {
    pub terminal: bool,
    pub cancel: CancellationToken,
    pub current_dir: PathBuf,
    pub stdout: Box<dyn Write + Send>,
    pub stderr: Box<dyn Write + Send>,
}

impl Setup {
    pub fn new(stdout: &Buffer, stderr: &Buffer) -> Self {
        Self {
            terminal: false,
            cancel: CancellationToken::new(),
            current_dir: kb_core::mock::fixtures::fixture_path(r"C:\"),
            stdout: Box::new(stdout.clone()),
            stderr: Box::new(stderr.clone()),
        }
    }
}

pub async fn run_setup(args: &[&str], factory: &dyn Factory, setup: Setup) -> u8 {
    let environment = Environment {
        console: Console {
            stdout: setup.stdout,
            stderr: setup.stderr,
            stderr_is_terminal: setup.terminal,
        },
        current_dir: setup.current_dir,
        cancel: setup.cancel,
    };
    let mut all = vec!["kb-cli"];
    all.extend_from_slice(args);
    kb_cli::run(all, environment, factory).await
}

pub async fn run(args: &[&str], factory: &dyn Factory) -> Ran {
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let code = run_setup(args, factory, Setup::new(&stdout, &stderr)).await;
    Ran {
        code,
        stdout: stdout.text(),
        stderr: stderr.text(),
    }
}

/// A test path, written for Windows, as text of the current platform.
pub fn w(path: &str) -> String {
    kb_core::mock::fixtures::fixture_path(path)
        .display()
        .to_string()
}

/// Every stdout line as JSON; panics on a line that is not a JSON object.
pub fn json_lines(stdout: &str) -> Vec<serde_json::Value> {
    stdout
        .lines()
        .map(|line| {
            let value: serde_json::Value =
                serde_json::from_str(line).unwrap_or_else(|e| panic!("not JSON: {line:?}: {e}"));
            assert!(value.is_object(), "not an object: {line}");
            assert!(value.get("kind").is_some(), "no kind: {line}");
            value
        })
        .collect()
}

/// Waits until `f` holds, at most `limit`.
pub async fn wait_for(limit: Duration, f: impl Fn() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if f() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    f()
}

// ------------------------------------------------------------ knowledge base ---

/// The parts of a mock knowledge base a test looks into.
#[derive(Clone)]
pub struct Parts {
    pub knowledge_base: KnowledgeBase,
    /// Every search request and every asked level that reached the answerer.
    pub answerer: Arc<Recording>,
    pub files: Arc<MockFiles>,
    pub store: Arc<MockStore>,
    pub syncs: Arc<AtomicUsize>,
    pub callback_max: Arc<Mutex<Duration>>,
    pub events: Arc<Mutex<Vec<IngestEvent>>>,
    /// Every `ScopeEvent` the ingestor sent, in order.
    pub scopes: Arc<Mutex<Vec<ScopeEvent>>>,
}

/// What a mock knowledge base is built from.
pub struct Options {
    pub generator: Arc<dyn Generator>,
    pub embedder: Arc<dyn Embedder>,
    pub store: Option<Arc<dyn Store>>,
    pub config: PipelineConfig,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            generator: Arc::new(MockGenerator::new(
                "Jedes Gerät wird jährlich geprüft [1]. Fristen stehen in [2].",
            )),
            embedder: Arc::new(MockEmbedder::default()),
            store: None,
            config: PipelineConfig::default(),
        }
    }
}

/// An ingestor that counts `sync` calls, times every callback and records the events.
pub struct Watched {
    inner: Arc<dyn Ingestor>,
    syncs: Arc<AtomicUsize>,
    callback_max: Arc<Mutex<Duration>>,
    events: Arc<Mutex<Vec<IngestEvent>>>,
    scopes: Arc<Mutex<Vec<ScopeEvent>>>,
}

#[async_trait]
impl Ingestor for Watched {
    async fn sync(
        &self,
        progress: ProgressCallback,
        scope: ScopeCallback,
        mode: SyncMode,
        cancel: CancellationToken,
    ) -> Result<Vec<FileResult>> {
        self.syncs.fetch_add(1, Ordering::SeqCst);
        let (max, events) = (Arc::clone(&self.callback_max), Arc::clone(&self.events));
        let timed: ProgressCallback = Arc::new(move |event: IngestEvent| {
            events.lock().unwrap().push(event.clone());
            let start = Instant::now();
            progress(event);
            let took = start.elapsed();
            let mut max = max.lock().unwrap();
            *max = (*max).max(took);
        });
        let (max, scopes) = (Arc::clone(&self.callback_max), Arc::clone(&self.scopes));
        let timed_scope: ScopeCallback = Arc::new(move |event: ScopeEvent| {
            scopes.lock().unwrap().push(event.clone());
            let start = Instant::now();
            scope(event);
            let took = start.elapsed();
            let mut max = max.lock().unwrap();
            *max = (*max).max(took);
        });
        self.inner.sync(timed, timed_scope, mode, cancel).await
    }

    async fn watch(
        &self,
        progress: ProgressCallback,
        scope: ScopeCallback,
        cancel: CancellationToken,
    ) -> Result<()> {
        self.inner.watch(progress, scope, cancel).await
    }
}

/// An answerer that records the requests and passes them on.
pub struct Recording {
    inner: Arc<dyn Answerer>,
    pub searches: Mutex<Vec<SearchRequest>>,
    pub asks: Mutex<Vec<(String, AnswerLevel)>>,
    /// Every `AnswerEvent` the answerer sent, over all questions, in order.
    pub answer_events: Arc<Mutex<Vec<AnswerEvent>>>,
}

#[async_trait]
impl Answerer for Recording {
    async fn search(
        &self,
        request: &SearchRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<SearchHit>> {
        self.searches.lock().unwrap().push(request.clone());
        self.inner.search(request, cancel).await
    }

    async fn ask(
        &self,
        question: &str,
        history: &[ChatTurn],
        level: AnswerLevel,
        language: UiLanguage,
        cancel: CancellationToken,
    ) -> Result<AnswerStream> {
        self.asks.lock().unwrap().push((question.to_owned(), level));
        let stream = self
            .inner
            .ask(question, history, level, language, cancel)
            .await?;
        let events = Arc::clone(&self.answer_events);
        Ok(stream
            .inspect(move |item| {
                if let Ok(event) = item {
                    events.lock().unwrap().push(event.clone());
                }
            })
            .boxed())
    }
}

/// A mock knowledge base over the test documents in `C:\Ablage` (not ingested).
pub fn mock_kb(options: Options) -> Parts {
    let files = Arc::new(MockFiles::fixtures());
    let store = Arc::new(MockStore::new());
    let store_dyn: Arc<dyn Store> = options
        .store
        .clone()
        .unwrap_or_else(|| Arc::clone(&store) as Arc<dyn Store>);
    let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
    let index: Arc<dyn Index> = Arc::new(MockIndex::new(
        options.embedder.space(),
        options.config.vector_weight,
    ));
    let ingestor: Arc<dyn Ingestor> = Arc::new(MockIngestor::new(
        Arc::new(MockParser::new()),
        Arc::new(MockChunker::new(
            tokens,
            options.config.chunk_max_tokens as usize,
        )),
        Arc::clone(&options.embedder),
        Arc::clone(&index),
        Arc::clone(&store_dyn),
        Arc::clone(&files),
    ));
    let syncs = Arc::new(AtomicUsize::new(0));
    let callback_max = Arc::new(Mutex::new(Duration::ZERO));
    let events = Arc::new(Mutex::new(Vec::new()));
    let scopes = Arc::new(Mutex::new(Vec::new()));
    let watched = Arc::new(Watched {
        inner: ingestor,
        syncs: Arc::clone(&syncs),
        callback_max: Arc::clone(&callback_max),
        events: Arc::clone(&events),
        scopes: Arc::clone(&scopes),
    });
    let answerer = Arc::new(Recording {
        inner: Arc::new(MockAnswerer::new(
            Arc::clone(&options.embedder),
            index,
            Some(Arc::new(MockReranker)),
            options.generator,
            options.config,
        )),
        searches: Mutex::default(),
        asks: Mutex::default(),
        answer_events: Arc::default(),
    });
    Parts {
        knowledge_base: KnowledgeBase::new(
            watched,
            Arc::clone(&answerer) as Arc<dyn Answerer>,
            store_dyn,
        ),
        answerer,
        files,
        store,
        syncs,
        callback_max,
        events,
        scopes,
    }
}

/// Ingests the test documents (like `seeded_backend`).
pub async fn seed(kb: &KnowledgeBase) {
    kb.add_folder(Path::new(MockFiles::FIXTURE_FOLDER))
        .await
        .unwrap();
    kb.sync(
        Arc::new(|_| {}),
        Arc::new(|_| {}),
        SyncMode::Normal,
        CancellationToken::new(),
    )
    .await
    .unwrap();
}

/// A factory that hands out one knowledge base and records its requests.
pub struct SharedFactory {
    pub knowledge_base: KnowledgeBase,
    pub in_memory: bool,
    pub requests: Mutex<Vec<BuildRequest>>,
}

impl SharedFactory {
    pub fn new(knowledge_base: KnowledgeBase) -> Self {
        Self {
            knowledge_base,
            in_memory: true,
            requests: Mutex::new(Vec::new()),
        }
    }
}

#[async_trait]
impl Factory for SharedFactory {
    async fn build(&self, request: BuildRequest, cancel: CancellationToken) -> Result<Built> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        self.requests.lock().unwrap().push(request);
        Ok(Built {
            knowledge_base: self.knowledge_base.clone(),
            in_memory: self.in_memory,
        })
    }
}

/// A factory that fails with an error, or waits for the token when `None`.
pub struct FailingFactory(pub Option<fn() -> Error>, pub Arc<AtomicBool>);

impl FailingFactory {
    pub fn with(error: fn() -> Error) -> Self {
        Self(Some(error), Arc::new(AtomicBool::new(false)))
    }
    pub fn waiting() -> Self {
        Self(None, Arc::new(AtomicBool::new(false)))
    }
}

#[async_trait]
impl Factory for FailingFactory {
    async fn build(&self, _request: BuildRequest, cancel: CancellationToken) -> Result<Built> {
        self.1.store(true, Ordering::SeqCst);
        match self.0 {
            Some(error) => Err(error()),
            None => {
                cancel.cancelled().await;
                Err(Error::Cancelled)
            }
        }
    }
}

/// A factory that must not be called (usage errors).
pub struct NoFactory;

#[async_trait]
impl Factory for NoFactory {
    async fn build(&self, _request: BuildRequest, _cancel: CancellationToken) -> Result<Built> {
        panic!("the factory must not be called");
    }
}

// --------------------------------------------------------------- test doubles ---

/// Sends the reply up to and including its first word after `Writing`, then waits for
/// `gate` (or the cancel token) before the rest (F-N13).
pub struct FirstWordGenerator {
    pub inner: Arc<MockGenerator>,
    pub gate: Gate,
}

#[async_trait]
impl Generator for FirstWordGenerator {
    fn check_level(&self, level: AnswerLevel) -> Result<()> {
        self.inner.check_level(level)
    }
    async fn count_tokens(&self, level: AnswerLevel, text: &str) -> Result<usize> {
        self.inner.count_tokens(level, text).await
    }
    async fn generate(
        &self,
        request: GenerationRequest,
        cancel: CancellationToken,
    ) -> Result<GenerationStream> {
        let inner = self.inner.generate(request, cancel.clone()).await?;
        let gate = self.gate.clone();
        let mut word_sent = false;
        Ok(inner
            .then(move |item| {
                let wait = word_sent;
                word_sent |= matches!(item, Ok(GenerationEvent::Text(_)));
                let (gate, cancel) = (gate.clone(), cancel.clone());
                async move {
                    if wait {
                        tokio::select! {
                            () = gate.passed() => {}
                            () = cancel.cancelled() => return Err(Error::Cancelled),
                        }
                    }
                    item
                }
            })
            .boxed())
    }
}

/// An embedder whose document embedding waits for the cancel token: an ingest that is
/// still running.
pub struct EndlessEmbedder(pub MockEmbedder);

#[async_trait]
impl Embedder for EndlessEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.0.space()
    }
    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        self.0.embed_query(query).await
    }
    async fn embed_documents(
        &self,
        _chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        cancel.cancelled().await;
        Err(Error::Cancelled)
    }
}

/// A store that fails every change of the settings with `Error::Store`.
pub struct FailingStore(pub MockStore);

#[async_trait]
impl Store for FailingStore {
    async fn upsert_document(&self, record: &DocumentRecord) -> Result<()> {
        self.0.upsert_document(record).await
    }
    async fn document(&self, id: &DocumentId) -> Result<Option<DocumentRecord>> {
        self.0.document(id).await
    }
    async fn document_by_path(&self, path: &Path) -> Result<Option<DocumentRecord>> {
        self.0.document_by_path(path).await
    }
    async fn documents(&self) -> Result<Vec<DocumentRecord>> {
        self.0.documents().await
    }
    async fn delete_document(&self, id: &DocumentId) -> Result<()> {
        self.0.delete_document(id).await
    }
    async fn save_content(&self, document: &Document) -> Result<()> {
        self.0.save_content(document).await
    }
    async fn content(&self, id: &DocumentId) -> Result<Option<Document>> {
        self.0.content(id).await
    }
    async fn save_chat(&self, chat: &Chat) -> Result<()> {
        self.0.save_chat(chat).await
    }
    async fn chat(&self, id: &ChatId) -> Result<Option<Chat>> {
        self.0.chat(id).await
    }
    async fn chats(&self) -> Result<Vec<ChatSummary>> {
        self.0.chats().await
    }
    async fn delete_chat(&self, id: &ChatId) -> Result<()> {
        self.0.delete_chat(id).await
    }
    async fn settings(&self) -> Result<Settings> {
        self.0.settings().await
    }
    async fn save_settings(&self, _settings: &Settings) -> Result<()> {
        Err(Error::Store(
            "disk I/O error while saving the settings".into(),
        ))
    }
    async fn update_settings(&self, _update: SettingsUpdate) -> Result<Settings> {
        Err(Error::Store(
            "disk I/O error while saving the settings".into(),
        ))
    }
}
