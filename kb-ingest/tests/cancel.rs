//! Cancel, dropping and hard cuts (H30 to H33).
#![cfg(windows)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::*;
use futures::future::{Either, select};
use kb_core::*;

/// Hangs a component for one file name, ignoring the cancel token.
#[derive(Default)]
struct Hang {
    name: Mutex<Option<String>>,
    reached: AtomicBool,
}

impl Hang {
    fn on(&self, name: &str) {
        *self.name.lock().unwrap() = Some(name.into());
    }

    fn off(&self) {
        *self.name.lock().unwrap() = None;
    }

    async fn maybe(&self, name: &str) {
        let hang = self.name.lock().unwrap().as_deref() == Some(name);
        if hang {
            self.reached.store(true, Ordering::SeqCst);
            std::future::pending::<()>().await;
        }
    }
}

struct HangParser(Arc<dyn Parser>, Arc<Hang>);

#[async_trait]
impl Parser for HangParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        self.1.maybe(&source.name).await;
        self.0.parse(source, cancel).await
    }
}

struct HangChunker(Arc<dyn Chunker>, Arc<Hang>);

#[async_trait]
impl Chunker for HangChunker {
    async fn chunk(&self, document: &Document) -> Result<Vec<Chunk>> {
        self.1.maybe(&document.source.name).await;
        self.0.chunk(document).await
    }
}

struct HangEmbedder(Arc<dyn Embedder>, Arc<Hang>);

#[async_trait]
impl Embedder for HangEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.0.space()
    }

    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        self.0.embed_query(query).await
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        if let Some(c) = chunks.first() {
            self.1.maybe(&c.provenance.source.name).await;
        }
        self.0.embed_documents(chunks, cancel).await
    }
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    Parser,
    Chunker,
    Embedder,
}

/// Runs a sync on the library and cancels it once `ready` holds; returns the result and
/// the time from the cancel to the return.
fn sync_cancelled_when(
    lib: &Lib,
    mode: SyncMode,
    mut ready: impl FnMut() -> bool,
) -> (Result<Vec<FileResult>>, Duration) {
    let token = CancellationToken::new();
    let kb = Arc::clone(&lib.kb);
    let (progress, scope, cancel) = (lib.progress(), lib.scope_callback(), token.clone());
    lib.clear();
    lib.rt.block_on(async move {
        let sync = Box::pin(kb.sync(progress, scope, mode, cancel));
        let trigger = Box::pin(async {
            while !ready() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            token.cancel();
            Instant::now()
        });
        match select(sync, trigger).await {
            Either::Left((result, _)) => (result, Duration::ZERO),
            Either::Right((at, sync)) => {
                let result = sync.await;
                (result, at.elapsed())
            }
        }
    })
}

/// H30: a run cancelled before it starts changes nothing.
#[test]
fn h30_a_run_cancelled_before_it_starts_changes_nothing() {
    let lib = Lib::new();
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    lib.exclude("W\\fehlt.md");
    let settings = lib.rt.block_on(lib.store.settings()).unwrap();
    let token = CancellationToken::new();
    token.cancel();
    let result = lib.rt.block_on(lib.kb.sync(
        lib.progress(),
        lib.scope_callback(),
        SyncMode::Normal,
        token,
    ));
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(lib.rt.block_on(lib.store.settings()).unwrap(), settings);
    assert!(lib.records().is_empty());
    assert!(lib.index.is_empty());
    assert!(lib.events().is_empty() && lib.scope_events().is_empty());
}

