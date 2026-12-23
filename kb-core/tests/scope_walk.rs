//! What a run of the `MockIngestor` reads below a watched folder: skipped entries (K49,
//! K51), junctions decided in rounds and symbolic links (K50), a new file never takes
//! over another record (K52), removal of files that are now skipped (K53), files only
//! available online in a full run (K54) and the hidden entries and packages of macOS
//! (K49-mac).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use kb_core::mock::*;
use kb_core::*;

/// A library over [`MockFiles`] with a [`MockIngestor`], recording every event.
struct Lib {
    files: Arc<MockFiles>,
    store: Arc<MockStore>,
    index: Arc<MockIndex>,
    embedder: Arc<dyn Embedder>,
    ingestor: MockIngestor,
    events: Arc<Mutex<Vec<IngestEvent>>>,
    scope: Arc<Mutex<Vec<ScopeEvent>>>,
}

/// One run: its results, file events and scope events.
struct Outcome {
    results: Vec<FileResult>,
    events: Vec<IngestEvent>,
    scope: Vec<ScopeEvent>,
}

impl Outcome {
    /// Every path that appears in a result or an event, as path keys.
    fn mentioned(&self) -> Vec<String> {
        self.results
            .iter()
            .map(|r| &r.path)
            .chain(self.events.iter().map(|e| &e.path))
            .map(|p| key(p))
            .collect()
    }

    fn status(&self, path: &str) -> Option<&FileStatus> {
        self.results
            .iter()
            .find(|r| key(&r.path) == key(&p(path)))
            .map(|r| &r.status)
    }

    fn removed(&self) -> Vec<String> {
        let mut removed: Vec<String> = self
            .results
            .iter()
            .filter(|r| matches!(r.status, FileStatus::Removed { .. }))
            .map(|r| key(&r.path))
            .collect();
        removed.sort();
        removed
    }

    fn all_indexed(&self) -> bool {
        self.results
            .iter()
            .all(|r| matches!(r.status, FileStatus::Indexed { .. }))
    }
}

fn key(path: &Path) -> String {
    path_key(path).unwrap()
}

fn keys(paths: &[&str]) -> Vec<String> {
    let mut keys: Vec<String> = paths.iter().map(|path| key(&p(path))).collect();
    keys.sort();
    keys
}

/// A test path, written for Windows, on the current platform.
fn p(path: &str) -> PathBuf {
    kb_core::mock::fixtures::fixture_path(path)
}

impl Lib {
    fn new(watched: &[&str]) -> Self {
        Self::with_files(MockFiles::new(), watched)
    }

    fn with_files(files: MockFiles, watched: &[&str]) -> Self {
        let files = Arc::new(files);
        let store = Arc::new(MockStore::new());
        let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
        let index = Arc::new(MockIndex::new(embedder.space(), 0.5));
        let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
        let ingestor = MockIngestor::new(
            Arc::new(MockParser::new()),
            Arc::new(MockChunker::new(tokens, 400)),
            Arc::clone(&embedder),
            Arc::clone(&index) as Arc<dyn Index>,
            Arc::clone(&store) as Arc<dyn Store>,
            Arc::clone(&files),
        );
        let lib = Self {
            files,
            store,
            index,
            embedder,
            ingestor,
            events: Arc::default(),
            scope: Arc::default(),
        };
        lib.set_watched(watched);
        lib
    }

    fn file(&self, path: &str) {
        self.files.add_file(&p(path)).unwrap();
    }

    fn files(&self, paths: &[&str]) {
        for path in paths {
            self.file(path);
        }
    }

    fn junction(&self, path: &str, target: &str) {
        self.files.add_junction(&p(path), &p(target)).unwrap();
    }

    fn set_watched(&self, watched: &[&str]) {
        let watched: Vec<PathBuf> = watched.iter().map(|w| p(w)).collect();
        block_on(self.store.update_settings(Box::new(move |s| {
            s.watched_folders = watched;
            Ok(())
        })))
        .unwrap();
    }

    fn exclude(&self, path: &str) {
        let path = p(path);
        block_on(self.store.update_settings(Box::new(move |s| {
            s.excluded.push(path);
            Ok(())
        })))
        .unwrap();
    }

    fn excluded(&self) -> Vec<PathBuf> {
        block_on(self.store.settings()).unwrap().excluded
    }

    fn sync(&self) -> Outcome {
        self.sync_with(SyncMode::Normal)
    }

    fn sync_with(&self, mode: SyncMode) -> Outcome {
        self.events.lock().unwrap().clear();
        self.scope.lock().unwrap().clear();
        let events = Arc::clone(&self.events);
        let scope = Arc::clone(&self.scope);
        let results = block_on(self.ingestor.sync(
            Arc::new(move |e| events.lock().unwrap().push(e)),
            Arc::new(move |e| scope.lock().unwrap().push(e)),
            mode,
            CancellationToken::new(),
        ))
        .unwrap();
        Outcome {
            results,
            events: self.events.lock().unwrap().clone(),
            scope: self.scope.lock().unwrap().clone(),
        }
    }

    /// Path keys of all records, sorted.
    fn library(&self) -> Vec<String> {
        let mut paths: Vec<String> = block_on(self.store.documents())
            .unwrap()
            .iter()
            .map(|r| key(&r.path))
            .collect();
        paths.sort();
        paths
    }

    fn record(&self, path: &str) -> Option<DocumentRecord> {
        block_on(self.store.document_by_path(&p(path))).unwrap()
    }

