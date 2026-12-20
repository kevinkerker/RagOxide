//! The same flows with `MockAnswerer` and with `RagAnswerer` over the same mock
//! components and the echo generator (I42).

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use kb_core::mock::{Gate, GatedEmbedder, MockAnswerer, MockEmbedder, MockGenerator, MockReranker};
use kb_core::*;

/// Components of one run: the index over the test data, the reranker, a generator.
async fn pair(
    generator: impl Fn() -> Arc<dyn Generator>,
    reranker: Option<Arc<dyn Reranker>>,
    embedder: Option<Arc<dyn Embedder>>,
    config: PipelineConfig,
) -> (Arc<dyn Answerer>, Arc<dyn Answerer>) {
    let (mock_embedder, index) = mock_index().await;
    let embedder = embedder.unwrap_or(mock_embedder);
    let mock = MockAnswerer::new(
        Arc::clone(&embedder),
        Arc::clone(&index) as Arc<dyn Index>,
        reranker.clone(),
        generator(),
        config.clone(),
    );
    let rag = answerer(embedder, index, reranker, generator(), config);
    (Arc::new(mock), Arc::new(rag))
}

fn echo() -> Arc<dyn Generator> {
    Arc::new(ScriptedGenerator::new().reply(&["Prüfung ", "jährlich ", "[1] ", "und [2]."]))
}

fn reranker() -> Option<Arc<dyn Reranker>> {
    Some(Arc::new(MockReranker))
}

async fn run(answerer: &dyn Answerer, question: &str, history: &[ChatTurn]) -> Vec<AnswerEvent> {
    ask_valid(answerer, question, history, AnswerLevel::Fast).await
}

