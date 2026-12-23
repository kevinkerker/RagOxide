//! Background ingestion, folder watching and change detection (package H, implements
//! [`kb_core::Ingestor`]).
//!
//! [`FileIngestor`] keeps the library in step with its scope (the watched folders minus
//! the exclusions, [`kb_core::Settings::in_scope`]): it reads new and changed files with
//! the [`Parser`], [`Chunker`], [`Embedder`], [`Index`] and [`Store`] it is built from,
//! skips unchanged ones, removes vanished and excluded ones, reports progress and
//! failures per file and watches the folders while `watch` runs. The rules are those of
//! the trait [`Ingestor`]; this crate adds:
//!
//! - document ids from the path: `doc-` and the first 16 hex digits of the SHA-256 of
//!   the [`path_key`](kb_core::path_key) (ADR 0172);
//! - at most [`MAX_PARALLEL_FILES`] files in progress at once, over all runs (ADR 0176);
//! - the order of writes that leaves no half state (record `Queued` before index and
//!   content are touched, `Indexed` last);
//! - errors of the parser, chunker and embedder, a panic in one of them and I/O errors
//!   of a file are failures of that file; errors of store and index end the call,
//!   except `InvalidInput` about the data of one document;
//! - `watch` handles a reported path after a quiet period, checks the watched folders
//!   regularly and compares everything again when reports were lost and every hour.
//!
//! The crate never writes, creates, renames or deletes a file, and reads no
//! environment variable and no file other than those in scope.

mod fs;
mod pass;
mod process;
mod queue;
mod survey;
mod util;
mod watch;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::Duration;

use kb_core::{
    CancellationToken, Chunker, DocumentId, Embedder, Error, FileResult, Index, Ingestor, Parser,
    ProgressCallback, Result, ScopeCallback, Store, SyncMode, async_trait,
};

use crate::pass::{PassOptions, RunCtx, check_folders, pass};
use crate::queue::Queue;

/// Files in progress at once (between hashing and the last write), over all runs of
/// one ingestor (ADR 0176).
pub const MAX_PARALLEL_FILES: usize = 2;

/// The components and the state shared by all runs of one ingestor.
pub(crate) struct Inner {
    pub(crate) parser: Arc<dyn Parser>,
    pub(crate) chunker: Arc<dyn Chunker>,
    pub(crate) embedder: Arc<dyn Embedder>,
    pub(crate) index: Arc<dyn Index>,
    pub(crate) store: Arc<dyn Store>,
    pub(crate) queue: Arc<Queue>,
    pub(crate) permits: Arc<tokio::sync::Semaphore>,
    /// Files hashed so far.
    pub(crate) hashed: AtomicU64,
    /// Hashes started so far (finished or not).
    pub(crate) hashing: AtomicU64,
}

/// Function that gives a new file its document id from its path key.
type IdFn = dyn Fn(&str) -> DocumentId + Send + Sync;

/// How new files get their document id.
#[derive(Clone, Default)]
pub(crate) struct IdScheme(Option<Arc<IdFn>>);

impl IdScheme {
    pub(crate) fn id(&self, key: &str) -> DocumentId {
        match &self.0 {
            Some(scheme) => scheme(key),
            None => pass::document_id(key),
        }
    }
}

/// Times of `watch`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Timing {
    quiet: Duration,
    folder_check: Duration,
    rescan: Duration,
}

/// The ingestor of the app: an [`Ingestor`] over the real file system.
///
/// Built from the five components with [`FileIngestor::new`]; use it as
/// `Arc<dyn Ingestor>` in [`kb_core::KnowledgeBase::new`]. Its methods need a Tokio
/// runtime with time enabled (`watch` waits on timers; file access runs on the blocking
/// thread pool). The times of `watch` have fixed defaults and can be shortened for
/// tests with the `with_*` methods.
pub struct FileIngestor {
    pub(crate) inner: Arc<Inner>,
    pub(crate) timing: Timing,
    pub(crate) ids: IdScheme,
    /// While set, reports of the file system are dropped (test hook).
    pub(crate) paused: Arc<AtomicBool>,
    /// The channels of the running `watch` calls, for [`Self::report_rescan`].
    #[cfg(feature = "test-support")]
    pub(crate) reporters:
        Arc<std::sync::Mutex<Vec<futures::channel::mpsc::UnboundedSender<watch::Report>>>>,
}

impl FileIngestor {
    /// Quiet period of `watch`: a reported path is handled once no report for it came
    /// for this long (F8).
    pub const DEFAULT_QUIET_PERIOD: Duration = Duration::from_secs(2);

    /// How often `watch` checks every watched folder: unavailable ones are synchronised
    /// once they can be read, available ones that vanished are reported (F9).
    pub const DEFAULT_FOLDER_CHECK_INTERVAL: Duration = Duration::from_secs(60);

    /// How often `watch` compares every available folder without a report (ADR 0177).
    pub const DEFAULT_RESCAN_INTERVAL: Duration = Duration::from_secs(60 * 60);

