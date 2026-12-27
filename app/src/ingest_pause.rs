//! Holds back parsing while the model of „Gründlich“ takes the memory on machines with
//! little RAM (ADR 0326, ADR 0327).
//!
//! An answer in „Gründlich“ takes about 12.7 GB, the parse worker up to 3.9 GB more (B17);
//! on a machine with 16 GB macOS then swaps. After the answer the model stays loaded for
//! the idle time (5 minutes, ADR 0170). On machines with at most
//! [`PAUSE_INGEST_MAX_RAM_BYTES`] of physical RAM (as the model hub reports it: `hw.memsize`
//! on macOS, the total physical memory on Windows) no new parse starts while the model
//! of „Gründlich“ is loaded or such an answer runs: [`PausingParser`] waits before a file
//! until both have ended. A parse that already runs ends normally.
//!
//! Two things hold the pause, counted together: [`PausingAnswerer`] counts an answer from
//! the call of `ask` until its stream ends or is dropped (a failed or abandoned call ends
//! it as well), and [`IngestPause::follow_model`] counts the time in which the answer
//! model reports „Gründlich“ as resident, from the start of its load until its process
//! has ended (idle unload, crash, switch to another level, end of the app). Waiting is
//! asynchronous and ends on cancellation. Above the limit, and for the other levels,
//! nothing changes. Answers of the user interface and of MCP alike go through the one
//! answerer of the `KnowledgeBase`.

use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use futures::{Stream, StreamExt};
use kb_core::{
    AnswerEvent, AnswerLevel, AnswerStream, Answerer, CancellationToken, ChatTurn, Document, Error,
    Parser, Result, SearchHit, SearchRequest, SourceFile, StageProgressCallback, UiLanguage,
    async_trait,
};
use tokio::sync::watch;

/// Machines with at most this much physical RAM hold back parsing while the model of
/// „Gründlich“ is loaded or answers (16 GiB, ADR 0326, ADR 0327). Tests pass other limits
/// to [`IngestPause::new`].
pub const PAUSE_INGEST_MAX_RAM_BYTES: u64 = 16 * 1024 * 1024 * 1024;

struct Shared {
    /// Running answers in „Gründlich“ and a loaded model of „Gründlich“.
    holds: watch::Sender<usize>,
    /// Parses waiting for them (for tests).
    waiting: AtomicUsize,
}

/// The pause shared by [`PausingParser`] and [`PausingAnswerer`]; inactive on machines
/// with more RAM than the limit.
#[derive(Clone)]
pub struct IngestPause(Option<Arc<Shared>>);

impl IngestPause {
    /// Active when `total_ram_bytes` is at most `max_ram_bytes`.
    pub fn new(total_ram_bytes: u64, max_ram_bytes: u64) -> Self {
        Self((total_ram_bytes <= max_ram_bytes).then(|| {
            Arc::new(Shared {
                holds: watch::Sender::new(0),
                waiting: AtomicUsize::new(0),
            })
        }))
    }

    /// The pause of a machine with `total_ram_bytes`, against [`PAUSE_INGEST_MAX_RAM_BYTES`].
    pub fn for_machine(total_ram_bytes: u64) -> Self {
        Self::new(total_ram_bytes, PAUSE_INGEST_MAX_RAM_BYTES)
    }

    /// Whether „Gründlich“ holds back parsing on this machine.
    pub fn is_active(&self) -> bool {
        self.0.is_some()
    }

    /// Counts a running answer or the loaded model of „Gründlich“ while the hold lives
    /// (nothing when inactive).
    pub fn hold(&self) -> AnswerHold {
        if let Some(shared) = &self.0 {
            shared.holds.send_modify(|n| *n += 1);
        }
        AnswerHold(self.0.clone())
    }

    /// Holds the pause while `resident` names „Gründlich“ (ADR 0327): the level whose
    /// server process lives, from `kb_llm::LlamaGenerator::resident_level`. A task
    /// follows it and ends when its sender is gone (the answer model was dropped), which
    /// frees the pause as well. Nothing when inactive. Must be called inside a tokio
    /// runtime.
    pub fn follow_model(&self, mut resident: watch::Receiver<Option<AnswerLevel>>) {
        if !self.is_active() {
            return;
        }
        let pause = self.clone();
        tokio::spawn(async move {
            let thorough = |level: &Option<AnswerLevel>| *level == Some(AnswerLevel::Thorough);
            loop {
                if resident.wait_for(thorough).await.is_err() {
                    return;
                }
                let _hold = pause.hold();
                if resident.wait_for(|level| !thorough(level)).await.is_err() {
                    return;
                }
            }
        });
    }

    /// Number of parses waiting right now (for tests).
    #[doc(hidden)]
    pub fn waiting(&self) -> usize {
        self.0
            .as_ref()
            .map_or(0, |shared| shared.waiting.load(Ordering::SeqCst))
    }

