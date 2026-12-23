//! Checks before the stream (I10, I11), the sequence of events (I12 to I16), cancel
//! (I31) and dropping (I32).

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use futures::StreamExt;
use kb_core::mock::{Gate, GatedEmbedder, GatedGenerator, MockEmbedder, MockGenerator, MockStore};
use kb_core::*;

const STALL: Duration = Duration::from_millis(150);

#[tokio::test]
async fn checks_before_the_stream_call_nothing_else_and_take_no_ticket() {
    let generator = Arc::new(
        MockGenerator::new("Antwort [1].")
            .offering(&[AnswerLevel::Fast, AnswerLevel::Balanced])
            .without_model(AnswerLevel::Balanced),
    );
    let embedder = Arc::new(CountingEmbedder::default());
    let index = Arc::new(FixedIndex::new(hits(3)));
    let rag = answerer(
        Arc::clone(&embedder) as Arc<dyn Embedder>,
        Arc::clone(&index) as Arc<dyn Index>,
        None,
        Arc::clone(&generator) as Arc<dyn Generator>,
        PipelineConfig::default(),
    );
    let cases = [
        ("", AnswerLevel::Fast, ErrorKind::InvalidInput),
        (" \n\t", AnswerLevel::Fast, ErrorKind::InvalidInput),
        (QUESTION, AnswerLevel::Thorough, ErrorKind::InvalidInput),
        (QUESTION, AnswerLevel::Balanced, ErrorKind::ModelMissing),
    ];
    for (question, level, kind) in cases {
        let result = rag
            .ask(
                question,
                &[],
                level,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await;
        match result {
            Err(error) => assert_eq!(error.kind(), kind, "{question:?} {level:?}"),
            Ok(_) => panic!("{question:?} {level:?} must fail before the stream"),
        }
    }
    assert_eq!(embedder.calls.load(std::sync::atomic::Ordering::SeqCst), 0);
    assert!(index.requests().is_empty());
    assert!(generator.counted().is_empty());
    assert!(generator.requests().is_empty());
    // No ticket was taken: the next question does not wait.
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    assert_ne!(kinds(&events)[0], "Waiting");

    // Through the facade nothing is stored.
    let store = Arc::new(MockStore::new());
    let kb = KnowledgeBase::new(
        Arc::new(kb_core::mock::MockIngestor::new(
            Arc::new(kb_core::mock::MockParser::new()),
            Arc::new(kb_core::mock::MockChunker::new(
                Arc::new(kb_core::mock::MockTokenCounter),
                400,
            )),
            Arc::new(MockEmbedder::new(64)),
            Arc::new(FixedIndex::new(Vec::new())),
            Arc::clone(&store) as Arc<dyn Store>,
            Arc::new(kb_core::mock::MockFiles::fixtures()),
        )),
        Arc::new(rag),
        Arc::clone(&store) as Arc<dyn Store>,
    );
    let chat = ChatId::new("chat-1");
    for (question, level) in [("", AnswerLevel::Fast), (QUESTION, AnswerLevel::Balanced)] {
        assert!(
            kb.ask(question, Some(&chat), level, CancellationToken::new())
                .await
                .is_err()
        );
    }
    assert!(store.chat(&chat).await.unwrap().is_none());
}

#[tokio::test]
async fn ask_returns_the_stream_at_once() {
    let embed_gate = Gate::new();
    let load_gate = Gate::new();
    let rag = answerer(
        Arc::new(GatedEmbedder::new(
            MockEmbedder::new(64),
            embed_gate.clone(),
        )),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::loading(
            Arc::new(ScriptedGenerator::new()),
            load_gate.clone(),
        )),
        PipelineConfig::default(),
    );
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        let stream = tokio::time::timeout(
            AT_ONCE,
            rag.ask(
                QUESTION,
                &history,
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            ),
        )
        .await
        .expect("ask does not wait")
        .unwrap();
        drop(stream);
    }
    assert!(!embed_gate.is_open() && !load_gate.is_open());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn case_a_shows_searching_then_sources_then_starting_model() {
    let embed_gate = Gate::new();
    let load_gate = Gate::new();
    let rag = answerer(
        Arc::new(GatedEmbedder::new(
            MockEmbedder::new(64),
            embed_gate.clone(),
        )),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::loading(
            Arc::new(ScriptedGenerator::new()),
            load_gate.clone(),
        )),
        PipelineConfig::default(),
    );
    let mut stream = rag
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let mut events = read_while_ready(&mut stream, STALL).await;
    assert_eq!(kinds(&events), ["Searching"]);
    embed_gate.open();
    events.extend(read_while_ready(&mut stream, STALL).await);
    assert_eq!(kinds(&events), ["Searching", "Sources", "StartingModel"]);
    load_gate.open();
    events.extend(read_while_ready(&mut stream, STALL).await);
    assert_valid(&events, false);
    let k = kinds(&events);
    assert_eq!(
        k.iter().filter(|k| *k == "StartingModel").count(),
        1,
        "the generator's StartingModel is not passed on: {k:?}"
    );
    assert_eq!(answer(&events).outcome, AnswerOutcome::Complete);
}

