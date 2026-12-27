//! No new parse during an answer in „Gründlich“ and while its model is loaded, on machines
//! with at most 16 GB (ADR 0326, ADR 0327): the pause with doubles for parser, answerer and
//! the resident level, with the answer model over the stand-in server and a short idle
//! time, and over the real wiring with a model hub that reports the RAM.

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
    ModelHub, ModelManifest, ModelProgressCallback, ModelStorage, Parser, ResolvedModel, Result,
    SearchHit, SearchRequest, SourceFile, UiLanguage, async_trait,
};
use ragoxide_app::api::{FolderPurpose, OperationId};
use ragoxide_app::ingest_pause::{
    IngestPause, PAUSE_INGEST_MAX_RAM_BYTES, PausingAnswerer, PausingParser,
};
use ragoxide_app::wiring::{Components, Wired, wire};
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, watch};

use common::{GENERATOR_ID, TestModels, config, fake_server, no_events, test_models_in};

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

/// The pause with a resident level the test sets (ADR 0327).
fn pair_following(total_ram_bytes: u64) -> (Pair, watch::Sender<Option<AnswerLevel>>) {
    let p = pair(total_ram_bytes, ParserDouble::open(), Answer::Stream);
    let (resident, receiver) = watch::channel(None);
    p.pause.follow_model(receiver);
    (p, resident)
}

