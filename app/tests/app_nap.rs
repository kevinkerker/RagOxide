//! B1: while embedder or reranker load or work, the app holds an activity against App
//! Nap (`activity.rs`), and it ends when the work ends; the same for searches, answers
//! and synchronisations. Its own test program, because the number of held activities
//! counts for the whole process; the tests take turns (`serial`).
#![cfg(target_os = "macos")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures::StreamExt;
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerStream, Answerer, CancellationToken, ChatTurn, Chunk, Embedder,
    Embedding, EmbeddingSpace, FileResult, Ingestor, ModelRole, ProgressCallback, Reranker, Result,
    ScopeCallback, SearchHit, SearchRequest, SyncMode, TokenCounter, UiLanguage, async_trait,
};
use ragoxide_app::activity::{self, Activity, AwakeAnswerer, AwakeIngestor};
use ragoxide_app::lazy::{LazyModels, LoadedEmbedder, ModelLoader};

fn space() -> EmbeddingSpace {
    EmbeddingSpace {
        model_id: "double".into(),
        dimension: 3,
    }
}

/// Activities seen by the doubles: while building and while a call runs.
#[derive(Default)]
struct Seen {
    build: AtomicUsize,
    call: AtomicUsize,
}

impl Seen {
    fn record(counter: &AtomicUsize) {
        counter.store(activity::wanted(), Ordering::SeqCst);
    }
}

struct Double(Arc<Seen>);

#[async_trait]
impl Embedder for Double {
    fn space(&self) -> EmbeddingSpace {
        space()
    }

    async fn embed_query(&self, _: &str) -> Result<Embedding> {
        Seen::record(&self.0.call);
        Ok(vec![1.0, 0.0, 0.0])
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        _: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        Seen::record(&self.0.call);
        Ok(vec![vec![1.0, 0.0, 0.0]; chunks.len()])
    }
}

#[async_trait]
impl Reranker for Double {
    async fn rerank(&self, _: &str, chunks: &[Chunk], _: CancellationToken) -> Result<Vec<f32>> {
        Seen::record(&self.0.call);
        Ok(vec![0.5; chunks.len()])
    }
}

struct Counter;

#[async_trait]
impl TokenCounter for Counter {
    async fn count_tokens(&self, text: &str) -> Result<usize> {
        Ok(text.split_whitespace().count())
    }
}

struct Loader(Arc<Seen>);

#[async_trait]
impl ModelLoader for Loader {
    async fn check(&self, _: ModelRole) -> Result<()> {
        Ok(())
    }

    fn build_embedder(&self) -> Result<LoadedEmbedder> {
        Seen::record(&self.0.build);
        Ok(LoadedEmbedder {
            embedder: Arc::new(Double(Arc::clone(&self.0))),
            counter: Arc::new(Counter),
        })
    }

    fn build_reranker(&self) -> Result<Arc<dyn Reranker>> {
        Seen::record(&self.0.build);
        Ok(Arc::new(Double(Arc::clone(&self.0))))
    }
}