#[tokio::test]
async fn sources_come_before_the_first_counting_call() {
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        let generator = Arc::new(ScriptedGenerator::new());
        let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
        let mut stream = rag
            .ask(
                QUESTION,
                &history,
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let counts_before = generator.counted().len();
        loop {
            let event = stream.next().await.unwrap().unwrap();
            if matches!(event, AnswerEvent::Sources { .. }) {
                break;
            }
        }
        // In case B the history was counted before; the prompt not yet.
        let after: Vec<_> = generator.counted()[counts_before..].to_vec();
        assert!(
            after.iter().all(|(_, text)| !text.contains("Sources:")),
            "the prompt is counted only after Sources"
        );
        drop(stream);
    }
}

#[tokio::test]
async fn reading_progress_and_writing_pass_through_unchanged() {
    let progress = vec![
        PhaseProgress { done: 1, total: 9 },
        PhaseProgress { done: 4, total: 9 },
        PhaseProgress { done: 9, total: 9 },
    ];
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        let generator = Arc::new(
            ScriptedGenerator::new()
                .reading(Reading::Progress(progress.clone()))
                .reply(&[]),
        );
        let rag = simple(generator, hits(3));
        let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
        let reading: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                AnswerEvent::Status {
                    phase: AnswerPhase::ReadingSources,
                    progress,
                } => Some(progress.unwrap()),
                _ => None,
            })
            .collect();
        // In case B the rewriting call also reads with this progress; it is not passed on.
        assert_eq!(reading, progress);
        assert_eq!(kinds(&events).iter().filter(|k| *k == "Writing").count(), 1);
        let done = answer(&events);
        assert_eq!(done.outcome, AnswerOutcome::Complete);
        assert_eq!(done.text, "");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn case_b_starts_the_model_before_searching() {
    let gate = Gate::new();
    let inner = Arc::new(ScriptedGenerator::new().rewriting_to("Umformulierte Frage?"));
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::loading(
            Arc::clone(&inner) as Arc<dyn Generator>,
            gate.clone(),
        )),
        PipelineConfig::default(),
    );
    let history = [turn("Erste Frage?", "Erste Antwort.")];
    let mut stream = rag
        .ask(
            QUESTION,
            &history,
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let mut events = read_while_ready(&mut stream, STALL).await;
    assert_eq!(kinds(&events), ["StartingModel"]);
    gate.open();
    events.extend(read_while_ready(&mut stream, STALL).await);
    assert_valid(&events, true);
    let k = kinds(&events);
    assert_eq!(k.iter().filter(|k| *k == "StartingModel").count(), 1);
    assert_eq!(k.iter().filter(|k| *k == "Writing").count(), 1);
    assert_eq!(k.iter().filter(|k| *k == "ReadingSources").count(), 2);
    let deltas: String = events
        .iter()
        .filter_map(|e| match e {
            AnswerEvent::Delta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(deltas, "Antwort [1].", "no text of the rewriting call");
    assert_eq!(inner.rewrite_requests().len(), 1);
}

#[tokio::test]
async fn the_case_follows_from_the_history_alone() {
    // The newest turn does not fit rewrite_history_tokens: no rewriting, still case B.
    let generator = Arc::new(ScriptedGenerator::new());
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let long = "Wort ".repeat(1200);
    let history = [turn("Erste Frage?", &long)];
    let events = ask_valid(&rag, QUESTION, &history, AnswerLevel::Fast).await;
    assert_eq!(kinds(&events)[0], "StartingModel");
    assert!(generator.rewrite_requests().is_empty());
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Fast).await;
    assert_eq!(kinds(&events)[0], "Searching");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_second_answer_waits_until_the_first_is_done() {
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::loading(
            Arc::new(ScriptedGenerator::new()),
            gate.clone(),
        )),
        PipelineConfig::default(),
    );
    let ask = |history: Vec<ChatTurn>| {
        let rag = rag.clone();
        async move {
            rag.ask(
                QUESTION,
                &history,
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .unwrap()
        }
    };
    let mut first = ask(vec![]).await;
    let mut second = ask(vec![turn("Erste Frage?", "Antwort.")]).await;
    let mut first_events = read_while_ready(&mut first, STALL).await;
    let mut second_events = read_while_ready(&mut second, STALL).await;
    assert_eq!(kinds(&second_events), ["Waiting"]);
    gate.open();
    // The second stays in Waiting until the first delivered Done.
    first_events.extend(
        read_until(&mut first, STALL, |e| {
            kinds(e).last().is_some_and(|k| k == "Writing")
        })
        .await,
    );
    second_events.extend(read_while_ready(&mut second, STALL).await);
    assert_eq!(kinds(&second_events), ["Waiting"]);
    first_events.extend(read_while_ready(&mut first, STALL).await);
    second_events.extend(read_while_ready(&mut second, STALL).await);
    assert_valid(&first_events, false);
    assert_valid(&second_events, true);
    assert!(!kinds(&first_events).contains(&"Waiting".to_owned()));
    assert_eq!(kinds(&second_events)[1], "StartingModel");
}

#[tokio::test]
async fn every_call_uses_the_level_of_the_question() {
    let generator = Arc::new(MockGenerator::new("Antwort [1]."));
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let history = [turn("Erste Frage?", "Antwort.")];
    for level in [AnswerLevel::Balanced, AnswerLevel::Thorough] {
        let before = (generator.counted().len(), generator.requests().len());
        let events = ask_valid(&rag, QUESTION, &history, level).await;
        assert_eq!(answer(&events).level, level);
        let counted = generator.counted()[before.0..].to_vec();
        let requests = generator.requests()[before.1..].to_vec();
        assert!(!counted.is_empty());
        assert_eq!(requests.len(), 2, "rewriting and answer call");
        assert!(counted.iter().all(|l| *l == level));
        for request in requests {
            assert_eq!(request.level, level);
            assert_eq!(request.max_tokens, Some(1024));
            assert_eq!(request.temperature, None);
        }
    }
    // no_sources, failed and cancelled answers carry the level as well.
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, Vec::new());
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Balanced).await;
    assert!(answer(&events).no_sources);
    assert_eq!(answer(&events).level, AnswerLevel::Balanced);
    let rag = simple(
        Arc::new(MockGenerator::failing_after("eins zwei drei vier", 3)),
        hits(3),
    );
    let events = ask_valid(&rag, QUESTION, &[], AnswerLevel::Thorough).await;
    assert!(matches!(
        answer(&events).outcome,
        AnswerOutcome::Failed { .. }
    ));
    assert_eq!(answer(&events).level, AnswerLevel::Thorough);
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let cancel = CancellationToken::new();
    cancel.cancel();
    let stream = rag
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Balanced,
            UiLanguage::German,
            cancel,
        )
        .await
        .unwrap();
    let events = collect(stream).await;
    assert_valid(&events, false);
    assert_eq!(answer(&events).outcome, AnswerOutcome::Cancelled);
    assert_eq!(answer(&events).level, AnswerLevel::Balanced);
}

