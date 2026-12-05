//! The embedder and its token counter.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use kb_core::{
    CancellationToken, Chunk, Embedder, Embedding, EmbeddingSpace, Error, ModelRole, ResolvedModel,
    Result, TokenCounter, async_trait,
};
use ort::session::Session;
use ort::value::Tensor;
use tokenizers::{Encoding, Tokenizer};

use crate::ModelInput;
use crate::format::{EmbeddingFormat, TITLE_PLACEHOLDER, embedding_format};
use crate::gate::{Gate, RunHold, RunKind};
use crate::runtime::{self, Batch, RunControl};
use crate::text::{self, EncodeResult};

/// Chunks per model run of [`Embedder::embed_documents`] (F-C6: batch 1 is as fast as
/// batch 4 and needs a third of the memory).
const DOCUMENT_BATCH: usize = 1;

/// The CPU memory arena of ONNX Runtime is off for the embedder: with it the session
/// keeps the memory of its longest run (1.45 instead of 0.48 GB after one input of
/// 2,048 tokens) for its whole life. Measured in the release build without a loss of
/// more than 10 % for `embed_query` and `embed_documents` (README, "Messprotokoll").
const CPU_ARENA: bool = false;

/// Texts longer than this are counted on a blocking thread (F-C9).
const COUNT_INLINE_BYTES: usize = 64 * 1024;

/// [`Embedder`] over an ONNX graph and its `tokenizer.json` (package C).
///
/// Built from a [`ResolvedModel`] with the role `embedding` and a row in the format table
/// ([`crate::format`]). Tokenizer and session are loaded once, when it is built. One
/// session serves all calls: runs take turns, one chunk per run, and a waiting
/// [`embed_query`](Embedder::embed_query) runs before waiting chunks of
/// [`embed_documents`](Embedder::embed_documents) (ADR 0165). Runs and tokenizing
/// happen on blocking threads of the tokio runtime of the caller.
#[derive(Clone)]
pub struct OnnxEmbedder {
    inner: Arc<Inner>,
}

struct Inner {
    id: String,
    format: EmbeddingFormat,
    tokenizer: Arc<Tokenizer>,
    session: Mutex<Session>,
    gate: Gate,
    space: EmbeddingSpace,
    dimension: usize,
    /// Whether a cancel also stops a running run inside ONNX Runtime (default on).
    stop_running: AtomicBool,
}

impl std::fmt::Debug for OnnxEmbedder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnnxEmbedder")
            .field("space", &self.inner.space)
            .finish_non_exhaustive()
    }
}

impl OnnxEmbedder {
    /// Loads the embedding model with `threads` intra-op threads (F-C1, F-C7).
    ///
    /// Blocks while tokenizer and session load (about 1.6 s for the real model); call it
    /// on a blocking thread from async code. Errors: `InvalidInput` for an entry with
    /// another role, a relative folder or 0 threads; `Model` for an id without a row in
    /// the format table, for missing or unusable files (with id and file name), for a
    /// graph without the inputs and outputs of the format, and for a `dimension` that is
    /// missing, 0 or larger than the output of the graph.
    pub fn new(model: &ResolvedModel, threads: usize) -> Result<Self> {
        runtime::locate(model, ModelRole::Embedding)?;
        let format = embedding_format(&model.entry.id).ok_or_else(|| {
            Error::Model(format!(
                "model {}: input format unknown (no row in the format table)",
                model.entry.id
            ))
        })?;
        Self::with_format(model, threads, format)
    }