    /// Hits of a vector search restricted to `id`.
    fn hits_of(&self, id: &DocumentId) -> usize {
        let request = SearchRequest {
            text: "Prüfung Gerät Wartung Budget".into(),
            limit: 50,
            documents: Some(vec![id.clone()]),
            mode: SearchMode::Vector,
        };
        let embedding = block_on(self.embedder.embed_query(&request.text)).unwrap();
        block_on(self.index.search(&request, &embedding))
            .unwrap()
            .len()
    }
}

fn indexed(status: Option<&FileStatus>) -> bool {
    matches!(status, Some(FileStatus::Indexed { .. }))
}

// ------------------------------------------------------------------ skipped entries (K49)

#[test]
fn k49_1_hidden_system_and_lock_files_are_passed_over() {
    let w = MockFiles::FIXTURE_FOLDER;
    let lib = Lib::new(&[w]);
    let skipped = [
        format!(r"{w}\notizen.md"),
        format!(r"{w}\Versteckt\faq.html"),
        format!(r"{w}\System\schulung.pptx"),
        format!(r"{w}\~$budget.xlsx"),
    ];
    let others = [
        format!(r"{w}\budget.xlsx"),
        format!(r"{w}\onboarding.docx"),
        format!(r"{w}\pruefordnung.pdf"),
        format!(r"{w}\wartung-scan.png"),
    ];
    for path in skipped.iter().chain(&others) {
        lib.file(path);
    }
    lib.files.set_hidden(&p(&skipped[0]), true).unwrap();
    lib.files
        .set_hidden(&p(&format!(r"{w}\Versteckt")), true)
        .unwrap();
    lib.files
        .set_system(&p(&format!(r"{w}\System")), true)
        .unwrap();

    let run = lib.sync();
    let mentioned = run.mentioned();
    for path in &skipped {
        let k = key(&p(path));
        assert!(!lib.library().contains(&k), "{path} has a record");
        assert!(!mentioned.contains(&k), "{path} has an event or result");
    }
    for path in &others {
        assert!(indexed(run.status(path)), "{path}: {:?}", run.status(path));
    }
    assert_eq!(run.results.len(), others.len());
}

#[test]
fn k49_2_a_hidden_or_system_watched_folder_and_one_below_a_hidden_folder_are_read() {
    let folders = [r"C:\Versteckt", r"E:\", r"C:\Geheim\Ablage"];
    let lib = Lib::new(&folders);
    lib.files(&[
        r"C:\Versteckt\notizen.md",
        r"E:\faq.html",
        r"C:\Geheim\Ablage\budget.xlsx",
    ]);
    lib.files.set_hidden(&p(r"C:\Versteckt"), true).unwrap();
    // A drive root is hidden and system.
    lib.files.set_hidden(&p(r"E:\"), true).unwrap();
    lib.files.set_system(&p(r"E:\"), true).unwrap();
    lib.files.set_hidden(&p(r"C:\Geheim"), true).unwrap();

    let run = lib.sync();
    for folder in folders {
        assert!(
            run.scope.iter().any(|e| matches!(e,
                ScopeEvent::FolderAvailable { folder: f } if key(f) == key(&p(folder)))),
            "{folder}: {:?}",
            run.scope
        );
    }
    assert_eq!(run.results.len(), 3);
    assert!(run.all_indexed(), "{:?}", run.results);
}

#[test]
fn k49_3_a_hidden_file_made_visible_again_is_indexed_by_the_next_run() {
    let lib = Lib::new(&[r"C:\Ablage"]);
    lib.file(r"C:\Ablage\notizen.md");
    lib.files
        .set_hidden(&p(r"C:\Ablage\notizen.md"), true)
        .unwrap();
    assert!(lib.sync().results.is_empty());
    assert!(lib.library().is_empty());

    lib.files
        .set_hidden(&p(r"C:\Ablage\notizen.md"), false)
        .unwrap();
    let run = lib.sync();
    assert!(
        indexed(run.status(r"C:\Ablage\notizen.md")),
        "{:?}",
        run.results
    );
}

// ---------------------------------------------------------------- junctions and links (K50)

#[test]
fn k50_1_files_behind_a_junction_keep_the_path_through_it() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\X\Sub\faq.html"]);
    lib.junction(r"C:\W\j", r"D:\X");

    let run = lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\j\notizen.md", r"C:\W\j\Sub\faq.html"])
    );
    assert!(run.all_indexed(), "{:?}", run.results);
}

#[test]
fn k50_2_a_junction_to_an_ancestor_of_its_own_folder_is_not_entered() {
    // Below a watched folder: the target holds the watched folder.
    let lib = Lib::new(&[r"C:\Daten\W"]);
    lib.files(&[r"C:\Daten\W\Sub\notizen.md", r"C:\Daten\extra\faq.html"]);
    lib.junction(r"C:\Daten\W\Sub\hoch", r"C:\Daten");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\Daten\W\Sub\notizen.md"]));

    // In the target of another junction: the target holds the folder of the junction.
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\Y\notizen.md", r"D:\X\faq.html"]);
    lib.junction(r"C:\W\a", r"D:\X\Y");
    lib.junction(r"D:\X\Y\hoch", r"D:\X");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\a\notizen.md"]));
}

#[test]
fn k50_3_a_junction_to_a_subfolder_of_a_watched_folder_is_not_entered() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"C:\W\Sub\notizen.md"]);
    lib.junction(r"C:\W\j", r"C:\W\Sub");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\Sub\notizen.md"]));
}