// ---------------------------------------------------------------------------------------
// Cancel (I31)

/// Asks, reads until `ready` holds, cancels and checks the rest: valid, `Cancelled`, at
/// once, and the tail as given.
async fn cancel_when(
    rag: &kb_rag::RagAnswerer,
    history: &[ChatTurn],
    ready: impl Fn(&[AnswerEvent]) -> bool,
    tail: &[&str],
    what: &str,
) -> Vec<AnswerEvent> {
    let cancel = CancellationToken::new();
    let mut stream = rag
        .ask(
            QUESTION,
            history,
            AnswerLevel::Fast,
            UiLanguage::German,
            cancel.clone(),
        )
        .await
        .unwrap();
    let mut events = read_until(&mut stream, STALL, &ready).await;
    assert!(ready(&events), "{what}: not reached: {:?}", kinds(&events));
    // Nothing more comes while the component waits.
    events.extend(read_while_ready(&mut stream, Duration::from_millis(50)).await);
    let (rest, elapsed) = cancel_and_finish(&mut stream, &cancel).await;
    assert_eq!(kinds(&rest), tail, "{what}");
    assert_at_once(elapsed, what);
    events.extend(rest);
    assert_valid(&events, !history.is_empty());
    assert_eq!(answer(&events).outcome, AnswerOutcome::Cancelled, "{what}");
    events
}

