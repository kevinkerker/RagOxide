//! Failures (I37 to I40) and storing the turn through the facade (I41).

mod common;

use std::sync::Arc;

use common::*;
use kb_core::mock::{Gate, GatedEmbedder, MockEmbedder, MockGenerator, fixtures};
use kb_core::*;

fn failed_kind(answer: &Answer) -> Option<ErrorKind> {
    match &answer.outcome {
        AnswerOutcome::Failed { kind, .. } => Some(*kind),
        _ => None,
    }
}

#[tokio::test]
async fn retrieval_failures_end_with_empty_sources() {
    let history = vec![turn("Erste Frage?", "Antwort.")];
    for h in [vec![], history.clone()] {
        for kind in [ErrorKind::Model, ErrorKind::EmbeddingMismatch] {
            let rag = answerer(
                Arc::new(FailingEmbedder(kind, "embedder failed".into())),
                Arc::new(FixedIndex::new(hits(3))),
                None,
                Arc::new(ScriptedGenerator::new()),
                PipelineConfig::default(),
            );
            let events = ask_valid(&rag, QUESTION, &h, AnswerLevel::Fast).await;
            assert!(sources(&events).is_empty());
            assert_eq!(failed_kind(answer(&events)), Some(kind));
            assert_eq!(answer(&events).text, "");
        }
        for kind in [
            ErrorKind::Index,
            ErrorKind::EmbeddingMismatch,
            ErrorKind::Io,
        ] {
            let rag = answerer(
                Arc::new(MockEmbedder::new(64)),
                Arc::new(OddIndex::Fails(kind, "index failed".into())),
                Some(Arc::new(TestReranker::ByText)),
                Arc::new(ScriptedGenerator::new()),
                PipelineConfig::default(),
            );
            let events = ask_valid(&rag, QUESTION, &h, AnswerLevel::Fast).await;
            let expected: &[&str] = if h.is_empty() {
                &["Searching", "Sources", "Done"]
            } else {
                &["StartingModel", "Searching", "Sources", "Done"]
            };
            assert_eq!(kinds(&events), expected);
            assert_eq!(failed_kind(answer(&events)), Some(kind));
        }
    }
    // Case B: counting the history fails, before Searching.
    for kind in [ErrorKind::Generator, ErrorKind::ModelMissing] {
        let rag = simple(
            Arc::new(ScriptedGenerator::new().failing_count(kind, "backend failed", 0)),
            hits(3),
        );
        let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
        assert_eq!(kinds(&events), ["StartingModel", "Sources", "Done"]);
        assert_eq!(failed_kind(answer(&events)), Some(kind));
    }
}

#[tokio::test]
async fn a_failed_search_is_stored_as_a_turn_without_text() {
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(OddIndex::Fails(ErrorKind::Index, "index failed".into())),
        None,
        Arc::new(ScriptedGenerator::new()),
        PipelineConfig::default(),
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
    let saved = store.chat(&chat).await.unwrap().unwrap();
    assert_eq!(saved.turns.len(), 1);
    assert_eq!(saved.turns[0].answer, *answer(&events));
    assert_eq!(saved.turns[0].answer.text, "");
    assert_eq!(failed_kind(&saved.turns[0].answer), Some(ErrorKind::Index));
}

#[tokio::test]
async fn generation_failures_keep_the_text_written_so_far() {
    // Counting the prompt fails.
    let rag = simple(
        Arc::new(ScriptedGenerator::new().failing_count(ErrorKind::Generator, "count failed", 0)),
        hits(3),
    );
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    assert_eq!(
        kinds(&events),
        ["Searching", "Sources", "StartingModel", "Done"]
    );
    assert_eq!(failed_kind(answer(&events)), Some(ErrorKind::Generator));
    // The answer call cannot start (model file gone after check_level).
    let rag = simple(
        Arc::new(ScriptedGenerator::new().failing_start(ErrorKind::ModelMissing, "Fast")),
        hits(3),
    );
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    assert_eq!(
        kinds(&events),
        ["Searching", "Sources", "StartingModel", "Done"]
    );
    assert_eq!(failed_kind(answer(&events)), Some(ErrorKind::ModelMissing));
    // The stream crashes after three words.
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        // The mock generator would fail the rewriting call of case B as well.
        let generator: Arc<dyn Generator> = if history.is_empty() {
            Arc::new(MockGenerator::failing_after(
                "Eins [1] zwei [2 drei vier",
                3,
            ))
        } else {
            Arc::new(
                ScriptedGenerator::new()
                    .reply(&["Eins ", "[1] ", "zwei ", "[2 "])
                    .failing_stream(ErrorKind::Generator, "backend crashed"),
            )
        };
        let rag = simple(generator, hits(3));
        let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
        let k = kinds(&events);
        assert_eq!(k[k.len() - 2..], ["Delta", "Done"]);
        let done = answer(&events);
        assert_eq!(failed_kind(done), Some(ErrorKind::Generator));
        assert_eq!(done.text, "Eins [1] zwei ");
        assert_eq!(done.citations.len(), 1);
    }
}