/// H31: a cancel during parser, chunker or embedder that never return ends the run
/// within 500 ms; the file in progress is `Queued` without hash, chunks and content,
/// also when it was indexed before; the next run takes it up.
#[test]
fn h31_a_cancel_inside_a_component_that_never_returns_ends_the_run_at_once() {
    for stage in [Stage::Parser, Stage::Chunker, Stage::Embedder] {
        let hang = Arc::new(Hang::default());
        let h = Arc::clone(&hang);
        let lib = Lib::build(
            move |p| match stage {
                Stage::Parser => p.parser = Arc::new(HangParser(Arc::clone(&p.parser), h)),
                Stage::Chunker => p.chunker = Arc::new(HangChunker(Arc::clone(&p.chunker), h)),
                Stage::Embedder => p.embedder = Arc::new(HangEmbedder(Arc::clone(&p.embedder), h)),
            },
            |i| i,
        );
        for f in FIXTURES {
            lib.file(&format!("W\\{f}"));
        }
        lib.set_watched(&["W"]);
        lib.sync();
        let reference: Vec<DocumentRecord> = lib.records();
        lib.modify("W\\faq.html");
        hang.on("faq.html");
        let (result, latency) = sync_cancelled_when(&lib, SyncMode::Normal, || {
            hang.reached.load(Ordering::SeqCst)
        });
        assert!(
            matches!(result, Err(Error::Cancelled)),
            "{stage:?}: {result:?}"
        );
        assert!(
            latency <= Duration::from_millis(500),
            "{stage:?}: {latency:?}"
        );
        let record = lib.record("W\\faq.html").unwrap();
        assert_eq!(record.status, DocumentStatus::Queued, "{stage:?}");
        assert_eq!(record.content_hash, None);
        assert!(lib.hits_of(&record.id).is_empty());
        assert!(lib.content(&record.id).is_none());
        for before in &reference {
            if before.id != record.id {
                assert_eq!(lib.record_by_id(&before.id).as_ref(), Some(before));
            }
        }
        let ids: Vec<DocumentId> = reference.iter().map(|r| r.id.clone()).collect();
        invariants(&lib, &ids).unwrap();
        hang.off();
        let run = lib.sync();
        assert!(indexed(run.status(&lib.p("W\\faq.html"))), "{stage:?}");
        assert_eq!(run.results.len(), 7);
        assert!(FIXTURES.iter().all(|f| lib.is_indexed(&format!("W\\{f}"))));
        invariants(&lib, &ids).unwrap();
        println!("H31 {stage:?}: cancel to return {latency:?}");
    }
}

/// Creates `count` small files below `dir`, in subfolders of 1,000.
fn many_files(lib: &Lib, dir: &str, count: usize) {
    for i in 0..count {
        let path = lib.p(&format!("{dir}\\teil-{}\\datei-{i}.md", i / 1000));
        if i % 1000 == 0 {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        }
        std::fs::write(path, b"x").unwrap();
    }
}

/// H31: a cancel while 10,000 files are listed ends the run within 500 ms. Slow (the
/// files take some seconds to create).
#[test]
fn h31_a_cancel_while_listing_ten_thousand_files_ends_the_run_at_once_slow() {
    let lib = Lib::new();
    many_files(&lib, "W", 10_000);
    lib.set_watched(&["W"]);
    let start = Instant::now();
    let (result, latency) = sync_cancelled_when(&lib, SyncMode::Normal, || {
        start.elapsed() >= Duration::from_millis(5)
    });
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert!(latency <= Duration::from_millis(500), "{latency:?}");
    println!("H31 listing: cancel to return {latency:?}");
}

/// A file of `bytes` zero bytes, created without writing them.
fn big_file(path: &Path, bytes: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::File::create(path).unwrap().set_len(bytes).unwrap();
}

const BIG: u64 = 512 * 1024 * 1024;

