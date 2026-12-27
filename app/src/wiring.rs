//! Builds the backend of the app from the real crates (F-O2, ADR 0238).
//!
//! [`wire`] is the one place where the components meet. It uses no Tauri types, so it can
//! move into a shared crate in Phase 2 (ADR 0226), and runs without a window. Order:
//!
//! 0. the default crypto provider of rustls (ADR 0266), before anything uses TLS,
//! 1. data folder, its length checked against the model files (O40), and its subfolders
//!    ([`AppPaths`]),
//! 2. `models.toml` from the program, validated,
//! 3. model hub (D) and hardware tier,
//! 4. store (G),
//! 5. index (E) in the embedding space of the embedder's entry; an index of another
//!    space or format is renamed and built again (F-O5, ADR 0158),
//! 6. parser (A) with the worker next to the program and `work/` as working folder; on
//!    machines with at most 16 GB it waits while the model of „Gründlich“ is loaded or
//!    answers (ADR 0326, ADR 0327),
//! 7. stand-ins for embedder, token counter, chunker and reranker (C, B) that load on
//!    first use ([`LazyModels`], F-O3, F-O19); no reranker below the minimum (ADR 0056),
//! 8. answer model (F) with `llama-server` from its folder next to the program,
//! 9. ingestion (H) and answering (I), sharing embedder, index and reranker,
//! 10. `KnowledgeBase`, `Backend` and the folder watcher.
//!
//! A failure in 1, 2, 4 or 5 ends the start with a [`StartError`]; missing models, a
//! missing worker or `llama-server` are no failure here.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures::future::BoxFuture;
use kb_core::{
    CancellationToken, Document, DocumentStatus, EmbeddingSpace, Error, Generator, HardwareTier,
    Index, KnowledgeBase, ModelHub, ModelManifest, ModelRole, Parser, PipelineConfig, Result,
    SourceFile, StageProgressCallback, Store, async_trait,
};

use crate::activity::{AwakeAnswerer, AwakeIngestor};
use crate::api::{Event, IngestWait};
use crate::backend::{Backend, EventSink};
use crate::ingest_pause::{IngestPause, PausingAnswerer, PausingParser, WaitNotice};
use crate::ingest_state::IngestTracker;
use crate::lazy::{DEFAULT_IDLE_UNLOAD, LazyModels, ModelLoader, OnnxLoader};
use crate::paths::{AppPaths, Programs};
use crate::start_error::{StartError, StartFailure};

/// The shared model manifest, built into the program.
pub const MODELS_TOML: &str = include_str!("../../models.toml");

/// Upper bound of threads for the answer model and the embedder (F-O8); Phase 2 sets the
/// value.
pub const MAX_THREADS: usize = 8;

/// Threads for the answer model and the embedder: the logical processors, at most
/// [`MAX_THREADS`].
pub fn default_threads() -> usize {
    std::thread::available_parallelism()
        .map_or(4, std::num::NonZeroUsize::get)
        .min(MAX_THREADS)
}

/// Opens the store at a path.
pub type OpenStore =
    Arc<dyn Fn(PathBuf) -> BoxFuture<'static, Result<Arc<dyn Store>>> + Send + Sync>;
/// Opens the index in a folder with a space and a vector weight.
pub type OpenIndex = Arc<
    dyn Fn(PathBuf, EmbeddingSpace, f32) -> BoxFuture<'static, Result<Arc<dyn Index>>>
        + Send
        + Sync,
>;
/// Builds the model hub over a manifest and the model folder (blocking).
pub type BuildHub = Arc<dyn Fn(ModelManifest, PathBuf) -> Result<Arc<dyn ModelHub>> + Send + Sync>;

