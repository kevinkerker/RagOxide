//! Access to one model session, one run at a time, with waiting queries first (ADR 0165).

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use kb_core::{CancellationToken, Error, Result};

/// Only for tests and measurement. Kind of a model run, in the order the session ran
/// them (see `OnnxEmbedder::run_log`).
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    /// A run of [`kb_core::Embedder::embed_query`].
    Query,
    /// A run for one chunk of [`kb_core::Embedder::embed_documents`] (or of
    /// [`kb_core::Reranker::rerank`], whose runs all have this kind).
    Document,
}

/// Number of runs kept in the run log.
const LOG_LEN: usize = 1024;
/// How often a waiting document run looks at its cancellation token.
const CANCEL_POLL: Duration = Duration::from_millis(20);

#[derive(Debug, Default)]
struct State {
    running: bool,
    holds: usize,
    waiting_queries: usize,
    waiting_documents: usize,
    log: VecDeque<(u64, RunKind)>,
    started: u64,
}

/// Grants the session to one run at a time. A waiting query is granted before every
/// waiting document run; among runs of the same kind the order is not specified.
#[derive(Debug, Default)]
pub(crate) struct Gate {
    state: Mutex<State>,
    changed: Condvar,
}

/// The right to run the session once; released on drop.
pub(crate) struct Permit<'a> {
    gate: &'a Gate,
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.gate.lock().running = false;
        self.gate.changed.notify_all();
    }
}

/// Only for tests and measurement. While it lives, the gate grants no new run (see
/// `OnnxEmbedder::hold_runs`).
#[doc(hidden)]
pub struct RunHold<'a> {
    gate: &'a Gate,
}

impl Drop for RunHold<'_> {
    fn drop(&mut self) {
        self.gate.lock().holds -= 1;
        self.gate.changed.notify_all();
    }
}

impl std::fmt::Debug for RunHold<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RunHold")
    }
}

impl Gate {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until the session is free and no query waits (for a document run) and
    /// returns the permit. A document run gives up with `Cancelled` while it waits.
    pub(crate) fn acquire(
        &self,
        kind: RunKind,
        cancel: Option<&CancellationToken>,
    ) -> Result<Permit<'_>> {
        let mut state = self.lock();
        match kind {
            RunKind::Query => state.waiting_queries += 1,
            RunKind::Document => state.waiting_documents += 1,
        }
        loop {
            let blocked = state.running
                || state.holds > 0
                || (kind == RunKind::Document && state.waiting_queries > 0);
            if !blocked {
                break;
            }
            if cancel.is_some_and(CancellationToken::is_cancelled) {
                match kind {
                    RunKind::Query => state.waiting_queries -= 1,
                    RunKind::Document => state.waiting_documents -= 1,
                }
                drop(state);
                self.changed.notify_all();
                return Err(Error::Cancelled);
            }
            state = self
                .changed
                .wait_timeout(state, CANCEL_POLL)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        match kind {
            RunKind::Query => state.waiting_queries -= 1,
            RunKind::Document => state.waiting_documents -= 1,
        }
        state.running = true;
        let number = state.started;
        state.started += 1;
        if state.log.len() == LOG_LEN {
            state.log.pop_front();
        }
        state.log.push_back((number, kind));
        Ok(Permit { gate: self })
    }

    pub(crate) fn hold(&self) -> RunHold<'_> {
        self.lock().holds += 1;
        RunHold { gate: self }
    }

    /// Number (counted from 0) and kind of the last runs in the order they started.
    pub(crate) fn log(&self) -> Vec<(u64, RunKind)> {
        self.lock().log.iter().copied().collect()
    }

    /// Runs started so far.
    pub(crate) fn started(&self) -> u64 {
        self.lock().started
    }

    /// Waiting queries and waiting document runs.
    pub(crate) fn waiting(&self) -> (usize, usize) {
        let state = self.lock();
        (state.waiting_queries, state.waiting_documents)
    }
}