#[test]
fn k50_4_of_two_junctions_to_one_target_the_smallest_path_key_is_entered() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\T\notizen.md"]);
    // The walk by name finds `Projekt\A` first ("projekt" before "projekt a").
    lib.junction(r"C:\W\Projekt\A", r"D:\T");
    lib.junction(r"C:\W\Projekt A", r"D:\T");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\Projekt A\notizen.md"]));
}

#[test]
fn k50_5_a_junction_to_a_drive_root_and_a_mounted_volume_are_not_entered() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"C:\W\notizen.md", r"D:\faq.html", r"F:\budget.xlsx"]);
    lib.junction(r"C:\W\laufwerk", r"D:\");
    lib.files
        .add_mount_point(&p(r"C:\W\eingehaengt"), &p(r"F:\"))
        .unwrap();
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\notizen.md"]));
}

#[test]
fn k50_6_symbolic_links_to_a_folder_and_to_a_file_are_not_followed() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\Y\faq.html"]);
    lib.files
        .add_symlink(&p(r"C:\W\ordner"), &p(r"D:\X"))
        .unwrap();
    lib.files
        .add_symlink(&p(r"C:\W\faq.html"), &p(r"D:\Y\faq.html"))
        .unwrap();
    let run = lib.sync();
    assert!(lib.library().is_empty(), "{:?}", lib.library());
    assert!(run.results.is_empty() && run.events.is_empty());
}

#[test]
fn k50_7_documents_below_a_missing_or_unreachable_target_stay() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\Y\faq.html"]);
    lib.junction(r"C:\W\fehlt", r"D:\X");
    lib.junction(r"C:\W\fern", r"D:\Y");
    lib.sync();
    let before = keys(&[r"C:\W\fehlt\notizen.md", r"C:\W\fern\faq.html"]);
    assert_eq!(lib.library(), before);

    lib.files.remove(&p(r"D:\X")).unwrap();
    lib.files.set_reachable(&p(r"D:\Y"), false).unwrap();
    let run = lib.sync();
    assert_eq!(lib.library(), before);
    assert!(run.results.is_empty(), "{:?}", run.results);
    assert!(
        !run.scope
            .iter()
            .any(|e| matches!(e, ScopeEvent::FolderUnavailable { .. })),
        "{:?}",
        run.scope
    );
}

#[test]
fn k50_8_a_watched_folder_that_is_a_junction_or_a_symbolic_link_is_read() {
    let lib = Lib::new(&[r"C:\Verbindung", r"C:\Verweis"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\Y\faq.html"]);
    lib.junction(r"C:\Verbindung", r"D:\X");
    lib.files
        .add_symlink(&p(r"C:\Verweis"), &p(r"D:\Y"))
        .unwrap();
    let run = lib.sync();
    assert_eq!(
        run.scope
            .iter()
            .filter(|e| matches!(e, ScopeEvent::FolderAvailable { .. }))
            .count(),
        2,
        "{:?}",
        run.scope
    );
    assert_eq!(
        lib.library(),
        keys(&[r"C:\Verbindung\notizen.md", r"C:\Verweis\faq.html"])
    );
    assert!(run.all_indexed(), "{:?}", run.results);
}

#[test]
fn k50_9_a_watched_folder_in_a_target_is_read_only_under_its_own_path() {
    let lib = Lib::new(&[r"C:\W", r"D:\X\Sub"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\X\Sub\faq.html"]);
    lib.junction(r"C:\W\j", r"D:\X");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\j\notizen.md", r"D:\X\Sub\faq.html"])
    );
}

#[test]
fn k50_10_a_target_in_an_exclusion_is_not_entered() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"C:\W\notizen.md", r"D:\X\faq.html"]);
    // `C:\W\ausgeschlossen` is excluded and leads to `D:\X`, so `C:\W\j` is not entered.
    lib.junction(r"C:\W\ausgeschlossen", r"D:\X");
    lib.junction(r"C:\W\j", r"D:\X");
    lib.exclude(r"C:\W\ausgeschlossen");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\notizen.md"]));
}

#[test]
fn k50_11_of_nested_targets_in_one_round_the_outer_one_is_entered() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\X\Y\faq.html"]);
    // The walk by name finds `a` (inner target) before `b` (outer target).
    lib.junction(r"C:\W\a", r"D:\X\Y");
    lib.junction(r"C:\W\b", r"D:\X");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\b\notizen.md", r"C:\W\b\Y\faq.html"])
    );
}

#[test]
fn k50_12_an_exclusion_through_one_junction_applies_under_another() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\X\geheim\faq.html"]);
    lib.junction(r"C:\W\j", r"D:\X");
    lib.junction(r"C:\W\a", r"D:\X");
    lib.exclude(r"C:\W\j\geheim");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\a\notizen.md"]));
    // The exclusion stays: its path exists through the junction.
    assert_eq!(lib.excluded(), vec![p(r"C:\W\j\geheim")]);
}

