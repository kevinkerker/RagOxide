//! No new parse during an answer in „Gründlich“ on machines with at most 16 GB (ADR 0326):
//! the pause with doubles for parser and answerer, and over the real wiring with a model
//! hub that reports the RAM.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc;
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerStream, Answerer, CancellationToken, ChatTurn, Document,
    DocumentId, DocumentStatus, Error, ErrorKind, HardwareInfo, HardwareTier, MissingModelFile,
    ModelHub, ModelProgressCallback, ModelStorage, Parser, ResolvedModel, Result, SearchHit,
    SearchRequest, SourceFile, UiLanguage, async_trait,
};
use ragoxide_app::api::{FolderPurpose, OperationId};
use ragoxide_app::ingest_pause::{
    IngestPause, PAUSE_INGEST_MAX_RAM_BYTES, PausingAnswerer, PausingParser,
};
use ragoxide_app::wiring::{Components, Wired, wire};
use tokio::sync::Semaphore;

use common::{config, no_events, test_models_in};

const GIB: u64 = 1024 * 1024 * 1024;
/// Time in which a parse that is not held back has surely started.
const SETTLE: Duration = Duration::from_millis(200);

/// Counts the parses that start; each runs until `gate` gives a permit.
struct ParserDouble {
    started: AtomicUsize,
    finished: AtomicUsize,
    gate: Semaphore,
}

impl ParserDouble {
    fn open() -> Arc<Self> {
        Self::with_permits(Semaphore::MAX_PERMITS)
    }

    fn with_permits(permits: usize) -> Arc<Self> {
        Arc::new(Self {
            started: AtomicUsize::new(0),
            finished: AtomicUsize::new(0),
            gate: Semaphore::new(permits),
        })
    }

