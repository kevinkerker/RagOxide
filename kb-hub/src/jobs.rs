//! One fetch per file, shared by all calls that need it, and the progress each call
//! reports from it (F-D13).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures::FutureExt;
use futures::future::{BoxFuture, Shared, WeakShared};
use kb_core::{Error, ModelFileStatus, Result};
use tokio::sync::watch;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::errors::SharedError;
use crate::files::{self, PartFile, Verifier};
use crate::layout::{FileSpec, relative};
use crate::net::{Download, Progress, blocking};
use crate::{Inner, run_blocking};

/// Shortest gap between two progress events of one call: at most 20 per second.
const MIN_GAP: Duration = Duration::from_millis(50);

/// Kind of a running transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Copying,
    Downloading,
}

/// State of a fetch as the calls see it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Transfer {
    /// `None` until a copy or download starts (a verified file never gets one).
    kind: Option<Kind>,
    done: u64,
    total: Option<u64>,
    /// How often the file started over at 0 (server ignored the range).
    restarts: u32,
    /// Bytes already there when the transfer started: the first event names them.
    start: u64,
}

type JobOutput = std::result::Result<(), SharedError>;
type JobFuture = BoxFuture<'static, JobOutput>;

/// A fetch in flight. The map holds it weakly: when no call waits any more, the fetch
/// is dropped and stops.
pub(crate) struct JobEntry {
    id: u64,
    job: WeakShared<JobFuture>,
    progress: Arc<watch::Sender<Transfer>>,
}

pub(crate) type Jobs = Mutex<HashMap<String, JobEntry>>;

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The fetch of `spec`, joined if one is in flight, else started. `source` is the
/// offline package of the call that starts it.
pub(crate) fn join(
    inner: &Arc<Inner>,
    spec: &FileSpec,
    source: Option<PathBuf>,
) -> (Shared<JobFuture>, watch::Receiver<Transfer>) {
    let key = spec.key().to_lowercase();
    let mut jobs = lock(&inner.jobs);
    if let Some(entry) = jobs.get(&key)
        && let Some(job) = entry.job.upgrade()
    {
        return (job, entry.progress.subscribe());
    }
    let id = inner.next_job.fetch_add(1, Ordering::Relaxed);
    let (sender, receiver) = watch::channel(Transfer::default());
    let progress = Arc::new(sender);
    let token = CancellationToken::new();
    let task_token = token.clone();
    let job_inner = Arc::clone(inner);
    let job_spec = spec.clone();
    let job_progress = Arc::clone(&progress);
    let job_key = key.clone();
    // The fetch runs as its own task, so a cancel lets it write what it has buffered.
    // The shared future only waits for it; when no call waits any more, its guard
    // cancels the token and the task ends.
    let task = tokio::spawn(async move {
        let result = fetch(&job_inner, &job_spec, source, &job_progress, &task_token).await;
        let mut jobs = lock(&job_inner.jobs);
        if jobs.get(&job_key).is_some_and(|e| e.id == id) {
            jobs.remove(&job_key);
        }
        result.map_err(SharedError::from)
    });
    let job: JobFuture = async move {
        let _guard = token.drop_guard();
        match task.await {
            Ok(result) => result,
            Err(e) => Err(SharedError::from(Error::Io(std::io::Error::other(
                format!("fetch task: {e}"),
            )))),
        }
    }
    .boxed();
    let job = job.shared();
    if let Some(weak) = job.downgrade() {
        jobs.insert(
            key,
            JobEntry {
                id,
                job: weak,
                progress,
            },
        );
    }
    (job, receiver)
}

/// Waits for the fetch and reports its progress through `emit`, until it ends or
/// `cancel` fires. Only the caller emits, so no event comes after the call returned.
///
/// When the fetch ends, the last published state is still considered before the call
/// returns: a small file can be copied or downloaded completely before the caller looks
/// at the progress, and its first `Copying` or `Downloading` (with the part already
/// there) must not be lost. `late` delays the first look (test tool, see
/// [`TestOptions::follow_delay`](crate::TestOptions::follow_delay)).
pub(crate) async fn follow(
    job: Shared<JobFuture>,
    mut progress: watch::Receiver<Transfer>,
    emit: &(dyn Fn(ModelFileStatus) + Send + Sync),
    cancel: &CancellationToken,
    late: Option<Duration>,
) -> Result<()> {
    let mut job = job;
    let mut reporter = Reporter {
        emit,
        shown: None,
        last: None,
        pending: false,
    };
    // The current state counts as unseen, so the loop below handles it like any change.
    progress.mark_changed();
    if let Some(late) = late {
        tokio::time::sleep(late).await;
    }
    let mut open = true;
    loop {
        let due = reporter.due();
        tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(Error::Cancelled),
            result = &mut job => {
                // The fetch may have ended before its progress was looked at.
                let last = *progress.borrow();
                reporter.consider(last);
                return result.map_err(Error::from);
            }
            changed = progress.changed(), if open => match changed {
                Ok(()) => {
                    let now = *progress.borrow_and_update();
                    reporter.consider(now);
                }
                Err(_) => open = false,
            },
            () = sleep_until(due), if due.is_some() => {
                let now = *progress.borrow();
                reporter.flush(now);
            }
        }
    }
}