#[test]
fn k50_13_the_attributes_of_the_junction_itself_count() {
    // A hidden and system junction is not entered.
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md"]);
    lib.junction(r"C:\W\Anwendungsdaten", r"D:\X");
    lib.files
        .set_hidden(&p(r"C:\W\Anwendungsdaten"), true)
        .unwrap();
    lib.files
        .set_system(&p(r"C:\W\Anwendungsdaten"), true)
        .unwrap();
    lib.sync();
    assert!(lib.library().is_empty(), "{:?}", lib.library());

    // A visible junction to a hidden folder in the target of an earlier round is entered.
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\X\versteckt\faq.html"]);
    lib.files.set_hidden(&p(r"D:\X\versteckt"), true).unwrap();
    lib.junction(r"C:\W\a", r"D:\X");
    lib.junction(r"D:\X\sichtbar", r"D:\X\versteckt");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\a\notizen.md", r"C:\W\a\sichtbar\faq.html"])
    );
}

#[test]
fn k50_14_a_file_only_available_online_is_no_link() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.file(r"C:\W\notizen.md");
    lib.files
        .set_online_only(&p(r"C:\W\notizen.md"), true)
        .unwrap();
    let run = lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\notizen.md"]));
    assert!(indexed(run.status(r"C:\W\notizen.md")), "{:?}", run.results);
}

#[test]
fn k50_15_a_loop_over_three_junctions_ends_and_reads_everything_once() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\Y\notizen.md", r"D:\Z\faq.html", r"D:\X\budget.xlsx"]);
    lib.junction(r"C:\W\a", r"D:\X\Y");
    lib.junction(r"D:\X\Y\b", r"D:\Z");
    lib.junction(r"D:\Z\c", r"D:\X");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[
            r"C:\W\a\notizen.md",
            r"C:\W\a\b\faq.html",
            r"C:\W\a\b\c\budget.xlsx",
        ])
    );
}

/// Four junctions across: `to_p_in` leads to `P\in`, in it `to_q` to `Q`; `to_q_in`
/// leads to `Q\in`, in it `to_p` to `P`.
fn across(to_p_in: &str, to_q_in: &str, to_q: &str, to_p: &str) -> Vec<String> {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[
        r"D:\P\in\notizen.md",
        r"D:\P\faq.html",
        r"D:\Q\in\budget.xlsx",
        r"D:\Q\schulung.pptx",
    ]);
    lib.junction(&format!(r"C:\W\{to_p_in}"), r"D:\P\in");
    lib.junction(&format!(r"D:\P\in\{to_q}"), r"D:\Q");
    lib.junction(&format!(r"C:\W\{to_q_in}"), r"D:\Q\in");
    lib.junction(&format!(r"D:\Q\in\{to_p}"), r"D:\P");
    lib.sync();
    lib.library()
}

#[test]
fn k50_16_four_junctions_across_give_exactly_one_result_in_any_order() {
    assert_eq!(
        across("a", "b", "x", "y"),
        keys(&[
            r"C:\W\a\notizen.md",
            r"C:\W\b\budget.xlsx",
            r"C:\W\a\x\schulung.pptx",
            r"C:\W\b\y\faq.html",
        ])
    );
    // Names swapped, so that the walk meets the junctions in the other order.
    assert_eq!(
        across("b", "a", "y", "x"),
        keys(&[
            r"C:\W\b\notizen.md",
            r"C:\W\a\budget.xlsx",
            r"C:\W\b\y\schulung.pptx",
            r"C:\W\a\x\faq.html",
        ])
    );
}

// --------------------------------------------------------- names not valid Unicode (K51)

#[cfg(windows)]
fn invalid_name(prefix: &str) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    let mut wide: Vec<u16> = prefix.encode_utf16().collect();
    // A lone part of a surrogate pair.
    wide.push(0xD800);
    std::ffi::OsString::from_wide(&wide)
}

#[cfg(windows)]
#[test]
fn k51_1_a_file_or_folder_whose_name_is_not_valid_unicode_is_passed_over() {
    let w = &p(MockFiles::FIXTURE_FOLDER);
    let lib = Lib::with_files(MockFiles::fixtures(), &[MockFiles::FIXTURE_FOLDER]);
    let mut bad_file = invalid_name("bericht");
    bad_file.push(".pdf");
    let bad_file = w.join(bad_file);
    let bad_folder = w.join(invalid_name("ordner")).join("faq.html");
    lib.files.add_file(&bad_file).unwrap();
    lib.files.add_file(&bad_folder).unwrap();

    let run = lib.sync();
    let mentioned = run.mentioned();
    for path in [&bad_file, &bad_folder] {
        assert!(!lib.library().contains(&key(path)), "{path:?}");
        assert!(!mentioned.contains(&key(path)), "{path:?}");
    }
    assert_eq!(run.results.len(), 7);
    assert!(run.all_indexed(), "{:?}", run.results);
}

