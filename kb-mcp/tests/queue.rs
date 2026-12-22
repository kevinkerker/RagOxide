//! Shared queue, parallel requests, cancellation, end of the connection, leaks and the
//! limits per connection (J19, J20, J24, J25, J41 in memory, J42).
//!
//! "At once" is measured over an in-memory connection; the gate of the waiting
//! component stays closed while it is measured (F-J13).

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use futures::StreamExt;
use kb_core::mock::{Gate, GatedEmbedder, GatedGenerator, MockEmbedder, MockGenerator};
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerOutcome, AnswerPhase, AnswerStream, CancellationToken, ChatId,
    Generator,
};
use serde_json::{Value, json};

const QUESTION: &str = "Wie oft wird ein Gerät geprüft?";

/// A generator that stalls after the first `ReadingSources` until `gate` opens.
fn stalling(gate: &Gate) -> Arc<dyn Generator> {
    Arc::new(GatedGenerator::stalling(
        Arc::new(MockGenerator::new(REPLY)),
        gate.clone(),
    ))
}

/// Starts a question of the app (with chat) and returns its stream unread.
async fn app_question(kit: &Kit, level: AnswerLevel) -> AnswerStream {
    kit.kb
        .ask(
            QUESTION,
            Some(&ChatId::new("app")),
            level,
            CancellationToken::new(),
        )
        .await
        .unwrap()
}

/// Reads a stream in a task and returns its events at the end.
fn read_all(mut stream: AnswerStream) -> tokio::task::JoinHandle<Vec<AnswerEvent>> {
    tokio::spawn(async move {
        let mut events = Vec::new();
        while let Some(item) = stream.next().await {
            if let Ok(event) = item {
                events.push(event);
            }
        }
        events
    })
}

fn ask_params(token: Option<Value>, level: Option<&str>) -> Value {
    let mut params = json!({"name": "ask", "arguments": {"question": QUESTION}});
    if let Some(level) = level {
        params["arguments"]["level"] = json!(level);
    }
    if let Some(token) = token {
        params["_meta"] = json!({"progressToken": token});
    }
    params
}

#[tokio::test]
async fn j19_app_holds_the_turn_mcp_waits() {
    let gate = Gate::new();
    let generator = Arc::new(MockGenerator::new(REPLY));
    let kit = Options::new()
        .generator(Arc::new(GatedGenerator::stalling(
            generator.clone(),
            gate.clone(),
        )))
        .build()
        .await;
    let app = app_question(&kit, AnswerLevel::Fast).await;
    let app_events = read_all(app);
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let (counted, requests) = (generator.counted().len(), generator.requests().len());
    let (mut client, _task) = connect(&kit.server);
    let token = json!("wait-1");
    let id = client
        .start("tools/call", ask_params(Some(token.clone()), None))
        .await;
    let first = client.next(WAIT).await.unwrap();
    assert_eq!(first["params"]["progressToken"], token);
    assert_eq!(first["params"]["message"], "waiting");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(generator.counted().len(), counted);
    assert_eq!(generator.requests().len(), requests);
    gate.open();
    let answer = client.wait(&id).await;
    assert_eq!(answer["result"]["structuredContent"]["outcome"], "complete");
    let app_events = app_events.await.unwrap();
    assert!(matches!(app_events.last(), Some(AnswerEvent::Done { .. })));
    assert!(generator.counted().len() > counted);
}

#[tokio::test]
async fn j19_mcp_holds_the_turn_app_waits() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let (mut client, _task) = connect(&kit.server);
    let id = client
        .start("tools/call", ask_params(None, Some("thorough")))
        .await;
    kit.answerer.asked(1).await;
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let mut app = app_question(&kit, AnswerLevel::Fast).await;
    let first = app.next().await.unwrap().unwrap();
    assert!(matches!(
        first,
        AnswerEvent::Status {
            phase: AnswerPhase::Waiting,
            ..
        }
    ));
    gate.open();
    client.wait(&id).await;
    while app.next().await.is_some() {}
}

