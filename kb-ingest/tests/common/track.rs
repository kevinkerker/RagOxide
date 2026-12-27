//! Tracking files in progress, checking progress events and running `watch`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use kb_core::*;
use kb_ingest::FileIngestor;

use super::{Lib, Parts, key};

/// Sees which files are between the start of parsing and the end of `Index::add`, how
/// often each file is parsed, and holds or slows the parser on request.
#[derive(Default)]
pub struct Tracker {
    active: Mutex<Vec<DocumentId>>,
    /// Most files in progress at once.
    pub max: AtomicUsize,
    /// Times a file was started while it was already in progress.
    pub overlaps: AtomicUsize,
    parses: Mutex<HashMap<String, usize>>,
    /// Time each parse takes.
    pub delay: Mutex<Duration>,
    /// While set, the parser waits until the token is cancelled (the gate opens).
    gate: Mutex<Option<CancellationToken>>,
}

impl Tracker {
    pub fn parses(&self, name: &str) -> usize {
        self.parses.lock().unwrap().get(name).copied().unwrap_or(0)
    }

    pub fn total_parses(&self) -> usize {
        self.parses.lock().unwrap().values().sum()
    }

    pub fn set_delay(&self, delay: Duration) {
        *self.delay.lock().unwrap() = delay;
    }

    /// Holds every parser call until [`Tracker::open`].
    pub fn close(&self) {
        *self.gate.lock().unwrap() = Some(CancellationToken::new());
    }

    pub fn open(&self) {
        if let Some(gate) = self.gate.lock().unwrap().take() {
            gate.cancel();
        }
    }

    pub fn active(&self) -> usize {
        self.active.lock().unwrap().len()
    }

    fn leave(&self, id: &DocumentId) {
        let mut active = self.active.lock().unwrap();
        if let Some(i) = active.iter().position(|a| a == id) {
            active.remove(i);
        }
    }

    /// Wraps parser and index of `parts`.
    pub fn wrap(self: &Arc<Self>, parts: &mut Parts) {
        parts.parser = Arc::new(TrackParser(Arc::clone(&parts.parser), Arc::clone(self)));
        parts.index = Arc::new(TrackIndex(Arc::clone(&parts.index), Arc::clone(self)));
    }
}

pub struct TrackParser(pub Arc<dyn Parser>, pub Arc<Tracker>);

/// Leaves the tracker when a parse ends without a document (failed or dropped).
struct Leave<'a>(&'a Tracker, &'a DocumentId, bool);

impl Drop for Leave<'_> {
    fn drop(&mut self) {
        if !self.2 {
            self.0.leave(self.1);
        }
    }
}

#[async_trait]
impl Parser for TrackParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        {
            let mut active = self.1.active.lock().unwrap();
            if active.contains(&source.document_id) {
                self.1.overlaps.fetch_add(1, Ordering::SeqCst);
            }
            active.push(source.document_id.clone());
            self.1.max.fetch_max(active.len(), Ordering::SeqCst);
        }
        *self
            .1
            .parses
            .lock()
            .unwrap()
            .entry(source.name.clone())
            .or_default() += 1;
        let mut leave = Leave(&self.1, &source.document_id, false);
        let gate = self.1.gate.lock().unwrap().clone();
        if let Some(gate) = gate {
            gate.cancelled().await;
        }
        let delay = *self.1.delay.lock().unwrap();
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let result = self.0.parse(source, cancel).await;
        leave.2 = result.is_ok();
        result
    }
}

pub struct TrackIndex(pub Arc<dyn Index>, pub Arc<Tracker>);

#[async_trait]
impl Index for TrackIndex {
    fn space(&self) -> EmbeddingSpace {
        self.0.space()
    }

    async fn add(&self, entries: &[IndexEntry]) -> Result<()> {
        let result = self.0.add(entries).await;
        if let Some(entry) = entries.first() {
            self.1.leave(entry.chunk.document_id());
        }
        result
    }

    async fn delete_document(&self, id: &DocumentId) -> Result<()> {
        self.0.delete_document(id).await
    }

    async fn search(&self, request: &SearchRequest, embedding: &[f32]) -> Result<Vec<SearchHit>> {
        self.0.search(request, embedding).await
    }
}

fn rank(status: &FileStatus) -> u8 {
    match status {
        FileStatus::Queued => 0,
        FileStatus::Parsing { .. } => 1,
        FileStatus::Chunking { .. } => 2,
        FileStatus::Embedding { .. } => 3,
        FileStatus::Indexing { .. } => 4,
        _ => 5,
    }
}

