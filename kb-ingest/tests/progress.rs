//! Progress, results, callbacks, the shared queue and the limit of two files
//! (H25 to H29).
#![cfg(windows)]

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use kb_core::*;
use kb_ingest::{FileIngestor, MAX_PARALLEL_FILES};

/// H25, H26: stages in order, one terminal state per file, counters, canonical paths,
/// one result per touched file and none for skipped ones.
#[test]
fn h25_h26_events_and_results_of_a_mixed_run() {
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.files(&["W\\weg.md", "W\\Sub\\alt.md"]);
    lib.set_watched(&["W"]);
    let first = lib.sync();
    check_progress(&first.events, Some(&first.results), true, true).unwrap();
    assert_eq!(first.results.len(), 9);

    lib.files(&[
        "W\\neu.pdf",
        "W\\kaputt.md",
        "W\\nicht.txt",
        "W\\~$sperre.docx",
    ]);
    lib.modify("W\\faq.html");
    lib.remove("W\\weg.md");
    lib.remove("W\\Sub");
    let run = lib.sync();
    check_progress(&run.events, Some(&run.results), true, true).unwrap();
    // 7 + neu + kaputt processed, weg and alt removed; .txt and ~$ skipped.
    assert_eq!(run.results.len(), 11, "{:?}", run.results);
    assert_eq!(run.events.last().unwrap().total, 11);
    let mentioned = run.mentioned();
    for skipped in ["W\\nicht.txt", "W\\~$sperre.docx"] {
        assert!(!mentioned.contains(&lib.key(skipped)), "{skipped}");
    }
    assert_eq!(run.removed(), lib.keys(&["W\\Sub\\alt.md", "W\\weg.md"]));

    // Failed without retry: no event, no result.
    let run = lib.sync();
    check_progress(&run.events, Some(&run.results), true, true).unwrap();
    assert!(!run.mentioned().contains(&lib.key("W\\kaputt.md")));
    assert_eq!(run.results.len(), 8);
}

/// H26: a new file whose id is taken has an event and a result `Failed { InvalidInput }`
/// but no record, in every run.
#[test]
fn h26_a_file_with_a_taken_id_takes_part_in_every_run() {
    let lib = Lib::build(
        |_| {},
        |i: FileIngestor| i.with_document_ids(|_| DocumentId::new("doc-same")),
    );
    lib.file("W\\faq.html");
    lib.set_watched(&["W"]);
    lib.sync();
    lib.file("W\\notizen.md");
    for _ in 0..2 {
        let run = lib.sync();
        check_progress(&run.events, Some(&run.results), true, true).unwrap();
        assert!(matches!(
            run.status(&lib.p("W\\notizen.md")),
            Some(FileStatus::Failed {
                kind: ErrorKind::InvalidInput,
                ..
            })
        ));
        assert!(lib.record("W\\notizen.md").is_none());
    }
}

/// H27: a callback that takes 20 ms and calls `KnowledgeBase::documents` loses no event
/// and blocks nothing, also with two runs at once.
#[test]
fn h27_slow_callbacks_that_read_the_library_lose_nothing_and_block_nothing() {
    let lib = Lib::new();
    for f in FIXTURES {
        lib.file(&format!("A\\{f}"));
        lib.file(&format!("B\\{f}"));
    }
    lib.set_watched(&["A", "B"]);
    let make = |kb: &Arc<KnowledgeBase>| {
        let events: Arc<Mutex<Vec<IngestEvent>>> = Arc::default();
        let (sink, reader) = (Arc::clone(&events), Arc::clone(kb));
        let progress: ProgressCallback = Arc::new(move |e| {
            std::thread::sleep(Duration::from_millis(20));
            futures::executor::block_on(reader.documents()).unwrap();
            sink.lock().unwrap().push(e);
        });
        let reader = Arc::clone(kb);
        let scope: ScopeCallback = Arc::new(move |_| {
            futures::executor::block_on(reader.documents()).unwrap();
        });
        (events, progress, scope)
    };
    let (events_a, progress_a, scope_a) = make(&lib.kb);
    let (events_b, progress_b, scope_b) = make(&lib.kb);
    let kb = Arc::clone(&lib.kb);
    let (a, b) = lib.rt.block_on(async move {
        tokio::time::timeout(Duration::from_secs(60), async {
            futures::join!(
                kb.sync(
                    progress_a,
                    scope_a,
                    SyncMode::Normal,
                    CancellationToken::new()
                ),
                kb.sync(
                    progress_b,
                    scope_b,
                    SyncMode::Normal,
                    CancellationToken::new()
                ),
            )
        })
        .await
        .expect("no deadlock")
    });
    let (a, b) = (a.unwrap(), b.unwrap());
    for (events, results) in [(events_a, a), (events_b, b)] {
        let events = events.lock().unwrap();
        check_progress(&events, Some(&results), true, true).unwrap();
        assert_eq!(results.len(), 14);
        assert_eq!(events.iter().filter(|e| e.status.is_terminal()).count(), 14);
    }
    assert_eq!(lib.library().len(), 14);
}

