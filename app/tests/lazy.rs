//! Loading on first use and unloading when idle with test doubles (F-O3, F-O19, O05,
//! O47), and the wiring on a runtime with one thread (O05, O08).

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use kb_core::{
    CancellationToken, Chunk, Embedder, Embedding, EmbeddingSpace, Error, ModelRole, Reranker,
    Result, TokenCounter, async_trait,
};
use ragoxide_app::lazy::{LazyModels, LoadedEmbedder, ModelLoader};
use ragoxide_app::slot::BackendSlot;
use ragoxide_app::wiring::{Components, IngestionParser, wire};

const BUILD_TIME: Duration = Duration::from_millis(300);

fn space() -> EmbeddingSpace {
    EmbeddingSpace {
        model_id: "double".into(),
        dimension: 3,
    }
}

/// Embedder double: a fixed vector after `call_time`.
struct SlowEmbedder {
    call_time: Duration,
}

#[async_trait]
impl Embedder for SlowEmbedder {
    fn space(&self) -> EmbeddingSpace {
        space()
    }

    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        tokio::time::sleep(self.call_time).await;
        #[allow(clippy::cast_precision_loss)]
        Ok(vec![query.len() as f32, 1.0, 2.0])
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        _: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        Ok(chunks.iter().map(|_| vec![0.0, 1.0, 2.0]).collect())
    }
}

struct WordCounter;

#[async_trait]
impl TokenCounter for WordCounter {
    async fn count_tokens(&self, text: &str) -> Result<usize> {
        Ok(text.split_whitespace().count())
    }
}

struct FixedReranker;

#[async_trait]
impl Reranker for FixedReranker {
    async fn rerank(&self, _: &str, chunks: &[Chunk], _: CancellationToken) -> Result<Vec<f32>> {
        Ok(vec![0.5; chunks.len()])
    }
}

/// Loader double: building blocks the thread for [`BUILD_TIME`] (like the constructors
/// of package C); `ready` decides whether the files are there.
struct DoubleLoader {
    ready: AtomicBool,
    builds: AtomicU64,
    call_time: Duration,
}

impl DoubleLoader {
    fn new(ready: bool) -> Arc<Self> {
        Arc::new(Self {
            ready: AtomicBool::new(ready),
            builds: AtomicU64::new(0),
            call_time: Duration::ZERO,
        })
    }
}

#[async_trait]
impl ModelLoader for DoubleLoader {
    async fn check(&self, role: ModelRole) -> Result<()> {
        if self.ready.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(Error::ModelMissing(format!("{role:?} not provided")))
        }
    }

    fn build_embedder(&self) -> Result<LoadedEmbedder> {
        std::thread::sleep(BUILD_TIME);
        self.builds.fetch_add(1, Ordering::SeqCst);
        Ok(LoadedEmbedder {
            embedder: Arc::new(SlowEmbedder {
                call_time: self.call_time,
            }),
            counter: Arc::new(WordCounter),
        })
    }

    fn build_reranker(&self) -> Result<Arc<dyn Reranker>> {
        std::thread::sleep(BUILD_TIME);
        self.builds.fetch_add(1, Ordering::SeqCst);
        Ok(Arc::new(FixedReranker))
    }
}

fn one_thread() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Ticks every 5 ms on the same runtime; returns the counter.
fn ticker() -> Arc<AtomicU64> {
    let ticks = Arc::new(AtomicU64::new(0));
    let counter = Arc::clone(&ticks);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(5)).await;
            counter.fetch_add(1, Ordering::SeqCst);
        }
    });
    ticks
}

#[test]
fn loading_does_not_block_the_only_executor_thread_and_builds_once() {
    one_thread().block_on(async {
        let loader = DoubleLoader::new(true);
        let models = LazyModels::new(loader.clone(), space(), true, 400, Duration::from_secs(60));
        let ticks = ticker();
        let embedder = models.embedder();
        // Five first calls at once build the embedder once.
        let calls = (0..5).map(|_| embedder.embed_query("Frage"));
        let results = futures::future::join_all(calls).await;
        assert!(results.iter().all(std::result::Result::is_ok));
        assert_eq!(loader.builds.load(Ordering::SeqCst), 1);
        // The second task went on while the only executor thread waited for the build.
        let ticked = ticks.load(Ordering::SeqCst);
        assert!(
            ticked >= 20,
            "only {ticked} ticks during {BUILD_TIME:?} of building"
        );
    });
}

