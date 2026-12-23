//! Test harness: a library over the mock chain of `kb-core` and a [`FileIngestor`],
//! with real files in a test folder of its own that is removed afterwards (also when a
//! test fails; rights taken away for a test are given back first).
#![allow(dead_code)]

mod fast;
mod load;
mod track;

#[allow(unused_imports)]
pub use fast::*;
#[allow(unused_imports)]
pub use load::*;
#[allow(unused_imports)]
pub use track::*;

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kb_core::mock::*;
use kb_core::*;
use kb_ingest::FileIngestor;
use tempfile::TempDir;
use tokio::runtime::Runtime;

/// The components a test library is built from; tests wrap them as needed.
pub struct Parts {
    pub parser: Arc<dyn Parser>,
    pub chunker: Arc<dyn Chunker>,
    pub embedder: Arc<dyn Embedder>,
    pub index: Arc<dyn Index>,
    pub store: Arc<dyn Store>,
}

/// The fixture file names `MockParser` knows.
pub const FIXTURES: [&str; 7] = [
    "budget.xlsx",
    "faq.html",
    "notizen.md",
    "onboarding.docx",
    "pruefordnung.pdf",
    "schulung.pptx",
    "wartung-scan.png",
];

pub fn runtime() -> Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_time()
        .build()
        .unwrap()
}

/// One run: its results, file events and scope events.
#[derive(Debug, Default)]
pub struct Outcome {
    pub results: Vec<FileResult>,
    pub events: Vec<IngestEvent>,
    pub scope: Vec<ScopeEvent>,
}

pub fn key(path: &Path) -> String {
    path_key(path).unwrap()
}

/// The id of a document by ADR 0172: `doc-` and 16 hex digits of the SHA-256 of the
/// path key.
pub fn doc_id(path: &Path) -> DocumentId {
    let digest = content_hash(key(path).as_bytes()).unwrap();
    DocumentId::new(format!("doc-{}", &digest[..16]))
}

impl Outcome {
    pub fn status(&self, path: &Path) -> Option<&FileStatus> {
        self.results
            .iter()
            .find(|r| key(&r.path) == key(path))
            .map(|r| &r.status)
    }

    pub fn mentioned(&self) -> Vec<String> {
        self.results
            .iter()
            .map(|r| &r.path)
            .chain(self.events.iter().map(|e| &e.path))
            .map(|p| key(p))
            .collect()
    }

    pub fn removed(&self) -> Vec<String> {
        let mut removed: Vec<String> = self
            .results
            .iter()
            .filter(|r| matches!(r.status, FileStatus::Removed { .. }))
            .map(|r| key(&r.path))
            .collect();
        removed.sort();
        removed
    }

    pub fn all_indexed(&self) -> bool {
        self.results
            .iter()
            .all(|r| matches!(r.status, FileStatus::Indexed { .. }))
    }

    pub fn count(&self, f: impl Fn(&FileStatus) -> bool) -> usize {
        self.results.iter().filter(|r| f(&r.status)).count()
    }

    pub fn unavailable(&self) -> Vec<ErrorKind> {
        self.scope
            .iter()
            .filter_map(|e| match e {
                ScopeEvent::FolderUnavailable { kind, .. } => Some(*kind),
                _ => None,
            })
            .collect()
    }

    pub fn available(&self) -> Vec<PathBuf> {
        self.scope
            .iter()
            .filter_map(|e| match e {
                ScopeEvent::FolderAvailable { folder } => Some(folder.clone()),
                _ => None,
            })
            .collect()
    }
}

pub fn indexed(status: Option<&FileStatus>) -> bool {
    matches!(status, Some(FileStatus::Indexed { .. }))
}

pub fn unchanged(status: Option<&FileStatus>) -> bool {
    matches!(status, Some(FileStatus::Unchanged { .. }))
}

