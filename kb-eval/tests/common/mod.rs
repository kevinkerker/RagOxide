//! Test doubles and helpers for the tests of `kb-eval` (F-N13).
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::stream;
use kb_core::mock::{
    MockAnswerer, MockChunker, MockEmbedder, MockFiles, MockGenerator, MockIndex, MockIngestor,
    MockParser, MockReranker, MockStore, MockTokenCounter,
};
use kb_core::{
    Anchor, Answer, AnswerEvent, AnswerLevel, AnswerOutcome, AnswerPhase, AnswerStream, Answerer,
    BoundingBox, CancellationToken, CellRange, ChatTurn, Chunk, ChunkId, Citation, DocumentId,
    Embedder, Error, FileResult, Generator, HardwareTier, Index, IngestEvent, Ingestor,
    KnowledgeBase, ModelRole, ProgressCallback, Provenance, Result, ScopeCallback, ScopeEvent,
    SearchHit, SearchRequest, SourceFile, Store, SyncMode, TokenCounter, UiLanguage, async_trait,
};
use kb_eval::report::{ModelDescription, RunResult, Wiring};
use kb_eval::{BuildRequest, Built, Console, Environment, Factory};

/// `kb-eval/testdata`.
pub fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata")
}

/// `corpus` of the workspace.
pub fn corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("corpus")
}

/// A writer into a shared buffer.
#[derive(Clone, Default)]
pub struct Buffer(pub Arc<Mutex<Vec<u8>>>);

impl Buffer {
    pub fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).expect("UTF-8")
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

/// Output of a run.
pub struct Ran {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `kb-eval` with `args` (without the program name).
pub async fn run_with(args: &[&str], factory: &dyn Factory, cancel: CancellationToken) -> Ran {
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    run_console(
        args,
        factory,
        cancel,
        &stdout,
        &stderr,
        Box::new(stderr.clone()),
    )
    .await
}

/// Runs with `stderr_writer` in place of the stderr buffer; `stderr` is read afterwards.
pub async fn run_console(
    args: &[&str],
    factory: &dyn Factory,
    cancel: CancellationToken,
    stdout: &Buffer,
    stderr: &Buffer,
    stderr_writer: Box<dyn Write + Send>,
) -> Ran {
    let environment = Environment {
        console: Console {
            stdout: Box::new(stdout.clone()),
            stderr: stderr_writer,
            stderr_is_terminal: false,
        },
        current_dir: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        cancel,
    };
    let mut all = vec!["kb-eval"];
    all.extend_from_slice(args);
    let code = kb_eval::run(all, environment, factory).await;
    Ran {
        code,
        stdout: stdout.text(),
        stderr: stderr.text(),
    }
}

pub async fn run(args: &[&str], factory: &dyn Factory) -> Ran {
    run_with(args, factory, CancellationToken::new()).await
}

/// Reads `run.json` from `folder`.
pub fn result(folder: &Path) -> RunResult {
    let text = std::fs::read_to_string(folder.join("run.json")).expect("run.json");
    serde_json::from_str(&text).expect("a result")
}

/// The usual arguments of a run over the test catalogue.
pub fn testdata_args(data: &Path, out: &Path) -> Vec<String> {
    vec![
        "run".into(),
        "--corpus".into(),
        testdata().display().to_string(),
        "--data-dir".into(),
        data.display().to_string(),
        "--out".into(),
        out.display().to_string(),
        "--load-window-ms".into(),
        "200".into(),
    ]
}

pub fn strs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

fn add_real_files(files: &MockFiles, folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            add_real_files(files, &path);
        } else {
            files.add_file(&path).unwrap();
        }
    }
}

// --------------------------------------------------------------------- chunks ---

/// A chunk of the test document `file` in `testdata/documents` (or in `folder`).
pub fn chunk_in(
    folder: &Path,
    file: &str,
    ordinal: u32,
    anchors: Vec<Anchor>,
    headings: &[&str],
) -> Chunk {
    let stem = Path::new(file)
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let document = DocumentId::new(format!("doc-{stem}"));
    Chunk {
        id: ChunkId::new(&document, ordinal),
        text: format!("text of {file} #{ordinal}"),
        language: None,
        provenance: Provenance {
            source: SourceFile::new(document, &folder.join(file), "hash").unwrap(),
            heading_path: headings.iter().map(|h| (*h).to_owned()).collect(),
            anchors,
        },
    }
}