/// H28: two runs at once over the same scope process each file once and report it to
/// both, each with counters over its own files.
#[test]
fn h28_two_runs_at_once_share_the_queue() {
    let tracker = Arc::new(Tracker::default());
    tracker.set_delay(Duration::from_millis(40));
    let lib = Lib::build(|p| tracker.wrap(p), |i| i);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    let sink = || {
        let events: Arc<Mutex<Vec<IngestEvent>>> = Arc::default();
        let s = Arc::clone(&events);
        let progress: ProgressCallback = Arc::new(move |e| s.lock().unwrap().push(e));
        (events, progress)
    };
    let (events_a, progress_a) = sink();
    let (events_b, progress_b) = sink();
    let ingestor = Arc::clone(&lib.ingestor);
    let (a, b) = lib.rt.block_on(async move {
        let scope: ScopeCallback = Arc::new(|_| {});
        futures::join!(
            ingestor.sync(
                progress_a,
                Arc::clone(&scope),
                SyncMode::Normal,
                CancellationToken::new()
            ),
            async {
                tokio::time::sleep(Duration::from_millis(30)).await;
                ingestor
                    .sync(progress_b, scope, SyncMode::Full, CancellationToken::new())
                    .await
            },
        )
    });
    let (a, b) = (a.unwrap(), b.unwrap());
    for (events, results) in [(&events_a, &a), (&events_b, &b)] {
        let events = events.lock().unwrap();
        check_progress(&events, Some(results), true, true).unwrap();
        assert_eq!(results.len(), 7);
        assert_eq!(events.last().unwrap().total, 7);
    }
    for f in FIXTURES {
        assert_eq!(tracker.parses(f), 1, "{f}");
    }
    assert_eq!(tracker.overlaps.load(Ordering::SeqCst), 0);
}

/// H28: a full run during a running `watch` processes each changed file once.
#[test]
fn h28_a_full_run_during_watch_processes_each_change_once() {
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(
        |p| tracker.wrap(p),
        |i| i.with_quiet_period(Duration::from_millis(300)),
    );
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    let watching = lib.start_watch();
    assert!(
        lib.wait_for(Duration::from_secs(10), |l| l.library().len() == 7
            && FIXTURES.iter().all(|f| l.is_indexed(&format!("W\\{f}"))))
    );
    tracker.set_delay(Duration::from_millis(100));
    for f in FIXTURES {
        lib.modify(&format!("W\\{f}"));
    }
    let run = lib.sync_with(SyncMode::Full);
    assert_eq!(run.results.len(), 7);
    // Give the watch time for its quiet period and its pass.
    std::thread::sleep(Duration::from_millis(1500));
    let (result, _) = lib.stop_watch(watching);
    result.unwrap();
    for f in FIXTURES {
        assert_eq!(tracker.parses(f), 2, "{f}: first pass and one change");
    }
    assert_eq!(tracker.overlaps.load(Ordering::SeqCst), 0);
}

/// H28: a full run does not take the outcome of a running job without `Full` for the
/// same file (such a job may end by the shortcut, without comparing the content); it
/// waits for that job and then compares the file itself.
#[test]
fn h28_a_full_run_does_not_take_the_outcome_of_a_job_without_full() {
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(|p| tracker.wrap(p), |i| i);
    lib.file("W\\faq.html");
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    lib.modify("W\\faq.html");
    let hashed = lib.ingestor.hashed_files();
    tracker.close();
    let ingestor = Arc::clone(&lib.ingestor);
    let gate = Arc::clone(&tracker);
    let (normal, full) = lib.rt.block_on(async move {
        let progress: ProgressCallback = Arc::new(|_| {});
        let scope: ScopeCallback = Arc::new(|_| {});
        let (normal, full, ()) = futures::join!(
            ingestor.sync(
                Arc::clone(&progress),
                Arc::clone(&scope),
                SyncMode::Normal,
                CancellationToken::new()
            ),
            async {
                while gate.active() == 0 {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                ingestor
                    .sync(progress, scope, SyncMode::Full, CancellationToken::new())
                    .await
            },
            async {
                while gate.active() == 0 {
                    tokio::time::sleep(Duration::from_millis(1)).await;
                }
                // The full run reaches the file and finds the job of the normal run.
                tokio::time::sleep(Duration::from_millis(300)).await;
                gate.open();
            },
        );
        (normal.unwrap(), full.unwrap())
    });
    let path = lib.p("W\\faq.html");
    let status = |results: &[FileResult]| {
        results
            .iter()
            .find(|r| r.path == path)
            .map(|r| r.status.clone())
    };
    assert!(indexed(status(&normal).as_ref()), "{normal:?}");
    assert!(unchanged(status(&full).as_ref()), "{full:?}");
    assert_eq!(
        lib.ingestor.hashed_files() - hashed,
        2,
        "each run hashed it"
    );
    assert_eq!(tracker.parses("faq.html"), 2, "parsed once per change");
}

/// H29: never more than two files between parsing and indexing, over two runs at once.
#[test]
fn h29_at_most_two_files_are_in_progress_at_once() {
    assert_eq!(MAX_PARALLEL_FILES, 2);
    let tracker = Arc::new(Tracker::default());
    tracker.set_delay(Duration::from_millis(30));
    let lib = Lib::build(
        |p| {
            p.parser = Arc::new(FormatParser::new());
            tracker.wrap(p);
        },
        |i| i,
    );
    for i in 0..12 {
        lib.file(&format!("A\\datei-{i}.md"));
        lib.file(&format!("B\\datei-{i}.md"));
    }
    lib.set_watched(&["A", "B"]);
    let ingestor = Arc::clone(&lib.ingestor);
    lib.rt.block_on(async move {
        let progress: ProgressCallback = Arc::new(|_| {});
        let scope: ScopeCallback = Arc::new(|_| {});
        let (a, b) = futures::join!(
            ingestor.sync(
                Arc::clone(&progress),
                Arc::clone(&scope),
                SyncMode::Normal,
                CancellationToken::new()
            ),
            ingestor.sync(progress, scope, SyncMode::Full, CancellationToken::new()),
        );
        assert_eq!(a.unwrap().len(), 24);
        assert_eq!(b.unwrap().len(), 24);
    });
    assert_eq!(tracker.max.load(Ordering::SeqCst), 2);
    assert_eq!(tracker.total_parses(), 24);
}
