//! Tests with the real models from `RAGOXIDE_TEST_APP_MODELS_DIR` (F-C2, C32). Without the
//! variable every test reports "übersprungen" and passes. With it, the files are checked
//! against the SHA-256 of `models.toml` first; a wrong file fails the tests.
//!
//! The tests share one embedder and two rerankers with 8 threads and run one after the
//! other, so their timings do not disturb each other.

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use common::*;
use kb_core::{CancellationToken, Chunk, Embedder, Error, Reranker, TokenCounter};
use kb_models::{OnnxEmbedder, OnnxReranker, RunKind};
use tokenizers::Tokenizer;

const THREADS: usize = 8;
/// CPU load in percent below which the time limit of C28 applies (ADR 0186).
const LOAD_LIMIT: f64 = 20.0;

struct Real {
    embedder: OnnxEmbedder,
    reranker: OnnxReranker,
    /// The fallback reranker and its tokenizer; `None` if its folder is missing.
    fallback: Option<(OnnxReranker, Tokenizer)>,
    gemma: Tokenizer,
    xlmr: Tokenizer,
}

const NOT_TESTABLE: &str =
    "nicht testbar: der Ordner von gte-multilingual-reranker-base fehlt im Modellordner (C41)";

/// Held by each test: the tests with real models run one after the other.
async fn serial() -> tokio::sync::MutexGuard<'static, ()> {
    static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    SERIAL.lock().await
}

async fn real(test: &str) -> Option<(tokio::sync::MutexGuard<'static, ()>, &'static Real)> {
    let dir = real_models(test)?;
    let guard = serial().await;
    static REAL: OnceLock<Real> = OnceLock::new();
    let real = REAL.get_or_init(|| {
        let time = Instant::now();
        let embedder = OnnxEmbedder::new(&real_model(&dir, EMBEDDING_ID), THREADS).unwrap();
        report!(
            "Ladezeit {EMBEDDING_ID}: {:.2} s",
            time.elapsed().as_secs_f64()
        );
        let time = Instant::now();
        let reranker = OnnxReranker::new(&real_model(&dir, RERANKER_ID), THREADS).unwrap();
        report!(
            "Ladezeit {RERANKER_ID}: {:.2} s",
            time.elapsed().as_secs_f64()
        );
        // Independent tokenizers for the checks, without truncation and padding.
        let tokenizer = |id: &str| {
            let mut tokenizer = Tokenizer::from_file(dir.join(id).join("tokenizer.json")).unwrap();
            tokenizer.with_truncation(None).unwrap();
            tokenizer.with_padding(None);
            tokenizer
        };
        let fallback = if has_fallback(&dir) {
            let time = Instant::now();
            let fallback =
                OnnxReranker::new(&real_model(&dir, FALLBACK_RERANKER_ID), THREADS).unwrap();
            report!(
                "Ladezeit {FALLBACK_RERANKER_ID}: {:.2} s",
                time.elapsed().as_secs_f64()
            );
            Some((fallback, tokenizer(FALLBACK_RERANKER_ID)))
        } else {
            report!("{NOT_TESTABLE}");
            None
        };
        Real {
            embedder,
            reranker,
            fallback,
            gemma: tokenizer(EMBEDDING_ID),
            xlmr: tokenizer(RERANKER_ID),
        }
    });
    Some((guard, real))
}

/// Main reranker and, if present, the fallback reranker with their tokenizers.
fn rerankers(real: &Real) -> Vec<(&'static str, &OnnxReranker, &Tokenizer)> {
    let mut all = vec![(RERANKER_ID, &real.reranker, &real.xlmr)];
    match &real.fallback {
        Some((fallback, tokenizer)) => all.push((FALLBACK_RERANKER_ID, fallback, tokenizer)),
        None => report!("{NOT_TESTABLE}"),
    }
    all
}

fn ids(tokenizer: &Tokenizer, first: &str, second: Option<&str>) -> Vec<i64> {
    let encoding = match second {
        Some(second) => tokenizer.encode((first, second), true),
        None => tokenizer.encode(first, true),
    }
    .unwrap();
    encoding.get_ids().iter().map(|&i| i64::from(i)).collect()
}

/// German text from the passages with at least `tokens` tokens of the embedding model.
fn long_text(real: &Real, tokens: usize) -> String {
    let all: String = passages().iter().map(|p| format!("{} ", p.text)).collect();
    let mut text = all.clone();
    while real.gemma.encode(text.as_str(), false).unwrap().len() < tokens {
        text.push_str(&all);
    }
    text
}