/// H31: a cancel while a file of 512 MB is hashed ends the run within 500 ms; the file
/// is `Queued` without hash.
#[test]
fn h31_a_cancel_while_hashing_512_mb_ends_the_run_at_once() {
    let lib = Lib::new();
    big_file(&lib.p("W\\pruefordnung.pdf"), BIG);
    lib.set_watched(&["W"]);
    // Cancel once the hash has started, not after a fixed time (under load the run may
    // not have reached the file yet).
    let (result, latency) = sync_cancelled_when(&lib, SyncMode::Normal, || {
        lib.ingestor.hashes_started() >= 1
    });
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert!(latency <= Duration::from_millis(500), "{latency:?}");
    assert_eq!(lib.ingestor.hashed_files(), 0, "cancelled while hashing");
    let record = lib.record("W\\pruefordnung.pdf").unwrap();
    assert_eq!(record.status, DocumentStatus::Queued);
    assert_eq!(record.content_hash, None);
    println!("H31 hashing: cancel to return {latency:?}");
}

/// The two large files of the tests on files not yet begun.
const LARGE: [&str; 2] = ["W\\a1.pdf", "W\\a2.pdf"];
/// The indexed small files; `c0.md` is among the four jobs a run keeps open.
const SMALL: [&str; 4] = ["W\\c0.md", "W\\z1.md", "W\\z2.md", "W\\z3.md"];
/// A new file among the four jobs a run keeps open.
const NEW: &str = "W\\b0.md";

/// Two large files of 100 MB and four small files, all indexed; returns the records of
/// the small ones with their number of chunks, and the ids of all.
#[allow(clippy::type_complexity)]
fn large_and_small(lib: &Lib) -> (Vec<(DocumentRecord, usize)>, Vec<DocumentId>) {
    for name in LARGE {
        big_file(&lib.p(name), 100 * 1024 * 1024);
    }
    lib.files(&SMALL);
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let before: Vec<(DocumentRecord, usize)> =
        SMALL.iter().map(|f| record_and_chunks(lib, f)).collect();
    assert!(before.iter().all(|(_, chunks)| *chunks > 0));
    let mut ids: Vec<DocumentId> = lib.records().into_iter().map(|r| r.id).collect();
    ids.push(doc_id(&lib.p(NEW)));
    (before, ids)
}

/// `true` once the second hash since `started` began 50 ms ago or more.
fn second_hash_running(lib: &Lib, started: u64, second: &mut Option<Instant>) -> bool {
    if second.is_none() && lib.ingestor.hashes_started() >= started + 2 {
        *second = Some(Instant::now());
    }
    second.is_some_and(|at| at.elapsed() >= Duration::from_millis(50))
}

/// After the cancel: only the two large files were begun and are `Queued` without hash;
/// the small ones keep record, chunks and content; the new one has no record.
fn only_the_large_ones_were_reset(lib: &Lib, before: &[(DocumentRecord, usize)], started: u64) {
    assert_eq!(
        lib.ingestor.hashes_started() - started,
        2,
        "only the large ones began"
    );
    for (file, (record, chunks)) in SMALL.iter().zip(before) {
        assert_eq!(
            &record_and_chunks(lib, file),
            &(record.clone(), *chunks),
            "{file}"
        );
        assert!(lib.content(&record.id).is_some(), "{file}");
    }
    assert_eq!(lib.record(NEW), None, "the new file was not begun");
    for name in LARGE {
        let record = lib.record(name).unwrap();
        assert_eq!(record.status, DocumentStatus::Queued, "{name}");
        assert_eq!(record.content_hash, None, "{name}");
    }
}

/// H31, F12 ("State after a cancel"): only the files in progress are left in the state
/// after a cancel (R17 of the review). Two large files are hashed; an indexed and a new
/// small file wait for a slot. A full run is cancelled 50 ms after the second hash
/// began. The small ones stay as they were, even though the cancel frees the slots they
/// wait for.
#[test]
fn h31_a_cancel_leaves_files_not_yet_begun_as_they_were() {
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    let (before, ids) = large_and_small(&lib);
    lib.file(NEW);

    let started = lib.ingestor.hashes_started();
    let mut second = None;
    let (result, latency) = sync_cancelled_when(&lib, SyncMode::Full, || {
        second_hash_running(&lib, started, &mut second)
    });
    assert!(matches!(result, Err(Error::Cancelled)), "{result:?}");
    assert!(latency <= Duration::from_millis(500), "{latency:?}");
    only_the_large_ones_were_reset(&lib, &before, started);
    invariants(&lib, &ids).unwrap();
    let run = lib.sync();
    assert_eq!(run.count(|s| matches!(s, FileStatus::Indexed { .. })), 3);
    assert!(SMALL.iter().chain([&NEW]).all(|f| lib.is_indexed(f)));
    println!("H31 files not yet begun: cancel to return {latency:?}");
}

