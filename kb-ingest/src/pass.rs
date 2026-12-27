//! One synchronisation pass: the five steps of the trait `Ingestor` in their order, with
//! the counters of the run it belongs to.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use futures::{FutureExt, StreamExt, stream};
use kb_core::{
    CancellationToken, DocumentId, DocumentRecord, DocumentStatus, Error, ErrorKind, FileResult,
    FileStatus, IngestEvent, ProgressCallback, Result, ScopeCallback, ScopeEvent, Settings,
    SyncMode, canonical_path, content_hash, path_key,
};

use crate::fs::{self, FileMeta, FolderState};
use crate::process::{self, FileJob};
use crate::queue::{Intent, JobOutcome};
use crate::survey::{Survey, WatchedFolder, key_within};
use crate::util::{blocking, join};
use crate::{IdScheme, Inner};

/// Files a run keeps in flight at once; the heavy part of each is limited further by
/// the permits of the ingestor ([`crate::MAX_PARALLEL_FILES`]).
const IN_FLIGHT: usize = 4;

/// Counters and progress callback of one call of `sync` or `watch`. All callbacks of a
/// run are called from the task of the run, one after the other, and no lock of this
/// crate is held while one runs.
pub(crate) struct RunCtx {
    progress: ProgressCallback,
    completed: AtomicU32,
    total: AtomicU32,
}

impl RunCtx {
    pub(crate) fn new(progress: ProgressCallback) -> Self {
        Self {
            progress,
            completed: AtomicU32::new(0),
            total: AtomicU32::new(0),
        }
    }

    fn grow(&self, files: usize) {
        let files = u32::try_from(files).unwrap_or(u32::MAX);
        let _ = self
            .total
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, |t| {
                Some(t.saturating_add(files))
            });
    }

    /// Sends the event about `path`; `size` is the size of the file as listed, `None`
    /// for a removed document (ADR 0328).
    fn emit(&self, path: &Path, status: FileStatus, size: Option<u64>) {
        let completed = if status.is_terminal() {
            self.completed
                .fetch_add(1, Ordering::SeqCst)
                .saturating_add(1)
        } else {
            self.completed.load(Ordering::SeqCst)
        };
        (self.progress)(IngestEvent {
            path: path.to_path_buf(),
            status,
            completed,
            total: self.total.load(Ordering::SeqCst),
            size_bytes: size,
        });
    }
}

/// Stops the files of one pass at the first error of a call (store or index), before
/// the failing job cleans up, and keeps that error for the pass.
#[derive(Clone)]
pub(crate) struct Halt {
    stop: CancellationToken,
    error: Arc<Mutex<Option<(ErrorKind, String)>>>,
}

impl Halt {
    fn new(stop: CancellationToken) -> Self {
        Self {
            stop,
            error: Arc::default(),
        }
    }

    /// Records the error (the first one counts) and stops the other files of the pass.
    pub(crate) fn fail(&self, kind: ErrorKind, message: &str) {
        self.error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(|| (kind, message.to_owned()));
        self.stop.cancel();
    }

    /// The error recorded by [`Self::fail`], if any.
    fn error(&self) -> Option<Error> {
        self.error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .map(|(kind, message)| join(kind, message))
    }
}

/// A watched folder after step 1, with the spelling that was checked.
#[derive(Debug, Clone)]
pub(crate) struct FolderCheck {
    pub(crate) path: PathBuf,
    pub(crate) key: String,
    pub(crate) state: FolderState,
}

impl FolderCheck {
    pub(crate) fn event(&self) -> ScopeEvent {
        match &self.state {
            FolderState::Available => ScopeEvent::FolderAvailable {
                folder: self.path.clone(),
            },
            FolderState::Unavailable { kind, message } => ScopeEvent::FolderUnavailable {
                folder: self.path.clone(),
                kind: *kind,
                message: message.clone(),
            },
        }
    }

    fn watched(&self) -> WatchedFolder {
        WatchedFolder {
            path: self.path.clone(),
            key: self.key.clone(),
            available: self.state == FolderState::Available,
            unreadable: matches!(
                self.state,
                FolderState::Unavailable {
                    kind: ErrorKind::Io,
                    ..
                }
            ),
        }
    }
}

