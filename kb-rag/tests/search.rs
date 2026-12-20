//! Construction (I07) and `search` (I08, I09).

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use common::*;
use kb_core::mock::{Gate, GatedEmbedder, MockAnswerer, MockEmbedder, MockGenerator};
use kb_core::*;
use kb_rag::RagAnswerer;

fn build(config: PipelineConfig) -> Result<RagAnswerer> {
    RagAnswerer::new(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(ScriptedGenerator::new()),
        config,
    )
}

#[test]
fn construction_rejects_invalid_configs() {
    assert!(build(PipelineConfig::default()).is_ok());
    let cases = [
        PipelineConfig {
            prompt_token_budget: 4500,
            ..PipelineConfig::default()
        },
        PipelineConfig {
            max_sources: 0,
            ..PipelineConfig::default()
        },
        PipelineConfig {
            min_relevance: f32::NAN,
            ..PipelineConfig::default()
        },
        PipelineConfig {
            min_relevance: f32::INFINITY,
            ..PipelineConfig::default()
        },
        PipelineConfig {
            min_similarity: f32::NAN,
            ..PipelineConfig::default()
        },
        PipelineConfig {
            min_similarity: f32::NEG_INFINITY,
            ..PipelineConfig::default()
        },
    ];
    for config in cases {
        let result = build(config.clone());
        assert!(
            matches!(result, Err(Error::Config(_))),
            "{config:?} must be rejected"
        );
    }
}

/// Answerer with a reranker scoring by `score:` in the chunk text.
fn reranked(index: Arc<FixedIndex>, config: PipelineConfig) -> (RagAnswerer, MockAnswerer) {
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::new(64));
    let reranker: Arc<dyn Reranker> = Arc::new(TestReranker::ByText);
    let generator: Arc<dyn Generator> = Arc::new(ScriptedGenerator::new());
    (
        answerer(
            Arc::clone(&embedder),
            Arc::clone(&index) as Arc<dyn Index>,
            Some(Arc::clone(&reranker)),
            Arc::clone(&generator),
            config.clone(),
        ),
        MockAnswerer::new(embedder, index, Some(reranker), generator, config),
    )
}

/// Thirty hits whose rerank scores do not follow the index order; ties included.
fn scored_hits(vector: bool) -> Vec<SearchHit> {
    (0..30)
        .map(|i| {
            let score = match i {
                0 => 0.0,
                7 | 3 => 0.9,
                21 => 0.95,
                _ => (i % 5) as f32 / 10.0,
            };
            hit(i, &format!("score:{score} Text {i}"), vector.then_some(0.5))
        })
        .collect()
}

#[tokio::test]
async fn with_a_reranker_candidates_are_fetched_reranked_and_cut() {
    for (mode, vector) in [
        (SearchMode::Hybrid, true),
        (SearchMode::Vector, true),
        (SearchMode::FullText, false),
    ] {
        for documents in [None, Some(vec![DocumentId("doc-test".into())])] {
            for limit in [3_u32, 25] {
                let index = Arc::new(FixedIndex::new(scored_hits(vector)));
                let (rag, mock) = reranked(Arc::clone(&index), PipelineConfig::default());
                let request = SearchRequest {
                    text: "Prüffristen".into(),
                    limit,
                    documents: documents.clone(),
                    mode,
                };
                let found = rag
                    .search(&request, CancellationToken::new())
                    .await
                    .unwrap();
                let seen = index.requests();
                assert_eq!(seen.len(), 1);
                assert_eq!(seen[0].limit, limit.max(20), "{mode:?} {limit}");
                assert_eq!(seen[0].mode, mode);
                assert_eq!(seen[0].documents, documents);
                assert_eq!(seen[0].text, request.text);
                assert_eq!(found.len(), limit as usize);
                assert!(found.iter().all(|h| h.rerank_score.is_some()));
                // Descending, stable for ties (index order kept).
                for pair in found.windows(2) {
                    let (a, b) = (pair[0].rerank_score.unwrap(), pair[1].rerank_score.unwrap());
                    assert!(a >= b);
                    if a == b {
                        assert!(pair[0].retrieval_score > pair[1].retrieval_score);
                    }
                }
                // #21 (0.95) is a candidate only with 25; #3 and #7 tie at 0.9.
                let top: Vec<_> = found
                    .iter()
                    .take(3)
                    .map(|h| h.chunk.id.0.as_str())
                    .collect();
                if limit == 25 {
                    assert_eq!(top, ["doc-test#21", "doc-test#3", "doc-test#7"]);
                } else {
                    assert_eq!(top, ["doc-test#3", "doc-test#7", "doc-test#4"]);
                }
                let mocked = mock
                    .search(&request, CancellationToken::new())
                    .await
                    .unwrap();
                assert_eq!(found, mocked);
            }
        }
    }
}

#[tokio::test]
async fn search_applies_no_threshold() {
    let index = Arc::new(FixedIndex::new(scored_hits(true)));
    let (rag, _) = reranked(index, PipelineConfig::default());
    let found = rag
        .search(&SearchRequest::new("x", 25), CancellationToken::new())
        .await
        .unwrap();
    assert!(found.iter().any(|h| h.rerank_score == Some(0.0)));
}