/// The same for `watch`: its first pass hashes the two large files (their time moved)
/// while a changed small file and a new one wait for a slot; then `watch` is cancelled.
/// The changed file keeps its indexed version, the new one gets no record.
#[test]
fn h31_cancelling_watch_leaves_files_not_yet_begun_as_they_were() {
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    let (before, ids) = large_and_small(&lib);
    for name in LARGE {
        let path = lib.p(name);
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified + Duration::from_secs(120))
            .unwrap();
    }
    lib.modify("W\\c0.md");
    lib.file(NEW);

    let started = lib.ingestor.hashes_started();
    let watching = lib.start_watch();
    let mut second = None;
    let limit = Instant::now() + Duration::from_secs(15);
    while !second_hash_running(&lib, started, &mut second) {
        assert!(Instant::now() < limit, "the large files were not hashed");
        std::thread::sleep(Duration::from_millis(1));
    }
    let (result, took) = lib.stop_watch(watching);
    result.unwrap();
    assert!(took <= Duration::from_secs(1), "{took:?}");
    only_the_large_ones_were_reset(&lib, &before, started);
    invariants(&lib, &ids).unwrap();
    let run = lib.sync();
    assert_eq!(run.count(|s| matches!(s, FileStatus::Indexed { .. })), 4);
    println!("H31 watch, files not yet begun: watch ended after {took:?}");
}

/// H32: after the future of `sync` is dropped, no call reaches store or index, no
/// callback runs, no task is left, and the next `sync` works at once.
#[test]
fn h32_dropping_sync_stops_everything_and_the_next_sync_works_slow() {
    let hooks = Arc::new(Hooks::default());
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(
        |p| {
            tracker.wrap(p);
            hooks.wrap(p);
        },
        |i| i,
    );
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    big_file(&lib.p("W\\Gross\\schulung.pptx"), BIG);
    lib.set_watched(&["W"]);
    tracker.close();
    let kb = Arc::clone(&lib.kb);
    let (progress, scope) = (lib.progress(), lib.scope_callback());
    let dropped = lib.rt.block_on(async {
        let sync = kb.sync(progress, scope, SyncMode::Normal, CancellationToken::new());
        tokio::time::timeout(Duration::from_millis(400), sync)
            .await
            .is_err()
    });
    assert!(dropped, "the run was still going");
    let calls = hooks.calls().len();
    let events = lib.events().len();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(hooks.calls().len(), calls, "no call after the drop");
    assert_eq!(lib.events().len(), events, "no callback after the drop");
    assert_eq!(lib.rt.metrics().num_alive_tasks(), 0, "no task left");

    tracker.open();
    let start = Instant::now();
    let run = lib.sync();
    assert!(start.elapsed() < Duration::from_secs(60));
    assert_eq!(run.results.len(), 8, "{:?}", run.results);
    assert!(FIXTURES.iter().all(|f| lib.is_indexed(&format!("W\\{f}"))));
    invariants(&lib, &[]).unwrap();
}