#[test]
fn a_call_before_providing_ends_with_model_missing_and_works_after_it() {
    one_thread().block_on(async {
        let loader = DoubleLoader::new(false);
        let models = LazyModels::new(loader.clone(), space(), true, 400, Duration::from_secs(60));
        let error = models.embedder().embed_query("Frage").await.unwrap_err();
        assert!(matches!(error, Error::ModelMissing(_)), "{error}");
        let state = models.state();
        assert!(!state.embedder_loaded && !state.counter_built && !state.chunker_built);
        loader.ready.store(true, Ordering::SeqCst);
        models.embedder().embed_query("Frage").await.unwrap();
        assert!(models.token_counter().count_tokens("a b c").await.unwrap() == 3);
        assert!(models.state().embedder_loaded && models.state().counter_built);
    });
}

#[test]
fn embedder_and_reranker_unload_each_on_its_own() {
    one_thread().block_on(async {
        let idle = Duration::from_millis(500);
        let models = LazyModels::new(DoubleLoader::new(true), space(), true, 400, idle);
        let embedder = models.embedder();
        let reranker = models.reranker().unwrap();
        let before = embedder.embed_query("Frage").await.unwrap();
        reranker
            .rerank("Frage", &[], CancellationToken::new())
            .await
            .unwrap();
        assert!(models.state().embedder_loaded && models.state().reranker_loaded);
        // Only the embedder is used: it stays, the reranker goes.
        let until = Instant::now() + Duration::from_millis(1200);
        while Instant::now() < until {
            embedder.embed_query("Frage").await.unwrap();
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let state = models.state();
        assert!(state.embedder_loaded, "{state:?}");
        assert!(!state.reranker_loaded, "{state:?}");
        assert_eq!(state.reranker_unloads, 1);
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let state = models.state();
        assert!(!state.embedder_loaded, "{state:?}");
        // The next call loads again and gives the same result; the counter stays.
        // Concurrent calls after the unload load once, and give the same result.
        let calls = (0..3).map(|_| embedder.embed_query("Frage"));
        for after in futures::future::join_all(calls).await {
            assert_eq!(before, after.unwrap());
        }
        assert_eq!(models.state().embedder_loads, 2);
    });
}

#[test]
fn a_running_call_and_a_use_guard_keep_the_model() {
    one_thread().block_on(async {
        let idle = Duration::from_millis(100);
        let loader = Arc::new(DoubleLoader {
            ready: AtomicBool::new(true),
            builds: AtomicU64::new(0),
            call_time: Duration::from_millis(600),
        });
        let models = LazyModels::new(loader, space(), false, 400, idle);
        // A call that runs six times the idle time is not interrupted.
        models.embedder().embed_query("Frage").await.unwrap();
        assert_eq!(models.state().embedder_unloads, 0);
        // While ingestion holds the embedder (a file is parsed), it stays.
        let guard = models.hold_embedder();
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(models.state().embedder_loaded);
        drop(guard);
        tokio::time::sleep(Duration::from_millis(500)).await;
        assert!(!models.state().embedder_loaded);
        assert!(models.reranker().is_none(), "no reranker below the minimum");
    });
}

/// Times at which a task on the same runtime ticked, every 5 ms.
fn tick_times() -> Arc<std::sync::Mutex<Vec<Instant>>> {
    let times = Arc::new(std::sync::Mutex::new(Vec::new()));
    let record = Arc::clone(&times);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(5)).await;
            record.lock().unwrap().push(Instant::now());
        }
    });
    times
}

/// Ticks within `window`.
fn ticks_in(times: &std::sync::Mutex<Vec<Instant>>, window: (Instant, Instant)) -> usize {
    times
        .lock()
        .unwrap()
        .iter()
        .filter(|t| **t > window.0 && **t < window.1)
        .count()
}

type Window = Arc<std::sync::Mutex<Option<(Instant, Instant)>>>;

