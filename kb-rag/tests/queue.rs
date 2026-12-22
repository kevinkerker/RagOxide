//! The answer queue (I33 to I36).

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use common::*;
use kb_core::mock::{Gate, GatedGenerator, MockEmbedder};
use kb_core::*;

const STALL: Duration = Duration::from_millis(150);

fn gated() -> (kb_rag::RagAnswerer, Gate) {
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
    (rag, gate)
}

async fn first_kind(stream: &mut AnswerStream) -> Vec<String> {
    kinds(&read_while_ready(stream, STALL).await)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_order_follows_the_execution_of_the_futures() {
    let generator = Arc::new(ScriptedGenerator::new());
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let ask = |question: &'static str| {
        let rag = rag.clone();
        async move {
            rag.ask(
                question,
                &[],
                AnswerLevel::Fast,
                UiLanguage::German,
                CancellationToken::new(),
            )
            .await
            .unwrap()
        }
    };
    // Created first, awaited second: it joins second.
    let first_created = ask("Erste Frage?");
    let second_created = ask("Zweite Frage?");
    let second = second_created.await;
    let mut first = first_created.await;
    // The first created is polled first, yet it waits.
    assert_eq!(first_kind(&mut first).await, ["Waiting"]);
    let second_events = collect(second).await;
    assert_eq!(answer(&second_events).outcome, AnswerOutcome::Complete);
    let rest = collect(first).await;
    assert_eq!(kinds(&rest)[0], "Searching");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_question_does_not_overtake_a_waiting_one() {
    let (rag, gate) = gated();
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
    let _ = read_while_ready(&mut running, STALL).await;
    let mut waiting = ask().await.unwrap();
    assert_eq!(first_kind(&mut waiting).await, ["Waiting"]);
    gate.open();
    let mut newer = ask().await.unwrap();
    // The newer one is polled before the waiting one gets its turn; it still waits.
    assert_eq!(first_kind(&mut newer).await, ["Waiting"]);
    let _ = collect(running).await;
    let waited = read_while_ready(&mut waiting, STALL).await;
    assert_eq!(kinds(&waited).last().unwrap(), "Done");
    assert_eq!(first_kind(&mut newer).await.last().unwrap(), "Done");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn twenty_answers_never_overlap() {
    let generator = Arc::new(ScriptedGenerator::new().yielding());
    let rag = simple(Arc::clone(&generator) as Arc<dyn Generator>, hits(3));
    let mut tasks = Vec::new();
    for i in 0..20 {
        let rag = rag.clone();
        tasks.push(tokio::spawn(async move {
            let history = if i % 2 == 0 {
                vec![]
            } else {
                vec![turn("Erste Frage?", "Antwort.")]
            };
            let stream = rag
                .ask(
                    QUESTION,
                    &history,
                    AnswerLevel::Fast,
                    UiLanguage::German,
                    CancellationToken::new(),
                )
                .await
                .unwrap();
            let events = collect(stream).await;
            assert_valid(&events, !history.is_empty());
            answer(&events).outcome.clone()
        }));
    }
    for task in tasks {
        assert_eq!(task.await.unwrap(), AnswerOutcome::Complete);
    }
    assert_eq!(generator.max_in_flight.load(Ordering::SeqCst), 1);
    assert_eq!(generator.answer_requests().len(), 20);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn app_and_mcp_share_the_queue_through_one_answerer() {
    let (rag, gate) = gated();
    let shared: Arc<dyn Answerer> = Arc::new(rag);
    let (app, _) = facade(Arc::clone(&shared));
    let (mcp, _) = facade(Arc::clone(&shared));
    let chat = ChatId::new("chat-1");
    let mut in_app = app
        .ask(
            QUESTION,
            Some(&chat),
            AnswerLevel::Fast,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let _ = read_while_ready(&mut in_app, STALL).await;
    let mut over_mcp = mcp
        .ask(QUESTION, None, AnswerLevel::Fast, CancellationToken::new())
        .await
        .unwrap();
    assert_eq!(first_kind(&mut over_mcp).await, ["Waiting"]);
    gate.open();
    let _ = collect(in_app).await;
    let rest = collect(over_mcp).await;
    assert_eq!(answer(&rest).outcome, AnswerOutcome::Complete);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_values_have_separate_queues() {
    let (one, gate) = gated();
    let (other, other_gate) = gated();
    let mut first = one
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
    let mut second = other
        .ask(
            QUESTION,
            &[],
            AnswerLevel::Fast,
            UiLanguage::German,
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert_eq!(first_kind(&mut second).await[0], "Searching");
    gate.open();
    other_gate.open();
}