#[tokio::test]
async fn j19_two_connections_share_the_queue() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let (mut one, _t1) = connect(&kit.server);
    let (mut two, _t2) = connect(&kit.server);
    let first = one.start("tools/call", ask_params(None, None)).await;
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let token = json!(7);
    let second = two
        .start("tools/call", ask_params(Some(token.clone()), None))
        .await;
    let progress = two.next(WAIT).await.unwrap();
    assert_eq!(progress["params"]["message"], "waiting");
    gate.open();
    one.wait(&first).await;
    two.wait(&second).await;
}

#[tokio::test]
async fn j20_parallel_requests_and_one_question_per_connection() {
    for (first_level, second_level) in [("fast", "thorough"), ("thorough", "fast")] {
        let gate = Gate::new();
        let kit = Options::new().generator(stalling(&gate)).build().await;
        let (mut client, _task) = connect(&kit.server);
        let first = client
            .start("tools/call", ask_params(None, Some(first_level)))
            .await;
        kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
        for (name, arguments) in [
            ("search", json!({"query": "Prüfplan"})),
            ("list_documents", json!({})),
            ("get_document", json!({"document_id": "doc-notizen"})),
        ] {
            let started = Instant::now();
            let result = checked_tool(&mut client, name, arguments).await;
            assert!(started.elapsed() < Duration::from_secs(1), "{name}");
            assert_eq!(result["isError"], false);
        }
        let started = Instant::now();
        let busy = client
            .request("tools/call", ask_params(None, Some(second_level)))
            .await;
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(error_kind(&busy["result"]), "busy");
        assert_schema("ask", &busy["result"]["structuredContent"]);
        assert_eq!(kit.answerer.asks().len(), 1);
        // After a cancel a new question is accepted.
        client.cancel(&first).await;
        kit.answerer.done(0).await;
        let third = client
            .start("tools/call", ask_params(None, Some(second_level)))
            .await;
        kit.answerer.asked(2).await;
        gate.open();
        let answer = client.wait(&third).await;
        assert_eq!(answer["id"], third);
        assert_eq!(answer["result"]["isError"], false);
        // After a normal end, too.
        let answer = client.request("tools/call", ask_params(None, None)).await;
        assert_eq!(answer["result"]["isError"], false);
    }
}

/// Cancels an `ask` that hangs in `phase` and checks the rules of J24; returns the time
/// from the cancel to `Done`.
async fn cancel_ask_in(kit: &Kit, client: &mut Client, phase: AnswerPhase) -> Duration {
    let n = kit.answerer.asks().len();
    let token = json!(format!("t-{n}"));
    let id = client
        .start("tools/call", ask_params(Some(token.clone()), None))
        .await;
    kit.answerer.asked(n + 1).await;
    kit.answerer.phase(n, phase).await;
    // A question of the app waits behind it.
    let behind = app_question(kit, AnswerLevel::Fast).await;
    let behind_events = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = Arc::clone(&behind_events);
    let behind_task = tokio::spawn(async move {
        let mut stream = behind;
        while let Some(Ok(event)) = stream.next().await {
            lock(&sink).push(event);
        }
    });
    wait_for(|| {
        lock(&behind_events)
            .iter()
            .any(|e| {
                matches!(
                    e,
                    AnswerEvent::Status {
                        phase: AnswerPhase::Waiting,
                        ..
                    }
                )
            })
            .then_some(())
    })
    .await;
    let started = Instant::now();
    client.cancel(&id).await;
    let answer = kit.answerer.done(n).await;
    let took = started.elapsed();
    assert_eq!(answer.outcome, AnswerOutcome::Cancelled, "{phase:?}");
    // The waiting question starts at once.
    wait_for(|| {
        lock(&behind_events)
            .iter()
            .any(|e| {
                matches!(
                    e,
                    AnswerEvent::Status {
                        phase: AnswerPhase::Searching,
                        ..
                    }
                )
            })
            .then_some(())
    })
    .await;
    let started_behind = started.elapsed();
    assert!(client.about(&id, Duration::from_secs(1)).await.is_empty());
    assert!(
        client
            .about(&token, Duration::from_millis(1))
            .await
            .is_empty()
    );
    behind_task.abort();
    let _ = behind_task.await;
    eprintln!("J24 {phase:?}: done after {took:?}, next question started after {started_behind:?}");
    took
}

