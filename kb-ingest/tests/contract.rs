//! The type itself: `Send + Sync`, usable as `Arc<dyn Ingestor>`, futures that are
//! `Send`, the constructor and its times (H01, F1, H29).

use std::sync::Arc;
use std::time::Duration;

use kb_core::mock::*;
use kb_core::*;
use kb_ingest::{FileIngestor, MAX_PARALLEL_FILES};

fn assert_send_sync<T: Send + Sync>() {}

fn assert_send<T: Send>(_: &T) {}

fn ingestor() -> FileIngestor {
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
    let index: Arc<dyn Index> = Arc::new(MockIndex::new(embedder.space(), 0.5));
    let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
    FileIngestor::new(
        Arc::new(MockParser::new()),
        Arc::new(MockChunker::new(tokens, 400)),
        embedder,
        index,
        Arc::new(MockStore::new()),
    )
}

/// H01: `Send + Sync`, as `Arc<dyn Ingestor>` in `KnowledgeBase::new` with the mock
/// chain and `MockAnswerer`, and both futures are `Send`.
#[test]
fn h01_the_ingestor_is_send_sync_and_works_in_the_knowledge_base() {
    assert_send_sync::<FileIngestor>();
    let ingestor: Arc<dyn Ingestor> = Arc::new(ingestor());
    let progress: ProgressCallback = Arc::new(|_| {});
    let scope: ScopeCallback = Arc::new(|_| {});
    let sync = ingestor.sync(
        Arc::clone(&progress),
        Arc::clone(&scope),
        SyncMode::Normal,
        CancellationToken::new(),
    );
    assert_send(&sync);
    let token = CancellationToken::new();
    let watch = ingestor.watch(progress, scope, token.clone());
    assert_send(&watch);
    drop((sync, watch));

    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
    let index: Arc<dyn Index> = Arc::new(MockIndex::new(embedder.space(), 0.5));
    let answerer = Arc::new(MockAnswerer::new(
        embedder,
        index,
        None,
        Arc::new(MockGenerator::new("")),
        PipelineConfig::default(),
    ));
    let kb = KnowledgeBase::new(ingestor, answerer, Arc::new(MockStore::new()));
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_time()
        .build()
        .unwrap();
    // No watched folder: an empty run.
    let results = rt
        .block_on(kb.sync(
            Arc::new(|_| {}),
            Arc::new(|_| {}),
            SyncMode::Normal,
            CancellationToken::new(),
        ))
        .unwrap();
    assert!(results.is_empty());
    // A watch cancelled before it starts ends with `Ok(())`.
    token.cancel();
    rt.block_on(kb.watch(Arc::new(|_| {}), Arc::new(|_| {}), token))
        .unwrap();
}

/// F1, H29: fixed defaults, shortened only through the documented methods.
#[test]
fn f1_the_times_have_fixed_defaults() {
    assert_eq!(FileIngestor::DEFAULT_QUIET_PERIOD, Duration::from_secs(2));
    assert_eq!(
        FileIngestor::DEFAULT_FOLDER_CHECK_INTERVAL,
        Duration::from_secs(60)
    );
    assert_eq!(
        FileIngestor::DEFAULT_RESCAN_INTERVAL,
        Duration::from_secs(3600)
    );
    assert_eq!(MAX_PARALLEL_FILES, 2);
    let _shortened = ingestor()
        .with_quiet_period(Duration::from_millis(100))
        .with_folder_check_interval(Duration::from_millis(500))
        .with_rescan_interval(Duration::from_secs(1));
}
