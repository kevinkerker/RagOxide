//! Embedder, token counter, chunker and reranker that load on first use and unload when
//! idle (F-O3, F-O19, ADR 0245).
//!
//! The app starts without building any of them: their constructors need the model files,
//! which may still be missing, and block for seconds (`kb-models/README.md`). A
//! [`LazyModels`] hands out stand-ins that implement the traits of `kb-core`; the first
//! call that needs a model checks its files ([`ModelLoader::check`], `ModelMissing` if
//! they are not ready), builds it on a blocking thread and keeps it. Concurrent first calls
//! build once. After `provide_models` the next call finds the files, without a restart.
//!
//! Embedder and reranker are dropped, each on its own, when no call used them for the idle
//! time ([`DEFAULT_IDLE_UNLOAD`]); a running call or a [`UseGuard`] (held by the app while
//! a file is parsed for ingestion) counts as use. The value is dropped on a blocking
//! thread. The next call loads again. While a model loads or is in use, the app holds an
//! [`Activity`] against App Nap (B1). The token counter shares the tokenizer of the
//! embedder (about 32 MB) and is kept once loaded, together with the chunker that holds
//! it, so unloading the embedder frees only its session.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use kb_core::{
    CancellationToken, Chunk, Chunker, Document, Embedder, Embedding, EmbeddingSpace, Error,
    HardwareTier, ModelHub, ModelManifest, ModelRole, Reranker, ResolvedModel, Result,
    TokenCounter, async_trait,
};
use tokio::time::Instant;

use crate::activity::Activity;

/// Time without a call after which embedder and reranker are unloaded (ADR 0245). Phase 2
/// sets the value; tests pass a short one to [`LazyModels::new`].
pub const DEFAULT_IDLE_UNLOAD: Duration = Duration::from_secs(5 * 60);

/// An embedder together with the token counter that shares its tokenizer.
#[derive(Clone)]
pub struct LoadedEmbedder {
    /// The embedder.
    pub embedder: Arc<dyn Embedder>,
    /// Token counter over the embedder's tokenizer.
    pub counter: Arc<dyn TokenCounter>,
}

/// Builds the models behind [`LazyModels`].
#[async_trait]
pub trait ModelLoader: Send + Sync {
    /// Checks that the files of the model of `role` are ready, without blocking work;
    /// `Error::ModelMissing` if not.
    async fn check(&self, role: ModelRole) -> Result<()>;

    /// Builds the embedder and its token counter. Blocks; called on a blocking thread.
    fn build_embedder(&self) -> Result<LoadedEmbedder>;

    /// Builds the reranker. Blocks; called on a blocking thread.
    fn build_reranker(&self) -> Result<Arc<dyn Reranker>>;
}

/// The loader of the app: ONNX models of package C from the model folder, checked with
/// the model hub (presence and checksum, as `missing` reports them).
pub struct OnnxLoader {
    manifest: ModelManifest,
    tier: HardwareTier,
    models_dir: std::path::PathBuf,
    hub: Arc<dyn ModelHub>,
    threads: usize,
}

impl OnnxLoader {
    /// Loader over the model folder `models_dir` of `hub`, with `threads` per model.
    pub fn new(
        manifest: ModelManifest,
        tier: HardwareTier,
        models_dir: std::path::PathBuf,
        hub: Arc<dyn ModelHub>,
        threads: usize,
    ) -> Self {
        Self {
            manifest,
            tier,
            models_dir,
            hub,
            threads,
        }
    }

    fn resolved(&self, role: ModelRole) -> Result<ResolvedModel> {
        let entry = self
            .manifest
            .select(role, self.tier)
            .ok_or_else(|| Error::Config(format!("no {role:?} model for tier {:?}", self.tier)))?
            .on_tier(self.tier);
        let dir = self.models_dir.join(&entry.id);
        Ok(ResolvedModel { entry, dir })
    }
}