/// A library over the mock chain and a [`FileIngestor`], in a test folder of its own.
pub struct Lib {
    /// Removes the test folder when the library is dropped.
    dir: Option<TempDir>,
    /// The test folder, canonical, with long names.
    pub root: PathBuf,
    pub store: Arc<dyn Store>,
    pub index: Arc<MockIndex>,
    pub embedder: Arc<dyn Embedder>,
    pub ingestor: Arc<FileIngestor>,
    pub kb: Arc<KnowledgeBase>,
    pub events: Arc<Mutex<Vec<IngestEvent>>>,
    pub scope: Arc<Mutex<Vec<ScopeEvent>>>,
    pub rt: Runtime,
    /// Paths whose rights were taken away; given back before the folder is removed.
    denied: Mutex<Vec<PathBuf>>,
}

impl Drop for Lib {
    fn drop(&mut self) {
        for path in self.denied.lock().unwrap().drain(..) {
            give_back(&path);
        }
        if let Some(dir) = self.dir.take() {
            // Attributes do not block removal; a missing folder is fine.
            let _ = dir.close();
        }
    }
}

pub fn user() -> String {
    std::env::var("USERNAME").unwrap_or_default()
}

/// Gives the own user the rights back that [`Lib::deny`] took away.
#[cfg(windows)]
fn give_back(path: &Path) {
    let _ = Command::new("icacls")
        .arg(path)
        .args(["/remove:d", &user()])
        .output();
}