/// Waits until a parse waits, at most five seconds.
async fn until_waiting(pause: &IngestPause, waiting: usize) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while pause.waiting() < waiting {
        assert!(Instant::now() < deadline, "no parse waits");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn on_16_gb_no_parse_starts_while_the_thorough_model_is_resident() {
    let (p, resident) = pair_following(16 * GIB);
    resident.send_replace(Some(AnswerLevel::Thorough));
    tokio::time::sleep(SETTLE).await;
    let parse = spawn_parse(&p.parser);
    until_waiting(&p.pause, 1).await;
    tokio::time::sleep(SETTLE).await;
    assert_eq!(p.parses.started(), 0, "no parse while the model is loaded");
    // Unloaded after the idle time (or ended by a crash): the parse starts.
    resident.send_replace(None);
    until_started(&p.parses, 1).await;
    parse.await.unwrap().unwrap_err();
}

#[tokio::test]
async fn after_a_thorough_answer_parsing_waits_until_the_model_is_unloaded() {
    let (p, resident) = pair_following(16 * GIB);
    // `ask` holds the pause before the model loads; loading makes it resident.
    let mut stream = ask(&p.answerer, AnswerLevel::Thorough).await.unwrap();
    resident.send_replace(Some(AnswerLevel::Thorough));
    let parse = spawn_parse(&p.parser);
    until_waiting(&p.pause, 1).await;
    p.answers.end_streams();
    assert!(stream.next().await.is_none());
    drop(stream);
    tokio::time::sleep(SETTLE).await;
    assert_eq!(
        p.parses.started(),
        0,
        "the model stays loaded after the answer"
    );
    resident.send_replace(None);
    until_started(&p.parses, 1).await;
    parse.await.unwrap().unwrap_err();
}

#[tokio::test]
async fn a_switch_to_another_level_lets_parsing_go_on() {
    let (p, resident) = pair_following(16 * GIB);
    resident.send_replace(Some(AnswerLevel::Thorough));
    tokio::time::sleep(SETTLE).await;
    let parse = spawn_parse(&p.parser);
    until_waiting(&p.pause, 1).await;
    resident.send_replace(Some(AnswerLevel::Balanced));
    until_started(&p.parses, 1).await;
    parse.await.unwrap().unwrap_err();
    // Fast and Balanced hold nothing back.
    for level in [AnswerLevel::Fast, AnswerLevel::Balanced] {
        resident.send_replace(Some(level));
        tokio::time::sleep(SETTLE).await;
        spawn_parse(&p.parser).await.unwrap().unwrap_err();
    }
    assert_eq!(p.parses.started(), 3);
}

#[tokio::test]
async fn a_dropped_answer_model_lets_parsing_go_on() {
    // The end of the app drops the answer model and with it the sender.
    let (p, resident) = pair_following(16 * GIB);
    resident.send_replace(Some(AnswerLevel::Thorough));
    tokio::time::sleep(SETTLE).await;
    let parse = spawn_parse(&p.parser);
    until_waiting(&p.pause, 1).await;
    drop(resident);
    until_started(&p.parses, 1).await;
    parse.await.unwrap().unwrap_err();
}

#[tokio::test]
async fn above_16_gb_the_resident_model_holds_nothing_back() {
    let (p, resident) = pair_following(16 * GIB + 1);
    resident.send_replace(Some(AnswerLevel::Thorough));
    tokio::time::sleep(SETTLE).await;
    spawn_parse(&p.parser).await.unwrap().unwrap_err();
    assert_eq!(p.parses.started(), 1);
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
    wired_over(root, total_ram_bytes, &models, AnswerLevel::Fast, None).await
}

/// [`wired_with`] over `models` with the models of `level` provided and `server` as
/// `llama-server`.
async fn wired_over(
    root: &std::path::Path,
    total_ram_bytes: u64,
    models: &TestModels,
    level: AnswerLevel,
    server: Option<PathBuf>,
) -> (Wired, PathBuf) {
    wired_emitting(root, total_ram_bytes, models, level, server, no_events()).await
}

/// [`wired_over`] with `emit` receiving the events of the backend.
async fn wired_emitting(
    root: &std::path::Path,
    total_ram_bytes: u64,
    models: &TestModels,
    level: AnswerLevel,
    server: Option<PathBuf>,
    emit: ragoxide_app::backend::EventSink,
) -> (Wired, PathBuf) {
    let folder = root.join("Dokumente");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("pruefung.md");
    std::fs::write(&file, "# Prüfintervall\n\nJedes Jahr.\n").unwrap();
    let mut config = config(&root.join("data"), &models.manifest, server);
    config.programs.parse_worker = root.join("no-worker-here");
    let mut components = Components::default();
    let build_hub = Arc::clone(&components.build_hub);
    components.build_hub = Arc::new(move |manifest, dir| {
        Ok(Arc::new(RamHub {
            inner: build_hub(manifest, dir)?,
            total_ram_bytes,
        }) as Arc<dyn ModelHub>)
    });
    let wired = wire(config, components, emit).await.unwrap();
    let backend = &wired.backend;
    backend.allow_picked(FolderPurpose::OfflinePackage, &models.package);
    backend
        .provide_models(OperationId("p".into()), level, Some(models.package.clone()))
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

/// Id of the test answer model of „Gründlich“.
const THOROUGH_ID: &str = "test-generator-thorough";

/// The test models with an answer model of „Gründlich“ (the stand-in file of the fast one
/// under another id) in manifest and offline package.
fn thorough_models(root: &std::path::Path) -> TestModels {
    let mut models = test_models_in(root, 768);
    let source = models.package.join(GENERATOR_ID).join("model.gguf");
    let target = models.package.join(THOROUGH_ID).join("model.gguf");
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::copy(&source, &target).unwrap();
    let bytes = std::fs::read(&target).unwrap();
    let sha: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    models.manifest.push_str(&format!(
        r#"
[[models]]
id = "{THOROUGH_ID}"
name = "test answer model thorough"
role = "generator"
level = "thorough"
tiers = ["supported", "below_minimum"]
preference = 1
license = "FSL-1.1-ALv2"
source = "test"

[[models.files]]
path = "model.gguf"
sha256 = "{sha}"
size_bytes = {}
"#,
        bytes.len()
    ));
    models
}

/// Whether the pause still holds `SETTLE` after the call.
async fn holds(pause: &IngestPause) -> bool {
    tokio::time::timeout(SETTLE, pause.wait(&CancellationToken::new()))
        .await
        .is_err()
}

/// Waits until the pause no longer holds, at most `limit`.
async fn until_free(pause: &IngestPause, limit: Duration) {
    tokio::time::timeout(limit, pause.wait(&CancellationToken::new()))
        .await
        .expect("the pause still holds")
        .unwrap();
}

/// ADR 0327 with the real answer model over the stand-in server and an idle time of
/// 1.5 s: after an answer in „Gründlich“ no parse starts until the model is unloaded,
/// then it does.
#[tokio::test(flavor = "multi_thread")]
async fn with_a_short_idle_time_parsing_goes_on_once_the_thorough_model_is_unloaded() {
    let Some(server) =
        fake_server("with_a_short_idle_time_parsing_goes_on_once_the_thorough_model_is_unloaded")
    else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let models = thorough_models(root.path());
    let manifest = ModelManifest::from_toml_str(&models.manifest).unwrap();
    let model_dir = root.path().join("models");
    let file = model_dir.join(THOROUGH_ID).join("model.gguf");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::copy(models.package.join(THOROUGH_ID).join("model.gguf"), &file).unwrap();
    let mut generator_config = kb_llm::GeneratorConfig::new(
        manifest,
        &model_dir,
        HardwareTier::Supported,
        4096,
        server,
        2,
    );
    let idle = Duration::from_millis(1500);
    generator_config.idle_timeout = idle;
    let generator = kb_llm::LlamaGenerator::new(generator_config).unwrap();

    let parses = ParserDouble::open();
    let pause = IngestPause::new(16 * GIB, 16 * GIB);
    pause.follow_model(generator.resident_level());
    let parser = Arc::new(PausingParser::new(parses.clone(), pause.clone()));

    // The call loads the model of „Gründlich“ and ends.
    use kb_core::Generator as _;
    generator
        .count_tokens(AnswerLevel::Thorough, "eins zwei")
        .await
        .expect("count tokens through the stand-in");
    let ended = Instant::now();
    let parse = spawn_parse(&parser);
    until_waiting(&pause, 1).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(parses.started(), 0, "no parse while the model is loaded");
    assert_eq!(generator.loaded_level(), Some(AnswerLevel::Thorough));
    until_started(&parses, 1).await;
    assert!(
        ended.elapsed() >= idle,
        "the parse started {:?} after the call, before the unload",
        ended.elapsed()
    );
    assert_eq!(generator.loaded_level(), None, "unloaded");
    parse.await.unwrap().unwrap_err();
    assert_eq!(pause.waiting(), 0);
}

/// H1 of the review of ADR 0326: the wired answerer holds the pause during an answer in
/// „Gründlich“ (here before any model loads: without `llama-server` the answer ends with
/// an error, its stream is held unread).
#[tokio::test(flavor = "multi_thread")]
async fn on_16_gb_the_wired_answerer_holds_the_pause_during_a_thorough_answer() {
    let root = tempfile::tempdir().unwrap();
    let models = thorough_models(root.path());
    let (wired, _) = wired_over(root.path(), 16 * GIB, &models, AnswerLevel::Thorough, None).await;
    assert!(!holds(&wired.ingest_pause).await, "free before the answer");
    let kb = wired.backend.knowledge_base();
    let stream = kb
        .ask(
            "Wie oft?",
            None,
            AnswerLevel::Thorough,
            CancellationToken::new(),
        )
        .await
        .expect("the thorough answer starts");
    assert!(holds(&wired.ingest_pause).await, "held during the answer");
    drop(stream);
    until_free(&wired.ingest_pause, Duration::from_secs(5)).await;
    // Other levels hold nothing back.
    let stream = kb
        .ask(
            "Wie oft?",
            None,
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .expect("the fast answer starts");
    assert!(!holds(&wired.ingest_pause).await, "Fast holds nothing back");
    drop(stream);
    wired.shutdown().await;
}

/// ADR 0327 over the wiring: once the model of „Gründlich“ is loaded the pause holds
/// without an answer; the end of the app frees it.
#[tokio::test(flavor = "multi_thread")]
async fn on_16_gb_the_wired_thorough_model_holds_the_pause_until_the_end() {
    let Some(server) =
        fake_server("on_16_gb_the_wired_thorough_model_holds_the_pause_until_the_end")
    else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let models = thorough_models(root.path());
    let (wired, _) = wired_over(
        root.path(),
        16 * GIB,
        &models,
        AnswerLevel::Thorough,
        Some(server),
    )
    .await;
    assert!(!holds(&wired.ingest_pause).await, "free before the load");
    wired
        .generator
        .count_tokens(AnswerLevel::Thorough, "eins zwei")
        .await
        .expect("count tokens through the stand-in");
    assert!(
        holds(&wired.ingest_pause).await,
        "held while the model is loaded"
    );
    let pause = wired.ingest_pause.clone();
    wired.shutdown().await;
    until_free(&pause, Duration::from_secs(5)).await;
}

/// O55 (ADR 0328): on 16 GB a file that waits for a thorough answer is reported as
/// waiting, in `ingest_progress` and in what `get_ingest_progress` returns, and as going
/// on once the answer ends.
#[tokio::test(flavor = "multi_thread")]
async fn on_16_gb_a_waiting_file_is_reported_as_waiting() {
    use ragoxide_app::api::{Event, IngestWait};
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let events: Arc<std::sync::Mutex<Vec<Event>>> = Arc::default();
    let sink = Arc::clone(&events);
    let (wired, file) = wired_emitting(
        root.path(),
        16 * GIB,
        &models,
        AnswerLevel::Fast,
        None,
        Arc::new(move |event| sink.lock().unwrap().push(event)),
    )
    .await;
    let waits = |events: &[Event]| -> Vec<Option<IngestWait>> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::IngestProgress(p) if p.event.path == file => Some(p.waiting),
                _ => None,
            })
            .collect()
    };
    let hold = wired.ingest_pause.hold();
    read_in(&wired, root.path()).await;
    let deadline = Instant::now() + Duration::from_secs(30);
    while wired.ingest_pause.waiting() == 0 {
        assert!(Instant::now() < deadline, "no parse waits");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let snapshot = wired.backend.ingest_progress();
    let entry = snapshot
        .iter()
        .find(|p| p.event.path == file)
        .expect("the waiting file is kept");
    assert_eq!(entry.waiting, Some(IngestWait::Thorough));
    assert!(matches!(
        entry.event.status,
        kb_core::FileStatus::Parsing { progress: None }
    ));
    assert_eq!(
        waits(&events.lock().unwrap()).last(),
        Some(&Some(IngestWait::Thorough))
    );
    drop(hold);
    until_failed(&wired, &file).await;
    let seen = waits(&events.lock().unwrap());
    // Queued and parsing without, then waiting, then going on and the failure without.
    let first = seen.iter().position(Option::is_some).unwrap();
    assert!(seen[..first].iter().all(Option::is_none), "{seen:?}");
    assert!(seen[first + 1..].contains(&None), "{seen:?}");
    assert_eq!(seen.last(), Some(&None));
    wired.shutdown().await;
}

/// O55: the pausing parser forwards the progress of the parser it wraps and tells which
/// file waits.
#[tokio::test]
async fn the_pausing_parser_forwards_progress_and_tells_who_waits() {
    use kb_core::{ProgressUnit, StageProgress, StageProgressCallback};
    struct Pages;
    #[async_trait]
    impl Parser for Pages {
        async fn parse(&self, _: &SourceFile, _: CancellationToken) -> Result<Document> {
            Err(Error::Parse("only with progress".into()))
        }
        async fn parse_with_progress(
            &self,
            _: &SourceFile,
            _: CancellationToken,
            progress: StageProgressCallback,
        ) -> Result<Document> {
            progress(StageProgress::new(1, 2, ProgressUnit::Pages).unwrap());
            progress(StageProgress::new(2, 2, ProgressUnit::Pages).unwrap());
            Err(Error::Parse("done".into()))
        }
    }
    let pause = IngestPause::new(16 * GIB, 16 * GIB);
    let notices: Arc<std::sync::Mutex<Vec<(PathBuf, bool)>>> = Arc::default();
    let sink = Arc::clone(&notices);
    let parser = Arc::new(
        PausingParser::new(Arc::new(Pages), pause.clone()).with_notice(Arc::new(
            move |path, waiting| sink.lock().unwrap().push((path.to_path_buf(), waiting)),
        )),
    );
    let reports: Arc<std::sync::Mutex<Vec<u32>>> = Arc::default();
    let into = Arc::clone(&reports);
    let progress: StageProgressCallback = Arc::new(move |p| into.lock().unwrap().push(p.done));
    // Without a hold: no notice, the pages pass through.
    let error = parser
        .parse_with_progress(&source(), CancellationToken::new(), Arc::clone(&progress))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("done"), "{error}");
    assert_eq!(*reports.lock().unwrap(), [1, 2]);
    assert!(notices.lock().unwrap().is_empty());
    // With a hold: waiting, then going on, then the pages.
    let hold = pause.hold();
    let task = {
        let parser = Arc::clone(&parser);
        let progress = Arc::clone(&progress);
        tokio::spawn(async move {
            parser
                .parse_with_progress(&source(), CancellationToken::new(), progress)
                .await
        })
    };
    until_waiting(&pause, 1).await;
    assert_eq!(*notices.lock().unwrap(), [(source().path, true)]);
    drop(hold);
    task.await.unwrap().unwrap_err();
    assert_eq!(
        *notices.lock().unwrap(),
        [(source().path, true), (source().path, false)]
    );
    assert_eq!(*reports.lock().unwrap(), [1, 2, 1, 2]);
}
