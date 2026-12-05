//! C29: the flows of the mock tests in `kb-core/tests/mocks.rs` (`:452`, `:476`, `:762`,
//! `:1077`, `:1825`), run once with the mocks and once with this package (test models),
//! comparing what the contract promises. The deviations from the mocks are listed in the
//! README ("Abweichungen vom Mock").

mod common;

use std::sync::Arc;

use common::*;
use kb_core::mock::{MockEmbedder, MockReranker, MockTokenCounter, fixtures};
use kb_core::{CancellationToken, Embedder, ErrorKind, Reranker, TokenCounter};

/// What the contract of `Embedder` promises for the flow of
/// `embedder_returns_normalised_vectors_of_its_space` and
/// `embedder_normalises_text_without_words`.
#[derive(Debug, PartialEq)]
struct EmbedderContract {
    lengths_are_dimension: bool,
    one_vector_per_chunk: bool,
    normalised: bool,
    cancelled_kind: ErrorKind,
    empty_query_kind: ErrorKind,
    without_words_normalised: bool,
    empty_list_is_empty: bool,
}

async fn embedder_flow(embedder: Arc<dyn Embedder>) -> EmbedderContract {
    let dimension = embedder.space().dimension as usize;
    let chunks = fixtures::chunks();
    let vectors = embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    let query = embedder.embed_query("Prüffristen").await.unwrap();
    let cancel = CancellationToken::new();
    cancel.cancel();
    let without_words = embedder.embed_query("?!").await.unwrap();
    EmbedderContract {
        lengths_are_dimension: vectors.iter().chain([&query]).all(|v| v.len() == dimension),
        one_vector_per_chunk: vectors.len() == chunks.len(),
        normalised: vectors
            .iter()
            .chain([&query])
            .all(|v| (norm(v) - 1.0).abs() < 1e-5),
        cancelled_kind: embedder
            .embed_documents(&chunks, cancel)
            .await
            .unwrap_err()
            .kind(),
        empty_query_kind: embedder.embed_query(" \u{3000}").await.unwrap_err().kind(),
        without_words_normalised: (norm(&without_words) - 1.0).abs() < 1e-5,
        empty_list_is_empty: embedder
            .embed_documents(&[], CancellationToken::new())
            .await
            .unwrap()
            .is_empty(),
    }
}