/// German text from the passages with at least `bytes` bytes.
fn prose(bytes: usize) -> String {
    let all: String = passages().iter().map(|p| format!("{} ", p.text)).collect();
    all.repeat(bytes / all.len() + 1)
}

/// Chunks of about 400 tokens of the embedding model from the passages.
fn chunks_400(real: &Real, n: usize) -> Vec<Chunk> {
    let passages = passages();
    let mut text = String::new();
    let mut out = Vec::new();
    for passage in passages.iter().cycle() {
        text.push_str(&passage.text);
        text.push(' ');
        let encoding = real.gemma.encode(text.as_str(), false).unwrap();
        if encoding.len() >= 400 {
            let end = encoding.get_offsets()[399].1;
            out.push(chunk(&text[..end], &[passage.heading.as_str()]));
            text.clear();
            if out.len() == n {
                break;
            }
        }
    }
    out
}

struct Search {
    passages: Vec<Passage>,
    vectors: Vec<Vec<f32>>,
    queries: Vec<Vec<f32>>,
}

/// Vectors of all passages and questions, computed once (C17, used again in C24, C41).
async fn search(real: &Real) -> &'static Search {
    static SEARCH: OnceLock<Search> = OnceLock::new();
    if let Some(search) = SEARCH.get() {
        return search;
    }
    let passages = passages();
    let chunks: Vec<Chunk> = passages.iter().map(passage_chunk).collect();
    let time = Instant::now();
    let vectors = real
        .embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    report!(
        "embed_documents mit {} Passagen: {:.1} s",
        chunks.len(),
        time.elapsed().as_secs_f64()
    );
    let mut queries = Vec::new();
    for question in questions() {
        queries.push(real.embedder.embed_query(&question.text).await.unwrap());
    }
    SEARCH.get_or_init(|| Search {
        passages,
        vectors,
        queries,
    })
}

/// C17: cosine to the stored vectors of the embedding test and the ranking.
#[tokio::test]
async fn c17_vectors_match_the_embedding_test_and_rank_the_passages() {
    let Some((_guard, real)) = real("c17").await else {
        return;
    };
    let search = search(real).await;
    let stored = stored_vectors("passages.f32");
    let stored_questions = stored_vectors("questions.f32");
    let min_passage = search
        .vectors
        .iter()
        .zip(&stored)
        .map(|(a, b)| cosine(a, b))
        .fold(f64::INFINITY, f64::min);
    let min_question = search
        .queries
        .iter()
        .zip(&stored_questions)
        .map(|(a, b)| cosine(a, b))
        .fold(f64::INFINITY, f64::min);
    let index = passage_index(&search.passages);
    let (mut top1, mut top5) = (0, 0);
    for (question, query) in questions().iter().zip(&search.queries) {
        let order = ranking(query, &search.vectors);
        let relevant: Vec<usize> = question.relevant.iter().map(|r| index[r]).collect();
        if relevant.contains(&order[0]) {
            top1 += 1;
        }
        if order[..5].iter().any(|i| relevant.contains(i)) {
            top5 += 1;
        }
    }
    report!(
        "C17: Kosinus min Passagen {min_passage:.6}, min Fragen {min_question:.6}; Top-1 {top1}, Top-5 {top5} von 52"
    );
    assert_eq!(search.vectors.len(), 357);
    assert_eq!(search.queries.len(), 52);
    assert!(min_passage >= 0.999 && min_question >= 0.999);
    assert!(top1 >= 37 && top5 >= 49, "Top-1 {top1}, Top-5 {top5}");
}