#[async_trait]
impl ModelLoader for OnnxLoader {
    async fn check(&self, role: ModelRole) -> Result<()> {
        let model = self.resolved(role)?;
        let missing = self
            .hub
            .missing(self.tier, kb_core::AnswerLevel::Fast)
            .await?;
        if let Some(file) = missing.iter().find(|m| m.model_id == model.entry.id) {
            return Err(Error::ModelMissing(format!(
                "the {role:?} model {} is not provided: file {} is missing or does not match its checksum",
                model.entry.id, file.file
            )));
        }
        Ok(())
    }

    fn build_embedder(&self) -> Result<LoadedEmbedder> {
        let embedder =
            kb_models::OnnxEmbedder::new(&self.resolved(ModelRole::Embedding)?, self.threads)?;
        let counter: Arc<dyn TokenCounter> = Arc::new(embedder.token_counter());
        Ok(LoadedEmbedder {
            embedder: Arc::new(embedder),
            counter,
        })
    }

    fn build_reranker(&self) -> Result<Arc<dyn Reranker>> {
        Ok(Arc::new(kb_models::OnnxReranker::new(
            &self.resolved(ModelRole::Reranker)?,
            self.threads,
        )?))
    }
}

type BuildFn<T> = dyn Fn(&dyn ModelLoader) -> Result<T> + Send + Sync;

/// One model that loads on first use and unloads after the idle time.
struct Slot<T: Clone + Send + 'static> {
    role: ModelRole,
    loader: Arc<dyn ModelLoader>,
    build: Arc<BuildFn<T>>,
    idle: Duration,
    value: tokio::sync::Mutex<Option<T>>,
    loaded: AtomicBool,
    busy: AtomicUsize,
    last_used: Mutex<Instant>,
    loads: AtomicU64,
    unloads: AtomicU64,
}

/// Marks a model as in use while it lives; when the last one ends, the idle time starts.
pub struct UseGuard {
    end: Option<Box<dyn FnOnce() + Send + Sync>>,
}

impl Drop for UseGuard {
    fn drop(&mut self) {
        if let Some(end) = self.end.take() {
            end();
        }
    }
}

impl<T: Clone + Send + Sync + 'static> Slot<T> {
    fn new(
        role: ModelRole,
        loader: Arc<dyn ModelLoader>,
        build: Arc<BuildFn<T>>,
        idle: Duration,
    ) -> Arc<Self> {
        Arc::new(Self {
            role,
            loader,
            build,
            idle,
            value: tokio::sync::Mutex::new(None),
            loaded: AtomicBool::new(false),
            busy: AtomicUsize::new(0),
            last_used: Mutex::new(Instant::now()),
            loads: AtomicU64::new(0),
            unloads: AtomicU64::new(0),
        })
    }

    fn hold(self: &Arc<Self>) -> UseGuard {
        self.busy.fetch_add(1, Ordering::SeqCst);
        let slot = Arc::clone(self);
        // Loading and work of a model keep App Nap off (B1).
        let activity = Activity::begin();
        UseGuard {
            end: Some(Box::new(move || {
                drop(activity);
                *slot
                    .last_used
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner) = Instant::now();
                slot.busy.fetch_sub(1, Ordering::SeqCst);
            })),
        }
    }

    /// The model, loaded if needed, and a guard that marks it in use.
    async fn acquire(self: &Arc<Self>) -> Result<(T, UseGuard)> {
        let guard = self.hold();
        let mut value = self.value.lock().await;
        if let Some(loaded) = value.as_ref() {
            return Ok((loaded.clone(), guard));
        }
        self.loader.check(self.role).await?;
        let loader = Arc::clone(&self.loader);
        let build = Arc::clone(&self.build);
        let role = self.role;
        let built = tokio::task::spawn_blocking(move || build(loader.as_ref()))
            .await
            .map_err(|e| Error::Model(format!("loading the {role:?} model failed: {e}")))??;
        *value = Some(built.clone());
        self.loaded.store(true, Ordering::SeqCst);
        self.loads.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(Self::unload_when_idle(Arc::downgrade(self)));
        Ok((built, guard))
    }

    /// Waits until the model was idle for the idle time and drops it; ends with that or
    /// when the slot is gone.
    async fn unload_when_idle(slot: Weak<Self>) {
        loop {
            let wake = {
                let Some(slot) = slot.upgrade() else { return };
                let last = *slot
                    .last_used
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                (last + slot.idle).max(Instant::now() + Duration::from_millis(1))
            };
            tokio::time::sleep_until(wake).await;
            let Some(slot) = slot.upgrade() else { return };
            let mut value = slot.value.lock().await;
            let last = *slot
                .last_used
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if slot.busy.load(Ordering::SeqCst) > 0 || last.elapsed() < slot.idle {
                if slot.busy.load(Ordering::SeqCst) > 0 {
                    // In use: count the idle time from now on, at the latest.
                    *slot
                        .last_used
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner) = Instant::now();
                }
                continue;
            }
            let dropped = value.take();
            slot.loaded.store(false, Ordering::SeqCst);
            slot.unloads.fetch_add(1, Ordering::SeqCst);
            drop(value);
            // Dropping a session may block; never on an executor thread.
            let _ = tokio::task::spawn_blocking(move || drop(dropped)).await;
            return;
        }
    }
}

