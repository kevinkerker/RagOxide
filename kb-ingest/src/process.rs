//! The jobs of the queue: processing one file and removing one document, in the order
//! of writes of F3, with the assignment of errors of F2.

use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use futures::FutureExt;
use kb_core::{
    CancellationToken, DocumentFormat, DocumentId, DocumentRecord, DocumentStatus, Embedding,
    Error, ErrorKind, FileStatus, IndexEntry, ProgressUnit, Result, SourceFile, StageProgress,
    StageProgressCallback, SyncMode, path_key,
};

use crate::Inner;
use crate::fs::{self, FileMeta};
use crate::pass::Halt;
use crate::queue::{JobOutcome, Stages};
use crate::util::{blocking, race, split};

/// Re-processings of a file that changed while it was read before it counts as failed
/// (F4).
const MAX_REPEATS: usize = 2;

/// Chunks per call of the embedder, so that the stage `Embedding` can report its amount
/// (ADR 0328). The embedder of `kb-models` embeds one chunk at a time anyway.
pub(crate) const EMBED_SLICE: usize = 16;

/// Shortest time between two reports of the amount embedded; the first and the last
/// are always sent (ADR 0328).
pub(crate) const EMBED_REPORT_INTERVAL: Duration = Duration::from_millis(250);

/// One file to process.
pub(crate) struct FileJob {
    pub(crate) path: PathBuf,
    pub(crate) key: String,
    /// The id of its record, or the id a new record would get.
    pub(crate) id: DocumentId,
    /// Metadata from the listing.
    pub(crate) listed: FileMeta,
    pub(crate) mode: SyncMode,
}

/// Processes one file; the body of a job. `halt` belongs to the run that made the job.
pub(crate) async fn process(
    inner: Arc<Inner>,
    job: FileJob,
    token: CancellationToken,
    stages: Stages,
    halt: Halt,
) -> JobOutcome {
    let mut work = Work {
        inner,
        format: DocumentFormat::from_path(&job.path),
        meta: job.listed,
        job,
        token,
        stages,
        record: None,
        title: None,
        touched: false,
    };
    match work.run().await {
        Ok(status) => JobOutcome::Done(status),
        // The store or the index rejected the data of this file (ADR 0260): a failure of
        // the file, the run goes on.
        Err(Error::InvalidInput(message)) => match work.rejected().await {
            Ok(()) => JobOutcome::Done(FileStatus::Failed {
                kind: ErrorKind::InvalidInput,
                message,
            }),
            Err(error) => {
                let (kind, message) = split(&error);
                halt.fail(kind, &message);
                JobOutcome::Error(kind, message)
            }
        },
        Err(Error::Cancelled) => match work.after_cancel().await {
            Ok(()) => JobOutcome::Cancelled,
            Err(error) => {
                let (kind, message) = split(&error);
                JobOutcome::Error(kind, message)
            }
        },
        Err(error) => {
            // The run stops its other files before this one cleans up and frees its
            // slot, so that no file that was only waiting starts (N5 of the third
            // review). The file in progress is left as after a cancel, if the store
            // still works.
            let (kind, message) = split(&error);
            halt.fail(kind, &message);
            let _ = work.after_cancel().await;
            JobOutcome::Error(kind, message)
        }
    }
}

/// Removes one document: record `Queued` without hash, its chunks, then the record and
/// the stored content (F3).
pub(crate) async fn remove(
    inner: Arc<Inner>,
    record: DocumentRecord,
    token: CancellationToken,
) -> JobOutcome {
    if token.is_cancelled() {
        return JobOutcome::Cancelled;
    }
    let result: Result<()> = async {
        let queued = DocumentRecord {
            content_hash: None,
            status: DocumentStatus::Queued,
            ..record.clone()
        };
        inner.store.upsert_document(&queued).await?;
        inner.index.delete_document(&record.id).await?;
        inner.store.delete_document(&record.id).await
    }
    .await;
    match result {
        Ok(()) => JobOutcome::Done(FileStatus::Removed {
            document_id: record.id,
        }),
        Err(error) => {
            let (kind, message) = split(&error);
            JobOutcome::Error(kind, message)
        }
    }
}

/// A failure of the file, with category and text, or an error of the call.
type Step<T> = Result<std::result::Result<T, (ErrorKind, String)>>;

struct Work {
    inner: Arc<Inner>,
    job: FileJob,
    format: Option<DocumentFormat>,
    /// Size and time of the current attempt.
    meta: FileMeta,
    token: CancellationToken,
    stages: Stages,
    /// The record as read at the start.
    record: Option<DocumentRecord>,
    /// Title for the record: the earlier one until the parser gives a new one.
    title: Option<String>,
    /// `true` once the file is in progress (hashing has started).
    touched: bool,
}

