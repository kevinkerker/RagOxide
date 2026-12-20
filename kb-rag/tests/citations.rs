//! Citation check (I25 to I27): fixed cases, generated texts against the contract's
//! sequence check, cut-off markers and no renumbering.

mod common;

use std::sync::Arc;

use common::*;
use kb_core::*;

/// Counts 100 tokens plus 480 per source, so 7 of 8 sources fit the limit of 3872.
fn seven_of_eight(text: &str) -> usize {
    100 + 480 * text.matches("Quelle ").count()
}

/// Answers `pieces` with 8 sources of which 7 are in the prompt; checks the sequence.
async fn answer_with(pieces: Vec<String>, failure: bool) -> (Answer, Vec<SearchHit>) {
    let mut generator = ScriptedGenerator::new()
        .counting(seven_of_eight)
        .reply_pieces(pieces);
    if failure {
        generator = generator.failing_stream(ErrorKind::Generator, "backend crashed");
    }
    let generator = Arc::new(generator);
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(8));
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    let prompt = &generator.answer_requests()[0].messages[1].content;
    assert!(prompt.contains("\n[7] ") && !prompt.contains("\n[8] "));
    (answer(&events).clone(), sources(&events))
}

#[tokio::test]
async fn fixed_cases_give_the_expected_text_and_citations() {
    let cases: &[(&str, &str, &[u32])] = &[
        ("[1, 2]", "[1][2]", &[1, 2]),
        ("[1-3]", "[1][2][3]", &[1, 2, 3]),
        ("[2\u{2013}4]", "[2][3][4]", &[2, 3, 4]),
        ("[ 1 ]", "[1]", &[1]),
        ("[\u{3000}1]", "[1]", &[1]),
        ("[01]", "[1]", &[1]),
        ("[1,1]", "[1]", &[1]),
        ("[0]", "", &[]),
        ("[8]", "", &[]),
        ("[9]", "", &[]),
        ("[1][3]", "[1][3]", &[1, 3]),
        ("[3, 1]", "[3][1]", &[1, 3]),
        ("[1 2]", "[1 2]", &[]),
        ("[]", "[]", &[]),
        ("[1,]", "[1,]", &[]),
        ("[abc]", "[abc]", &[]),
        ("[^1]", "[^1]", &[]),
        (
            "[Text](https://example.org)",
            "[Text](https://example.org)",
            &[],
        ),
        ("[3-1]", "[3-1]", &[]),
        ("[4294967296]", "[4294967296]", &[]),
        ("[[1]]", "[[1]]", &[1]),
        (
            "[1-4294967295]",
            "[1][2][3][4][5][6][7]",
            &[1, 2, 3, 4, 5, 6, 7],
        ),
        ("[2] und wieder [2]", "[2] und wieder [2]", &[2]),
        ("[5-9]", "[5][6][7]", &[5, 6, 7]),
    ];
    for (raw, expected, numbers) in cases {
        let (done, hits) = answer_with(vec![format!("Satz {raw} Ende.")], false).await;
        assert_eq!(done.text, format!("Satz {expected} Ende."), "{raw}");
        let cited: Vec<_> = done.citations.iter().map(|c| c.number).collect();
        assert_eq!(cited, *numbers, "{raw}");
        for citation in &done.citations {
            assert_eq!(citation.chunk, hits[citation.number as usize - 1].chunk);
            assert!(done.text.contains(&format!("[{}]", citation.number)));
        }
    }
}

#[tokio::test]
async fn cut_markers_go_only_from_incomplete_answers() {
    for cut in ["[", "[1", "[1,", "[1-", "[1, 2"] {
        let pieces = vec!["Belegt [2]. Weiter ".to_owned(), cut.to_owned()];
        let (failed, _) = answer_with(pieces.clone(), true).await;
        assert_eq!(failed.text, "Belegt [2]. Weiter ", "{cut}");
        assert!(matches!(failed.outcome, AnswerOutcome::Failed { .. }));
        let (complete, _) = answer_with(pieces, false).await;
        assert_eq!(complete.text, format!("Belegt [2]. Weiter {cut}"));
    }
}

#[tokio::test]
async fn numbers_are_not_renumbered() {
    let (done, _) = answer_with(vec!["A [2] und B [5].".into()], false).await;
    assert_eq!(done.text, "A [2] und B [5].");
    let cited: Vec<_> = done.citations.iter().map(|c| c.number).collect();
    assert_eq!(cited, [2, 5]);
}

/// Deterministic pseudo random numbers (xorshift64*).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

const PARTS: &[&str] = &[
    "Text ",
    "Prüfung ",
    "ß und Ä ",
    "\n",
    "[1]",
    "[2]",
    "[7]",
    "[8]",
    "[0]",
    "[1, 3]",
    "[2-4]",
    "[2\u{2013}9]",
    "[ 5 ]",
    "[01]",
    "[1,1]",
    "[1 2]",
    "[]",
    "[abc]",
    "[^1]",
    "[[2]]",
    "[3-1]",
    "[x](y)",
    "[",
    "]",
    "[1",
    "[1,",
    "[1-",
    " ",
    "[\u{3000}6]",
    "🙂",
    "[4294967296]",
    "[1-4294967295]",
];

#[tokio::test]
async fn generated_texts_always_give_a_valid_sequence() {
    let mut random = Random(0x5eed_1234_abcd_0042);
    for round in 0..500 {
        let mut text = String::new();
        while text.chars().count() < 2000 {
            text.push_str(PARTS[random.below(PARTS.len())]);
            if random.below(40) == 0 {
                break;
            }
        }
        // Split into deltas at character boundaries.
        let mut pieces = Vec::new();
        let mut current = String::new();
        for c in text.chars() {
            current.push(c);
            if random.below(5) == 0 {
                pieces.push(std::mem::take(&mut current));
            }
        }
        pieces.push(current);
        let failure = round % 3 == 0;
        // `answer_with` checks every sequence with `answer_order_violation`.
        answer_with(pieces, failure).await;
    }
}