/// Step 1: checks every watched folder once per path key. Of several spellings with the
/// same key, the first that can be listed is taken, else the first. Entries that are
/// not absolute paths are left out.
pub(crate) async fn check_folders(
    settings: &Settings,
    cancel: &CancellationToken,
) -> Result<Vec<FolderCheck>> {
    let folders = settings.watched_folders.clone();
    let token = cancel.clone();
    blocking(cancel, move || {
        let mut groups: Vec<(String, Vec<PathBuf>)> = Vec::new();
        for folder in &folders {
            let (Ok(path), Ok(key)) = (canonical_path(folder), path_key(folder)) else {
                continue;
            };
            match groups.iter_mut().find(|(k, _)| *k == key) {
                Some((_, spellings)) => spellings.push(path),
                None => groups.push((key, vec![path])),
            }
        }
        let mut checks = Vec::with_capacity(groups.len());
        for (key, spellings) in groups {
            if token.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let mut first = None;
            let mut chosen = None;
            for path in spellings {
                let state = fs::check_folder(&path);
                if state == FolderState::Available {
                    chosen = Some((path, state));
                    break;
                }
                first.get_or_insert((path, state));
            }
            if let Some((path, state)) = chosen.or(first) {
                checks.push(FolderCheck { path, key, state });
            }
        }
        Ok(checks)
    })
    .await
}

/// What a pass does besides steps 3 to 5.
pub(crate) struct PassOptions {
    pub(crate) mode: SyncMode,
    /// Step 2: drop stale exclusions.
    pub(crate) drop_exclusions: bool,
    /// Only paths at or below one of these path keys take part (a watch reacting to
    /// reports); `None` for all.
    pub(crate) filter: Option<Vec<String>>,
    /// Path keys that do not take part although the filter covers them (reports still
    /// within their quiet period).
    pub(crate) pending: BTreeSet<String>,
    /// Report files that are unchanged by size and time; a watch reacting to reports
    /// passes over them silently.
    pub(crate) report_shortcut: bool,
}

/// What a pass leaves for `watch`.
pub(crate) struct PassOutcome {
    pub(crate) results: Vec<FileResult>,
    /// Paths through the junctions that were followed.
    pub(crate) followed: Vec<PathBuf>,
}

/// What the blocking part of a pass returns.
struct Listing {
    present: Vec<crate::survey::Found>,
    removals: Vec<DocumentRecord>,
    followed: Vec<PathBuf>,
}

