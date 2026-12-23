//! Test doubles and helpers shared by the integration tests (F-I12): a scripted
//! generator, recording, hanging and failing components, hits with chosen scores, and
//! readers that check every answer sequence against the contract.

#![allow(dead_code)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use kb_core::mock::{Gate, MockEmbedder, MockIndex, answer_order_violation, fixtures};
use kb_core::{
    Answer, AnswerEvent, AnswerLevel, AnswerPhase, AnswerStream, Answerer, CancellationToken,
    Chunk, ChunkId, Embedder, Embedding, EmbeddingSpace, Error, ErrorKind, GenerationEvent,
    GenerationRequest, GenerationStream, Generator, Index, IndexEntry, PhaseProgress,
    PipelineConfig, Reranker, Result, SearchHit, SearchRequest, UiLanguage, async_trait,
};
use kb_rag::RagAnswerer;

/// A question of the test data.
pub const QUESTION: &str = "Wie oft wird ein Gerät geprüft?";

/// "Within 100 ms" of the criteria, with room for load (ADR 0186: the gate decides).
pub const AT_ONCE: Duration = Duration::from_millis(100);
pub const UNDER_LOAD: Duration = Duration::from_secs(1);

// ---------------------------------------------------------------------------------------
// Errors

/// An error of `kind` with the fixed message `message`.
pub fn error_of(kind: ErrorKind, message: &str) -> Error {
    let m = message.to_owned();
    match kind {
        ErrorKind::Cancelled => Error::Cancelled,
        ErrorKind::InvalidInput => Error::InvalidInput(m),
        ErrorKind::Model => Error::Model(m),
        ErrorKind::EmbeddingMismatch => Error::EmbeddingMismatch(m),
        ErrorKind::Index => Error::Index(m),
        ErrorKind::Io => Error::Io(std::io::Error::other(m)),
        ErrorKind::ModelMissing => Error::ModelMissing(m),
        ErrorKind::Generator => Error::Generator(m),
        other => panic!("no test error for {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// Generator

/// How the scripted generator reports reading the prompt.
#[derive(Clone)]
pub enum Reading {
    /// `ReadingSources` twice (half, then all prompt tokens), like the mock generator.
    Twice,
    /// `ReadingSources` with these progress values, in order.
    Progress(Vec<PhaseProgress>),
}

type CountFn = dyn Fn(&str) -> usize + Send + Sync;

/// Generator double with chosen token counts, replies and failures, recording every
/// call and the calls running at the same time (F-I12).
pub struct ScriptedGenerator {
    count: Box<CountFn>,
    /// Text pieces of an answer call.
    reply: Vec<String>,
    /// Reply of a rewriting call (more than two messages); `None` echoes the last user
    /// message.
    rewrite_reply: Option<String>,
    reading: Reading,
    /// `StartingModel` first in every generation.
    starts_model: bool,
    /// Context limit: a prompt that does not fit together with `max_tokens` ends the
    /// stream with `Err(InvalidInput)` after `ReadingSources`, like package F.
    context: Option<usize>,
    /// `count_tokens` fails with this error (kind, message) after `count_ok` calls.
    count_failure: Option<(ErrorKind, String, usize)>,
    /// `generate` fails before the stream for answer calls.
    start_failure: Option<(ErrorKind, String)>,
    /// The rewriting stream ends with this error.
    rewrite_failure: Option<(ErrorKind, String)>,
    /// The answer stream ends with this error after the reply pieces.
    stream_failure: Option<(ErrorKind, String)>,
    /// Waits for one executor turn before every count and stream item.
    yields: bool,
    /// `count_tokens` of a text containing the pattern waits for the gate first.
    count_gate: Option<(String, Gate)>,
    /// The answer stream hangs after this many items, ignoring the cancel token (a
    /// backend that does not end its stream).
    hang_after: Option<usize>,
    pub counts: Mutex<Vec<(AnswerLevel, String)>>,
    pub requests: Mutex<Vec<GenerationRequest>>,
    /// Calls in flight (counting, or a generation stream not yet dropped).
    in_flight: Arc<AtomicUsize>,
    /// Largest number of calls in flight seen at once.
    pub max_in_flight: Arc<AtomicUsize>,
    /// Calls whose prompt exceeded the context.
    pub over_context: AtomicUsize,
}

impl ScriptedGenerator {
    /// One token per whitespace-separated word, reply `"Antwort [1]."`.
    pub fn new() -> Self {
        Self {
            count: Box::new(|text| text.split_whitespace().count()),
            reply: vec!["Antwort ".into(), "[1].".into()],
            rewrite_reply: None,
            reading: Reading::Twice,
            starts_model: true,
            context: None,
            count_failure: None,
            start_failure: None,
            rewrite_failure: None,
            stream_failure: None,
            yields: false,
            count_gate: None,
            hang_after: None,
            counts: Mutex::new(Vec::new()),
            requests: Mutex::new(Vec::new()),
            in_flight: Arc::new(AtomicUsize::new(0)),
            max_in_flight: Arc::new(AtomicUsize::new(0)),
            over_context: AtomicUsize::new(0),
        }
    }

    pub fn counting(mut self, count: impl Fn(&str) -> usize + Send + Sync + 'static) -> Self {
        self.count = Box::new(count);
        self
    }

    pub fn reply(mut self, pieces: &[&str]) -> Self {
        self.reply = pieces.iter().map(|p| (*p).to_owned()).collect();
        self
    }

    pub fn reply_pieces(mut self, pieces: Vec<String>) -> Self {
        self.reply = pieces;
        self
    }

    pub fn rewriting_to(mut self, text: &str) -> Self {
        self.rewrite_reply = Some(text.into());
        self
    }

    pub fn reading(mut self, reading: Reading) -> Self {
        self.reading = reading;
        self
    }

    pub fn with_context(mut self, tokens: usize) -> Self {
        self.context = Some(tokens);
        self
    }

    pub fn failing_count(mut self, kind: ErrorKind, message: &str, after: usize) -> Self {
        self.count_failure = Some((kind, message.into(), after));
        self
    }

    pub fn failing_start(mut self, kind: ErrorKind, message: &str) -> Self {
        self.start_failure = Some((kind, message.into()));
        self
    }

    pub fn failing_rewrite(mut self, kind: ErrorKind, message: &str) -> Self {
        self.rewrite_failure = Some((kind, message.into()));
        self
    }

    pub fn failing_stream(mut self, kind: ErrorKind, message: &str) -> Self {
        self.stream_failure = Some((kind, message.into()));
        self
    }

    pub fn yielding(mut self) -> Self {
        self.yields = true;
        self
    }

    pub fn gating_counts(mut self, pattern: &str, gate: Gate) -> Self {
        self.count_gate = Some((pattern.into(), gate));
        self
    }

    pub fn hanging_after(mut self, items: usize) -> Self {
        self.hang_after = Some(items);
        self
    }

    /// Calls in flight now.
    pub fn in_flight(&self) -> usize {
        self.in_flight.load(Ordering::SeqCst)
    }

    pub fn counted(&self) -> Vec<(AnswerLevel, String)> {
        self.counts.lock().unwrap().clone()
    }

    pub fn requests(&self) -> Vec<GenerationRequest> {
        self.requests.lock().unwrap().clone()
    }

    /// Answer calls (exactly two messages).
    pub fn answer_requests(&self) -> Vec<GenerationRequest> {
        self.requests()
            .into_iter()
            .filter(|r| r.messages.len() == 2)
            .collect()
    }

    /// Rewriting calls (more than two messages).
    pub fn rewrite_requests(&self) -> Vec<GenerationRequest> {
        self.requests()
            .into_iter()
            .filter(|r| r.messages.len() > 2)
            .collect()
    }

    fn enter(&self) -> InFlight {
        let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_in_flight.fetch_max(now, Ordering::SeqCst);
        InFlight(Arc::clone(&self.in_flight))
    }
}

impl Default for ScriptedGenerator {
    fn default() -> Self {
        Self::new()
    }
}

/// One call in flight; leaves when dropped.
struct InFlight(Arc<AtomicUsize>);

impl Drop for InFlight {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

async fn yield_once() {
    tokio::task::yield_now().await;
}

#[async_trait]
impl Generator for ScriptedGenerator {
    fn check_level(&self, _level: AnswerLevel) -> Result<()> {
        Ok(())
    }

    async fn count_tokens(&self, level: AnswerLevel, text: &str) -> Result<usize> {
        let _flight = self.enter();
        if let Some((pattern, gate)) = &self.count_gate
            && text.contains(pattern.as_str())
        {
            gate.passed().await;
        }
        if self.yields {
            yield_once().await;
        }
        let calls = {
            let mut counts = self.counts.lock().unwrap();
            counts.push((level, text.to_owned()));
            counts.len()
        };
        if let Some((kind, message, after)) = &self.count_failure
            && calls > *after
        {
            return Err(error_of(*kind, message));
        }
        Ok((self.count)(text))
    }

    async fn generate(
        &self,
        request: GenerationRequest,
        cancel: CancellationToken,
    ) -> Result<GenerationStream> {
        let flight = self.enter();
        let rewriting = request.messages.len() > 2;
        self.requests.lock().unwrap().push(request.clone());
        if !rewriting && let Some((kind, message)) = &self.start_failure {
            return Err(error_of(*kind, message));
        }
        let prompt: usize = request
            .messages
            .iter()
            .map(|m| (self.count)(&m.content))
            .sum();
        let total = u32::try_from(prompt).unwrap_or(u32::MAX);
        let mut items: VecDeque<Result<GenerationEvent>> = VecDeque::new();
        let phase = |phase, progress| Ok(GenerationEvent::Phase { phase, progress });
        if self.starts_model {
            items.push_back(phase(AnswerPhase::StartingModel, None));
        }
        match &self.reading {
            Reading::Twice => {
                for done in [total / 2, total] {
                    items.push_back(phase(
                        AnswerPhase::ReadingSources,
                        Some(PhaseProgress { done, total }),
                    ));
                }
            }
            Reading::Progress(steps) => {
                for p in steps {
                    items.push_back(phase(AnswerPhase::ReadingSources, Some(*p)));
                }
            }
        }
        let over = self
            .context
            .is_some_and(|c| prompt + request.max_tokens.unwrap_or(0) as usize > c);
        if over {
            self.over_context.fetch_add(1, Ordering::SeqCst);
            items.push_back(Err(Error::InvalidInput(format!(
                "prompt of {prompt} tokens and {} answer tokens exceed the context of {}",
                request.max_tokens.unwrap_or(0),
                self.context.unwrap_or(0)
            ))));
        } else {
            items.push_back(phase(AnswerPhase::Writing, None));
            if rewriting {
                let text = match &self.rewrite_reply {
                    Some(text) => text.clone(),
                    None => request
                        .messages
                        .last()
                        .map(|m| m.content.clone())
                        .unwrap_or_default(),
                };
                items.push_back(Ok(GenerationEvent::Text(text)));
                if let Some((kind, message)) = &self.rewrite_failure {
                    items.push_back(Err(error_of(*kind, message)));
                }
            } else {
                for piece in &self.reply {
                    items.push_back(Ok(GenerationEvent::Text(piece.clone())));
                }
                if let Some((kind, message)) = &self.stream_failure {
                    items.push_back(Err(error_of(*kind, message)));
                }
            }
        }
        let yields = self.yields;
        let hang_after = if rewriting { None } else { self.hang_after };
        let stream = futures::stream::unfold(
            (items, cancel, false, flight, 0_usize),
            move |(mut items, cancel, finished, flight, sent)| async move {
                if finished {
                    return None;
                }
                if hang_after == Some(sent) {
                    std::future::pending::<()>().await;
                }
                if yields {
                    yield_once().await;
                }
                if cancel.is_cancelled() {
                    return Some((Err(Error::Cancelled), (items, cancel, true, flight, sent)));
                }
                let item = items.pop_front()?;
                let last = item.is_err();
                Some((item, (items, cancel, last, flight, sent + 1)))
            },
        );
        Ok(stream.boxed())
    }
}

// ---------------------------------------------------------------------------------------
// Index, embedder, reranker

/// Index that returns fixed hits (the first `limit`) and records every request.
pub struct FixedIndex {
    hits: Vec<SearchHit>,
    pub seen: Mutex<Vec<SearchRequest>>,
}

impl FixedIndex {
    pub fn new(hits: Vec<SearchHit>) -> Self {
        Self {
            hits,
            seen: Mutex::new(Vec::new()),
        }
    }

    pub fn requests(&self) -> Vec<SearchRequest> {
        self.seen.lock().unwrap().clone()
    }
}

#[async_trait]
impl Index for FixedIndex {
    fn space(&self) -> EmbeddingSpace {
        MockEmbedder::new(64).space()
    }

    async fn add(&self, _entries: &[IndexEntry]) -> Result<()> {
        Ok(())
    }

    async fn delete_document(&self, _id: &kb_core::DocumentId) -> Result<()> {
        Ok(())
    }

    async fn search(&self, request: &SearchRequest, _embedding: &[f32]) -> Result<Vec<SearchHit>> {
        self.seen.lock().unwrap().push(request.clone());
        Ok(self
            .hits
            .iter()
            .take(request.limit as usize)
            .cloned()
            .collect())
    }
}

/// Index whose search never ends (and reports that it started), or fails.
pub enum OddIndex {
    Hangs(Arc<AtomicUsize>),
    Fails(ErrorKind, String),
}

#[async_trait]
impl Index for OddIndex {
    fn space(&self) -> EmbeddingSpace {
        MockEmbedder::new(64).space()
    }

    async fn add(&self, _entries: &[IndexEntry]) -> Result<()> {
        Ok(())
    }

    async fn delete_document(&self, _id: &kb_core::DocumentId) -> Result<()> {
        Ok(())
    }

    async fn search(&self, _request: &SearchRequest, _embedding: &[f32]) -> Result<Vec<SearchHit>> {
        match self {
            Self::Hangs(started) => {
                started.fetch_add(1, Ordering::SeqCst);
                std::future::pending().await
            }
            Self::Fails(kind, message) => Err(error_of(*kind, message)),
        }
    }
}

/// Embedder that fails, and records the queries it got.
pub struct FailingEmbedder(pub ErrorKind, pub String);

#[async_trait]
impl Embedder for FailingEmbedder {
    fn space(&self) -> EmbeddingSpace {
        MockEmbedder::new(64).space()
    }

    async fn embed_query(&self, _query: &str) -> Result<Embedding> {
        Err(error_of(self.0, &self.1))
    }

    async fn embed_documents(
        &self,
        _chunks: &[Chunk],
        _cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        Err(error_of(self.0, &self.1))
    }
}

/// Embedder that counts its calls, embedding like the mock.
#[derive(Default)]
pub struct CountingEmbedder {
    pub calls: AtomicUsize,
    inner: MockEmbedder,
}

#[async_trait]
impl Embedder for CountingEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }

    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.inner.embed_query(query).await
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        self.inner.embed_documents(chunks, cancel).await
    }
}

/// Reranker doubles.
pub enum TestReranker {
    /// The score of each chunk by its text (`score:<value>` at its start), else 0.5.
    ByText,
    /// Every chunk this score.
    Score(f32),
    /// One score fewer than chunks.
    WrongCount,
    /// Fails with this error.
    Fails(ErrorKind, String),
    /// Never ends; counts its starts.
    Hangs(Arc<AtomicUsize>),
}

#[async_trait]
impl Reranker for TestReranker {
    async fn rerank(
        &self,
        _query: &str,
        chunks: &[Chunk],
        _cancel: CancellationToken,
    ) -> Result<Vec<f32>> {
        match self {
            Self::ByText => Ok(chunks.iter().map(|c| score_in(&c.text)).collect()),
            Self::Score(s) => Ok(vec![*s; chunks.len()]),
            Self::WrongCount => Ok(vec![0.5; chunks.len().saturating_sub(1)]),
            Self::Fails(kind, message) => Err(error_of(*kind, message)),
            Self::Hangs(started) => {
                started.fetch_add(1, Ordering::SeqCst);
                std::future::pending().await
            }
        }
    }
}

/// The score written at the start of a chunk text as `score:<value> `.
fn score_in(text: &str) -> f32 {
    text.strip_prefix("score:")
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.5)
}