impl Work {
    fn path(&self) -> String {
        self.job.path.display().to_string()
    }

    fn record_with(&self, status: DocumentStatus, hash: Option<String>) -> Option<DocumentRecord> {
        Some(DocumentRecord {
            id: self.job.id.clone(),
            path: self.job.path.clone(),
            format: self.format?,
            title: self.title.clone(),
            content_hash: hash,
            size_bytes: Some(self.meta.size),
            modified_at: self.meta.modified,
            status,
        })
    }

    async fn upsert(&self, status: DocumentStatus, hash: Option<String>) -> Result<()> {
        match self.record_with(status, hash) {
            Some(record) => self.inner.store.upsert_document(&record).await,
            None => Ok(()),
        }
    }

    async fn run(&mut self) -> Result<FileStatus> {
        if self.format.is_none() {
            return Ok(FileStatus::Failed {
                kind: ErrorKind::UnsupportedFormat,
                message: format!("unsupported format: {}", self.path()),
            });
        }
        // The record as it is now (another run may have changed it).
        let found = self.inner.store.document(&self.job.id).await?;
        match found {
            Some(record) if path_key(&record.path).ok().as_deref() != Some(&self.job.key) => {
                // The id derived from the path is taken by another path (ADR 0172).
                return Ok(FileStatus::Failed {
                    kind: ErrorKind::InvalidInput,
                    message: format!(
                        "document id {} of {} is already taken by {}",
                        self.job.id,
                        self.path(),
                        record.path.display()
                    ),
                });
            }
            found => {
                self.title = found.as_ref().and_then(|r| r.title.clone());
                self.record = found;
            }
        }
        let indexed = self
            .record
            .as_ref()
            .filter(|r| matches!(r.status, DocumentStatus::Indexed { .. }))
            .cloned();
        // Shortcut: same size and time as at indexing; in a full run only for a file
        // whose content is only online (ADR 0174, 0191).
        if let Some(record) = &indexed
            && (self.job.mode != SyncMode::Full || self.meta.online_only)
            && record.size_bytes == Some(self.meta.size)
            && self.meta.modified.is_some()
            && record.modified_at == self.meta.modified
        {
            return Ok(FileStatus::Unchanged {
                document_id: record.id.clone(),
            });
        }
        if self.meta.online_only {
            return self.online_only().await;
        }

        let _permit = race(&self.token, async {
            Arc::clone(&self.inner.permits)
                .acquire_owned()
                .await
                .map_err(|_| Error::Cancelled)
        })
        .await?;

        let mut may_be_unchanged = indexed;
        for attempt in 0..=MAX_REPEATS {
            // The file counts as in progress only from here on; a job cancelled before
            // (still waiting for its slot) leaves it as it was.
            if self.token.is_cancelled() {
                return Err(Error::Cancelled);
            }
            self.touched = true;
            let path = self.job.path.clone();
            let before = blocking(&self.token, move || Ok(fs::stat(&path))).await?;
            self.meta = match before {
                Ok(meta) => meta,
                Err(error) => return self.unreadable(&error).await,
            };
            if self.meta.online_only {
                return self.online_only().await;
            }
            let path = self.job.path.clone();
            let token = self.token.clone();
            let inner = Arc::clone(&self.inner);
            let hashed = blocking(&self.token, move || {
                inner.hashing.fetch_add(1, Ordering::Relaxed);
                Ok(fs::hash(&path, &token))
            })
            .await?;
            let hash = match hashed {
                Ok(hash) => hash,
                Err(_) if self.token.is_cancelled() => return Err(Error::Cancelled),
                Err(error) => return self.unreadable(&error).await,
            };
            self.inner.hashed.fetch_add(1, Ordering::Relaxed);

            if let Some(record) = may_be_unchanged.take()
                && record.content_hash.as_deref() == Some(hash.as_str())
            {
                // Same content: the record takes the new size and time.
                let record = DocumentRecord {
                    size_bytes: Some(self.meta.size),
                    modified_at: self.meta.modified,
                    ..record
                };
                self.inner.store.upsert_document(&record).await?;
                return Ok(FileStatus::Unchanged {
                    document_id: record.id,
                });
            }

            match self.ingest(&hash).await? {
                Err((kind, message)) => return self.fail(kind, message).await,
                Ok((title, chunks)) => {
                    // F4: the file must not have changed while it was read.
                    let path = self.job.path.clone();
                    let after = blocking(&self.token, move || Ok(fs::stat(&path))).await?;
                    let same = after.as_ref().is_ok_and(|after| {
                        after.size == self.meta.size && after.modified == self.meta.modified
                    });
                    if !same {
                        if attempt < MAX_REPEATS {
                            continue;
                        }
                        let message =
                            format!("file kept changing while it was read: {}", self.path());
                        return self.fail(ErrorKind::Io, message).await;
                    }
                    self.title = title;
                    self.upsert(DocumentStatus::Indexed { chunks }, Some(hash))
                        .await?;
                    return Ok(FileStatus::Indexed {
                        document_id: self.job.id.clone(),
                        chunks,
                    });
                }
            }
        }
        // Not reached: the last attempt returns.
        Err(Error::Cancelled)
    }

