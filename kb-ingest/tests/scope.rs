//! Steps 1 to 4 over real folders: checking watched folders, dropping exclusions,
//! removing and what is processed (H06 to H13, H42, F6, F7).

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::*;
use kb_core::mock::fixtures::fixture_path;
use kb_core::*;

/// H06, H06-mac: one folder in seven spellings (on macOS: trailing `/`, `.` and `..`,
/// other case, NFD) is checked and reported once, each file once.
#[test]
fn h06_a_folder_in_many_spellings_is_checked_and_read_once() {
    let lib = Lib::new();
    lib.files(&["Ördner\\faq.html", "Ördner\\notizen.md"]);
    let folder = lib.p("Ördner");
    let text = folder.to_str().unwrap().to_owned();
    let lower_drive = format!("{}{}", text[..1].to_lowercase(), &text[1..]);
    let nfd = text.replace('Ö', "O\u{308}");
    let mut spellings: Vec<PathBuf> = vec![
        folder.clone(),
        PathBuf::from(format!("{}/", text.replace('\\', "/"))),
        PathBuf::from(lower_drive),
    ];
    // The prefix `\\?\` and `.` and `..` written with `\` exist only on Windows.
    #[cfg(windows)]
    spellings.extend([
        PathBuf::from(format!(r"\\?\{text}")),
        PathBuf::from(format!(r"{text}\.\sub\..")),
    ]);
    #[cfg(not(windows))]
    spellings.extend([
        PathBuf::from(format!("{text}/./sub/..")),
        PathBuf::from(format!("{text}/../Ördner/.")),
    ]);
    spellings.extend([PathBuf::from(text.to_uppercase()), PathBuf::from(nfd)]);
    lib.update(move |s| s.watched_folders = spellings);
    let run = lib.sync();
    assert_eq!(run.available(), vec![folder.clone()], "{:?}", run.scope);
    assert!(run.unavailable().is_empty());
    assert_eq!(run.results.len(), 2, "{:?}", run.results);
    assert!(run.all_indexed());
    for result in &run.results {
        assert!(!result.path.to_string_lossy().starts_with(r"\\?\"));
    }
}

/// H07: missing, a file, not listable, listable; nothing is read from an unavailable
/// folder and its documents stay unchanged.
#[test]
fn h07_unavailable_folders_are_named_and_keep_their_documents() {
    let lib = Lib::new();
    for f in FIXTURES {
        lib.file(&format!("A\\{f}"));
    }
    lib.files(&["B\\faq.html", "C\\notizen.md"]);
    lib.set_watched(&["A", "B", "C"]);
    let first = lib.sync();
    assert_eq!(first.results.len(), 9);
    let before: Vec<DocumentRecord> = lib.records();
    let chunks_before: Vec<usize> = before.iter().map(|r| lib.hits_of(&r.id).len()).collect();

    // A: not listable; B: gone (renamed); C: replaced by a file; D: listable, new.
    lib.deny("A");
    std::fs::rename(lib.p("B"), lib.p("B-weg")).unwrap();
    lib.remove("C");
    lib.file("C");
    lib.file("D\\budget.xlsx");
    lib.set_watched(&["A", "B", "C", "D"]);
    let run = lib.sync();
    let kinds: Vec<(PathBuf, Option<ErrorKind>)> = run
        .scope
        .iter()
        .map(|e| match e {
            ScopeEvent::FolderAvailable { folder } => (folder.clone(), None),
            ScopeEvent::FolderUnavailable { folder, kind, .. } => (folder.clone(), Some(*kind)),
            ScopeEvent::ExclusionRemoved { path } => (path.clone(), Some(ErrorKind::Cancelled)),
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            (lib.p("A"), Some(ErrorKind::Io)),
            (lib.p("B"), Some(ErrorKind::NotFound)),
            (lib.p("C"), Some(ErrorKind::InvalidInput)),
            (lib.p("D"), None),
        ]
    );
    // Only D was read; the documents of A, B and C (a file now, so unavailable) stay
    // unchanged.
    assert!(indexed(run.status(&lib.p("D\\budget.xlsx"))));
    assert_eq!(run.results.len(), 1, "{:?}", run.results);
    for (record, chunks) in before.iter().zip(chunks_before) {
        let now = lib.record_by_id(&record.id).expect("record stays");
        assert_eq!(&now, record);
        assert_eq!(lib.hits_of(&record.id).len(), chunks);
        assert!(lib.content(&record.id).is_some());
    }
}

/// H07: the library is never emptied because the only folder is missing.
#[test]
fn h07_a_missing_watched_folder_is_unavailable_and_keeps_its_documents() {
    let lib = Lib::new();
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    lib.sync();
    std::fs::rename(lib.p("W"), lib.p("X")).unwrap();
    let run = lib.sync();
    assert_eq!(run.unavailable(), vec![ErrorKind::NotFound]);
    assert!(run.results.is_empty());
    assert_eq!(lib.library().len(), 2);
}

/// H07: a folder that cannot be listed keeps its documents and is named; deleted
/// meanwhile, its file is removed once the folder can be read again.
#[test]
fn h07_an_unreachable_folder_keeps_its_documents_and_is_named() {
    let lib = Lib::new();
    for f in FIXTURES {
        lib.file(&format!("W\\{f}"));
    }
    lib.set_watched(&["W"]);
    lib.sync();
    lib.deny("W");
    let run = lib.sync();
    assert!(run.results.is_empty());
    assert!(matches!(
        run.scope.as_slice(),
        [ScopeEvent::FolderUnavailable { folder, kind: ErrorKind::Io, .. }] if *folder == lib.p("W")
    ));
    assert_eq!(lib.library().len(), 7);
    lib.allow("W");
    lib.remove("W\\faq.html");
    lib.deny("W");
    assert!(lib.sync().results.is_empty());
    lib.allow("W");
    let run = lib.sync();
    assert_eq!(run.removed(), lib.keys(&["W\\faq.html"]));
    assert_eq!(lib.library().len(), 6);
}

/// H07, H08: a file registered as folder is unavailable, nothing is ingested, and it
/// keeps no document from before.
#[test]
fn h08_a_file_registered_as_folder_keeps_no_old_document() {
    let lib = Lib::new();
    lib.files(&["W\\faq.html", "W\\notizen.md"]);
    lib.set_watched(&["W"]);
    lib.sync();
    lib.set_watched(&["W\\faq.html"]);
    let run = lib.sync();
    assert_eq!(run.unavailable(), vec![ErrorKind::InvalidInput]);
    // Both documents are out of scope now; the file itself is never in scope.
    assert_eq!(run.removed(), lib.keys(&["W\\faq.html", "W\\notizen.md"]));
    assert!(lib.library().is_empty());
    assert_eq!(lib.sync().results.len(), 0, "nothing is ingested");
}

/// H08: nested watched folders read every file once; deregistering the outer one
/// leaves the inner one its documents with the same ids.
#[test]
fn h08_a_deregistered_folder_takes_its_documents_but_a_nested_folder_keeps_its_own() {
    let lib = Lib::new();
    lib.files(&[
        "W\\faq.html",
        "W\\Archiv\\notizen.md",
        "W\\Archiv\\Tief\\budget.xlsx",
    ]);
    lib.set_watched(&["W", "W\\Archiv"]);
    let run = lib.sync();
    assert_eq!(run.results.len(), 3, "each file once: {:?}", run.results);
    let mut paths: Vec<String> = run.results.iter().map(|r| key(&r.path)).collect();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), 3);
    let terminal = run.events.iter().filter(|e| e.status.is_terminal()).count();
    assert_eq!(terminal, 3);
    let inner = ["W\\Archiv\\notizen.md", "W\\Archiv\\Tief\\budget.xlsx"];
    let inner_ids: Vec<DocumentId> = inner.iter().map(|r| lib.record(r).unwrap().id).collect();

    lib.set_watched(&["W\\Archiv"]);
    let run = lib.sync();
    assert_eq!(run.removed(), lib.keys(&["W\\faq.html"]));
    assert_eq!(lib.library(), lib.keys(&inner));
    let after: Vec<DocumentId> = inner.iter().map(|r| lib.record(r).unwrap().id).collect();
    assert_eq!(after, inner_ids);
}