/// C24 and C41: reranking the first 20 of the own vector search.
#[tokio::test]
async fn c24_c41_reranking_brings_the_right_passage_to_the_top() {
    let Some((_guard, real)) = real("c24").await else {
        return;
    };
    let search = search(real).await;
    let index = passage_index(&search.passages);
    let chunks: Vec<Chunk> = search.passages.iter().map(passage_chunk).collect();
    let plain: Vec<Chunk> = search
        .passages
        .iter()
        .map(|p| chunk(&p.text, &[]))
        .collect();
    let mut results = Vec::new();
    let mut runs = vec![
        (RERANKER_ID, &real.reranker, true),
        (RERANKER_ID, &real.reranker, false),
    ];
    match &real.fallback {
        Some((fallback, _)) => runs.push((FALLBACK_RERANKER_ID, fallback, true)),
        None => report!("{NOT_TESTABLE}"),
    }
    for (name, reranker, with_heading) in runs {
        let mut top1 = 0;
        let mut right_scores = Vec::new();
        let time = Instant::now();
        for (question, query) in questions().iter().zip(&search.queries) {
            let order: Vec<usize> = ranking(query, &search.vectors)[..20].to_vec();
            let candidates: Vec<Chunk> = order
                .iter()
                .map(|&i| {
                    if with_heading {
                        chunks[i].clone()
                    } else {
                        plain[i].clone()
                    }
                })
                .collect();
            let scores = reranker
                .rerank(&question.text, &candidates, CancellationToken::new())
                .await
                .unwrap();
            let best = (0..20)
                .max_by(|a, b| scores[*a].total_cmp(&scores[*b]))
                .unwrap();
            let relevant: Vec<usize> = question.relevant.iter().map(|r| index[r]).collect();
            if relevant.contains(&order[best]) {
                top1 += 1;
            }
            for (position, i) in order.iter().enumerate() {
                if relevant.contains(i) {
                    right_scores.push(scores[position]);
                }
            }
        }
        right_scores.sort_by(f32::total_cmp);
        let quantile =
            |q: f64| right_scores[((right_scores.len() - 1) as f64 * q).round() as usize];
        report!(
            "C24/C41: {name}, Überschrift {with_heading}: Top-1 {top1} von 52; Scores der richtigen Stelle unter den ersten 20 (n {}): min {:.3}, Q1 {:.3}, Median {:.3}, Q3 {:.3}, max {:.3}; {:.1} s",
            right_scores.len(),
            quantile(0.0),
            quantile(0.25),
            quantile(0.5),
            quantile(0.75),
            quantile(1.0),
            time.elapsed().as_secs_f64()
        );
        results.push(top1);
    }
    assert!(results[0] >= 44, "Top-1 mit Überschrift {}", results[0]);
}

/// C12, C13: prefixes and title, character by character, and their effect.
#[tokio::test]
async fn c12_c13_prefixes_and_title_go_into_the_graph_input() {
    let Some((_guard, real)) = real("c12_c13").await else {
        return;
    };
    let embedder = &real.embedder;
    let text = "(1) Die Würde des Menschen ist unantastbar.";
    let query = embedder.query_input(text).unwrap();
    assert_eq!(query.first, format!("task: search result | query: {text}"));
    assert_eq!(query.input_ids, ids(&real.gemma, &query.first, None));
    let ids_u32: Vec<u32> = query.input_ids.iter().map(|&i| i as u32).collect();
    assert_eq!(
        real.gemma.decode(&ids_u32, false).unwrap(),
        format!("<bos>{}<eos>", query.first)
    );

    let headed = chunk(text, &["I. - Die Grundrechte", "Art 1"]);
    let document = embedder.document_input(&headed).unwrap();
    assert_eq!(
        document.first,
        format!("title: I. - Die Grundrechte / Art 1 | text: {text}")
    );
    assert_eq!(document.input_ids, ids(&real.gemma, &document.first, None));
    let ids_u32: Vec<u32> = document.input_ids.iter().map(|&i| i as u32).collect();
    assert_eq!(
        real.gemma.decode(&ids_u32, false).unwrap(),
        format!("<bos>{}<eos>", document.first)
    );
    let bare = chunk(text, &[]);
    assert_eq!(
        embedder.document_input(&bare).unwrap().first,
        format!("title: none | text: {text}")
    );

    let as_query = embedder.embed_query(text).await.unwrap();
    let vectors = embedder
        .embed_documents(&[bare, headed], CancellationToken::new())
        .await
        .unwrap();
    let query_vs_document = cosine(&as_query, &vectors[0]);
    let with_vs_without = cosine(&vectors[0], &vectors[1]);
    report!(
        "C12: Kosinus Anfrage/Dokument {query_vs_document:.6}; C13: mit/ohne Titel {with_vs_without:.6}"
    );
    assert!(query_vs_document < 0.9999);
    assert!(with_vs_without < 0.9999);
}

/// C09 with the real model: 512 and 256 are the start of 768, normalised again.
#[tokio::test]
async fn c09_matryoshka_with_the_real_model() {
    let Some((_guard, real)) = real("c09").await else {
        return;
    };
    let dir = real_models("c09").unwrap();
    let chunks = sample_chunks(3);
    let query = "Ab welchem Alter ist man wählbar?";
    let long_query = real.embedder.embed_query(query).await.unwrap();
    let long_docs = real
        .embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    for dimension in [512_u32, 256] {
        let mut model = real_model(&dir, EMBEDDING_ID);
        model.entry.dimension = Some(dimension);
        let embedder = OnnxEmbedder::new(&model, THREADS).unwrap();
        assert_eq!(embedder.space().dimension, dimension);
        let short_query = embedder.embed_query(query).await.unwrap();
        let short_docs = embedder
            .embed_documents(&chunks, CancellationToken::new())
            .await
            .unwrap();
        for (short, long) in
            std::iter::once((&short_query, &long_query)).chain(short_docs.iter().zip(&long_docs))
        {
            assert_eq!(short.len(), dimension as usize);
            let head = &long[..dimension as usize];
            let head_norm = norm(head);
            let max = short
                .iter()
                .zip(head)
                .map(|(a, b)| (f64::from(*a) - f64::from(*b) / head_norm).abs())
                .fold(0.0, f64::max);
            assert!(max <= 1e-6, "{dimension}: {max}");
        }
    }
    let mut model = real_model(&dir, EMBEDDING_ID);
    model.entry.dimension = Some(1024);
    let error = OnnxEmbedder::new(&model, 1).unwrap_err();
    assert!(
        error.to_string().contains("1024") && error.to_string().contains("768"),
        "{error}"
    );
}

