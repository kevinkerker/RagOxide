//! A failing reranker: `ask` falls back to the rule without a reranker, `search` fails
//! (K61, K62, ADR 0201, ADR 0278).

use std::sync::{Arc, Mutex};

use futures::StreamExt;
use futures::channel::oneshot;
use futures::executor::block_on;
use kb_core::mock::*;
use kb_core::*;

const QUESTION: &str = "Wie oft wird ein Gerät geprüft?";

/// How the test reranker fails.
#[derive(Clone, Copy, Debug)]
enum Failure {
    /// (a) `Err(Model)`.
    Error,
    /// (b) One score fewer than chunks.
    WrongCount,
    /// (c) Every score this value.
    Score(f32),
    /// (g) Waits until the end of time; reports its start.
    Hangs,
    /// (h) `Err(Cancelled)` without a cancelled token.
    Cancelled,
}

/// Reranker double that fails as told.
struct FailingReranker {
    failure: Failure,
    started: Mutex<Option<oneshot::Sender<()>>>,
}

impl FailingReranker {
    fn new(failure: Failure) -> Self {
        Self {
            failure,
            started: Mutex::new(None),
        }
    }
}

#[async_trait::async_trait]
impl Reranker for FailingReranker {
    async fn rerank(
        &self,
        _query: &str,
        chunks: &[Chunk],
        _cancel: CancellationToken,
    ) -> Result<Vec<f32>> {
        match self.failure {
            Failure::Error => Err(Error::Model("reranker session failed".into())),
            Failure::WrongCount => Ok(vec![0.5; chunks.len().saturating_sub(1)]),
            Failure::Score(score) => Ok(vec![score; chunks.len()]),
            Failure::Hangs => {
                if let Some(started) = self.started.lock().unwrap().take() {
                    let _ = started.send(());
                }
                std::future::pending().await
            }
            Failure::Cancelled => Err(Error::Cancelled),
        }
    }
}

struct Setup {
    embedder: Arc<dyn Embedder>,
    index: Arc<dyn Index>,
    generator: Arc<MockGenerator>,
    config: PipelineConfig,
}

/// Embedder and index over the test data.
async fn setup(config: PipelineConfig) -> Setup {
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::new(1024));
    let index: Arc<dyn Index> = Arc::new(MockIndex::new(embedder.space(), 0.5));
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
    Setup {
        embedder,
        index,
        generator: Arc::new(MockGenerator::new("Jährlich [1].")),
        config,
    }
}

fn config() -> PipelineConfig {
    PipelineConfig {
        min_similarity: 0.2,
        ..PipelineConfig::default()
    }
}

impl Setup {
    fn answerer(&self, reranker: Arc<dyn Reranker>) -> MockAnswerer {
        MockAnswerer::new(
            Arc::clone(&self.embedder),
            Arc::clone(&self.index),
            Some(reranker),
            Arc::clone(&self.generator) as Arc<dyn Generator>,
            self.config.clone(),
        )
    }

    /// The rule without a reranker: the first `max_sources` hits the index returns for
    /// the candidate request, in its order, filtered by `min_similarity`.
    async fn expected_sources(&self) -> Vec<ChunkId> {
        let request = SearchRequest::new(
            QUESTION,
            self.config.max_sources.max(self.config.rerank_candidates),
        );
        let embedding = self.embedder.embed_query(QUESTION).await.unwrap();
        self.index
            .search(&request, &embedding)
            .await
            .unwrap()
            .into_iter()
            .take(self.config.max_sources as usize)
            .filter(|h| h.vector_score.unwrap() >= self.config.min_similarity)
            .map(|h| h.chunk.id)
            .collect()
    }
}

async fn ask(answerer: &MockAnswerer, cancel: CancellationToken) -> Vec<AnswerEvent> {
    answerer
        .ask(QUESTION, &[], AnswerLevel::Fast, UiLanguage::German, cancel)
        .await
        .unwrap()
        .map(|e| e.unwrap())
        .collect()
        .await
}

fn sources(events: &[AnswerEvent]) -> &[SearchHit] {
    events
        .iter()
        .find_map(|e| match e {
            AnswerEvent::Sources { hits } => Some(hits.as_slice()),
            _ => None,
        })
        .expect("Sources")
}

fn done(events: &[AnswerEvent]) -> &Answer {
    match events.last() {
        Some(AnswerEvent::Done { answer }) => answer,
        other => panic!("last event is no Done: {other:?}"),
    }
}

#[test]
fn ask_falls_back_without_the_reranker_when_it_fails() {
    block_on(async {
        for failure in [
            Failure::Error,
            Failure::WrongCount,
            Failure::Score(f32::NAN),
            Failure::Score(1.5),
            Failure::Score(-0.1),
        ] {
            let s = setup(config()).await;
            let answerer = s.answerer(Arc::new(FailingReranker::new(failure)));
            let events = ask(&answerer, CancellationToken::new()).await;
            assert_eq!(answer_order_violation(&events, false), None, "{failure:?}");
            let answer = done(&events);
            assert_eq!(answer.outcome, AnswerOutcome::Complete, "{failure:?}");
            assert!(!answer.no_sources, "{failure:?}");
            let hits = sources(&events);
            assert!(hits.iter().all(|h| h.rerank_score.is_none()), "{failure:?}");
            let ids: Vec<ChunkId> = hits.iter().map(|h| h.chunk.id.clone()).collect();
            let expected = s.expected_sources().await;
            assert!(!expected.is_empty());
            assert_eq!(ids, expected, "{failure:?}");
            assert_eq!(s.generator.requests().len(), 1, "{failure:?}");
        }
    });
}