    fn started(&self) -> usize {
        self.started.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl Parser for ParserDouble {
    async fn parse(&self, _source: &SourceFile, _cancel: CancellationToken) -> Result<Document> {
        self.started.fetch_add(1, Ordering::SeqCst);
        self.gate.acquire().await.unwrap().forget();
        self.finished.fetch_add(1, Ordering::SeqCst);
        Err(Error::Parse("parser double".into()))
    }
}

/// How the answerer double answers.
#[derive(Clone, Copy)]
enum Answer {
    /// A stream that ends when the test drops its sender.
    Stream,
    /// The call fails.
    Fail,
    /// The call never returns.
    Never,
}

/// Answers as told; hands the sender of each stream to the test.
struct AnswererDouble {
    answer: Answer,
    senders: std::sync::Mutex<Vec<mpsc::UnboundedSender<Result<AnswerEvent>>>>,
}

impl AnswererDouble {
    fn new(answer: Answer) -> Arc<Self> {
        Arc::new(Self {
            answer,
            senders: std::sync::Mutex::default(),
        })
    }

    /// Ends the streams handed out so far.
    fn end_streams(&self) {
        self.senders.lock().unwrap().clear();
    }
}

#[async_trait]
impl Answerer for AnswererDouble {
    async fn search(
        &self,
        _request: &SearchRequest,
        _cancel: CancellationToken,
    ) -> Result<Vec<SearchHit>> {
        Ok(Vec::new())
    }

    async fn ask(
        &self,
        _question: &str,
        _history: &[ChatTurn],
        _level: AnswerLevel,
        _language: UiLanguage,
        _cancel: CancellationToken,
    ) -> Result<AnswerStream> {
        match self.answer {
            Answer::Stream => {
                let (sender, receiver) = mpsc::unbounded();
                self.senders.lock().unwrap().push(sender);
                Ok(receiver.boxed())
            }
            Answer::Fail => Err(Error::Generator("answerer double".into())),
            Answer::Never => futures::future::pending().await,
        }
    }
}

/// Parser and answerer over one pause.
struct Pair {
    parser: Arc<PausingParser>,
    answerer: Arc<PausingAnswerer>,
    parses: Arc<ParserDouble>,
    answers: Arc<AnswererDouble>,
    pause: IngestPause,
}

fn pair(total_ram_bytes: u64, parses: Arc<ParserDouble>, answer: Answer) -> Pair {
    let pause = IngestPause::new(total_ram_bytes, 16 * GIB);
    let answers = AnswererDouble::new(answer);
    Pair {
        parser: Arc::new(PausingParser::new(parses.clone(), pause.clone())),
        answerer: Arc::new(PausingAnswerer::new(answers.clone(), pause.clone())),
        parses,
        answers,
        pause,
    }
}

fn source() -> SourceFile {
    SourceFile {
        document_id: DocumentId("d".into()),
        path: PathBuf::from("/nowhere/datei.pdf"),
        name: "datei.pdf".into(),
        content_hash: "0".repeat(64),
    }
}

async fn ask(answerer: &PausingAnswerer, level: AnswerLevel) -> Result<AnswerStream> {
    answerer
        .ask(
            "Wie oft?",
            &[],
            level,
            UiLanguage::default(),
            CancellationToken::new(),
        )
        .await
}

/// Starts a parse in its own task.
fn spawn_parse(parser: &Arc<PausingParser>) -> tokio::task::JoinHandle<Result<Document>> {
    let parser = Arc::clone(parser);
    tokio::spawn(async move { parser.parse(&source(), CancellationToken::new()).await })
}

/// Waits until `started` parses began, at most five seconds.
async fn until_started(parses: &ParserDouble, started: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while parses.started() < started {
        assert!(Instant::now() < deadline, "the parse did not start");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[test]
fn the_limit_is_16_gib_and_includes_it() {
    assert_eq!(PAUSE_INGEST_MAX_RAM_BYTES, 16 * GIB);
    assert!(IngestPause::for_machine(16 * GIB).is_active());
    // Windows reports a little less than built in.
    assert!(IngestPause::for_machine(15 * GIB + GIB / 2).is_active());
    assert!(IngestPause::for_machine(8 * GIB).is_active());
    assert!(!IngestPause::for_machine(16 * GIB + 1).is_active());
    assert!(!IngestPause::for_machine(18 * GIB).is_active());
    assert!(!IngestPause::for_machine(32 * GIB).is_active());
}

#[tokio::test]
async fn on_16_gb_no_parse_starts_during_a_thorough_answer_and_after_its_end_it_does() {
    let p = pair(16 * GIB, ParserDouble::open(), Answer::Stream);
    let mut stream = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    let parse = spawn_parse(&p.parser);
    tokio::time::sleep(SETTLE).await;
    assert_eq!(p.parses.started(), 0, "no parse during the answer");
    assert_eq!(p.pause.waiting(), 1);
    // The stream ends; the caller still holds it.
    p.answers.end_streams();
    assert!(stream.next().await.is_none());
    until_started(&p.parses, 1).await;
    let error = parse.await.unwrap().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Parse, "the parse ran normally");
    assert_eq!(p.pause.waiting(), 0);
    drop(stream);
}

#[tokio::test]
async fn dropping_the_answer_stream_lets_parsing_go_on() {
    // A cancelled answer or one whose consumer went away drops its stream.
    let p = pair(16 * GIB, ParserDouble::open(), Answer::Stream);
    let stream = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    let parse = spawn_parse(&p.parser);
    tokio::time::sleep(SETTLE).await;
    assert_eq!(p.parses.started(), 0);
    drop(stream);
    until_started(&p.parses, 1).await;
    parse.await.unwrap().unwrap_err();
}

#[tokio::test]
async fn a_failed_answer_holds_nothing_back() {
    let p = pair(16 * GIB, ParserDouble::open(), Answer::Fail);
    ask(&p.answerer, AnswerLevel::Thorough).await.err().unwrap();
    spawn_parse(&p.parser).await.unwrap().unwrap_err();
    assert_eq!(p.parses.started(), 1);
}

#[tokio::test]
async fn an_abandoned_call_lets_parsing_go_on() {
    let p = pair(16 * GIB, ParserDouble::open(), Answer::Never);
    let answerer = Arc::clone(&p.answerer);
    let call = tokio::spawn(async move {
        let _ = ask(&answerer, AnswerLevel::Thorough).await;
    });
    tokio::time::sleep(SETTLE).await;
    let parse = spawn_parse(&p.parser);
    tokio::time::sleep(SETTLE).await;
    assert_eq!(p.parses.started(), 0, "the call already holds the pause");
    call.abort();
    let _ = call.await;
    until_started(&p.parses, 1).await;
    parse.await.unwrap().unwrap_err();
}

#[tokio::test]
async fn parsing_waits_for_the_last_of_two_answers() {
    let p = pair(16 * GIB, ParserDouble::open(), Answer::Stream);
    let first = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    let second = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    let parse = spawn_parse(&p.parser);
    drop(first);
    tokio::time::sleep(SETTLE).await;
    assert_eq!(p.parses.started(), 0);
    drop(second);
    until_started(&p.parses, 1).await;
    parse.await.unwrap().unwrap_err();
}

#[tokio::test]
async fn a_running_parse_ends_normally_and_the_next_one_waits() {
    let p = pair(16 * GIB, ParserDouble::with_permits(0), Answer::Stream);
    let running = spawn_parse(&p.parser);
    until_started(&p.parses, 1).await;
    let stream = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    p.parses.gate.add_permits(2);
    let error = running.await.unwrap().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Parse, "not cancelled: {error}");
    let next = spawn_parse(&p.parser);
    tokio::time::sleep(SETTLE).await;
    assert_eq!(p.parses.started(), 1, "the next file waits");
    drop(stream);
    until_started(&p.parses, 2).await;
    next.await.unwrap().unwrap_err();
}

#[tokio::test]
async fn a_waiting_parse_ends_on_cancellation() {
    let p = pair(16 * GIB, ParserDouble::open(), Answer::Stream);
    let _stream = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    let cancel = CancellationToken::new();
    let parser = Arc::clone(&p.parser);
    let token = cancel.clone();
    let parse = tokio::spawn(async move { parser.parse(&source(), token).await });
    tokio::time::sleep(SETTLE).await;
    cancel.cancel();
    let error = parse.await.unwrap().unwrap_err();
    assert!(matches!(error, Error::Cancelled), "{error}");
    assert_eq!(p.parses.started(), 0);
    assert_eq!(p.pause.waiting(), 0);
}

#[tokio::test]
async fn above_16_gb_nothing_waits() {
    let p = pair(16 * GIB + 1, ParserDouble::open(), Answer::Stream);
    assert!(!p.pause.is_active());
    let _stream = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    spawn_parse(&p.parser).await.unwrap().unwrap_err();
    assert_eq!(p.parses.started(), 1);
}

#[tokio::test]
async fn other_levels_hold_nothing_back() {
    for level in [AnswerLevel::Fast, AnswerLevel::Balanced] {
        let p = pair(16 * GIB, ParserDouble::open(), Answer::Stream);
        let _stream = ask(&p.answerer, level).await.unwrap();
        spawn_parse(&p.parser).await.unwrap().unwrap_err();
        assert_eq!(p.parses.started(), 1, "{level:?}");
    }
}

/// The wait runs on the executor without blocking it: on a runtime with one thread a
/// timer and the answer go on while a parse waits.
#[test]
fn waiting_blocks_no_executor_thread() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let p = pair(16 * GIB, ParserDouble::open(), Answer::Stream);
            let mut stream = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
            let parse = spawn_parse(&p.parser);
            tokio::time::sleep(SETTLE).await;
            assert_eq!(p.pause.waiting(), 1, "the parse waits");
            assert_eq!(p.parses.started(), 0);
            p.answers.end_streams();
            assert!(stream.next().await.is_none());
            parse.await.unwrap().unwrap_err();
            assert_eq!(p.parses.started(), 1);
        });
        done.send(()).unwrap();
    });
    finished
        .recv_timeout(Duration::from_secs(20))
        .expect("the runtime with one thread went on");
}