async fn sleep_until(due: Option<Instant>) {
    match due {
        Some(at) => tokio::time::sleep_until(at).await,
        None => futures::future::pending().await,
    }
}

/// Turns states into events: the first state and a restart at once, further progress at
/// most every [`MIN_GAP`], never twice the same bytes.
struct Reporter<'a> {
    emit: &'a (dyn Fn(ModelFileStatus) + Send + Sync),
    shown: Option<Transfer>,
    last: Option<Instant>,
    pending: bool,
}

impl Reporter<'_> {
    fn due(&self) -> Option<Instant> {
        if self.pending {
            self.last.map(|l| l + MIN_GAP)
        } else {
            None
        }
    }

    fn consider(&mut self, now: Transfer) {
        let Some(kind) = now.kind else {
            return;
        };
        match self.shown {
            None => self.begin(kind, now),
            Some(shown) if shown.kind != now.kind => self.begin(kind, now),
            Some(shown) if now.restarts > shown.restarts => {
                // The file started over: report 0 once, then the bytes since.
                self.send(kind, 0, now.total);
                self.shown = Some(Transfer { done: 0, ..now });
                self.last = Some(Instant::now());
                self.pending = now.done > 0;
            }
            Some(shown) if shown.done == now.done => {}
            Some(_) => {
                if self.last.is_none_or(|l| l.elapsed() >= MIN_GAP) {
                    self.show(now);
                } else {
                    self.pending = true;
                }
            }
        }
    }

    /// The first event of a transfer names the part that was there when it started, even
    /// if more has arrived since; the rest follows at the usual pace.
    fn begin(&mut self, kind: Kind, now: Transfer) {
        self.send(kind, now.start, now.total);
        self.shown = Some(Transfer {
            done: now.start,
            ..now
        });
        self.last = Some(Instant::now());
        self.pending = now.done != now.start;
    }

    fn flush(&mut self, now: Transfer) {
        self.pending = false;
        if self.shown.map(|s| (s.done, s.restarts)) != Some((now.done, now.restarts)) {
            self.consider_now(now);
        }
    }

    fn consider_now(&mut self, now: Transfer) {
        if now.kind.is_some() {
            if self.shown.is_some_and(|s| now.restarts > s.restarts) {
                self.consider(now);
            } else {
                self.show(now);
            }
        }
    }

    fn show(&mut self, now: Transfer) {
        if let Some(kind) = now.kind {
            self.send(kind, now.done, now.total);
            self.shown = Some(now);
            self.last = Some(Instant::now());
            self.pending = false;
        }
    }

    fn send(&self, kind: Kind, done_bytes: u64, total_bytes: Option<u64>) {
        (self.emit)(match kind {
            Kind::Copying => ModelFileStatus::Copying {
                done_bytes,
                total_bytes,
            },
            Kind::Downloading => ModelFileStatus::Downloading {
                done_bytes,
                total_bytes,
            },
        });
    }
}

/// Reports a transfer of one kind into the shared state.
struct Publisher<'a> {
    sender: &'a watch::Sender<Transfer>,
    kind: Kind,
}

impl Progress for Publisher<'_> {
    fn report(&self, done: u64, total: Option<u64>, restart: bool) {
        self.sender.send_if_modified(|t| {
            let before = *t;
            if t.kind != Some(self.kind) {
                t.start = done;
            }
            t.kind = Some(self.kind);
            t.done = done;
            if total.is_some() {
                t.total = total;
            }
            if restart {
                t.restarts += 1;
                // The file starts over: a call that joins from now on starts at 0 too.
                t.start = 0;
            }
            *t != before
        });
    }
}