/// The seams of the wiring. [`Components::default`] are the real crates; tests replace
/// single ones with doubles (slow store, model loader with delays).
#[derive(Clone)]
pub struct Components {
    /// Store (G).
    pub open_store: OpenStore,
    /// Index (E).
    pub open_index: OpenIndex,
    /// Model hub (D).
    pub build_hub: BuildHub,
    /// Builds embedder and reranker; `None` is [`OnnxLoader`] (C).
    pub loader: Option<Arc<dyn ModelLoader>>,
}

impl Default for Components {
    fn default() -> Self {
        Self {
            open_store: Arc::new(|path| {
                Box::pin(async move {
                    Ok(Arc::new(kb_store::SqliteStore::open(path).await?) as Arc<dyn Store>)
                })
            }),
            open_index: Arc::new(|dir, space, weight| {
                Box::pin(async move {
                    Ok(
                        Arc::new(kb_index::LanceIndex::open(dir, space, weight).await?)
                            as Arc<dyn Index>,
                    )
                })
            }),
            build_hub: Arc::new(|manifest, dir| {
                Ok(Arc::new(kb_hub::LocalModelHub::new(manifest, dir)?) as Arc<dyn ModelHub>)
            }),
            loader: None,
        }
    }
}

/// What the wiring needs besides the components.
#[derive(Debug, Clone)]
pub struct WiringConfig {
    /// Files and folders of the app.
    pub paths: AppPaths,
    /// Parse worker and `llama-server`.
    pub programs: Programs,
    /// Text of `models.toml` ([`MODELS_TOML`] in the app).
    pub manifest: String,
    /// Threads for answer model and embedder ([`default_threads`]).
    pub threads: usize,
    /// Idle time before embedder and reranker are unloaded ([`DEFAULT_IDLE_UNLOAD`]).
    pub idle_unload: Duration,
}

impl WiringConfig {
    /// The configuration of the app over `data_dir` and the programs next to the
    /// executable.
    pub fn new(data_dir: impl Into<PathBuf>, programs: Programs) -> Self {
        Self {
            paths: AppPaths::new(data_dir),
            programs,
            manifest: MODELS_TOML.to_owned(),
            threads: default_threads(),
            idle_unload: DEFAULT_IDLE_UNLOAD,
        }
    }
}

/// Something the user should learn after a successful start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartNotice {
    /// The index was of another format or embedding; it was renamed to `old` and a new one
    /// built, all documents are read in again (F-O5, ADR 0158).
    IndexRebuilt {
        /// The renamed old index folder.
        old: PathBuf,
    },
}

/// The wired backend with handles for tests, diagnostics and the end of the app.
pub struct Wired {
    /// The backend behind the commands.
    pub backend: Backend,
    /// Embedder, counter, chunker and reranker, loaded on first use.
    pub models: Arc<LazyModels>,
    /// The answer model (F).
    pub generator: Arc<dyn Generator>,
    /// The model hub (D).
    pub hub: Arc<dyn ModelHub>,
    /// Hardware tier of this machine.
    pub tier: HardwareTier,
    /// Holds back parsing while the model of „Gründlich“ is loaded or answers, on
    /// machines with at most 16 GB.
    pub ingest_pause: IngestPause,
    /// Notices for the user.
    pub notices: Vec<StartNotice>,
}

impl Wired {
    /// Ends everything (F-O9): cancels and awaits running operations and the folder
    /// watcher, then drops the components on a blocking thread, so that the store closes
    /// outside an executor thread and `llama-server` ends.
    pub async fn shutdown(self) {
        self.backend.shutdown().await;
        let _ = tokio::task::spawn_blocking(move || drop(self)).await;
    }
}

/// The parser as ingestion uses it (F-O5, F-O19):
///
/// - it marks the embedder in use while it parses a file, because embedding follows, so a
///   long PDF does not let the embedder unload;
/// - a missing parse worker fails the file with `parse`, not with the `io` that starting a
///   missing program gives, which stays for files that cannot be read.
pub struct IngestionParser {
    inner: Arc<dyn Parser>,
    models: Arc<LazyModels>,
    worker: PathBuf,
}

