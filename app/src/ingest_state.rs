//! The last stage of every file in progress, for a user interface that starts listening
//! late or loads a view again (ADR 0328).
//!
//! The store keeps a file in progress only as `DocumentStatus::Queued`; the stage and its
//! amount come only as `ingest_progress`. [`IngestTracker`] keeps the last such event per
//! file until the file reaches a terminal state or its run ends (`ingest_finished`), and
//! `get_ingest_progress` returns them. It also keeps whether a file waits for the pause of
//! ADR 0326/0327 ([`IngestWait`]), so the file shows "wartet" with its reason, not
//! "liest".

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use kb_core::{IngestEvent, path_key};

use crate::api::{IngestProgress, IngestWait, OperationId};

/// The last event of each file in progress, by path key.
#[derive(Default)]
pub struct IngestTracker {
    files: Mutex<HashMap<String, IngestProgress>>,
}

impl IngestTracker {
    /// An empty tracker.
    pub fn new() -> Self {
        Self::default()
    }

    fn files(&self) -> std::sync::MutexGuard<'_, HashMap<String, IngestProgress>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records an event of the run `op` and returns the payload of `ingest_progress`: a
    /// terminal state forgets the file, any other state replaces its last one and keeps
    /// whether it waits.
    pub fn record(&self, op: Option<OperationId>, event: IngestEvent) -> IngestProgress {
        let Ok(key) = path_key(&event.path) else {
            return IngestProgress {
                op,
                event,
                waiting: None,
            };
        };
        let mut files = self.files();
        if event.status.is_terminal() {
            files.remove(&key);
            return IngestProgress {
                op,
                event,
                waiting: None,
            };
        }
        let waiting = files.get(&key).and_then(|last| last.waiting);
        let progress = IngestProgress { op, event, waiting };
        files.insert(key, progress.clone());
        progress
    }

    /// Marks the file at `path` as waiting for `reason`, or as going on with `None`.
    /// Returns the new payload of `ingest_progress` if the file is in progress and its
    /// state changed.
    pub fn set_waiting(&self, path: &Path, reason: Option<IngestWait>) -> Option<IngestProgress> {
        let key = path_key(path).ok()?;
        let mut files = self.files();
        let entry = files.get_mut(&key)?;
        if entry.waiting == reason {
            return None;
        }
        entry.waiting = reason;
        Some(entry.clone())
    }

    /// Forgets the files of the run `op` (`None`: the folder watcher), after it ended.
    pub fn end_run(&self, op: Option<&OperationId>) {
        self.files()
            .retain(|_, progress| progress.op.as_ref() != op);
    }

    /// The last event of every file in progress, ordered by path.
    pub fn snapshot(&self) -> Vec<IngestProgress> {
        let mut all: Vec<IngestProgress> = self.files().values().cloned().collect();
        all.sort_by(|a, b| a.event.path.cmp(&b.event.path));
        all
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use kb_core::{DocumentId, FileStatus, ProgressUnit, StageProgress};

    use super::*;

    /// An absolute path on every platform (`path_key` refuses relative ones).
    fn file(name: &str) -> PathBuf {
        std::env::temp_dir().join("Ablage").join(name)
    }

    fn event(name: &str, status: FileStatus) -> IngestEvent {
        IngestEvent {
            path: file(name),
            status,
            completed: 0,
            total: 2,
            size_bytes: Some(1000),
        }
    }

    fn pages(done: u32) -> FileStatus {
        FileStatus::Parsing {
            progress: StageProgress::new(done, 10, ProgressUnit::Pages),
        }
    }

    #[test]
    fn the_last_stage_stays_until_the_file_ends() {
        let tracker = IngestTracker::new();
        tracker.record(None, event("a.pdf", FileStatus::Queued));
        tracker.record(None, event("b.md", FileStatus::Queued));
        tracker.record(None, event("a.pdf", pages(3)));
        let snapshot = tracker.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(snapshot[0].event.status, pages(3));
        assert_eq!(snapshot[1].event.status, FileStatus::Queued);
        tracker.record(
            None,
            event(
                "b.md",
                FileStatus::Indexed {
                    document_id: DocumentId::new("doc-b"),
                    chunks: 1,
                },
            ),
        );
        assert_eq!(tracker.snapshot().len(), 1);
        // The same file in another spelling is the same file.
        tracker.record(None, event("A.PDF", pages(4)));
        let snapshot = tracker.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].event.status, pages(4));
    }

    #[test]
    fn a_run_that_ends_takes_only_its_own_files() {
        let tracker = IngestTracker::new();
        let op = OperationId("sync-1".into());
        tracker.record(None, event("a.pdf", pages(1)));
        tracker.record(Some(op.clone()), event("b.pdf", pages(2)));
        tracker.end_run(Some(&op));
        let snapshot = tracker.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert_eq!(snapshot[0].op, None);
        tracker.end_run(None);
        assert!(tracker.snapshot().is_empty());
    }

    #[test]
    fn waiting_is_kept_over_later_stages_until_it_ends() {
        let tracker = IngestTracker::new();
        let path = file("a.pdf");
        // Unknown file: nothing to report.
        assert!(
            tracker
                .set_waiting(&path, Some(IngestWait::Thorough))
                .is_none()
        );
        tracker.record(None, event("a.pdf", FileStatus::Parsing { progress: None }));
        let notice = tracker
            .set_waiting(&path, Some(IngestWait::Thorough))
            .unwrap();
        assert_eq!(notice.waiting, Some(IngestWait::Thorough));
        assert_eq!(notice.event.status, FileStatus::Parsing { progress: None });
        // No change, no notice.
        assert!(
            tracker
                .set_waiting(&path, Some(IngestWait::Thorough))
                .is_none()
        );
        assert_eq!(
            tracker.snapshot()[0].waiting,
            Some(IngestWait::Thorough),
            "kept for a view that loads now"
        );
        let next = tracker.record(None, event("a.pdf", pages(1)));
        assert_eq!(next.waiting, Some(IngestWait::Thorough));
        let resumed = tracker.set_waiting(&path, None).unwrap();
        assert_eq!(resumed.waiting, None);
        assert_eq!(resumed.event.status, pages(1));
    }
}
