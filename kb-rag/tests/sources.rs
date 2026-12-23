//! Search, relevance and sources in `ask` (I17 to I19), budget (I20, I21), prompt (I23,
//! I24) and the fallback without reranker (I53).

mod common;

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use common::*;
use futures::StreamExt;
use kb_core::mock::{Gate, MockEmbedder};
use kb_core::*;
use kb_rag::{ANSWER_INSTRUCTION, NO_SOURCES_DE, NO_SOURCES_EN, RagAnswerer};

/// Budget limit with the default config (ADR 0204).
const LIMIT: usize = 4000 - 128;

/// Source headers `[n] ` at line starts in a user message.
fn headers(user: &str) -> Vec<u32> {
    user.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix('[')?;
            let (n, after) = rest.split_once("] ")?;
            after.contains(" | ").then(|| n.parse().ok())?
        })
        .collect()
}

fn user_of(request: &GenerationRequest) -> &str {
    &request.messages[1].content
}

// ---------------------------------------------------------------------------------------
// I17 to I19

#[tokio::test]
async fn ask_searches_hybrid_with_max_sources_and_the_rewritten_question() {
    let index = Arc::new(FixedIndex::new(hits(12)));
    let generator = Arc::new(ScriptedGenerator::new().rewriting_to("Eigenständige Frage?"));
    let config = PipelineConfig {
        max_sources: 5,
        ..PipelineConfig::default()
    };
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::clone(&index) as Arc<dyn Index>,
        None,
        Arc::clone(&generator) as Arc<dyn Generator>,
        config,
    );
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    let history = [turn("Erste Frage?", "Antwort.")];
    ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
    let seen = index.requests();
    assert_eq!(seen.len(), 2);
    for (request, text) in seen.iter().zip([QUESTION, "Eigenständige Frage?"]) {
        assert_eq!(request.text, text);
        assert_eq!(request.limit, 5);
        assert_eq!(request.mode, SearchMode::Hybrid);
        assert_eq!(request.documents, None);
    }
    assert_eq!(sources(&events), hits(12)[..5].to_vec());
}

fn next_down(v: f32) -> f32 {
    f32::from_bits(v.to_bits() - 1)
}

#[tokio::test]
async fn thresholds_include_the_value_itself() {
    // With a reranker, two values of min_relevance from the config.
    for min_relevance in [0.1_f32, 0.4] {
        let index_hits = vec![
            hit(
                0,
                &format!("score:{} genau", next_down(min_relevance)),
                Some(0.9),
            ),
            hit(1, &format!("score:{min_relevance} genau"), Some(0.1)),
            hit(2, "score:0.9 hoch", None),
        ];
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::new(FixedIndex::new(index_hits)),
            Some(Arc::new(TestReranker::ByText)),
            Arc::new(ScriptedGenerator::new()),
            PipelineConfig {
                min_relevance,
                ..PipelineConfig::default()
            },
        );
        let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
        let ids: Vec<_> = sources(&events).into_iter().map(|h| h.chunk.id.0).collect();
        assert_eq!(
            ids,
            ["doc-test#2", "doc-test#1"],
            "min_relevance {min_relevance}"
        );
    }
    // Without a reranker.
    let min_similarity = 0.3_f32;
    let index_hits = vec![
        hit(0, "a", Some(next_down(min_similarity))),
        hit(1, "b", Some(min_similarity)),
        hit(2, "c", None),
        hit(3, "d", Some(0.8)),
    ];
    let rag = simple(Arc::new(ScriptedGenerator::new()), index_hits);
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    let ids: Vec<_> = sources(&events).into_iter().map(|h| h.chunk.id.0).collect();
    assert_eq!(ids, ["doc-test#1", "doc-test#3"]);
}