    /// Parses, chunks, embeds and indexes the file with content hash `hash`. Returns
    /// title and chunk count, or the failure of the file.
    async fn ingest(&mut self, hash: &str) -> Step<(Option<String>, u32)> {
        let source = SourceFile::new(self.job.id.clone(), &self.job.path, hash)?;
        // Before index and content are touched, the record no longer vouches for an
        // indexed version (F3).
        self.upsert(DocumentStatus::Queued, None).await?;

        self.stages.emit(&FileStatus::Parsing { progress: None });
        let parser = Arc::clone(&self.inner.parser);
        // The parser's pages go out as they come (ADR 0328).
        let pages: StageProgressCallback = {
            let stages = self.stages.clone();
            Arc::new(move |amount| {
                stages.emit(&FileStatus::Parsing {
                    progress: Some(amount),
                });
            })
        };
        let document = match self
            .component(
                "parser",
                ErrorKind::Parse,
                parser.parse_with_progress(&source, self.token.clone(), pages),
            )
            .await?
        {
            Ok(document) => document,
            Err(failure) => return Ok(Err(failure)),
        };
        self.stages.emit(&FileStatus::Chunking { progress: None });
        let chunker = Arc::clone(&self.inner.chunker);
        let chunks = match self
            .component("chunker", ErrorKind::Chunk, chunker.chunk(&document))
            .await?
        {
            Ok(chunks) => chunks,
            Err(failure) => return Ok(Err(failure)),
        };
        let embeddings = match self.embed(&chunks).await? {
            Ok(embeddings) => embeddings,
            Err(failure) => return Ok(Err(failure)),
        };
        if embeddings.len() != chunks.len() {
            return Ok(Err((
                ErrorKind::Model,
                format!(
                    "embedder returned {} vectors for {} chunks of {}",
                    embeddings.len(),
                    chunks.len(),
                    self.path()
                ),
            )));
        }
        let Ok(count) = u32::try_from(chunks.len()) else {
            return Ok(Err((
                ErrorKind::Chunk,
                format!("too many chunks in {}", self.path()),
            )));
        };
        if self.token.is_cancelled() {
            return Err(Error::Cancelled);
        }
        self.stages.emit(&FileStatus::Indexing { progress: None });
        let entries: Vec<IndexEntry> = chunks
            .into_iter()
            .zip(embeddings)
            .map(|(chunk, embedding)| IndexEntry { chunk, embedding })
            .collect();
        self.inner.index.delete_document(&self.job.id).await?;
        match self.inner.index.add(&entries).await {
            Ok(()) => {}
            Err(Error::InvalidInput(message)) => {
                return Ok(Err((ErrorKind::InvalidInput, message)));
            }
            Err(error) => return Err(error),
        }
        match self.inner.store.save_content(&document).await {
            Ok(()) => {}
            Err(Error::InvalidInput(message)) => {
                return Ok(Err((ErrorKind::InvalidInput, message)));
            }
            Err(error) => return Err(error),
        }
        Ok(Ok((document.title, count)))
    }

