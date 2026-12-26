//! Keeps macOS from napping the app while the models work (B1).
//!
//! macOS puts an app into App Nap when its window is hidden or covered for a while: the
//! process then runs with background priority, on the efficiency cores and throttled.
//! Searches and questions over MCP do not end the nap, so embedding and reranking took
//! about ten times as long (B1 in the B17 measurement). While at least one [`Activity`]
//! lives, a thread of the app runs inside a user-initiated activity of `NSProcessInfo`
//! (`performActivityWithOptions:reason:usingBlock:`, system sleep stays allowed), which
//! ends App Nap and keeps it off; the activity ends shortly after the last one. On other
//! systems an [`Activity`] does nothing.
//!
//! Held during a search, an answer (until its stream ends), a synchronisation
//! ([`AwakeAnswerer`], [`AwakeIngestor`], for the user interface and MCP alike) and while
//! a model loads or is in use (`lazy.rs`, also for the work of the folder watcher).
//! Overlapping work shares one system activity; idle, the app may nap again.

use std::sync::Arc;
#[cfg(target_os = "macos")]
use std::sync::{Condvar, Mutex, PoisonError};

use futures::StreamExt;
use kb_core::{
    AnswerLevel, AnswerStream, Answerer, CancellationToken, ChatTurn, FileResult, Ingestor,
    ProgressCallback, Result, ScopeCallback, SearchHit, SearchRequest, SyncMode, UiLanguage,
    async_trait,
};

/// Demand for the activity: how many [`Activity`] live and whether the thread that holds
/// the system activity runs.
#[cfg(target_os = "macos")]
struct Demand {
    wanted: usize,
    thread: bool,
    active: bool,
}

#[cfg(target_os = "macos")]
static DEMAND: Mutex<Demand> = Mutex::new(Demand {
    wanted: 0,
    thread: false,
    active: false,
});
#[cfg(target_os = "macos")]
static CHANGED: Condvar = Condvar::new();

#[cfg(target_os = "macos")]
fn demand() -> std::sync::MutexGuard<'static, Demand> {
    DEMAND.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Number of [`Activity`] that live right now (for tests; 0 on other systems).
#[doc(hidden)]
pub fn wanted() -> usize {
    #[cfg(target_os = "macos")]
    return demand().wanted;
    #[cfg(not(target_os = "macos"))]
    0
}

/// Whether the system activity is held right now (for tests; `false` on other systems).
#[doc(hidden)]
pub fn active() -> bool {
    #[cfg(target_os = "macos")]
    return demand().active;
    #[cfg(not(target_os = "macos"))]
    false
}

/// Marks work against App Nap while it lives.
pub struct Activity(());

impl Activity {
    /// Begins (or joins) the activity.
    pub fn begin() -> Self {
        #[cfg(target_os = "macos")]
        {
            let mut demand = demand();
            demand.wanted += 1;
            if !demand.thread {
                demand.thread = true;
                let spawned = std::thread::Builder::new()
                    .name("app-nap-off".into())
                    .spawn(hold_while_wanted);
                if spawned.is_err() {
                    // Without the thread the work still runs, only without the activity.
                    demand.thread = false;
                }
            }
        }
        Self(())
    }
}

impl Drop for Activity {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        {
            let mut demand = demand();
            demand.wanted = demand.wanted.saturating_sub(1);
            if demand.wanted == 0 {
                CHANGED.notify_all();
            }
        }
    }
}

/// Runs inside the system activity until no [`Activity`] lives any more.
#[cfg(target_os = "macos")]
fn hold_while_wanted() {
    use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};

    let block = block2::RcBlock::new(|| {
        let mut demand = demand();
        demand.active = true;
        while demand.wanted > 0 {
            demand = CHANGED.wait(demand).unwrap_or_else(PoisonError::into_inner);
        }
        demand.active = false;
        // Under the same lock: a later `begin` starts a new thread.
        demand.thread = false;
    });
    NSProcessInfo::processInfo().performActivityWithOptions_reason_usingBlock(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
        &NSString::from_str("RagOxide: search, answer or ingestion with the local models"),
        &block,
    );
}

/// [`Ingestor`] that holds an [`Activity`] during each synchronisation. Watching runs for
/// the whole session and holds none: the work it starts (parsing, chunking, embedding)
/// holds one through the lazy models (`lazy.rs`).
pub struct AwakeIngestor(pub Arc<dyn Ingestor>);

#[async_trait]
impl Ingestor for AwakeIngestor {
    async fn sync(
        &self,
        progress: ProgressCallback,
        scope: ScopeCallback,
        mode: SyncMode,
        cancel: CancellationToken,
    ) -> Result<Vec<FileResult>> {
        let _activity = Activity::begin();
        self.0.sync(progress, scope, mode, cancel).await
    }

    async fn watch(
        &self,
        progress: ProgressCallback,
        scope: ScopeCallback,
        cancel: CancellationToken,
    ) -> Result<()> {
        self.0.watch(progress, scope, cancel).await
    }
}

/// [`Answerer`] that holds an [`Activity`] during a search and until the stream of an
/// answer ends or is dropped, for the user interface and MCP alike.
pub struct AwakeAnswerer(pub Arc<dyn Answerer>);

#[async_trait]
impl Answerer for AwakeAnswerer {
    async fn search(
        &self,
        request: &SearchRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<SearchHit>> {
        let _activity = Activity::begin();
        self.0.search(request, cancel).await
    }

    async fn ask(
        &self,
        question: &str,
        history: &[ChatTurn],
        level: AnswerLevel,
        language: UiLanguage,
        cancel: CancellationToken,
    ) -> Result<AnswerStream> {
        let activity = Activity::begin();
        let stream = self
            .0
            .ask(question, history, level, language, cancel)
            .await?;
        Ok(stream
            .map(move |event| {
                let _held = &activity;
                event
            })
            .boxed())
    }
}