impl IngestionParser {
    /// `inner` parses with the worker program `worker`; `models` holds the embedder.
    pub fn new(inner: Arc<dyn Parser>, models: Arc<LazyModels>, worker: PathBuf) -> Self {
        Self {
            inner,
            models,
            worker,
        }
    }

    /// `Error::Parse` if the worker program is missing.
    async fn worker_present(&self) -> Result<()> {
        let present = tokio::fs::metadata(&self.worker)
            .await
            .is_ok_and(|meta| meta.is_file());
        if present {
            Ok(())
        } else {
            Err(Error::Parse(format!(
                "the parse worker {} is missing; the app must be installed again",
                self.worker.display()
            )))
        }
    }
}

#[async_trait]
impl Parser for IngestionParser {
    async fn parse(&self, source: &SourceFile, cancel: CancellationToken) -> Result<Document> {
        let _use = self.models.hold_embedder();
        self.worker_present().await?;
        self.inner.parse(source, cancel).await
    }

    async fn parse_with_progress(
        &self,
        source: &SourceFile,
        cancel: CancellationToken,
        progress: StageProgressCallback,
    ) -> Result<Document> {
        let _use = self.models.hold_embedder();
        self.worker_present().await?;
        self.inner
            .parse_with_progress(source, cancel, progress)
            .await
    }
}

/// A free name next to `dir` for the old index: `index.old-<seconds>[-n]`.
fn old_index_name(dir: &Path) -> PathBuf {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let name = dir
        .file_name()
        .map_or_else(|| "index".into(), |n| n.to_string_lossy().into_owned());
    let mut candidate = dir.with_file_name(format!("{name}.old-{seconds}"));
    let mut n = 1;
    while candidate.exists() {
        candidate = dir.with_file_name(format!("{name}.old-{seconds}-{n}"));
        n += 1;
    }
    candidate
}

/// The configuration of the answer model (step 8): `llama-server` and, outside Windows,
/// the watchdog it runs under from the package (F-O7-mac, ADR 0303).
pub fn generator_config(
    manifest: &ModelManifest,
    paths: &AppPaths,
    programs: &Programs,
    tier: HardwareTier,
    context_tokens: u32,
    threads: usize,
) -> kb_llm::GeneratorConfig {
    let mut config = kb_llm::GeneratorConfig::new(
        manifest.clone(),
        paths.models_dir.clone(),
        tier,
        context_tokens,
        programs.llama_server.clone(),
        u32::try_from(threads).unwrap_or(1),
    );
    config.watchdog.clone_from(&programs.watchdog);
    config
}

fn config_error(error: impl std::fmt::Display) -> StartError {
    StartError::new(StartFailure::Configuration, error.to_string())
}

