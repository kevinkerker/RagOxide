//! Step 4 and 5 over real files: records, the shortcut, full runs, resuming, failures of
//! single files and errors of the call (H14 to H24).

mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use common::*;
use kb_core::mock::MockParser;
use kb_core::*;
use kb_ingest::FileIngestor;

fn hash_of(path: &Path) -> String {
    content_hash(fs::File::open(path).unwrap()).unwrap()
}

fn mtime(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn set_mtime(path: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

fn failed_kind(status: Option<&FileStatus>) -> Option<ErrorKind> {
    match status {
        Some(FileStatus::Failed { kind, .. }) => Some(*kind),
        _ => None,
    }
}

fn format_lib(hooks: &Arc<Hooks>) -> Lib {
    Lib::build(
        |parts| {
            parts.parser = Arc::new(FormatParser::new());
            hooks.wrap(parts);
        },
        |i| i,
    )
}

/// H14: the record of a new file, its content and chunks.
#[test]
fn h14_a_new_file_gets_a_full_record_its_content_and_its_chunks() {
    let lib = Lib::new();
    lib.file("W\\pruefordnung.pdf");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    let path = lib.p("W\\pruefordnung.pdf");
    let record = lib.record("W\\pruefordnung.pdf").unwrap();
    let digest = content_hash(key(&path).as_bytes()).unwrap();
    assert_eq!(record.id, DocumentId::new(format!("doc-{}", &digest[..16])));
    assert_eq!(record.path, path);
    assert_eq!(record.format, DocumentFormat::Pdf);
    assert_eq!(record.content_hash, Some(hash_of(&path)));
    let meta = fs::metadata(&path).unwrap();
    assert_eq!(record.size_bytes, Some(meta.len()));
    assert_eq!(
        record.modified_at,
        Some(Timestamp::from_system_time(meta.modified().unwrap()))
    );
    let DocumentStatus::Indexed { chunks } = record.status else {
        panic!("{:?}", record.status);
    };
    assert!(chunks > 0);
    assert_eq!(
        run.status(&path),
        Some(&FileStatus::Indexed {
            document_id: record.id.clone(),
            chunks
        })
    );
    let source = SourceFile::new(record.id.clone(), &path, hash_of(&path)).unwrap();
    let parsed = lib
        .rt
        .block_on(MockParser::new().parse(&source, CancellationToken::new()))
        .unwrap();
    assert_eq!(record.title, parsed.title);
    assert_eq!(lib.content(&record.id), Some(parsed));
    let hits = lib.hits_of(&record.id);
    assert_eq!(hits.len(), chunks as usize);
    assert!(hits.iter().all(|h| h.chunk.provenance.source == source));
}

/// A chunker that finds no text in any document.
struct EmptyChunker;

#[async_trait]
impl Chunker for EmptyChunker {
    async fn chunk(&self, _document: &Document) -> Result<Vec<Chunk>> {
        Ok(Vec::new())
    }
}

/// H14: a document without text is indexed with no chunks and its content stored.
#[test]
fn h14_a_document_without_text_is_indexed_with_zero_chunks() {
    let lib = Lib::build(|p| p.chunker = Arc::new(EmptyChunker), |i| i);
    lib.file("W\\faq.html");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    let record = lib.record("W\\faq.html").unwrap();
    assert_eq!(record.status, DocumentStatus::Indexed { chunks: 0 });
    assert!(matches!(
        run.status(&lib.p("W\\faq.html")),
        Some(FileStatus::Indexed { chunks: 0, .. })
    ));
    assert!(lib.content(&record.id).is_some());
}

/// H14: an id taken by another path leaves that record alone and fails the new file
/// without a record of its own.
#[test]
fn h14_a_taken_document_id_fails_the_new_file_and_leaves_the_other_record() {
    let lib = Lib::build(
        |_| {},
        |i: FileIngestor| i.with_document_ids(|_| DocumentId::new("doc-same")),
    );
    lib.file("W\\faq.html");
    lib.set_watched(&["W"]);
    lib.sync();
    let before = lib.record("W\\faq.html").unwrap();
    let chunks = lib.hits_of(&before.id).len();
    lib.file("W\\notizen.md");
    let run = lib.sync();
    let status = run.status(&lib.p("W\\notizen.md"));
    assert_eq!(
        failed_kind(status),
        Some(ErrorKind::InvalidInput),
        "{status:?}"
    );
    let failed_events: Vec<&IngestEvent> = run
        .events
        .iter()
        .filter(|e| e.path == lib.p("W\\notizen.md"))
        .collect();
    assert!(matches!(
        failed_events.last().map(|e| &e.status),
        Some(FileStatus::Failed {
            kind: ErrorKind::InvalidInput,
            ..
        })
    ));
    assert!(lib.record("W\\notizen.md").is_none());
    assert_eq!(lib.record("W\\faq.html").unwrap(), before);
    assert_eq!(lib.hits_of(&before.id).len(), chunks);
    assert_eq!(
        lib.content(&before.id).unwrap().source.path,
        lib.p("W\\faq.html")
    );
}

/// H15: unchanged size and time skip hashing; otherwise the hash decides, without a
/// component call; the shortcut needs equal size too.
#[test]
fn h15_unchanged_size_and_time_skip_hashing_otherwise_the_hash_decides() {
    let hooks = Arc::new(Hooks::default());
    let lib = hooked_lib(&hooks, |i| i);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    lib.sync();
    let hashed = lib.ingestor.hashed_files();
    assert_eq!(hashed, 7);
    hooks.reset_calls();
    let run = lib.sync();
    assert_eq!(run.count(|s| matches!(s, FileStatus::Unchanged { .. })), 7);
    assert_eq!(lib.ingestor.hashed_files(), hashed, "nothing hashed");
    assert!(hooks.pipeline_calls().is_empty());

    // New time, same content: hashed, unchanged, the record takes the new time.
    let path = lib.p("W\\faq.html");
    let later = mtime(&path) + Duration::from_secs(60);
    set_mtime(&path, later);
    hooks.reset_calls();
    let run = lib.sync();
    assert!(unchanged(run.status(&path)));
    assert_eq!(lib.ingestor.hashed_files(), hashed + 1);
    assert!(hooks.pipeline_calls().is_empty(), "{:?}", hooks.calls());
    assert_eq!(
        lib.record("W\\faq.html").unwrap().modified_at,
        Some(Timestamp::from_system_time(later))
    );

    // Other size, same time: not the shortcut.
    let path = lib.p("W\\notizen.md");
    let time = mtime(&path);
    lib.modify("W\\notizen.md");
    set_mtime(&path, time);
    let run = lib.sync();
    assert!(indexed(run.status(&path)), "{:?}", run.results);
}

/// H15: only an `Indexed` record can give `Unchanged`.
#[test]
fn h15_unchanged_requires_an_indexed_record() {
    let lib = Lib::new();
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    lib.sync();
    let mut queued = lib.record("W\\faq.html").unwrap();
    queued.status = DocumentStatus::Queued;
    lib.rt.block_on(lib.store.upsert_document(&queued)).unwrap();
    let mut failed = lib.record("W\\notizen.md").unwrap();
    failed.status = DocumentStatus::Failed {
        kind: ErrorKind::Parse,
        message: "earlier".into(),
    };
    lib.rt.block_on(lib.store.upsert_document(&failed)).unwrap();
    let run = lib.sync_with(SyncMode::RetryFailed);
    assert!(
        indexed(run.status(&lib.p("W\\faq.html"))),
        "{:?}",
        run.results
    );
    assert!(
        indexed(run.status(&lib.p("W\\notizen.md"))),
        "{:?}",
        run.results
    );
}

/// H16: a changed file keeps its id and has only the chunks and content of the new
/// version, also when it has fewer chunks.
#[test]
fn h16_a_changed_file_replaces_all_its_old_chunks_and_content() {
    let hooks = Arc::new(Hooks::default());
    let lib = format_lib(&hooks);
    lib.write("W\\bericht.pdf", b"fixture:pruefordnung.pdf");
    lib.set_watched(&["W"]);
    lib.sync();
    let before = lib.record("W\\bericht.pdf").unwrap();
    let DocumentStatus::Indexed { chunks: many } = before.status else {
        panic!()
    };
    lib.write("W\\bericht.pdf", b"fixture:faq.html");
    let run = lib.sync();
    let after = lib.record("W\\bericht.pdf").unwrap();
    let DocumentStatus::Indexed { chunks: few } = after.status else {
        panic!("{:?}", run.results)
    };
    assert!(few < many, "{few} < {many}");
    assert_eq!(after.id, before.id);
    let hash = hash_of(&lib.p("W\\bericht.pdf"));
    let hits = lib.hits_of(&after.id);
    assert_eq!(hits.len(), few as usize);
    assert!(
        hits.iter()
            .all(|h| h.chunk.provenance.source.content_hash == hash)
    );
    let mut ordinals: Vec<ChunkId> = hits.iter().map(|h| h.chunk.id.clone()).collect();
    ordinals.sort_by_key(|c| c.to_string());
    let mut expected: Vec<ChunkId> = (0..few).map(|o| ChunkId::new(&after.id, o)).collect();
    expected.sort_by_key(|c| c.to_string());
    assert_eq!(ordinals, expected, "no chunk of the old version");
    assert_eq!(lib.content(&after.id).unwrap().source.content_hash, hash);
    assert_eq!(lib.library().len(), 1);
}

/// H17: a full run hashes every file and processes only the changed ones; a change
/// with equal size and a reset time is found only by it.
#[test]
fn h17_a_full_run_compares_every_file_by_content() {
    let hooks = Arc::new(Hooks::default());
    let lib = hooked_lib(&hooks, |i| i);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    lib.sync();
    let path = lib.p("W\\faq.html");
    let time = mtime(&path);
    let mut content = fs::read(&path).unwrap();
    content[0] ^= 0x20;
    fs::write(&path, &content).unwrap();
    set_mtime(&path, time);

    let run = lib.sync();
    assert!(
        unchanged(run.status(&path)),
        "a normal run trusts size and time"
    );
    let hashed = lib.ingestor.hashed_files();
    hooks.reset_calls();
    let run = lib.sync_with(SyncMode::Full);
    assert_eq!(lib.ingestor.hashed_files(), hashed + 7);
    assert!(indexed(run.status(&path)));
    assert_eq!(run.count(|s| matches!(s, FileStatus::Unchanged { .. })), 6);
    let parsed: Vec<Call> = hooks
        .pipeline_calls()
        .into_iter()
        .filter(|c| matches!(c, Call::Parse(_)))
        .collect();
    assert_eq!(parsed, vec![Call::Parse("faq.html".into())]);
    assert_eq!(
        lib.record("W\\faq.html").unwrap().content_hash,
        Some(hash_of(&path))
    );
}

/// H18: records left in `Queued` are processed by the next run, also with equal size
/// and time.
#[test]
fn h18_queued_records_are_resumed_by_the_next_run() {
    let lib = Lib::new();
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    lib.sync();
    let mut record = lib.record("W\\faq.html").unwrap();
    lib.rt
        .block_on(lib.index.delete_document(&record.id))
        .unwrap();
    record.status = DocumentStatus::Queued;
    record.content_hash = None;
    lib.rt.block_on(lib.store.upsert_document(&record)).unwrap();
    let run = lib.sync();
    assert!(
        indexed(run.status(&lib.p("W\\faq.html"))),
        "{:?}",
        run.results
    );
    assert!(unchanged(run.status(&lib.p("W\\notizen.md"))));
    assert!(!lib.hits_of(&record.id).is_empty());
}

/// H18: a library whose records are all `Queued` over an empty index is read again
/// with the same ids and without a second record.
#[test]
fn h18_a_rebuild_reads_every_document_again_with_its_id() {
    let lib = Lib::new();
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    lib.sync();
    let mut ids: Vec<DocumentId> = Vec::new();
    for mut record in lib.records() {
        lib.rt
            .block_on(lib.index.delete_document(&record.id))
            .unwrap();
        record.status = DocumentStatus::Queued;
        record.content_hash = None;
        lib.rt.block_on(lib.store.upsert_document(&record)).unwrap();
        ids.push(record.id);
    }
    assert!(lib.index.is_empty());
    let run = lib.sync();
    assert!(
        run.all_indexed() && run.results.len() == 7,
        "{:?}",
        run.results
    );
    let mut after: Vec<DocumentId> = lib.records().into_iter().map(|r| r.id).collect();
    after.sort();
    ids.sort();
    assert_eq!(after, ids);
    invariants(&lib, &ids).unwrap();
}

/// H19: one record per path over every flow of a document, with a store that rejects
/// a new id for a taken path (the `MockStore` does, K42); a case-only rename keeps the
/// record and its id.
#[test]
fn h19_one_record_per_path_over_every_flow_and_a_case_only_rename_keeps_it() {
    let hooks = Arc::new(Hooks::default());
    let lib = format_lib(&hooks);
    lib.file("W\\faq.html");
    lib.set_watched(&["W"]);
    let id = |lib: &Lib| lib.records().into_iter().map(|r| r.id).collect::<Vec<_>>();
    assert!(lib.sync().all_indexed());
    let first = id(&lib);
    assert_eq!(first.len(), 1);
    lib.modify("W\\faq.html");
    assert!(lib.sync().all_indexed());
    hooks.set(|c| match c {
        Call::Parse(_) => Err(Error::Parse("broken".into())),
        _ => Ok(()),
    });
    lib.modify("W\\faq.html");
    lib.sync();
    hooks.clear();
    assert!(lib.sync_with(SyncMode::RetryFailed).all_indexed());
    assert!(lib.sync_with(SyncMode::Full).results.len() == 1);
    assert_eq!(id(&lib), first);

    // Case-only rename.
    fs::rename(lib.p("W\\faq.html"), lib.p("W\\FAQ.html")).unwrap();
    let run = lib.sync();
    assert_eq!(run.results.len(), 1, "{:?}", run.results);
    assert!(!matches!(run.results[0].status, FileStatus::Failed { .. }));
    assert_eq!(id(&lib), first);
    lib.modify("W\\FAQ.html");
    assert!(lib.sync().all_indexed());
    assert_eq!(id(&lib), first);
    // Removed and back.
    lib.remove("W\\FAQ.html");
    lib.sync();
    lib.file("W\\faq.html");
    assert!(lib.sync().all_indexed());
    assert_eq!(id(&lib), first);
}

/// H20: a failing file among ten that work; a failure also takes the chunks and content
/// of an earlier version and keeps size and time of the attempt.
#[test]
fn h20_a_failing_file_stops_nothing_and_loses_its_old_version() {
    let hooks = Arc::new(Hooks::default());
    let lib = hooked_lib(&hooks, |i| i);
    for f in FIXTURES {
        lib.file(&format!("A\\{f}"));
    }
    lib.files(&[
        "B\\faq.html",
        "B\\notizen.md",
        "B\\budget.xlsx",
        "A\\kaputt.md",
    ]);
    lib.set_watched(&["A", "B"]);
    let run = lib.sync();
    assert_eq!(run.results.len(), 11);
    assert_eq!(run.count(|s| matches!(s, FileStatus::Indexed { .. })), 10);
    let bad = lib.record("A\\kaputt.md").unwrap();
    assert!(matches!(
        bad.status,
        DocumentStatus::Failed {
            kind: ErrorKind::Parse,
            ..
        }
    ));
    assert_eq!(bad.content_hash, None);

    let id = lib.record("A\\faq.html").unwrap().id;
    hooks.set(|c| match c {
        Call::Parse(n) if n == "faq.html" => Err(Error::Parse("broken now".into())),
        _ => Ok(()),
    });
    lib.modify("A\\faq.html");
    let run = lib.sync();
    assert_eq!(
        failed_kind(run.status(&lib.p("A\\faq.html"))),
        Some(ErrorKind::Parse)
    );
    assert_eq!(failed_kind(run.status(&lib.p("B\\faq.html"))), None);
    let record = lib.record("A\\faq.html").unwrap();
    let meta = fs::metadata(lib.p("A\\faq.html")).unwrap();
    assert_eq!(record.size_bytes, Some(meta.len()));
    assert_eq!(
        record.modified_at,
        Some(Timestamp::from_system_time(meta.modified().unwrap()))
    );
    assert_eq!(record.content_hash, None);
    assert!(lib.hits_of(&id).is_empty());
    assert!(lib.content(&id).is_none());
}

/// H21: a failed file is retried when changed, after an I/O error, with `RetryFailed`
/// or `Full`; otherwise it takes no part.
#[test]
fn h21_a_failed_file_is_retried_only_when_changed_after_io_or_when_asked() {
    let hooks = Arc::new(Hooks::default());
    let lib = format_lib(&hooks);
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.files(&["W\\kaputt.md", "W\\io.md"]);
    hooks.set(|c| match c {
        Call::Parse(n) if n == "io.md" => Err(Error::Io(std::io::Error::other("disk hiccup"))),
        _ => Ok(()),
    });
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(
        failed_kind(run.status(&lib.p("W\\kaputt.md"))),
        Some(ErrorKind::Parse)
    );
    assert_eq!(
        failed_kind(run.status(&lib.p("W\\io.md"))),
        Some(ErrorKind::Io)
    );

    // Not changed: kaputt.md takes no part, io.md is tried again.
    hooks.reset_calls();
    let run = lib.sync();
    let kaputt = lib.key("W\\kaputt.md");
    assert!(!run.mentioned().contains(&kaputt));
    assert!(!hooks.calls().contains(&Call::Parse("kaputt.md".into())));
    assert_eq!(
        failed_kind(run.status(&lib.p("W\\io.md"))),
        Some(ErrorKind::Io)
    );
    assert!(hooks.calls().contains(&Call::Parse("io.md".into())));
    hooks.clear();

    // RetryFailed: both failed ones, no other file hashed.
    let hashed = lib.ingestor.hashed_files();
    let run = lib.sync_with(SyncMode::RetryFailed);
    assert!(run.mentioned().contains(&kaputt));
    assert!(indexed(run.status(&lib.p("W\\io.md"))));
    assert_eq!(lib.ingestor.hashed_files(), hashed + 2);

    // Full and changed.
    let run = lib.sync_with(SyncMode::Full);
    assert_eq!(
        failed_kind(run.status(&lib.p("W\\kaputt.md"))),
        Some(ErrorKind::Parse)
    );
    assert!(!lib.sync().mentioned().contains(&kaputt));
    lib.modify("W\\kaputt.md");
    assert!(lib.sync().mentioned().contains(&kaputt));
}

/// One file in a test folder with every component hooked.
fn single(hooks: &Arc<Hooks>) -> Lib {
    let lib = hooked_lib(hooks, |i| i);
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    lib
}

/// H22: errors of parser, chunker and embedder fail the file; a wrong number of vectors
/// is a failure of the model.
#[test]
fn h22_errors_of_parser_chunker_and_embedder_fail_only_the_file() {
    for (call, kind) in [
        (Call::Parse("faq.html".into()), ErrorKind::Parse),
        (Call::Chunk("faq.html".into()), ErrorKind::Chunk),
        (Call::Embed("faq.html".into()), ErrorKind::Model),
    ] {
        let hooks = Arc::new(Hooks::default());
        let lib = single(&hooks);
        let target = call.clone();
        hooks.set(move |c| {
            if *c == target {
                Err(match c {
                    Call::Parse(_) => Error::Parse("no".into()),
                    Call::Chunk(_) => Error::Chunk("no".into()),
                    _ => Error::Model("no".into()),
                })
            } else {
                Ok(())
            }
        });
        let run = lib.sync();
        assert_eq!(failed_kind(run.status(&lib.p("W\\faq.html"))), Some(kind));
        assert!(indexed(run.status(&lib.p("W\\notizen.md"))));
    }
    let hooks = Arc::new(Hooks::default());
    let lib = single(&hooks);
    hooks.drop_vector.store(true, Ordering::SeqCst);
    let run = lib.sync();
    let Some(FileStatus::Failed { kind, message }) = run.status(&lib.p("W\\faq.html")) else {
        panic!("{:?}", run.results)
    };
    assert_eq!(*kind, ErrorKind::Model);
    assert!(
        message.contains("vectors") && message.contains("faq.html"),
        "{message}"
    );
}

/// H22: errors of index and store end the call; the file in progress is left `Queued`
/// without hash, where the store still works.
#[test]
fn h22_errors_of_index_and_store_end_the_call() {
    type Make = fn(&Call) -> Option<Error>;
    let cases: Vec<(&str, Make, ErrorKind, bool)> = vec![
        (
            "index add",
            |c| matches!(c, Call::IndexAdd(_)).then(|| Error::Index("full".into())),
            ErrorKind::Index,
            true,
        ),
        (
            "index delete",
            |c| matches!(c, Call::IndexDelete(_)).then(|| Error::Index("gone".into())),
            ErrorKind::Index,
            false,
        ),
        (
            "save content",
            |c| matches!(c, Call::SaveContent(_)).then(|| Error::Store("locked".into())),
            ErrorKind::Store,
            true,
        ),
        (
            "upsert",
            |c| matches!(c, Call::Upsert(..)).then(|| Error::Store("locked".into())),
            ErrorKind::Store,
            false,
        ),
        (
            "settings",
            |c| matches!(c, Call::Settings).then(|| Error::Store("locked".into())),
            ErrorKind::Store,
            false,
        ),
        (
            "storage full",
            |c| {
                matches!(c, Call::Upsert(_, DocumentStatus::Indexed { .. }))
                    .then(|| Error::StorageFull("disk full".into()))
            },
            ErrorKind::StorageFull,
            true,
        ),
    ];
    for (name, make, kind, queued_after) in cases {
        let hooks = Arc::new(Hooks::default());
        let lib = hooked_lib(&hooks, |i| i);
        lib.file("W\\faq.html");
        lib.set_watched(&["W"]);
        hooks.set(move |c| make(c).map_or(Ok(()), Err));
        let error = lib.try_sync(SyncMode::Normal).expect_err(name);
        assert_eq!(error.kind(), kind, "{name}: {error}");
        if queued_after {
            let record = lib.record("W\\faq.html").expect(name);
            assert_eq!(record.status, DocumentStatus::Queued, "{name}");
            assert_eq!(record.content_hash, None, "{name}");
            assert!(lib.hits_of(&record.id).is_empty(), "{name}");
            assert!(lib.content(&record.id).is_none(), "{name}");
        }
        if let Some(record) = lib.record("W\\faq.html") {
            assert!(
                !matches!(record.status, DocumentStatus::Indexed { .. }),
                "{name}"
            );
            invariants(&lib, &[record.id]).expect(name);
        }
    }
}

/// The small files of the test below that only wait for a slot when `e0.md` fails.
const WAITING: [&str; 4] = ["W\\z0.md", "W\\z1.md", "W\\z2.md", "W\\z3.md"];

/// Record, number of chunks and whether the content is stored.
fn kept(lib: &Lib, rel: &str) -> (DocumentRecord, usize, bool) {
    let record = lib.record(rel).unwrap();
    let chunks = lib.hits_of(&record.id).len();
    let content = lib.content(&record.id).is_some();
    (record, chunks, content)
}

/// The failure of `e0.md` in the tests below: a store error at `upsert`, an index error
/// at `Index::add`.
fn e0_fails(index: bool) -> impl Fn(&Call) -> Result<()> + Send + Sync + 'static {
    move |c| match c {
        Call::Upsert(name, _) if !index && name == "e0.md" => Err(Error::Store("locked".into())),
        Call::IndexAdd(name) if index && name == "e0.md" => Err(Error::Index("full".into())),
        _ => Ok(()),
    }
}

/// H22, F2, F12 (N5 of the third review, S9; NB2 of the fourth): an error of the store or
/// the index at one file ends the call, and files that only waited for a slot at that
/// moment stay as they were. Every write of store and index takes 30 ms and gives up
/// control. A file of 100 MB and `e0.md` hold the two slots; `upsert` for `e0.md` fails
/// with `Store`, or `Index::add` for it with `Index`. The run stops before `e0.md` cleans
/// up and frees its slot, so no waiting file begins.
#[test]
fn h22_a_store_or_index_error_leaves_files_that_only_waited_as_they_were() {
    let hooks = Arc::new(Hooks::default());
    let lib = format_lib(&hooks);
    let large = lib.p("W\\a1.pdf");
    fs::create_dir_all(large.parent().unwrap()).unwrap();
    fs::File::create(&large)
        .unwrap()
        .set_len(100 * 1024 * 1024)
        .unwrap();
    lib.file("W\\e0.md");
    lib.files(&WAITING);
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());
    let before: Vec<_> = WAITING.iter().map(|rel| kept(&lib, rel)).collect();
    assert!(
        before
            .iter()
            .all(|(_, chunks, content)| *chunks > 0 && *content)
    );

    let mut size = 100 * 1024 * 1024;
    for (index, kind) in [(false, ErrorKind::Store), (true, ErrorKind::Index)] {
        for round in 0..3 {
            size += 1;
            fs::OpenOptions::new()
                .write(true)
                .open(&large)
                .unwrap()
                .set_len(size)
                .unwrap();
            lib.modify("W\\e0.md");
            for rel in WAITING {
                lib.modify(rel);
            }
            *hooks.write_delay.lock().unwrap() = Some(Duration::from_millis(30));
            hooks.set(e0_fails(index));
            hooks.reset_calls();
            let started = lib.ingestor.hashes_started();
            let error = lib.try_sync(SyncMode::Normal).expect_err("call error");
            assert_eq!(error.kind(), kind, "{kind:?} round {round}: {error}");
            hooks.clear();
            *hooks.write_delay.lock().unwrap() = None;

            // Only the two files holding a slot began.
            assert_eq!(
                lib.ingestor.hashes_started() - started,
                2,
                "{kind:?} round {round}"
            );
            let touched: Vec<Call> = hooks
                .calls()
                .into_iter()
                .filter(|c| matches!(c, Call::Upsert(name, _) if name.starts_with('z')))
                .collect();
            assert!(touched.is_empty(), "{kind:?} round {round}: {touched:?}");
            for (rel, kept_before) in WAITING.iter().zip(&before) {
                assert_eq!(
                    &kept(&lib, rel),
                    kept_before,
                    "{kind:?} round {round}: {rel}"
                );
            }
        }
    }
}