    /// Test means: like [`OnnxEmbedder::new`], but with the format given explicitly
    /// instead of the row of the format table (F-C12). The app does not use it; it skips
    /// no other check.
    pub fn with_format(
        model: &ResolvedModel,
        threads: usize,
        format: EmbeddingFormat,
    ) -> Result<Self> {
        let files = runtime::locate(model, ModelRole::Embedding)?;
        let id = model.entry.id.clone();
        let tokenizer = runtime::load_tokenizer(&id, &files.tokenizer)?;
        runtime::check_special_tokens(&id, &tokenizer, format.special_tokens)?;
        let session = runtime::load_session(&id, &files.graph, threads, CPU_ARENA)?;
        let mut inputs = vec![format.input_ids, format.attention_mask];
        inputs.extend(format.feature_inputs.iter().map(|f| f.name));
        runtime::check_io(&id, &session, &inputs, &[format.output])?;

        let requested = model.entry.dimension.unwrap_or(0);
        let mut inner = Inner {
            id: id.clone(),
            format,
            tokenizer: Arc::new(tokenizer),
            session: Mutex::new(session),
            gate: Gate::default(),
            space: EmbeddingSpace {
                model_id: id.clone(),
                dimension: requested,
            },
            dimension: 0,
            stop_running: AtomicBool::new(true),
        };
        let available = inner.output_width()?;
        let dimension = usize::try_from(requested).unwrap_or(usize::MAX);
        if dimension == 0 || dimension > available {
            return Err(Error::Model(format!(
                "model {id}: dimension {requested} does not fit the graph output of {available} values"
            )));
        }
        inner.dimension = dimension;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// A [`TokenCounter`] that shares the tokenizer of this embedder (F-C9): it does not
    /// read `tokenizer.json` again.
    pub fn token_counter(&self) -> EmbeddingTokenCounter {
        EmbeddingTokenCounter {
            id: self.inner.id.clone(),
            tokenizer: Arc::clone(&self.inner.tokenizer),
        }
    }

    /// Only for tests and measurement. The exact graph input for `query` (prefix, cut after F-C5, token ids
    /// with special tokens). The same function builds the input of
    /// [`embed_query`](Embedder::embed_query).
    #[doc(hidden)]
    pub fn query_input(&self, query: &str) -> Result<ModelInput> {
        let (text, encoding) = self.inner.encode_query(query)?;
        Ok(ModelInput::single(text, &encoding))
    }

    /// Only for tests and measurement. The exact graph input for `chunk` (prefix with title, cut after
    /// F-C5, token ids with special tokens). The same function builds the input of
    /// [`embed_documents`](Embedder::embed_documents).
    #[doc(hidden)]
    pub fn document_input(&self, chunk: &Chunk) -> Result<ModelInput> {
        let (text, encoding) = self.inner.encode_document(chunk)?;
        Ok(ModelInput::single(text, &encoding))
    }

    /// Only for tests and measurement. While the returned guard lives, no new model run starts; a running
    /// one finishes. Used by tests to line up waiting calls.
    #[doc(hidden)]
    pub fn hold_runs(&self) -> RunHold<'_> {
        self.inner.gate.hold()
    }

    /// Only for tests and measurement. Number (counted from 0 since the embedder was built) and kind of the
    /// last (up to 1,024) model runs in the order they started.
    #[doc(hidden)]
    pub fn run_log(&self) -> Vec<(u64, RunKind)> {
        self.inner.gate.log()
    }

    /// Only for tests and measurement. The number of model runs started so far.
    #[doc(hidden)]
    pub fn runs_started(&self) -> u64 {
        self.inner.gate.started()
    }

    /// Only for tests and measurement. The number of waiting query runs and waiting document runs.
    #[doc(hidden)]
    pub fn waiting_runs(&self) -> (usize, usize) {
        self.inner.gate.waiting()
    }

    /// Only for tests and measurement. Switches off (or on again) that a cancel stops a
    /// running run inside ONNX Runtime, so a test can check the cancel check between
    /// runs on its own.
    #[doc(hidden)]
    pub fn set_stop_running_runs(&self, enabled: bool) {
        self.inner.stop_running.store(enabled, Ordering::Relaxed);
    }
}

impl Inner {
    /// Values per vector of the graph output, from the declared shape or a probe run.
    fn output_width(&mut self) -> Result<usize> {
        let declared = {
            let session = self
                .session
                .get_mut()
                .unwrap_or_else(PoisonError::into_inner);
            runtime::output_shape(session, self.format.output)
        };
        match declared.as_deref() {
            Some([_, width]) if *width > 0 => Ok(usize::try_from(*width).unwrap_or(0)),
            Some([_, _]) => {
                let (_, encoding) = self.encode_query("probe")?;
                let vector = self.run_raw(&[encoding], None)?;
                Ok(vector.first().map_or(0, Vec::len))
            }
            _ => Err(Error::Model(format!(
                "model {}: output {} is not of shape [batch, dimension]",
                self.id, self.format.output
            ))),
        }
    }