/// Builds the backend (see the module documentation) and starts the folder watcher.
/// `emit` receives all events of the backend.
pub async fn wire(
    config: WiringConfig,
    components: Components,
    emit: EventSink,
) -> std::result::Result<Wired, StartError> {
    let WiringConfig {
        paths,
        programs,
        manifest,
        threads,
        idle_unload,
    } = config;

    // (0) Crypto provider of rustls, before the model hub or the index use TLS.
    crate::install_crypto_provider();

    // (1) Data folder.
    // Before anything is created: the model hub refuses model files whose path is too
    // long (O40); say so at start, with the length that fits, instead of an unclear error
    // when the models are provided.
    let max = crate::paths::max_data_dir_chars(
        &ModelManifest::from_toml_str(&manifest).map_err(config_error)?,
    );
    let length = std::path::absolute(&paths.data_dir).map_or_else(
        |_| crate::paths::path_chars(&paths.data_dir),
        |p| crate::paths::path_chars(&p),
    );
    if length > max {
        return Err(StartError::new(
            StartFailure::DataFolderTooLong { length, max },
            format!("data folder of {length} characters, at most {max}"),
        ));
    }
    {
        let paths = paths.clone();
        tokio::task::spawn_blocking(move || paths.create_folders())
            .await
            .map_err(config_error)?
            .map_err(|e| StartError::from_data_folder(&e))?;
    }

    // (2) Manifest.
    let manifest = ModelManifest::from_toml_str(&manifest).map_err(config_error)?;
    manifest.validate().map_err(config_error)?;

    // (3) Model hub and hardware tier.
    let hub = {
        let build = Arc::clone(&components.build_hub);
        let (manifest, dir) = (manifest.clone(), paths.models_dir.clone());
        tokio::task::spawn_blocking(move || build(manifest, dir))
            .await
            .map_err(config_error)?
            .map_err(config_error)?
    };
    let hardware = hub.hardware().map_err(config_error)?;
    let tier = HardwareTier::from_total_ram(hardware.total_ram_bytes);
    let ingest_pause = IngestPause::for_machine(hardware.total_ram_bytes);

    // (4) Store.
    let store = (components.open_store)(paths.database.clone())
        .await
        .map_err(StartError::from_store)?;
    let rest = Rest {
        paths,
        programs,
        threads,
        idle_unload,
        manifest,
        hub,
        tier,
        ingest_pause,
    };
    match wire_after_store(rest, components, Arc::clone(&store), emit).await {
        Ok(wired) => Ok(wired),
        Err(mut error) => {
            // The dialog speaks the language of the settings when they are readable.
            error.language = store.settings().await.ok().map(|s| s.ui_language);
            // The last reference: closing the store blocks, never on an executor thread.
            let _ = tokio::task::spawn_blocking(move || drop(store)).await;
            Err(error)
        }
    }
}

/// What steps 5 to 10 need from the steps before.
struct Rest {
    paths: AppPaths,
    programs: Programs,
    threads: usize,
    idle_unload: Duration,
    manifest: ModelManifest,
    hub: Arc<dyn ModelHub>,
    tier: HardwareTier,
    ingest_pause: IngestPause,
}