#[cfg(not(windows))]
fn give_back(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mode = if path.is_dir() { 0o755 } else { 0o644 };
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

/// The mock chain without wrappers.
pub fn mock_parts() -> (Parts, Arc<dyn Store>, Arc<MockIndex>) {
    parts_over(Arc::new(MockStore::new()))
}

/// The mock chain over `store`.
pub fn parts_over(store: Arc<dyn Store>) -> (Parts, Arc<dyn Store>, Arc<MockIndex>) {
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
    let index = Arc::new(MockIndex::new(embedder.space(), 0.5));
    let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
    let parts = Parts {
        parser: Arc::new(MockParser::new()),
        chunker: Arc::new(MockChunker::new(tokens, 400)),
        embedder,
        index: Arc::clone(&index) as Arc<dyn Index>,
        store: Arc::clone(&store),
    };
    (parts, store, index)
}

impl Lib {
    pub fn new() -> Self {
        Self::build(|_| {}, |i| i)
    }

    /// A library whose components `wrap` may replace, and whose ingestor `configure`
    /// may adjust.
    pub fn build(
        wrap: impl FnOnce(&mut Parts),
        configure: impl FnOnce(FileIngestor) -> FileIngestor,
    ) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("kb-ingest-test-")
            .tempdir()
            .unwrap();
        let root = canonical_path(&fs::canonicalize(dir.path()).unwrap()).unwrap();
        Self::build_in(Some(dir), root, wrap, configure)
    }

    /// A second library over the same folder and the same store and index (a new
    /// ingestor), without owning the folder.
    pub fn sibling(
        &self,
        wrap: impl FnOnce(&mut Parts),
        configure: impl FnOnce(FileIngestor) -> FileIngestor,
    ) -> Self {
        let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
        let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
        let mut parts = Parts {
            parser: Arc::new(MockParser::new()),
            chunker: Arc::new(MockChunker::new(tokens, 400)),
            embedder: Arc::clone(&embedder),
            index: Arc::clone(&self.index) as Arc<dyn Index>,
            store: Arc::clone(&self.store),
        };
        wrap(&mut parts);
        Self::assemble(
            None,
            self.root.clone(),
            parts,
            Arc::clone(&self.store),
            Arc::clone(&self.index),
            configure,
        )
    }

    fn build_in(
        dir: Option<TempDir>,
        root: PathBuf,
        wrap: impl FnOnce(&mut Parts),
        configure: impl FnOnce(FileIngestor) -> FileIngestor,
    ) -> Self {
        let (mut parts, store, index) = mock_parts();
        wrap(&mut parts);
        Self::assemble(dir, root, parts, store, index, configure)
    }

    /// Like [`Lib::build`], over a [`FastStore`] instead of the `MockStore` (for runs
    /// over thousands of files, where the linear search of the `MockStore` dominates).
    pub fn build_fast(
        wrap: impl FnOnce(&mut Parts),
        configure: impl FnOnce(FileIngestor) -> FileIngestor,
    ) -> Self {
        let dir = tempfile::Builder::new()
            .prefix("kb-ingest-test-")
            .tempdir()
            .unwrap();
        let root = canonical_path(&fs::canonicalize(dir.path()).unwrap()).unwrap();
        let (mut parts, store, index) = parts_over(Arc::new(FastStore::default()));
        wrap(&mut parts);
        Self::assemble(Some(dir), root, parts, store, index, configure)
    }

    fn assemble(
        dir: Option<TempDir>,
        root: PathBuf,
        parts: Parts,
        store: Arc<dyn Store>,
        index: Arc<MockIndex>,
        configure: impl FnOnce(FileIngestor) -> FileIngestor,
    ) -> Self {
        let ingestor = Arc::new(configure(FileIngestor::new(
            parts.parser,
            parts.chunker,
            Arc::clone(&parts.embedder),
            parts.index,
            Arc::clone(&parts.store),
        )));
        let answerer = Arc::new(MockAnswerer::new(
            Arc::clone(&parts.embedder),
            Arc::clone(&index) as Arc<dyn Index>,
            None,
            Arc::new(MockGenerator::new("")),
            PipelineConfig::default(),
        ));
        let kb = Arc::new(KnowledgeBase::new(
            Arc::clone(&ingestor) as Arc<dyn Ingestor>,
            answerer,
            parts.store,
        ));
        Self {
            dir,
            root,
            store,
            index,
            embedder: parts.embedder,
            ingestor,
            kb,
            events: Arc::default(),
            scope: Arc::default(),
            rt: runtime(),
            denied: Mutex::default(),
        }
    }

    /// Absolute path of `rel` in the test folder.
    /// `rel` is written in Windows form (`W\\a.md`), as [`fixture_path`] maps it.
    pub fn p(&self, rel: &str) -> PathBuf {
        if rel.is_empty() {
            self.root.clone()
        } else {
            self.root.join(fixtures::fixture_path(rel))
        }
    }

    pub fn key(&self, rel: &str) -> String {
        key(&self.p(rel))
    }

    /// Sorted path keys of `rels`.
    pub fn keys(&self, rels: &[&str]) -> Vec<String> {
        let mut keys: Vec<String> = rels.iter().map(|r| self.key(r)).collect();
        keys.sort();
        keys
    }

    /// Writes `content` to `rel`, creating its folders.
    pub fn write(&self, rel: &str, content: &[u8]) {
        let path = self.p(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, content).unwrap();
    }

    /// Creates a file with content of its own (its path).
    pub fn file(&self, rel: &str) {
        self.write(rel, format!("content of {rel}").as_bytes());
    }

    pub fn files(&self, rels: &[&str]) {
        for rel in rels {
            self.file(rel);
        }
    }

    pub fn dir(&self, rel: &str) {
        fs::create_dir_all(self.p(rel)).unwrap();
    }

    /// Changes the content (and size) of a file.
    pub fn modify(&self, rel: &str) {
        let path = self.p(rel);
        let mut content = fs::read(&path).unwrap();
        content.extend_from_slice(b" changed");
        fs::write(&path, content).unwrap();
    }

    pub fn remove(&self, rel: &str) {
        let path = self.p(rel);
        let meta = fs::symlink_metadata(&path).unwrap();
        if meta.is_dir() && !meta.file_type().is_symlink() {
            fs::remove_dir_all(&path).unwrap();
        } else if meta.file_type().is_symlink() && meta.is_dir() {
            fs::remove_dir(&path).unwrap();
        } else {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(_) => fs::remove_dir(&path).unwrap(),
            }
        }
    }

    /// A junction at `rel` to `target` (relative to the test folder unless absolute).
    #[cfg(windows)]
    pub fn junction(&self, rel: &str, target: &str) {
        let target_path = if Path::new(target).is_absolute() {
            PathBuf::from(target)
        } else {
            self.p(target)
        };
        let path = self.p(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        junction::create(&target_path, &path).unwrap();
    }

    /// A symbolic link to a folder; `false` if symbolic links cannot be created here
    /// (developer mode off).
    pub fn symlink_dir(&self, rel: &str, target: &str) -> bool {
        let path = self.p(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_dir(self.p(target), &path);
        #[cfg(not(windows))]
        let made = std::os::unix::fs::symlink(self.p(target), &path);
        made.is_ok()
    }

    pub fn symlink_file(&self, rel: &str, target: &str) -> bool {
        let path = self.p(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        #[cfg(windows)]
        let made = std::os::windows::fs::symlink_file(self.p(target), &path);
        #[cfg(not(windows))]
        let made = std::os::unix::fs::symlink(self.p(target), &path);
        made.is_ok()
    }

    /// Sets attributes with `attrib` (`+h`, `-h`, `+s`, `+o`, ...), on the entry itself
    /// (`/L`: a link or junction, not its target).
    #[cfg(windows)]
    pub fn attrib(&self, rel: &str, flags: &[&str]) {
        let status = Command::new("attrib")
            .args(flags)
            .arg("/L")
            .arg(self.p(rel))
            .status()
            .unwrap();
        assert!(status.success(), "attrib {flags:?} {rel}");
    }

    /// Sets or clears flags with `chflags` (`hidden`, `nohidden`), on the entry itself
    /// (`-h`: a link, not its target).
    #[cfg(target_os = "macos")]
    pub fn chflags(&self, rel: &str, flags: &str) {
        let status = std::process::Command::new("chflags")
            .arg("-h")
            .arg(flags)
            .arg(self.p(rel))
            .status()
            .unwrap();
        assert!(status.success(), "chflags {flags} {rel}");
    }

    /// Lets the file `rel` be only available online (`on`) or not: on Windows the
    /// attribute offline (`attrib +O`), elsewhere the test hook for dataless files
    /// (`kb_ingest::mark_dataless`), because the flag `SF_DATALESS` can be set only by
    /// a File Provider such as iCloud Drive.
    pub fn set_online(&self, rel: &str, on: bool) {
        #[cfg(windows)]
        self.attrib(rel, &[if on { "+O" } else { "-O" }]);
        #[cfg(not(windows))]
        kb_ingest::mark_dataless(&self.p(rel), on);
    }

    /// Takes away the right to list (folder) or read (file) for the own user.
    #[cfg(windows)]
    pub fn deny(&self, rel: &str) {
        let path = self.p(rel);
        let rights = if path.is_dir() { "(RD)" } else { "(R)" };
        let output = Command::new("icacls")
            .arg(&path)
            .args(["/deny", &format!("{}:{rights}", user())])
            .output()
            .unwrap();
        assert!(output.status.success(), "icacls deny {rel}: {output:?}");
        self.denied.lock().unwrap().push(path);
    }

    /// Takes away the right to list (folder) or read (file) for the own user: on unix
    /// all rights of the entry (`chmod 000`).
    #[cfg(not(windows))]
    pub fn deny(&self, rel: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = self.p(rel);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        self.denied.lock().unwrap().push(path);
    }

    /// Gives the right back.
    pub fn allow(&self, rel: &str) {
        let path = self.p(rel);
        give_back(&path);
        self.denied.lock().unwrap().retain(|p| *p != path);
    }

    pub fn update(&self, change: impl FnOnce(&mut Settings) + Send + 'static) {
        self.rt
            .block_on(self.store.update_settings(Box::new(move |s| {
                change(s);
                Ok(())
            })))
            .unwrap();
    }

    /// Sets the watched folders (relative to the test folder).
    pub fn set_watched(&self, rels: &[&str]) {
        let folders: Vec<PathBuf> = rels.iter().map(|r| self.p(r)).collect();
        self.update(move |s| s.watched_folders = folders);
    }

    /// Adds an exclusion without the checks of `Settings::exclude`.
    pub fn exclude(&self, rel: &str) {
        let path = self.p(rel);
        self.update(move |s| s.excluded.push(path));
    }

    pub fn excluded(&self) -> Vec<PathBuf> {
        self.rt.block_on(self.store.settings()).unwrap().excluded
    }

    pub fn progress(&self) -> ProgressCallback {
        let events = Arc::clone(&self.events);
        Arc::new(move |e| events.lock().unwrap().push(e))
    }

    pub fn scope_callback(&self) -> ScopeCallback {
        let scope = Arc::clone(&self.scope);
        Arc::new(move |e| scope.lock().unwrap().push(e))
    }

    pub fn clear(&self) {
        self.events.lock().unwrap().clear();
        self.scope.lock().unwrap().clear();
    }

    pub fn try_sync(&self, mode: SyncMode) -> Result<Outcome> {
        self.clear();
        let results = self.rt.block_on(self.kb.sync(
            self.progress(),
            self.scope_callback(),
            mode,
            CancellationToken::new(),
        ))?;
        Ok(Outcome {
            results,
            events: self.events.lock().unwrap().clone(),
            scope: self.scope.lock().unwrap().clone(),
        })
    }

    pub fn sync(&self) -> Outcome {
        self.sync_with(SyncMode::Normal)
    }

    pub fn sync_with(&self, mode: SyncMode) -> Outcome {
        self.try_sync(mode).unwrap()
    }

    /// Path keys of all records, sorted.
    pub fn library(&self) -> Vec<String> {
        let mut paths: Vec<String> = self
            .rt
            .block_on(self.store.documents())
            .unwrap()
            .iter()
            .map(|r| key(&r.path))
            .collect();
        paths.sort();
        paths
    }

    pub fn records(&self) -> Vec<DocumentRecord> {
        self.rt.block_on(self.store.documents()).unwrap()
    }

    pub fn record(&self, rel: &str) -> Option<DocumentRecord> {
        self.rt
            .block_on(self.store.document_by_path(&self.p(rel)))
            .unwrap()
    }

    pub fn content(&self, id: &DocumentId) -> Option<Document> {
        self.rt.block_on(self.store.content(id)).unwrap()
    }

    /// Chunks of `id` in the index: a vector search filtered to the document with
    /// `limit` `u32::MAX`.
    pub fn hits_of(&self, id: &DocumentId) -> Vec<SearchHit> {
        let request = SearchRequest {
            text: "Prüfung Gerät Wartung Budget".into(),
            limit: u32::MAX,
            documents: Some(vec![id.clone()]),
            mode: SearchMode::Vector,
        };
        let embedding = self
            .rt
            .block_on(self.embedder.embed_query(&request.text))
            .unwrap();
        self.rt
            .block_on(self.index.search(&request, &embedding))
            .unwrap()
    }

    /// Waits until `check` holds, at most `limit`.
    pub fn wait_for(&self, limit: Duration, mut check: impl FnMut(&Self) -> bool) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed() < limit {
            if check(self) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        check(self)
    }
}

/// Checks invariants I1 and I2 of H33 on store and index: every `Indexed` record has a
/// hash, stored content with that hash and exactly its number of chunks, all with that
/// hash; no chunks and no content without a record.
pub fn invariants(lib: &Lib, ids: &[DocumentId]) -> Result<(), String> {
    for record in lib.records() {
        if let DocumentStatus::Indexed { chunks } = record.status {
            let hash = record
                .content_hash
                .clone()
                .ok_or(format!("{} indexed without hash", record.id))?;
            let content = lib
                .content(&record.id)
                .ok_or(format!("{} indexed without content", record.id))?;
            if content.source.content_hash != hash {
                return Err(format!("{} content of another version", record.id));
            }
            let hits = lib.hits_of(&record.id);
            if hits.len() != chunks as usize {
                return Err(format!(
                    "{} has {} chunks, record says {chunks}",
                    record.id,
                    hits.len()
                ));
            }
            if hits
                .iter()
                .any(|h| h.chunk.provenance.source.content_hash != hash)
            {
                return Err(format!("{} chunks of another version", record.id));
            }
        } else if record.content_hash.is_some() {
            return Err(format!("{} not indexed but with hash", record.id));
        }
    }
    let known: Vec<DocumentId> = lib.records().into_iter().map(|r| r.id).collect();
    for id in ids {
        if known.contains(id) {
            continue;
        }
        if !lib.hits_of(id).is_empty() {
            return Err(format!("chunks of {id} without record"));
        }
        if lib.content(id).is_some() {
            return Err(format!("content of {id} without record"));
        }
    }
    Ok(())
}

impl Lib {
    pub fn record_by_id(&self, id: &DocumentId) -> Option<DocumentRecord> {
        self.rt.block_on(self.store.document(id)).unwrap()
    }
}

/// [`MockParser`] for any file name: the fixture document of the same format, unless
/// the name starts with `kaputt` (then `Parse`) or the file content starts with
/// `fixture:` and a fixture name (then that fixture).
pub struct FormatParser(pub MockParser);

impl FormatParser {
    pub fn new() -> Self {
        Self(MockParser::new())
    }
}

#[async_trait]
impl Parser for FormatParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        if source.name.starts_with("kaputt") {
            return Err(Error::Parse(format!("broken file {}", source.name)));
        }
        let named = fs::read(&source.path)
            .ok()
            .and_then(|c| c.strip_prefix(b"fixture:").map(<[u8]>::to_vec))
            .and_then(|c| String::from_utf8(c).ok())
            .and_then(|name| FIXTURES.into_iter().find(|f| *f == name.trim()));
        let fixture = match named {
            Some(name) => name,
            None => match DocumentFormat::from_path(&source.path) {
                Some(DocumentFormat::Pdf) => "pruefordnung.pdf",
                Some(DocumentFormat::Image) => "wartung-scan.png",
                Some(DocumentFormat::Docx) => "onboarding.docx",
                Some(DocumentFormat::Pptx) => "schulung.pptx",
                Some(DocumentFormat::Xlsx | DocumentFormat::Xlsb) => "budget.xlsx",
                Some(DocumentFormat::Html) => "faq.html",
                Some(DocumentFormat::Markdown) | None => "notizen.md",
            },
        };
        let renamed = SourceFile {
            name: fixture.into(),
            ..source.clone()
        };
        let mut document = self.0.parse(&renamed, cancel).await?;
        document.source = source.clone();
        Ok(document)
    }
}