#[tokio::test]
async fn without_a_reranker_the_index_hits_come_unchanged() {
    let index_hits = scored_hits(true);
    let index = Arc::new(FixedIndex::new(index_hits.clone()));
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::clone(&index) as Arc<dyn Index>,
        None,
        Arc::new(ScriptedGenerator::new()),
        PipelineConfig::default(),
    );
    let found = rag
        .search(&SearchRequest::new("x", 7), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(found, index_hits[..7].to_vec());
    assert_eq!(index.requests()[0].limit, 7);
}

#[tokio::test]
async fn invalid_requests_call_no_component() {
    let embedder = Arc::new(CountingEmbedder::default());
    let index = Arc::new(FixedIndex::new(hits(3)));
    let rag = answerer(
        Arc::clone(&embedder) as Arc<dyn Embedder>,
        Arc::clone(&index) as Arc<dyn Index>,
        Some(Arc::new(TestReranker::ByText)),
        Arc::new(ScriptedGenerator::new()),
        PipelineConfig::default(),
    );
    for request in [
        SearchRequest::new("", 3),
        SearchRequest::new(" \t\n\u{3000}", 3),
        SearchRequest::new("Frage", 0),
    ] {
        let result = rag.search(&request, CancellationToken::new()).await;
        assert!(matches!(result, Err(Error::InvalidInput(_))), "{request:?}");
    }
    assert_eq!(embedder.calls.load(Ordering::SeqCst), 0);
    assert!(index.requests().is_empty());
}

#[tokio::test]
async fn a_bad_reranker_fails_the_search_without_fallback() {
    for reranker in [
        TestReranker::WrongCount,
        TestReranker::Score(f32::NAN),
        TestReranker::Score(f32::INFINITY),
        TestReranker::Score(-0.01),
        TestReranker::Score(1.01),
        TestReranker::Fails(ErrorKind::Model, "session failed".into()),
    ] {
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::new(FixedIndex::new(hits(5))),
            Some(Arc::new(reranker)),
            Arc::new(ScriptedGenerator::new()),
            PipelineConfig::default(),
        );
        let result = rag
            .search(&SearchRequest::new("x", 3), CancellationToken::new())
            .await;
        assert!(matches!(result, Err(Error::Model(_))), "{result:?}");
    }
}

#[tokio::test]
async fn component_errors_keep_their_kind() {
    for kind in [ErrorKind::Model, ErrorKind::EmbeddingMismatch] {
        let rag = answerer(
            Arc::new(FailingEmbedder(kind, "embedder failed".into())),
            Arc::new(FixedIndex::new(hits(3))),
            None,
            Arc::new(ScriptedGenerator::new()),
            PipelineConfig::default(),
        );
        let error = rag
            .search(&SearchRequest::new("x", 3), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(error.kind(), kind);
    }
    for kind in [ErrorKind::Index, ErrorKind::EmbeddingMismatch] {
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::new(OddIndex::Fails(kind, "index failed".into())),
            None,
            Arc::new(ScriptedGenerator::new()),
            PipelineConfig::default(),
        );
        let error = rag
            .search(&SearchRequest::new("x", 3), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(error.kind(), kind);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_ends_the_search_at_once() {
    // While the embedder waits.
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(GatedEmbedder::new(MockEmbedder::new(64), gate.clone())),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(ScriptedGenerator::new()),
        PipelineConfig::default(),
    );
    let cancel = CancellationToken::new();
    let search = {
        let (rag, cancel) = (rag.clone(), cancel.clone());
        tokio::spawn(async move { rag.search(&SearchRequest::new("x", 3), cancel).await })
    };
    tokio::time::sleep(Duration::from_millis(50)).await;
    let started = Instant::now();
    cancel.cancel();
    let result = search.await.unwrap();
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(!gate.is_open());
    assert_at_once(started.elapsed(), "search, embedder");

    // While the index hangs.
    let searching = Arc::new(AtomicUsize::new(0));
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(OddIndex::Hangs(Arc::clone(&searching))),
        None,
        Arc::new(ScriptedGenerator::new()),
        PipelineConfig::default(),
    );
    let cancel = CancellationToken::new();
    let search = {
        let (rag, cancel) = (rag.clone(), cancel.clone());
        tokio::spawn(async move { rag.search(&SearchRequest::new("x", 3), cancel).await })
    };
    while searching.load(Ordering::SeqCst) == 0 {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let started = Instant::now();
    cancel.cancel();
    assert!(matches!(search.await.unwrap(), Err(Error::Cancelled)));
    assert_at_once(started.elapsed(), "search, index");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn search_does_not_join_the_answer_queue() {
    let gate = Gate::new();
    let generator = Arc::new(kb_core::mock::GatedGenerator::loading(
        Arc::new(MockGenerator::new("Antwort [1].")),
        gate.clone(),
    ));
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        generator,
        PipelineConfig::default(),
    );
    // An answer runs and holds the turn while its counting waits.
    let mut running = rag
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let head = read_until(&mut running, Duration::from_millis(200), |e| {
        last_phase(e) == Some(AnswerPhase::StartingModel)
    })
    .await;
    assert_eq!(last_phase(&head), Some(AnswerPhase::StartingModel));
    let found = tokio::time::timeout(
        Duration::from_secs(1),
        rag.search(&SearchRequest::new("x", 2), CancellationToken::new()),
    )
    .await
    .expect("search does not wait for the running answer")
    .unwrap();
    assert_eq!(found.len(), 2);
    gate.open();
}