async fn wire_after_store(
    rest: Rest,
    components: Components,
    store: Arc<dyn Store>,
    emit: EventSink,
) -> std::result::Result<Wired, StartError> {
    let Rest {
        paths,
        programs,
        threads,
        idle_unload,
        manifest,
        hub,
        tier,
        ingest_pause,
    } = rest;
    // (5) Index in the space of the embedder's entry.
    let embedding = manifest
        .select(ModelRole::Embedding, tier)
        .ok_or_else(|| config_error(format!("no embedding model for tier {tier:?}")))?;
    let space = EmbeddingSpace {
        model_id: embedding.id.clone(),
        dimension: embedding.dimension.ok_or_else(|| {
            config_error(format!("embedding model {} has no dimension", embedding.id))
        })?,
    };
    let reranker_entry = manifest.select(ModelRole::Reranker, tier).cloned();
    let mut pipeline = PipelineConfig::default();
    if let Some(value) = reranker_entry
        .as_ref()
        .and_then(|entry| entry.min_relevance)
    {
        pipeline.min_relevance = value;
    }
    let mut notices = Vec::new();
    let index = match (components.open_index)(
        paths.index_dir.clone(),
        space.clone(),
        pipeline.vector_weight,
    )
    .await
    {
        Ok(index) => index,
        Err(Error::EmbeddingMismatch(_)) => {
            let old = old_index_name(&paths.index_dir);
            std::fs::rename(&paths.index_dir, &old).map_err(|e| {
                StartError::new(
                    StartFailure::IndexUnreadable,
                    format!("cannot rename the index: {e}"),
                )
            })?;
            let index = (components.open_index)(
                paths.index_dir.clone(),
                space.clone(),
                pipeline.vector_weight,
            )
            .await
            .map_err(StartError::from_index)?;
            requeue_all(store.as_ref())
                .await
                .map_err(StartError::from_store)?;
            notices.push(StartNotice::IndexRebuilt { old });
            index
        }
        Err(error) => return Err(StartError::from_index(error)),
    };

    // (6) Parser, (7) lazy models.
    let mut parser_config = kb_parse::ParserConfig::new(
        manifest.clone(),
        tier,
        paths.models_dir.clone(),
        programs.parse_worker.clone(),
    );
    parser_config.work_dir = paths.work_dir.clone();
    let loader = components.loader.clone().unwrap_or_else(|| {
        Arc::new(OnnxLoader::new(
            manifest.clone(),
            tier,
            paths.models_dir.clone(),
            Arc::clone(&hub),
            threads,
        ))
    });
    let models = LazyModels::new(
        loader,
        space,
        reranker_entry.is_some(),
        pipeline.chunk_max_tokens as usize,
        idle_unload,
    );
    // The last stage of every file, for `get_ingest_progress`; a file waiting for the
    // pause shows as waiting (ADR 0328).
    let tracker = Arc::new(IngestTracker::new());
    let parser: Arc<dyn Parser> = Arc::new(
        PausingParser::new(
            Arc::new(IngestionParser::new(
                Arc::new(kb_parse::DoclingParser::new(parser_config)),
                Arc::clone(&models),
                programs.parse_worker.clone(),
            )),
            ingest_pause.clone(),
        )
        .with_notice(wait_notice(Arc::clone(&tracker), Arc::clone(&emit))),
    );

    // (8) Answer model. While its model of „Gründlich“ is loaded, no new parse on 16 GB
    // (ADR 0327).
    let llama = kb_llm::LlamaGenerator::new(generator_config(
        &manifest,
        &paths,
        &programs,
        tier,
        pipeline.context_tokens,
        threads,
    ))
    .map_err(config_error)?;
    ingest_pause.follow_model(llama.resident_level());
    let generator: Arc<dyn Generator> = Arc::new(llama);

    // (9) Ingestion and answering.
    let embedder = models.embedder();
    // Searches, answers and synchronisations keep App Nap off (`activity.rs`, B1).
    let ingestor = Arc::new(AwakeIngestor(Arc::new(kb_ingest::FileIngestor::new(
        parser,
        models.chunker(),
        Arc::clone(&embedder),
        Arc::clone(&index),
        Arc::clone(&store),
    ))));
    let answerer = Arc::new(AwakeAnswerer(Arc::new(
        kb_rag::RagAnswerer::new(
            embedder,
            index,
            models.reranker(),
            Arc::clone(&generator),
            pipeline,
        )
        .map_err(config_error)?,
    )));

    // (10) Facade, backend, folder watcher.
    // No new parse during answers in „Gründlich“ on 16 GB, for the user interface and MCP.
    let answerer = Arc::new(PausingAnswerer::new(answerer, ingest_pause.clone()));
    let kb = KnowledgeBase::new(ingestor, answerer, store);
    let backend = Backend::with_tracker(kb, Arc::clone(&hub), manifest, emit, tracker);
    backend.start();
    Ok(Wired {
        backend,
        models,
        generator,
        hub,
        tier,
        ingest_pause,
        notices,
    })
}

/// Marks a file as waiting for the pause of ADR 0326/0327 in `tracker` and tells the user
/// interface (`ingest_progress` with `waiting`, ADR 0328).
pub fn wait_notice(tracker: Arc<IngestTracker>, emit: EventSink) -> WaitNotice {
    Arc::new(move |path, waiting| {
        let reason = waiting.then_some(IngestWait::Thorough);
        if let Some(progress) = tracker.set_waiting(path, reason) {
            emit(Event::IngestProgress(progress));
        }
    })
}

/// Sets every document to be read in again: `Queued` without content hash, which the
/// next synchronisation processes (rule 4 of `kb_core::Ingestor`).
async fn requeue_all(store: &dyn Store) -> Result<()> {
    for mut record in store.documents().await? {
        record.status = DocumentStatus::Queued;
        record.content_hash = None;
        store.upsert_document(&record).await?;
    }
    Ok(())
}