#[tokio::test]
async fn without_a_relevant_hit_no_answer_call_and_a_fixed_text() {
    for (language, text) in [
        (UiLanguage::German, NO_SOURCES_DE),
        (UiLanguage::English, NO_SOURCES_EN),
    ] {
        for index_hits in [Vec::new(), vec![hit(0, "a", Some(0.1)), hit(1, "b", None)]] {
            for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
                let generator = Arc::new(ScriptedGenerator::new());
                let rag = simple(
                    Arc::clone(&generator) as Arc<dyn Generator>,
                    index_hits.clone(),
                );
                let stream = rag
                    .ask(
                        QUESTION,
                        &history,
                        AnswerLevel::Fast,
                        language,
                        CancellationToken::new(),
                    )
                    .await
                    .unwrap();
                let events = collect(stream).await;
                assert_valid(&events, !history.is_empty());
                let expected: &[&str] = if history.is_empty() {
                    &["Searching", "Sources", "Done"]
                } else {
                    &["StartingModel", "Searching", "Sources", "Done"]
                };
                assert_eq!(kinds(&events), expected);
                let done = answer(&events);
                assert!(done.no_sources);
                assert_eq!(done.text, text);
                assert!(done.citations.is_empty());
                assert_eq!(done.outcome, AnswerOutcome::Complete);
                assert!(generator.answer_requests().is_empty());
                if history.is_empty() {
                    assert!(generator.counted().is_empty());
                    assert!(generator.requests().is_empty());
                } else {
                    assert_eq!(generator.rewrite_requests().len(), 1);
                    assert!(
                        generator
                            .counted()
                            .iter()
                            .all(|(_, t)| !t.contains("Sources:"))
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------
// Budget (I20, I21)

/// Counts 100 tokens plus the sum of every `cost:<n>` in the text.
fn by_cost(text: &str) -> usize {
    100 + text
        .match_indices("cost:")
        .filter_map(|(at, _)| {
            text[at + 5..]
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse::<usize>().ok())
        })
        .sum::<usize>()
}

fn costed(costs: &[usize]) -> Vec<SearchHit> {
    costs
        .iter()
        .enumerate()
        .map(|(i, c)| hit(i, &format!("Quelle cost:{c} Ende"), Some(0.9)))
        .collect()
}

#[tokio::test]
async fn trailing_sources_are_dropped_leading_ones_kept_none_skipped() {
    let cases: [(&[usize], u32); 4] = [
        // (a) the eighth crosses the limit; 3940 lies between the limit and 4000.
        (&[480; 8], 7),
        // (d) all eight together count exactly the limit (100 + 7 * 480 + 412 = 3872):
        // reaching the limit is not crossing it (F-I5), the eighth stays.
        (&[480, 480, 480, 480, 480, 480, 480, 412], 8),
        // (b) the sixth crosses, the seventh alone would fit.
        (&[600, 600, 600, 600, 600, 2000, 10, 10], 5),
        // (c) all fit.
        (&[400; 8], 8),
    ];
    for (costs, in_prompt) in cases {
        for history in [
            vec![],
            vec![turn("Erste cost:900 Frage?", "Antwort cost:900.")],
        ] {
            let generator = Arc::new(
                ScriptedGenerator::new()
                    .counting(by_cost)
                    .reply(&["Satz [7] und [8]."]),
            );
            let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, costed(costs));
            let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
            assert_eq!(sources(&events).len(), 8);
            let requests = generator.answer_requests();
            assert_eq!(requests.len(), 1);
            let numbers = headers(user_of(&requests[0]));
            assert_eq!(numbers, (1..=in_prompt).collect::<Vec<_>>(), "{costs:?}");
            let cited: Vec<_> = answer(&events).citations.iter().map(|c| c.number).collect();
            let expected: Vec<u32> = [7, 8].into_iter().filter(|n| *n <= in_prompt).collect();
            assert_eq!(cited, expected);
            // Counted: instruction, sources and question, no history, after Sources.
            let prompt_counts: Vec<_> = generator
                .counted()
                .into_iter()
                .filter(|(_, t)| t.contains("Sources:"))
                .collect();
            assert!(prompt_counts.iter().all(|(level, text)| {
                *level == AnswerLevel::Fast
                    && text.starts_with(ANSWER_INSTRUCTION)
                    && !text.contains("Erste")
                    && text.ends_with(QUESTION)
            }));
            let used = by_cost(&format!("{ANSWER_INSTRUCTION}\n{}", user_of(&requests[0])));
            assert!(used <= LIMIT);
        }
    }
}

/// One token per four characters.
fn by_length(text: &str) -> usize {
    text.chars().count() / 4
}

/// Budget 600 (limit 472): the instruction, a header and a short question leave room
/// for a few hundred characters of a source.
fn small_budget() -> PipelineConfig {
    PipelineConfig {
        prompt_token_budget: 600,
        rewrite_history_tokens: 500,
        ..PipelineConfig::default()
    }
}

fn long_hits() -> Vec<SearchHit> {
    let text: String = "Prüffrist für Kühlgeräte: jährlich. "
        .chars()
        .cycle()
        .take(2000)
        .collect();
    vec![
        hit(0, &text, Some(0.9)),
        hit(1, &text, Some(0.9)),
        hit(2, "kurz", Some(0.9)),
    ]
}

#[tokio::test]
async fn the_first_source_is_shortened_if_none_fits() {
    let limit = 600 - 128;
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        let generator = Arc::new(
            ScriptedGenerator::new()
                .counting(by_length)
                .reply(&["Belegt [1], nicht [2]."]),
        );
        let index_hits = long_hits();
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::new(FixedIndex::new(index_hits.clone())),
            None,
            Arc::clone(&generator) as Arc<dyn Generator>,
            small_budget(),
        );
        let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
        let requests = generator.answer_requests();
        assert_eq!(requests.len(), 1);
        let user = user_of(&requests[0]);
        assert_eq!(headers(user), [1]);
        // The source text: a proper, non-empty start of the chunk plus "…".
        let mut lines = user.lines().skip_while(|l| !l.starts_with("[1] "));
        lines.next();
        let body = lines.next().unwrap();
        let start = body.strip_suffix('\u{2026}').expect("ends with …");
        let chunk = &index_hits[0].chunk.text;
        assert!(!start.is_empty() && start.len() < chunk.len() && chunk.starts_with(start));
        let counted = |s: &str| {
            by_length(&format!(
                "{ANSWER_INSTRUCTION}\n{}",
                user.replacen(body, &format!("{s}\u{2026}"), 1)
            ))
        };
        assert!(counted(start) <= limit);
        // The longest start that fits: one character more does not.
        let longer: String = chunk.chars().take(start.chars().count() + 1).collect();
        assert!(counted(&longer) > limit);
        // At most 20 counting calls for the shortening (plus the one that found no fit).
        let shortening = generator
            .counted()
            .iter()
            .filter(|(_, t)| t.contains('\u{2026}'))
            .count();
        assert!(shortening <= 20, "{shortening} counting calls");
        assert_eq!(sources(&events).len(), 3);
        let done = answer(&events);
        assert_eq!(done.text, "Belegt [1], nicht .");
        assert_eq!(done.citations.len(), 1);
        assert_eq!(done.citations[0].chunk, sources(&events)[0].chunk);
        assert_eq!(done.citations[0].chunk.text, *chunk);
    }
}

#[tokio::test]
async fn if_not_even_a_start_fits_the_model_is_not_called() {
    let question = format!("{QUESTION} {}", "Sehr lange Frage. ".repeat(110));
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        let generator = Arc::new(ScriptedGenerator::new().counting(by_length));
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::new(FixedIndex::new(long_hits())),
            None,
            Arc::clone(&generator) as Arc<dyn Generator>,
            small_budget(),
        );
        let events = ask_valid(&rag, &question, &history, AnswerLevel::Fast).await;
        assert!(generator.answer_requests().is_empty());
        // Done directly after the last event sent: StartingModel (A) or Sources (B).
        let k = kinds(&events);
        let last = if history.is_empty() {
            "StartingModel"
        } else {
            "Sources"
        };
        assert_eq!(k[k.len() - 2..], [last, "Done"]);
        let done = answer(&events);
        assert_eq!(done.text, "");
        assert_eq!(
            done.outcome,
            AnswerOutcome::Failed {
                kind: ErrorKind::InvalidInput,
                message: kb_rag::NO_SOURCE_FITS.into()
            }
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_while_shortening_ends_at_once() {
    let gate = Gate::new();
    let generator = Arc::new(
        ScriptedGenerator::new()
            .counting(by_length)
            .gating_counts("\u{2026}", gate.clone()),
    );
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(long_hits())),
        None,
        Arc::clone(&generator) as Arc<dyn Generator>,
        small_budget(),
    );
    let cancel = CancellationToken::new();
    let mut stream = rag
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            cancel.clone(),
        )
        .await
        .unwrap();
    let mut events = read_while_ready(&mut stream, Duration::from_millis(150)).await;
    assert_eq!(kinds(&events), ["Searching", "Sources", "StartingModel"]);
    let (rest, elapsed) = cancel_and_finish(&mut stream, &cancel).await;
    assert_at_once(elapsed, "shortening");
    events.extend(rest);
    assert_valid(&events, false);
    assert_eq!(answer(&events).outcome, AnswerOutcome::Cancelled);
    assert!(generator.answer_requests().is_empty());
}