fn last_is(kind: &'static str) -> impl Fn(&[AnswerEvent]) -> bool {
    move |e| kinds(e).last().is_some_and(|k| k == kind)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_ends_every_phase_at_once() {
    let history = vec![turn("Erste Frage?", "Antwort.")];

    // In the search (embedder waits).
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(GatedEmbedder::new(MockEmbedder::new(64), gate.clone())),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(ScriptedGenerator::new()),
        PipelineConfig::default(),
    );
    cancel_when(
        &rag,
        &[],
        last_is("Searching"),
        &["Sources", "Done"],
        "A, search",
    )
    .await;
    cancel_when(
        &rag,
        &history,
        last_is("Searching"),
        &["Sources", "Done"],
        "B, search",
    )
    .await;

    // Counting in StartingModel (model loads): case A after Sources, case B before.
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::loading(
            Arc::new(ScriptedGenerator::new()),
            gate.clone(),
        )),
        PipelineConfig::default(),
    );
    let events = cancel_when(
        &rag,
        &[],
        last_is("StartingModel"),
        &["Done"],
        "A, counting",
    )
    .await;
    assert_eq!(answer(&events).text, "");
    cancel_when(
        &rag,
        &history,
        last_is("StartingModel"),
        &["Sources", "Done"],
        "B, counting the history",
    )
    .await;

    // Rewriting (the rewriting stream stalls and ignores the token).
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::stalling(
            Arc::new(ScriptedGenerator::new()),
            gate.clone(),
        )),
        PipelineConfig::default(),
    );
    cancel_when(
        &rag,
        &history,
        last_is("Searching"),
        &["Sources", "Done"],
        "B, rewriting",
    )
    .await;

    // Case B after Sources while the prompt is counted: Searching is still the last status.
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(ScriptedGenerator::new().gating_counts("Sources:", gate.clone())),
        PipelineConfig::default(),
    );
    let events = cancel_when(
        &rag,
        &history,
        last_is("Sources"),
        &["Done"],
        "B, counting the prompt",
    )
    .await;
    assert_eq!(last_phase(&events), Some(AnswerPhase::Searching));
    assert_eq!(answer(&events).text, "");

    // ReadingSources, with a backend that ignores the token: the gated generator in
    // case A, in case B one that hangs after its first ReadingSources items (the gated
    // one would stall the rewriting call already).
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::stalling(
            Arc::new(ScriptedGenerator::new()),
            gate.clone(),
        )),
        PipelineConfig::default(),
    );
    cancel_when(
        &rag,
        &[],
        last_is("ReadingSources"),
        &["Done"],
        "A, ReadingSources",
    )
    .await;
    let rag = simple(Arc::new(ScriptedGenerator::new().hanging_after(3)), hits(3));
    cancel_when(
        &rag,
        &history,
        last_is("ReadingSources"),
        &["Done"],
        "B, ReadingSources",
    )
    .await;

    // Writing, after a delta, with a backend that ignores the token; a cut marker goes.
    let generator = Arc::new(
        ScriptedGenerator::new()
            .reply(&["Antwort ", "[1] und ", "[2"])
            .hanging_after(7),
    );
    let rag = simple(generator, hits(3));
    let events = cancel_when(
        &rag,
        &[],
        |e| kinds(e).iter().filter(|k| *k == "Delta").count() == 3,
        &["Done"],
        "Writing",
    )
    .await;
    assert_eq!(answer(&events).text, "Antwort [1] und ");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_cancel_while_waiting_leaves_the_queue_at_once() {
    let gate = Gate::new();
    let rag = answerer(
        Arc::new(MockEmbedder::new(64)),
        Arc::new(FixedIndex::new(hits(3))),
        None,
        Arc::new(GatedGenerator::loading(
            Arc::new(ScriptedGenerator::new()),
            gate.clone(),
        )),
        PipelineConfig::default(),
    );
    let mut first = rag
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let _ = read_while_ready(&mut first, STALL).await;
    let events = cancel_when(
        &rag,
        &[],
        last_is("Waiting"),
        &["Sources", "Done"],
        "Waiting",
    )
    .await;
    assert_eq!(answer(&events).text, "");
    gate.open();
    let rest = collect(first).await;
    assert_eq!(answer(&rest).outcome, AnswerOutcome::Complete);
}