    /// Embeds `chunks` in slices of [`EMBED_SLICE`] and reports the amount after a slice,
    /// at most every [`EMBED_REPORT_INTERVAL`] and always after the last (ADR 0328). The
    /// stage starts with 0 of all chunks, or without an amount for a document without
    /// chunks.
    async fn embed(&self, chunks: &[kb_core::Chunk]) -> Step<Vec<Embedding>> {
        let total = u32::try_from(chunks.len()).unwrap_or(u32::MAX);
        let amount = |done: usize| {
            StageProgress::new(
                u32::try_from(done).unwrap_or(u32::MAX),
                total,
                ProgressUnit::Chunks,
            )
        };
        self.stages.emit(&FileStatus::Embedding {
            progress: amount(0),
        });
        let embedder = Arc::clone(&self.inner.embedder);
        let mut embeddings = Vec::with_capacity(chunks.len());
        let mut reported = Instant::now();
        for slice in chunks.chunks(EMBED_SLICE) {
            match self
                .component(
                    "embedder",
                    ErrorKind::Model,
                    embedder.embed_documents(slice, self.token.clone()),
                )
                .await?
            {
                Ok(part) => embeddings.extend(part),
                Err(failure) => return Ok(Err(failure)),
            }
            let done = embeddings.len().min(chunks.len());
            if done == chunks.len() || reported.elapsed() >= EMBED_REPORT_INTERVAL {
                reported = Instant::now();
                self.stages.emit(&FileStatus::Embedding {
                    progress: amount(done),
                });
            }
        }
        Ok(Ok(embeddings))
    }

    /// Runs one component call against the cancel token, catching a panic (F11, F12).
    async fn component<T>(
        &self,
        name: &str,
        kind: ErrorKind,
        call: impl std::future::Future<Output = Result<T>>,
    ) -> Step<T> {
        let caught = race(&self.token, AssertUnwindSafe(call).catch_unwind().map(Ok)).await?;
        match caught {
            Err(_panic) => Ok(Err((
                kind,
                format!("{name} panicked while processing {}", self.path()),
            ))),
            Ok(Ok(value)) => Ok(Ok(value)),
            Ok(Err(Error::Cancelled)) => Err(Error::Cancelled),
            Ok(Err(error)) => Ok(Err((error.kind(), error.to_string()))),
        }
    }

    async fn online_only(&mut self) -> Result<FileStatus> {
        let message = format!("file content is only available online: {}", self.path());
        self.fail(ErrorKind::Io, message).await
    }

    /// The file could not be opened or read (F5, H23).
    async fn unreadable(&mut self, error: &std::io::Error) -> Result<FileStatus> {
        if fs::is_not_found(error) {
            let message = format!("file vanished before it was read: {}", self.path());
            self.fail(ErrorKind::NotFound, message).await
        } else {
            let message = format!("cannot read {}: {error}", self.path());
            self.fail(ErrorKind::Io, message).await
        }
    }

    /// State after a failure: record `Queued`, chunks and content removed, record
    /// `Failed` without hash, with size and time of the attempt (F3).
    async fn fail(&mut self, kind: ErrorKind, message: String) -> Result<FileStatus> {
        self.upsert(DocumentStatus::Queued, None).await?;
        self.inner.index.delete_document(&self.job.id).await?;
        self.inner.store.delete_document(&self.job.id).await?;
        self.upsert(
            DocumentStatus::Failed {
                kind,
                message: message.clone(),
            },
            None,
        )
        .await?;
        Ok(FileStatus::Failed { kind, message })
    }

    /// The store or the index rejected the data of this file with `InvalidInput`
    /// (ADR 0260). If its own record vouches for no indexed version, chunks, content and
    /// record are removed, in this order, so that the file has no record of its own,
    /// like a file whose id is taken (H14): a record `Queued` (written by this job
    /// before index and content were touched) or `Failed` (without chunks and content,
    /// ADR 0297). A record `Indexed` stays with its chunks and content (ADR 0295):
    /// removing it without the step `Queued` would break F3 at a cut.
    async fn rejected(&self) -> Result<()> {
        let record = self.inner.store.document(&self.job.id).await?;
        let removable = record.is_some_and(|r| {
            matches!(
                r.status,
                DocumentStatus::Queued | DocumentStatus::Failed { .. }
            ) && path_key(&r.path).ok().as_deref() == Some(&self.job.key)
        });
        if !removable {
            return Ok(());
        }
        self.inner.index.delete_document(&self.job.id).await?;
        self.inner.store.delete_document(&self.job.id).await
    }

    /// State after a cancel: no chunks, no content, record `Queued` without hash. Only
    /// for a file that was in progress. As everywhere (F3), the record stops vouching for
    /// an indexed version before index and content are touched; if that write fails,
    /// both stay as they are.
    async fn after_cancel(&self) -> Result<()> {
        if !self.touched {
            return Ok(());
        }
        self.upsert(DocumentStatus::Queued, None).await?;
        self.inner.index.delete_document(&self.job.id).await?;
        self.inner.store.delete_document(&self.job.id).await?;
        self.upsert(DocumentStatus::Queued, None).await
    }
}
