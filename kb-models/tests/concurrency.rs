//! The executor is not blocked, concurrent calls, waiting queries first (C05, C27, C28),
//! with the test models.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::*;
use kb_core::{CancellationToken, Chunk, Embedder, Reranker, TokenCounter};
use kb_models::{OnnxEmbedder, RunKind};

/// Chunks whose text has far more than 2,048 tokens, so each one costs noticeable time.
fn heavy_chunks(n: usize) -> Vec<Chunk> {
    let text = "Die Würde des Menschen ist unantastbar. ".repeat(600);
    (0..n)
        .map(|i| chunk(&format!("{i} {text}"), &["Kopf"]))
        .collect()
}

/// Ticks of a second task every 2 ms while `work` runs on a runtime with one thread.
async fn ticks_during<F: std::future::Future>(name: &str, work: F) {
    let ticks = Arc::new(AtomicU64::new(0));
    let ticker = {
        let ticks = Arc::clone(&ticks);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(2)).await;
                ticks.fetch_add(1, Ordering::Relaxed);
            }
        })
    };
    tokio::task::yield_now().await;
    let time = Instant::now();
    work.await;
    let elapsed = time.elapsed();
    let count = ticks.load(Ordering::Relaxed);
    ticker.abort();
    report!(
        "C05: {name}: {count} Ticks in {:.0} ms",
        elapsed.as_secs_f64() * 1000.0
    );
    assert!(
        elapsed >= Duration::from_millis(30),
        "{name}: too short to tell ({elapsed:?})"
    );
    // A blocked executor gives no tick at all. Timers on Windows tick about every 16 ms,
    // so half of that rate is the bound.
    assert!(
        count as f64 >= elapsed.as_secs_f64() * 1000.0 / 32.0,
        "{name}: {count} ticks"
    );
}

/// C05: model runs and long counts leave the only executor thread free.
#[tokio::test(flavor = "current_thread")]
async fn c05_calls_do_not_block_the_executor() {
    let embedder = tiny_embedder(1);
    let reranker = tiny_reranker(1);
    let counter = embedder.token_counter();
    let chunks = heavy_chunks(20);
    ticks_during("embed_documents 20", async {
        embedder
            .embed_documents(&chunks, CancellationToken::new())
            .await
            .unwrap();
    })
    .await;
    ticks_during("rerank 20", async {
        reranker
            .rerank("Würde", &chunks, CancellationToken::new())
            .await
            .unwrap();
    })
    .await;
    let megabyte = "Die Würde des Menschen ist unantastbar. ".repeat(25_000);
    ticks_during("count_tokens 1 MB", async {
        counter.count_tokens(&megabyte).await.unwrap();
    })
    .await;
    ticks_during("embed_query long", async {
        for _ in 0..5 {
            embedder.embed_query(&chunks[0].text).await.unwrap();
        }
    })
    .await;
}