/// H22, F2 (NB1 of the fourth review): two runs at once on the same job, and `upsert`
/// for `e0.md` fails. Both calls end with `Store`, also the run that made the job and
/// stops at the error while the other one still waits for the job: it gives up its
/// interest, gets `Cancelled` from the queue and takes the error kept by `Halt`. The
/// failing write is held until the second run has joined the job, so the two runs
/// always meet; the second run starts once the first is hashing.
#[test]
fn h22_two_runs_on_one_failing_job_both_end_with_the_error() {
    let hooks = Arc::new(Hooks::default());
    let lib = format_lib(&hooks);
    lib.files(&["W\\e0.md", "W\\z0.md"]);
    lib.set_watched(&["W"]);
    assert!(lib.sync().all_indexed());

    for round in 0..3 {
        lib.modify("W\\e0.md");
        *hooks.write_delay.lock().unwrap() = Some(Duration::from_millis(30));
        hooks.set(e0_fails(false));
        let joined = lib.ingestor.jobs_joined();
        let ingestor = Arc::clone(&lib.ingestor);
        hooks.set_gate(
            |c| matches!(c, Call::Upsert(name, _) if name == "e0.md"),
            move || ingestor.jobs_joined() > joined,
        );
        let started = lib.ingestor.hashes_started();
        let ingestor = Arc::clone(&lib.ingestor);
        let (a, b) = lib.rt.block_on(async move {
            let progress: ProgressCallback = Arc::new(|_| {});
            let scope: ScopeCallback = Arc::new(|_| {});
            futures::join!(
                ingestor.sync(
                    Arc::clone(&progress),
                    Arc::clone(&scope),
                    SyncMode::Normal,
                    CancellationToken::new()
                ),
                async {
                    while ingestor.hashes_started() == started {
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                    ingestor
                        .sync(progress, scope, SyncMode::Normal, CancellationToken::new())
                        .await
                },
            )
        });
        hooks.clear_gate();
        hooks.clear();
        *hooks.write_delay.lock().unwrap() = None;
        assert!(
            lib.ingestor.jobs_joined() > joined,
            "round {round}: the runs did not meet"
        );
        // `e0.md` was hashed once, by the job both runs shared.
        assert_eq!(lib.ingestor.hashes_started() - started, 1, "round {round}");
        for (name, result) in [("first", a), ("second", b)] {
            let error = result.expect_err(name);
            assert_eq!(
                error.kind(),
                ErrorKind::Store,
                "round {round}, {name}: {error}"
            );
        }
    }
}

/// H22: `InvalidInput` from `save_content` or `Index::add` fails only that file.
#[test]
fn h22_invalid_input_from_store_or_index_fails_only_that_file() {
    for index in [false, true] {
        let hooks = Arc::new(Hooks::default());
        let lib = single(&hooks);
        hooks.set(move |c| match c {
            Call::SaveContent(n) if !index && n == "faq.html" => {
                Err(Error::InvalidInput("box not finite".into()))
            }
            Call::IndexAdd(n) if index && n == "faq.html" => {
                Err(Error::InvalidInput("box not finite".into()))
            }
            _ => Ok(()),
        });
        let run = lib.sync();
        assert_eq!(
            failed_kind(run.status(&lib.p("W\\faq.html"))),
            Some(ErrorKind::InvalidInput)
        );
        assert!(indexed(run.status(&lib.p("W\\notizen.md"))));
        let id = lib.record("W\\faq.html").unwrap().id;
        assert!(lib.hits_of(&id).is_empty());
        assert!(lib.content(&id).is_none());
    }
}

/// H22, F2 (ADR 0260): the store rejects the record of a file with `InvalidInput`. The
/// file fails with an event and a result `Failed { InvalidInput }` and keeps no record of
/// its own, like a file whose id is taken; the run goes on, and the file takes part in
/// the next run again. For a new file the first record is rejected; for an indexed file
/// the record `Indexed` at the end, after index and content were written, which go again.
#[test]
fn h22_a_record_rejected_by_the_store_fails_only_that_file() {
    for at_the_end in [false, true] {
        let hooks = Arc::new(Hooks::default());
        let lib = single(&hooks);
        let id = doc_id(&lib.p("W\\faq.html"));
        if at_the_end {
            assert!(lib.sync().all_indexed());
            lib.modify("W\\faq.html");
        }
        hooks.set(move |c| match c {
            Call::Upsert(name, status)
                if name == "faq.html"
                    && (!at_the_end || matches!(status, DocumentStatus::Indexed { .. })) =>
            {
                Err(Error::InvalidInput("record rejected".into()))
            }
            _ => Ok(()),
        });
        for run in 0..2 {
            let outcome = lib
                .try_sync(SyncMode::Normal)
                .unwrap_or_else(|e| panic!("at the end {at_the_end}, run {run}: {e}"));
            assert_eq!(
                failed_kind(outcome.status(&lib.p("W\\faq.html"))),
                Some(ErrorKind::InvalidInput),
                "at the end {at_the_end}, run {run}"
            );
            assert!(
                lib.record("W\\faq.html").is_none(),
                "at the end {at_the_end}"
            );
            assert!(lib.hits_of(&id).is_empty(), "at the end {at_the_end}");
            assert!(lib.content(&id).is_none(), "at the end {at_the_end}");
            assert!(lib.is_indexed("W\\notizen.md"), "at the end {at_the_end}");
            invariants(&lib, &[]).expect("I1, I2");
        }
    }
}

/// H22, F2 (ADR 0260), limit: the store rejects already the record `Queued` of a changed,
/// indexed file. The file fails with `Failed { InvalidInput }`, the run goes on, but the
/// old record `Indexed` keeps its chunks and content: removing them without the step
/// `Queued` would leave chunks without a record or an indexed record without chunks at a
/// cut (I1, I2, F3). ADR 0295 and 0297: the same if only the time changed (case U2 of the
/// review); then the hash is equal and the record to store is the indexed one.
#[test]
fn h22_a_rejected_first_record_of_an_indexed_file_keeps_its_old_version() {
    for only_time in [false, true] {
        let hooks = Arc::new(Hooks::default());
        let lib = single(&hooks);
        let id = doc_id(&lib.p("W\\faq.html"));
        assert!(lib.sync().all_indexed());
        let before = lib.record("W\\faq.html").expect("indexed");
        let hits = lib.hits_of(&id).len();
        assert!(hits > 0);
        if only_time {
            let path = lib.p("W\\faq.html");
            set_mtime(&path, mtime(&path) + Duration::from_secs(60));
        } else {
            lib.modify("W\\faq.html");
        }
        hooks.set(|c| match c {
            Call::Upsert(name, _) if name == "faq.html" => {
                Err(Error::InvalidInput("record rejected".into()))
            }
            _ => Ok(()),
        });
        for run in 0..2 {
            let outcome = lib
                .try_sync(SyncMode::Normal)
                .unwrap_or_else(|e| panic!("only time {only_time}, run {run}: {e}"));
            assert_eq!(
                failed_kind(outcome.status(&lib.p("W\\faq.html"))),
                Some(ErrorKind::InvalidInput),
                "only time {only_time}, run {run}"
            );
            assert_eq!(
                lib.record("W\\faq.html"),
                Some(before.clone()),
                "only time {only_time}, run {run}"
            );
            assert_eq!(lib.hits_of(&id).len(), hits, "only time {only_time}");
            assert!(lib.content(&id).is_some(), "only time {only_time}");
            assert!(lib.is_indexed("W\\notizen.md"), "only time {only_time}");
            invariants(&lib, &[]).expect("I1, I2");
        }
    }
}

/// H22, F2 (ADR 0297, case U1 of the review): a file with a record `Failed` is changed,
/// and the store rejects its first record `Queued`. The old record goes too (it has no
/// chunks and no content); the file ends `Failed { InvalidInput }` without a record, also
/// in the next run.
#[test]
fn h22_a_rejected_record_also_removes_an_old_failed_record() {
    let hooks = Arc::new(Hooks::default());
    let lib = single(&hooks);
    lib.file("W\\kaputt.md");
    let id = doc_id(&lib.p("W\\kaputt.md"));
    let outcome = lib.sync();
    assert_eq!(
        failed_kind(outcome.status(&lib.p("W\\kaputt.md"))),
        Some(ErrorKind::Parse)
    );
    assert!(matches!(
        lib.record("W\\kaputt.md").expect("failed record").status,
        DocumentStatus::Failed {
            kind: ErrorKind::Parse,
            ..
        }
    ));
    lib.modify("W\\kaputt.md");
    hooks.set(|c| match c {
        Call::Upsert(name, DocumentStatus::Queued) if name == "kaputt.md" => {
            Err(Error::InvalidInput("record rejected".into()))
        }
        _ => Ok(()),
    });
    for run in 0..2 {
        let outcome = lib
            .try_sync(SyncMode::Normal)
            .unwrap_or_else(|e| panic!("run {run}: {e}"));
        assert_eq!(
            failed_kind(outcome.status(&lib.p("W\\kaputt.md"))),
            Some(ErrorKind::InvalidInput),
            "run {run}"
        );
        assert!(lib.record("W\\kaputt.md").is_none(), "run {run}");
        assert!(lib.hits_of(&id).is_empty(), "run {run}");
        assert!(lib.content(&id).is_none(), "run {run}");
        assert!(lib.is_indexed("W\\faq.html"), "run {run}");
        assert!(lib.is_indexed("W\\notizen.md"), "run {run}");
        invariants(&lib, &[]).expect("I1, I2");
    }
}

/// H23: a file of 0 bytes, a locked file, a file without read right.
#[test]
fn h23_empty_locked_and_unreadable_files_fail_alone() {
    let lib = Lib::new();
    lib.files(&["W\\notizen.md", "W\\budget.xlsx", "W\\schulung.pptx"]);
    lib.write("W\\faq.html", b"");
    lib.set_watched(&["W"]);
    // Opening without sharing exists only on Windows; elsewhere the file is not locked
    // and is read like any other.
    #[cfg(windows)]
    let _locked = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(lib.p("W\\budget.xlsx"))
            .unwrap()
    };
    #[cfg(windows)]
    let failing = ["W\\budget.xlsx", "W\\schulung.pptx"];
    #[cfg(not(windows))]
    let failing = ["W\\schulung.pptx"];
    lib.deny("W\\schulung.pptx");
    let run = lib.sync();
    assert!(
        indexed(run.status(&lib.p("W\\faq.html"))),
        "{:?}",
        run.results
    );
    assert!(indexed(run.status(&lib.p("W\\notizen.md"))));
    #[cfg(not(windows))]
    assert!(indexed(run.status(&lib.p("W\\budget.xlsx"))));
    for locked in failing {
        let Some(FileStatus::Failed { kind, message }) = run.status(&lib.p(locked)) else {
            panic!("{locked}: {:?}", run.results)
        };
        assert_eq!(*kind, ErrorKind::Io, "{locked}");
        assert!(
            message.contains(&lib.p(locked).display().to_string()),
            "{message}"
        );
    }
}

