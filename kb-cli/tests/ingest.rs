//! `ingest` and `status` (N06, N07, N08, N11 d, N12).

mod common;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::*;
use kb_cli::exit_code;
use kb_core::mock::{MockEmbedder, MockStore};
use kb_core::{CancellationToken, DocumentStatus};

fn counts(summary: &str) -> Vec<u32> {
    // "indexed 7, unchanged 0, removed 0, failed 0, folders unavailable 0 in 0.01 s"
    summary
        .split(", ")
        .map(|part| {
            part.split_whitespace()
                .nth(if part.starts_with("folders") { 2 } else { 1 })
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect()
}

fn lines_starting(text: &str, state: &str) -> usize {
    text.lines().filter(|l| l.starts_with(state)).count()
}

#[tokio::test(flavor = "multi_thread")]
async fn ingest_reports_every_file_and_counts() {
    let parts = mock_kb(Options::default());
    let factory = SharedFactory::new(parts.knowledge_base.clone());

    let ran = run(&["ingest", &w(r"C:\Ablage")], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{ran:?}");
    let lines: Vec<&str> = ran.stdout.lines().collect();
    assert_eq!(lines.len(), 9, "{}", ran.stdout);
    assert_eq!(
        lines[0],
        format!(r"folder available    {}", w(r"C:\Ablage"))
    );
    assert_eq!(lines_starting(&ran.stdout, "indexed    "), 7);
    for line in &lines[1..8] {
        assert!(
            line.contains(&w(r"C:\Ablage\")) && line.ends_with(" chunks)"),
            "{line}"
        );
    }
    assert!(
        lines[8]
            .starts_with("indexed 7, unchanged 0, removed 0, failed 0, folders unavailable 0 in ")
    );
    assert_eq!(
        counts(lines[8].split(" in ").next().unwrap()),
        [7, 0, 0, 0, 0]
    );
    assert_eq!(
        factory.requests.lock().unwrap()[0].folders,
        [kb_core::mock::fixtures::fixture_path(r"C:\Ablage")]
    );

    // Second run in the same knowledge base: unchanged.
    let ran = run(&["ingest", &w(r"C:\Ablage")], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert_eq!(lines_starting(&ran.stdout, "unchanged  "), 7);
    assert!(
        ran.stdout
            .contains("indexed 0, unchanged 7, removed 0, failed 0")
    );

    // --mode full compares all seven by content.
    let hashes = parts.files.hash_count();
    let ran = run(&["ingest", &w(r"C:\Ablage"), "--mode", "full"], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    assert_eq!(parts.files.hash_count(), hashes + 7);

    // Several folders: one sync. A relative folder is made absolute.
    parts
        .files
        .add_dir(&kb_core::mock::fixtures::fixture_path(r"C:\Weitere"))
        .unwrap();
    parts
        .files
        .add_file(&kb_core::mock::fixtures::fixture_path(
            r"C:\Weitere\notizen.md",
        ))
        .unwrap();
    let syncs = parts.syncs.load(Ordering::SeqCst);
    let ran = run(&["ingest", "Ablage", &w(r".\Weitere")], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS, "{ran:?}");
    assert_eq!(parts.syncs.load(Ordering::SeqCst), syncs + 1);
    assert!(
        ran.stdout
            .contains(&format!(r"indexed    {}", w(r"C:\Weitere\notizen.md"))),
        "{}",
        ran.stdout
    );
    let last = factory
        .requests
        .lock()
        .unwrap()
        .last()
        .unwrap()
        .folders
        .clone();
    assert_eq!(
        last,
        [
            kb_core::mock::fixtures::fixture_path(r"C:\Ablage"),
            kb_core::mock::fixtures::fixture_path(r"C:\Weitere")
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ingest_with_errors_and_status() {
    let parts = mock_kb(Options::default());
    parts
        .files
        .add_file(&kb_core::mock::fixtures::fixture_path(
            r"C:\Ablage\kaputt.pdf",
        ))
        .unwrap();
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let ran = run(&["ingest", &w(r"C:\Ablage"), &w(r"C:\Fehlt")], &factory).await;
    assert_eq!(ran.code, exit_code::PARTIAL, "{ran:?}");
    assert_eq!(lines_starting(&ran.stdout, "indexed    "), 7);
    let failed: Vec<&str> = ran
        .stdout
        .lines()
        .filter(|l| l.starts_with("failed     "))
        .collect();
    assert_eq!(failed.len(), 1);
    assert!(
        failed[0].contains(&format!(r"{}: parse: ", w(r"C:\Ablage\kaputt.pdf"))),
        "{}",
        failed[0]
    );
    assert!(
        ran.stdout.contains(&format!(
            r"folder unavailable  {}: not_found: ",
            w(r"C:\Fehlt")
        )),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stdout
            .contains("indexed 7, unchanged 0, removed 0, failed 1, folders unavailable 1")
    );

    // status (N12).
    let ran = run(&["status"], &factory).await;
    assert_eq!(ran.code, exit_code::SUCCESS);
    let documents = parts.knowledge_base.documents().await.unwrap();
    let indexed = documents
        .iter()
        .filter(|d| matches!(d.status, DocumentStatus::Indexed { .. }))
        .count();
    assert_eq!(indexed, 7);
    assert!(
        ran.stdout.contains(&format!(
            "Documents: {} (queued 0, indexed 7, failed 1)",
            documents.len()
        )),
        "{}",
        ran.stdout
    );
    assert!(
        ran.stdout.contains(&format!(
            "Watched folders:\n  {}\n  {}\n",
            w(r"C:\Ablage"),
            w(r"C:\Fehlt")
        )),
        "{}",
        ran.stdout
    );
    assert!(ran.stdout.contains("Excluded:\n  (none)\n"));
    assert!(
        ran.stdout
            .contains(&format!(r"  {}: parse: ", w(r"C:\Ablage\kaputt.pdf"))),
        "{}",
        ran.stdout
    );

    // A failing store: error with category on stderr, exit code 1.
    let failing = mock_kb(Options {
        store: Some(Arc::new(FailingStore(MockStore::new()))),
        ..Options::default()
    });
    let ran = run(
        &["ingest", &w(r"C:\Ablage")],
        &SharedFactory::new(failing.knowledge_base),
    )
    .await;
    assert_eq!(ran.code, exit_code::FAILURE);
    assert!(ran.stderr.contains("error: store: "), "{}", ran.stderr);
    assert!(ran.stdout.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn callbacks_do_not_wait_for_a_slow_reader() {
    let parts = mock_kb(Options::default());
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let (buffer, stderr) = (Buffer::default(), Buffer::default());
    let mut setup = Setup::new(&buffer, &stderr);
    setup.stdout = Box::new(SlowWriter {
        buffer: buffer.clone(),
        delay: Duration::from_millis(200),
    });
    let start = Instant::now();
    let code = run_setup(&["ingest", &w(r"C:\Ablage")], &factory, setup).await;
    let took = start.elapsed();
    assert_eq!(code, exit_code::SUCCESS);
    let max = *parts.callback_max.lock().unwrap();
    eprintln!("N06 kb-cli: longest callback {max:?}, whole run {took:?} with 200 ms per line");
    assert!(max <= Duration::from_millis(5), "{max:?}");
    // Every line arrives, in the order of the events.
    let expected: Vec<String> = parts
        .events
        .lock()
        .unwrap()
        .iter()
        .filter(|e| e.status.is_terminal())
        .map(|e| e.path.display().to_string())
        .collect();
    let text = buffer.text();
    let got: Vec<String> = text
        .lines()
        .skip(1)
        .take(7)
        .map(|l| l.split_whitespace().nth(1).unwrap().to_owned())
        .collect();
    assert_eq!(got, expected);
    assert_eq!(text.lines().count(), 9);
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_during_ingest() {
    let parts = mock_kb(Options {
        embedder: Arc::new(EndlessEmbedder(MockEmbedder::default())),
        ..Options::default()
    });
    let factory = SharedFactory::new(parts.knowledge_base.clone());
    let (stdout, stderr) = (Buffer::default(), Buffer::default());
    let mut setup = Setup::new(&stdout, &stderr);
    let cancel = CancellationToken::new();
    setup.cancel = cancel.clone();
    let task = tokio::spawn(async move {
        run_setup(&["ingest", &w(r"C:\Ablage"), "--json"], &factory, setup).await
    });
    // Wait until the ingest is under way.
    let events = Arc::clone(&parts.events);
    assert!(
        wait_for(Duration::from_secs(10), || !events
            .lock()
            .unwrap()
            .is_empty())
        .await
    );
    cancel.cancel();
    let code = tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(code, exit_code::CANCELLED);
    assert!(stderr.text().contains("ingest cancelled"));
    let text = stdout.text();
    let lines = json_lines(&text);
    let last = lines.last().unwrap();
    assert_eq!(last["kind"], "error");
    assert_eq!(last["category"], "cancelled");
    // No further line after the end.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(stdout.text(), text);
}
