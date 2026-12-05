//! Model management: hardware detection, download with resume and checksum, pre-filled
//! offline model folder (package D, implements [`kb_core::ModelHub`]).
//!
//! [`LocalModelHub`] keeps the models of `models.toml` in a model directory, one folder
//! per model `id`. A file found there with a matching SHA-256 is used as it is; a missing
//! one is copied from an offline package or downloaded from its only address, resumed
//! after a cancel or failure and moved to its target name only after its checksum
//! matched. The German `README.md` of the crate describes the behaviour in detail.
//!
//! Every method that does I/O must run inside a Tokio runtime: file work goes to its
//! blocking thread pool, downloads use `reqwest`.

mod cache;
mod errors;
mod files;
mod jobs;
mod layout;
mod net;
mod options;
mod system;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use kb_core::{
    AnswerLevel, Error, HardwareInfo, HardwareTier, MissingModelFile, ModelEntry, ModelEvent,
    ModelFileStatus, ModelHub, ModelManifest, ModelProgressCallback, ModelStorage, ResolvedModel,
    Result, canonical_path,
};
use reqwest::Client;
use tokio_util::sync::CancellationToken;

pub use options::{TestNetwork, TestOptions, TestProxy, TestResolver, Timings, WriteFault};

use crate::cache::ChecksumCache;
use crate::files::Verifier;
use crate::layout::{CACHE_FILE, FileSpec, WORK_DIR};

/// The model management over one model directory (implements [`ModelHub`]).
///
/// A transfer ends within a second once no call waits for it any more. Every call
/// borrows the hub, so when the hub is dropped no call waits, and nothing writes into the
/// model directory after that second.
pub struct LocalModelHub {
    inner: Arc<Inner>,
}

/// State shared by the hub and its fetches.
pub(crate) struct Inner {
    manifest: ModelManifest,
    /// The model directory in `canonical_path` form.
    dir: PathBuf,
    /// The work folder for partial files and the checksum cache (F-D4).
    work: PathBuf,
    client: Client,
    timings: Timings,
    write_fault: Option<WriteFault>,
    /// Test tool, see [`TestOptions::follow_delay`].
    follow_delay: Option<std::time::Duration>,
    cache: Mutex<ChecksumCache>,
    /// Bytes read from disk to compute checksums of files already there.
    hashed: AtomicU64,
    jobs: jobs::Jobs,
    next_job: AtomicU64,
}

impl LocalModelHub {
    /// The hub over `manifest` and the model directory `models_dir`, as the app uses it.
    ///
    /// `models_dir` may be in any absolute form and need not exist; nothing is created
    /// before the first file is provided. A relative path is `Error::InvalidInput`, a
    /// manifest that fails [`ModelManifest::validate`] is `Error::Config`. Certificates
    /// are checked through Windows; the proxy comes from `HTTPS_PROXY`, `ALL_PROXY` and
    /// `NO_PROXY`, else from the Windows settings (ADR 0166).
    pub fn new(manifest: ModelManifest, models_dir: PathBuf) -> Result<Self> {
        Self::with_test_options(manifest, models_dir, TestOptions::default())
    }

    /// Test tool: the hub with shorter time limits, the network seam of F-D10 or an
    /// injected write failure. With [`TestOptions::default`] it is the same as
    /// [`LocalModelHub::new`]. The app does not use it.
    pub fn with_test_options(
        manifest: ModelManifest,
        models_dir: PathBuf,
        options: TestOptions,
    ) -> Result<Self> {
        manifest.validate()?;
        let dir = canonical_path(&models_dir)?;
        let work = dir.join(WORK_DIR);
        let client = net::client(&options.timings, options.network.as_ref())?;
        Ok(Self {
            inner: Arc::new(Inner {
                manifest,
                cache: Mutex::new(ChecksumCache::new(work.join(CACHE_FILE))),
                dir,
                work,
                client,
                timings: options.timings,
                write_fault: options.write_fault,
                follow_delay: options.follow_delay,
                hashed: AtomicU64::new(0),
                jobs: Mutex::default(),
                next_job: AtomicU64::new(0),
            }),
        })
    }

    /// The time limits in use; [`Timings::STANDARD`] unless set as a test tool.
    pub fn timings(&self) -> Timings {
        self.inner.timings
    }

    /// Bytes this hub has read from disk to compute checksums of files already there
    /// (under the target name in the checks of `provide` and `missing`, and the part of
    /// a partial file before resuming). Copied and downloaded bytes are hashed while
    /// they are written and not counted. A diagnostic for tests and measurements.
    pub fn checksum_bytes_read(&self) -> u64 {
        self.inner.hashed.load(Ordering::Relaxed)
    }

    /// The models and files of `level` on `tier`, in the order of
    /// [`ModelManifest::models_for`].
    fn files(
        &self,
        tier: HardwareTier,
        level: AnswerLevel,
    ) -> Result<(Vec<ModelEntry>, Vec<FileSpec>)> {
        let entries = self.inner.manifest.models_for(tier, level)?;
        let files = layout::specs(&self.inner.dir, &entries);
        Ok((entries, files))
    }