#[tokio::test]
async fn j24_cancel_in_every_phase() {
    let mut timings = Vec::new();
    // searching
    let gate = Gate::new();
    let kit = Options::new()
        .query_embedder(Arc::new(GatedEmbedder::new(
            MockEmbedder::default(),
            gate.clone(),
        )))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    timings.push(cancel_ask_in(&kit, &mut client, AnswerPhase::Searching).await);
    assert!(!gate.is_open());
    // starting_model
    let gate = Gate::new();
    let kit = Options::new()
        .generator(Arc::new(GatedGenerator::loading(
            Arc::new(MockGenerator::new(REPLY)),
            gate.clone(),
        )))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    timings.push(cancel_ask_in(&kit, &mut client, AnswerPhase::StartingModel).await);
    assert!(!gate.is_open());
    // reading_sources
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let (mut client, _task) = connect(&kit.server);
    timings.push(cancel_ask_in(&kit, &mut client, AnswerPhase::ReadingSources).await);
    assert!(!gate.is_open());
    // writing
    let gate = Gate::new();
    let kit = Options::new()
        .generator(Arc::new(WritingGenerator { gate: gate.clone() }))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    timings.push(cancel_ask_in(&kit, &mut client, AnswerPhase::Writing).await);
    assert!(!gate.is_open());
    for took in timings {
        assert!(took < Duration::from_secs(1), "cancel took {took:?}");
    }
}

#[tokio::test]
async fn j24_cancel_while_waiting_reading_settings_and_before_the_call() {
    // waiting: the app holds the turn.
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let app = app_question(&kit, AnswerLevel::Fast).await;
    let app_task = read_all(app);
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let (mut client, _task) = connect(&kit.server);
    let token = json!("w");
    let id = client
        .start("tools/call", ask_params(Some(token.clone()), None))
        .await;
    let waiting = client.next(WAIT).await.unwrap();
    assert_eq!(waiting["params"]["message"], "waiting");
    let started = Instant::now();
    client.cancel(&id).await;
    let answer = kit.answerer.done(1).await;
    eprintln!("J24 Waiting: done after {:?}", started.elapsed());
    assert_eq!(answer.outcome, AnswerOutcome::Cancelled);
    assert!(client.about(&id, Duration::from_secs(1)).await.is_empty());
    assert!(
        client
            .about(&token, Duration::from_millis(1))
            .await
            .is_empty()
    );
    gate.open();
    app_task.await.unwrap();

    // While the facade reads the settings.
    let kit = Options::new().build().await;
    let settings_gate = Gate::new();
    kit.store.gate(Reads::Settings, settings_gate.clone());
    let (mut client, _task) = connect(&kit.server);
    let id = client.start("tools/call", ask_params(None, None)).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(kit.answerer.asks().is_empty());
    client.cancel(&id).await;
    assert!(
        client
            .about(&id, Duration::from_millis(300))
            .await
            .is_empty()
    );
    settings_gate.open();
    let answer = kit.answerer.done(0).await;
    assert_eq!(answer.outcome, AnswerOutcome::Cancelled);
    assert!(client.about(&id, Duration::from_secs(1)).await.is_empty());

    // Before the call of `ask`: request and cancel in one write.
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let id = json!("early");
    let request = json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": ask_params(None, None)});
    let cancel =
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}});
    client
        .send_raw(format!("{request}\n{cancel}").as_bytes())
        .await;
    let answer = kit.answerer.done(0).await;
    assert_eq!(answer.outcome, AnswerOutcome::Cancelled);
    assert!(client.about(&id, Duration::from_secs(1)).await.is_empty());
    // The connection takes new questions.
    let answer = client.request("tools/call", ask_params(None, None)).await;
    assert_eq!(answer["result"]["isError"], false);
}