/// Makes one file ready: keeps a matching file under its target name, else deletes a
/// damaged one and copies or downloads the file into its partial file, checks the
/// checksum and moves it to the target name.
async fn fetch(
    inner: &Arc<Inner>,
    spec: &FileSpec,
    source: Option<PathBuf>,
    sender: &Arc<watch::Sender<Transfer>>,
    token: &CancellationToken,
) -> Result<()> {
    let key = spec.key();
    let Some(expected) = spec.sha256.clone() else {
        return Err(Error::Model(format!("{key}: no sha256 in models.toml")));
    };

    // The file under its target name, and where else it can come from.
    let has_source = source.is_some();
    let (found, source_file) = {
        let inner = Arc::clone(inner);
        let spec = spec.clone();
        let expected = expected.clone();
        let token = token.clone();
        run_blocking(move || {
            let verifier = Verifier {
                cache: &inner.cache,
                hashed: &inner.hashed,
            };
            let key = spec.key();
            if verifier.verify(&spec.target, &key, &expected, &token)? {
                return Ok((true, None));
            }
            if spec.target.exists() {
                files::remove_damaged(&spec.target, &key)?;
                verifier.forget(&key);
            }
            let source_file = source
                .map(|s| s.join(&spec.model_id).join(relative(&spec.path)))
                .and_then(|p| match std::fs::metadata(&p) {
                    Ok(meta) if meta.is_file() => Some((p, meta.len())),
                    _ => None,
                });
            Ok((false, source_file))
        })
        .await?
    };
    if found {
        return Ok(());
    }
    if source_file.is_none() && spec.url.is_none() {
        return Err(Error::Model(format!(
            "{key}: no complete source in models.toml{}",
            if has_source {
                " and not in the offline package"
            } else {
                ""
            }
        )));
    }

    match source_file {
        Some((source_file, source_len)) => {
            let part = open_part(inner, spec, &expected, token).await?;
            let publisher = Publisher {
                sender,
                kind: Kind::Copying,
            };
            publisher.report(part.len(), Some(source_len), false);
            let copy_sender = Arc::clone(sender);
            let copy_token = token.clone();
            let copy_source = source_file.clone();
            let (back, result) = blocking(part, move |part| {
                let publisher = Publisher {
                    sender: &copy_sender,
                    kind: Kind::Copying,
                };
                let report = |done: u64, restart: bool| publisher.report(done, None, restart);
                files::copy_from(part, &copy_source, &copy_token, &report)
            })
            .await;
            result?;
            let part = back.ok_or_else(|| lost(&key))?;
            let sha = finish(part).await?;
            if sha != expected {
                discard(inner, spec).await;
                return Err(Error::ChecksumMismatch(format!(
                    "{key}: the file {} in the offline package does not match its checksum (found {sha}, expected {expected}); it is not downloaded instead",
                    source_file.display()
                )));
            }
        }
        None => {
            let url = spec.url.clone().unwrap_or_default();
            let mut started_over = false;
            loop {
                let part = open_part(inner, spec, &expected, token).await?;
                let publisher = Publisher {
                    sender,
                    kind: Kind::Downloading,
                };
                let download = Download {
                    client: &inner.client,
                    timings: inner.timings,
                    url: &url,
                    label: &key,
                    size_bytes: spec.size_bytes,
                    cancel: token,
                    progress: &publisher,
                };
                let (back, result) = download.run(part).await;
                let past_end = match result {
                    Ok(past_end) => past_end,
                    Err(error) => {
                        drop(back);
                        if matches!(error, Error::Model(_)) {
                            discard(inner, spec).await;
                        }
                        return Err(error);
                    }
                };
                let part = back.ok_or_else(|| lost(&key))?;
                let sha = finish(part).await?;
                if sha == expected {
                    break;
                }
                discard(inner, spec).await;
                if past_end && !started_over {
                    // A complete-looking partial file of another content: once from 0.
                    started_over = true;
                    publisher.report(0, spec.size_bytes, true);
                    continue;
                }
                return Err(Error::ChecksumMismatch(format!(
                    "{key}: the downloaded file does not match its checksum (found {sha}, expected {expected}); the partial file is deleted"
                )));
            }
        }
    }

    // Verified: move it to its target name in one step.
    let inner = Arc::clone(inner);
    let spec = spec.clone();
    run_blocking(move || {
        let key = spec.key();
        files::move_into_place(&spec.partial, &spec.target, &inner.work, &key)?;
        Verifier {
            cache: &inner.cache,
            hashed: &inner.hashed,
        }
        .record(&spec.target, &key, &expected);
        Ok(())
    })
    .await
}

/// Opens the partial file of `spec` and hashes what it holds (F-D12).
async fn open_part(
    inner: &Arc<Inner>,
    spec: &FileSpec,
    expected: &str,
    token: &CancellationToken,
) -> Result<PartFile> {
    let partial = spec.partial.clone();
    let key = spec.key();
    let expected = expected.to_owned();
    let fault = inner.write_fault;
    let inner = Arc::clone(inner);
    let token = token.clone();
    run_blocking(move || {
        let mut part = PartFile::open(&partial, &key, &expected, fault)?;
        part.hash_existing(&inner.hashed, &token)?;
        Ok(part)
    })
    .await
}

/// Flushes and closes the partial file and returns its checksum.
async fn finish(part: PartFile) -> Result<String> {
    run_blocking(move || part.finish()).await
}

/// Deletes the partial file of `spec` (after `ChecksumMismatch` and `Model`).
async fn discard(inner: &Arc<Inner>, spec: &FileSpec) {
    let partial = spec.partial.clone();
    let work = inner.work.clone();
    let _ = run_blocking(move || {
        files::discard_partial(&partial, &work);
        Ok(())
    })
    .await;
}

fn lost(key: &str) -> Error {
    Error::Io(std::io::Error::other(format!("{key}: partial file lost")))
}