/// The real model hub with another amount of RAM.
struct RamHub {
    inner: Arc<dyn ModelHub>,
    total_ram_bytes: u64,
}

#[async_trait]
impl ModelHub for RamHub {
    fn hardware(&self) -> Result<HardwareInfo> {
        let mut hardware = self.inner.hardware()?;
        hardware.total_ram_bytes = self.total_ram_bytes;
        Ok(hardware)
    }

    fn storage(&self) -> Result<ModelStorage> {
        self.inner.storage()
    }

    async fn provide(
        &self,
        tier: HardwareTier,
        level: AnswerLevel,
        source: Option<PathBuf>,
        progress: ModelProgressCallback,
        cancel: CancellationToken,
    ) -> Result<Vec<ResolvedModel>> {
        self.inner
            .provide(tier, level, source, progress, cancel)
            .await
    }

    async fn missing(
        &self,
        tier: HardwareTier,
        level: AnswerLevel,
    ) -> Result<Vec<MissingModelFile>> {
        self.inner.missing(tier, level).await
    }
}

/// Wires with a hub that reports `total_ram_bytes`, a missing parse worker (a parse that
/// starts fails the file with `parse` at once), the models provided and a folder with
/// one Markdown file; returns the wiring and the record status of the file.
async fn wired_with(root: &std::path::Path, total_ram_bytes: u64) -> (Wired, PathBuf) {
    let models = test_models_in(root, 768);
    let folder = root.join("Dokumente");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("pruefung.md");
    std::fs::write(&file, "# Prüfintervall\n\nJedes Jahr.\n").unwrap();
    let mut config = config(&root.join("data"), &models.manifest, None);
    config.programs.parse_worker = root.join("no-worker-here");
    let mut components = Components::default();
    let build_hub = Arc::clone(&components.build_hub);
    components.build_hub = Arc::new(move |manifest, dir| {
        Ok(Arc::new(RamHub {
            inner: build_hub(manifest, dir)?,
            total_ram_bytes,
        }) as Arc<dyn ModelHub>)
    });
    let wired = wire(config, components, no_events()).await.unwrap();
    let backend = &wired.backend;
    backend.allow_picked(FolderPurpose::OfflinePackage, &models.package);
    backend
        .provide_models(
            OperationId("p".into()),
            AnswerLevel::Fast,
            Some(models.package.clone()),
        )
        .await
        .unwrap();
    (wired, kb_core::canonical_path(&file).unwrap_or(file))
}