/// Load state of the lazy models, for tests and the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelState {
    /// The embedder is loaded.
    pub embedder_loaded: bool,
    /// The reranker is loaded.
    pub reranker_loaded: bool,
    /// The token counter has been built (it stays).
    pub counter_built: bool,
    /// The chunker has been built (it stays).
    pub chunker_built: bool,
    /// Times the embedder was loaded.
    pub embedder_loads: u64,
    /// Times the embedder was unloaded.
    pub embedder_unloads: u64,
    /// Times the reranker was loaded.
    pub reranker_loads: u64,
    /// Times the reranker was unloaded.
    pub reranker_unloads: u64,
}

/// Embedder, token counter, chunker and reranker of the app, loaded on first use.
pub struct LazyModels {
    space: EmbeddingSpace,
    chunk_max_tokens: usize,
    embedder: Arc<Slot<LoadedEmbedder>>,
    reranker: Option<Arc<Slot<Arc<dyn Reranker>>>>,
    counter: tokio::sync::OnceCell<Arc<dyn TokenCounter>>,
    chunker: tokio::sync::OnceCell<kb_chunk::DocumentChunker>,
}

impl LazyModels {
    /// Lazy models over `loader`. `space` is the embedding space of the embedder's entry
    /// in the manifest (known without loading); without `with_reranker` (below the
    /// minimum, ADR 0056) there is no reranker. `idle` is the idle time before unloading.
    pub fn new(
        loader: Arc<dyn ModelLoader>,
        space: EmbeddingSpace,
        with_reranker: bool,
        chunk_max_tokens: usize,
        idle: Duration,
    ) -> Arc<Self> {
        let embedder = Slot::new(
            ModelRole::Embedding,
            Arc::clone(&loader),
            Arc::new(|loader: &dyn ModelLoader| loader.build_embedder()),
            idle,
        );
        let reranker = with_reranker.then(|| {
            Slot::new(
                ModelRole::Reranker,
                Arc::clone(&loader),
                Arc::new(|loader: &dyn ModelLoader| loader.build_reranker()),
                idle,
            )
        });
        Arc::new(Self {
            space,
            chunk_max_tokens,
            embedder,
            reranker,
            counter: tokio::sync::OnceCell::new(),
            chunker: tokio::sync::OnceCell::new(),
        })
    }

    /// The embedder stand-in.
    pub fn embedder(self: &Arc<Self>) -> Arc<dyn Embedder> {
        Arc::new(LazyEmbedder(Arc::clone(self)))
    }

    /// The reranker stand-in, `None` without a reranker.
    pub fn reranker(self: &Arc<Self>) -> Option<Arc<dyn Reranker>> {
        self.reranker
            .as_ref()
            .map(|_| Arc::new(LazyReranker(Arc::clone(self))) as Arc<dyn Reranker>)
    }