/// Checks H25 and H26 on the events of one call: stages in order, one terminal state
/// per file (`single`: per call; otherwise per pass), counters, canonical paths, and
/// that every result matches the last event of its file. `complete`: the call ended
/// normally.
pub fn check_progress(
    events: &[IngestEvent],
    results: Option<&[FileResult]>,
    single: bool,
    complete: bool,
) -> std::result::Result<(), String> {
    let mut completed = 0u32;
    let mut total = 0u32;
    // Per file: rank of the last stage and the terminal state, once there.
    let mut last: HashMap<String, (Option<u8>, Option<FileStatus>)> = HashMap::new();
    // Per file: the amount of its running stage, once reported.
    let mut progress: HashMap<String, Option<u32>> = HashMap::new();
    for e in events {
        if e.path.to_string_lossy().starts_with(r"\\?\")
            || canonical_path(&e.path).ok().as_ref() != Some(&e.path)
        {
            return Err(format!("path not canonical: {}", e.path.display()));
        }
        if e.total < total {
            return Err(format!("total shrank at {e:?}"));
        }
        total = e.total;
        let expected = if e.status.is_terminal() {
            completed + 1
        } else {
            completed
        };
        if e.completed != expected {
            return Err(format!(
                "completed {} instead of {expected} at {e:?}",
                e.completed
            ));
        }
        completed = e.completed;
        if completed > e.total {
            return Err(format!("completed over total at {e:?}"));
        }
        let entry = last.entry(key(&e.path)).or_insert((None, None));
        if entry.1.is_some() {
            if single {
                return Err(format!("event after the terminal state: {e:?}"));
            }
            *entry = (None, None);
        }
        let r = rank(&e.status);
        // A running stage may repeat with a growing amount (ADR 0328, K74).
        let done = e.status.progress().map(|p| p.done);
        let grows = done.is_some()
            && entry.0 == Some(r)
            && progress
                .get(&key(&e.path))
                .is_none_or(|before| done > *before);
        if entry.0.is_some_and(|before| r <= before) && !grows {
            return Err(format!("stage out of order or twice: {e:?}"));
        }
        if entry.0 != Some(r) {
            progress.remove(&key(&e.path));
        }
        if done.is_some() {
            progress.insert(key(&e.path), done);
        }
        entry.0 = Some(r);
        if e.status.is_terminal() {
            entry.1 = Some(e.status.clone());
        }
    }
    if complete
        && let Some(e) = events.last()
        && e.completed != e.total
    {
        return Err(format!("run ended with {} of {}", e.completed, e.total));
    }
    if let Some(results) = results {
        let mut seen = Vec::new();
        for r in results {
            let k = key(&r.path);
            if seen.contains(&k) {
                return Err(format!("two results for {}", r.path.display()));
            }
            seen.push(k.clone());
            if canonical_path(&r.path).ok().as_ref() != Some(&r.path) {
                return Err(format!("result path not canonical: {}", r.path.display()));
            }
            match last.get(&k) {
                Some((_, Some(status))) if *status == r.status => {}
                other => return Err(format!("result {r:?} but last event {other:?}")),
            }
        }
        let ended = last.values().filter(|(_, s)| s.is_some()).count();
        if single && ended != results.len() {
            return Err(format!("{ended} files ended, {} results", results.len()));
        }
    }
    Ok(())
}

/// A running `watch` on the runtime of a library.
pub struct Watching {
    pub token: CancellationToken,
    pub handle: tokio::task::JoinHandle<Result<()>>,
}

impl Lib {
    /// Starts `watch` of this library's ingestor; events go to `events` and `scope`.
    pub fn start_watch(&self) -> Watching {
        self.start_watch_of(&self.ingestor)
    }

    pub fn start_watch_of(&self, ingestor: &Arc<FileIngestor>) -> Watching {
        let token = CancellationToken::new();
        let ingestor = Arc::clone(ingestor);
        let (progress, scope, cancel) = (self.progress(), self.scope_callback(), token.clone());
        let handle = self
            .rt
            .spawn(async move { ingestor.watch(progress, scope, cancel).await });
        Watching { token, handle }
    }

    /// Cancels a watch and waits for its end; returns its result and how long it took.
    pub fn stop_watch(&self, watching: Watching) -> (Result<()>, Duration) {
        let start = Instant::now();
        watching.token.cancel();
        let result = self
            .rt
            .block_on(async {
                tokio::time::timeout(Duration::from_secs(10), watching.handle).await
            })
            .expect("watch ends")
            .expect("watch task");
        (result, start.elapsed())
    }

    pub fn events(&self) -> Vec<IngestEvent> {
        self.events.lock().unwrap().clone()
    }

    pub fn scope_events(&self) -> Vec<ScopeEvent> {
        self.scope.lock().unwrap().clone()
    }

    /// The last status of `rel` among the events so far.
    pub fn last_status(&self, rel: &str) -> Option<FileStatus> {
        let k = self.key(rel);
        self.events
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find(|e| key(&e.path) == k)
            .map(|e| e.status.clone())
    }

    pub fn is_indexed(&self, rel: &str) -> bool {
        matches!(
            self.record(rel).map(|r| r.status),
            Some(DocumentStatus::Indexed { .. })
        )
    }
}