/// H23, F5: a file that vanishes between listing and reading fails with `NotFound`;
/// the next run removes the record.
#[test]
fn h23_a_file_vanishing_before_it_is_read_fails_with_not_found() {
    let hooks = Arc::new(Hooks::default());
    let lib = hooked_lib(&hooks, |i| i);
    lib.files(&["W\\a\\faq.html", "W\\b\\notizen.md", "W\\c\\budget.xlsx"]);
    lib.set_watched(&["W"]);
    let victim = lib.p("W\\c\\budget.xlsx");
    let gone = victim.clone();
    // The first two files hold both permits; while they are parsed, the third one,
    // already listed, waits and vanishes.
    hooks.set(move |c| {
        if matches!(c, Call::Parse(n) if n != "budget.xlsx") {
            let _ = fs::remove_file(&gone);
        }
        Ok(())
    });
    let run = lib.sync();
    let Some(FileStatus::Failed { kind, message }) = run.status(&victim) else {
        panic!("{:?}", run.results)
    };
    assert_eq!(*kind, ErrorKind::NotFound);
    assert!(message.contains("vanished"), "{message}");
    assert_eq!(run.count(|s| matches!(s, FileStatus::Indexed { .. })), 2);
    hooks.clear();
    let run = lib.sync();
    assert_eq!(run.removed(), lib.keys(&["W\\c\\budget.xlsx"]));
}