    /// The token counter stand-in.
    pub fn token_counter(self: &Arc<Self>) -> Arc<dyn TokenCounter> {
        Arc::new(LazyCounter(Arc::clone(self)))
    }

    /// The chunker stand-in.
    pub fn chunker(self: &Arc<Self>) -> Arc<dyn Chunker> {
        Arc::new(LazyChunker(Arc::clone(self)))
    }

    /// Marks the embedder in use while the guard lives, loaded or not: ingestion holds it
    /// while a file is parsed, because embedding follows (F-O19).
    pub fn hold_embedder(&self) -> UseGuard {
        self.embedder.hold()
    }

    /// Load state.
    pub fn state(&self) -> ModelState {
        let (reranker_loaded, reranker_loads, reranker_unloads) =
            self.reranker.as_ref().map_or((false, 0, 0), |slot| {
                (
                    slot.loaded.load(Ordering::SeqCst),
                    slot.loads.load(Ordering::SeqCst),
                    slot.unloads.load(Ordering::SeqCst),
                )
            });
        ModelState {
            embedder_loaded: self.embedder.loaded.load(Ordering::SeqCst),
            reranker_loaded,
            counter_built: self.counter.initialized(),
            chunker_built: self.chunker.initialized(),
            embedder_loads: self.embedder.loads.load(Ordering::SeqCst),
            embedder_unloads: self.embedder.unloads.load(Ordering::SeqCst),
            reranker_loads,
            reranker_unloads,
        }
    }

    async fn counter(&self) -> Result<Arc<dyn TokenCounter>> {
        self.counter
            .get_or_try_init(|| async {
                let (loaded, _use) = self.embedder.acquire().await?;
                Ok::<_, Error>(loaded.counter)
            })
            .await
            .cloned()
    }

    async fn embedder_now(&self) -> Result<(Arc<dyn Embedder>, UseGuard)> {
        let (loaded, guard) = self.embedder.acquire().await?;
        if loaded.embedder.space() != self.space {
            return Err(Error::Config(format!(
                "the embedder has space {:?}, the manifest says {:?}",
                loaded.embedder.space(),
                self.space
            )));
        }
        Ok((loaded.embedder, guard))
    }
}

struct LazyEmbedder(Arc<LazyModels>);

#[async_trait]
impl Embedder for LazyEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.0.space.clone()
    }

    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        let (embedder, _use) = self.0.embedder_now().await?;
        embedder.embed_query(query).await
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        let (embedder, _use) = self.0.embedder_now().await?;
        embedder.embed_documents(chunks, cancel).await
    }
}

struct LazyReranker(Arc<LazyModels>);

#[async_trait]
impl Reranker for LazyReranker {
    async fn rerank(
        &self,
        query: &str,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<f32>> {
        let slot = self
            .0
            .reranker
            .as_ref()
            .ok_or_else(|| Error::Config("this tier has no reranker".into()))?;
        let (reranker, _use) = slot.acquire().await?;
        reranker.rerank(query, chunks, cancel).await
    }
}

struct LazyCounter(Arc<LazyModels>);

#[async_trait]
impl TokenCounter for LazyCounter {
    async fn count_tokens(&self, text: &str) -> Result<usize> {
        self.0.counter().await?.count_tokens(text).await
    }
}

struct LazyChunker(Arc<LazyModels>);

#[async_trait]
impl Chunker for LazyChunker {
    async fn chunk(&self, document: &Document) -> Result<Vec<Chunk>> {
        let models = &self.0;
        // Embedding follows the chunking of a file: the embedder counts as in use.
        let _use = models.hold_embedder();
        let chunker = models
            .chunker
            .get_or_try_init(|| async {
                let counter = models.counter().await?;
                Ok::<_, Error>(kb_chunk::DocumentChunker::new(
                    counter,
                    models.chunk_max_tokens,
                ))
            })
            .await?;
        chunker.chunk(document).await
    }
}