#[cfg(windows)]
#[test]
fn k51_2_a_watched_folder_whose_path_is_not_valid_unicode_is_available_but_not_read() {
    let folder = p(r"C:\").join(invalid_name("Ablage"));
    let lib = Lib::new(&[]);
    lib.files.add_file(&folder.join("notizen.md")).unwrap();
    let watched = vec![folder.clone()];
    block_on(lib.store.update_settings(Box::new(move |s| {
        s.watched_folders = watched;
        Ok(())
    })))
    .unwrap();
    let run = lib.sync();
    assert!(
        run.scope
            .iter()
            .any(|e| matches!(e, ScopeEvent::FolderAvailable { .. })),
        "{:?}",
        run.scope
    );
    assert!(lib.library().is_empty());
    assert!(run.results.is_empty());
}

// --------------------------------------------------- a new file takes over no record (K52)

#[test]
fn k52_a_new_file_never_takes_over_the_record_of_another_path() {
    let lib = Lib::new(&[r"C:\A"]);
    lib.files(&[r"C:\A\pruefordnung.pdf", r"C:\B\pruefordnung.pdf"]);
    lib.sync();
    let first = lib.record(r"C:\A\pruefordnung.pdf").unwrap();

    lib.set_watched(&[r"C:\A", r"C:\B"]);
    let run = lib.sync();
    assert!(
        indexed(run.status(r"C:\B\pruefordnung.pdf")),
        "{:?}",
        run.results
    );
    let second = lib.record(r"C:\B\pruefordnung.pdf").unwrap();
    assert_ne!(second.id, first.id);
    let after = lib.record(r"C:\A\pruefordnung.pdf").unwrap();
    assert_eq!(
        (&after.id, &after.path, &after.content_hash),
        (&first.id, &first.path, &first.content_hash)
    );
}

// ------------------------------------------------------ removal of skipped files (K53)

#[test]
fn k53_1_a_file_made_hidden_is_removed_with_its_content() {
    let lib = Lib::new(&[r"C:\Ablage"]);
    lib.file(r"C:\Ablage\pruefordnung.pdf");
    lib.sync();
    let id = lib.record(r"C:\Ablage\pruefordnung.pdf").unwrap().id;
    assert!(lib.hits_of(&id) > 0);

    lib.files
        .set_hidden(&p(r"C:\Ablage\pruefordnung.pdf"), true)
        .unwrap();
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\Ablage\pruefordnung.pdf"]));
    assert!(lib.library().is_empty());
    assert!(block_on(lib.store.content(&id)).unwrap().is_none());
    assert_eq!(lib.hits_of(&id), 0);
}

#[test]
fn k53_2_a_folder_made_system_removes_every_file_below_it() {
    let lib = Lib::new(&[r"C:\Ablage"]);
    lib.files(&[
        r"C:\Ablage\Sub\notizen.md",
        r"C:\Ablage\Sub\Tief\faq.html",
        r"C:\Ablage\budget.xlsx",
    ]);
    lib.sync();
    lib.files.set_system(&p(r"C:\Ablage\Sub"), true).unwrap();
    let run = lib.sync();
    assert_eq!(
        run.removed(),
        keys(&[r"C:\Ablage\Sub\notizen.md", r"C:\Ablage\Sub\Tief\faq.html"])
    );
    assert_eq!(lib.library(), keys(&[r"C:\Ablage\budget.xlsx"]));
}

#[test]
fn k53_3_a_junction_replaced_by_a_symbolic_link_loses_its_documents() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md"]);
    lib.junction(r"C:\W\j", r"D:\X");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\j\notizen.md"]));

    lib.files.add_symlink(&p(r"C:\W\j"), &p(r"D:\X")).unwrap();
    // The skip takes precedence over the unreachable target.
    lib.files.set_reachable(&p(r"D:\X"), false).unwrap();
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\W\j\notizen.md"]));
    assert!(lib.library().is_empty());
}

#[test]
fn k53_4_a_junction_now_pointing_into_a_watched_folder_loses_its_documents() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"C:\W\Sub\notizen.md"]);
    lib.junction(r"C:\W\j", r"D:\X");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\j\notizen.md", r"C:\W\Sub\notizen.md"])
    );

    lib.junction(r"C:\W\j", r"C:\W\Sub");
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\W\j\notizen.md"]));
    assert_eq!(lib.library(), keys(&[r"C:\W\Sub\notizen.md"]));
}

#[test]
fn k53_5_a_folder_in_a_target_registered_as_watched_folder_moves_to_its_own_path() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\X\Sub\faq.html"]);
    lib.junction(r"C:\W\j", r"D:\X");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\j\notizen.md", r"C:\W\j\Sub\faq.html"])
    );

    lib.set_watched(&[r"C:\W", r"D:\X\Sub"]);
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\W\j\Sub\faq.html"]));
    assert!(
        indexed(run.status(r"D:\X\Sub\faq.html")),
        "{:?}",
        run.results
    );
    assert!(matches!(
        run.status(r"C:\W\j\notizen.md"),
        Some(FileStatus::Unchanged { .. })
    ));
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\j\notizen.md", r"D:\X\Sub\faq.html"])
    );
}

#[test]
fn k53_6_an_exclusion_through_another_junction_removes_the_entered_documents() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md", r"D:\X\geheim\faq.html"]);
    lib.junction(r"C:\W\a", r"D:\X");
    lib.junction(r"C:\W\j", r"D:\X");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\a\notizen.md", r"C:\W\a\geheim\faq.html"])
    );

    lib.exclude(r"C:\W\j\geheim");
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\W\a\geheim\faq.html"]));
    assert_eq!(lib.library(), keys(&[r"C:\W\a\notizen.md"]));
}

#[test]
fn k53_7_a_folder_made_hidden_and_unreachable_loses_its_documents() {
    let lib = Lib::new(&[r"C:\Ablage"]);
    lib.files(&[r"C:\Ablage\Sub\notizen.md", r"C:\Ablage\budget.xlsx"]);
    lib.sync();
    lib.files.set_hidden(&p(r"C:\Ablage\Sub"), true).unwrap();
    lib.files
        .set_reachable(&p(r"C:\Ablage\Sub"), false)
        .unwrap();
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\Ablage\Sub\notizen.md"]));
    assert_eq!(lib.library(), keys(&[r"C:\Ablage\budget.xlsx"]));
}