// ---------------------------------------------------------------------------------------
// Prompt (I23, I24)

#[tokio::test]
async fn the_prompt_has_instruction_numbered_sources_and_question() {
    let texts = [
        "Prüfung der Kühlgeräte: Größe, Maß und Gefäß.\nZweite Zeile.",
        "| Gerät | Frist |\n| --- | --- |\n| Kühlschrank | 12 Monate |",
        "Siehe [Anhang] und [1] im Original; Klammern ] [ bleiben.",
    ];
    let mut index_hits: Vec<SearchHit> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| hit(i, t, Some(0.9)))
        .collect();
    index_hits[1].chunk.provenance.heading_path = vec!["Kapitel".into(), "Fristen".into()];
    let generator = Arc::new(ScriptedGenerator::new());
    let rag = simple(
        Arc::clone(&generator) as Arc<dyn Generator>,
        index_hits.clone(),
    );
    let history = [turn("Frühere Frage XYZ?", "Frühere Antwort QRS.")];
    for h in [&[][..], &history[..]] {
        ask_valid(&rag, QUESTION, h, AnswerLevel::Fast).await;
    }
    for request in generator.answer_requests() {
        assert_eq!(request.messages.len(), 2);
        assert_eq!(request.messages[0].role, Role::System);
        assert_eq!(request.messages[0].content, ANSWER_INSTRUCTION);
        assert_eq!(request.messages[1].role, Role::User);
        assert_eq!(request.max_tokens, Some(1024));
        assert_eq!(request.temperature, None);
        let user = user_of(&request);
        assert_eq!(headers(user), [1, 2, 3]);
        let mut at = 0;
        for (i, hit) in index_hits.iter().enumerate() {
            let provenance = &hit.chunk.provenance;
            let block = format!(
                "[{}] {} | {}\n{}\n",
                i + 1,
                provenance.source.name,
                provenance.heading_path.join(" > "),
                hit.chunk.text
            );
            let found = user[at..].find(&block).expect("source block in order") + at;
            at = found + block.len();
        }
        assert!(user.ends_with(&format!("Question: {QUESTION}")));
        assert!(!user.contains("XYZ") && !user.contains("QRS"));
    }
    for request in generator.rewrite_requests() {
        assert_eq!(request.temperature, None);
        assert_eq!(request.max_tokens, Some(1024));
    }
}