#[tokio::test]
async fn a_token_cancelled_before_ask_ends_with_empty_sources() {
    for history in [vec![], vec![turn("Erste Frage?", "Antwort.")]] {
        let generator = Arc::new(ScriptedGenerator::new());
        let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
        let cancel = CancellationToken::new();
        cancel.cancel();
        let stream = rag
            .ask(
                QUESTION,
                &history,
                AnswerLevel::Fast,
                UiLanguage::German,
                cancel,
            )
            .await
            .unwrap();
        let events = collect(stream).await;
        assert_valid(&events, !history.is_empty());
        assert!(sources(&events).is_empty());
        assert_eq!(answer(&events).outcome, AnswerOutcome::Cancelled);
        assert!(generator.requests().is_empty());
    }
}

// ---------------------------------------------------------------------------------------
// Dropping (I32)

fn alive_tasks() -> usize {
    tokio::runtime::Handle::current()
        .metrics()
        .num_alive_tasks()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dropping_a_running_answer_starts_the_next_and_drops_the_generation() {
    let generator = Arc::new(ScriptedGenerator::new().hanging_after(3));
    let index = Arc::new(FixedIndex::new(hits(3)));
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::new(64));
    let strong = (
        Arc::strong_count(&generator),
        Arc::strong_count(&index),
        Arc::strong_count(&embedder),
    );
    let tasks = alive_tasks();
    {
        let rag = answerer(
            Arc::clone(&embedder),
            Arc::clone(&index) as Arc<dyn Index>,
            None,
            Arc::clone(&generator) as Arc<dyn Generator>,
            PipelineConfig::default(),
        );
        let ask = || {
            rag.ask(
                QUESTION,
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
        };
        let mut running = ask().await.unwrap();
        let mut waiting = ask().await.unwrap();
        let mut last = ask().await.unwrap();
        let events = read_until(&mut running, STALL, last_is("ReadingSources")).await;
        assert_eq!(last_phase(&events), Some(AnswerPhase::ReadingSources));
        assert_eq!(generator.in_flight(), 1, "the generation stream is alive");
        assert_eq!(
            kinds(&read_while_ready(&mut waiting, STALL).await),
            ["Waiting"]
        );
        assert_eq!(
            kinds(&read_while_ready(&mut last, STALL).await),
            ["Waiting"]
        );
        drop(running);
        assert_eq!(generator.in_flight(), 0, "the generation stream is dropped");
        // The next waiting one starts at once.
        let next = read_until(&mut waiting, STALL, last_is("ReadingSources")).await;
        assert_eq!(kinds(&next)[..2], ["Searching", "Sources"]);
        // Dropping a waiting one starts nothing and keeps the order.
        let mut fourth = ask().await.unwrap();
        drop(last);
        assert_eq!(
            kinds(&read_while_ready(&mut fourth, STALL).await),
            ["Waiting"]
        );
        drop(waiting);
        let started = read_until(&mut fourth, STALL, last_is("ReadingSources")).await;
        assert_eq!(kinds(&started)[0], "Searching");
        drop(fourth);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        (
            Arc::strong_count(&generator),
            Arc::strong_count(&index),
            Arc::strong_count(&embedder)
        ),
        strong
    );
    assert_eq!(alive_tasks(), tasks);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stream_never_read_holds_its_place_until_dropped() {
    let generator = Arc::new(ScriptedGenerator::new());
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let ask = || {
        rag.ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
    };
    let unread = ask().await.unwrap();
    let mut second = ask().await.unwrap();
    assert_eq!(
        kinds(&read_while_ready(&mut second, STALL).await),
        ["Waiting"]
    );
    drop(unread);
    let rest = collect(second).await;
    assert_eq!(answer(&rest).outcome, AnswerOutcome::Complete);
}