    /// An ingestor over the given components, with the default times.
    pub fn new(
        parser: Arc<dyn Parser>,
        chunker: Arc<dyn Chunker>,
        embedder: Arc<dyn Embedder>,
        index: Arc<dyn Index>,
        store: Arc<dyn Store>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                parser,
                chunker,
                embedder,
                index,
                store,
                queue: Arc::default(),
                permits: Arc::new(tokio::sync::Semaphore::new(MAX_PARALLEL_FILES)),
                hashed: AtomicU64::new(0),
                hashing: AtomicU64::new(0),
            }),
            timing: Timing {
                quiet: Self::DEFAULT_QUIET_PERIOD,
                folder_check: Self::DEFAULT_FOLDER_CHECK_INTERVAL,
                rescan: Self::DEFAULT_RESCAN_INTERVAL,
            },
            ids: IdScheme::default(),
            paused: Arc::default(),
            #[cfg(feature = "test-support")]
            reporters: Arc::default(),
        }
    }

    /// Sets the quiet period of `watch` (default [`Self::DEFAULT_QUIET_PERIOD`]).
    pub fn with_quiet_period(mut self, quiet: Duration) -> Self {
        self.timing.quiet = quiet;
        self
    }

    /// Sets how often `watch` checks the watched folders (default
    /// [`Self::DEFAULT_FOLDER_CHECK_INTERVAL`]).
    pub fn with_folder_check_interval(mut self, interval: Duration) -> Self {
        self.timing.folder_check = interval;
        self
    }

    /// Sets how often `watch` compares everything without a report (default
    /// [`Self::DEFAULT_RESCAN_INTERVAL`]).
    pub fn with_rescan_interval(mut self, interval: Duration) -> Self {
        self.timing.rescan = interval;
        self
    }

    /// Test hook: new files get their id from `scheme` (called with the path key)
    /// instead of ADR 0172, to provoke a taken id.
    #[cfg(feature = "test-support")]
    pub fn with_document_ids(
        mut self,
        scheme: impl Fn(&str) -> DocumentId + Send + Sync + 'static,
    ) -> Self {
        self.ids = IdScheme(Some(Arc::new(scheme)));
        self
    }

    /// Test hook: while `paused`, `watch` drops every report of the file system, like a
    /// watch of the operating system that misses changes.
    #[cfg(feature = "test-support")]
    pub fn pause_reports(&self, paused: bool) {
        self.paused
            .store(paused, std::sync::atomic::Ordering::SeqCst);
    }

    /// Test hook: every running `watch` of this ingestor gets the report of lost events
    /// that FSEvents sends as `MustScanSubDirs` (notify: an event with the flag rescan),
    /// also while reports are paused (F9-mac).
    #[cfg(feature = "test-support")]
    pub fn report_rescan(&self) {
        let event =
            notify::Event::new(notify::EventKind::Other).set_flag(notify::event::Flag::Rescan);
        let mut reporters = self
            .reporters
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        reporters.retain(|sender| !sender.is_closed());
        for sender in reporters.iter() {
            if let Some(report) = watch::report_of(Ok(event.clone())) {
                let _ = sender.unbounded_send(report);
            }
        }
    }

    /// Test hook: number of files hashed by this ingestor so far.
    #[cfg(feature = "test-support")]
    pub fn hashed_files(&self) -> u64 {
        self.inner.hashed.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Test hook: number of hashes started by this ingestor so far, finished or not.
    #[cfg(feature = "test-support")]
    pub fn hashes_started(&self) -> u64 {
        self.inner.hashing.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Test hook: number of times a run joined a job another run had started.
    #[cfg(feature = "test-support")]
    pub fn jobs_joined(&self) -> u64 {
        self.inner
            .queue
            .joined
            .load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Test hook: whenever reading the kind of the reparse point at `path` fails because
/// another handle holds it open, `hook` is called with the number of the failed attempt
/// (from 0) before the next attempt; once it returns `true`, it is removed. Lets a test
/// release the handle at a fixed attempt instead of after a wait. Applies to every
/// ingestor in the process.
#[cfg(all(windows, feature = "test-support"))]
pub fn on_sharing_violation(
    path: &std::path::Path,
    hook: impl FnMut(u32) -> bool + Send + 'static,
) {
    fs::on_sharing_violation(path, Box::new(hook));
}

/// Test hook outside Windows: the file at `path` counts as dataless (`SF_DATALESS`, its
/// content only in the cloud) while `on`, as if the file system said so. A dataless file
/// cannot be made without iCloud Drive or another File Provider. Applies to every
/// ingestor in the process; the path is compared after resolving links.
#[cfg(all(not(windows), feature = "test-support"))]
pub fn mark_dataless(path: &std::path::Path, on: bool) {
    fs::mark_dataless(path, on);
}

#[async_trait]
impl Ingestor for FileIngestor {
    async fn sync(
        &self,
        progress: ProgressCallback,
        scope: ScopeCallback,
        mode: SyncMode,
        cancel: CancellationToken,
    ) -> Result<Vec<FileResult>> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        // Dropping this future cancels the blocking work and the jobs of the run.
        let run = cancel.child_token();
        let _stop_on_drop = run.clone().drop_guard();
        let ctx = RunCtx::new(progress);
        let settings = self.inner.store.settings().await?;
        let folders = check_folders(&settings, &run).await?;
        for folder in &folders {
            scope(folder.event());
        }
        let options = PassOptions {
            mode,
            drop_exclusions: true,
            filter: None,
            pending: Default::default(),
            report_shortcut: true,
        };
        let outcome = pass(
            &self.inner,
            &self.ids,
            &ctx,
            &scope,
            settings,
            &folders,
            &options,
            &run,
        )
        .await?;
        Ok(outcome.results)
    }

    async fn watch(
        &self,
        progress: ProgressCallback,
        scope: ScopeCallback,
        cancel: CancellationToken,
    ) -> Result<()> {
        if cancel.is_cancelled() {
            return Ok(());
        }
        let run = cancel.child_token();
        let _stop_on_drop = run.clone().drop_guard();
        match watch::watch(self, progress, scope, &run).await {
            Err(Error::Cancelled) => Ok(()),
            other => other,
        }
    }
}
