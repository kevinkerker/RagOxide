//! `watch`: one synchronisation, then passes driven by reports of the file system
//! (after a quiet period per path, F8), by the regular check of the watched folders
//! (F9) and by the hourly check without reports (ADR 0177).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::{FutureExt, StreamExt, pin_mut, select_biased};
use kb_core::{
    CancellationToken, Error, ProgressCallback, Result, ScopeCallback, Settings, SyncMode,
    canonical_path, path_key,
};
use notify::{EventKind, RecursiveMode, Watcher};
use tokio::time::Instant;

use crate::FileIngestor;
use crate::fs::FolderState;
use crate::pass::{FolderCheck, PassOptions, RunCtx, check_folders, pass};
use crate::util::blocking;

/// Reports that come within this time after the first one due are handled together.
const BATCH: Duration = Duration::from_millis(200);

/// What the file system reported.
pub(crate) enum Report {
    /// Something changed at these paths.
    Paths(Vec<PathBuf>),
    /// Reports were lost (overflow, error, the watch had to start again): everything
    /// is compared again.
    Rescan,
}

/// The watches of the operating system, by path key of the watched path, with the
/// creation time of the watched folder when the watch was set up.
struct Watches {
    watcher: notify::RecommendedWatcher,
    active: BTreeMap<String, (PathBuf, Option<SystemTime>)>,
}

/// What [`Watches::set`] changed.
#[derive(Default)]
struct WatchChange {
    /// Paths watched newly.
    added: Vec<PathBuf>,
    /// Paths watched again because the folder there was deleted and created anew (the
    /// old watch ended with the old folder).
    renewed: Vec<PathBuf>,
}

/// Creation time of the folder at `path` (following links), if the file system has one.
fn created(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.created()).ok()
}

/// What a report of the file system means for `watch`; `None` if it changes nothing.
/// The flag rescan (on Windows an overflow; on macOS FSEvents `MustScanSubDirs`, also
/// when events were dropped by the user or the kernel, F9-mac) and an error of the
/// watch compare everything again.
pub(crate) fn report_of(event: notify::Result<notify::Event>) -> Option<Report> {
    match event {
        Ok(event) if event.need_rescan() => Some(Report::Rescan),
        Ok(event) if matches!(event.kind, EventKind::Access(_)) => None,
        Ok(event) if event.paths.is_empty() => None,
        Ok(event) => Some(Report::Paths(event.paths)),
        Err(_) => Some(Report::Rescan),
    }
}

impl Watches {
    fn new(sender: UnboundedSender<Report>, paused: Arc<AtomicBool>) -> Result<Self> {
        let watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
            if paused.load(Ordering::SeqCst) {
                return;
            }
            if let Some(report) = report_of(event) {
                let _ = sender.unbounded_send(report);
            }
        })
        .map_err(|e| Error::Io(std::io::Error::other(format!("cannot watch folders: {e}"))))?;
        Ok(Self {
            watcher,
            active: BTreeMap::new(),
        })
    }

    /// Watches exactly `wanted` (recursively). A folder that was deleted and created
    /// anew since its watch was set up (another creation time) is watched again. A path
    /// that cannot be watched now is tried again next time.
    fn set(&mut self, wanted: &[PathBuf]) -> WatchChange {
        let wanted: BTreeMap<String, PathBuf> = wanted
            .iter()
            .filter_map(|p| path_key(p).ok().map(|k| (k, p.clone())))
            .collect();
        let gone: Vec<String> = self
            .active
            .keys()
            .filter(|k| !wanted.contains_key(*k))
            .cloned()
            .collect();
        for key in gone {
            if let Some((path, _)) = self.active.remove(&key) {
                let _ = self.watcher.unwatch(&path);
            }
        }
        let mut change = WatchChange::default();
        for (key, path) in wanted {
            let now = created(&path);
            let renewed = match self.active.get(&key) {
                Some((_, then)) if then.is_none() || now.is_none() || *then == now => continue,
                Some((old, _)) => {
                    let _ = self.watcher.unwatch(old);
                    self.active.remove(&key);
                    true
                }
                None => false,
            };
            if self.watcher.watch(&path, RecursiveMode::Recursive).is_ok() {
                self.active.insert(key, (path.clone(), now));
                if renewed {
                    change.renewed.push(path);
                } else {
                    change.added.push(path);
                }
            }
        }
        change
    }
}

/// Paths to watch: the available watched folders and the followed junctions (their
/// targets are watched through the junction, so reports carry the path through it).
fn wanted(folders: &[FolderCheck], followed: &[PathBuf]) -> Vec<PathBuf> {
    folders
        .iter()
        .filter(|f| f.state == FolderState::Available)
        .map(|f| f.path.clone())
        .chain(followed.iter().cloned())
        .collect()
}