pub fn chunk(file: &str, ordinal: u32, anchors: Vec<Anchor>, headings: &[&str]) -> Chunk {
    chunk_in(
        &testdata().join("documents"),
        file,
        ordinal,
        anchors,
        headings,
    )
}

pub fn page(page: u32) -> Anchor {
    Anchor::Page {
        page,
        bbox: BoundingBox {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
        },
    }
}

pub fn slide(slide: u32, in_notes: bool) -> Anchor {
    Anchor::Slide { slide, in_notes }
}

pub fn sheet(sheet: &str, start_row: u32, start_col: u32, end_row: u32, end_col: u32) -> Anchor {
    Anchor::Sheet {
        sheet: sheet.into(),
        range: CellRange {
            start_row,
            start_col,
            end_row,
            end_col,
        },
    }
}

pub fn paragraph(element: u32) -> Anchor {
    Anchor::Paragraph { element }
}

pub fn hit(chunk: Chunk) -> SearchHit {
    SearchHit {
        chunk,
        retrieval_score: 0.5,
        vector_score: Some(0.4),
        rerank_score: Some(0.3),
    }
}

/// The chunks the fixed double uses (named after the fixtures of the mocks).
pub struct Chunks;

impl Chunks {
    pub fn p1() -> Chunk {
        chunk("pruefordnung.pdf", 0, vec![page(1)], &["Prüfordnung"])
    }
    pub fn p12() -> Chunk {
        chunk(
            "pruefordnung.pdf",
            1,
            vec![page(1), page(2)],
            &["Prüfordnung", "§ 2 Prüffristen"],
        )
    }
    pub fn w1() -> Chunk {
        chunk("wartung-scan.png", 0, vec![page(1), page(1)], &[])
    }
    pub fn n1() -> Chunk {
        chunk(
            "notizen.md",
            0,
            vec![paragraph(1)],
            &["Notizen zur Prüfung"],
        )
    }
    pub fn s2() -> Chunk {
        chunk("schulung.pptx", 1, vec![slide(2, false)], &[])
    }
    pub fn s2_notes() -> Chunk {
        chunk("schulung.pptx", 3, vec![slide(2, true)], &[])
    }
    pub fn s3() -> Chunk {
        chunk("schulung.pptx", 4, vec![slide(3, false)], &[])
    }
    pub fn budget() -> Chunk {
        chunk("budget.xlsx", 0, vec![sheet("Budget", 2, 1, 4, 3)], &[])
    }
    pub fn budget_notes(ordinal: u32) -> Chunk {
        chunk(
            "budget.xlsx",
            ordinal,
            vec![sheet("Notes", 0, 0, 0, 0)],
            &[],
        )
    }
    pub fn first_day() -> Chunk {
        chunk(
            "onboarding.docx",
            0,
            vec![paragraph(4)],
            &["Onboarding Guide", "First Day"],
        )
    }
    pub fn opening_hours() -> Chunk {
        chunk(
            "faq.html",
            1,
            vec![paragraph(3)],
            &["Frequently Asked Questions", "Opening Hours"],
        )
    }
    pub fn faq_title() -> Chunk {
        chunk(
            "faq.html",
            0,
            vec![paragraph(1)],
            &["Frequently Asked Questions"],
        )
    }
}

// ------------------------------------------------------------- fixed answerer ---

/// One answer of the fixed double.
#[derive(Clone)]
pub enum Reply {
    /// `ask` fails before the stream.
    Error(fn() -> Error),
    /// A stream: optional `Sources`, the text as one delta, `Done`.
    Stream {
        sources: Vec<Chunk>,
        text: String,
        citations: Vec<(u32, Chunk)>,
        outcome: AnswerOutcome,
        no_sources: bool,
    },
}

impl Reply {
    pub fn complete(sources: Vec<Chunk>, text: &str, citations: Vec<(u32, Chunk)>) -> Self {
        Self::Stream {
            sources,
            text: text.into(),
            citations,
            outcome: AnswerOutcome::Complete,
            no_sources: false,
        }
    }
}