#[tokio::test]
async fn j24_cancel_other_requests() {
    // search while the embedder waits.
    let gate = Gate::new();
    let kit = Options::new()
        .query_embedder(Arc::new(GatedEmbedder::new(
            MockEmbedder::default(),
            gate.clone(),
        )))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    let id = client
        .start(
            "tools/call",
            json!({"name": "search", "arguments": {"query": "Prüfplan"}}),
        )
        .await;
    wait_for(|| (!kit.answerer.searches().is_empty()).then_some(())).await;
    client.cancel(&id).await;
    assert!(client.about(&id, Duration::from_secs(1)).await.is_empty());
    gate.open();
    assert!(
        client
            .about(&id, Duration::from_millis(300))
            .await
            .is_empty()
    );

    // Requests on the store, while it hangs.
    let kit = Options::new().build().await;
    let store_gate = Gate::new();
    kit.store.gate(Reads::Library, store_gate.clone());
    let (mut client, _task) = connect(&kit.server);
    let mut ids = Vec::new();
    for (method, params) in [
        (
            "tools/call",
            json!({"name": "get_document", "arguments": {"document_id": "doc-notizen"}}),
        ),
        (
            "tools/call",
            json!({"name": "list_documents", "arguments": {}}),
        ),
        ("resources/list", json!({})),
        (
            "resources/read",
            json!({"uri": "ragoxide://document/doc-notizen"}),
        ),
    ] {
        ids.push(client.start(method, params).await);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    for id in &ids {
        client.cancel(id).await;
    }
    for id in &ids {
        assert!(
            client
                .about(id, Duration::from_millis(250))
                .await
                .is_empty()
        );
    }
    store_gate.open();
    for id in &ids {
        assert!(
            client
                .about(id, Duration::from_millis(250))
                .await
                .is_empty()
        );
    }
    // Their slots are free again: eight store requests run at once.
    let mut more = Vec::new();
    for _ in 0..8 {
        more.push(client.start("resources/list", json!({})).await);
    }
    for id in &more {
        let answer = client.wait(id).await;
        assert!(answer.get("result").is_some(), "{answer}");
    }
}

#[tokio::test]
async fn j24_late_unknown_and_malformed_cancels() {
    let kit = Options::new().build().await;
    let (mut client, _task) = connect(&kit.server);
    let id = client.start("tools/call", ask_params(None, None)).await;
    kit.answerer.done(0).await;
    // The answer is under way or sent: a cancel now changes nothing.
    client.cancel(&id).await;
    let answers = client.about(&id, Duration::from_millis(500)).await;
    assert_eq!(answers.len(), 1);
    assert_eq!(answers[0]["result"]["isError"], false);
    for cancel in [
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": 999}}),
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}}),
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {}}),
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": "x"}),
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled"}),
    ] {
        client.send(&cancel).await;
    }
    assert!(client.next(Duration::from_millis(300)).await.is_none());
    let answer = client.request("tools/list", json!({})).await;
    assert!(answer.get("result").is_some());
}

