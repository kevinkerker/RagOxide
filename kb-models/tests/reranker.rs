//! The reranker with the test models (C22 to C26 and, with a second test model of other
//! characteristics, C41; the real models in `real_models.rs`).

mod common;

use std::time::Duration;

use common::*;
use kb_core::{CancellationToken, Chunk, Error, Reranker};
use kb_models::OnnxReranker;
use kb_models::format::RerankerFormat;
use tokenizers::Tokenizer;

/// The two test rerankers with their tokenizer and format.
fn rerankers() -> Vec<(&'static str, OnnxReranker, Tokenizer, RerankerFormat)> {
    let tokenizer =
        |name: &str| Tokenizer::from_file(test_models().join(name).join("tokenizer.json")).unwrap();
    vec![
        (
            "tiny-reranker",
            tiny_reranker(2),
            tokenizer("tiny-reranker"),
            xlmr_format(),
        ),
        (
            "tiny-reranker-bert",
            tiny_bert_reranker(2),
            tokenizer("tiny-reranker-bert"),
            bert_format(),
        ),
    ]
}

fn ids(tokenizer: &Tokenizer, first: &str, second: &str) -> Vec<i64> {
    tokenizer
        .encode((first, second), true)
        .unwrap()
        .get_ids()
        .iter()
        .map(|&i| i64::from(i))
        .collect()
}

/// Text with at least `tokens` tokens of `tokenizer` (without special tokens).
fn text_with(tokenizer: &Tokenizer, tokens: usize, word: &str) -> String {
    let mut text = String::new();
    while tokenizer.encode(text.as_str(), false).unwrap().len() < tokens {
        text.push_str(&format!("{word} Würde des Menschen. ").repeat(50));
    }
    let end = tokenizer
        .encode(text.as_str(), false)
        .unwrap()
        .get_offsets()[tokens - 1]
        .1;
    text[..end].to_string()
}

fn candidates() -> Vec<Chunk> {
    sample_chunks(20)
}