    /// Returns once no answer in „Gründlich“ runs and its model is not loaded,
    /// [`Error::Cancelled`] on `cancel`.
    pub async fn wait(&self, cancel: &CancellationToken) -> Result<()> {
        self.wait_noticed(cancel, &|_| {}).await
    }

    /// Like [`IngestPause::wait`]; `notice(true)` comes right before it waits and
    /// `notice(false)` when the wait ends, also by cancel. Nothing when it need not wait.
    pub async fn wait_noticed(
        &self,
        cancel: &CancellationToken,
        notice: &(dyn Fn(bool) + Send + Sync),
    ) -> Result<()> {
        let Some(shared) = &self.0 else {
            return Ok(());
        };
        let mut holds = shared.holds.subscribe();
        if *holds.borrow_and_update() == 0 {
            return Ok(());
        }
        notice(true);
        shared.waiting.fetch_add(1, Ordering::SeqCst);
        let result = tokio::select! {
            // The sender lives in `shared`, so the receiver never sees it closed.
            _ = holds.wait_for(|n| *n == 0) => Ok(()),
            () = cancel.cancelled() => Err(Error::Cancelled),
        };
        shared.waiting.fetch_sub(1, Ordering::SeqCst);
        notice(false);
        result
    }
}

/// A running answer or the loaded model of „Gründlich“ while it lives
/// ([`IngestPause::hold`]).
pub struct AnswerHold(Option<Arc<Shared>>);

impl Drop for AnswerHold {
    fn drop(&mut self) {
        if let Some(shared) = &self.0 {
            shared.holds.send_modify(|n| *n = n.saturating_sub(1));
        }
    }
}

/// Told when a file starts (`true`) or stops (`false`) waiting for the pause.
pub type WaitNotice = Arc<dyn Fn(&std::path::Path, bool) + Send + Sync>;

/// [`Parser`] that starts no new parse while the pause holds.
pub struct PausingParser {
    inner: Arc<dyn Parser>,
    pause: IngestPause,
    notice: Option<WaitNotice>,
}

impl PausingParser {
    /// `inner` parses once `pause` lets it.
    pub fn new(inner: Arc<dyn Parser>, pause: IngestPause) -> Self {
        Self {
            inner,
            pause,
            notice: None,
        }
    }

    /// Tells `notice` which file waits, so that the user interface shows it as waiting
    /// (ADR 0328).
    pub fn with_notice(mut self, notice: WaitNotice) -> Self {
        self.notice = Some(notice);
        self
    }

    async fn wait(&self, source: &SourceFile, cancel: &CancellationToken) -> Result<()> {
        match &self.notice {
            Some(notice) => {
                let path = source.path.as_path();
                self.pause
                    .wait_noticed(cancel, &|waiting| notice(path, waiting))
                    .await
            }
            None => self.pause.wait(cancel).await,
        }
    }
}

#[async_trait]
impl Parser for PausingParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        self.wait(source, &cancel).await?;
        self.inner.parse(source, cancel).await
    }

    async fn parse_with_progress(
        &self,
        source: &SourceFile,
        cancel: CancellationToken,
        progress: StageProgressCallback,
    ) -> Result<Document> {
        self.wait(source, &cancel).await?;
        self.inner
            .parse_with_progress(source, cancel, progress)
            .await
    }
}

/// [`Answerer`] that holds the pause during an answer in „Gründlich“.
pub struct PausingAnswerer {
    inner: Arc<dyn Answerer>,
    pause: IngestPause,
}

impl PausingAnswerer {
    /// Answers with `inner` and holds `pause` during answers in „Gründlich“.
    pub fn new(inner: Arc<dyn Answerer>, pause: IngestPause) -> Self {
        Self { inner, pause }
    }
}

#[async_trait]
impl Answerer for PausingAnswerer {
    async fn search(
        &self,
        request: &SearchRequest,
        cancel: CancellationToken,
    ) -> Result<Vec<SearchHit>> {
        self.inner.search(request, cancel).await
    }

    async fn ask(
        &self,
        question: &str,
        history: &[ChatTurn],
        level: AnswerLevel,
        language: UiLanguage,
        cancel: CancellationToken,
    ) -> Result<AnswerStream> {
        if level != AnswerLevel::Thorough || !self.pause.is_active() {
            return self
                .inner
                .ask(question, history, level, language, cancel)
                .await;
        }
        // From the call on: loading the answer model already takes the memory.
        let hold = self.pause.hold();
        let stream = self
            .inner
            .ask(question, history, level, language, cancel)
            .await?;
        Ok(HeldStream {
            inner: stream,
            hold: Some(hold),
        }
        .boxed())
    }
}

/// An answer stream that ends its hold when it ends or is dropped.
struct HeldStream {
    inner: AnswerStream,
    hold: Option<AnswerHold>,
}

impl Stream for HeldStream {
    type Item = Result<AnswerEvent>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        let next = self.inner.poll_next_unpin(cx);
        if let Poll::Ready(None) = next {
            self.hold = None;
        }
        next
    }
}
