//! JSON (N13), characters (N14), exit codes and a closed pipe (N15), data folder and
//! build errors (N17).

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::*;
use kb_cli::exit_code;
use kb_core::mock::{MockGenerator, answer_order_violation};
use kb_core::{AnswerEvent, DocumentRecord, Error, IngestEvent, ScopeEvent, SearchHit};

#[tokio::test(flavor = "multi_thread")]
async fn json_lines_carry_the_serde_forms() {
    let parts = mock_kb(Options::default());
    parts
        .files
        .add_file(&kb_core::mock::fixtures::fixture_path(
            r"C:\Ablage\kaputt.pdf",
        ))
        .unwrap();
    let factory = SharedFactory::new(parts.knowledge_base.clone());

    // ingest: one line per event, a summary; scope events too.
    let ran = run(
        &["ingest", &w(r"C:\Ablage"), &w(r"C:\Fehlt"), "--json"],
        &factory,
    )
    .await;
    assert_eq!(ran.code, exit_code::PARTIAL);
    let lines = json_lines(&ran.stdout);
    let ingest: Vec<IngestEvent> = lines
        .iter()
        .filter(|l| l["kind"] == "ingest")
        .map(|l| serde_json::from_value(l["event"].clone()).unwrap())
        .collect();
    assert_eq!(
        ingest,
        *parts.events.lock().unwrap(),
        "same events, same order"
    );
    let scope: Vec<ScopeEvent> = lines
        .iter()
        .filter(|l| l["kind"] == "scope")
        .map(|l| serde_json::from_value(l["event"].clone()).unwrap())
        .collect();
    assert!(
        scope
            .iter()
            .any(|e| matches!(e, ScopeEvent::FolderUnavailable { .. }))
    );
    let summary = lines.last().unwrap();
    assert_eq!(summary["kind"], "summary");
    assert_eq!(summary["counts"]["indexed"], 7);
    assert_eq!(summary["counts"]["failed"], 1);
    assert_eq!(summary["folders_unavailable"], 1);
    assert!(summary["duration_ms"].is_number());

    // search and status: exactly one line.
    let ran = run(&["search", "Prüfung", "--json"], &factory).await;
    let lines = json_lines(&ran.stdout);
    assert_eq!(lines.len(), 1);
    let _: Vec<SearchHit> = serde_json::from_value(lines[0]["hits"].clone()).unwrap();
    let ran = run(&["status", "--json"], &factory).await;
    let lines = json_lines(&ran.stdout);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["kind"], "status");
    let documents: Vec<DocumentRecord> =
        serde_json::from_value(lines[0]["documents"].clone()).unwrap();
    assert_eq!(documents, parts.knowledge_base.documents().await.unwrap());

    // ask: one line per event in order, then a summary; the sequence keeps the order.
    let ran = run(&["ask", "Wie oft wird geprüft?", "--json"], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    let lines = json_lines(&ran.stdout);
    let events: Vec<AnswerEvent> = lines
        .iter()
        .filter(|l| l["kind"] == "answer")
        .map(|l| serde_json::from_value(l["event"].clone()).unwrap())
        .collect();
    assert_eq!(answer_order_violation(&events, false), None);
    assert!(matches!(events.last(), Some(AnswerEvent::Done { .. })));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, AnswerEvent::Delta { .. }))
    );
    let summary = lines.last().unwrap();
    assert_eq!(summary["kind"], "summary");
    assert_eq!(summary["outcome"]["type"], "complete");

    // An error is the last line.
    let ran = run(
        &["search", "x", "--json"],
        &FailingFactory::with(|| Error::Store("broken".into())),
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    let lines = json_lines(&ran.stdout);
    assert_eq!(lines.last().unwrap()["kind"], "error");
    assert_eq!(lines.last().unwrap()["category"], "store");
    assert!(ran.stderr.contains("error: store: "));
}