#[tokio::test]
async fn a_prompt_over_the_context_ends_with_invalid_input() {
    let full: Vec<SearchHit> = (0..8)
        .map(|i| hit(i, &"Prüffrist ".repeat(400), Some(0.9)))
        .collect();
    let generator = Arc::new(ScriptedGenerator::new().with_context(2048));
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, full);
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    let k = kinds(&events);
    assert_eq!(k[k.len() - 2..], ["ReadingSources", "Done"]);
    assert_eq!(failed_kind(answer(&events)), Some(ErrorKind::InvalidInput));
    assert_eq!(answer(&events).text, "");
}

const SECRET: &str = "GEHEIM-4711-ZEICHENFOLGE";

/// Every failure of I09 and I37 to I39 and the cancel, with components whose messages do
/// not contain the secret, while question, history and chunks do.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn messages_carry_no_content() {
    let question = format!("{QUESTION} {SECRET}");
    let history = vec![turn(
        &format!("Frage {SECRET}"),
        &format!("Antwort {SECRET}"),
    )];
    let secret_hits: Vec<SearchHit> = (0..3)
        .map(|i| hit(i, &format!("score:0.9 Quelle {SECRET}"), Some(0.9)))
        .collect();
    let mut messages = Vec::new();

    // search (I09).
    for reranker in [TestReranker::WrongCount, TestReranker::Score(f32::NAN)] {
        let rag = answerer(
            Arc::new(MockEmbedder::new(64)),
            Arc::new(FixedIndex::new(secret_hits.clone())),
            Some(Arc::new(reranker)),
            Arc::new(ScriptedGenerator::new()),
            PipelineConfig::default(),
        );
        let error = rag
            .search(&SearchRequest::new(&question, 3), CancellationToken::new())
            .await
            .unwrap_err();
        messages.push(error.to_string());
    }

    let mut answers = Vec::new();
    for h in [vec![], history.clone()] {
        let setups: Vec<kb_rag::RagAnswerer> = vec![
            answerer(
                Arc::new(FailingEmbedder(ErrorKind::Model, "embedder failed".into())),
                Arc::new(FixedIndex::new(secret_hits.clone())),
                None,
                Arc::new(ScriptedGenerator::new()),
                PipelineConfig::default(),
            ),
            answerer(
                Arc::new(MockEmbedder::new(64)),
                Arc::new(OddIndex::Fails(ErrorKind::Index, "index failed".into())),
                None,
                Arc::new(ScriptedGenerator::new()),
                PipelineConfig::default(),
            ),
            simple(
                Arc::new(ScriptedGenerator::new().failing_count(ErrorKind::Generator, "x", 0)),
                secret_hits.clone(),
            ),
            simple(
                Arc::new(ScriptedGenerator::new().failing_count(ErrorKind::Generator, "x", 2)),
                secret_hits.clone(),
            ),
            simple(
                Arc::new(ScriptedGenerator::new().failing_start(ErrorKind::ModelMissing, "x")),
                secret_hits.clone(),
            ),
            simple(
                Arc::new(ScriptedGenerator::new().failing_stream(ErrorKind::Generator, "x")),
                secret_hits.clone(),
            ),
            simple(
                Arc::new(ScriptedGenerator::new().failing_rewrite(ErrorKind::Generator, "x")),
                secret_hits.clone(),
            ),
            simple(
                Arc::new(ScriptedGenerator::new().with_context(10)),
                secret_hits.clone(),
            ),
        ];
        for rag in setups {
            let stream = rag
                .ask(
                    &question,
                    &h,
                    AnswerLevel::Fast,
                    UiLanguage::German,
                    CancellationToken::new(),
                )
                .await
                .unwrap();
            answers.push(answer(&collect(stream).await).clone());
        }
        // The cancel.
        let gate = Gate::new();
        let rag = answerer(
            Arc::new(GatedEmbedder::new(MockEmbedder::new(64), gate)),
            Arc::new(FixedIndex::new(secret_hits.clone())),
            None,
            Arc::new(ScriptedGenerator::new()),
            PipelineConfig::default(),
        );
        let cancel = CancellationToken::new();
        let mut stream = rag
            .ask(
                &question,
                &h,
                AnswerLevel::Fast,
                UiLanguage::German,
                cancel.clone(),
            )
            .await
            .unwrap();
        let _ = read_while_ready(&mut stream, std::time::Duration::from_millis(50)).await;
        let (rest, _) = cancel_and_finish(&mut stream, &cancel).await;
        answers.push(answer(&rest).clone());
    }
    for done in &answers {
        if let AnswerOutcome::Failed { message, .. } = &done.outcome {
            messages.push(message.clone());
        }
    }
    assert!(messages.len() >= 15, "{messages:?}");
    for message in &messages {
        assert!(!message.contains(SECRET), "{message}");
    }
}

