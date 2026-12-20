//! The queue shared by all runs of one ingestor (trait `Ingestor`, "Queue"): a file is
//! processed once at a time; a run that needs a file another run is processing waits
//! for that job and reports its outcome, with its own counters.
//!
//! A job is a shared future that is driven by every run waiting for it, without a task
//! of its own: when no run waits any more (all cancelled or dropped), the job is
//! cancelled, and if all were dropped, the job is dropped with them (H32).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use futures::future::{BoxFuture, Either, FutureExt, Shared, WeakShared, select};
use futures::{StreamExt, pin_mut};
use kb_core::{CancellationToken, ErrorKind, FileStatus};

/// Final outcome of a job, shared by every run that waits for it.
#[derive(Debug, Clone)]
pub(crate) enum JobOutcome {
    /// A terminal state of the file.
    Done(FileStatus),
    /// The job was cancelled; the file is in the state after a cancel.
    Cancelled,
    /// Store or index failed: the error of the call.
    Error(ErrorKind, String),
}

/// What a job does with its file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Intent {
    /// Remove the document.
    Remove,
    /// Process the file; `full` if it is compared by content in any case.
    Process { full: bool },
}

impl Intent {
    /// `true` if a run with intent `other` can take the outcome of a job with this one.
    fn covers(self, other: Intent) -> bool {
        match (self, other) {
            (Self::Remove, Self::Remove) => true,
            (Self::Process { full }, Self::Process { full: wanted }) => full || !wanted,
            _ => false,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Stage events of a job, forwarded to every run that waits for it. A run calls its
/// progress callback itself, from its own task, so the job holds no lock while a
/// callback runs.
#[derive(Clone, Default)]
pub(crate) struct Stages(Arc<Mutex<Vec<UnboundedSender<FileStatus>>>>);

impl Stages {
    /// Sends a stage to every waiting run.
    pub(crate) fn emit(&self, status: &FileStatus) {
        let senders: Vec<UnboundedSender<FileStatus>> = lock(&self.0).clone();
        for sender in senders {
            let _ = sender.unbounded_send(status.clone());
        }
    }

    fn subscribe(&self) -> UnboundedReceiver<FileStatus> {
        let (sender, receiver) = unbounded();
        lock(&self.0).push(sender);
        receiver
    }
}

/// How many runs wait for a job; the job is cancelled when none is left.
struct Interest {
    count: Mutex<usize>,
    token: CancellationToken,
}

/// One run's interest in a job. Dropping it (the run was dropped) counts as a release.
struct InterestGuard {
    interest: Arc<Interest>,
    held: bool,
}

impl InterestGuard {
    fn acquire(interest: &Arc<Interest>) -> Self {
        *lock(&interest.count) += 1;
        Self {
            interest: Arc::clone(interest),
            held: true,
        }
    }

    /// Gives the interest up; returns `true` if it was the last one (the job is now
    /// cancelled).
    fn release(&mut self) -> bool {
        if !self.held {
            return false;
        }
        self.held = false;
        let last = {
            let mut count = lock(&self.interest.count);
            *count = count.saturating_sub(1);
            *count == 0
        };
        if last {
            self.interest.token.cancel();
        }
        last
    }
}

impl Drop for InterestGuard {
    fn drop(&mut self) {
        self.release();
    }
}

type JobFuture = Shared<BoxFuture<'static, JobOutcome>>;

struct Entry {
    generation: u64,
    future: WeakShared<BoxFuture<'static, JobOutcome>>,
    intent: Intent,
    stages: Stages,
    interest: Arc<Interest>,
}

/// The jobs in progress, by path key.
#[derive(Default)]
pub(crate) struct Queue {
    jobs: Mutex<HashMap<String, Entry>>,
    generation: AtomicU64,
    /// Runs that joined a job in progress (test support).
    #[cfg(feature = "test-support")]
    pub(crate) joined: AtomicU64,
}

enum Step {
    Join(JobFuture, UnboundedReceiver<FileStatus>, InterestGuard),
    Wait(JobFuture),
}

impl Queue {
    /// `true` if a job for `key` is in progress.
    pub(crate) fn busy(&self, key: &str) -> bool {
        lock(&self.jobs)
            .get(key)
            .is_some_and(|e| e.future.upgrade().is_some())
    }

    fn finish(&self, key: &str, generation: u64) {
        let mut jobs = lock(&self.jobs);
        if jobs.get(key).is_some_and(|e| e.generation == generation) {
            jobs.remove(key);
        }
    }

    /// Runs the job for `key`, or waits for the one in progress if its outcome serves
    /// `intent`; otherwise waits for that job to end and then runs its own. `make` builds
    /// the job from its cancel token and its stage sender. Stages arrive at `on_stage`.
    ///
    /// If `cancel` is cancelled, the run gives up its interest: if it was the last run
    /// waiting, it drives the job until it has left the state after a cancel and returns
    /// the job's outcome; otherwise it returns `Cancelled` at once.
    pub(crate) async fn run<M, S>(
        self: &Arc<Self>,
        key: &str,
        intent: Intent,
        cancel: &CancellationToken,
        make: M,
        mut on_stage: S,
    ) -> JobOutcome
    where
        M: FnOnce(CancellationToken, Stages) -> BoxFuture<'static, JobOutcome>,
        S: FnMut(FileStatus),
    {
        let mut make = Some(make);
        loop {
            if cancel.is_cancelled() {
                return JobOutcome::Cancelled;
            }
            let step = {
                let mut jobs = lock(&self.jobs);
                let alive = jobs.get(key).and_then(|entry| {
                    entry.future.upgrade().map(|future| {
                        let joinable =
                            entry.intent.covers(intent) && !entry.interest.token.is_cancelled();
                        if joinable {
                            #[cfg(feature = "test-support")]
                            self.joined.fetch_add(1, Ordering::SeqCst);
                            Step::Join(
                                future,
                                entry.stages.subscribe(),
                                InterestGuard::acquire(&entry.interest),
                            )
                        } else {
                            Step::Wait(future)
                        }
                    })
                });
                match alive {
                    Some(step) => step,
                    None => {
                        let Some(make) = make.take() else {
                            return JobOutcome::Cancelled;
                        };
                        let token = CancellationToken::new();
                        let stages = Stages::default();
                        let receiver = stages.subscribe();
                        let interest = Arc::new(Interest {
                            count: Mutex::new(0),
                            token: token.clone(),
                        });
                        let guard = InterestGuard::acquire(&interest);
                        let generation = self.generation.fetch_add(1, Ordering::Relaxed);
                        let body = make(token, stages.clone());
                        let queue = Arc::clone(self);
                        let owned_key = key.to_owned();
                        let future = async move {
                            let outcome = body.await;
                            queue.finish(&owned_key, generation);
                            outcome
                        }
                        .boxed()
                        .shared();
                        if let Some(weak) = future.downgrade() {
                            jobs.insert(
                                key.to_owned(),
                                Entry {
                                    generation,
                                    future: weak,
                                    intent,
                                    stages,
                                    interest,
                                },
                            );
                        }
                        Step::Join(future, receiver, guard)
                    }
                }
            };
            match step {
                Step::Join(future, receiver, guard) => {
                    return drive(future, receiver, guard, cancel, &mut on_stage).await;
                }
                Step::Wait(future) => {
                    let cancelled = cancel.cancelled();
                    pin_mut!(cancelled);
                    if let Either::Right(_) = select(future, cancelled).await {
                        return JobOutcome::Cancelled;
                    }
                }
            }
        }
    }
}

async fn drive<S: FnMut(FileStatus)>(
    future: JobFuture,
    mut receiver: UnboundedReceiver<FileStatus>,
    mut guard: InterestGuard,
    cancel: &CancellationToken,
    on_stage: &mut S,
) -> JobOutcome {
    // The cancel of the run is looked at before the job on every wake-up: a job waiting
    // for a slot must not take the slot that the cancel of this run frees, or it would
    // start and then be cleaned up like a file in progress (state after a cancel).
    let mut future = future;
    loop {
        let cancelled = cancel.cancelled();
        pin_mut!(cancelled);
        let next = receiver.next();
        let working = select(&mut future, next);
        match select(cancelled, working).await {
            Either::Left(_) => return give_up(future, &mut guard).await,
            Either::Right((Either::Left((outcome, _)), _)) => {
                while let Ok(stage) = receiver.try_recv() {
                    on_stage(stage);
                }
                return outcome;
            }
            Either::Right((Either::Right((Some(stage), _)), _)) => on_stage(stage),
            Either::Right((Either::Right((None, _)), _)) => {
                // No more stages can come; wait for the cancel or the outcome.
                let cancelled = cancel.cancelled();
                pin_mut!(cancelled);
                match select(cancelled, &mut future).await {
                    Either::Left(_) => return give_up(future, &mut guard).await,
                    Either::Right((outcome, _)) => return outcome,
                }
            }
        }
    }
}

/// The run was cancelled: the last one waiting drives the job to its end (the state
/// after a cancel), the others leave at once.
async fn give_up(future: JobFuture, guard: &mut InterestGuard) -> JobOutcome {
    if guard.release() {
        future.await
    } else {
        JobOutcome::Cancelled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_job_serves_every_run_and_a_quick_one_not_a_full_one() {
        let quick = Intent::Process { full: false };
        let full = Intent::Process { full: true };
        assert!(full.covers(quick));
        assert!(full.covers(full));
        assert!(quick.covers(quick));
        assert!(!quick.covers(full));
        assert!(Intent::Remove.covers(Intent::Remove));
        assert!(!Intent::Remove.covers(quick));
        assert!(!quick.covers(Intent::Remove));
    }
}
