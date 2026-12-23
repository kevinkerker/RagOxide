//! Rewriting a follow-up question (I28 to I30).

mod common;

use std::sync::Arc;

use common::*;
use kb_core::mock::MockEmbedder;
use kb_core::*;
use kb_rag::REWRITE_INSTRUCTION;

/// The sum of every `cost:<n>` in the text.
fn costs_only(text: &str) -> usize {
    text.match_indices("cost:")
        .filter_map(|(at, _)| {
            text[at + 5..]
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse::<usize>().ok())
        })
        .sum()
}

fn costed_turn(name: &str, cost: usize) -> ChatTurn {
    turn(
        &format!("Frage {name} cost:{cost}"),
        &format!("Antwort {name}"),
    )
}

#[tokio::test]
async fn the_newest_whole_turns_within_the_budget_go_in_chronologically() {
    // Oldest first: t1 would fit alone, but t2 does not fit any more.
    let history = vec![
        costed_turn("t1", 100),
        costed_turn("t2", 700),
        costed_turn("t3", 200),
        costed_turn("t4", 300),
    ];
    let generator = Arc::new(ScriptedGenerator::new().counting(costs_only));
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
    let rewrites = generator.rewrite_requests();
    assert_eq!(rewrites.len(), 1);
    let contents: Vec<_> = rewrites[0]
        .messages
        .iter()
        .map(|m| (m.role, m.content.as_str()))
        .collect();
    assert_eq!(
        contents,
        [
            (Role::System, REWRITE_INSTRUCTION),
            (Role::User, "Frage t3 cost:200"),
            (Role::Assistant, "Antwort t3"),
            (Role::User, "Frage t4 cost:300"),
            (Role::Assistant, "Antwort t4"),
            (Role::User, QUESTION),
        ]
    );
    // Counted as question, line break, answer text.
    assert!(
        generator
            .counted()
            .iter()
            .any(|(_, t)| t == "Frage t4 cost:300\nAntwort t4")
    );
}

#[tokio::test]
async fn if_not_even_the_newest_turn_fits_there_is_no_rewriting() {
    let history = vec![costed_turn("t1", 10), costed_turn("t2", 1001)];
    let generator = Arc::new(ScriptedGenerator::new().counting(costs_only));
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
    assert!(generator.rewrite_requests().is_empty());
    assert_eq!(kinds(&events)[..2], ["StartingModel", "Searching"]);
    // Exactly at the limit still fits.
    let history = vec![costed_turn("t1", 1000)];
    let generator = Arc::new(ScriptedGenerator::new().counting(costs_only));
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
    assert_eq!(generator.rewrite_requests().len(), 1);
}

#[tokio::test]
async fn the_search_uses_the_trimmed_result_or_the_question() {
    let history = vec![turn("Erste Frage?", "Antwort.")];
    for (reply, searched) in [
        (
            "  Wie oft wird ein Kühlgerät geprüft?\n",
            "Wie oft wird ein Kühlgerät geprüft?",
        ),
        (" \n\t ", QUESTION),
    ] {
        let index = Arc::new(FixedIndex::new(hits(3)));
        let generator = Arc::new(ScriptedGenerator::new().rewriting_to(reply));
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::clone(&index) as Arc<dyn Index>,
            None,
            Arc::clone(&generator) as Arc<dyn Generator>,
            PipelineConfig::default(),
        );
        ask_valid(&rag, QUESTION, &history, AnswerLevel::Balanced).await;
        assert_eq!(index.requests()[0].text, searched);
        let rewrite = &generator.rewrite_requests()[0];
        assert_eq!(rewrite.level, AnswerLevel::Balanced);
        assert_eq!(rewrite.max_tokens, Some(1024));
        assert_eq!(rewrite.temperature, None);
    }
}

#[tokio::test]
async fn a_failing_rewriting_call_ends_before_the_sources() {
    let generator =
        Arc::new(ScriptedGenerator::new().failing_rewrite(ErrorKind::Generator, "backend crashed"));
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let history = [turn("Erste Frage?", "Antwort.")];
    let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
    assert_eq!(
        kinds(&events),
        ["StartingModel", "Searching", "Sources", "Done"]
    );
    assert!(sources(&events).is_empty());
    let done = answer(&events);
    assert_eq!(done.text, "");
    assert!(matches!(
        done.outcome,
        AnswerOutcome::Failed {
            kind: ErrorKind::Generator,
            ..
        }
    ));
    assert!(generator.answer_requests().is_empty());
}

#[tokio::test]
async fn a_very_long_question_is_not_rewritten() {
    let history = [turn("Erste Frage?", "Erste Antwort.")];
    for (words, rewritten) in [(3500, false), (900, true)] {
        let question = format!("{QUESTION} {}", "Wort ".repeat(words - 6));
        let index = Arc::new(FixedIndex::new(hits(3)));
        let generator = Arc::new(
            ScriptedGenerator::new()
                .with_context(5120)
                .rewriting_to("Umformulierte Frage?"),
        );
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::clone(&index) as Arc<dyn Index>,
            None,
            Arc::clone(&generator) as Arc<dyn Generator>,
            PipelineConfig::default(),
        );
        let events = ask_valid(&rag, &question, &history, AnswerLevel::Fast).await;
        assert_eq!(kinds(&events)[0], "StartingModel");
        assert_eq!(generator.rewrite_requests().len(), usize::from(rewritten));
        let searched = &index.requests()[0].text;
        if rewritten {
            assert_eq!(searched, "Umformulierte Frage?");
        } else {
            assert_eq!(*searched, question);
        }
        assert_eq!(
            generator
                .over_context
                .load(std::sync::atomic::Ordering::SeqCst),
            0,
            "no call exceeds the context"
        );
        assert_eq!(answer(&events).outcome, AnswerOutcome::Complete);
    }
}