/// Runs steps 2 to 5 over the folders checked in step 1.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn pass(
    inner: &Arc<Inner>,
    ids: &IdScheme,
    ctx: &RunCtx,
    scope: &ScopeCallback,
    settings: Settings,
    folders: &[FolderCheck],
    options: &PassOptions,
    cancel: &CancellationToken,
) -> Result<PassOutcome> {
    // Step 2.
    let settings = if options.drop_exclusions {
        drop_stale_exclusions(inner, scope, settings, folders, cancel).await?
    } else {
        settings
    };

    // Steps 3 and 4 need the listing and the records.
    let records = inner.store.documents().await?;
    let listing = {
        let settings = settings.clone();
        let watched: Vec<WatchedFolder> = folders.iter().map(FolderCheck::watched).collect();
        let records = records.clone();
        let token = cancel.clone();
        blocking(cancel, move || {
            let survey = Survey::run(&settings, &watched, &token)?;
            let present_keys: BTreeSet<&str> =
                survey.present.iter().map(|f| f.key.as_str()).collect();
            let mut removals = Vec::new();
            for record in records {
                if token.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                let key = path_key(&record.path).unwrap_or_default();
                let gone = !settings.in_scope(&record.path)
                    || (!present_keys.contains(key.as_str()) && survey.gone(&record.path));
                if gone {
                    removals.push(record);
                }
            }
            Ok(Listing {
                present: survey.present.clone(),
                removals,
                followed: survey.followed.clone(),
            })
        })
        .await?
    };

    let takes_part = |key: &str| {
        options
            .filter
            .as_ref()
            .is_none_or(|filter| filter.iter().any(|f| key_within(key, f)))
            && !options.pending.contains(key)
    };
    let by_key: HashMap<String, DocumentRecord> = records
        .into_iter()
        .filter_map(|r| path_key(&r.path).ok().map(|k| (k, r)))
        .collect();

    let removals: Vec<DocumentRecord> = listing
        .removals
        .into_iter()
        .filter(|r| path_key(&r.path).is_ok_and(|k| takes_part(&k)))
        .collect();
    let mut shortcuts = Vec::new();
    let mut jobs = Vec::new();
    for found in listing.present {
        if !takes_part(&found.key) {
            continue;
        }
        let record = by_key.get(&found.key);
        if let Some(record) = record
            && keep_failure(record, &found.meta, options.mode)
        {
            continue;
        }
        if let Some(record) = record
            && shortcut(record, &found.meta, options.mode)
            && !inner.queue.busy(&found.key)
        {
            shortcuts.push((found.path, record.id.clone(), found.meta.size));
            continue;
        }
        let id = match record {
            Some(record) => record.id.clone(),
            None => ids.id(&found.key),
        };
        jobs.push(FileJob {
            path: found.path,
            key: found.key,
            id,
            listed: found.meta,
            mode: options.mode,
        });
    }
    let reported_shortcuts = if options.report_shortcut {
        shortcuts.len()
    } else {
        0
    };
    ctx.grow(removals.len() + reported_shortcuts + jobs.len());

    let mut results = Vec::new();
    // Step 3.
    for record in removals {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let key = path_key(&record.path)?;
        let path = record.path.clone();
        let job_inner = Arc::clone(inner);
        let outcome = inner
            .queue
            .run(
                &key,
                Intent::Remove,
                cancel,
                move |token, _stages| process::remove(job_inner, record, token).boxed(),
                |stage| ctx.emit(&path, stage, None),
            )
            .await;
        match outcome {
            JobOutcome::Done(status) => {
                ctx.emit(&path, status.clone(), None);
                results.push(FileResult { path, status });
            }
            JobOutcome::Cancelled => return Err(Error::Cancelled),
            JobOutcome::Error(kind, message) => return Err(join(kind, message)),
        }
    }
    if options.report_shortcut {
        for (path, document_id, size) in shortcuts {
            let status = FileStatus::Unchanged { document_id };
            ctx.emit(&path, status.clone(), Some(size));
            results.push(FileResult { path, status });
        }
    }

    // Steps 4 and 5.
    for job in &jobs {
        ctx.emit(&job.path, FileStatus::Queued, Some(job.listed.size));
    }
    let stop = cancel.child_token();
    let halt = Halt::new(stop.clone());
    let outcomes: Vec<(PathBuf, JobOutcome)> = stream::iter(jobs)
        .map(|job| {
            let stop = &stop;
            let job_halt = halt.clone();
            async move {
                let path = job.path.clone();
                let key = job.key.clone();
                let intent = Intent::Process {
                    full: job.mode == SyncMode::Full,
                };
                let job_inner = Arc::clone(inner);
                let stage_path = path.clone();
                let size = Some(job.listed.size);
                let outcome = inner
                    .queue
                    .run(
                        &key,
                        intent,
                        stop,
                        move |token, stages| {
                            process::process(job_inner, job, token, stages, job_halt).boxed()
                        },
                        |stage| ctx.emit(&stage_path, stage, size),
                    )
                    .await;
                match &outcome {
                    JobOutcome::Done(status) => ctx.emit(&path, status.clone(), size),
                    // Stop the other files of the run (state after a cancel), but let
                    // every started one reach that state before returning. A job made
                    // by this run has already stopped them through `halt` at its error.
                    JobOutcome::Cancelled | JobOutcome::Error(..) => stop.cancel(),
                }
                (path, outcome)
            }
        })
        .buffer_unordered(IN_FLIGHT)
        .collect()
        .await;

    let mut cancelled = false;
    let mut error = None;
    for (path, outcome) in outcomes {
        match outcome {
            JobOutcome::Done(status) => results.push(FileResult { path, status }),
            JobOutcome::Cancelled => cancelled = true,
            JobOutcome::Error(kind, message) => {
                error.get_or_insert_with(|| join(kind, message));
            }
        }
    }
    // A failed job of this run that another run still waited for ended as `Cancelled`
    // here; its error was kept by `halt`.
    if let Some(error) = error.or_else(|| halt.error()) {
        return Err(error);
    }
    if cancelled || cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(PassOutcome {
        results,
        followed: listing.followed,
    })
}