/// Registers the folder and starts a synchronisation in the background.
async fn read_in(wired: &Wired, root: &std::path::Path) {
    let folder = root.join("Dokumente");
    wired.backend.allow_picked(FolderPurpose::Watch, &folder);
    wired.backend.add_folder(&folder).await.unwrap();
}

async fn status(wired: &Wired, file: &std::path::Path) -> Option<DocumentStatus> {
    wired
        .backend
        .list_documents()
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.path == file)
        .map(|r| r.status)
}

async fn until_failed(wired: &Wired, file: &std::path::Path) -> DocumentStatus {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status @ DocumentStatus::Failed { .. }) = status(wired, file).await {
            return status;
        }
        assert!(Instant::now() < deadline, "the file was not read in");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn on_16_gb_the_wired_parser_waits_for_a_thorough_answer() {
    let root = tempfile::tempdir().unwrap();
    let (wired, file) = wired_with(root.path(), 16 * GIB).await;
    assert!(wired.ingest_pause.is_active());
    let hold = wired.ingest_pause.hold();
    read_in(&wired, root.path()).await;
    let deadline = Instant::now() + Duration::from_secs(30);
    while wired.ingest_pause.waiting() == 0 {
        assert!(Instant::now() < deadline, "no parse waits");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(SETTLE).await;
    assert!(
        !matches!(
            status(&wired, &file).await,
            Some(DocumentStatus::Failed { .. })
        ),
        "the parse did not start during the answer"
    );
    drop(hold);
    let DocumentStatus::Failed { kind, message } = until_failed(&wired, &file).await else {
        unreachable!()
    };
    assert_eq!(kind, ErrorKind::Parse, "{message}");
    wired.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn above_16_gb_the_wired_parser_does_not_wait() {
    let root = tempfile::tempdir().unwrap();
    let (wired, file) = wired_with(root.path(), 32 * GIB).await;
    assert!(!wired.ingest_pause.is_active());
    let _hold = wired.ingest_pause.hold();
    read_in(&wired, root.path()).await;
    let DocumentStatus::Failed { kind, message } = until_failed(&wired, &file).await else {
        unreachable!()
    };
    assert_eq!(kind, ErrorKind::Parse, "{message}");
    wired.shutdown().await;
}