#[test]
fn the_fallback_uses_min_similarity_not_min_relevance() {
    block_on(async {
        // (d) No vector score of the test data reaches 1.0.
        let s = setup(PipelineConfig {
            min_relevance: 0.1,
            min_similarity: 1.0,
            ..PipelineConfig::default()
        })
        .await;
        let embedding = s.embedder.embed_query(QUESTION).await.unwrap();
        let all = s
            .index
            .search(&SearchRequest::new(QUESTION, 100), &embedding)
            .await
            .unwrap();
        assert!(!all.is_empty());
        assert!(all.iter().all(|h| h.vector_score.unwrap() < 1.0));
        let answerer = s.answerer(Arc::new(FailingReranker::new(Failure::Error)));
        let events = ask(&answerer, CancellationToken::new()).await;
        assert_eq!(answer_order_violation(&events, false), None);
        assert!(done(&events).no_sources);
        assert_eq!(done(&events).outcome, AnswerOutcome::Complete);
        assert!(s.generator.requests().is_empty());
    });
}

#[test]
fn a_fallen_back_turn_is_saved_as_complete() {
    block_on(async {
        // (e) Through `KnowledgeBase::ask` with a chat.
        let s = setup(config()).await;
        let store = Arc::new(MockStore::new());
        let answerer = Arc::new(s.answerer(Arc::new(FailingReranker::new(Failure::Error))));
        let kb = KnowledgeBase::new(
            Arc::new(MockIngestor::new(
                Arc::new(MockParser::new()),
                Arc::new(MockChunker::default()),
                Arc::clone(&s.embedder),
                Arc::clone(&s.index),
                Arc::clone(&store) as Arc<dyn Store>,
                Arc::new(MockFiles::new()),
            )),
            answerer,
            Arc::clone(&store) as Arc<dyn Store>,
        );
        let id = ChatId::new("chat-1");
        let events: Vec<AnswerEvent> = kb
            .ask(
                QUESTION,
                Some(&id),
                AnswerLevel::Fast,
                CancellationToken::new(),
            )
            .await
            .unwrap()
            .map(|e| e.unwrap())
            .collect()
            .await;
        assert_eq!(done(&events).outcome, AnswerOutcome::Complete);
        let chat = store.chat(&id).await.unwrap().unwrap();
        assert_eq!(chat.turns.len(), 1);
        assert_eq!(chat.turns[0].answer.outcome, AnswerOutcome::Complete);
        assert!(!chat.turns[0].answer.citations.is_empty());
    });
}

#[test]
fn search_fails_with_a_failing_reranker() {
    block_on(async {
        // (f) No fallback in `search`.
        let cases = [
            (Failure::Error, ErrorKind::Model),
            (Failure::WrongCount, ErrorKind::Model),
            (Failure::Score(f32::NAN), ErrorKind::Model),
            (Failure::Score(1.5), ErrorKind::Model),
        ];
        for (failure, kind) in cases {
            let s = setup(config()).await;
            let answerer = s.answerer(Arc::new(FailingReranker::new(failure)));
            let error = answerer
                .search(&SearchRequest::new(QUESTION, 5), CancellationToken::new())
                .await
                .unwrap_err();
            assert_eq!(error.kind(), kind, "{failure:?}: {error}");
        }
        // The kind of the reranker's error is kept.
        struct Io;
        #[async_trait::async_trait]
        impl Reranker for Io {
            async fn rerank(&self, _: &str, _: &[Chunk], _: CancellationToken) -> Result<Vec<f32>> {
                Err(Error::Io(std::io::Error::other("gone")))
            }
        }
        let s = setup(config()).await;
        let error = s
            .answerer(Arc::new(Io))
            .search(&SearchRequest::new(QUESTION, 5), CancellationToken::new())
            .await
            .unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Io);
    });
}

#[test]
fn a_cancel_while_the_reranker_runs_ends_the_answer_without_fallback() {
    block_on(async {
        // (g) The reranker never returns; the cancel ends the answer at once.
        let s = setup(config()).await;
        let reranker = FailingReranker::new(Failure::Hangs);
        let (started, has_started) = oneshot::channel();
        *reranker.started.lock().unwrap() = Some(started);
        let answerer = s.answerer(Arc::new(reranker));
        let cancel = CancellationToken::new();
        let (events, ()) = futures::join!(ask(&answerer, cancel.clone()), async {
            has_started.await.unwrap();
            cancel.cancel();
        });
        assert_eq!(answer_order_violation(&events, false), None);
        assert_eq!(done(&events).outcome, AnswerOutcome::Cancelled);
        assert!(sources(&events).is_empty());
        assert!(s.generator.requests().is_empty());
    });
}

#[test]
fn cancelled_from_the_reranker_ends_the_answer_without_fallback() {
    block_on(async {
        // (h) `Err(Cancelled)` without a cancelled token.
        let s = setup(config()).await;
        let answerer = s.answerer(Arc::new(FailingReranker::new(Failure::Cancelled)));
        let cancel = CancellationToken::new();
        let events = ask(&answerer, cancel.clone()).await;
        assert!(!cancel.is_cancelled());
        assert_eq!(answer_order_violation(&events, false), None);
        assert_eq!(done(&events).outcome, AnswerOutcome::Cancelled);
        assert!(s.generator.requests().is_empty());
    });
}