#[tokio::test]
async fn component_messages_pass_unchanged() {
    let message = format!("index broke near {SECRET}");
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(OddIndex::Fails(ErrorKind::Index, message.clone())),
        None,
        Arc::new(ScriptedGenerator::new()),
        PipelineConfig::default(),
    );
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    match &answer(&events).outcome {
        AnswerOutcome::Failed { message: m, .. } => assert!(m.contains(&message)),
        other => panic!("{other:?}"),
    }
}

// ---------------------------------------------------------------------------------------
// Storing the turn (I41)

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_done_is_stored_as_one_turn() {
    // All fixture chunks as hits, so the citations cover every anchor kind.
    let all: Vec<SearchHit> = fixtures::chunks()
        .into_iter()
        .map(|chunk| SearchHit {
            chunk,
            retrieval_score: 0.5,
            vector_score: Some(0.9),
            rerank_score: None,
        })
        .collect();
    let reply: String = (1..=all.len()).map(|n| format!("Satz [{n}]. ")).collect();
    let config = PipelineConfig {
        max_sources: u32::try_from(all.len()).unwrap(),
        ..PipelineConfig::default()
    };
    let generator = Arc::new(ScriptedGenerator::new().reply(&[&reply]));
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(all.clone())),
        None,
        Arc::clone(&generator) as Arc<dyn Generator>,
        config,
    );
    let (kb, store) = facade(Arc::new(rag));
    let chat = ChatId::new("chat-1");
    let ask = |question: &str, chat: Option<&ChatId>| {
        let kb = &kb;
        let question = question.to_owned();
        let chat = chat.cloned();
        async move {
            let stream = kb
                .ask(
                    &question,
                    chat.as_ref(),
                    AnswerLevel::Fast,
                    CancellationToken::new(),
                )
                .await
                .unwrap();
            collect(stream).await
        }
    };
    // Complete, case A.
    let first = ask(QUESTION, Some(&chat)).await;
    assert_valid(&first, false);
    let done = answer(&first).clone();
    assert_eq!(done.citations.len(), all.len());
    let anchors: std::collections::HashSet<_> = done
        .citations
        .iter()
        .flat_map(|c| c.chunk.provenance.anchors.iter())
        .map(std::mem::discriminant)
        .collect();
    assert_eq!(anchors.len(), 4, "page, slide, sheet and paragraph anchors");
    // Follow-up: case B with the complete turn.
    let second = ask("Und wie oft im Jahr?", Some(&chat)).await;
    assert_valid(&second, true);
    let saved = store.chat(&chat).await.unwrap().unwrap();
    assert_eq!(saved.turns.len(), 2);
    assert_eq!(saved.turns[0].answer, done);
    assert_eq!(saved.turns[1].answer, *answer(&second));
    assert_eq!(saved.turns[0].question, QUESTION);
    // Without chat nothing is stored.
    let before = store.chats().await.unwrap().len();
    let _ = ask(QUESTION, None).await;
    assert_eq!(store.chats().await.unwrap().len(), before);
    // ask_again on the first turn runs as case A.
    let again = collect(
        kb.ask_again(&chat, 0, AnswerLevel::Fast, CancellationToken::new())
            .await
            .unwrap(),
    )
    .await;
    assert_valid(&again, false);
    assert_eq!(kinds(&again)[0], "Searching");
    assert_eq!(store.chat(&chat).await.unwrap().unwrap().turns.len(), 3);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_sources_cancelled_and_failed_turns_are_stored_too() {
    let chat = ChatId::new("chat-2");
    // no_sources.
    let rag = simple(Arc::new(ScriptedGenerator::new()), Vec::new());
    let (kb, store) = facade(Arc::new(rag));
    let events = collect(
        kb.ask(
            QUESTION,
            Some(&chat),
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert!(answer(&events).no_sources);
    // Failed.
    let rag = simple(
        Arc::new(ScriptedGenerator::new().failing_stream(ErrorKind::Generator, "crash")),
        hits(3),
    );
    let (kb_failed, _) = facade(Arc::new(rag));
    let failed = collect(
        kb_failed
            .ask(QUESTION, None, AnswerLevel::Fast, CancellationToken::new())
            .await
            .unwrap(),
    )
    .await;
    assert!(failed_kind(answer(&failed)).is_some());
    // Cancelled, in the same chat as no_sources.
    let cancel = CancellationToken::new();
    cancel.cancel();
    let cancelled = collect(
        kb.ask(QUESTION, Some(&chat), AnswerLevel::Fast, cancel)
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(answer(&cancelled).outcome, AnswerOutcome::Cancelled);
    let saved = store.chat(&chat).await.unwrap().unwrap();
    assert_eq!(saved.turns.len(), 2);
    assert_eq!(saved.turns[0].answer, *answer(&events));
    assert_eq!(saved.turns[1].answer, *answer(&cancelled));
    // A follow-up gets only complete turns: the no_sources turn (complete) makes case B.
    let follow = collect(
        kb.ask(
            "Und dann?",
            Some(&chat),
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap(),
    )
    .await;
    assert_valid(&follow, true);
}