// ---------------------------------------------------------------- hooks on every component

/// A call of a component, as seen by [`Hooks`]. File names are display names.
#[derive(Debug, Clone, PartialEq)]
pub enum Call {
    Parse(String),
    Chunk(String),
    Embed(String),
    IndexAdd(String),
    IndexDelete(DocumentId),
    Upsert(String, DocumentStatus),
    SaveContent(String),
    StoreDelete(DocumentId),
    Settings,
    UpdateSettings,
}

impl Call {
    /// The file name of the call, if it has one.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Parse(n)
            | Self::Chunk(n)
            | Self::Embed(n)
            | Self::IndexAdd(n)
            | Self::Upsert(n, _)
            | Self::SaveContent(n) => Some(n),
            _ => None,
        }
    }
}

type HookFn = Arc<dyn Fn(&Call) -> Result<()> + Send + Sync>;

/// Logs every call of the wrapped components and lets a test fail, delay or panic one.
/// The hook runs inside the call, before the wrapped component.
#[derive(Default)]
pub struct Hooks {
    hook: Mutex<Option<HookFn>>,
    log: Mutex<Vec<Call>>,
    /// While set, the embedder returns one vector too few.
    pub drop_vector: std::sync::atomic::AtomicBool,
    cut: Mutex<Option<(Cut, usize)>>,
    /// Set once a write hangs at the cut.
    pub cut_hit: std::sync::atomic::AtomicBool,
    /// While set, every write of store and index first waits this long without
    /// blocking, like a real store that gives up control while it writes.
    pub write_delay: Mutex<Option<Duration>>,
    /// While set, a write matching the first part waits, without blocking, until the
    /// second part is `true` (at most 30 s), before the delay and the hook.
    gate: Mutex<Option<Gate>>,
}