/// C11, C14, C15: invalid queries, normalised vectors, order, bit-equal results.
#[tokio::test]
async fn c11_c14_c15_vectors_are_normalised_ordered_and_reproducible() {
    let Some((_guard, real)) = real("c11_c14_c15").await else {
        return;
    };
    let embedder = &real.embedder;
    for query in ["", "   ", "\n\t", "\u{3000}"] {
        assert!(matches!(
            embedder.embed_query(query).await,
            Err(Error::InvalidInput(_))
        ));
    }
    let mut chunks = sample_chunks(6);
    chunks.push(chunk("   ", &["Leer"]));
    chunks.push(chunk("", &[]));
    let vectors = embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(vectors.len(), chunks.len());
    for vector in &vectors {
        assert_eq!(vector.len(), 768);
        assert!(vector.iter().all(|v| v.is_finite()));
        assert!((norm(vector) - 1.0).abs() < 1e-5);
    }
    for (i, c) in chunks.iter().enumerate() {
        let alone = embedder
            .embed_documents(std::slice::from_ref(c), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(alone[0], vectors[i], "chunk {i} alone");
    }
    let mut reversed = chunks.clone();
    reversed.reverse();
    let mut back = embedder
        .embed_documents(&reversed, CancellationToken::new())
        .await
        .unwrap();
    back.reverse();
    assert_eq!(back, vectors);
    let query = embedder.embed_query("Würde").await.unwrap();
    assert_eq!(embedder.embed_query("Würde").await.unwrap(), query);
}

/// C16: cancel during 50 chunks within 1 s, without a partial result; the next call works.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c16_cancel_during_embed_documents() {
    let Some((_guard, real)) = real("c16").await else {
        return;
    };
    let embedder = real.embedder.clone();
    let chunks = chunks_400(real, 50);
    let cancel = CancellationToken::new();
    let task = {
        let cancel = cancel.clone();
        let embedder = embedder.clone();
        tokio::spawn(async move { embedder.embed_documents(&chunks, cancel).await })
    };
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let time = Instant::now();
    cancel.cancel();
    let result = task.await.unwrap();
    let elapsed = time.elapsed();
    report!("C16: Abbruch nach {:.0} ms", elapsed.as_secs_f64() * 1000.0);
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(elapsed <= Duration::from_secs(1));
    let cancel = CancellationToken::new();
    cancel.cancel();
    let time = Instant::now();
    assert!(matches!(
        embedder.embed_documents(&sample_chunks(2), cancel).await,
        Err(Error::Cancelled)
    ));
    assert!(time.elapsed() < Duration::from_millis(50));
    assert_eq!(
        embedder
            .embed_documents(&sample_chunks(2), CancellationToken::new())
            .await
            .unwrap()
            .len(),
        2
    );
}