/// H23, F4: a file that changes while it is read is processed again; one that keeps
/// changing fails with `Io`.
#[test]
fn h23_a_file_changing_while_it_is_read_is_processed_again_or_fails() {
    let hooks = Arc::new(Hooks::default());
    let lib = hooked_lib(&hooks, |i| i);
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    let faq = lib.p("W\\faq.html");
    let notes = lib.p("W\\notizen.md");
    let changes = Arc::new(AtomicUsize::new(0));
    let (faq2, notes2, counter) = (faq.clone(), notes.clone(), Arc::clone(&changes));
    hooks.set(move |c| {
        let append = |p: &Path| {
            let mut content = fs::read(p).unwrap();
            content.extend_from_slice(b" more");
            fs::write(p, content).unwrap();
        };
        match c {
            // Changes once while the parser reads it.
            Call::Parse(n) if n == "faq.html" && counter.fetch_add(1, Ordering::SeqCst) == 0 => {
                append(&faq2)
            }
            // Changes every time.
            Call::Parse(n) if n == "notizen.md" => append(&notes2),
            _ => {}
        }
        Ok(())
    });
    let run = lib.sync();
    assert!(indexed(run.status(&faq)), "{:?}", run.results);
    assert_eq!(
        lib.record("W\\faq.html").unwrap().content_hash,
        Some(hash_of(&faq)),
        "the hash of the version that was read"
    );
    let Some(FileStatus::Failed { kind, message }) = run.status(&notes) else {
        panic!("{:?}", run.results)
    };
    assert_eq!(*kind, ErrorKind::Io);
    assert!(message.contains("kept changing"), "{message}");
    let parses = hooks
        .calls()
        .iter()
        .filter(|c| **c == Call::Parse("notizen.md".into()))
        .count();
    assert_eq!(parses, 3, "first attempt and two repeats");
}