/// See [`Hooks::set_gate`].
type Gate = (fn(&Call) -> bool, Arc<dyn Fn() -> bool + Send + Sync>);

/// A hard cut (H33): the `k`-th write matching `matches` never returns, before or
/// after it reached the wrapped component.
#[derive(Clone, Copy)]
pub struct Cut {
    pub matches: fn(&Call) -> bool,
    pub k: usize,
    pub after: bool,
}

impl Hooks {
    pub fn set(&self, hook: impl Fn(&Call) -> Result<()> + Send + Sync + 'static) {
        *self.hook.lock().unwrap() = Some(Arc::new(hook));
    }

    pub fn clear(&self) {
        *self.hook.lock().unwrap() = None;
    }

    pub fn calls(&self) -> Vec<Call> {
        self.log.lock().unwrap().clone()
    }

    pub fn reset_calls(&self) {
        self.log.lock().unwrap().clear();
    }

    /// Calls of parser, chunker, embedder or `Index::add`.
    pub fn pipeline_calls(&self) -> Vec<Call> {
        self.calls()
            .into_iter()
            .filter(|c| {
                matches!(
                    c,
                    Call::Parse(_) | Call::Chunk(_) | Call::Embed(_) | Call::IndexAdd(_)
                )
            })
            .collect()
    }