fn deltas(events: &[AnswerEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            AnswerEvent::Delta { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn history() -> Vec<ChatTurn> {
    vec![turn("Was regelt die Prüfordnung?", "Die Prüffristen [1].")]
}

#[tokio::test]
async fn flows_1_to_3_answers_and_no_sources() {
    let (mock, rag) = pair(echo, reranker(), None, PipelineConfig::default()).await;
    // 1. Case A with sources.
    let (m, r) = (
        run(&*mock, QUESTION, &[]).await,
        run(&*rag, QUESTION, &[]).await,
    );
    assert!(!sources(&r).is_empty());
    assert!(!answer(&r).citations.is_empty());
    assert_eq!(kinds(&m), kinds(&r));
    assert_eq!(sources(&m), sources(&r));
    assert_eq!(deltas(&m), deltas(&r));
    assert_eq!(answer(&m), answer(&r));
    // 2. Case B.
    let h = history();
    let (m, r) = (
        run(&*mock, QUESTION, &h).await,
        run(&*rag, QUESTION, &h).await,
    );
    assert_eq!(kinds(&m), kinds(&r));
    assert_eq!(sources(&m), sources(&r));
    assert_eq!(answer(&m), answer(&r));
    // 3. No source, case A and B.
    for h in [vec![], history()] {
        let question = "Xylophon Zebra Quasar?";
        let (m, r) = (
            run(&*mock, question, &h).await,
            run(&*rag, question, &h).await,
        );
        assert!(answer(&r).no_sources);
        assert_eq!(kinds(&m), kinds(&r));
        assert_eq!(sources(&m), sources(&r));
        assert_eq!(answer(&m), answer(&r));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn flow_4_cancel_in_the_search() {
    let gate = Gate::new();
    let embedder: Arc<dyn Embedder> =
        Arc::new(GatedEmbedder::new(MockEmbedder::new(1024), gate.clone()));
    let (mock, rag) = pair(echo, reranker(), Some(embedder), PipelineConfig::default()).await;
    let mut results = Vec::new();
    for a in [&mock, &rag] {
        let cancel = CancellationToken::new();
        let mut stream = a
            .ask(
                QUESTION,
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                cancel.clone(),
            )
            .await
            .unwrap();
        let mut events = read_while_ready(&mut stream, Duration::from_millis(100)).await;
        let (rest, _) = cancel_and_finish(&mut stream, &cancel).await;
        events.extend(rest);
        assert_valid(&events, false);
        results.push(events);
    }
    let (m, r) = (&results[0], &results[1]);
    assert_eq!(kinds(m), kinds(r));
    assert_eq!(sources(m), sources(r));
    assert_eq!(answer(m).outcome, answer(r).outcome);
    assert_eq!(answer(m).outcome, AnswerOutcome::Cancelled);
    assert_eq!(answer(m).text, answer(r).text);
}

#[tokio::test]
async fn flow_5_crash_after_three_words() {
    let crash = || -> Arc<dyn Generator> {
        Arc::new(MockGenerator::failing_after(
            "Prüfung jährlich [1] und [2].",
            3,
        ))
    };
    let (mock, rag) = pair(crash, reranker(), None, PipelineConfig::default()).await;
    let (m, r) = (
        run(&*mock, QUESTION, &[]).await,
        run(&*rag, QUESTION, &[]).await,
    );
    assert_eq!(kinds(&m), kinds(&r));
    assert_eq!(sources(&m), sources(&r));
    let (am, ar) = (answer(&m), answer(&r));
    assert_eq!(am.text, ar.text);
    assert_eq!(am.citations, ar.citations);
    let kind = |a: &Answer| match &a.outcome {
        AnswerOutcome::Failed { kind, .. } => Some(*kind),
        _ => None,
    };
    assert_eq!(kind(am), kind(ar));
    assert!(kind(ar).is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn flow_6_two_questions_in_the_queue() {
    let (mock, rag) = pair(echo, reranker(), None, PipelineConfig::default()).await;
    let mut results = Vec::new();
    for a in [&mock, &rag] {
        let first = a
            .ask(
                QUESTION,
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let h = history();
        let second = a
            .ask(
                QUESTION,
                &h,
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .unwrap();
        let order = Arc::new(std::sync::Mutex::new(Vec::new()));
        let read = |stream: AnswerStream, name: &'static str| {
            let order = Arc::clone(&order);
            async move {
                let events = collect(stream).await;
                order.lock().unwrap().push(name);
                events
            }
        };
        // Read the second first: it waits for the first.
        let (second_events, first_events) =
            futures::join!(read(second, "second"), read(first, "first"));
        assert_valid(&first_events, false);
        assert_valid(&second_events, true);
        let order = order.lock().unwrap().clone();
        results.push((kinds(&first_events), kinds(&second_events), order));
    }
    assert_eq!(results[0], results[1]);
    assert_eq!(results[1].2, ["first", "second"]);
    assert_eq!(results[1].1[0], "Waiting");
}

#[tokio::test]
async fn flow_7_budget_with_a_dropped_source() {
    // Sixteen tokens per word: not every source fits.
    let heavy = || -> Arc<dyn Generator> {
        Arc::new(
            ScriptedGenerator::new()
                .counting(|t| t.split_whitespace().count() * 16)
                .reply(&["Antwort [1]."]),
        )
    };
    let generator =
        Arc::new(ScriptedGenerator::new().counting(|t| t.split_whitespace().count() * 16));
    let (mock, rag) = pair(heavy, reranker(), None, PipelineConfig::default()).await;
    let (m, r) = (
        run(&*mock, QUESTION, &[]).await,
        run(&*rag, QUESTION, &[]).await,
    );
    assert_eq!(kinds(&m), kinds(&r));
    assert_eq!(sources(&m), sources(&r));
    // The package's prompt holds fewer sources than `Sources`.
    let (_, index) = mock_index().await;
    let probe = answerer(
        Arc::new(MockEmbedder::new(1024)),
        index,
        reranker(),
        Arc::clone(&generator) as Arc<dyn Generator>,
        PipelineConfig::default(),
    );
    let events = run(&probe, QUESTION, &[]).await;
    let user = &generator.answer_requests()[0].messages[1].content;
    let in_prompt = user.matches(" | ").count();
    assert!(
        in_prompt < sources(&events).len(),
        "{in_prompt} of {}",
        sources(&events).len()
    );
}

#[tokio::test]
async fn flow_8_level_without_model() {
    let missing = || -> Arc<dyn Generator> {
        Arc::new(MockGenerator::new("x").without_model(AnswerLevel::Balanced))
    };
    let (mock, rag) = pair(missing, reranker(), None, PipelineConfig::default()).await;
    let kind = |a: &Arc<dyn Answerer>| {
        let a = Arc::clone(a);
        async move {
            match a
                .ask(
                    QUESTION,
                    &[],
                    AnswerLevel::Balanced,
                    UiLanguage::German,
                    CancellationToken::new(),
                )
                .await
            {
                Err(error) => error.kind(),
                Ok(_) => panic!("must fail"),
            }
        }
    };
    assert_eq!(kind(&mock).await, kind(&rag).await);
    assert_eq!(kind(&rag).await, ErrorKind::ModelMissing);
}

#[tokio::test]
async fn flow_9_fallback_without_reranker() {
    let failing: Option<Arc<dyn Reranker>> = Some(Arc::new(TestReranker::Fails(
        ErrorKind::Model,
        "session failed".into(),
    )));
    let (mock, rag) = pair(echo, failing, None, PipelineConfig::default()).await;
    let (m, r) = (
        run(&*mock, QUESTION, &[]).await,
        run(&*rag, QUESTION, &[]).await,
    );
    assert_eq!(kinds(&m), kinds(&r));
    assert_eq!(sources(&m), sources(&r));
    assert!(sources(&r).iter().all(|h| h.rerank_score.is_none()));
    assert!(!sources(&r).is_empty());
    assert_eq!(answer(&m).outcome, answer(&r).outcome);
}