/// C22 (and C41): one score per chunk in order, in [0, 1]; errors like the mock.
#[tokio::test]
async fn c22_scores_and_error_kinds_like_the_mock() {
    for (name, reranker, _, _) in rerankers() {
        let chunks = candidates();
        let scores = reranker
            .rerank("Würde", &chunks, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(scores.len(), chunks.len(), "{name}");
        assert!(
            scores
                .iter()
                .all(|s| s.is_finite() && (0.0..=1.0).contains(s)),
            "{name}"
        );
        for (i, c) in chunks.iter().enumerate() {
            let alone = reranker
                .rerank("Würde", std::slice::from_ref(c), CancellationToken::new())
                .await
                .unwrap();
            assert_eq!(alone[0], scores[i], "{name}: order");
        }
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        for query in ["", " ", "\u{3000}", "Würde"] {
            let result = reranker.rerank(query, &chunks, cancelled.clone()).await;
            assert!(
                matches!(result, Err(Error::Cancelled)),
                "{name}: cancelled first"
            );
        }
        for query in ["", " \n", "\u{3000}"] {
            let result = reranker
                .rerank(query, &chunks, CancellationToken::new())
                .await;
            assert!(
                matches!(result, Err(Error::InvalidInput(_))),
                "{name}: {query:?}"
            );
            let result = reranker.rerank(query, &[], CancellationToken::new()).await;
            assert!(
                matches!(result, Err(Error::InvalidInput(_))),
                "{name}: {query:?}"
            );
        }
        assert!(
            reranker
                .rerank("Würde", &[], CancellationToken::new())
                .await
                .unwrap()
                .is_empty()
        );
    }
}

/// C23 (and C41): the score of a chunk does not depend on the other chunks of the call.
/// The test models quantise dynamically over the batch, like the real file.
#[tokio::test]
async fn c23_the_score_does_not_depend_on_the_call() {
    for (name, reranker, _, _) in rerankers() {
        let chunks = candidates();
        let query = "Ist die Würde des Menschen geschützt?";
        let together = reranker
            .rerank(query, &chunks, CancellationToken::new())
            .await
            .unwrap();
        let mut reversed = chunks.clone();
        reversed.reverse();
        let mut back = reranker
            .rerank(query, &reversed, CancellationToken::new())
            .await
            .unwrap();
        back.reverse();
        assert_eq!(back, together, "{name}: reversed");
        for (i, c) in chunks.iter().enumerate() {
            let alone = reranker
                .rerank(query, std::slice::from_ref(c), CancellationToken::new())
                .await
                .unwrap();
            assert_eq!(alone, [together[i]], "{name}: chunk {i} alone");
        }
    }
}

/// C24 (and C41): heading before the text, character by character.
#[tokio::test]
async fn c24_the_heading_goes_before_the_text() {
    let text = "(1) Die Würde des Menschen ist unantastbar.";
    for (name, reranker, tokenizer, format) in rerankers() {
        let headed = chunk(text, &["I. - Die Grundrechte", "Art 1"]);
        let input = reranker.pair_input("Würde", &headed).unwrap();
        assert_eq!(input.first, "Würde");
        assert_eq!(
            input.second.as_deref(),
            Some("I. - Die Grundrechte / Art 1\n(1) Die Würde des Menschen ist unantastbar.")
        );
        assert_eq!(
            input.input_ids,
            ids(&tokenizer, &input.first, input.second.as_deref().unwrap()),
            "{name}"
        );
        assert_eq!(
            input.token_type_ids.is_some(),
            format.token_type_ids.is_some(),
            "{name}"
        );
        if let Some(types) = &input.token_type_ids {
            assert!(types.iter().all(|&t| t == 0) && types.len() == input.input_ids.len());
        }
        for heading in [&[][..], &[""][..], &[" "][..]] {
            let bare = reranker.pair_input("Würde", &chunk(text, heading)).unwrap();
            assert_eq!(bare.second.as_deref(), Some(text), "{name}");
        }
        let scores = reranker
            .rerank(
                "Würde",
                &[chunk(text, &[]), headed],
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_ne!(
            scores[0], scores[1],
            "{name}: the heading changes the score"
        );
    }
}

/// C25 (and C41): long query, heading and chunk are cut after F-C4, following the
/// maximum length of each format.
#[tokio::test]
async fn c25_long_pairs_are_cut_after_the_rules() {
    for (name, reranker, tokenizer, format) in rerankers() {
        let text = text_with(&tokenizer, 2000, "Text");
        let query = text_with(&tokenizer, 1000, "Frage");
        let heading = text_with(&tokenizer, 500, "Kopf");
        let over = chunk(&text, &[heading.as_str()]);
        let input = reranker.pair_input(&query, &over).unwrap();
        let second = input.second.clone().unwrap();
        assert!(
            input.input_ids.len() <= format.max_tokens,
            "{name}: {}",
            input.input_ids.len()
        );
        assert_eq!(
            input.input_ids,
            ids(&tokenizer, &input.first, &second),
            "{name}"
        );
        assert!(query.starts_with(&input.first));
        assert!(
            tokenizer.encode(input.first.as_str(), false).unwrap().len() <= format.max_query_tokens
        );
        let (head, kept) = second.split_once('\n').unwrap();
        assert!(
            heading.starts_with(head) && text.starts_with(kept),
            "{name}"
        );
        assert!(
            tokenizer
                .encode(format!("{head}\n").as_str(), false)
                .unwrap()
                .len()
                <= format.max_heading_tokens,
            "{name}"
        );
        let encoding = tokenizer
            .encode((input.first.as_str(), second.as_str()), true)
            .unwrap();
        let text_tokens = encoding
            .get_sequence_ids()
            .iter()
            .zip(encoding.get_offsets())
            .zip(encoding.get_special_tokens_mask())
            .filter(|((s, o), special)| **s == Some(1) && o.1 > head.len() + 1 && **special == 0)
            .count();
        let specials = encoding
            .get_special_tokens_mask()
            .iter()
            .filter(|s| **s == 1)
            .count();
        let minimum =
            format.max_tokens - specials - format.max_query_tokens - format.max_heading_tokens;
        assert!(text_tokens >= minimum, "{name}: {text_tokens} < {minimum}");
        let scores = reranker
            .rerank(
                &query,
                &[over.clone(), chunk(kept, &[heading.as_str()])],
                CancellationToken::new(),
            )
            .await
            .unwrap();
        assert_eq!(
            scores[0], scores[1],
            "{name}: over the limit equals the cut chunk"
        );
        // A chunk that fits stays whole, the query is not cut further.
        let short = reranker
            .pair_input("Würde", &chunk("Kurz.", &["Kopf"]))
            .unwrap();
        assert_eq!(short.second.as_deref(), Some("Kopf\nKurz."));
    }
}

/// C26 (and C41): cancel before and during a call; the next call works.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn c26_cancel_before_and_during_rerank() {
    for (name, reranker, _, _) in rerankers() {
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(matches!(
            reranker.rerank("Würde", &candidates(), cancel).await,
            Err(Error::Cancelled)
        ));
        assert_eq!(reranker.runs_started(), 0, "{name}: nothing computed");

        // The cancel must come while chunks are still due. Under load this task may look
        // only after the call has scored all 20 chunks; such a round shows nothing about
        // a cancel during the call and is run again.
        let mut round = 0;
        let (result, at_cancel) = loop {
            round += 1;
            assert!(
                round <= 20,
                "{name}: the call always ended before the cancel"
            );
            let base = reranker.runs_started();
            let cancel = CancellationToken::new();
            let task = {
                let reranker = reranker.clone();
                let cancel = cancel.clone();
                tokio::spawn(async move { reranker.rerank("Würde", &candidates(), cancel).await })
            };
            while reranker.runs_started() < base + 3 {
                tokio::task::yield_now().await;
            }
            let hold = reranker.hold_runs();
            let at_cancel = reranker.runs_started();
            if at_cancel >= base + 20 {
                drop(hold);
                assert!(task.await.unwrap().is_ok(), "{name}");
                eprintln!("C26 {name}: round {round} ended before the cancel");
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
        assert!(
            matches!(result, Err(Error::Cancelled)),
            "{name}: {result:?}"
        );
        assert_eq!(
            reranker.runs_started(),
            at_cancel,
            "{name}: no run after the cancel"
        );
        let scores = reranker
            .rerank("Würde", &candidates()[..3], CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(scores.len(), 3);
    }
}

/// The cancel check between runs on its own: with the stopping inside ONNX Runtime
/// switched off, a cancel during a call still ends it before the next run.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_cancel_check_between_runs_works_on_its_own() {
    for (name, reranker, _, _) in rerankers() {
        reranker.set_stop_running_runs(false);
        // A round whose call ended before the cancel is run again (see C26).
        let mut round = 0;
        let (result, at_cancel) = loop {
            round += 1;
            assert!(
                round <= 20,
                "{name}: the call always ended before the cancel"
            );
            let base = reranker.runs_started();
            let chunks: Vec<Chunk> = sample_chunks(50);
            let cancel = CancellationToken::new();
            let task = {
                let reranker = reranker.clone();
                let cancel = cancel.clone();
                tokio::spawn(async move { reranker.rerank("Würde", &chunks, cancel).await })
            };
            while reranker.runs_started() < base + 3 {
                tokio::task::yield_now().await;
            }
            let hold = reranker.hold_runs();
            let at_cancel = reranker.runs_started();
            if at_cancel >= base + 50 {
                drop(hold);
                assert!(task.await.unwrap().is_ok(), "{name}");
                eprintln!("{name}: round {round} ended before the cancel");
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
        assert!(
            matches!(result, Err(Error::Cancelled)),
            "{name}: {result:?}"
        );
        assert!(
            reranker.runs_started() <= at_cancel + 1,
            "{name}: at most one run after the cancel"
        );
    }
}