    /// Holds every write matching `matches` until `open` is `true`.
    pub fn set_gate(
        &self,
        matches: fn(&Call) -> bool,
        open: impl Fn() -> bool + Send + Sync + 'static,
    ) {
        *self.gate.lock().unwrap() = Some((matches, Arc::new(open)));
    }

    pub fn clear_gate(&self) {
        *self.gate.lock().unwrap() = None;
    }

    pub fn set_cut(&self, cut: Cut) {
        *self.cut.lock().unwrap() = Some((cut, 0));
    }

    /// A write: the gate, the delay, the hook, then the cut before, the write itself and
    /// the cut after.
    async fn write<T>(
        &self,
        call: Call,
        write: impl std::future::Future<Output = Result<T>>,
    ) -> Result<T> {
        let gate = self.gate.lock().unwrap().clone();
        if let Some((matches, open)) = gate
            && matches(&call)
        {
            let limit = std::time::Instant::now() + Duration::from_secs(30);
            while !open() && std::time::Instant::now() < limit {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
        let delay = *self.write_delay.lock().unwrap();
        if let Some(delay) = delay {
            tokio::time::sleep(delay).await;
        }
        self.check(call.clone())?;
        let (number, cut) = {
            let mut guard = self.cut.lock().unwrap();
            match guard.as_mut() {
                Some((cut, seen)) if (cut.matches)(&call) => {
                    *seen += 1;
                    (*seen, Some(*cut))
                }
                _ => (0, None),
            }
        };
        let hang = |after: bool| cut.is_some_and(|c| c.k == number && c.after == after);
        if hang(false) {
            self.cut_hit
                .store(true, std::sync::atomic::Ordering::SeqCst);
            std::future::pending::<()>().await;
        }
        let value = write.await?;
        if hang(true) {
            self.cut_hit
                .store(true, std::sync::atomic::Ordering::SeqCst);
            std::future::pending::<()>().await;
        }
        Ok(value)
    }

    fn check(&self, call: Call) -> Result<()> {
        self.log.lock().unwrap().push(call.clone());
        let hook = self.hook.lock().unwrap().clone();
        match hook {
            Some(hook) => hook(&call),
            None => Ok(()),
        }
    }

    /// Wraps all five components of `parts`.
    pub fn wrap(self: &Arc<Self>, parts: &mut Parts) {
        parts.parser = Arc::new(HookParser(Arc::clone(&parts.parser), Arc::clone(self)));
        parts.chunker = Arc::new(HookChunker(Arc::clone(&parts.chunker), Arc::clone(self)));
        parts.embedder = Arc::new(HookEmbedder(Arc::clone(&parts.embedder), Arc::clone(self)));
        parts.index = Arc::new(HookIndex(Arc::clone(&parts.index), Arc::clone(self)));
        parts.store = Arc::new(HookStore(Arc::clone(&parts.store), Arc::clone(self)));
    }
}

/// A library whose components all run through `hooks`.
pub fn hooked_lib(hooks: &Arc<Hooks>, configure: impl FnOnce(FileIngestor) -> FileIngestor) -> Lib {
    Lib::build(|parts| hooks.wrap(parts), configure)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub struct HookParser(pub Arc<dyn Parser>, pub Arc<Hooks>);

#[async_trait]
impl Parser for HookParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        self.1.check(Call::Parse(source.name.clone()))?;
        self.0.parse(source, cancel).await
    }
}

pub struct HookChunker(pub Arc<dyn Chunker>, pub Arc<Hooks>);

#[async_trait]
impl Chunker for HookChunker {
    async fn chunk(&self, document: &Document) -> Result<Vec<Chunk>> {
        self.1.check(Call::Chunk(document.source.name.clone()))?;
        self.0.chunk(document).await
    }
}

pub struct HookEmbedder(pub Arc<dyn Embedder>, pub Arc<Hooks>);

#[async_trait]
impl Embedder for HookEmbedder {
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
        let name = chunks
            .first()
            .map(|c| c.provenance.source.name.clone())
            .unwrap_or_default();
        self.1.check(Call::Embed(name))?;
        let mut vectors = self.0.embed_documents(chunks, cancel).await?;
        if self.1.drop_vector.load(std::sync::atomic::Ordering::SeqCst) {
            vectors.pop();
        }
        Ok(vectors)
    }
}