#[test]
fn the_instruction_has_the_parts_of_adr_0195() {
    let text = ANSWER_INSTRUCTION;
    assert!(text.contains("only"));
    assert!(text.contains("[1]") && text.contains("[1][3]"));
    assert!(text.contains("none of the sources"));
    assert!(text.contains("language of the question"));
    assert!(text.contains("Example source 1") && text.contains("Example source 2"));
    assert!(text.contains("Example answer") && text.contains("[2]."));
    // No header of the real form `[n] <file> | <path>` in the example.
    assert!(!text.contains(" | "));
    assert!(text.is_ascii(), "English instruction");
}

#[tokio::test]
async fn only_the_rewritten_question_stands_in_the_prompt() {
    let history = vec![turn("Erste Frage?", "Antwort.")];
    // Rewritten.
    let generator =
        Arc::new(ScriptedGenerator::new().rewriting_to("Wie oft prüft man Kühlgeräte?"));
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
    let user = user_of(&generator.answer_requests()[0]).to_owned();
    assert!(user.ends_with("Question: Wie oft prüft man Kühlgeräte?"));
    assert!(!user.contains(QUESTION));
    let counted: Vec<_> = generator
        .counted()
        .into_iter()
        .filter(|(_, t)| t.contains("Sources:"))
        .collect();
    assert!(
        counted
            .iter()
            .all(|(_, t)| t.ends_with("Wie oft prüft man Kühlgeräte?"))
    );

    // Not rewritten: empty result, history too long, question too long.
    let long_answer = "Wort ".repeat(1200);
    let long_question = format!("{QUESTION} {}", "Wort ".repeat(1100));
    let cases = [
        (
            ScriptedGenerator::new().rewriting_to("  \n "),
            history.clone(),
            QUESTION.to_owned(),
        ),
        (
            ScriptedGenerator::new().rewriting_to("Anders?"),
            vec![turn("Erste Frage?", &long_answer)],
            QUESTION.to_owned(),
        ),
        (
            ScriptedGenerator::new().rewriting_to("Anders?"),
            history.clone(),
            long_question,
        ),
    ];
    for (generator, history, question) in cases {
        let generator = Arc::new(generator);
        let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
        ask_valid(&rag, &question, &history, AnswerLevel::Fast).await;
        let user = user_of(&generator.answer_requests()[0]).to_owned();
        assert!(user.ends_with(&format!("Question: {question}")));
        assert!(!user.contains("Anders?"));
    }
}

// ---------------------------------------------------------------------------------------
// Fallback without reranker (I53)

