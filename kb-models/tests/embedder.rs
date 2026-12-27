//! The embedder with the test model (C11 to C16, C18, C35; the real model in
//! `real_models.rs`).

mod common;

use std::time::{Duration, Instant};

use common::*;
use kb_core::{CancellationToken, Embedder, Error};
use kb_models::OnnxEmbedder;
use tokenizers::Tokenizer;

const QUERY_PREFIX: &str = "task: search result | query: ";

fn tokenizer() -> Tokenizer {
    Tokenizer::from_file(test_models().join("tiny-embedding").join("tokenizer.json")).unwrap()
}

fn ids(text: &str) -> Vec<i64> {
    tokenizer()
        .encode(text, true)
        .unwrap()
        .get_ids()
        .iter()
        .map(|&i| i64::from(i))
        .collect()
}

fn decode(ids: &[i64]) -> String {
    let ids: Vec<u32> = ids.iter().map(|&i| u32::try_from(i).unwrap()).collect();
    tokenizer().decode(&ids, false).unwrap()
}

/// Text with at least `tokens` tokens of the test tokenizer.
fn long_text(tokens: usize) -> String {
    let sentence = "Die Würde des Menschen ist unantastbar. ";
    let mut text = String::new();
    while tokenizer().encode(text.as_str(), false).unwrap().len() < tokens {
        text.push_str(&sentence.repeat(200));
    }
    text
}

/// C11: empty queries are invalid, vectors have the dimension, finite values, norm 1.
#[tokio::test]
async fn c11_empty_queries_are_invalid_and_vectors_are_unit_vectors() {
    let embedder = tiny_embedder(2);
    for query in ["", " ", "\n\r\n", "\t", "\u{3000}", " \u{3000}\n"] {
        let result = embedder.embed_query(query).await;
        assert!(
            matches!(result, Err(Error::InvalidInput(_))),
            "{query:?}: {result:?}"
        );
    }
    for dimension in [768_u32, 300] {
        let embedder = tiny_embedder_dim(dimension, 2);
        let mut vectors = vec![embedder.embed_query("Wahlperiode").await.unwrap()];
        vectors.extend(
            embedder
                .embed_documents(&sample_chunks(5), CancellationToken::new())
                .await
                .unwrap(),
        );
        for vector in vectors {
            assert_eq!(vector.len(), embedder.space().dimension as usize);
            assert!(vector.iter().all(|v| v.is_finite()));
            assert!((norm(&vector) - 1.0).abs() < 1e-5);
        }
    }
}

/// C12: the prefixes go into the graph input and separate query from document.
#[tokio::test]
async fn c12_query_and_document_prefixes_go_into_the_graph_input() {
    let embedder = tiny_embedder(1);
    let text = "Wie lange dauert die Wahlperiode?";
    let query = embedder.query_input(text).unwrap();
    assert_eq!(query.first, format!("{QUERY_PREFIX}{text}"));
    assert_eq!(query.input_ids, ids(&query.first));
    assert_eq!(
        decode(&query.input_ids),
        format!("<bos>task: search result | query: {text}<eos>")
    );
    assert_eq!(query.attention_mask, vec![1; query.input_ids.len()]);
    assert_eq!(query.second, None);

    let document = embedder.document_input(&chunk(text, &[])).unwrap();
    assert_eq!(document.first, format!("title: none | text: {text}"));
    assert_eq!(document.input_ids, ids(&document.first));
    assert_eq!(
        decode(&document.input_ids),
        format!("<bos>title: none | text: {text}<eos>")
    );

    // The same text as query and as chunk gives different vectors.
    let as_query = embedder.embed_query(text).await.unwrap();
    let as_document = embedder
        .embed_documents(&[chunk(text, &[])], CancellationToken::new())
        .await
        .unwrap();
    assert_ne!(as_query, as_document[0]);
    assert!(cosine(&as_query, &as_document[0]) < 0.9999);
}