    fn encode(&self, input: &str) -> EncodeResult<Encoding> {
        text::encode(&self.tokenizer, input, true)
    }

    fn encode_query(&self, query: &str) -> Result<(String, Encoding)> {
        let prefix = self.format.query_prefix;
        let (kept, encoding) =
            text::fit_text(query, prefix.len(), 0, self.format.max_tokens, |q| {
                self.encode(&format!("{prefix}{q}"))
            })
            .map_err(|e| runtime::tokenizer_error(&self.id, &e))?;
        Ok((format!("{prefix}{kept}"), encoding))
    }

    fn encode_document(&self, chunk: &Chunk) -> Result<(String, Encoding)> {
        let fail = |e: tokenizers::Error| runtime::tokenizer_error(&self.id, &e);
        let format = &self.format;
        let path = chunk.provenance.heading_path.join(format.heading_separator);
        let mut title = if path.trim().is_empty() {
            format.empty_title.to_owned()
        } else {
            path
        };
        let prefix_with =
            |title: &str| format.document_prefix.replacen(TITLE_PLACEHOLDER, title, 1);
        let full_text = format!("{}{}", prefix_with(&title), chunk.text);
        let full = self.encode(&full_text).map_err(fail)?;
        if full.len() <= format.max_tokens {
            return Ok((full_text, full));
        }
        // Over the limit: first the title to its own limit, then the text at its end.
        title =
            text::cut_to_tokens(&self.tokenizer, &title, format.max_title_tokens).map_err(fail)?;
        let prefix = prefix_with(&title);
        let (kept, encoding) =
            text::fit_text(&chunk.text, prefix.len(), 0, format.max_tokens, |t| {
                self.encode(&format!("{prefix}{t}"))
            })
            .map_err(fail)?;
        Ok((format!("{prefix}{kept}"), encoding))
    }

    /// Runs the graph once on `encodings` and returns its raw output rows.
    fn run_raw(
        &self,
        encodings: &[Encoding],
        cancel: Option<&CancellationToken>,
    ) -> Result<Vec<Vec<f32>>> {
        let watched = cancel.filter(|_| self.stop_running.load(Ordering::Relaxed));
        let control = RunControl::new(&self.id, watched, cancel)?;
        let batch = Batch::new(encodings, self.format.pad_id);
        let mut inputs = vec![
            (
                self.format.input_ids,
                batch.tensor(batch.ids.clone(), &self.id)?.into_dyn(),
            ),
            (
                self.format.attention_mask,
                batch.tensor(batch.mask.clone(), &self.id)?.into_dyn(),
            ),
        ];
        for feature in self.format.feature_inputs {
            let empty = Tensor::<f32>::from_array(([0_usize, feature.width], Vec::<f32>::new()))
                .map_err(|e| runtime::run_error(&self.id, &e))?;
            inputs.push((feature.name, empty.into_dyn()));
        }
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let outputs = session
            .run_with_options(inputs, &*control.options)
            .map_err(|e| control.error(&self.id, &e))?;
        let (shape, data) = outputs[self.format.output]
            .try_extract_tensor::<f32>()
            .map_err(|e| runtime::run_error(&self.id, &e))?;
        let width = shape
            .get(1)
            .copied()
            .and_then(|w| usize::try_from(w).ok())
            .unwrap_or(0);
        if width == 0 || data.len() != batch.rows * width {
            return Err(Error::Model(format!(
                "model {}: unexpected shape of output {}",
                self.id, self.format.output
            )));
        }
        Ok(data.chunks(width).map(<[f32]>::to_vec).collect())
    }

    /// Runs `encodings` once when the gate grants it and turns the rows into vectors.
    fn run(
        &self,
        encodings: &[Encoding],
        kind: RunKind,
        cancel: Option<&CancellationToken>,
    ) -> Result<Vec<Embedding>> {
        let permit = self.gate.acquire(kind, cancel)?;
        let rows = self.run_raw(encodings, cancel);
        drop(permit);
        rows?.into_iter().map(|row| self.finish(row)).collect()
    }