/// Index hits: vector scores above, below and without, beyond max_sources as well.
fn fallback_hits() -> Vec<SearchHit> {
    let scores = [
        Some(0.9),
        None,
        Some(0.1),
        Some(0.8),
        Some(0.31),
        Some(0.29),
        Some(0.3),
        None,
        Some(0.95),
        Some(0.99),
    ];
    scores
        .iter()
        .enumerate()
        .map(|(i, s)| hit(i, &format!("score:0.9 Quelle {i}"), *s))
        .collect()
}

fn failing_rerankers() -> Vec<TestReranker> {
    vec![
        TestReranker::Fails(ErrorKind::Model, "session failed".into()),
        TestReranker::WrongCount,
        TestReranker::Score(f32::NAN),
        TestReranker::Score(1.5),
    ]
}

fn with_reranker(
    reranker: TestReranker,
    index_hits: Vec<SearchHit>,
) -> (RagAnswerer, Arc<ScriptedGenerator>) {
    let generator = Arc::new(ScriptedGenerator::new());
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(index_hits)),
        Some(Arc::new(reranker)),
        Arc::clone(&generator) as Arc<dyn Generator>,
        PipelineConfig::default(),
    );
    (rag, generator)
}

#[tokio::test]
async fn a_failing_reranker_falls_back_in_ask_only() {
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        for reranker in failing_rerankers() {
            let (rag, generator) = with_reranker(reranker, fallback_hits());
            let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
            let found = sources(&events);
            let ids: Vec<_> = found.iter().map(|h| h.chunk.id.0.as_str()).collect();
            // The relevant ones among the first eight, in index order (#8, #9 are beyond).
            assert_eq!(
                ids,
                ["doc-test#0", "doc-test#3", "doc-test#4", "doc-test#6"]
            );
            assert!(found.iter().all(|h| h.rerank_score.is_none()));
            assert_eq!(answer(&events).outcome, AnswerOutcome::Complete);
            assert_eq!(generator.answer_requests().len(), 1);
            let error = rag
                .search(&SearchRequest::new(QUESTION, 8), CancellationToken::new())
                .await
                .unwrap_err();
            assert_eq!(error.kind(), ErrorKind::Model);
        }
    }
    // Nothing above min_similarity: no_sources.
    let below: Vec<_> = fallback_hits()
        .into_iter()
        .map(|mut h| {
            h.vector_score = h.vector_score.map(|_| 0.2);
            h
        })
        .collect();
    for reranker in failing_rerankers() {
        let (rag, generator) = with_reranker(reranker, below.clone());
        let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
        assert!(answer(&events).no_sources);
        assert!(generator.requests().is_empty());
    }
}

#[tokio::test]
async fn a_fallback_turn_is_saved_as_complete() {
    let (rag, _) = with_reranker(
        TestReranker::Fails(ErrorKind::Model, "session failed".into()),
        fallback_hits(),
    );
    let (kb, store) = facade(Arc::new(rag));
    let chat = ChatId::new("chat-1");
    let stream = kb
        .ask(
            QUESTION,
            Some(&chat),
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let events = collect(stream).await;
    assert_valid(&events, false);
    let saved = store.chat(&chat).await.unwrap().unwrap();
    assert_eq!(saved.turns.len(), 1);
    assert_eq!(saved.turns[0].answer, *answer(&events));
    assert_eq!(saved.turns[0].answer.outcome, AnswerOutcome::Complete);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_while_the_reranker_hangs_is_no_fallback() {
    let started = Arc::new(AtomicUsize::new(0));
    let (rag, generator) =
        with_reranker(TestReranker::Hangs(Arc::clone(&started)), fallback_hits());
    let cancel = CancellationToken::new();
    let mut stream = rag
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            cancel.clone(),
        )
        .await
        .unwrap();
    let mut events = vec![stream.next().await.unwrap().unwrap()];
    while started.load(std::sync::atomic::Ordering::SeqCst) == 0 {
        tokio::task::yield_now().await;
        let pending = tokio::time::timeout(Duration::from_millis(5), stream.next()).await;
        if let Ok(item) = pending {
            events.push(item.unwrap().unwrap());
        }
    }
    let (rest, elapsed) = cancel_and_finish(&mut stream, &cancel).await;
    assert_at_once(elapsed, "reranker");
    events.extend(rest);
    assert_valid(&events, false);
    assert!(sources(&events).is_empty());
    assert_eq!(answer(&events).outcome, AnswerOutcome::Cancelled);
    assert!(generator.requests().is_empty());
}