/// C18: inputs of 20,000 tokens are cut after F-C5 and equal the cut input.
#[tokio::test]
async fn c18_long_inputs_are_cut_like_the_cut_input() {
    let Some((_guard, real)) = real("c18").await else {
        return;
    };
    let embedder = &real.embedder;
    let long = long_text(real, 20_000);
    assert!(real.gemma.encode(long.as_str(), false).unwrap().len() >= 20_000);

    let input = embedder.query_input(&long).unwrap();
    assert!(input.input_ids.len() <= 2048 && input.input_ids.len() > 2000);
    let kept = input
        .first
        .strip_prefix("task: search result | query: ")
        .unwrap();
    assert!(long.starts_with(kept));
    let time = Instant::now();
    let vector = embedder.embed_query(&long).await.unwrap();
    let elapsed = time.elapsed();
    assert_eq!(vector, embedder.embed_query(kept).await.unwrap());
    let time_cut = Instant::now();
    embedder.embed_query(kept).await.unwrap();
    report!(
        "C18: Anfrage mit 2.048 Token: {:.0} ms (über die Grenze, mit Kürzung: {:.0} ms)",
        time_cut.elapsed().as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0
    );

    let heading = "I. - Die Grundrechte";
    let over = chunk(&long, &[heading, "Art 1"]);
    let input = embedder.document_input(&over).unwrap();
    assert!(input.input_ids.len() <= 2048 && input.input_ids.len() > 2000);
    let prefix = format!("title: {heading} / Art 1 | text: ");
    let kept = input.first.strip_prefix(prefix.as_str()).unwrap();
    assert!(long.starts_with(kept));
    let cut = chunk(kept, &[heading, "Art 1"]);
    let vectors = embedder
        .embed_documents(&[over, cut], CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(vectors[0], vectors[1]);

    // A heading path with 1,000 parts: the title is cut to at most 128 tokens.
    let parts: Vec<String> = (0..1000).map(|i| format!("Teil {i}")).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    let deep = chunk(&long, &parts);
    let input = embedder.document_input(&deep).unwrap();
    let title = input
        .first
        .strip_prefix("title: ")
        .unwrap()
        .split(" | text: ")
        .next()
        .unwrap();
    assert!(real.gemma.encode(title, false).unwrap().len() <= 128);
    let vector = embedder
        .embed_documents(&[deep], CancellationToken::new())
        .await
        .unwrap();
    assert!((norm(&vector[0]) - 1.0).abs() < 1e-5);
}

/// C19, C21: counting like the tokenizer library, fixed counts, time grows linearly.
#[tokio::test]
async fn c19_c21_token_counts_of_the_real_tokenizer() {
    let Some((_guard, real)) = real("c19_c21").await else {
        return;
    };
    let counter = real.embedder.token_counter();
    // Counts by Python tokenizers 0.23.3 (testdata/make_reference_ids.py).
    let fixed = [
        ("Die Würde des Menschen ist unantastbar.", 11),
        ("Größere Gefäße müssen regelmäßig geprüft werden.", 12),
        ("Bundestagsabgeordnete und Datennutzungsvertrag", 13),
        (
            "Am 23. Februar 2025 lag die Wahlbeteiligung bei 82,5 Prozent.",
            24,
        ),
        ("Straße, Maß und Fuß: Übung macht den Meister.", 12),
    ];
    for (text, expected) in fixed {
        assert_eq!(
            counter.count_tokens(text).await.unwrap(),
            expected,
            "{text}"
        );
        assert_eq!(real.gemma.encode(text, false).unwrap().len(), expected);
    }
    assert_eq!(counter.count_tokens("").await.unwrap(), 0);
    for passage in passages().iter().take(40) {
        let count = counter.count_tokens(&passage.text).await.unwrap();
        assert_eq!(
            count,
            real.gemma
                .encode(passage.text.as_str(), false)
                .unwrap()
                .len()
        );
        assert_eq!(counter.count_tokens(&passage.text).await.unwrap(), count);
    }
    for (name, base) in [
        ("Text", prose(1_000_000)),
        ("ohne Leerraum", "Würdeß1".repeat(200_000)),
    ] {
        let small = &base[..floor(&base, 100_000)];
        let large = &base[..floor(&base, 1_000_000)];
        let time = Instant::now();
        let small_count = counter.count_tokens(small).await.unwrap();
        let small_time = time.elapsed();
        let time = Instant::now();
        let large_count = counter.count_tokens(large).await.unwrap();
        let large_time = time.elapsed();
        report!(
            "C21: {name}: 100 KB {small_count} Token in {:.0} ms, 1 MB {large_count} Token in {:.0} ms (Faktor {:.1})",
            small_time.as_secs_f64() * 1000.0,
            large_time.as_secs_f64() * 1000.0,
            large_time.as_secs_f64() / small_time.as_secs_f64()
        );
        assert!(large_time <= small_time * 20);
    }
}

fn floor(text: &str, mut index: usize) -> usize {
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

/// C22, C23 (and C41 for the fallback): scores, errors and independence of the call.
#[tokio::test]
async fn c22_c23_scores_do_not_depend_on_the_call() {
    let Some((_guard, real)) = real("c22_c23").await else {
        return;
    };
    let passages = passages();
    let chunks: Vec<Chunk> = passages.iter().take(20).map(passage_chunk).collect();
    let query = "Ist die Würde des Menschen geschützt?";
    for (name, reranker, _) in rerankers(real) {
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        assert!(matches!(
            reranker.rerank("", &chunks, cancelled.clone()).await,
            Err(Error::Cancelled)
        ));
        assert!(matches!(
            reranker.rerank(query, &chunks, cancelled).await,
            Err(Error::Cancelled)
        ));
        for empty in ["", " \n", "\u{3000}"] {
            assert!(matches!(
                reranker
                    .rerank(empty, &chunks, CancellationToken::new())
                    .await,
                Err(Error::InvalidInput(_))
            ));
        }
        assert!(
            reranker
                .rerank(query, &[], CancellationToken::new())
                .await
                .unwrap()
                .is_empty()
        );
        let together = reranker
            .rerank(query, &chunks, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(together.len(), 20);
        assert!(
            together
                .iter()
                .all(|s| s.is_finite() && (0.0..=1.0).contains(s))
        );
        let mut reversed = chunks.clone();
        reversed.reverse();
        let mut back = reranker
            .rerank(query, &reversed, CancellationToken::new())
            .await
            .unwrap();
        back.reverse();
        assert_eq!(back, together, "{name}: reversed");
        for (i, c) in chunks.iter().enumerate().step_by(4) {
            let alone = reranker
                .rerank(query, std::slice::from_ref(c), CancellationToken::new())
                .await
                .unwrap();
            assert_eq!(alone, [together[i]], "{name}: chunk {i} alone");
        }
        report!("C23: {name}: 20 Scores allein, unter 19 anderen und umgekehrt bitgleich");
    }
}

/// C24 (pair format) and C41 (ids against Python tokenizers).
#[tokio::test]
async fn c24_c41_the_pair_has_heading_before_text() {
    let Some((_guard, real)) = real("c24_pair").await else {
        return;
    };
    let text = "(1) Die Würde des Menschen ist unantastbar.";
    let headed = chunk(text, &["I. - Die Grundrechte", "Art 1"]);
    let bare = chunk(text, &[]);
    for (name, reranker, tokenizer) in rerankers(real) {
        let input = reranker.pair_input("Würde", &headed).unwrap();
        assert_eq!(input.first, "Würde");
        assert_eq!(
            input.second.as_deref(),
            Some("I. - Die Grundrechte / Art 1\n(1) Die Würde des Menschen ist unantastbar.")
        );
        assert_eq!(
            input.input_ids,
            ids(tokenizer, &input.first, input.second.as_deref()),
            "{name}"
        );
        assert_eq!(
            reranker
                .pair_input("Würde", &bare)
                .unwrap()
                .second
                .as_deref(),
            Some(text)
        );
        let scores = reranker
            .rerank(
                "Würde",
                &[bare.clone(), headed.clone()],
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_ne!(scores[0], scores[1], "{name}");
    }

    let Some((fallback, _)) = &real.fallback else {
        report!("{NOT_TESTABLE}");
        return;
    };
    let records: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../testdata/gte-pairs.json")).unwrap();
    for record in &records {
        let query = record["query"].as_str().unwrap();
        let second = record["second"].as_str().unwrap();
        let expected: Vec<i64> = record["input_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        assert!(
            record["token_type_ids"]
                .as_array()
                .unwrap()
                .iter()
                .all(|v| v.as_i64() == Some(0))
        );
        let (heading, text) = match second.split_once('\n') {
            Some((heading, text)) => (heading.split(" / ").collect::<Vec<_>>(), text),
            None => (Vec::new(), second),
        };
        let input = fallback.pair_input(query, &chunk(text, &heading)).unwrap();
        assert_eq!(
            input.token_type_ids.as_deref(),
            Some(vec![0; input.input_ids.len()].as_slice())
        );
        assert!(input.attention_mask.iter().all(|&m| m == 1));
        if expected.len() <= 512 {
            assert_eq!(input.input_ids, expected, "{query}");
        } else {
            // Only the text is cut, at its end; no padding.
            let mut cut = expected[..511].to_vec();
            cut.push(2);
            assert_eq!(input.input_ids, cut, "{query}");
        }
    }
}

/// C25 (and C41): long query, heading and chunk are cut after F-C4.
#[tokio::test]
async fn c25_long_pairs_are_cut_after_the_rules() {
    let Some((_guard, real)) = real("c25").await else {
        return;
    };
    // Without line breaks, so the separator between heading and text is the only one.
    let long = long_text(real, 3000).replace('\n', " ");
    for (name, reranker, tokenizer) in rerankers(real) {
        let take = |n: usize| {
            let encoding = tokenizer.encode(long.as_str(), false).unwrap();
            long[..encoding.get_offsets()[n - 1].1].to_string()
        };
        let text = take(2000);
        let query = take(1000);
        let heading = take(500);
        let over = chunk(&text, &[heading.as_str()]);
        let input = reranker.pair_input(&query, &over).unwrap();
        let encoding = tokenizer
            .encode(
                (input.first.as_str(), input.second.clone().unwrap().as_str()),
                true,
            )
            .unwrap();
        assert!(input.input_ids.len() <= 512, "{name}");
        assert!(tokenizer.encode(input.first.as_str(), false).unwrap().len() <= 128);
        let (head, kept) = input.second.as_deref().unwrap().split_once('\n').unwrap();
        assert!(heading.starts_with(head) && text.starts_with(kept));
        let text_tokens = encoding
            .get_sequence_ids()
            .iter()
            .zip(encoding.get_offsets())
            .zip(encoding.get_special_tokens_mask())
            .filter(|((s, o), special)| **s == Some(1) && o.1 > head.len() + 1 && **special == 0)
            .count();
        report!(
            "C25: {name}: {} Token, davon Text {text_tokens}",
            input.input_ids.len()
        );
        assert!(text_tokens >= 316, "{name}: {text_tokens}");
        let scores = reranker
            .rerank(
                &query,
                &[over.clone(), chunk(kept, &[heading.as_str()])],
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(scores[0], scores[1], "{name}");
    }
}

/// C26 (and C41): cancel during 20 chunks within 0.5 s; the next call works.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c26_cancel_during_rerank() {
    let Some((_guard, real)) = real("c26").await else {
        return;
    };
    let chunks = chunks_400(real, 20);
    for (name, reranker, _) in rerankers(real) {
        let cancel = CancellationToken::new();
        let task = {
            let cancel = cancel.clone();
            let reranker = reranker.clone();
            let chunks = chunks.clone();
            tokio::spawn(async move {
                reranker
                    .rerank("Wer wählt den Bundespräsidenten?", &chunks, cancel)
                    .await
            })
        };
        tokio::time::sleep(Duration::from_millis(1000)).await;
        let time = Instant::now();
        cancel.cancel();
        let result = task.await.unwrap();
        let elapsed = time.elapsed();
        report!(
            "C26: {name}: Abbruch nach {:.0} ms",
            elapsed.as_secs_f64() * 1000.0
        );
        assert!(matches!(result, Err(Error::Cancelled)));
        assert!(elapsed <= Duration::from_millis(500));
        assert_eq!(
            reranker
                .rerank("Würde", &chunks[..2], CancellationToken::new())
                .await
                .unwrap()
                .len(),
            2
        );
    }
}

/// C28: a query waits at most for the running chunk; rerank alone and during ingestion.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn c28_a_query_runs_before_waiting_chunks() {
    let Some((_guard, real)) = real("c28").await else {
        return;
    };
    let embedder = real.embedder.clone();
    let chunks = chunks_400(real, 50);
    let candidates = chunks_400(real, 20);
    let query = "Wer wählt den Bundespräsidenten?";

    let time = Instant::now();
    real.reranker
        .rerank(query, &candidates, CancellationToken::new())
        .await
        .unwrap();
    let alone = time.elapsed();

    // Foreign load before the measurement (ADR 0186): the 0.5 s hold without it.
    let load = cpu_load();
    let cancel = CancellationToken::new();
    let task = {
        let embedder = embedder.clone();
        let cancel = cancel.clone();
        tokio::spawn(async move { embedder.embed_documents(&chunks, cancel).await })
    };
    tokio::time::sleep(Duration::from_millis(1200)).await;
    let mut latencies = Vec::new();
    for _ in 0..5 {
        let started = embedder.runs_started();
        let time = Instant::now();
        embedder.embed_query(query).await.unwrap();
        latencies.push(time.elapsed());
        let (number, _) = *embedder
            .run_log()
            .iter()
            .rev()
            .find(|(_, k)| *k == RunKind::Query)
            .unwrap();
        // At most the running chunk lies between the call and the query run.
        assert!(
            number <= started + 1,
            "query run {number}, runs started before the call {started}"
        );
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
    let time = Instant::now();
    real.reranker
        .rerank(query, &candidates, CancellationToken::new())
        .await
        .unwrap();
    let during = time.elapsed();
    cancel.cancel();
    let _ = task.await.unwrap();
    let max = latencies.iter().max().unwrap();
    report!(
        "C28: Fremdlast vorher {}; embed_query während embed_documents: {:?} ms (max {:.0} ms); rerank 20 allein {:.2} s, während embed_documents {:.2} s",
        load.map_or("unbekannt".to_string(), |l| format!("{l:.0} %")),
        latencies
            .iter()
            .map(|l| (l.as_secs_f64() * 1000.0).round())
            .collect::<Vec<_>>(),
        max.as_secs_f64() * 1000.0,
        alone.as_secs_f64(),
        during.as_secs_f64()
    );
    // ADR 0186: the order is checked always (above), the 0.5 s only without foreign load.
    match load {
        Some(load) if load < LOAD_LIMIT => assert!(*max <= Duration::from_millis(500)),
        _ => report!(
            "C28: Zeitgrenze 0,5 s nicht geprüft, Fremdlast nicht unter {LOAD_LIMIT} % (ADR 0186)"
        ),
    }
}

/// C27: concurrent calls on shared objects give the results of sequential calls.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn c27_concurrent_calls_equal_sequential_calls() {
    let Some((_guard, real)) = real("c27").await else {
        return;
    };
    let embedder: Arc<dyn Embedder> = Arc::new(real.embedder.clone());
    let reranker: Arc<dyn Reranker> = Arc::new(real.reranker.clone());
    let counter: Arc<dyn TokenCounter> = Arc::new(real.embedder.token_counter());
    let chunks = sample_chunks(4);
    let expected = (
        embedder.embed_query("Würde des Menschen").await.unwrap(),
        embedder
            .embed_documents(&chunks[..2], CancellationToken::new())
            .await
            .unwrap(),
        reranker
            .rerank("Würde", &chunks[..2], CancellationToken::new())
            .await
            .unwrap(),
        counter.count_tokens(&chunks[3].text).await.unwrap(),
    );
    let calls = Arc::new(AtomicU64::new(0));
    let mut tasks = Vec::new();
    for task in 0..5 {
        let (embedder, reranker, counter, chunks, expected, calls) = (
            Arc::clone(&embedder),
            Arc::clone(&reranker),
            Arc::clone(&counter),
            chunks.clone(),
            expected.clone(),
            Arc::clone(&calls),
        );
        tasks.push(tokio::spawn(async move {
            for round in 0..10 {
                match (task + round) % 4 {
                    0 => assert_eq!(
                        embedder.embed_query("Würde des Menschen").await.unwrap(),
                        expected.0
                    ),
                    1 => assert_eq!(
                        embedder
                            .embed_documents(&chunks[..2], CancellationToken::new())
                            .await
                            .unwrap(),
                        expected.1
                    ),
                    2 => assert_eq!(
                        reranker
                            .rerank("Würde", &chunks[..2], CancellationToken::new())
                            .await
                            .unwrap(),
                        expected.2
                    ),
                    _ => assert_eq!(
                        counter.count_tokens(&chunks[3].text).await.unwrap(),
                        expected.3
                    ),
                }
                calls.fetch_add(1, Ordering::Relaxed);
            }
            for _ in 0..30 {
                assert_eq!(
                    counter.count_tokens(&chunks[3].text).await.unwrap(),
                    expected.3
                );
                calls.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for task in tasks {
        task.await.unwrap();
    }
    assert!(calls.load(Ordering::Relaxed) >= 200);
}

/// C05: the executor is not blocked (runtime with one thread).
#[tokio::test(flavor = "current_thread")]
async fn c05_the_executor_keeps_running() {
    let Some((_guard, real)) = real("c05").await else {
        return;
    };
    let candidates = chunks_400(real, 20);
    let counter = real.embedder.token_counter();
    let megabyte = prose(1_000_000);
    let megabyte = &megabyte[..floor(&megabyte, 1_000_000)];
    let ticks = Arc::new(AtomicU64::new(0));
    let ticker = {
        let ticks = Arc::clone(&ticks);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(10)).await;
                ticks.fetch_add(1, Ordering::Relaxed);
            }
        })
    };
    let measure = |name: &str, before: u64, time: Instant| {
        let elapsed = time.elapsed();
        let count = ticks.load(Ordering::Relaxed) - before;
        report!(
            "C05: {name}: {count} Ticks in {:.0} ms",
            elapsed.as_secs_f64() * 1000.0
        );
        assert!(
            count as f64 >= elapsed.as_secs_f64() * 100.0 * 0.3,
            "{name}"
        );
    };
    let (before, time) = (ticks.load(Ordering::Relaxed), Instant::now());
    real.embedder
        .embed_documents(&candidates, CancellationToken::new())
        .await
        .unwrap();
    measure("embed_documents 20", before, time);
    let (before, time) = (ticks.load(Ordering::Relaxed), Instant::now());
    real.reranker
        .rerank("Würde", &candidates, CancellationToken::new())
        .await
        .unwrap();
    measure("rerank 20", before, time);
    let (before, time) = (ticks.load(Ordering::Relaxed), Instant::now());
    counter.count_tokens(megabyte).await.unwrap();
    measure("count_tokens 1 MB", before, time);
    ticker.abort();
}