pub struct HookIndex(pub Arc<dyn Index>, pub Arc<Hooks>);

#[async_trait]
impl Index for HookIndex {
    fn space(&self) -> EmbeddingSpace {
        self.0.space()
    }

    async fn add(&self, entries: &[IndexEntry]) -> Result<()> {
        let name = entries
            .first()
            .map(|e| e.chunk.provenance.source.name.clone())
            .unwrap_or_default();
        self.1
            .write(Call::IndexAdd(name), self.0.add(entries))
            .await
    }

    async fn delete_document(&self, id: &DocumentId) -> Result<()> {
        self.1
            .write(Call::IndexDelete(id.clone()), self.0.delete_document(id))
            .await
    }

    async fn search(&self, request: &SearchRequest, embedding: &[f32]) -> Result<Vec<SearchHit>> {
        self.0.search(request, embedding).await
    }
}

pub struct HookStore(pub Arc<dyn Store>, pub Arc<Hooks>);

#[async_trait]
impl Store for HookStore {
    async fn upsert_document(&self, record: &DocumentRecord) -> Result<()> {
        let call = Call::Upsert(file_name(&record.path), record.status.clone());
        self.1.write(call, self.0.upsert_document(record)).await
    }
    async fn document(&self, id: &DocumentId) -> Result<Option<DocumentRecord>> {
        self.0.document(id).await
    }
    async fn document_by_path(&self, path: &Path) -> Result<Option<DocumentRecord>> {
        self.0.document_by_path(path).await
    }
    async fn documents(&self) -> Result<Vec<DocumentRecord>> {
        self.0.documents().await
    }
    async fn delete_document(&self, id: &DocumentId) -> Result<()> {
        self.1
            .write(Call::StoreDelete(id.clone()), self.0.delete_document(id))
            .await
    }
    async fn save_content(&self, document: &Document) -> Result<()> {
        let call = Call::SaveContent(document.source.name.clone());
        self.1.write(call, self.0.save_content(document)).await
    }
    async fn content(&self, id: &DocumentId) -> Result<Option<Document>> {
        self.0.content(id).await
    }
    async fn save_chat(&self, chat: &Chat) -> Result<()> {
        self.0.save_chat(chat).await
    }
    async fn chat(&self, id: &ChatId) -> Result<Option<Chat>> {
        self.0.chat(id).await
    }
    async fn chats(&self) -> Result<Vec<ChatSummary>> {
        self.0.chats().await
    }
    async fn delete_chat(&self, id: &ChatId) -> Result<()> {
        self.0.delete_chat(id).await
    }
    async fn settings(&self) -> Result<Settings> {
        self.1.check(Call::Settings)?;
        self.0.settings().await
    }
    async fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.0.save_settings(settings).await
    }
    async fn update_settings(&self, update: SettingsUpdate) -> Result<Settings> {
        self.1
            .write(Call::UpdateSettings, self.0.update_settings(update))
            .await
    }
}