/// H23, F11: a panic in parser, chunker or embedder fails the file with the kind of
/// that component; the run goes on.
#[test]
fn h23_a_panicking_component_fails_only_the_file() {
    for (target, kind) in [
        (Call::Parse("faq.html".into()), ErrorKind::Parse),
        (Call::Chunk("faq.html".into()), ErrorKind::Chunk),
        (Call::Embed("faq.html".into()), ErrorKind::Model),
    ] {
        let hooks = Arc::new(Hooks::default());
        let lib = single(&hooks);
        let t = target.clone();
        hooks.set(move |c| {
            if *c == t {
                panic!("component bug with SECRET-PAYLOAD");
            }
            Ok(())
        });
        let run = lib.sync();
        let Some(FileStatus::Failed { kind: got, message }) = run.status(&lib.p("W\\faq.html"))
        else {
            panic!("{:?}", run.results)
        };
        assert_eq!(*got, kind);
        assert!(message.contains("panicked"), "{message}");
        assert!(!message.contains("SECRET-PAYLOAD"));
        assert!(indexed(run.status(&lib.p("W\\notizen.md"))));
    }
}

/// H23: relative and empty paths in the settings give no panic and nothing is read
/// from them; other folders are not affected.
#[test]
fn h23_relative_and_empty_paths_in_the_settings_do_no_harm() {
    let lib = Lib::new();
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    let mut settings = lib.rt.block_on(lib.store.settings()).unwrap();
    settings.watched_folders = vec!["relativ\\ordner".into(), "".into(), lib.p("W"), "W".into()];
    settings.excluded = vec!["".into(), "notizen.md".into()];
    lib.rt.block_on(lib.store.save_settings(&settings)).unwrap();
    let run = lib.sync();
    assert_eq!(run.results.len(), 2, "{:?}", run.results);
    assert!(run.all_indexed());
    assert!(run.available().contains(&lib.p("W")));
}