// ---------------------------------------------------------------------------------------
// Hits

/// A chunk of the test data with id `doc-test#<n>` and `text`.
pub fn chunk(n: usize, text: &str) -> Chunk {
    let mut chunk = fixtures::chunks().remove(0);
    chunk.id = ChunkId(format!("doc-test#{n}"));
    chunk.text = text.to_owned();
    chunk
}

/// A hit on `chunk(n, text)` with the given vector score.
pub fn hit(n: usize, text: &str, vector_score: Option<f32>) -> SearchHit {
    SearchHit {
        chunk: chunk(n, text),
        retrieval_score: 1.0 / (n as f32 + 1.0),
        vector_score,
        rerank_score: None,
    }
}

/// `n` hits with texts `"Quelle <i> ..."` and vector score 0.9.
pub fn hits(n: usize) -> Vec<SearchHit> {
    (0..n)
        .map(|i| hit(i, &format!("Quelle {} über Prüffristen.", i + 1), Some(0.9)))
        .collect()
}

/// Embedder and `MockIndex` over the chunks of the test data.
pub async fn mock_index() -> (Arc<dyn Embedder>, Arc<MockIndex>) {
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::new(1024));
    let index = Arc::new(MockIndex::new(embedder.space(), 0.5));
    let chunks = fixtures::chunks();
    let embeddings = embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    let entries: Vec<IndexEntry> = chunks
        .into_iter()
        .zip(embeddings)
        .map(|(chunk, embedding)| IndexEntry { chunk, embedding })
        .collect();
    index.add(&entries).await.unwrap();
    (embedder, index)
}