async fn set_watches(
    watches: Watches,
    wanted: Vec<PathBuf>,
    cancel: &CancellationToken,
) -> Result<(Watches, WatchChange)> {
    blocking(cancel, move || {
        let mut watches = watches;
        let change = watches.set(&wanted);
        Ok((watches, change))
    })
    .await
}

/// The state of one `watch` call between passes.
struct Loop<'a> {
    ingestor: &'a FileIngestor,
    ctx: RunCtx,
    scope: ScopeCallback,
    settings: Settings,
    folders: Vec<FolderCheck>,
    followed: Vec<PathBuf>,
    reports: UnboundedReceiver<Report>,
    /// Paths reported, by path key, with the time their quiet period ends.
    pending: HashMap<String, Instant>,
    rescan: bool,
    /// Path keys to compare at once (newly watched junctions, folders available again).
    urgent: Vec<String>,
    /// A folder is available again: the pass that compares it is a run of its own and
    /// reads the settings anew (ADR 0261).
    reload: bool,
    cancel: &'a CancellationToken,
}

impl Loop<'_> {
    fn take_reports(&mut self) {
        while let Ok(report) = self.reports.try_recv() {
            self.note(report);
        }
    }

    fn note(&mut self, report: Report) {
        match report {
            Report::Rescan => self.rescan = true,
            Report::Paths(paths) => {
                let until = Instant::now() + self.ingestor.timing.quiet;
                for path in paths {
                    if let Ok(key) = canonical_path(&path).and_then(|p| path_key(&p)) {
                        self.pending.insert(key, until);
                    }
                }
            }
        }
    }

    /// Reports the folders of `checked` whose state or spelling changed or that are new;
    /// returns the path keys of those available now.
    fn note_folders(&self, checked: &[FolderCheck]) -> Vec<String> {
        let mut available = Vec::new();
        for folder in checked {
            let before = self.folders.iter().find(|f| f.key == folder.key);
            if before.is_none_or(|b| b.state != folder.state || b.path != folder.path) {
                (self.scope)(folder.event());
                if folder.state == FolderState::Available {
                    available.push(folder.key.clone());
                }
            }
        }
        available
    }

    /// The start of a run (ADR 0261): folders and exclusions are read anew from the
    /// store and hold until the next run, also for single reports.
    async fn reload(&mut self) -> Result<()> {
        self.settings = self.ingestor.inner.store.settings().await?;
        let checked = check_folders(&self.settings, self.cancel).await?;
        self.note_folders(&checked);
        self.folders = checked;
        self.reload = false;
        Ok(())
    }

    async fn run_pass(&mut self, filter: Option<Vec<String>>) -> Result<()> {
        self.take_reports();
        let options = PassOptions {
            mode: SyncMode::Normal,
            drop_exclusions: false,
            filter,
            pending: self.pending.keys().cloned().collect(),
            report_shortcut: false,
        };
        let outcome = pass(
            &self.ingestor.inner,
            &self.ingestor.ids,
            &self.ctx,
            &self.scope,
            self.settings.clone(),
            &self.folders,
            &options,
            self.cancel,
        )
        .await;
        match outcome {
            Ok(outcome) => {
                self.followed = outcome.followed;
                Ok(())
            }
            // A component that reported a cancel of its own ends no watch; the file is
            // left as after a cancel and compared again by the next pass.
            Err(Error::Cancelled) if !self.cancel.is_cancelled() => Ok(()),
            Err(error) => Err(error),
        }
    }
}