#[tokio::test(flavor = "multi_thread")]
async fn characters_and_output_file() {
    let question = "Wie heißt die Prüfung für Öfen? 😀 \u{202e}";
    let generator = Arc::new(MockGenerator::new("Größe ß 😀 [1]."));
    let parts = mock_kb(Options {
        generator: generator.clone(),
        ..Options::default()
    });
    seed(&parts.knowledge_base).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = run(&["ask", question], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{ran:?}");
    assert!(ran.stdout.starts_with("Größe ß 😀 [1]."), "{}", ran.stdout);
    // The question arrives unchanged.
    let request = generator.requests().last().unwrap().clone();
    assert!(
        request
            .messages
            .iter()
            .any(|m| m.content.contains(question))
    );

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("out.txt");
    let ran = run(
        &["ask", question, "--output", &file.display().to_string()],
        &factory,
    )
    .await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert!(ran.stdout.is_empty());
    let bytes = std::fs::read(&file).unwrap();
    assert!(!bytes.starts_with(&[0xEF, 0xBB, 0xBF]), "no BOM");
    assert!(!bytes.contains(&b'\r'), "LF only");
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.starts_with("Größe ß 😀 [1]."));
    // JSON into a file as well.
    let ran = run(
        &[
            "search",
            "Prüfung",
            "--json",
            "--output",
            &file.display().to_string(),
        ],
        &factory,
    )
    .await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert_eq!(
        json_lines(&std::fs::read_to_string(&file).unwrap()).len(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_pipe_ends_quietly() {
    let parts = mock_kb(Options::default());
    seed(&parts.knowledge_base).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    for args in [
        vec!["search", "Prüfung", "--limit", "20"],
        vec!["ingest", &w(r"C:\Ablage"), "--mode", "full"],
        vec!["ask", "Wie oft wird geprüft?", "--json"],
    ] {
        let writes = Arc::new(AtomicUsize::new(0));
        let (stdout, stderr) = (Buffer::default(), Buffer::default());
        let mut setup = Setup::new(&stdout, &stderr);
        setup.stdout = Box::new(ClosedPipe {
            accept: 1,
            writes: Arc::clone(&writes),
        });
        let code = run_setup(&args, &factory, setup).await;
        assert_eq!(code, exit_code::SUCCESS, "{args:?}: {}", stderr.text());
        assert!(!stderr.text().contains("error"), "{}", stderr.text());
        // After the failed write nothing more was tried.
        assert!(writes.load(Ordering::SeqCst) <= 2, "{args:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn exit_codes() {
    let parts = mock_kb(Options::default());
    seed(&parts.knowledge_base).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    assert_eq!(run(&["status"], &factory).await.code, exit_code::SUCCESS);
    assert_eq!(run(&["--help"], &NoFactory).await.code, exit_code::SUCCESS);
    assert_eq!(
        run(&["--version"], &NoFactory).await.code,
        exit_code::SUCCESS
    );
    assert_eq!(
        run(&["status", "--frobnicate"], &NoFactory).await.code,
        exit_code::USAGE
    );
    assert_eq!(
        run(&["ingest", &w(r"C:\Fehlt")], &factory).await.code,
        exit_code::PARTIAL
    );
    let failed = mock_kb(Options {
        generator: Arc::new(MockGenerator::failing_after(
            "Jedes Gerät wird geprüft [1].",
            1,
        )),
        ..Options::default()
    });
    seed(&failed.knowledge_base).await;
    let ran = run(
        &["ask", "Wie oft?"],
        &SharedFactory::new(failed.knowledge_base),
    )
    .await;
    assert_eq!(ran.code, exit_code::PARTIAL);
    assert_eq!(
        run(
            &["status"],
            &FailingFactory::with(|| Error::Store("x".into()))
        )
        .await
        .code,
        exit_code::FAILURE
    );
    assert_eq!(
        run(&["status"], &FailingFactory::with(|| Error::Cancelled))
            .await
            .code,
        exit_code::CANCELLED
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn data_folder_and_build_errors() {
    let parts = mock_kb(Options::default());
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    // --data-dir goes to the factory, absolute.
    let ran = run(&["status", "--data-dir", "daten"], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert_eq!(
        factory.requests.lock().unwrap()[0].data_dir.as_deref(),
        Some(kb_core::mock::fixtures::fixture_path(r"C:\daten").as_path())
    );
    assert!(
        ran.stderr.contains("--data-dir is not used"),
        "{}",
        ran.stderr
    );
    // Without it: a notice that the data is kept in memory only; no default folder.
    let ran = run(&["status"], &factory).await;
    assert!(ran.stderr.contains("kept in memory only"), "{}", ran.stderr);
    assert_eq!(factory.requests.lock().unwrap()[1].data_dir, None);

    // The data folder of a running app: exit code 1, hint at the app and --data-dir.
    let ran = run(
        &["status"],
        &FailingFactory::with(|| {
            Error::ResourceBusy(
                "the database is in use by another process (only one process may open it)".into(),
            )
        }),
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    assert!(
        ran.stderr.contains("running app") && ran.stderr.contains("--data-dir"),
        "{}",
        ran.stderr
    );
    // Recognised by the kind, not the text: a store error with the old text gets no hint.
    let ran = run(
        &["status"],
        &FailingFactory::with(|| Error::Store("it is in use by another process".into())),
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    assert!(!ran.stderr.contains("running app"), "{}", ran.stderr);

    // Missing models: the message names the roles, exit code 1.
    let ran = run(
        &["ask", "x"],
        &FailingFactory::with(|| Error::ModelMissing("missing models: embedding, reranker".into())),
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    assert!(ran.stderr.contains("model_missing") && ran.stderr.contains("embedding, reranker"));

    // Error::Config of the factory: usage error.
    let ran = run(
        &["status"],
        &FailingFactory::with(|| Error::Config("no --data-dir".into())),
    )
    .await;
    assert_eq!(ran.code, exit_code::USAGE);
    assert!(ran.stderr.contains("error: config: "));
}

#[tokio::test(flavor = "multi_thread")]
async fn json_events_equal_the_sent_events() {
    let parts = mock_kb(Options::default());
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = run(
        &["ingest", &w(r"C:\Ablage"), &w(r"C:\Fehlt"), "--json"],
        &factory,
    )
    .await;
    assert_eq!(ran.code, exit_code::PARTIAL);
    let scope: Vec<ScopeEvent> = json_lines(&ran.stdout)
        .iter()
        .filter(|l| l["kind"] == "scope")
        .map(|l| serde_json::from_value(l["event"].clone()).unwrap())
        .collect();
    assert_eq!(scope.len(), 2);
    assert_eq!(scope, *parts.scopes.lock().unwrap());

    let ran = run(&["ask", "Wie oft wird geprüft?", "--json"], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{ran:?}");
    let answer: Vec<AnswerEvent> = json_lines(&ran.stdout)
        .iter()
        .filter(|l| l["kind"] == "answer")
        .map(|l| serde_json::from_value(l["event"].clone()).unwrap())
        .collect();
    assert!(
        answer
            .iter()
            .any(|e| matches!(e, AnswerEvent::Delta { .. }))
    );
    assert_eq!(answer, *parts.answerer.answer_events.lock().unwrap());
}

/// The names of the files in `dir`.
fn names(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn output_file_is_replaced_only_by_a_result() {
    let parts = mock_kb(Options::default());
    seed(&parts.knowledge_base).await;
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("out.txt");
    let path = file.display().to_string();
    let old = "old content\n";
    std::fs::write(&file, old).unwrap();

    // Usage errors are found before the file is touched, also with --json.
    for args in [
        vec!["search", "", "--output", &path],
        vec!["search", " ", "--json", "--output", &path],
        vec!["ask", "", "--output", &path],
    ] {
        let ran = run(&args, &NoFactory).await;
        assert_eq!(ran.code, exit_code::USAGE, "{args:?}");
        assert!(
            ran.stderr.contains("error: invalid_input: "),
            "{}",
            ran.stderr
        );
        assert!(ran.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), old, "{args:?}");
    }

    // A failed build and a cancel keep the old file and leave no temporary file.
    let ran = run(
        &["search", "Prüfung", "--json", "--output", &path],
        &FailingFactory::with(|| Error::Store("broken".into())),
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);

    let gate = kb_core::mock::Gate::new();
    let held = mock_kb(Options {
        generator: Arc::new(FirstWordGenerator {
            inner: Arc::new(MockGenerator::new("Geprüft wird jährlich [1].")),
            gate: gate.clone(),
        }),
        ..Options::default()
    });
    seed(&held.knowledge_base).await;
    let held_factory = SharedFactory::new(held.knowledge_base.clone());
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let mut setup = Setup::new(&stdout, &stderr);
    let cancel = kb_core::CancellationToken::new();
    setup.cancel = cancel.clone();
    let args = [
        "ask".to_owned(),
        "Wie oft wird geprüft?".to_owned(),
        "--json".to_owned(),
        "--output".to_owned(),
        path.clone(),
    ];
    let task = tokio::spawn(async move {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        run_setup(&refs, &held_factory, setup).await
    });
    let err = stderr.clone();
    assert!(
        wait_for(std::time::Duration::from_secs(10), || err
            .text()
            .contains("[writing]"))
        .await
    );
    cancel.cancel();
    let code = tokio::time::timeout(std::time::Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(code, exit_code::CANCELLED);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), old);
    assert_eq!(names(dir.path()), ["out.txt"]);
    gate.open();

    // A result replaces the file as a whole; exit code 3 is a result too.
    let ran = run(&["search", "Prüfung", "--output", &path], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{ran:?}");
    let new = std::fs::read_to_string(&file).unwrap();
    assert!(new.starts_with("1. "), "{new}");
    assert_eq!(names(dir.path()), ["out.txt"]);
    let ran = run(&["ingest", &w(r"C:\Fehlt"), "--output", &path], &factory).await;
    assert_eq!(ran.code, exit_code::PARTIAL);
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains(&w(r"C:\Fehlt"))
    );
    assert_eq!(names(dir.path()), ["out.txt"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_pipe_stops_the_work() {
    // The ingest only ends through the token: the embedder waits for it.
    let parts = mock_kb(Options {
        embedder: Arc::new(EndlessEmbedder(kb_core::mock::MockEmbedder::default())),
        ..Options::default()
    });
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let writes = Arc::new(AtomicUsize::new(0));
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let mut setup = Setup::new(&stdout, &stderr);
    setup.stdout = Box::new(ClosedPipe {
        accept: 1,
        writes: Arc::clone(&writes),
    });
    let code = tokio::time::timeout(
        std::time::Duration::from_secs(10),
        run_setup(&["ingest", &w(r"C:\Ablage"), "--json"], &factory, setup),
    )
    .await
    .expect("the closed pipe ends the ingest");
    assert_eq!(code, exit_code::SUCCESS);
    assert!(writes.load(Ordering::SeqCst) <= 2);
}
