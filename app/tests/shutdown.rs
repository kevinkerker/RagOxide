//! The end of the app over the Phase 0 backend (F-O9, O16): running answers and
//! synchronisations are cancelled and awaited, the folder watcher stops, nothing new
//! starts, and commands that wait for the backend end with `cancelled`.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kb_core::{AnswerEvent, AnswerLevel, AnswerOutcome, ChatId, ErrorKind, SyncMode};
use ragoxide_app::api::{AskArgs, Event, IngestFinished, OperationId};
use ragoxide_app::backend::EventSink;
use ragoxide_app::mock::{self, MockSetup};
use ragoxide_app::slot::BackendSlot;
use tauri::async_runtime::block_on;

#[test]
fn shutdown_cancels_a_writing_answer_and_waits_for_it() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let emit: EventSink = Arc::new(move |event| sink.lock().unwrap().push(event));
    let config = mock::MockConfig {
        pace: Duration::from_millis(30),
        ..mock::MockConfig::default()
    };
    let MockSetup { backend, .. } = block_on(mock::seeded_backend(emit, &config)).unwrap();
    backend.start();
    let deltas = Arc::new(Mutex::new(0_usize));
    let seen = Arc::clone(&deltas);
    let done = Arc::new(Mutex::new(false));
    let finished = Arc::clone(&done);
    let asking = backend.clone();
    let answer = std::thread::spawn(move || {
        block_on(asking.ask(
            AskArgs {
                op: OperationId("end".into()),
                question: "Wie oft wird geprüft?".into(),
                chat: Some(ChatId::new("end")),
                level: AnswerLevel::Fast,
            },
            move |event| match event {
                AnswerEvent::Delta { .. } => *seen.lock().unwrap() += 1,
                AnswerEvent::Done { .. } => *finished.lock().unwrap() = true,
                _ => {}
            },
        ))
    });
    while *deltas.lock().unwrap() < 2 {
        std::thread::sleep(Duration::from_millis(5));
    }
    let begun = Instant::now();
    block_on(backend.shutdown());
    let took = begun.elapsed();
    // `shutdown` returned only after the answer ended (its `done` came before).
    assert!(
        *done.lock().unwrap(),
        "the answer still runs after shutdown"
    );
    let answer = answer.join().unwrap().unwrap();
    assert_eq!(answer.outcome, AnswerOutcome::Cancelled);
    assert!(took < Duration::from_secs(5), "{took:?}");
    let chat = block_on(backend.get_chat(&ChatId::new("end")))
        .unwrap()
        .unwrap();
    assert_eq!(chat.turns[0].answer.outcome, AnswerOutcome::Cancelled);
    // The watcher ended without `watch_failed`.
    let events = events.lock().unwrap().clone();
    assert!(!events.iter().any(|e| matches!(e, Event::WatchFailed(_))));

    // Nothing new starts after the end.
    let error = block_on(backend.sync(OperationId("late".into()), SyncMode::Normal)).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Cancelled);
}

#[test]
fn shutdown_cancels_a_running_synchronisation() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    let emit: EventSink = Arc::new(move |event| sink.lock().unwrap().push(event));
    let MockSetup { backend, .. } =
        block_on(mock::seeded_backend(emit, &mock::MockConfig::default())).unwrap();
    let syncing = backend.clone();
    let run = std::thread::spawn(move || {
        block_on(syncing.sync(OperationId("full".into()), SyncMode::Full))
    });
    block_on(backend.shutdown());
    // Read right after `shutdown`: a sync that ran has reported its end by now.
    let ended = events.lock().unwrap().iter().any(
        |e| matches!(e, Event::IngestFinished(IngestFinished { op: Some(op) }) if op.0 == "full"),
    );
    match run.join().unwrap() {
        // Refused because the end came first: nothing ran.
        Err(error) if error.message.contains("shutting down") => {
            assert_eq!(error.kind, ErrorKind::Cancelled);
        }
        // Done or cancelled while running: it ended before `shutdown` returned.
        Ok(_) | Err(_) => assert!(ended, "the synchronisation still ran after shutdown"),
    }
}

#[test]
fn commands_wait_for_the_backend_and_end_after_the_app_stops() {
    let slot = Arc::new(BackendSlot::new());
    let waiting = Arc::clone(&slot);
    let waiter = std::thread::spawn(move || block_on(waiting.wait()).map(|_| ()));
    std::thread::sleep(Duration::from_millis(50));
    assert!(
        !waiter.is_finished(),
        "a command must wait while the app starts"
    );
    let emit: EventSink = Arc::new(|_| {});
    let MockSetup { backend, .. } =
        block_on(mock::seeded_backend(emit, &mock::MockConfig::default())).unwrap();
    slot.set_ready(backend);
    waiter.join().unwrap().unwrap();
    assert!(block_on(slot.wait()).is_ok());
    assert!(slot.stop().is_some());
    assert_eq!(
        block_on(slot.wait()).err().unwrap().kind,
        ErrorKind::Cancelled
    );

    let failed = BackendSlot::new();
    failed.set_failed("DatabaseNewer");
    assert_eq!(
        block_on(failed.wait()).err().unwrap().kind,
        ErrorKind::Config
    );
}