    /// Expected checksum of every file `provide` can make ready on any tier and level,
    /// by lower-case `<id>/<path>`: the files whose partial files are kept (F-D15).
    fn known_files(&self) -> HashMap<String, Option<String>> {
        let manifest = &self.inner.manifest;
        let mut known = HashMap::new();
        for tier in [HardwareTier::Supported, HardwareTier::BelowMinimum] {
            for level in manifest.levels(tier) {
                for entry in manifest.models_for(tier, level).unwrap_or_default() {
                    for file in &entry.files {
                        known.insert(
                            format!("{}/{}", entry.id, file.path).to_lowercase(),
                            file.sha256.clone(),
                        );
                    }
                }
            }
        }
        known
    }
}

impl std::fmt::Debug for LocalModelHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalModelHub")
            .field("dir", &self.inner.dir)
            .field("timings", &self.inner.timings)
            .finish_non_exhaustive()
    }
}

/// Runs blocking work on the blocking thread pool.
pub(crate) async fn run_blocking<T: Send + 'static>(
    op: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(op)
        .await
        .map_err(|e| Error::Io(std::io::Error::other(format!("blocking task: {e}"))))?
}

/// Runs `work` until it ends or `cancel` fires.
async fn or_cancel<T>(
    cancel: &CancellationToken,
    work: impl std::future::Future<Output = Result<T>>,
) -> Result<T> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(Error::Cancelled),
        result = work => result,
    }
}

/// F-D15 and F-D8 before the first fetch: removes orphaned partial files and fails with
/// `StorageFull` if the known remaining sizes of the files still to fetch exceed the
/// free space. Writes nothing else.
fn prepare(
    inner: &Inner,
    known: &HashMap<String, Option<String>>,
    files: &[FileSpec],
) -> Result<()> {
    files::remove_orphans(&inner.work, known);
    let mut needed: u64 = 0;
    for file in files.iter().filter(|f| f.sha256.is_some()) {
        if file.target.is_file() {
            continue;
        }
        let part = std::fs::metadata(&file.partial).map_or(0, |m| m.len());
        needed += file.size_bytes.unwrap_or(0).saturating_sub(part);
    }
    if needed > 0 {
        let free = system::free_bytes(&inner.dir)?;
        if needed > free {
            return Err(Error::StorageFull(format!(
                "{needed} bytes needed for the models, {free} bytes free in {}",
                inner.dir.display()
            )));
        }
    }
    Ok(())
}

#[async_trait]
impl ModelHub for LocalModelHub {
    fn hardware(&self) -> Result<HardwareInfo> {
        system::hardware()
    }

    fn storage(&self) -> Result<ModelStorage> {
        Ok(ModelStorage {
            dir: self.inner.dir.clone(),
            free_bytes: system::free_bytes(&self.inner.dir)?,
        })
    }

    async fn provide(
        &self,
        tier: HardwareTier,
        level: AnswerLevel,
        source: Option<PathBuf>,
        progress: ModelProgressCallback,
        cancel: CancellationToken,
    ) -> Result<Vec<ResolvedModel>> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let (entries, files) = self.files(tier, level)?;
        let source = source.map(|s| canonical_path(&s)).transpose()?;
        layout::check_paths(&self.inner.dir, &files)?;
        {
            let inner = Arc::clone(&self.inner);
            let known = self.known_files();
            let files = files.clone();
            or_cancel(
                &cancel,
                run_blocking(move || prepare(&inner, &known, &files)),
            )
            .await?;
        }

        let mut files = files.into_iter();
        let mut resolved = Vec::with_capacity(entries.len());
        for entry in entries {
            for spec in files.by_ref().take(entry.files.len()) {
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                let emit = |status| {
                    progress(ModelEvent {
                        model_id: spec.model_id.clone(),
                        role: spec.role,
                        file: spec.path.clone(),
                        status,
                    });
                };
                emit(ModelFileStatus::Verifying);
                if spec.sha256.is_none() {
                    return Err(Error::Model(format!(
                        "{}: no sha256 in models.toml, the file cannot be verified",
                        spec.key()
                    )));
                }
                let (job, receiver) = jobs::join(&self.inner, &spec, source.clone());
                jobs::follow(job, receiver, &emit, &cancel, self.inner.follow_delay).await?;
                emit(ModelFileStatus::Ready);
            }
            resolved.push(ResolvedModel {
                dir: self.inner.dir.join(&entry.id),
                entry,
            });
        }
        Ok(resolved)
    }

    async fn missing(
        &self,
        tier: HardwareTier,
        level: AnswerLevel,
    ) -> Result<Vec<MissingModelFile>> {
        let (_, files) = self.files(tier, level)?;
        let inner = Arc::clone(&self.inner);
        // Dropping the future stops the hashing.
        let token = CancellationToken::new();
        let _guard = token.clone().drop_guard();
        run_blocking(move || {
            let verifier = Verifier {
                cache: &inner.cache,
                hashed: &inner.hashed,
            };
            let mut missing = Vec::new();
            for file in files {
                let ready = match &file.sha256 {
                    Some(expected) => {
                        verifier.verify(&file.target, &file.key(), expected, &token)?
                    }
                    None => false,
                };
                if !ready {
                    missing.push(MissingModelFile {
                        model_id: file.model_id,
                        role: file.role,
                        file: file.path,
                    });
                }
            }
            Ok(missing)
        })
        .await
    }
}
