//! Progress, results, callbacks, the shared queue and the limit of two files
//! (H25 to H29).

mod common;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use kb_core::mock::{MockChunker, MockParser, MockTokenCounter};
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

/// Reports the pages 1 to 4 of 4 of every PDF, then parses with the mock parser.
struct PagesParser(MockParser);

#[async_trait]
impl Parser for PagesParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        self.0.parse(source, cancel).await
    }

    async fn parse_with_progress(
        &self,
        source: &SourceFile,
        cancel: CancellationToken,
        progress: StageProgressCallback,
    ) -> Result<Document> {
        if source.path.extension().is_some_and(|e| e == "pdf") {
            for page in 1..=4 {
                progress(StageProgress::new(page, 4, ProgressUnit::Pages).unwrap());
            }
        }
        self.0.parse(source, cancel).await
    }
}

/// Counts its calls and waits `pause` in each.
struct SlowEmbedder {
    inner: Arc<dyn Embedder>,
    pause: Duration,
    calls: Arc<std::sync::atomic::AtomicUsize>,
}

#[async_trait]
impl Embedder for SlowEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }

    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        self.inner.embed_query(query).await
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::time::sleep(self.pause).await;
        self.inner.embed_documents(chunks, cancel).await
    }
}

/// A library over `W\pruefordnung.pdf` with pages from the parser, small chunks and an
/// embedder that waits `pause` per call; returns its run and the embedder's calls.
fn paged_run(pause: Duration) -> (Lib, Outcome, usize) {
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let lib = Lib::build(
        |p| {
            p.parser = Arc::new(PagesParser(MockParser::new()));
            p.chunker = Arc::new(MockChunker::new(Arc::new(MockTokenCounter), 4));
            p.embedder = Arc::new(SlowEmbedder {
                inner: Arc::clone(&p.embedder),
                pause,
                calls: counted,
            });
        },
        |i| i,
    );
    lib.file("W\\pruefordnung.pdf");
    lib.file("W\\notizen.md");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    check_progress(&run.events, Some(&run.results), true, true).unwrap();
    let calls = calls.load(Ordering::SeqCst);
    (lib, run, calls)
}

fn amounts(run: &Outcome, path: &std::path::Path, stage: &str) -> Vec<Option<(u32, u32)>> {
    run.events
        .iter()
        .filter(|e| e.path == path)
        .filter(|e| {
            matches!(
                (&e.status, stage),
                (FileStatus::Parsing { .. }, "parsing")
                    | (FileStatus::Embedding { .. }, "embedding")
            )
        })
        .map(|e| e.status.progress().map(|p| (p.done, p.total)))
        .collect()
}

/// H57: the pages of the parser go out as `Parsing` with their amount, after the stage
/// without one; every event of a listed file carries its size.
#[test]
fn h57_pages_and_sizes_reach_the_events() {
    let (lib, run, _) = paged_run(Duration::ZERO);
    let pdf = lib.p("W\\pruefordnung.pdf");
    assert_eq!(
        amounts(&run, &pdf, "parsing"),
        [None, Some((1, 4)), Some((2, 4)), Some((3, 4)), Some((4, 4))]
    );
    assert!(
        amounts(&run, &lib.p("W\\notizen.md"), "parsing")
            .iter()
            .all(Option::is_none)
    );
    for name in ["W\\pruefordnung.pdf", "W\\notizen.md"] {
        let size = std::fs::metadata(lib.p(name)).unwrap().len();
        let path = lib.p(name);
        let sizes: Vec<Option<u64>> = run
            .events
            .iter()
            .filter(|e| e.path == path)
            .map(|e| e.size_bytes)
            .collect();
        assert!(!sizes.is_empty());
        assert!(sizes.iter().all(|s| *s == Some(size)), "{name}: {sizes:?}");
    }
    // A removed document has no size.
    lib.remove("W\\notizen.md");
    let run = lib.sync();
    let removed: Vec<&IngestEvent> = run
        .events
        .iter()
        .filter(|e| matches!(e.status, FileStatus::Removed { .. }))
        .collect();
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].size_bytes, None);
}

/// H58: `Embedding` starts with 0 of all chunks and ends with all of them; between, at
/// most one report per 250 ms. A fast embedder gives just the two, a slow one one per
/// call. The vectors are those of one call over all chunks.
#[test]
fn h58_embedding_reports_its_chunks() {
    let (lib, fast, calls) = paged_run(Duration::ZERO);
    let pdf = lib.p("W\\pruefordnung.pdf");
    let reported = amounts(&fast, &pdf, "embedding");
    let total = reported[0].unwrap().1;
    assert!(
        calls >= 3,
        "several slices: {calls} calls for {total} chunks"
    );
    assert_eq!(reported, [Some((0, total)), Some((total, total))]);

    let (lib, slow, calls) = paged_run(Duration::from_millis(300));
    let reported = amounts(&slow, &lib.p("W\\pruefordnung.pdf"), "embedding");
    let done: Vec<u32> = reported.iter().map(|r| r.unwrap().0).collect();
    assert_eq!(done.first(), Some(&0));
    assert_eq!(done.last(), Some(&total));
    assert!(done.windows(2).all(|w| w[0] < w[1]), "{done:?}");
    // notizen.md has its own calls; the PDF reports after each of its slices.
    assert!(
        done.len() >= 3 && done.len() <= calls + 1,
        "{done:?}, {calls} calls"
    );

    // Every chunk got its vector and is in the index.
    assert!(matches!(
        slow.status(&lib.p("W\\pruefordnung.pdf")),
        Some(FileStatus::Indexed { chunks, .. }) if *chunks == total
    ));
}

/// Reports the pages 1 to 4 of 4 and, at its first call, changes the file while it reads
/// it (F4).
struct ChangingParser {
    inner: PagesParser,
    changed: std::sync::atomic::AtomicBool,
}

#[async_trait]
impl Parser for ChangingParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        self.inner.parse(source, cancel).await
    }

    async fn parse_with_progress(
        &self,
        source: &SourceFile,
        cancel: CancellationToken,
        progress: StageProgressCallback,
    ) -> Result<Document> {
        if !self.changed.swap(true, Ordering::SeqCst) {
            let mut content = std::fs::read(&source.path).unwrap();
            content.extend_from_slice(b" more");
            std::fs::write(&source.path, content).unwrap();
        }
        self.inner
            .parse_with_progress(source, cancel, progress)
            .await
    }
}

/// H57, K74 (exception): a file that changed while it was read is read again, and its
/// pages start again from `Parsing` without an amount and page 1.
#[test]
fn h57_a_file_read_again_counts_its_pages_from_the_start() {
    let lib = Lib::build(
        |p| {
            p.parser = Arc::new(ChangingParser {
                inner: PagesParser(MockParser::new()),
                changed: std::sync::atomic::AtomicBool::new(false),
            })
        },
        |i| i,
    );
    lib.file("W\\pruefordnung.pdf");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    let pdf = lib.p("W\\pruefordnung.pdf");
    assert!(indexed(run.status(&pdf)), "{:?}", run.results);
    let once = [None, Some((1, 4)), Some((2, 4)), Some((3, 4)), Some((4, 4))];
    assert_eq!(amounts(&run, &pdf, "parsing"), [once, once].concat());
}