/// H32: the same for `watch`.
#[test]
fn h32_dropping_watch_stops_everything_and_the_next_sync_works() {
    let hooks = Arc::new(Hooks::default());
    let tracker = Arc::new(Tracker::default());
    let lib = Lib::build(
        |p| {
            tracker.wrap(p);
            hooks.wrap(p);
        },
        |i| i.with_quiet_period(Duration::from_millis(100)),
    );
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    tracker.close();
    let ingestor = Arc::clone(&lib.ingestor);
    let (progress, scope) = (lib.progress(), lib.scope_callback());
    lib.rt.block_on(async {
        let watch = ingestor.watch(progress, scope, CancellationToken::new());
        assert!(
            tokio::time::timeout(Duration::from_millis(400), watch)
                .await
                .is_err()
        );
    });
    let calls = hooks.calls().len();
    let events = lib.events().len();
    // Changes after the drop reach no one.
    lib.file("W\\neu\\faq.html");
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(hooks.calls().len(), calls);
    assert_eq!(lib.events().len(), events);
    assert_eq!(lib.rt.metrics().num_alive_tasks(), 0);
    tracker.open();
    let start = Instant::now();
    let run = lib.sync();
    assert!(start.elapsed() < Duration::from_secs(5));
    assert_eq!(run.results.len(), 8);
}

// ---------------------------------------------------------------- hard cuts (H33)