#[test]
fn k53_8_documents_whose_skip_or_absence_cannot_be_seen_stay() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[
        r"C:\W\Sub\notizen.md",
        r"D:\X\faq.html",
        r"D:\Y\budget.xlsx",
    ]);
    lib.junction(r"C:\W\fern", r"D:\X");
    lib.junction(r"C:\W\fehlt", r"D:\Y");
    lib.sync();
    let before = lib.library();
    assert_eq!(before.len(), 3);

    // A hidden file in a directory that cannot be read.
    lib.files
        .set_hidden(&p(r"C:\W\Sub\notizen.md"), true)
        .unwrap();
    lib.files.set_reachable(&p(r"C:\W\Sub"), false).unwrap();
    // A junction whose target cannot be read, and one whose target is missing.
    lib.files.set_reachable(&p(r"D:\X"), false).unwrap();
    lib.files.remove(&p(r"D:\Y")).unwrap();
    let run = lib.sync();
    assert!(run.removed().is_empty(), "{:?}", run.results);
    assert_eq!(lib.library(), before);
}

#[test]
fn k53_9_the_exclusion_of_an_existing_hidden_file_stays() {
    let lib = Lib::new(&[r"C:\Ablage"]);
    lib.files(&[r"C:\Ablage\notizen.md", r"C:\Ablage\budget.xlsx"]);
    lib.files
        .set_hidden(&p(r"C:\Ablage\notizen.md"), true)
        .unwrap();
    lib.exclude(r"C:\Ablage\notizen.md");
    let run = lib.sync();
    assert_eq!(lib.excluded(), vec![p(r"C:\Ablage\notizen.md")]);
    assert!(
        !run.scope
            .iter()
            .any(|e| matches!(e, ScopeEvent::ExclusionRemoved { .. })),
        "{:?}",
        run.scope
    );
}

// --------------------------------------------- files only available online in Full (K54)

fn fixture_library() -> (Lib, String) {
    let lib = Lib::with_files(MockFiles::fixtures(), &[MockFiles::FIXTURE_FOLDER]);
    let online = format!(r"{}\pruefordnung.pdf", MockFiles::FIXTURE_FOLDER);
    let run = lib.sync();
    assert!(run.all_indexed(), "{:?}", run.results);
    (lib, online)
}

#[test]
fn k54_1_a_full_run_does_not_hash_an_indexed_file_only_available_online() {
    let (lib, online) = fixture_library();
    lib.files.set_online_only(&p(&online), true).unwrap();
    let hashes = lib.files.hash_count();
    let run = lib.sync_with(SyncMode::Full);
    assert!(
        matches!(run.status(&online), Some(FileStatus::Unchanged { .. })),
        "{:?}",
        run.status(&online)
    );
    assert_eq!(lib.files.hash_count() - hashes, run.results.len() - 1);
    assert_eq!(run.results.len(), 7);
}

#[test]
fn k54_2_a_normal_run_takes_the_shortcut_for_it_as_before() {
    let (lib, online) = fixture_library();
    lib.files.set_online_only(&p(&online), true).unwrap();
    let hashes = lib.files.hash_count();
    let run = lib.sync();
    assert!(matches!(
        run.status(&online),
        Some(FileStatus::Unchanged { .. })
    ));
    assert_eq!(lib.files.hash_count(), hashes);
}

#[test]
fn k54_3_a_changed_file_only_available_online_is_hashed_in_a_full_run() {
    let (lib, online) = fixture_library();
    lib.files.set_online_only(&p(&online), true).unwrap();
    lib.files.modify(&p(&online)).unwrap();
    let hashes = lib.files.hash_count();
    let run = lib.sync_with(SyncMode::Full);
    assert_eq!(lib.files.hash_count() - hashes, run.results.len());
    assert!(indexed(run.status(&online)), "{:?}", run.status(&online));
}

#[test]
fn k54_4_a_failed_or_queued_file_only_available_online_is_no_exception() {
    for status in [
        DocumentStatus::Failed {
            kind: ErrorKind::Parse,
            message: "kaputt".into(),
        },
        DocumentStatus::Queued,
    ] {
        let (lib, online) = fixture_library();
        let mut record = lib.record(&online).unwrap();
        record.status = status.clone();
        record.content_hash = None;
        block_on(lib.store.upsert_document(&record)).unwrap();
        lib.files.set_online_only(&p(&online), true).unwrap();
        let hashes = lib.files.hash_count();
        let run = lib.sync_with(SyncMode::Full);
        assert_eq!(
            lib.files.hash_count() - hashes,
            run.results.len(),
            "{status:?}"
        );
        assert!(
            indexed(run.status(&online)),
            "{status:?}: {:?}",
            run.results
        );
    }
}

// ------------------------------------------- hidden entries and packages on macOS (K49-mac)

/// A library whose mock file system follows the rule of macOS for names with a leading
/// `.`, on every platform.
fn mac_lib(watched: &[&str]) -> Lib {
    let lib = Lib::new(watched);
    lib.files.set_dot_names_hidden(true);
    lib
}