/// H24: texts formed by the ingestor name path and cause and never the content of a
/// file; the file holds a unique string and fails once in every component.
#[test]
fn h24_error_texts_never_contain_file_content() {
    const SECRET: &str = "GEHEIM-7f3a9c-INHALT";
    let failures: Vec<fn(&Call) -> Option<Error>> = vec![
        |c| matches!(c, Call::Parse(_)).then(|| Error::Parse("cannot parse".into())),
        |c| matches!(c, Call::Chunk(_)).then(|| Error::Chunk("cannot chunk".into())),
        |c| matches!(c, Call::Embed(_)).then(|| Error::Model("cannot embed".into())),
        |c| matches!(c, Call::IndexAdd(_)).then(|| Error::InvalidInput("bad box".into())),
        |c| matches!(c, Call::SaveContent(_)).then(|| Error::InvalidInput("bad box".into())),
        |c| matches!(c, Call::IndexAdd(_)).then(|| Error::Index("index broken".into())),
        |c| matches!(c, Call::SaveContent(_)).then(|| Error::Store("store broken".into())),
        |c| matches!(c, Call::Parse(_)).then(|| panic!("parser bug")),
    ];
    let mut checked = 0;
    for (i, failure) in failures.into_iter().enumerate() {
        let hooks = Arc::new(Hooks::default());
        let lib = format_lib(&hooks);
        lib.write("W\\bericht.md", format!("{SECRET}\n{SECRET}").as_bytes());
        lib.set_watched(&["W"]);
        hooks.set(move |c| failure(c).map_or(Ok(()), Err));
        let mut messages = Vec::new();
        match lib.try_sync(SyncMode::Normal) {
            Ok(run) => {
                for r in &run.results {
                    if let FileStatus::Failed { message, .. } = &r.status {
                        messages.push(message.clone());
                    }
                }
            }
            Err(error) => messages.push(error.to_string()),
        }
        for e in lib.events.lock().unwrap().iter() {
            if let FileStatus::Failed { message, .. } = &e.status {
                messages.push(message.clone());
            }
        }
        for record in lib.records() {
            if let DocumentStatus::Failed { message, .. } = record.status {
                messages.push(message);
            }
        }
        assert!(!messages.is_empty(), "case {i}");
        for message in &messages {
            assert!(!message.contains(SECRET), "case {i}: {message}");
        }
        checked += messages.len();
    }
    // The texts formed by the ingestor itself: unreadable file, vector count, panic.
    let hooks = Arc::new(Hooks::default());
    let lib = format_lib(&hooks);
    lib.write("W\\gesperrt.md", SECRET.as_bytes());
    lib.write("W\\vektoren.md", SECRET.as_bytes());
    lib.set_watched(&["W"]);
    // Locked on Windows; elsewhere, where opening without sharing does not exist,
    // without read right.
    #[cfg(windows)]
    let _locked = {
        use std::os::windows::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(lib.p("W\\gesperrt.md"))
            .unwrap()
    };
    #[cfg(not(windows))]
    lib.deny("W\\gesperrt.md");
    hooks.drop_vector.store(true, Ordering::SeqCst);
    let run = lib.sync();
    for name in ["W\\gesperrt.md", "W\\vektoren.md"] {
        let Some(FileStatus::Failed { message, .. }) = run.status(&lib.p(name)) else {
            panic!("{:?}", run.results)
        };
        assert!(
            message.contains(&lib.p(name).display().to_string()),
            "{message}"
        );
        assert!(!message.contains(SECRET));
        checked += 1;
    }
    assert!(checked >= 10);
}
