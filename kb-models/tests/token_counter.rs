//! The token counter with the test tokenizer (C19 to C21; the real tokenizer in
//! `real_models.rs`).

mod common;

use std::time::{Duration, Instant};

use common::*;
use kb_core::TokenCounter;
use kb_models::OnnxEmbedder;
use tokenizers::Tokenizer;

fn tokenizer() -> Tokenizer {
    Tokenizer::from_file(test_models().join("tiny-embedding").join("tokenizer.json")).unwrap()
}

/// C19: the count is the number of tokens without special tokens and prefix.
#[tokio::test]
async fn c19_counts_tokens_like_the_tokenizer() {
    let counter = tiny_embedder(1).token_counter();
    let tokenizer = tokenizer();
    assert_eq!(counter.count_tokens("").await.unwrap(), 0);
    // Fixed counts of the test tokenizer by Python tokenizers 0.23.3: a changed
    // tokenizer is noticed.
    let fixed = [
        ("Die Würde des Menschen ist unantastbar.", 28),
        ("Größere Gefäße müssen regelmäßig geprüft werden.", 40),
        ("Bundestagsabgeordnete und Datennutzungsvertrag", 36),
        (
            "Am 23. Februar 2025 lag die Wahlbeteiligung bei 82,5 Prozent.",
            55,
        ),
        ("Straße, Maß und Fuß: Übung macht den Meister.", 36),
    ];
    for (text, expected) in fixed {
        assert_eq!(
            counter.count_tokens(text).await.unwrap(),
            expected,
            "{text}"
        );
        assert_eq!(
            tokenizer.encode(text, false).unwrap().len(),
            expected,
            "{text}"
        );
        assert_eq!(
            counter.count_tokens(text).await.unwrap(),
            expected,
            "deterministic"
        );
    }
    for chunk in sample_chunks(10) {
        let count = counter.count_tokens(&chunk.text).await.unwrap();
        assert_eq!(
            count,
            tokenizer.encode(chunk.text.as_str(), false).unwrap().len()
        );
        // Without special tokens and without the prefix of the embedder.
        let embedder = tiny_embedder(1);
        let input = embedder.document_input(&chunk).unwrap();
        assert!(input.input_ids.len() > count + 2);
    }
}

/// C20: the counter shares the tokenizer of the embedder and does not read the file again.
#[tokio::test]
async fn c20_the_counter_shares_the_tokenizer_of_the_embedder() {
    let temp = temp_dir();
    let dir = temp.path().join("model");
    std::fs::create_dir(&dir).unwrap();
    copy_model("tiny-embedding", &dir);
    let embedder =
        OnnxEmbedder::with_format(&tiny_embedding_model(&dir, 768), 1, gemma_format()).unwrap();
    let text = "Die Würde des Menschen ist unantastbar.";
    // The tokenizer file is gone before the counter is made.
    std::fs::remove_file(dir.join("tokenizer.json")).unwrap();
    let counter = embedder.token_counter();
    assert_eq!(counter.count_tokens(text).await.unwrap(), 28);
    assert_eq!(
        embedder.token_counter().count_tokens(text).await.unwrap(),
        28
    );
}

/// C21: counting grows with the text and not faster; no panic for long texts. The
/// base is 200 KB against 2 MB, and each size counts as the best of five alternating runs, so
/// foreign load does not tip the factor; a quadratic counter gives a factor near 100.
#[tokio::test]
async fn c21_counting_grows_linearly() {
    let counter = tiny_embedder(1).token_counter();
    let prose = "Die Würde des Menschen ist unantastbar. Sie zu achten und zu schützen ist Verpflichtung aller staatlichen Gewalt. ";
    for (name, unit) in [("Text", prose), ("ohne Leerraum", "Würdeß1")] {
        let base = unit.repeat(2_000_000 / unit.len() + 1);
        // The sizes of the criterion count without panic.
        for size in [100_000, 1_000_000] {
            counter
                .count_tokens(&base[..floor(&base, size)])
                .await
                .unwrap();
        }
        let small = &base[..floor(&base, 200_000)];
        let large = &base[..floor(&base, 2_000_000)];
        let mut best = [Duration::MAX; 2];
        let mut counts = [0; 2];
        for _ in 0..5 {
            for (i, text) in [small, large].into_iter().enumerate() {
                let time = Instant::now();
                counts[i] = counter.count_tokens(text).await.unwrap();
                best[i] = best[i].min(time.elapsed());
            }
        }
        report!(
            "C21 (Testmodell): {name}: 200 KB {} Token in {:.0} ms, 2 MB {} Token in {:.0} ms (Bestwert aus 5, Faktor {:.1})",
            counts[0],
            best[0].as_secs_f64() * 1000.0,
            counts[1],
            best[1].as_secs_f64() * 1000.0,
            best[1].as_secs_f64() / best[0].as_secs_f64()
        );
        assert!(counts[1] > counts[0] * 9);
        assert!(best[1] <= best[0] * 20, "{name}");
    }
}

fn floor(text: &str, mut index: usize) -> usize {
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}