#[test]
fn k49_mac_1_dot_names_uf_hidden_and_packages_are_passed_over() {
    let lib = mac_lib(&[r"C:\Ablage"]);
    let skipped = [
        r"C:\Ablage\.notizen.md",
        r"C:\Ablage\.git\faq.html",
        r"C:\Ablage\Versteckt\schulung.pptx",
        r"C:\Ablage\Fotos.photoslibrary\wartung-scan.png",
        r"C:\Ablage\~$budget.xlsx",
    ];
    let others = [
        r"C:\Ablage\budget.xlsx",
        r"C:\Ablage\onboarding.docx",
        r"C:\Ablage\Unterordner\pruefordnung.pdf",
    ];
    lib.files(&skipped);
    lib.files(&others);
    // The flag `UF_HIDDEN` is the attribute hidden of the mock.
    lib.files
        .set_hidden(&p(r"C:\Ablage\Versteckt"), true)
        .unwrap();
    lib.files
        .set_package(&p(r"C:\Ablage\Fotos.photoslibrary"), true)
        .unwrap();

    let run = lib.sync();
    let mentioned = run.mentioned();
    for path in skipped {
        let k = key(&p(path));
        assert!(!lib.library().contains(&k), "{path} has a record");
        assert!(!mentioned.contains(&k), "{path} has an event or result");
    }
    for path in others {
        assert!(indexed(run.status(path)), "{path}: {:?}", run.status(path));
    }
    assert_eq!(run.results.len(), others.len());
}

#[test]
fn k49_mac_2_a_dot_uf_hidden_or_package_watched_folder_and_one_below_a_dot_folder_are_read() {
    let folders = [
        r"C:\.notizen",
        r"C:\Versteckt",
        r"C:\Archiv.photoslibrary",
        r"C:\.geheim\Ablage",
    ];
    let lib = mac_lib(&folders);
    lib.files(&[
        r"C:\.notizen\notizen.md",
        r"C:\Versteckt\faq.html",
        r"C:\Archiv.photoslibrary\wartung-scan.png",
        r"C:\.geheim\Ablage\budget.xlsx",
    ]);
    lib.files.set_hidden(&p(r"C:\Versteckt"), true).unwrap();
    lib.files
        .set_package(&p(r"C:\Archiv.photoslibrary"), true)
        .unwrap();

    let run = lib.sync();
    for folder in folders {
        assert!(
            run.scope.iter().any(|e| matches!(e,
                ScopeEvent::FolderAvailable { folder: f } if key(f) == key(&p(folder)))),
            "{folder}: {:?}",
            run.scope
        );
    }
    assert_eq!(run.results.len(), 4);
    assert!(run.all_indexed(), "{:?}", run.results);
}

#[test]
fn k49_mac_3_a_package_unmarked_again_is_indexed_by_the_next_run() {
    let lib = mac_lib(&[r"C:\Ablage"]);
    lib.file(r"C:\Ablage\Mappe.bundle\notizen.md");
    lib.files
        .set_package(&p(r"C:\Ablage\Mappe.bundle"), true)
        .unwrap();
    assert!(lib.sync().results.is_empty());
    assert!(lib.library().is_empty());

    lib.files
        .set_package(&p(r"C:\Ablage\Mappe.bundle"), false)
        .unwrap();
    let run = lib.sync();
    assert!(
        indexed(run.status(r"C:\Ablage\Mappe.bundle\notizen.md")),
        "{:?}",
        run.results
    );
}

#[test]
fn k49_mac_4_a_folder_made_a_package_or_dot_names_hidden_remove_their_documents() {
    let lib = Lib::new(&[r"C:\Ablage"]);
    lib.files.set_dot_names_hidden(false);
    lib.files(&[
        r"C:\Ablage\Mappe\notizen.md",
        r"C:\Ablage\.config\faq.html",
        r"C:\Ablage\budget.xlsx",
    ]);
    let run = lib.sync();
    assert!(run.all_indexed(), "{:?}", run.results);
    assert_eq!(run.results.len(), 3);

    lib.files.set_package(&p(r"C:\Ablage\Mappe"), true).unwrap();
    lib.files.set_dot_names_hidden(true);
    let run = lib.sync();
    assert_eq!(
        run.removed(),
        keys(&[r"C:\Ablage\.config\faq.html", r"C:\Ablage\Mappe\notizen.md"])
    );
    assert_eq!(lib.library(), keys(&[r"C:\Ablage\budget.xlsx"]));
}

#[test]
fn k49_mac_5_a_junction_with_a_dot_name_is_not_entered() {
    let lib = mac_lib(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md"]);
    lib.junction(r"C:\W\.verknuepfung", r"D:\X");
    lib.sync();
    assert!(lib.library().is_empty(), "{:?}", lib.library());
}

#[test]
fn k49_mac_6_windows_reads_dot_names_and_the_default_follows_the_platform() {
    assert_eq!(MockFiles::new().dot_names_hidden(), cfg!(not(windows)));
    assert_eq!(MockFiles::fixtures().dot_names_hidden(), cfg!(not(windows)));

    // The rule of Windows: only the attributes count, a leading `.` does not.
    let lib = Lib::new(&[r"C:\Ablage"]);
    lib.files.set_dot_names_hidden(false);
    lib.files(&[r"C:\Ablage\.ablage\notizen.md", r"C:\Ablage\.git\faq.html"]);
    let run = lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\Ablage\.ablage\notizen.md", r"C:\Ablage\.git\faq.html"])
    );
    assert!(run.all_indexed(), "{:?}", run.results);
}

// ---------------------------------------------------------------- the mock file system