#[tokio::test]
async fn the_embedder_keeps_the_contract_of_the_mock() {
    let mock = embedder_flow(Arc::new(MockEmbedder::new(16))).await;
    let ours = embedder_flow(Arc::new(tiny_embedder_dim(16, 1))).await;
    assert_eq!(ours, mock);

    // Deviation (README): the mock embeds query and document alike, this package not.
    let mock = MockEmbedder::new(16);
    let text = "Fluchtwege müssen frei bleiben.";
    let as_query = mock.embed_query(text).await.unwrap();
    let as_document = mock
        .embed_documents(&[chunk(text, &[])], CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(as_query, as_document[0]);
    let ours = tiny_embedder(1);
    let as_query = ours.embed_query(text).await.unwrap();
    let as_document = ours
        .embed_documents(&[chunk(text, &[])], CancellationToken::new())
        .await
        .unwrap();
    assert_ne!(as_query, as_document[0]);
}

/// What the contract of `Reranker` promises for the flows of
/// `reranker_scores_in_unit_interval_in_input_order` and
/// `the_reranker_scores_heading_and_text_independent_of_the_call`.
#[derive(Debug, PartialEq)]
struct RerankerContract {
    one_score_per_chunk: bool,
    in_unit_interval: bool,
    cancelled_kind: ErrorKind,
    cancelled_before_empty_query: ErrorKind,
    empty_query_kind: ErrorKind,
    alone_equals_together: bool,
    order_does_not_matter: bool,
    heading_changes_score: bool,
}

async fn reranker_flow(reranker: Arc<dyn Reranker>) -> RerankerContract {
    let chunks = fixtures::chunks();
    let query = "Prüfung Fluchtwege";
    let together = reranker
        .rerank(query, &chunks, CancellationToken::new())
        .await
        .unwrap();
    let mut alone_equals_together = true;
    for (chunk, score) in chunks.iter().zip(&together) {
        let alone = reranker
            .rerank(query, std::slice::from_ref(chunk), CancellationToken::new())
            .await
            .unwrap();
        alone_equals_together &= alone == [*score];
    }
    let mut reversed = chunks.clone();
    reversed.reverse();
    let mut back = reranker
        .rerank(query, &reversed, CancellationToken::new())
        .await
        .unwrap();
    back.reverse();
    let mut plain = chunks[0].clone();
    plain.text = "Alle zwei Jahre.".into();
    plain.provenance.heading_path = vec!["Allgemeines".into()];
    let mut headed = plain.clone();
    headed.provenance.heading_path = vec!["Prüfung der Fluchtwege".into()];
    let heading = reranker
        .rerank(query, &[plain, headed], CancellationToken::new())
        .await
        .unwrap();
    let cancel = CancellationToken::new();
    cancel.cancel();
    RerankerContract {
        one_score_per_chunk: together.len() == chunks.len(),
        in_unit_interval: together
            .iter()
            .all(|s| s.is_finite() && (0.0..=1.0).contains(s)),
        cancelled_kind: reranker
            .rerank("x", &chunks, cancel.clone())
            .await
            .unwrap_err()
            .kind(),
        cancelled_before_empty_query: reranker
            .rerank(" ", &chunks, cancel)
            .await
            .unwrap_err()
            .kind(),
        empty_query_kind: reranker
            .rerank(" ", &chunks, CancellationToken::new())
            .await
            .unwrap_err()
            .kind(),
        alone_equals_together,
        order_does_not_matter: back == together,
        heading_changes_score: heading[0] != heading[1],
    }
}

#[tokio::test]
async fn the_reranker_keeps_the_contract_of_the_mock() {
    let mock = reranker_flow(Arc::new(MockReranker)).await;
    let ours = reranker_flow(Arc::new(tiny_reranker(1))).await;
    assert_eq!(ours, mock);
    let ours = reranker_flow(Arc::new(tiny_bert_reranker(1))).await;
    assert_eq!(ours, mock);
}

/// `token_counter_counts_words`: both count deterministically and 0 for the empty
/// text; the mock counts words, this package tokens of the tokenizer (deviation).
#[tokio::test]
async fn the_token_counter_keeps_the_contract_of_the_mock() {
    let text = "| Gerät | Prüfdatum |";
    let mock: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
    let ours: Arc<dyn TokenCounter> = Arc::new(tiny_embedder(1).token_counter());
    for counter in [&mock, &ours] {
        assert_eq!(counter.count_tokens("").await.unwrap(), 0);
        let first = counter.count_tokens(text).await.unwrap();
        assert_eq!(counter.count_tokens(text).await.unwrap(), first);
        assert!(
            counter
                .count_tokens(&format!("{text} {text}"))
                .await
                .unwrap()
                > first
        );
    }
    assert_eq!(mock.count_tokens(text).await.unwrap(), 5);
    assert_ne!(ours.count_tokens(text).await.unwrap(), 5);
}

/// The mock tests run under `futures::executor::block_on`, without tokio. The package
/// then works in the calling thread instead of panicking (README, deviation 10).
#[test]
fn the_package_works_without_a_tokio_runtime() {
    futures::executor::block_on(async {
        let mock = embedder_flow(Arc::new(MockEmbedder::new(16))).await;
        let ours = embedder_flow(Arc::new(tiny_embedder_dim(16, 1))).await;
        assert_eq!(ours, mock);
        let mock = reranker_flow(Arc::new(MockReranker)).await;
        let ours = reranker_flow(Arc::new(tiny_reranker(1))).await;
        assert_eq!(ours, mock);
        let counter = tiny_embedder(1).token_counter();
        let long = "Würde ".repeat(20_000);
        assert!(counter.count_tokens(&long).await.unwrap() > 20_000);
    });
}