    /// Matryoshka: the first `dimension` values, L2-normalised again.
    fn finish(&self, mut row: Vec<f32>) -> Result<Embedding> {
        row.truncate(self.dimension);
        let norm = row
            .iter()
            .map(|v| f64::from(*v) * f64::from(*v))
            .sum::<f64>()
            .sqrt();
        if !norm.is_finite() || norm == 0.0 {
            return Err(Error::Model(format!(
                "model {}: the graph returned a vector that cannot be normalised",
                self.id
            )));
        }
        for value in &mut row {
            *value = (f64::from(*value) / norm) as f32;
        }
        Ok(row)
    }

    fn embed_query(&self, query: &str) -> Result<Embedding> {
        let (_, encoding) = self.encode_query(query)?;
        let mut vectors = self.run(&[encoding], RunKind::Query, None)?;
        vectors
            .pop()
            .ok_or_else(|| Error::Model(format!("model {}: no output", self.id)))
    }

    fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: &CancellationToken,
    ) -> Result<Vec<Embedding>> {
        let mut vectors = Vec::with_capacity(chunks.len());
        for batch in chunks.chunks(DOCUMENT_BATCH) {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let encodings = batch
                .iter()
                .map(|c| self.encode_document(c).map(|(_, e)| e))
                .collect::<Result<Vec<_>>>()?;
            vectors.extend(self.run(&encodings, RunKind::Document, Some(cancel))?);
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        Ok(vectors)
    }
}

/// Runs `work` on a blocking thread of the current tokio runtime. Without a tokio
/// runtime (another executor) it runs in the calling thread instead of panicking.
pub(crate) async fn blocking<T, F>(work: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T> + Send + 'static,
{
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => handle
            .spawn_blocking(work)
            .await
            .map_err(|e| Error::Model(format!("blocking task failed: {e}")))?,
        Err(_) => work(),
    }
}

#[async_trait]
impl Embedder for OnnxEmbedder {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space.clone()
    }

    async fn embed_query(&self, query: &str) -> Result<Embedding> {
        if query.trim().is_empty() {
            return Err(Error::InvalidInput("empty query".into()));
        }
        let inner = Arc::clone(&self.inner);
        let query = query.to_owned();
        blocking(move || inner.embed_query(&query)).await
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<Embedding>> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if chunks.is_empty() {
            return Ok(Vec::new());
        }
        // Dropping the future stops the work after the running chunk.
        let stop = cancel.child_token();
        let _guard = stop.clone().drop_guard();
        let inner = Arc::clone(&self.inner);
        let chunks = chunks.to_vec();
        blocking(move || inner.embed_documents(&chunks, &stop)).await
    }
}

/// [`TokenCounter`] of the embedding model; shares the tokenizer with its
/// [`OnnxEmbedder`] (F-C9). Counts `encode(text)` without special tokens and without
/// prefix; texts over 64 KiB are counted on a blocking thread.
#[derive(Clone)]
pub struct EmbeddingTokenCounter {
    id: String,
    tokenizer: Arc<Tokenizer>,
}

impl std::fmt::Debug for EmbeddingTokenCounter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddingTokenCounter")
            .field("model", &self.id)
            .finish_non_exhaustive()
    }
}

fn count(id: &str, tokenizer: &Tokenizer, text: &str) -> Result<usize> {
    tokenizer
        .encode_fast(text, false)
        .map(|e| e.len())
        .map_err(|e| runtime::tokenizer_error(id, &e))
}

#[async_trait]
impl TokenCounter for EmbeddingTokenCounter {
    async fn count_tokens(&self, text: &str) -> Result<usize> {
        if text.is_empty() {
            return Ok(0);
        }
        if text.len() <= COUNT_INLINE_BYTES {
            return count(&self.id, &self.tokenizer, text);
        }
        let id = self.id.clone();
        let tokenizer = Arc::clone(&self.tokenizer);
        let text = text.to_owned();
        blocking(move || count(&id, &tokenizer, &text)).await
    }
}