#[test]
fn mock_files_follow_links_like_the_file_system() {
    let files = MockFiles::new();
    files.add_file(&p(r"D:\X\notizen.md")).unwrap();
    files.add_junction(&p(r"C:\W\j"), &p(r"D:\X")).unwrap();
    files.add_symlink(&p(r"C:\W\weg"), &p(r"D:\fehlt")).unwrap();
    assert!(files.is_dir(&p(r"C:\W\j")));
    assert!(files.exists(&p(r"C:\W\j\notizen.md")));
    assert!(files.readable(&p(r"C:\W\j")));
    // A link to nothing is missing and cannot be read.
    assert!(!files.exists(&p(r"C:\W\weg")));
    assert!(!files.readable(&p(r"C:\W\weg")));
    // Unreachable on the way through the junction.
    files.set_reachable(&p(r"D:\X"), false).unwrap();
    assert!(!files.readable(&p(r"C:\W\j")));
    // Nothing is created below a link; the mount point needs a volume root.
    assert!(matches!(
        files.add_file(&p(r"C:\W\j\neu.md")),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        files.add_mount_point(&p(r"C:\W\m"), &p(r"F:\Daten")),
        Err(Error::InvalidInput(_))
    ));
    // Removing a junction leaves its target.
    files.remove(&p(r"C:\W\j")).unwrap();
    assert!(!files.exists(&p(r"C:\W\j")));
    assert!(files.exists(&p(r"D:\X\notizen.md")));
}

// ------------------------------------------- rules (1) and (2) with an unreadable target

#[test]
fn k50_rule_1_compares_an_unreadable_target_by_its_resolved_path() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\notizen.md"]);
    lib.junction(r"C:\W\j", r"D:\X");
    lib.sync();
    assert_eq!(lib.library(), keys(&[r"C:\W\j\notizen.md"]));

    // The target is now a watched folder that cannot be read: the junction is not
    // followed, so its document is gone, although the target cannot be read.
    lib.set_watched(&[r"C:\W", r"D:\X"]);
    lib.files.set_reachable(&p(r"D:\X"), false).unwrap();
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\W\j\notizen.md"]));
    assert!(lib.library().is_empty(), "{:?}", lib.library());
}

#[test]
fn k50_rule_2_compares_an_unreadable_target_with_the_resolved_exclusions() {
    let lib = Lib::new(&[r"C:\W"]);
    lib.files(&[r"D:\X\Sub\faq.html", r"C:\W\notizen.md"]);
    lib.junction(r"C:\W\j", r"D:\X\Sub");
    lib.sync();
    assert_eq!(
        lib.library(),
        keys(&[r"C:\W\j\faq.html", r"C:\W\notizen.md"])
    );

    // `C:\W\e` leads to `D:\X` and is excluded; the unreadable target of `C:\W\j` lies
    // in it, so nothing is entered and the document is gone.
    lib.junction(r"C:\W\e", r"D:\X");
    lib.exclude(r"C:\W\e");
    lib.files.set_reachable(&p(r"D:\X\Sub"), false).unwrap();
    let run = lib.sync();
    assert_eq!(run.removed(), keys(&[r"C:\W\j\faq.html"]));
    assert_eq!(lib.library(), keys(&[r"C:\W\notizen.md"]));
    assert_eq!(lib.excluded(), vec![p(r"C:\W\e")]);
}

// ------------------------------------- a watched folder that is a link to nothing

#[test]
fn a_watched_folder_that_is_a_link_or_junction_to_nothing_is_not_found() {
    let lib = Lib::new(&[r"C:\Verbindung", r"C:\Verweis"]);
    lib.junction(r"C:\Verbindung", r"D:\Fehlt");
    lib.files
        .add_symlink(&p(r"C:\Verweis"), &p(r"D:\AuchWeg"))
        .unwrap();
    let run = lib.sync();
    let kinds: Vec<ErrorKind> = run
        .scope
        .iter()
        .filter_map(|e| match e {
            ScopeEvent::FolderUnavailable { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, vec![ErrorKind::NotFound, ErrorKind::NotFound]);
}

#[test]
fn mock_files_refuse_every_change_through_a_link() {
    let files = MockFiles::new();
    files.add_file(&p(r"D:\X\notizen.md")).unwrap();
    files.add_junction(&p(r"C:\W\j"), &p(r"D:\X")).unwrap();
    let through = p(r"C:\W\j\notizen.md");
    let results = [
        files.modify(&through),
        files.modify_keeping_time(&through),
        files.modify_keeping_metadata(&through),
        files.touch(&through),
        files.remove(&through),
        files.set_hidden(&through, true),
        files.set_system(&through, true),
        files.set_online_only(&through, true),
        files.add_junction(&through, &p(r"D:\Y")),
    ];
    for (i, result) in results.iter().enumerate() {
        assert!(
            matches!(result, Err(Error::InvalidInput(_))),
            "{i}: {result:?}"
        );
    }
    // The file behind the junction is unchanged; the junction itself takes attributes.
    let hashes = files.hash_count();
    assert!(files.exists(&through));
    assert_eq!(files.hash_count(), hashes);
    files.set_hidden(&p(r"C:\W\j"), true).unwrap();
    files.modify(&p(r"D:\X\notizen.md")).unwrap();
    files.remove(&p(r"C:\W\j")).unwrap();
    assert!(files.exists(&p(r"D:\X\notizen.md")));
}