/// Whether `condition` holds within five seconds.
async fn eventually(condition: impl Fn() -> bool) -> bool {
    for _ in 0..500 {
        if condition() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
fn overlapping_work_shares_one_activity_that_ends_after_the_last() {
    let _serial = serial();
    runtime().block_on(async {
        assert_eq!(activity::wanted(), 0);
        assert!(eventually(|| !activity::active()).await);
        let first = Activity::begin();
        assert!(
            eventually(activity::active).await,
            "the system activity did not start"
        );
        let second = Activity::begin();
        assert_eq!(activity::wanted(), 2);
        drop(first);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(activity::active(), "ended while work was still running");
        drop(second);
        assert_eq!(activity::wanted(), 0);
        assert!(
            eventually(|| !activity::active()).await,
            "the system activity did not end"
        );
        // Work after a pause begins it again.
        let again = Activity::begin();
        assert!(
            eventually(activity::active).await,
            "the system activity did not start again"
        );
        drop(again);
        assert!(eventually(|| !activity::active()).await);
    });
}

/// Answerer and ingestor double that note the held activities while they run.
struct Work(Arc<Seen>);

#[async_trait]
impl Answerer for Work {
    async fn search(&self, _: &SearchRequest, _: CancellationToken) -> Result<Vec<SearchHit>> {
        Seen::record(&self.0.call);
        Ok(Vec::new())
    }

    async fn ask(
        &self,
        _: &str,
        _: &[ChatTurn],
        _: AnswerLevel,
        _: UiLanguage,
        _: CancellationToken,
    ) -> Result<AnswerStream> {
        Seen::record(&self.0.call);
        Ok(futures::stream::iter(vec![
            Ok(AnswerEvent::Sources { hits: Vec::new() }),
            Ok(AnswerEvent::Sources { hits: Vec::new() }),
        ])
        .boxed())
    }
}

#[async_trait]
impl Ingestor for Work {
    async fn sync(
        &self,
        _: ProgressCallback,
        _: ScopeCallback,
        _: SyncMode,
        _: CancellationToken,
    ) -> Result<Vec<FileResult>> {
        Seen::record(&self.0.call);
        Ok(Vec::new())
    }

    async fn watch(
        &self,
        _: ProgressCallback,
        _: ScopeCallback,
        _: CancellationToken,
    ) -> Result<()> {
        Seen::record(&self.0.call);
        Ok(())
    }
}

#[test]
fn searches_answers_and_synchronisations_hold_the_activity() {
    let _serial = serial();
    runtime().block_on(async {
        let seen = Arc::new(Seen::default());
        let answerer = AwakeAnswerer(Arc::new(Work(Arc::clone(&seen))));
        answerer
            .search(&SearchRequest::new("Frage", 8), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            seen.call.load(Ordering::SeqCst),
            1,
            "search without activity"
        );
        assert_eq!(activity::wanted(), 0);

        // An answer holds it until its stream ends.
        seen.call.store(0, Ordering::SeqCst);
        let mut stream = answerer
            .ask(
                "Frage",
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(
            seen.call.load(Ordering::SeqCst),
            1,
            "answer without activity"
        );
        stream.next().await.unwrap().unwrap();
        assert_eq!(
            activity::wanted(),
            1,
            "the answer stream runs without activity"
        );
        drop(stream);
        assert_eq!(activity::wanted(), 0);

        let ingestor = AwakeIngestor(Arc::new(Work(Arc::clone(&seen))));
        let progress: ProgressCallback = Arc::new(|_| {});
        let scope: ScopeCallback = Arc::new(|_| {});
        seen.call.store(0, Ordering::SeqCst);
        ingestor
            .sync(
                progress.clone(),
                scope.clone(),
                SyncMode::Normal,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(
            seen.call.load(Ordering::SeqCst),
            1,
            "synchronisation without activity"
        );
        // Watching lasts the whole session: no activity of its own.
        ingestor
            .watch(progress, scope, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(
            seen.call.load(Ordering::SeqCst),
            0,
            "watching holds an activity"
        );
        assert_eq!(activity::wanted(), 0);
    });
}

#[test]
fn loading_and_using_the_models_holds_an_activity_against_app_nap() {
    let _serial = serial();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let seen = Arc::new(Seen::default());
            let idle = Duration::from_millis(200);
            let models = LazyModels::new(
                Arc::new(Loader(Arc::clone(&seen))),
                space(),
                true,
                400,
                idle,
            );
            assert_eq!(activity::wanted(), 0, "no activity before the first call");

            models.embedder().embed_query("Frage").await.unwrap();
            assert!(
                seen.build.load(Ordering::SeqCst) >= 1,
                "loading the embedder without activity"
            );
            assert!(
                seen.call.load(Ordering::SeqCst) >= 1,
                "embedding without activity"
            );
            assert_eq!(activity::wanted(), 0, "the activity ends with the call");

            seen.build.store(0, Ordering::SeqCst);
            seen.call.store(0, Ordering::SeqCst);
            models
                .reranker()
                .unwrap()
                .rerank("Frage", &[], CancellationToken::new())
                .await
                .unwrap();
            assert!(
                seen.build.load(Ordering::SeqCst) >= 1,
                "loading the reranker without activity"
            );
            assert!(
                seen.call.load(Ordering::SeqCst) >= 1,
                "reranking without activity"
            );
            assert_eq!(activity::wanted(), 0, "the activity ends with the call");

            // Ingestion holds the embedder while a file is parsed: that counts as work.
            // The system activity really starts with it and ends after it.
            let guard = models.hold_embedder();
            assert_eq!(activity::wanted(), 1);
            assert!(
                eventually(activity::active).await,
                "the system activity did not start"
            );
            drop(guard);
            assert_eq!(activity::wanted(), 0);
            assert!(
                eventually(|| !activity::active()).await,
                "the system activity did not end"
            );

            // After unloading, loading again holds it as well.
            tokio::time::sleep(Duration::from_millis(600)).await;
            assert!(!models.state().embedder_loaded);
            seen.build.store(0, Ordering::SeqCst);
            models.embedder().embed_query("Frage").await.unwrap();
            assert!(
                seen.build.load(Ordering::SeqCst) >= 1,
                "loading again without activity"
            );
            assert_eq!(activity::wanted(), 0);
        });
}