/// `true` if a failed file is not to be tried again: same size and time as at the
/// failed attempt, not an I/O error, and a `Normal` run (rule 5).
fn keep_failure(record: &DocumentRecord, meta: &FileMeta, mode: SyncMode) -> bool {
    matches!(&record.status, DocumentStatus::Failed { kind, .. } if *kind != ErrorKind::Io)
        && mode == SyncMode::Normal
        && record.size_bytes == Some(meta.size)
        && meta.modified.is_some()
        && record.modified_at == meta.modified
}

/// `true` if the file counts as unchanged without hashing: the record is `Indexed` with
/// the same size and time; in a full run only for a file only available online.
fn shortcut(record: &DocumentRecord, meta: &FileMeta, mode: SyncMode) -> bool {
    matches!(record.status, DocumentStatus::Indexed { .. })
        && (mode != SyncMode::Full || meta.online_only)
        && record.size_bytes == Some(meta.size)
        && meta.modified.is_some()
        && record.modified_at == meta.modified
}

/// Step 2: drops exclusions that lie in no watched folder or whose path is seen to be
/// gone, with `Store::update_settings`; returns the settings to go on with.
async fn drop_stale_exclusions(
    inner: &Arc<Inner>,
    scope: &ScopeCallback,
    settings: Settings,
    folders: &[FolderCheck],
    cancel: &CancellationToken,
) -> Result<Settings> {
    let available: Vec<(String, PathBuf)> = folders
        .iter()
        .filter(|f| f.state == FolderState::Available)
        .map(|f| (f.key.clone(), f.path.clone()))
        .collect();
    let folder_keys: Vec<String> = settings
        .watched_folders
        .iter()
        .filter_map(|f| path_key(f).ok())
        .collect();
    let excluded = settings.excluded.clone();
    let stale: Vec<PathBuf> = blocking(cancel, move || {
        Ok(excluded
            .into_iter()
            .filter(|e| {
                let Ok(key) = path_key(e) else {
                    return true;
                };
                let inside = folder_keys.iter().any(|f| key_within(&key, f) && key != *f);
                if !inside {
                    return true;
                }
                // Absence counts only if it was seen.
                let listed = available
                    .iter()
                    .any(|(f, _)| key_within(&key, f) && key != *f);
                listed && e.parent().is_some_and(fs::readable) && fs::exists(e) == Some(false)
            })
            .collect())
    })
    .await?;
    if stale.is_empty() {
        return Ok(settings);
    }
    let drop: Vec<String> = stale.iter().filter_map(|p| path_key(p).ok()).collect();
    let settings = inner
        .store
        .update_settings(Box::new(move |s| {
            s.excluded
                .retain(|e| path_key(e).is_ok_and(|k| !drop.contains(&k)));
            Ok(())
        }))
        .await?;
    for path in stale {
        let path = canonical_path(&path).unwrap_or(path);
        scope(ScopeEvent::ExclusionRemoved { path });
    }
    Ok(settings)
}

/// The document id after ADR 0172: `doc-` and the first 16 hex digits of the SHA-256 of
/// the path key.
pub(crate) fn document_id(key: &str) -> DocumentId {
    let hash = content_hash(key.as_bytes()).unwrap_or_default();
    DocumentId::new(format!("doc-{}", hash.get(..16).unwrap_or(&hash)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_is_the_prefix_of_the_sha256_of_the_path_key() {
        // SHA-256 of "c:\ablage\faq.html".
        let key = r"c:\ablage\faq.html";
        let full = content_hash(key.as_bytes()).unwrap();
        assert_eq!(document_id(key).as_str(), format!("doc-{}", &full[..16]));
        assert_eq!(document_id(key).as_str().len(), 20);
        assert_ne!(document_id(key), document_id(r"c:\ablage\faq.htm"));
    }
}