/// A kind of write: its name and which calls are of it.
type Write = (&'static str, fn(&Call) -> bool);

const WRITES: [Write; 6] = [
    ("upsert_document", |c| matches!(c, Call::Upsert(..))),
    ("Store::delete_document", |c| {
        matches!(c, Call::StoreDelete(_))
    }),
    ("save_content", |c| matches!(c, Call::SaveContent(_))),
    ("update_settings", |c| matches!(c, Call::UpdateSettings)),
    ("Index::add", |c| matches!(c, Call::IndexAdd(_))),
    ("Index::delete_document", |c| {
        matches!(c, Call::IndexDelete(_))
    }),
];

const START: [&str; 5] = [
    "W\\a.pdf",
    "W\\b.md",
    "W\\alt.docx",
    "W\\weg.md",
    "W\\c.html",
];

/// The library before the cut run: five files indexed; then a new file, a changed one,
/// a vanished one, an excluded one, a failing one and a stale exclusion.
fn scenario(hooks: &Arc<Hooks>) -> Lib {
    let lib = Lib::build(
        |p| {
            p.parser = Arc::new(FormatParser::new());
            hooks.wrap(p);
        },
        |i| i,
    );
    lib.write("W\\a.pdf", b"fixture:pruefordnung.pdf");
    lib.files(&START[1..]);
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    lib.write("W\\neu.pptx", b"fixture:schulung.pptx");
    lib.file("W\\kaputt.md");
    lib.write("W\\b.md", b"fixture:budget.xlsx");
    lib.remove("W\\weg.md");
    lib.exclude("W\\alt.docx");
    lib.exclude("W\\nie-da.md");
    hooks.reset_calls();
    lib
}

/// Every id the scenario can give.
fn scenario_ids(lib: &Lib) -> Vec<DocumentId> {
    [
        "W\\a.pdf",
        "W\\b.md",
        "W\\alt.docx",
        "W\\weg.md",
        "W\\c.html",
        "W\\neu.pptx",
        "W\\kaputt.md",
    ]
    .iter()
    .map(|r| doc_id(&lib.p(r)))
    .collect()
}

/// The library in a form that does not depend on the test folder.
fn state(lib: &Lib) -> Vec<String> {
    let root = lib.root.clone();
    let rel = |p: &PathBuf| p.strip_prefix(&root).unwrap().display().to_string();
    let mut lines: Vec<String> = lib
        .records()
        .into_iter()
        .map(|r| {
            let status = match &r.status {
                DocumentStatus::Indexed { chunks } => format!("indexed {chunks}"),
                DocumentStatus::Queued => "queued".into(),
                DocumentStatus::Failed { kind, .. } => format!("failed {kind:?}"),
            };
            let content = lib.content(&r.id).map(|d| d.source.content_hash);
            format!(
                "{} {} {status} hash={:?} content={:?} hits={} id-ok={}",
                rel(&r.path),
                r.format.extension_hint(),
                r.content_hash,
                content,
                lib.hits_of(&r.id).len(),
                r.id == doc_id(&r.path),
            )
        })
        .collect();
    lines.sort();
    let settings = lib.rt.block_on(lib.store.settings()).unwrap();
    lines.push(format!(
        "watched {:?} excluded {:?}",
        settings
            .watched_folders
            .iter()
            .map(&rel)
            .collect::<Vec<_>>(),
        settings.excluded.iter().map(&rel).collect::<Vec<_>>()
    ));
    lines
}

trait Hint {
    fn extension_hint(&self) -> String;
}

impl Hint for DocumentFormat {
    fn extension_hint(&self) -> String {
        format!("{self:?}")
    }
}

/// Runs a sync until the cut is reached and drops it there; `false` if the run ended
/// without reaching the cut.
fn run_until_cut(lib: &Lib, hooks: &Arc<Hooks>) -> bool {
    let kb = Arc::clone(&lib.kb);
    let (progress, scope) = (lib.progress(), lib.scope_callback());
    let hooks = Arc::clone(hooks);
    lib.rt.block_on(async move {
        let sync = Box::pin(kb.sync(progress, scope, SyncMode::Normal, CancellationToken::new()));
        let cut = Box::pin(async {
            while !hooks.cut_hit.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        });
        matches!(select(sync, cut).await, Either::Right(_))
    })
}

/// H33: a run cut off before and after every write keeps I1 to I3, and a new ingestor
/// brings the library to the state of a run without a cut.
#[test]
fn h33_a_hard_cut_at_every_write_leaves_no_half_state() {
    // The run without a cut: the reference and the number of writes of each kind.
    let hooks = Arc::new(Hooks::default());
    let reference = scenario(&hooks);
    reference.sync();
    let expected = state(&reference);
    let counts: Vec<usize> = WRITES
        .iter()
        .map(|(_, m)| hooks.calls().iter().filter(|c| m(c)).count())
        .collect();
    println!(
        "H33 writes of the run: {:?}",
        WRITES.iter().map(|w| w.0).zip(&counts).collect::<Vec<_>>()
    );
    let mut cuts = 0;
    for ((name, matches), count) in WRITES.iter().zip(counts) {
        assert!(count > 0, "{name} is written in the run");
        for k in 1..=count {
            for after in [false, true] {
                let hooks = Arc::new(Hooks::default());
                let lib = scenario(&hooks);
                let watched = lib
                    .rt
                    .block_on(lib.store.settings())
                    .unwrap()
                    .watched_folders;
                hooks.set_cut(Cut {
                    matches: *matches,
                    k,
                    after,
                });
                let label = format!("{name} #{k} {}", if after { "after" } else { "before" });
                assert!(run_until_cut(&lib, &hooks), "{label}: cut not reached");
                invariants(&lib, &scenario_ids(&lib)).unwrap_or_else(|e| panic!("{label}: {e}"));
                let now = lib
                    .rt
                    .block_on(lib.store.settings())
                    .unwrap()
                    .watched_folders;
                assert_eq!(now, watched, "{label}: I3");
                let recovered = lib.sibling(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
                recovered.sync();
                assert_eq!(state(&recovered), expected, "{label}: recovery");
                cuts += 1;
            }
        }
    }
    println!("H33: {cuts} cuts");
}

/// The record of `rel` with its number of chunks in the index.
fn record_and_chunks(lib: &Lib, rel: &str) -> (DocumentRecord, usize) {
    let record = lib.record(rel).unwrap();
    let chunks = lib.hits_of(&record.id).len();
    (record, chunks)
}

/// H33, F3: a cut while the file in progress is cleaned up after a cancel (a full run
/// cancelled while it hashes an indexed file, cut right after `Index::delete_document`)
/// leaves no record `Indexed` without its chunks, and a new ingestor heals the library.
#[test]
fn h33_a_cut_while_cleaning_up_after_a_cancel_leaves_no_indexed_record_without_chunks() {
    let hooks = Arc::new(Hooks::default());
    let lib = hooked_lib(&hooks, |i| i);
    big_file(&lib.p("W\\pruefordnung.pdf"), 200 * 1024 * 1024);
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let (expected, chunks) = record_and_chunks(&lib, "W\\pruefordnung.pdf");
    assert!(chunks > 0);

    hooks.set_cut(Cut {
        matches: |c| matches!(c, Call::IndexDelete(_)),
        k: 1,
        after: true,
    });
    let token = CancellationToken::new();
    let kb = Arc::clone(&lib.kb);
    let (progress, scope, cancel) = (lib.progress(), lib.scope_callback(), token.clone());
    let ingestor = Arc::clone(&lib.ingestor);
    let cut = Arc::clone(&hooks);
    let dropped = lib.rt.block_on(async move {
        let sync = Box::pin(kb.sync(progress, scope, SyncMode::Full, cancel));
        let trigger = Box::pin(async {
            // The second hash of the file: the full run is hashing it.
            while ingestor.hashes_started() < 2 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
            token.cancel();
            while !cut.cut_hit.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        });
        matches!(select(sync, trigger).await, Either::Right(_))
    });
    assert!(dropped, "the cut was not reached");
    assert_eq!(lib.ingestor.hashed_files(), 1, "cancelled while hashing");
    invariants(&lib, std::slice::from_ref(&expected.id)).unwrap();
    let record = lib.record("W\\pruefordnung.pdf").unwrap();
    assert_eq!(record.status, DocumentStatus::Queued);
    assert_eq!(record.content_hash, None);

    let healed = lib.sibling(|_| {}, |i| i);
    assert!(indexed(healed.sync().status(&lib.p("W\\pruefordnung.pdf"))));
    invariants(&healed, std::slice::from_ref(&expected.id)).unwrap();
    let (record, now) = record_and_chunks(&healed, "W\\pruefordnung.pdf");
    assert_eq!((record, now), (expected, chunks));
}

/// H33, F3: a full disk while an unchanged file gets its new size and time (and while
/// cleaning up) ends the call but leaves the indexed record with all its chunks; once
/// the store works again, the library is whole.
#[test]
fn h33_a_full_disk_while_updating_size_and_time_keeps_the_chunks_of_the_indexed_record() {
    let hooks = Arc::new(Hooks::default());
    let lib = hooked_lib(&hooks, |i| i);
    lib.file("W\\faq.html");
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let (expected, chunks) = record_and_chunks(&lib, "W\\faq.html");
    assert!(chunks > 0);
    // Same content, another modification time: the hash decides, the record takes the
    // new time.
    let path = lib.p("W\\faq.html");
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(modified + Duration::from_secs(120))
        .unwrap();

    hooks.set(|c| match c {
        Call::Upsert(..) | Call::StoreDelete(_) => Err(Error::StorageFull("disk full".into())),
        _ => Ok(()),
    });
    let result = lib.try_sync(SyncMode::Normal);
    assert!(matches!(result, Err(Error::StorageFull(_))), "{result:?}");
    invariants(&lib, std::slice::from_ref(&expected.id)).unwrap();
    let (record, now) = record_and_chunks(&lib, "W\\faq.html");
    assert_eq!((&record, now), (&expected, chunks), "untouched");

    hooks.clear();
    for mode in [SyncMode::Normal, SyncMode::Full] {
        let healed = lib.sibling(|_| {}, |i| i);
        assert!(unchanged(healed.sync_with(mode).status(&path)), "{mode:?}");
        invariants(&healed, std::slice::from_ref(&expected.id)).unwrap();
        let (record, now) = record_and_chunks(&healed, "W\\faq.html");
        assert_eq!(now, chunks, "{mode:?}");
        assert!(matches!(record.status, DocumentStatus::Indexed { .. }));
    }
}