/// Fixed hits and answers per question text; records its requests (F-N13).
#[derive(Default)]
pub struct FixedAnswerer {
    pub hits: HashMap<String, Vec<Chunk>>,
    /// Answers per repeat; the last one repeats.
    pub replies: HashMap<String, Vec<Reply>>,
    pub searches: Mutex<Vec<SearchRequest>>,
    pub asks: Mutex<Vec<(String, usize, AnswerLevel)>>,
    counts: Mutex<HashMap<String, usize>>,
}

#[async_trait]
impl Answerer for FixedAnswerer {
    async fn search(
        &self,
        request: &SearchRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<SearchHit>> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        self.searches.lock().unwrap().push(request.clone());
        Ok(self
            .hits
            .get(&request.text)
            .map(|chunks| {
                chunks
                    .iter()
                    .take(request.limit as usize)
                    .cloned()
                    .map(hit)
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn ask(
        &self,
        question: &str,
        history: &[ChatTurn],
        level: AnswerLevel,
        _language: UiLanguage,
        cancel: CancellationToken,
    ) -> Result<AnswerStream> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        self.asks
            .lock()
            .unwrap()
            .push((question.to_owned(), history.len(), level));
        let n = {
            let mut counts = self.counts.lock().unwrap();
            let n = counts.entry(question.to_owned()).or_default();
            *n += 1;
            *n - 1
        };
        let replies = self.replies.get(question).cloned().unwrap_or_default();
        let reply = replies
            .get(n)
            .or(replies.last())
            .cloned()
            .unwrap_or_else(|| Reply::Stream {
                sources: Vec::new(),
                text: "no".into(),
                citations: Vec::new(),
                outcome: AnswerOutcome::Complete,
                no_sources: true,
            });
        let (sources, text, citations, outcome, no_sources) = match reply {
            Reply::Error(error) => return Err(error()),
            Reply::Stream {
                sources,
                text,
                citations,
                outcome,
                no_sources,
            } => (sources, text, citations, outcome, no_sources),
        };
        let mut events = vec![
            AnswerEvent::Status {
                phase: AnswerPhase::Searching,
                progress: None,
            },
            AnswerEvent::Sources {
                hits: sources.into_iter().map(hit).collect(),
            },
        ];
        if !no_sources {
            events.push(AnswerEvent::Status {
                phase: AnswerPhase::Writing,
                progress: None,
            });
            events.push(AnswerEvent::Delta { text: text.clone() });
        }
        events.push(AnswerEvent::Done {
            answer: Answer {
                text,
                citations: citations
                    .into_iter()
                    .map(|(number, chunk)| Citation { number, chunk })
                    .collect(),
                no_sources,
                level,
                outcome,
            },
        });
        Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
    }
}

/// The fixed answers and hits for the test catalogue (values in testdata/expected.md).
/// `repeat_two_extra` adds a citation off the evidence to de-02 in the second answer.
pub fn catalogue_answerer() -> FixedAnswerer {
    let q = |id: &str| question_text(id);
    let mut hits: HashMap<String, Vec<Chunk>> = HashMap::new();
    let fillers = |n: u32| (100..100 + n).map(Chunks::budget_notes).collect::<Vec<_>>();
    hits.insert(q("de-01"), vec![Chunks::p1(), Chunks::p12()]);
    hits.insert(q("de-02"), vec![Chunks::w1()]);
    let mut de03 = vec![Chunks::faq_title(), Chunks::n1()];
    de03.extend(fillers(4));
    de03.push(Chunks::s2());
    hits.insert(q("de-03"), de03);
    let mut de04 = vec![Chunks::s2()];
    de04.extend(fillers(7));
    de04.push(Chunks::s2_notes());
    hits.insert(q("de-04"), de04);
    hits.insert(q("en-01"), vec![Chunks::budget()]);
    let mut en02 = fillers(11);
    en02.push(Chunks::opening_hours());
    hits.insert(q("en-02"), en02);
    hits.insert(q("en-03"), vec![Chunks::faq_title()]);
    hits.insert(q("de-05"), vec![Chunks::p1()]);
    hits.insert(q("en-04"), vec![Chunks::budget_notes(1)]);
    hits.insert(q("en-05"), vec![Chunks::s3()]);

    let mut replies: HashMap<String, Vec<Reply>> = HashMap::new();
    replies.insert(
        q("de-01"),
        vec![Reply::complete(
            vec![Chunks::p12(), Chunks::p1()],
            "Jährlich [1], siehe [1] und [2].",
            vec![(1, Chunks::p12()), (2, Chunks::p1())],
        )],
    );
    replies.insert(
        q("de-02"),
        vec![
            Reply::complete(vec![Chunks::w1()], "Datum [1].", vec![(1, Chunks::w1())]),
            Reply::complete(
                vec![Chunks::w1(), Chunks::p1()],
                "Datum [1][2].",
                vec![(1, Chunks::w1()), (2, Chunks::p1())],
            ),
            Reply::complete(vec![Chunks::w1()], "Datum [1].", vec![(1, Chunks::w1())]),
        ],
    );
    replies.insert(
        q("de-03"),
        vec![Reply::complete(
            vec![Chunks::n1(), Chunks::s2()],
            "Notiz [1], Folie [2].",
            vec![(1, Chunks::n1()), (2, Chunks::s2())],
        )],
    );
    replies.insert(
        q("de-04"),
        vec![Reply::Stream {
            sources: vec![Chunks::s2_notes()],
            text: "Laut [1]".into(),
            citations: vec![(1, Chunks::s2_notes())],
            outcome: AnswerOutcome::Failed {
                kind: kb_core::ErrorKind::Generator,
                message: "the answer model stopped".into(),
            },
            no_sources: false,
        }],
    );
    replies.insert(
        q("en-01"),
        vec![Reply::Stream {
            sources: vec![Chunks::budget()],
            text: "It is [1]".into(),
            citations: vec![(1, Chunks::budget())],
            outcome: AnswerOutcome::Cancelled,
            no_sources: false,
        }],
    );
    replies.insert(
        q("en-02"),
        vec![Reply::complete(
            vec![Chunks::opening_hours(), Chunks::first_day(), Chunks::w1()],
            "At nine [1] [3].",
            vec![(1, Chunks::opening_hours()), (3, Chunks::w1())],
        )],
    );
    replies.insert(
        q("en-03"),
        vec![Reply::Error(|| {
            Error::ModelMissing("answer model of level fast".into())
        })],
    );
    replies.insert(
        q("de-05"),
        vec![Reply::Stream {
            sources: Vec::new(),
            text: "Keine passenden Quellen gefunden.".into(),
            citations: Vec::new(),
            outcome: AnswerOutcome::Complete,
            no_sources: true,
        }],
    );
    replies.insert(
        q("en-04"),
        vec![Reply::complete(
            vec![Chunks::budget_notes(1)],
            "The documents do not say.",
            Vec::new(),
        )],
    );
    replies.insert(
        q("en-05"),
        vec![Reply::complete(
            vec![Chunks::s3()],
            "Slide three [1].",
            vec![(1, Chunks::s3())],
        )],
    );
    FixedAnswerer {
        hits,
        replies,
        ..FixedAnswerer::default()
    }
}

/// The question text of `id` in the test catalogue.
pub fn question_text(id: &str) -> String {
    let text = std::fs::read_to_string(testdata().join("questions.toml")).unwrap();
    let table: toml::Table = toml::from_str(&text).unwrap();
    table["questions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|q| q["id"].as_str() == Some(id))
        .and_then(|q| q["question"].as_str())
        .unwrap()
        .to_owned()
}

// ------------------------------------------------------------------ factories ---

/// What every factory here shares: in-memory components per data folder, rebuilt when
/// the folder was emptied (like the program), and a count of builds.
pub struct Shared {
    pub files: Arc<MockFiles>,
    pub store: Arc<MockStore>,
    pub embedder: Arc<dyn Embedder>,
    pub index: Arc<dyn Index>,
    chunk_max_tokens: u32,
}

#[derive(Default)]
pub struct Cache {
    map: Mutex<HashMap<PathBuf, Arc<Shared>>>,
    pub fresh: AtomicUsize,
}

impl Cache {
    pub fn get(
        &self,
        request: &BuildRequest,
        embedder: impl FnOnce() -> Arc<dyn Embedder>,
    ) -> Arc<Shared> {
        let sentinel = request.data_dir.join("test-store.txt");
        let mut map = self.map.lock().unwrap();
        if sentinel.is_file()
            && let Some(found) = map.get(&request.data_dir)
            && found.chunk_max_tokens == request.config.chunk_max_tokens
        {
            return Arc::clone(found);
        }
        self.fresh.fetch_add(1, Ordering::SeqCst);
        let files = Arc::new(MockFiles::new());
        add_real_files(&files, &request.corpus_documents);
        let embedder = embedder();
        let shared = Arc::new(Shared {
            index: Arc::new(MockIndex::new(
                embedder.space(),
                request.config.vector_weight,
            )),
            embedder,
            store: Arc::new(MockStore::new()),
            files,
            chunk_max_tokens: request.config.chunk_max_tokens,
        });
        std::fs::write(&sentinel, "test").unwrap();
        map.insert(request.data_dir.clone(), Arc::clone(&shared));
        shared
    }

    pub fn latest(&self) -> Arc<Shared> {
        Arc::clone(self.map.lock().unwrap().values().next().unwrap())
    }
}

pub fn wiring(reranker: bool, models_file_sha256: Option<String>) -> Wiring {
    Wiring {
        mock: true,
        models: vec![ModelDescription {
            role: ModelRole::Embedding,
            id: "test-embedder".into(),
            revision: None,
        }],
        models_file_sha256,
        hardware_tier: HardwareTier::Supported,
        reranker,
        build_label: None,
    }
}

fn ingestor(shared: &Shared, chunk_max_tokens: u32) -> Arc<MockIngestor> {
    let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
    let store: Arc<dyn Store> = Arc::clone(&shared.store) as Arc<dyn Store>;
    Arc::new(MockIngestor::new(
        Arc::new(MockParser::new()),
        Arc::new(MockChunker::new(tokens, chunk_max_tokens as usize)),
        Arc::clone(&shared.embedder),
        Arc::clone(&shared.index),
        store,
        Arc::clone(&shared.files),
    ))
}

fn models_sha(request: &BuildRequest) -> Option<String> {
    request
        .models
        .as_ref()
        .map(|p| kb_core::content_hash(std::fs::File::open(p).unwrap()).unwrap())
}

/// Mock ingest of the corpus folder and the fixed answerer.
pub struct FixedFactory {
    pub answerer: Arc<FixedAnswerer>,
    pub reranker: bool,
    pub cache: Cache,
    pub builds: AtomicUsize,
}

impl FixedFactory {
    pub fn new(answerer: FixedAnswerer) -> Self {
        Self {
            answerer: Arc::new(answerer),
            reranker: true,
            cache: Cache::default(),
            builds: AtomicUsize::new(0),
        }
    }
}

#[async_trait]
impl Factory for FixedFactory {
    async fn build(&self, request: BuildRequest, _cancel: CancellationToken) -> Result<Built> {
        self.builds.fetch_add(1, Ordering::SeqCst);
        let shared = self.cache.get(&request, || {
            Arc::new(MockEmbedder::default()) as Arc<dyn Embedder>
        });
        let store: Arc<dyn Store> = Arc::clone(&shared.store) as Arc<dyn Store>;
        Ok(Built {
            knowledge_base: KnowledgeBase::new(
                ingestor(&shared, request.config.chunk_max_tokens),
                Arc::clone(&self.answerer) as Arc<dyn Answerer>,
                store,
            ),
            wiring: wiring(self.reranker, models_sha(&request)),
        })
    }
}

/// The full mock pipeline (ingest and answers), like the program.
pub struct MockKbFactory {
    pub cache: Cache,
    pub generator: Option<Arc<dyn Generator>>,
    pub embedder: Option<Arc<dyn Embedder>>,
}

impl MockKbFactory {
    pub fn new() -> Self {
        Self {
            cache: Cache::default(),
            generator: None,
            embedder: None,
        }
    }
}

#[async_trait]
impl Factory for MockKbFactory {
    async fn build(&self, request: BuildRequest, _cancel: CancellationToken) -> Result<Built> {
        let embedder = self.embedder.clone();
        let shared = self.cache.get(&request, move || {
            embedder.unwrap_or_else(|| Arc::new(MockEmbedder::default()))
        });
        let generator = self.generator.clone().unwrap_or_else(|| {
            Arc::new(MockGenerator::new("Antwort mit Quelle [1].")) as Arc<dyn Generator>
        });
        let answerer = Arc::new(MockAnswerer::new(
            Arc::clone(&shared.embedder),
            Arc::clone(&shared.index),
            Some(Arc::new(MockReranker)),
            generator,
            request.config.clone(),
        ));
        let store: Arc<dyn Store> = Arc::clone(&shared.store) as Arc<dyn Store>;
        Ok(Built {
            knowledge_base: KnowledgeBase::new(
                ingestor(&shared, request.config.chunk_max_tokens),
                answerer,
                store,
            ),
            wiring: wiring(true, models_sha(&request)),
        })
    }
}

/// A writer that needs `delay` for every write (N06).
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

/// An ingestor that times every callback and records the events (N06).
pub struct Timed {
    inner: Arc<dyn Ingestor>,
    pub callback_max: Arc<Mutex<Duration>>,
    pub events: Arc<Mutex<Vec<IngestEvent>>>,
}

#[async_trait]
impl Ingestor for Timed {
    async fn sync(
        &self,
        progress: ProgressCallback,
        scope: ScopeCallback,
        mode: SyncMode,
        cancel: CancellationToken,
    ) -> Result<Vec<FileResult>> {
        let (max, events) = (Arc::clone(&self.callback_max), Arc::clone(&self.events));
        let timed: ProgressCallback = Arc::new(move |event: IngestEvent| {
            events.lock().unwrap().push(event.clone());
            let start = Instant::now();
            progress(event);
            let took = start.elapsed();
            let mut max = max.lock().unwrap();
            *max = (*max).max(took);
        });
        let max = Arc::clone(&self.callback_max);
        let timed_scope: ScopeCallback = Arc::new(move |event: ScopeEvent| {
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

/// Mock ingest with timed callbacks and the fixed answerer.
pub struct TimedFactory {
    pub answerer: Arc<FixedAnswerer>,
    pub cache: Cache,
    pub callback_max: Arc<Mutex<Duration>>,
    pub events: Arc<Mutex<Vec<IngestEvent>>>,
}

impl TimedFactory {
    pub fn new(answerer: FixedAnswerer) -> Self {
        Self {
            answerer: Arc::new(answerer),
            cache: Cache::default(),
            callback_max: Arc::default(),
            events: Arc::default(),
        }
    }
}

#[async_trait]
impl Factory for TimedFactory {
    async fn build(&self, request: BuildRequest, _cancel: CancellationToken) -> Result<Built> {
        let shared = self.cache.get(&request, || {
            Arc::new(MockEmbedder::default()) as Arc<dyn Embedder>
        });
        let store: Arc<dyn Store> = Arc::clone(&shared.store) as Arc<dyn Store>;
        let ingestor = Arc::new(Timed {
            inner: ingestor(&shared, request.config.chunk_max_tokens),
            callback_max: Arc::clone(&self.callback_max),
            events: Arc::clone(&self.events),
        });
        Ok(Built {
            knowledge_base: KnowledgeBase::new(
                ingestor,
                Arc::clone(&self.answerer) as Arc<dyn Answerer>,
                store,
            ),
            wiring: wiring(true, models_sha(&request)),
        })
    }
}

/// A factory that always fails with `error`.
pub struct FailingFactory(pub fn() -> Error);

#[async_trait]
impl Factory for FailingFactory {
    async fn build(&self, _request: BuildRequest, _cancel: CancellationToken) -> Result<Built> {
        Err((self.0)())
    }
}

/// Removes `dir` when dropped, also after a panic (N38).
pub fn temp() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("kb-eval-test-")
        .tempdir()
        .unwrap()
}