/// C27: concurrent calls from several tasks on shared trait objects give the results of
/// sequential calls.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn c27_concurrent_calls_equal_sequential_calls() {
    let tiny = tiny_embedder(2);
    let embedder: Arc<dyn Embedder> = Arc::new(tiny.clone());
    let reranker: Arc<dyn Reranker> = Arc::new(tiny_reranker(2));
    let counter: Arc<dyn TokenCounter> = Arc::new(tiny.token_counter());
    let chunks = sample_chunks(12);
    let queries: Vec<String> = (0..6).map(|i| format!("Frage {i} zur Würde")).collect();

    let mut expected_queries = Vec::new();
    for query in &queries {
        expected_queries.push(embedder.embed_query(query).await.unwrap());
    }
    let expected_documents = embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    let mut expected_scores = Vec::new();
    for query in &queries {
        expected_scores.push(
            reranker
                .rerank(query, &chunks, CancellationToken::new())
                .await
                .unwrap(),
        );
    }
    let mut expected_counts = Vec::new();
    for chunk in &chunks {
        expected_counts.push(counter.count_tokens(&chunk.text).await.unwrap());
    }

    let calls = Arc::new(AtomicU64::new(0));
    let mut tasks = Vec::new();
    for task in 0..6_usize {
        let embedder = Arc::clone(&embedder);
        let reranker = Arc::clone(&reranker);
        let counter = Arc::clone(&counter);
        let chunks = chunks.clone();
        let queries = queries.clone();
        let expected_queries = expected_queries.clone();
        let expected_documents = expected_documents.clone();
        let expected_scores = expected_scores.clone();
        let expected_counts = expected_counts.clone();
        let calls = Arc::clone(&calls);
        tasks.push(tokio::spawn(async move {
            for round in 0..40_usize {
                let i = (task * 7 + round) % queries.len();
                let j = (task + round) % chunks.len();
                match (task + round) % 4 {
                    0 => assert_eq!(
                        embedder.embed_query(&queries[i]).await.unwrap(),
                        expected_queries[i]
                    ),
                    1 => {
                        let part = &chunks[j..(j + 3).min(chunks.len())];
                        let vectors = embedder
                            .embed_documents(part, CancellationToken::new())
                            .await
                            .unwrap();
                        assert_eq!(vectors, expected_documents[j..j + part.len()]);
                    }
                    2 => {
                        let scores = reranker
                            .rerank(&queries[i], &chunks, CancellationToken::new())
                            .await
                            .unwrap();
                        assert_eq!(scores, expected_scores[i]);
                    }
                    _ => assert_eq!(
                        counter.count_tokens(&chunks[j].text).await.unwrap(),
                        expected_counts[j]
                    ),
                }
                calls.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert_eq!(calls.load(Ordering::Relaxed), 240);
}

async fn wait_for(embedder: &OnnxEmbedder, condition: impl Fn(&OnnxEmbedder) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !condition(embedder) {
        assert!(Instant::now() < deadline, "timed out");
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// C28: a query waits at most for the running chunk and runs before the remaining chunks
/// of a running `embed_documents`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn c28_a_query_runs_before_the_remaining_chunks() {
    // The query must come while chunks of the call are still due. Under load this task
    // may look only after the call has embedded all 50 chunks; such a round shows
    // nothing about the order and is run again with a new embedder.
    for round in 1..=20 {
        let embedder = tiny_embedder(1);
        let documents = {
            let embedder = embedder.clone();
            tokio::spawn(async move {
                embedder
                    .embed_documents(&sample_chunks(50), CancellationToken::new())
                    .await
            })
        };
        wait_for(&embedder, |e| e.runs_started() >= 2).await;
        let hold = embedder.hold_runs();
        let before = embedder.runs_started();
        if before >= 50 {
            drop(hold);
            assert_eq!(documents.await.unwrap().unwrap().len(), 50);
            eprintln!("C28: round {round} ended before the query");
            continue;
        }
        let query = {
            let embedder = embedder.clone();
            tokio::spawn(async move { embedder.embed_query("Würde").await })
        };
        wait_for(&embedder, |e| e.waiting_runs() == (1, 1)).await;
        drop(hold);
        query.await.unwrap().unwrap();
        let vectors = documents.await.unwrap().unwrap();
        assert_eq!(vectors.len(), 50);
        let log = embedder.run_log();
        let (number, _) = log
            .iter()
            .find(|(_, kind)| *kind == RunKind::Query)
            .copied()
            .unwrap();
        assert_eq!(number, before, "the query is the next run");
        assert_eq!(
            log.iter()
                .filter(|(_, kind)| *kind == RunKind::Document)
                .count(),
            50
        );
        return;
    }
    panic!("the call always ended before the query");
}

/// C28: two `embed_documents` wait, then a query comes: it runs next, before the waiting
/// runs of both calls (not in the order of arrival).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn c28_a_query_overtakes_two_waiting_calls() {
    let embedder = tiny_embedder(1);
    let hold = embedder.hold_runs();
    let mut calls = Vec::new();
    for _ in 0..2 {
        let embedder = embedder.clone();
        calls.push(tokio::spawn(async move {
            embedder
                .embed_documents(&sample_chunks(10), CancellationToken::new())
                .await
        }));
    }
    wait_for(&embedder, |e| e.waiting_runs() == (0, 2)).await;
    let query = {
        let embedder = embedder.clone();
        tokio::spawn(async move { embedder.embed_query("Würde").await })
    };
    wait_for(&embedder, |e| e.waiting_runs() == (1, 2)).await;
    drop(hold);
    query.await.unwrap().unwrap();
    for call in calls {
        assert_eq!(call.await.unwrap().unwrap().len(), 10);
    }
    let log = embedder.run_log();
    report!(
        "C28: Reihenfolge der Läufe: {:?}",
        log.iter().take(4).collect::<Vec<_>>()
    );
    assert_eq!(log[0], (0, RunKind::Query), "the query runs first");
    assert_eq!(log.len(), 21);
}

/// Several queries during one running `embed_documents`: each query that waits at the
/// gate, while a chunk of the call waits as well, is the next run. Measured from the
/// moment both wait (like the other tests with `hold_runs`), not from the call.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn queries_interleave_with_a_running_call() {
    let embedder = tiny_embedder(1);
    let documents = {
        let embedder = embedder.clone();
        tokio::spawn(async move {
            embedder
                .embed_documents(&heavy_chunks(40), CancellationToken::new())
                .await
        })
    };
    for round in 0..3_u64 {
        wait_for(&embedder, |e| e.runs_started() > round * 3).await;
        let hold = embedder.hold_runs();
        wait_for(&embedder, |e| e.waiting_runs() == (0, 1)).await;
        let query = {
            let embedder = embedder.clone();
            tokio::spawn(async move { embedder.embed_query("Würde").await })
        };
        wait_for(&embedder, |e| e.waiting_runs() == (1, 1)).await;
        let next = embedder.runs_started();
        drop(hold);
        query.await.unwrap().unwrap();
        let log = embedder.run_log();
        let (number, _) = *log
            .iter()
            .rev()
            .find(|(_, k)| *k == RunKind::Query)
            .unwrap();
        assert_eq!(number, next, "round {round}: the query is the next run");
    }
    assert_eq!(documents.await.unwrap().unwrap().len(), 40);
    let queries = embedder
        .run_log()
        .iter()
        .filter(|(_, k)| *k == RunKind::Query)
        .count();
    assert_eq!(queries, 3);
}