/// Runs `watch` until `cancel`; see the trait.
pub(crate) async fn watch(
    ingestor: &FileIngestor,
    progress: ProgressCallback,
    scope: ScopeCallback,
    cancel: &CancellationToken,
) -> Result<()> {
    let ctx = RunCtx::new(progress);
    // The scope of the first run; every later run reads it anew (ADR 0261).
    let settings = ingestor.inner.store.settings().await?;
    // Reports are collected from before the first synchronisation, so that nothing
    // changed meanwhile is lost (H35).
    let (sender, reports) = unbounded();
    #[cfg(feature = "test-support")]
    ingestor
        .reporters
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(sender.clone());
    let paused = Arc::clone(&ingestor.paused);
    let watches = blocking(cancel, move || Watches::new(sender, paused)).await?;
    let folders = check_folders(&settings, cancel).await?;
    for folder in &folders {
        scope(folder.event());
    }
    let (watches, _) = set_watches(watches, wanted(&folders, &[]), cancel).await?;
    let first = pass(
        &ingestor.inner,
        &ingestor.ids,
        &ctx,
        &scope,
        settings.clone(),
        &folders,
        &PassOptions {
            mode: SyncMode::Normal,
            drop_exclusions: true,
            filter: None,
            pending: BTreeSet::new(),
            report_shortcut: true,
        },
        cancel,
    )
    .await?;
    let mut state = Loop {
        ingestor,
        ctx,
        scope,
        settings,
        folders,
        followed: first.followed,
        reports,
        pending: HashMap::new(),
        rescan: false,
        urgent: Vec::new(),
        reload: false,
        cancel,
    };
    let mut watches = watches;
    let timing = ingestor.timing;
    let mut next_check = Instant::now() + timing.folder_check;
    let mut next_rescan = Instant::now() + timing.rescan;

    loop {
        // Watch what the last pass followed; what is watched newly is compared at once,
        // because reports there were not seen before. A watched folder that is watched
        // newly is compared by the folder check; one that was deleted and created anew
        // is compared at once, its old watch saw nothing of the new folder.
        let (updated, change) =
            set_watches(watches, wanted(&state.folders, &state.followed), cancel).await?;
        watches = updated;
        for path in change.added {
            if let Ok(key) = path_key(&path)
                && state.folders.iter().all(|f| f.key != key)
            {
                state.urgent.push(key);
            }
        }
        for path in change.renewed {
            if let Ok(key) = path_key(&path) {
                state.urgent.push(key);
            }
        }

        let now = Instant::now();
        if state.rescan || now >= next_rescan {
            state.rescan = false;
            next_rescan = now + timing.rescan;
            state.urgent.clear();
            state.reload().await?;
            state.run_pass(None).await?;
            continue;
        }
        if now >= next_check {
            next_check = now + timing.folder_check;
            let checked = check_folders(&state.settings, cancel).await?;
            let available = state.note_folders(&checked);
            state.reload |= !available.is_empty();
            state.urgent.extend(available);
            state.folders = checked;
            continue;
        }
        if !state.urgent.is_empty() {
            if state.reload {
                state.reload().await?;
            }
            let urgent = std::mem::take(&mut state.urgent);
            state.run_pass(Some(urgent)).await?;
            continue;
        }
        let due: Vec<String> = state
            .pending
            .iter()
            .filter(|(_, until)| **until <= now)
            .map(|(k, _)| k.clone())
            .collect();
        if !due.is_empty() {
            for key in &due {
                state.pending.remove(key);
            }
            state.run_pass(Some(due)).await?;
            continue;
        }

        let wake = state
            .pending
            .values()
            .min()
            .map(|until| *until + BATCH)
            .into_iter()
            .chain([next_check, next_rescan])
            .min()
            .unwrap_or(next_check);
        let sleep = tokio::time::sleep_until(wake).fuse();
        let cancelled = cancel.cancelled().fuse();
        pin_mut!(sleep, cancelled);
        select_biased! {
            () = cancelled => return Err(Error::Cancelled),
            report = state.reports.next() => {
                if let Some(report) = report {
                    state.note(report);
                }
                state.take_reports();
            }
            () = sleep => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use notify::event::{AccessKind, CreateKind, Flag, ModifyKind};
    use notify::{Event, EventKind};

    use super::*;

    fn is_rescan(report: Option<Report>) -> bool {
        matches!(report, Some(Report::Rescan))
    }

    /// F9, F9-mac: lost reports (flag rescan, as FSEvents reports `MustScanSubDirs` with
    /// or without a path) and errors of the watch compare everything again.
    #[test]
    fn lost_reports_compare_everything_again() {
        let flagged = Event::new(EventKind::Other).set_flag(Flag::Rescan);
        assert!(is_rescan(report_of(Ok(flagged.clone()))));
        assert!(is_rescan(report_of(Ok(
            flagged.add_path(PathBuf::from("/Ablage"))
        ))));
        assert!(is_rescan(report_of(Ok(Event::new(EventKind::Modify(
            ModifyKind::Any
        ))
        .set_flag(Flag::Rescan)))));
        assert!(is_rescan(report_of(Err(notify::Error::generic("lost")))));
    }

    /// Changes name their paths; access and reports without a path change nothing.
    #[test]
    fn changes_name_their_paths_access_is_ignored() {
        let path = PathBuf::from("/Ablage/faq.html");
        let created = Event::new(EventKind::Create(CreateKind::File)).add_path(path.clone());
        assert!(matches!(report_of(Ok(created)), Some(Report::Paths(p)) if p == [path.clone()]));
        // A change of the flags (`chflags hidden`) is a change of metadata.
        let flags = Event::new(EventKind::Modify(ModifyKind::Metadata(
            notify::event::MetadataKind::Any,
        )))
        .add_path(path.clone());
        assert!(matches!(report_of(Ok(flags)), Some(Report::Paths(_))));
        let read = Event::new(EventKind::Access(AccessKind::Any)).add_path(path);
        assert!(report_of(Ok(read)).is_none());
        assert!(report_of(Ok(Event::new(EventKind::Other))).is_none());
    }
}