/// H09: stale exclusions are dropped and reported canonically; the others stay.
#[test]
fn h09_exclusions_of_vanished_paths_are_dropped_unless_their_absence_cannot_be_seen() {
    let lib = Lib::new();
    lib.files(&[
        "W\\faq.html",
        "W\\weg.md",
        "W\\Archiv\\notizen.md",
        "W\\Foto.bmp",
    ]);
    lib.dir("W\\Leer");
    lib.set_watched(&["W"]);
    lib.exclude("W\\weg.md");
    lib.exclude("W\\Archiv\\notizen.md");
    lib.exclude("W\\Leer");
    lib.exclude("W\\Foto.bmp");
    lib.update(|s| s.excluded.push(fixture_path(r"Q:\Anderswo\.\x.pdf")));
    // Outside every watched folder, although it exists.
    lib.file("Daneben\\faq.html");
    lib.exclude("Daneben");
    // Seen: weg.md is gone. Not seen: Archiv cannot be read.
    lib.remove("W\\weg.md");
    lib.remove("W\\Archiv\\notizen.md");
    lib.deny("W\\Archiv");
    let run = lib.sync();
    let dropped: Vec<PathBuf> = run
        .scope
        .iter()
        .filter_map(|e| match e {
            ScopeEvent::ExclusionRemoved { path } => Some(path.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        dropped,
        vec![
            lib.p("W\\weg.md"),
            fixture_path(r"Q:\Anderswo\x.pdf"),
            lib.p("Daneben")
        ]
    );
    assert_eq!(
        lib.excluded(),
        vec![
            lib.p("W\\Archiv\\notizen.md"),
            lib.p("W\\Leer"),
            lib.p("W\\Foto.bmp")
        ]
    );

    // Readable again: now the absence is seen.
    lib.allow("W\\Archiv");
    let run = lib.sync();
    assert!(run.scope.iter().any(|e| matches!(e,
        ScopeEvent::ExclusionRemoved { path } if *path == lib.p("W\\Archiv\\notizen.md"))));
    assert_eq!(lib.excluded(), vec![lib.p("W\\Leer"), lib.p("W\\Foto.bmp")]);
}

/// A store that counts `save_settings` and lets the user register a folder between the
/// ingestor's read of the settings and its update.
struct RacingStore {
    inner: Arc<dyn Store>,
    saves: AtomicUsize,
    add: std::sync::Mutex<Option<PathBuf>>,
}

#[async_trait]
impl Store for RacingStore {
    async fn upsert_document(&self, record: &DocumentRecord) -> Result<()> {
        self.inner.upsert_document(record).await
    }
    async fn document(&self, id: &DocumentId) -> Result<Option<DocumentRecord>> {
        self.inner.document(id).await
    }
    async fn document_by_path(&self, path: &Path) -> Result<Option<DocumentRecord>> {
        self.inner.document_by_path(path).await
    }
    async fn documents(&self) -> Result<Vec<DocumentRecord>> {
        self.inner.documents().await
    }
    async fn delete_document(&self, id: &DocumentId) -> Result<()> {
        self.inner.delete_document(id).await
    }
    async fn save_content(&self, document: &Document) -> Result<()> {
        self.inner.save_content(document).await
    }
    async fn content(&self, id: &DocumentId) -> Result<Option<Document>> {
        self.inner.content(id).await
    }
    async fn save_chat(&self, chat: &Chat) -> Result<()> {
        self.inner.save_chat(chat).await
    }
    async fn chat(&self, id: &ChatId) -> Result<Option<Chat>> {
        self.inner.chat(id).await
    }
    async fn chats(&self) -> Result<Vec<ChatSummary>> {
        self.inner.chats().await
    }
    async fn delete_chat(&self, id: &ChatId) -> Result<()> {
        self.inner.delete_chat(id).await
    }
    async fn settings(&self) -> Result<Settings> {
        self.inner.settings().await
    }
    async fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        self.inner.save_settings(settings).await
    }
    async fn update_settings(&self, update: SettingsUpdate) -> Result<Settings> {
        let add = self.add.lock().unwrap().take();
        if let Some(folder) = add {
            // The user registers a folder while the run is dropping exclusions.
            self.inner
                .update_settings(Box::new(move |s| s.add_folder(&folder)))
                .await?;
        }
        self.inner.update_settings(update).await
    }
}

/// H10: the ingestor changes only `excluded`, through `update_settings`; a folder the
/// user registers meanwhile is kept.
#[test]
fn h10_dropping_exclusions_keeps_a_folder_registered_meanwhile_and_other_settings() {
    let racing: std::sync::Mutex<Option<Arc<RacingStore>>> = Default::default();
    let lib = Lib::build(
        |parts| {
            let store = Arc::new(RacingStore {
                inner: Arc::clone(&parts.store),
                saves: AtomicUsize::new(0),
                add: Default::default(),
            });
            *racing.lock().unwrap() = Some(Arc::clone(&store));
            parts.store = store;
        },
        |i| i,
    );
    let racing = racing.lock().unwrap().take().unwrap();
    lib.files(&[
        "W\\faq.html",
        "W\\weg.md",
        "W\\bleibt.md",
        "Neu\\notizen.md",
    ]);
    lib.set_watched(&["W"]);
    lib.exclude("W\\weg.md");
    lib.exclude("W\\bleibt.md");
    lib.update(|s| {
        s.answer_level = AnswerLevel::Thorough;
        s.ui_language = UiLanguage::English;
        s.color_scheme = ColorScheme::Dark;
    });
    lib.remove("W\\weg.md");
    *racing.add.lock().unwrap() = Some(lib.p("Neu"));
    lib.sync();
    let settings = lib.rt.block_on(lib.store.settings()).unwrap();
    assert_eq!(settings.watched_folders, vec![lib.p("W"), lib.p("Neu")]);
    assert_eq!(settings.excluded, vec![lib.p("W\\bleibt.md")]);
    assert_eq!(settings.answer_level, AnswerLevel::Thorough);
    assert_eq!(settings.ui_language, UiLanguage::English);
    assert_eq!(settings.color_scheme, ColorScheme::Dark);
    assert_eq!(racing.saves.load(Ordering::SeqCst), 0, "no save_settings");
}

/// H11: documents out of scope go in every state, also below an unreadable folder (the
/// excluded folder lies in one that cannot be listed, so only the scope can tell);
/// "removed" means no chunks, no content, no record; the files stay on disk.
#[test]
fn h11_out_of_scope_documents_are_removed_in_every_state() {
    let lib = Lib::new();
    for f in FIXTURES {
        lib.file(&format!("W\\Sub\\Tief\\{f}"));
    }
    lib.set_watched(&["W"]);
    lib.sync();
    // One queued, one failed.
    let mut queued = lib.record("W\\Sub\\Tief\\faq.html").unwrap();
    queued.status = DocumentStatus::Queued;
    queued.content_hash = None;
    lib.rt.block_on(lib.store.upsert_document(&queued)).unwrap();
    let mut failed = lib.record("W\\Sub\\Tief\\notizen.md").unwrap();
    failed.status = DocumentStatus::Failed {
        kind: ErrorKind::Parse,
        message: "broken".into(),
    };
    failed.content_hash = None;
    lib.rt.block_on(lib.store.upsert_document(&failed)).unwrap();
    let ids: Vec<DocumentId> = lib.records().into_iter().map(|r| r.id).collect();

    lib.exclude("W\\Sub\\Tief");
    lib.deny("W\\Sub");
    let run = lib.sync();
    assert_eq!(run.removed().len(), 7, "{:?}", run.results);
    for id in &ids {
        assert!(lib.hits_of(id).is_empty(), "chunks of {id}");
        assert!(lib.content(id).is_none(), "content of {id}");
    }
    assert!(lib.library().is_empty());
    let removed_events = run
        .events
        .iter()
        .filter(|e| matches!(e.status, FileStatus::Removed { .. }))
        .count();
    assert_eq!(removed_events, 7);
    lib.allow("W\\Sub");
    for f in FIXTURES {
        assert!(
            lib.p(&format!("W\\Sub\\Tief\\{f}")).exists(),
            "{f} stays on disk"
        );
    }
}

/// H11: excluded files and subfolders leave the library and come back when included.
#[test]
fn h11_excluded_files_and_subfolders_leave_the_library_and_come_back() {
    let lib = Lib::new();
    lib.files(&[
        "W\\budget.xlsx",
        "W\\faq.html",
        "W\\Archiv\\notizen.md",
        "W\\Archiv\\Alt\\schulung.pptx",
    ]);
    lib.set_watched(&["W"]);
    lib.sync();
    let budget = lib.record("W\\budget.xlsx").unwrap().id;
    lib.rt
        .block_on(lib.kb.exclude(&lib.p("W\\budget.xlsx")))
        .unwrap();
    lib.rt
        .block_on(lib.kb.exclude(&lib.p("W\\Archiv")))
        .unwrap();
    let run = lib.sync();
    assert_eq!(run.removed().len(), 3, "{:?}", run.results);
    assert!(lib.hits_of(&budget).is_empty());
    assert_eq!(lib.library(), lib.keys(&["W\\faq.html"]));
    assert!(lib.p("W\\budget.xlsx").exists());

    lib.rt
        .block_on(lib.kb.include(&lib.p("W\\Archiv")))
        .unwrap();
    let run = lib.sync();
    assert!(indexed(run.status(&lib.p("W\\Archiv\\notizen.md"))));
    assert_eq!(lib.library().len(), 3);
}

/// H11: a vanished file is removed, also when it failed; a deregistered folder takes
/// its documents.
#[test]
fn h11_a_vanished_file_is_removed_even_if_failed_and_a_deregistered_folder_takes_its_documents() {
    let lib = Lib::new();
    lib.files(&["W\\faq.html", "W\\notizen.md", "W\\unbekannt.md"]);
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert!(matches!(
        run.status(&lib.p("W\\unbekannt.md")),
        Some(FileStatus::Failed {
            kind: ErrorKind::Parse,
            ..
        })
    ));
    let faq = lib.record("W\\faq.html").unwrap().id;
    lib.remove("W\\unbekannt.md");
    lib.remove("W\\faq.html");
    let run = lib.sync();
    assert_eq!(run.removed(), lib.keys(&["W\\faq.html", "W\\unbekannt.md"]));
    assert!(lib.hits_of(&faq).is_empty());
    assert!(lib.content(&faq).is_none());

    lib.set_watched(&[]);
    let run = lib.sync();
    assert_eq!(run.removed(), lib.keys(&["W\\notizen.md"]));
    assert!(lib.library().is_empty());
    assert!(lib.p("W\\notizen.md").exists());
}

/// H12: documents below a directory that cannot be read stay.
#[test]
fn h12_documents_below_an_unreadable_subfolder_stay() {
    let lib = Lib::new();
    lib.files(&[
        "W\\faq.html",
        "W\\Archiv\\notizen.md",
        "W\\Archiv\\Tief\\budget.xlsx",
    ]);
    lib.set_watched(&["W"]);
    lib.sync();
    let before = lib.records();
    lib.deny("W\\Archiv");
    let run = lib.sync();
    assert!(run.removed().is_empty(), "{:?}", run.results);
    assert_eq!(lib.records(), before);
}

/// H13: every supported extension in any case is processed; other files get nothing.
#[test]
fn h13_supported_extensions_in_any_case_are_processed_others_get_nothing() {
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    let supported = [
        "a.pdf",
        "b.PDF",
        "c.png",
        "d.JPG",
        "e.jpeg",
        "f.tif",
        "g.TIFF",
        "h.docx",
        "i.Docx",
        "j.pptx",
        "k.xlsx",
        "l.html",
        "m.HTM",
        "n.md",
        "o.Markdown",
    ];
    let other = [
        "p.bmp",
        "q.webp",
        "r.txt",
        "s.tmp",
        "ohne-endung",
        "t.pdf.bak",
    ];
    for name in supported.iter().chain(&other) {
        lib.file(&format!("W\\{name}"));
    }
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(run.results.len(), supported.len(), "{:?}", run.results);
    assert!(run.all_indexed(), "{:?}", run.results);
    let mentioned = run.mentioned();
    for name in other {
        let k = lib.key(&format!("W\\{name}"));
        assert!(!mentioned.contains(&k), "{name}");
        assert!(!lib.library().contains(&k), "{name}");
    }
    assert_eq!(lib.library().len(), supported.len());
}

/// H42, H42-mac: names with special characters, 200 characters (at most 255 bytes in
/// UTF-8) and a path over 260 characters.
#[test]
fn h42_paths_in_every_spelling_are_read_and_handed_out_canonically() {
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    let long_name = format!("{}.md", "n".repeat(197));
    let mut deep = String::from("W");
    while deep.len() < 280 {
        deep.push_str("\\Verschachtelter Ordner Nummer");
    }
    let names = vec![
        "W\\mit Leerzeichen.md".to_owned(),
        "W\\raute#.md".to_owned(),
        "W\\prozent%20.md".to_owned(),
        "W\\apo'stroph.md".to_owned(),
        "W\\semi;kolon.md".to_owned(),
        "W\\emoji 📄.md".to_owned(),
        "W\\Prüfung NFC.md".to_owned(),
        "W\\Pru\u{308}fung NFD anders.md".to_owned(),
        format!("W\\{long_name}"),
        // 200 characters, 227 bytes in UTF-8 (APFS allows 255).
        format!("W\\{}{}.md", "ü".repeat(27), "n".repeat(170)),
        format!("{deep}\\tief.md"),
    ];
    for name in &names {
        lib.file(name);
    }
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(run.results.len(), names.len(), "{:?}", run.results);
    assert!(run.all_indexed(), "{:?}", run.results);
    let deep_path = lib.p(&format!("{deep}\\tief.md"));
    assert!(deep_path.as_os_str().len() > 260);
    for path in run
        .results
        .iter()
        .map(|r| &r.path)
        .chain(run.events.iter().map(|e| &e.path))
        .chain(lib.records().iter().map(|r| &r.path))
    {
        assert!(!path.to_string_lossy().starts_with(r"\\?\"), "{path:?}");
        assert_eq!(*path, canonical_path(path).unwrap());
    }
    assert!(lib.record(&format!("{deep}\\tief.md")).is_some());
}

/// F6: a file or folder whose name is not valid Unicode gets nothing. Only on Windows:
/// APFS refuses names that are not valid UTF-8.
#[cfg(windows)]
#[test]
fn f6_names_that_are_not_valid_unicode_are_passed_over() {
    use std::os::windows::ffi::OsStringExt;
    let invalid = |prefix: &str, suffix: &str| {
        let mut wide: Vec<u16> = prefix.encode_utf16().collect();
        wide.push(0xD800);
        wide.extend(suffix.encode_utf16());
        std::ffi::OsString::from_wide(&wide)
    };
    let lib = Lib::new();
    lib.file("W\\faq.html");
    let bad_file = lib.p("W").join(invalid("bericht", ".md"));
    std::fs::write(&bad_file, b"x").unwrap();
    let bad_dir = lib.p("W").join(invalid("ordner", ""));
    std::fs::create_dir(&bad_dir).unwrap();
    std::fs::write(bad_dir.join("notizen.md"), b"y").unwrap();
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(run.results.len(), 1, "{:?}", run.results);
    let faq = lib.p("W\\faq.html");
    assert!(run.events.iter().all(|e| e.path == faq), "{:?}", run.events);
    assert_eq!(lib.library(), lib.keys(&["W\\faq.html"]));
}

/// F7: of two files with the same path key (NFC and NFD), only the canonical path that
/// comes first byte-wise is processed; the other gets nothing. Only on Windows: APFS
/// takes both spellings for the same name, so there is only one file.
#[cfg(windows)]
#[test]
fn f7_of_two_files_with_the_same_path_key_the_first_byte_wise_is_processed() {
    let lib = Lib::build(|p| p.parser = Arc::new(FormatParser::new()), |i| i);
    lib.write("W\\Prüfung.md", b"nfc");
    lib.write("W\\Pru\u{308}fung.md", b"nfd");
    lib.set_watched(&["W"]);
    let run = lib.sync();
    assert_eq!(run.results.len(), 1, "{:?}", run.results);
    let nfc = lib.p("W\\Prüfung.md");
    let nfd = lib.p("W\\Pru\u{308}fung.md");
    let first = if nfc.as_os_str() < nfd.as_os_str() {
        nfc
    } else {
        nfd
    };
    assert_eq!(run.results[0].path, first);
    assert!(run.events.iter().all(|e| e.path == first));
    let again = lib.sync();
    assert_eq!(again.results.len(), 1);
    assert!(unchanged(again.status(&first)));
}