#[test]
fn the_wiring_runs_beside_other_work_on_one_thread() {
    let root = tempfile::tempdir().unwrap();
    let models = common::test_models_in(root.path(), 768);
    let data = root.path().join("data");
    one_thread().block_on(async {
        let times = tick_times();
        let mut components = Components::default();
        // A model hub whose construction blocks the thread it runs on (it must run on a
        // blocking thread), and a store that takes long to open.
        let hub_window: Window = Arc::default();
        let record = Arc::clone(&hub_window);
        let build_hub = Arc::clone(&components.build_hub);
        components.build_hub = Arc::new(move |manifest, dir| {
            let begun = Instant::now();
            std::thread::sleep(BUILD_TIME);
            *record.lock().unwrap() = Some((begun, Instant::now()));
            build_hub(manifest, dir)
        });
        let store_window: Window = Arc::default();
        let record = Arc::clone(&store_window);
        let open_store = Arc::clone(&components.open_store);
        components.open_store = Arc::new(move |path| {
            let open = Arc::clone(&open_store);
            let record = Arc::clone(&record);
            Box::pin(async move {
                let begun = Instant::now();
                tokio::time::sleep(BUILD_TIME).await;
                *record.lock().unwrap() = Some((begun, Instant::now()));
                open(path).await
            })
        });
        // A command that arrives while the app starts waits and then answers (F-O4).
        let slot = Arc::new(BackendSlot::new());
        let waiting = Arc::clone(&slot);
        let command = tokio::spawn(async move {
            let backend = waiting.wait().await?;
            backend.get_settings().await
        });
        let wired = wire(
            common::config(&data, &models.manifest, None),
            components,
            common::no_events(),
        )
        .await
        .unwrap();
        let during_hub = ticks_in(&times, hub_window.lock().unwrap().unwrap());
        let during_store = ticks_in(&times, store_window.lock().unwrap().unwrap());
        common::report(&format!(
            "Ticks auf einem Thread: {during_hub} während des Baus der Modellverwaltung, {during_store} während des Öffnens des Speichers (je {} ms)",
            BUILD_TIME.as_millis()
        ));
        // 300 ms at one tick per 5 ms: 60 if nothing blocks the thread.
        assert!(during_hub >= 20, "only {during_hub} ticks while the hub was built");
        assert!(during_store >= 20, "only {during_store} ticks while the store opened");
        assert!(!command.is_finished());
        slot.set_ready(wired.backend.clone());
        command.await.unwrap().expect("the waiting command answers");
        slot.stop();
        wired.shutdown().await;
    });
}

#[test]
fn the_end_frees_the_store_off_the_executor_thread() {
    let root = tempfile::tempdir().unwrap();
    let models = common::test_models_in(root.path(), 768);
    let data = root.path().join("data");
    // On a runtime with one thread, the executor is this thread.
    let executor = std::thread::current().id();
    for broken_index in [false, true] {
        let dropped_on = Arc::new(std::sync::Mutex::new(None));
        let mut components = Components::default();
        let open_store = Arc::clone(&components.open_store);
        let record = Arc::clone(&dropped_on);
        components.open_store = Arc::new(move |path| {
            let open = Arc::clone(&open_store);
            let record = Arc::clone(&record);
            Box::pin(async move {
                Ok(Arc::new(common::DropProbe {
                    inner: open(path).await?,
                    dropped_on: record,
                }) as Arc<dyn kb_core::Store>)
            })
        });
        if broken_index {
            std::fs::write(data.join("index").join(kb_index::META_FILE), b"{ damaged").unwrap();
        }
        one_thread().block_on(async {
            match wire(
                common::config(&data, &models.manifest, None),
                components,
                common::no_events(),
            )
            .await
            {
                // At the end of the app.
                Ok(wired) => wired.shutdown().await,
                // After a failed start: the store was open and is closed again.
                Err(error) => assert!(broken_index, "{error}"),
            }
        });
        let thread = dropped_on.lock().unwrap().expect("the store was dropped");
        assert_ne!(
            thread, executor,
            "the store was dropped on the executor thread (broken index: {broken_index})"
        );
    }
}

#[test]
fn parsing_for_ingestion_keeps_the_embedder() {
    /// A parser that takes long and finds nothing.
    struct SlowParser;

    #[async_trait]
    impl kb_core::Parser for SlowParser {
        async fn parse(
            &self,
            _: &kb_core::SourceFile,
            _: CancellationToken,
        ) -> Result<kb_core::Document> {
            tokio::time::sleep(Duration::from_millis(600)).await;
            Err(Error::Parse("nothing".into()))
        }
    }

    one_thread().block_on(async {
        let models = LazyModels::new(
            DoubleLoader::new(true),
            space(),
            false,
            400,
            Duration::from_millis(100),
        );
        models.embedder().embed_query("Frage").await.unwrap();
        // Any existing file stands in for the worker program.
        let worker = std::env::current_exe().unwrap();
        let parser = IngestionParser::new(Arc::new(SlowParser), Arc::clone(&models), worker);
        let source: kb_core::SourceFile = serde_json::from_value(serde_json::json!({
            "document_id": "doc-1",
            "path": "/Ablage/a.md",
            "name": "a.md",
            "content_hash": "0"
        }))
        .unwrap();
        let parsing = tokio::spawn(async move {
            kb_core::Parser::parse(&parser, &source, CancellationToken::new()).await
        });
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert!(
            models.state().embedder_loaded,
            "the embedder was unloaded while a file was parsed"
        );
        let _ = parsing.await.unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
        assert!(!models.state().embedder_loaded);
    });
}