/// End of a connection whose client closed both directions: a normal end, also when a
/// line was still due and its write failed (F-J8, ADR 0292).
fn gone(result: std::io::Result<()>) {
    if let Err(error) = result {
        panic!("a closed client is a normal end, got {error:?}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn j25_end_of_connection_drops_the_streams() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let metrics = tokio::runtime::Handle::current().metrics();
    let tasks_before = metrics.num_alive_tasks();
    let answerer_count = Arc::strong_count(&kit.answerer);
    let store_count = Arc::strong_count(&kit.store);
    // One connection holds the turn, a second one waits.
    let (mut one, one_task) = connect(&kit.server);
    let (mut two, two_task) = connect(&kit.server);
    one.start("tools/call", ask_params(None, None)).await;
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    let token = json!("second");
    let second = two.start("tools/call", ask_params(Some(token), None)).await;
    let waiting = two.next(WAIT).await.unwrap();
    assert_eq!(waiting["params"]["message"], "waiting");
    // The first connection ends.
    let started = Instant::now();
    one.close().await;
    drop(one);
    gone(
        tokio::time::timeout(Duration::from_secs(1), one_task)
            .await
            .expect("the connection ends within a second")
            .unwrap(),
    );
    kit.answerer.phase(1, AnswerPhase::ReadingSources).await;
    let took = started.elapsed();
    eprintln!("J25: the waiting question got the turn after {took:?}");
    assert!(took < Duration::from_secs(1));
    assert_eq!(kit.answerer.live_streams(), 1);
    // A question of the app waits only behind the other connection.
    let mut app = app_question(&kit, AnswerLevel::Fast).await;
    let first = app.next().await.unwrap().unwrap();
    assert!(matches!(
        first,
        AnswerEvent::Status {
            phase: AnswerPhase::Waiting,
            ..
        }
    ));
    // The second connection ends, too: the app question gets the turn at once.
    two.close().await;
    drop(two);
    gone(two_task.await.unwrap());
    let next = tokio::time::timeout(Duration::from_secs(1), app.next())
        .await
        .expect("the app question starts within a second")
        .unwrap()
        .unwrap();
    assert!(matches!(
        next,
        AnswerEvent::Status {
            phase: AnswerPhase::Searching,
            ..
        }
    ));
    drop(app);
    let _ = second;
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    wait_for(|| (metrics.num_alive_tasks() == tasks_before).then_some(())).await;
    assert_eq!(Arc::strong_count(&kit.answerer), answerer_count);
    assert_eq!(Arc::strong_count(&kit.store), store_count);
    gate.open();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn j41_no_leaks_in_memory() {
    let kit = Options::new().build().await;
    let metrics = tokio::runtime::Handle::current().metrics();
    let tasks_before = metrics.num_alive_tasks();
    let answerer_count = Arc::strong_count(&kit.answerer);
    let store_count = Arc::strong_count(&kit.store);
    let index_count = Arc::strong_count(&kit.index);
    let started = Instant::now();
    {
        let (mut client, task) = connect(&kit.server);
        for _ in 0..200 {
            let answer = client.request("tools/call", ask_params(None, None)).await;
            assert_eq!(answer["result"]["isError"], false);
        }
        let gate = Gate::new();
        kit.embedder.gate(Some(gate.clone()));
        for i in 0..200 {
            let id = client.start("tools/call", ask_params(None, None)).await;
            kit.answerer.asked(201 + i).await;
            client.cancel(&id).await;
            kit.answerer.done(200 + i).await;
        }
        kit.embedder.gate(None);
        gate.open();
        for _ in 0..200 {
            let answer = client
                .request(
                    "resources/read",
                    json!({"uri": "ragoxide://document/doc-notizen"}),
                )
                .await;
            assert!(answer.get("result").is_some());
        }
        client.close().await;
        drop(client);
        task.await.unwrap().unwrap();
    }
    for _ in 0..50 {
        let (mut client, task) = connect(&kit.server);
        client.request("tools/list", json!({})).await;
        client.close().await;
        drop(client);
        task.await.unwrap().unwrap();
    }
    wait_for(|| (kit.answerer.live_streams() == 0).then_some(())).await;
    wait_for(|| (metrics.num_alive_tasks() == tasks_before).then_some(())).await;
    assert_eq!(Arc::strong_count(&kit.answerer), answerer_count);
    assert_eq!(Arc::strong_count(&kit.store), store_count);
    assert_eq!(Arc::strong_count(&kit.index), index_count);
    eprintln!(
        "J41 in memory: 200 ask, 200 cancelled, 200 resources/read, 50 connections in {:?}",
        started.elapsed()
    );
    eprintln!(
        "J41 in memory: tasks {tasks_before} -> {}, answerer {answerer_count} -> {}, store {store_count} -> {}, index {index_count} -> {}",
        metrics.num_alive_tasks(),
        Arc::strong_count(&kit.answerer),
        Arc::strong_count(&kit.store),
        Arc::strong_count(&kit.index)
    );
}

#[tokio::test]
async fn j42_limits_per_connection() {
    let gate = Gate::new();
    let kit = Options::new()
        .query_embedder(Arc::new(GatedEmbedder::new(
            MockEmbedder::default(),
            gate.clone(),
        )))
        .build()
        .await;
    let (mut client, _task) = connect(&kit.server);
    let mut ids = Vec::new();
    for _ in 0..100 {
        ids.push(
            client
                .start(
                    "tools/call",
                    json!({"name": "search", "arguments": {"query": "Prüfplan"}}),
                )
                .await,
        );
    }
    let mut busy = 0;
    for id in &ids[8..] {
        let answer = client.wait(id).await;
        assert_eq!(error_kind(&answer["result"]), "busy");
        assert_schema("search", &answer["result"]["structuredContent"]);
        busy += 1;
    }
    assert_eq!(busy, 92);
    // A question does not count to the eight.
    let question = client.start("tools/call", ask_params(None, None)).await;
    kit.answerer.asked(1).await;
    gate.open();
    for id in &ids[..8] {
        let answer = client.wait(id).await;
        assert_eq!(answer["result"]["isError"], false);
    }
    client.wait(&question).await;

    // A mix with the store waiting; resources answer busy as -32000.
    let kit = Options::new().build().await;
    let store_gate = Gate::new();
    kit.store.gate(Reads::Library, store_gate.clone());
    let (mut client, _task) = connect(&kit.server);
    let (mut other, _other_task) = connect(&kit.server);
    let mut running = Vec::new();
    for i in 0..8 {
        let (method, params) = match i % 4 {
            0 => (
                "tools/call",
                json!({"name": "get_document", "arguments": {"document_id": "doc-notizen"}}),
            ),
            1 => ("resources/list", json!({})),
            2 => (
                "resources/read",
                json!({"uri": "ragoxide://document/doc-notizen"}),
            ),
            _ => (
                "tools/call",
                json!({"name": "list_documents", "arguments": {}}),
            ),
        };
        running.push(client.start(method, params).await);
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    let answer = client.request("resources/list", json!({})).await;
    assert_eq!(answer["error"]["code"], -32000);
    assert_eq!(answer["error"]["data"]["kind"], "busy");
    let answer = client
        .request(
            "resources/read",
            json!({"uri": "ragoxide://document/doc-notizen"}),
        )
        .await;
    assert_eq!(answer["error"]["data"]["kind"], "busy");
    let answer = client
        .request(
            "tools/call",
            json!({"name": "search", "arguments": {"query": "x"}}),
        )
        .await;
    assert_eq!(error_kind(&answer["result"]), "busy");
    // The other connection has its own limit.
    let pending = other.start("resources/list", json!({})).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    store_gate.open();
    for id in &running {
        let answer = client.wait(id).await;
        assert!(
            answer.get("error").is_none() && answer["result"]["isError"] != true,
            "{answer}"
        );
    }
    assert!(other.wait(&pending).await.get("result").is_some());
}

#[tokio::test]
async fn j42_app_waits_for_at_most_one_mcp_answer_per_connection() {
    let gate = Gate::new();
    let kit = Options::new().generator(stalling(&gate)).build().await;
    let (mut client, _task) = connect(&kit.server);
    client
        .start("tools/call", ask_params(None, Some("thorough")))
        .await;
    kit.answerer.phase(0, AnswerPhase::ReadingSources).await;
    for _ in 0..5 {
        let answer = client.request("tools/call", ask_params(None, None)).await;
        assert_eq!(error_kind(&answer["result"]), "busy");
    }
    let mut app = app_question(&kit, AnswerLevel::Fast).await;
    let first = app.next().await.unwrap().unwrap();
    assert!(matches!(
        first,
        AnswerEvent::Status {
            phase: AnswerPhase::Waiting,
            ..
        }
    ));
    assert_eq!(kit.answerer.asks().len(), 2);
    gate.open();
    while app.next().await.is_some() {}
}