/// C13: the heading path is the title, joined with " / ", `none` without one.
#[tokio::test]
async fn c13_the_heading_path_is_the_title() {
    let embedder = tiny_embedder(1);
    let text = "(1) Die Würde des Menschen ist unantastbar.";
    let headed = chunk(text, &["I. - Die Grundrechte", "Art 1"]);
    let input = embedder.document_input(&headed).unwrap();
    assert_eq!(
        input.first,
        format!("title: I. - Die Grundrechte / Art 1 | text: {text}")
    );
    assert_eq!(input.input_ids, ids(&input.first));
    for heading in [&[][..], &[""][..], &["  "][..]] {
        let input = embedder.document_input(&chunk(text, heading)).unwrap();
        assert_eq!(
            input.first,
            format!("title: none | text: {text}"),
            "{heading:?}"
        );
    }
    let vectors = embedder
        .embed_documents(&[headed, chunk(text, &[])], CancellationToken::new())
        .await
        .unwrap();
    assert_ne!(vectors[0], vectors[1]);
}

/// C14: one vector per chunk in order; empty list; chunks without text.
#[tokio::test]
async fn c14_one_vector_per_chunk_in_order() {
    let embedder = tiny_embedder(2);
    assert!(
        embedder
            .embed_documents(&[], CancellationToken::new())
            .await
            .unwrap()
            .is_empty()
    );
    let mut chunks = sample_chunks(7);
    chunks.insert(2, chunk("", &[]));
    chunks.insert(4, chunk(" \n\u{3000}", &["Überschrift"]));
    let vectors = embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(vectors.len(), chunks.len());
    for (chunk, vector) in chunks.iter().zip(&vectors) {
        let alone = embedder
            .embed_documents(std::slice::from_ref(chunk), CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(&alone[0], vector);
        assert!((norm(vector) - 1.0).abs() < 1e-5);
    }
}

/// C15: equal input gives bit-equal vectors, whatever else is in the call.
#[tokio::test]
async fn c15_equal_input_gives_bit_equal_vectors() {
    let embedder = tiny_embedder(4);
    let chunks = sample_chunks(10);
    let first = embedder
        .embed_documents(&chunks, CancellationToken::new())
        .await
        .unwrap();
    let mut reversed = chunks.clone();
    reversed.reverse();
    let mut second = embedder
        .embed_documents(&reversed, CancellationToken::new())
        .await
        .unwrap();
    second.reverse();
    assert_eq!(first, second);
    let mixed = vec![
        chunks[3].clone(),
        chunk("Etwas ganz anderes", &["X"]),
        chunks[3].clone(),
    ];
    let third = embedder
        .embed_documents(&mixed, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(third[0], first[3]);
    assert_eq!(third[2], first[3]);
    let other = tiny_embedder(1);
    assert_eq!(
        other
            .embed_documents(&chunks, CancellationToken::new())
            .await
            .unwrap(),
        first
    );
    assert_eq!(
        embedder.embed_query("Würde").await.unwrap(),
        other.embed_query("Würde").await.unwrap()
    );
}

/// C16: a cancelled token stops at once; cancelling during a call stops after the
/// running chunk, without partial result; the next call works.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c16_cancel_before_and_during_embed_documents() {
    let embedder = tiny_embedder(1);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let before = embedder.runs_started();
    let result = embedder.embed_documents(&sample_chunks(50), cancel).await;
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(embedder.runs_started(), before, "nothing computed");

    // A round whose call ended before the cancel is run again (see C26 in `reranker.rs`).
    let mut round = 0;
    let (result, at_cancel) = loop {
        round += 1;
        assert!(round <= 20, "the call always ended before the cancel");
        let base = embedder.runs_started();
        let cancel = CancellationToken::new();
        let task = {
            let embedder = embedder.clone();
            let cancel = cancel.clone();
            tokio::spawn(async move { embedder.embed_documents(&sample_chunks(50), cancel).await })
        };
        while embedder.runs_started() < base + 3 {
            tokio::task::yield_now().await;
        }
        let hold = embedder.hold_runs();
        let at_cancel = embedder.runs_started();
        if at_cancel >= base + 50 {
            drop(hold);
            assert!(task.await.unwrap().is_ok());
            eprintln!("C16: round {round} ended before the cancel");
            continue;
        }
        cancel.cancel();
        let result = tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap();
        drop(hold);
        break (result, at_cancel);
    };
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert_eq!(
        embedder.runs_started(),
        at_cancel,
        "no run after the cancel"
    );
    let vectors = embedder
        .embed_documents(&sample_chunks(3), CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(vectors.len(), 3);
}

/// Dropping the future of `embed_documents` stops its work after the running chunk.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dropping_the_call_stops_the_work() {
    let embedder = tiny_embedder(1);
    let hold = embedder.hold_runs();
    let call = {
        let embedder = embedder.clone();
        tokio::spawn(async move {
            embedder
                .embed_documents(&sample_chunks(50), CancellationToken::new())
                .await
        })
    };
    while embedder.waiting_runs().1 == 0 {
        tokio::task::yield_now().await;
    }
    call.abort();
    assert!(call.await.unwrap_err().is_cancelled());
    drop(hold);
    let deadline = Instant::now() + Duration::from_secs(5);
    while embedder.waiting_runs() != (0, 0) && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(embedder.runs_started() <= 1, "{}", embedder.runs_started());
}

/// C18: inputs over 2,048 tokens are cut after F-C5 and equal the cut input.
#[tokio::test]
async fn c18_long_inputs_are_cut_and_equal_the_cut_input() {
    let embedder = tiny_embedder(2);
    let long = long_text(20_000);

    let input = embedder.query_input(&long).unwrap();
    assert!(
        input.input_ids.len() <= 2048 && input.input_ids.len() >= 2040,
        "{}",
        input.input_ids.len()
    );
    let kept = input.first.strip_prefix(QUERY_PREFIX).unwrap();
    assert!(long.starts_with(kept) && kept.len() < long.len());
    assert_eq!(input.input_ids, ids(&input.first));
    assert_eq!(
        embedder.embed_query(&long).await.unwrap(),
        embedder.embed_query(kept).await.unwrap()
    );

    let heading = ["I. - Die Grundrechte", "Art 1"];
    let over = chunk(&long, &heading);
    let input = embedder.document_input(&over).unwrap();
    assert!(input.input_ids.len() <= 2048);
    let kept = input
        .first
        .strip_prefix("title: I. - Die Grundrechte / Art 1 | text: ")
        .unwrap();
    assert!(long.starts_with(kept));
    let vectors = embedder
        .embed_documents(&[over, chunk(kept, &heading)], CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(vectors[0], vectors[1]);

    // 1,000 heading parts: the title is cut to 128 tokens first, then the text.
    let parts: Vec<String> = (0..1000).map(|i| format!("Teil {i}")).collect();
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    for text in ["kurz", long.as_str()] {
        let deep = chunk(text, &parts);
        let input = embedder.document_input(&deep).unwrap();
        assert!(input.input_ids.len() <= 2048);
        let title = input
            .first
            .strip_prefix("title: ")
            .unwrap()
            .split(" | text: ")
            .next()
            .unwrap();
        assert!(tokenizer().encode(title, false).unwrap().len() <= 128);
        assert!(parts.join(" / ").starts_with(title));
        let vector = embedder
            .embed_documents(&[deep], CancellationToken::new())
            .await
            .unwrap();
        assert!((norm(&vector[0]) - 1.0).abs() < 1e-5);
    }
    // A title that fits stays complete even if the text is cut.
    let input = embedder.document_input(&chunk(&long, &["Kurz"])).unwrap();
    assert!(input.first.starts_with("title: Kurz | text: "));
}

/// C35: unusual text does not panic; 10,000 one-word chunks take linear time.
#[tokio::test]
async fn c35_unusual_text_does_not_panic() {
    let embedder = tiny_embedder(2);
    let counter = embedder.token_counter();
    let texts = [
        "Null\0Byte",
        "\u{0301}",
        "\u{0308}\u{0308}\u{0308}",
        "😀🇩🇪👩‍👩‍👧",
        "\u{202E}gnuthcA\u{202C} \u{2066}isolate\u{2069} \u{200F}",
        "\u{FEFF}\u{200B}",
        "<bos><eos><pad>",
        "\u{FFFD}\u{10FFFF}",
    ];
    for text in texts {
        let vector = embedder.embed_query(&format!("x {text}")).await.unwrap();
        assert!((norm(&vector) - 1.0).abs() < 1e-5, "{text:?}");
        let vectors = embedder
            .embed_documents(&[chunk(text, &[text])], CancellationToken::new())
            .await
            .unwrap();
        assert!((norm(&vectors[0]) - 1.0).abs() < 1e-5, "{text:?}");
        use kb_core::TokenCounter;
        counter.count_tokens(text).await.unwrap();
    }
    let megabyte = "Würde ".repeat(200_000);
    embedder.embed_query(&megabyte).await.unwrap();
    embedder
        .embed_documents(&[chunk(&megabyte, &[])], CancellationToken::new())
        .await
        .unwrap();

    let words: Vec<_> = (0..10_000)
        .map(|i| chunk(&format!("Wort{i}"), &[]))
        .collect();
    let time = Instant::now();
    let small = embedder
        .embed_documents(&words[..1000], CancellationToken::new())
        .await
        .unwrap();
    let small_time = time.elapsed();
    let time = Instant::now();
    let all = embedder
        .embed_documents(&words, CancellationToken::new())
        .await
        .unwrap();
    let all_time = time.elapsed();
    report!(
        "C35: 1.000 Chunks {:.0} ms, 10.000 Chunks {:.0} ms (Faktor {:.1})",
        small_time.as_secs_f64() * 1000.0,
        all_time.as_secs_f64() * 1000.0,
        all_time.as_secs_f64() / small_time.as_secs_f64()
    );
    assert_eq!(all.len(), 10_000);
    assert_eq!(&all[..1000], small.as_slice());
    assert!(all_time < small_time * 20);
}

/// C35: error messages never contain text of the query or the chunk.
#[tokio::test]
async fn c35_error_messages_contain_no_input_text() {
    let marker = "Geheimnis-7f3a9c";
    let temp = temp_dir();
    copy_model("tiny-embedding-broken", temp.path());
    std::fs::copy(
        test_models().join("tiny-embedding").join("tokenizer.json"),
        temp.path().join("tokenizer.json"),
    )
    .unwrap();
    let mut model = tiny_embedding_model(temp.path(), 768);
    model.entry.files.retain(|f| f.path != "model.onnx_data");
    let broken = OnnxEmbedder::with_format(&model, 1, gemma_format()).unwrap();
    let mut messages = Vec::new();
    match broken.embed_query(marker).await {
        Err(Error::Model(message)) => messages.push(message),
        other => panic!("expected a model error, got {other:?}"),
    }
    let chunks = [chunk(marker, &[marker])];
    match broken
        .embed_documents(&chunks, CancellationToken::new())
        .await
    {
        Err(Error::Model(message)) => messages.push(message),
        other => panic!("expected a model error, got {other:?}"),
    }
    let cancel = CancellationToken::new();
    cancel.cancel();
    messages.push(
        tiny_embedder(1)
            .embed_documents(&chunks, cancel.clone())
            .await
            .unwrap_err()
            .to_string(),
    );
    use kb_core::Reranker;
    let reranker = tiny_reranker(1);
    messages.push(
        reranker
            .rerank(marker, &chunks, cancel)
            .await
            .unwrap_err()
            .to_string(),
    );
    messages.push(
        reranker
            .rerank(" ", &chunks, CancellationToken::new())
            .await
            .unwrap_err()
            .to_string(),
    );
    messages.push(
        tiny_embedder(1)
            .embed_query("\u{3000}")
            .await
            .unwrap_err()
            .to_string(),
    );
    for message in &messages {
        assert!(
            !message.contains(marker) && !message.contains("7f3a9c"),
            "{message}"
        );
    }
    report!("C35: Meldungen: {messages:#?}");
}

/// The cancel check between runs on its own: with the stopping inside ONNX Runtime
/// switched off, a cancel during a call still ends it before the next run.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cancel_check_between_runs_works_on_its_own() {
    let embedder = tiny_embedder(1);
    embedder.set_stop_running_runs(false);
    // A round whose call ended before the cancel is run again (see C26 in `reranker.rs`).
    let mut round = 0;
    let (result, at_cancel) = loop {
        round += 1;
        assert!(round <= 20, "the call always ended before the cancel");
        let base = embedder.runs_started();
        let cancel = CancellationToken::new();
        let task = {
            let embedder = embedder.clone();
            let cancel = cancel.clone();
            tokio::spawn(async move { embedder.embed_documents(&sample_chunks(50), cancel).await })
        };
        while embedder.runs_started() < base + 3 {
            tokio::task::yield_now().await;
        }
        let hold = embedder.hold_runs();
        let at_cancel = embedder.runs_started();
        if at_cancel >= base + 50 {
            drop(hold);
            assert!(task.await.unwrap().is_ok());
            eprintln!("cancel between runs: round {round} ended before the cancel");
            continue;
        }
        cancel.cancel();
        drop(hold);
        let result = tokio::time::timeout(Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap();
        break (result, at_cancel);
    };
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert!(
        embedder.runs_started() <= at_cancel + 1,
        "at most one run after the cancel"
    );
}