// ---------------------------------------------------------------------------------------
// Answerer and reading answers

/// Builds a `RagAnswerer` and unwraps the construction.
pub fn answerer(
    embedder: Arc<dyn Embedder>,
    index: Arc<dyn Index>,
    reranker: Option<Arc<dyn Reranker>>,
    generator: Arc<dyn Generator>,
    config: PipelineConfig,
) -> RagAnswerer {
    RagAnswerer::new(embedder, index, reranker, generator, config).unwrap()
}

/// Answerer over `FixedIndex` hits, no reranker.
pub fn simple(generator: Arc<dyn Generator>, hits: Vec<SearchHit>) -> RagAnswerer {
    answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits)),
        None,
        generator,
        PipelineConfig::default(),
    )
}

/// Reads a whole answer; no item may be an `Err`.
pub async fn collect(stream: AnswerStream) -> Vec<AnswerEvent> {
    stream
        .map(|item| item.expect("the stream of ask yields no Err item"))
        .collect()
        .await
}

/// Asks and reads the whole answer, checking the sequence against the contract.
pub async fn ask_valid(
    answerer: &dyn Answerer,
    question: &str,
    history: &[kb_core::ChatTurn],
    level: AnswerLevel,
) -> Vec<AnswerEvent> {
    let stream = answerer
        .ask(
            question,
            history,
            level,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let events = collect(stream).await;
    assert_valid(&events, !history.is_empty());
    events
}

/// The sequence is valid for its case.
pub fn assert_valid(events: &[AnswerEvent], has_history: bool) {
    if let Some(violation) = answer_order_violation(events, has_history) {
        panic!("invalid sequence: {violation}\n{events:#?}");
    }
}

/// The answer of the final `Done`.
pub fn answer(events: &[AnswerEvent]) -> &Answer {
    match events.last() {
        Some(AnswerEvent::Done { answer }) => answer,
        other => panic!("last event is not Done: {other:?}"),
    }
}

/// The hits of the `Sources` event.
pub fn sources(events: &[AnswerEvent]) -> Vec<SearchHit> {
    events
        .iter()
        .find_map(|e| match e {
            AnswerEvent::Sources { hits } => Some(hits.clone()),
            _ => None,
        })
        .expect("Sources")
}

/// Kinds of the events: phases for `Status`, else the variant name.
pub fn kinds(events: &[AnswerEvent]) -> Vec<String> {
    events
        .iter()
        .map(|e| match e {
            AnswerEvent::Status { phase, .. } => format!("{phase:?}"),
            AnswerEvent::Sources { .. } => "Sources".into(),
            AnswerEvent::Delta { .. } => "Delta".into(),
            AnswerEvent::Done { .. } => "Done".into(),
        })
        .collect()
}

/// The last phase among `events`.
pub fn last_phase(events: &[AnswerEvent]) -> Option<AnswerPhase> {
    events.iter().rev().find_map(|e| match e {
        AnswerEvent::Status { phase, .. } => Some(*phase),
        _ => None,
    })
}

/// Reads events until `stop` holds for the events so far or the stream stalls for
/// `stall`; returns the events read and the stream.
pub async fn read_until(
    stream: &mut AnswerStream,
    stall: Duration,
    stop: impl Fn(&[AnswerEvent]) -> bool,
) -> Vec<AnswerEvent> {
    let mut events = Vec::new();
    while !stop(&events) {
        match tokio::time::timeout(stall, stream.next()).await {
            Ok(Some(item)) => events.push(item.expect("no Err item")),
            Ok(None) | Err(_) => break,
        }
    }
    events
}

/// Reads until the stream stalls for `stall` (nothing more arrives).
pub async fn read_while_ready(stream: &mut AnswerStream, stall: Duration) -> Vec<AnswerEvent> {
    read_until(stream, stall, |_| false).await
}

/// Cancels `cancel`, reads the rest and returns it with the time to `Done`.
pub async fn cancel_and_finish(
    stream: &mut AnswerStream,
    cancel: &CancellationToken,
) -> (Vec<AnswerEvent>, Duration) {
    let started = Instant::now();
    cancel.cancel();
    let mut rest = Vec::new();
    while let Some(item) = tokio::time::timeout(UNDER_LOAD * 5, stream.next())
        .await
        .expect("Done comes after a cancel")
    {
        rest.push(item.expect("no Err item"));
    }
    (rest, started.elapsed())
}

/// Asserts the cancel took effect "at once" (ADR 0186: under load up to 1 s, reported).
pub fn assert_at_once(elapsed: Duration, what: &str) {
    assert!(elapsed < UNDER_LOAD, "{what}: Done after {elapsed:?}");
    if elapsed > AT_ONCE {
        eprintln!("{what}: Done after {elapsed:?} (over 100 ms, under load)");
    }
}

/// A complete turn with `question` and `answer` text.
pub fn turn(question: &str, answer_text: &str) -> kb_core::ChatTurn {
    kb_core::ChatTurn {
        question: question.into(),
        answer: Answer {
            text: answer_text.into(),
            citations: Vec::new(),
            no_sources: false,
            level: AnswerLevel::Fast,
            outcome: kb_core::AnswerOutcome::Complete,
        },
    }
}

/// A facade over `answerer` with a `MockStore` (and an ingestor that is not used).
pub fn facade(
    answerer: Arc<dyn Answerer>,
) -> (kb_core::KnowledgeBase, Arc<kb_core::mock::MockStore>) {
    use kb_core::mock::{
        MockChunker, MockFiles, MockIngestor, MockParser, MockStore, MockTokenCounter,
    };
    let store = Arc::new(MockStore::new());
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::new(64));
    let ingestor = Arc::new(MockIngestor::new(
        Arc::new(MockParser::new()),
        Arc::new(MockChunker::new(Arc::new(MockTokenCounter), 400)),
        Arc::clone(&embedder),
        Arc::new(MockIndex::new(embedder.space(), 0.5)),
        Arc::clone(&store) as Arc<dyn kb_core::Store>,
        Arc::new(MockFiles::fixtures()),
    ));
    let kb = kb_core::KnowledgeBase::new(
        ingestor,
        answerer,
        Arc::clone(&store) as Arc<dyn kb_core::Store>,
    );
    (kb, store)
}
