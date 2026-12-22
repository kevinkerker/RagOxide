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
use ragoxide_app::wiring::{Components, wire};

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

#[test]
fn the_wiring_runs_beside_other_work_on_one_thread() {
    let root = tempfile::tempdir().unwrap();
    let models = common::test_models_in(root.path(), 768);
    let data = root.path().join("data");
    one_thread().block_on(async {
        let ticks = ticker();
        let mut components = Components::default();
        // A model hub whose construction blocks (it runs on a blocking thread) and a
        // store that takes long to open.
        let build_hub = Arc::clone(&components.build_hub);
        components.build_hub = Arc::new(move |manifest, dir| {
            std::thread::sleep(BUILD_TIME);
            build_hub(manifest, dir)
        });
        let open_store = Arc::clone(&components.open_store);
        components.open_store = Arc::new(move |path| {
            let open = Arc::clone(&open_store);
            Box::pin(async move {
                tokio::time::sleep(BUILD_TIME).await;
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
        let begun = Instant::now();
        let wired = wire(
            common::config(&data, &models.manifest, None),
            components,
            common::no_events(),
        )
        .await
        .unwrap();
        let took = begun.elapsed();
        let ticked = ticks.load(Ordering::SeqCst);
        common::report(&format!(
            "Verdrahtung mit verzögerten Doubles auf einem Thread: {} ms, {ticked} Ticks",
            took.as_millis()
        ));
        assert!(took >= 2 * BUILD_TIME);
        assert!(ticked >= 40, "only {ticked} ticks while wiring");
        assert!(!command.is_finished());
        slot.set_ready(wired.backend.clone());
        command.await.unwrap().expect("the waiting command answers");
        slot.stop();
        wired.shutdown().await;
    });
}
