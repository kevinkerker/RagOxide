//! The cross-encoder reranker.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use kb_core::{
    CancellationToken, Chunk, Error, ModelRole, Reranker, ResolvedModel, Result, async_trait,
};
use ort::session::Session;
use tokenizers::{Encoding, Tokenizer};

use crate::ModelInput;
use crate::embedder::blocking;
use crate::format::{Activation, RerankerFormat, RerankerOutput, reranker_format};
use crate::gate::{Gate, RunHold, RunKind};
use crate::runtime::{self, Batch, RunControl};
use crate::text::{self, EncodeResult};

/// Pairs per model run. Must stay 1: with a dynamically quantised file the score of a
/// pair otherwise depends on the other pairs of the run (F-C4, contract of [`Reranker`]).
const PAIR_BATCH: usize = 1;

/// The CPU memory arena of ONNX Runtime stays on for the reranker: without it `rerank`
/// with 20 chunks was 16 to 44 % slower in the release build, and the arena adds only
/// 0.14 GB after load (README, "Messprotokoll").
const CPU_ARENA: bool = true;

/// [`Reranker`] over an ONNX cross-encoder and its `tokenizer.json` (package C).
///
/// Built from a [`ResolvedModel`] with the role `reranker` and a row in the format table
/// ([`crate::format`]); every reranker of the table runs through the same code. Tokenizer
/// and session are loaded once, when it is built. Each chunk is scored in a run of its
/// own, on a blocking thread of the tokio runtime of the caller.
#[derive(Clone)]
pub struct OnnxReranker {
    inner: Arc<Inner>,
}

struct Inner {
    id: String,
    format: RerankerFormat,
    tokenizer: Tokenizer,
    session: Mutex<Session>,
    gate: Gate,
    /// Whether a cancel also stops a running run inside ONNX Runtime (default on).
    stop_running: AtomicBool,
    /// Tokens of the separator between heading and text, counted in the heading budget.
    separator_tokens: usize,
}

impl std::fmt::Debug for OnnxReranker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OnnxReranker")
            .field("model", &self.inner.id)
            .finish_non_exhaustive()
    }
}

impl OnnxReranker {
    /// Loads the reranker with `threads` intra-op threads (F-C1, F-C7).
    ///
    /// Blocks while tokenizer and session load; call it on a blocking thread from async
    /// code. Errors: `InvalidInput` for an entry with another role, a relative folder or
    /// 0 threads; `Model` for an id without a row in the format table, for missing or
    /// unusable files (with id and file name) and for a graph whose inputs or output do
    /// not match the format.
    pub fn new(model: &ResolvedModel, threads: usize) -> Result<Self> {
        runtime::locate(model, ModelRole::Reranker)?;
        let format = reranker_format(&model.entry.id).ok_or_else(|| {
            Error::Model(format!(
                "model {}: input format unknown (no row in the format table)",
                model.entry.id
            ))
        })?;
        Self::with_format(model, threads, format)
    }

    /// Test means: like [`OnnxReranker::new`], but with the format given explicitly
    /// instead of the row of the format table (F-C12). The app does not use it; it skips
    /// no other check.
    pub fn with_format(
        model: &ResolvedModel,
        threads: usize,
        format: RerankerFormat,
    ) -> Result<Self> {
        let files = runtime::locate(model, ModelRole::Reranker)?;
        let id = model.entry.id.clone();
        let tokenizer = runtime::load_tokenizer(&id, &files.tokenizer)?;
        runtime::check_special_tokens(&id, &tokenizer, format.special_tokens)?;
        let session = runtime::load_session(&id, &files.graph, threads, CPU_ARENA)?;
        let mut inputs = vec![format.input_ids, format.attention_mask];
        inputs.extend(format.token_type_ids);
        runtime::check_io(&id, &session, &inputs, &[format.output])?;
        let shape = runtime::output_shape(&session, format.output).unwrap_or_default();
        let fits = match (format.output_shape, shape.as_slice()) {
            (RerankerOutput::BatchByOne, [_, last]) => *last == 1 || *last < 0,
            (RerankerOutput::Batch, [_]) => true,
            _ => false,
        };
        if !fits {
            return Err(Error::Model(format!(
                "model {id}: output {} has the shape {shape:?}, expected {:?}",
                format.output, format.output_shape
            )));
        }
        let fail = |e: tokenizers::Error| runtime::tokenizer_error(&id, &e);
        let separator_tokens = text::encode(&tokenizer, format.heading_text_separator, false)
            .map_err(fail)?
            .len();
        let specials = text::encode(&tokenizer, ("x", "x"), true)
            .map_err(fail)?
            .len()
            .saturating_sub(2 * text::encode(&tokenizer, "x", false).map_err(fail)?.len());
        if specials + format.max_query_tokens + format.max_heading_tokens >= format.max_tokens
            || separator_tokens >= format.max_heading_tokens
        {
            return Err(Error::Model(format!(
                "model {id}: the limits of the format leave no tokens for the text"
            )));
        }
        Ok(Self {
            inner: Arc::new(Inner {
                id,
                format,
                tokenizer,
                session: Mutex::new(session),
                gate: Gate::default(),
                stop_running: AtomicBool::new(true),
                separator_tokens,
            }),
        })
    }

    /// Only for tests and measurement. The exact graph input for `query` and `chunk` (query cut after F-C4,
    /// heading before the text, text cut at its end, token ids with special tokens). The
    /// same functions build the input of [`rerank`](Reranker::rerank).
    #[doc(hidden)]
    pub fn pair_input(&self, query: &str, chunk: &Chunk) -> Result<ModelInput> {
        let query = self.inner.cut_query(query)?;
        let (second, encoding) = self.inner.encode_pair(&query, chunk)?;
        let mut input = ModelInput::single(query, &encoding);
        input.second = Some(second);
        if self.inner.format.token_type_ids.is_some() {
            input.token_type_ids = Some(vec![0; encoding.len()]);
        }
        Ok(input)
    }

    /// Only for tests and measurement. While the returned guard lives, no new model run starts; a running
    /// one finishes. Used by tests to cancel in the middle of a call.
    #[doc(hidden)]
    pub fn hold_runs(&self) -> RunHold<'_> {
        self.inner.gate.hold()
    }

    /// Only for tests and measurement. The number of model runs (one per chunk) started so far.
    #[doc(hidden)]
    pub fn runs_started(&self) -> u64 {
        self.inner.gate.started()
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
    fn fail(&self) -> impl Fn(tokenizers::Error) -> Error + '_ {
        |e| runtime::tokenizer_error(&self.id, &e)
    }

    /// The query, cut at its end to its limit (F-C4).
    fn cut_query(&self, query: &str) -> Result<String> {
        text::cut_to_tokens(&self.tokenizer, query, self.format.max_query_tokens)
            .map_err(self.fail())
    }

    /// The second sequence `{heading}{separator}{text}` (or only the text) and the
    /// encoding of the pair, the heading cut to its limit and the text cut at its end
    /// until the pair fits (F-C4).
    fn encode_pair(&self, query: &str, chunk: &Chunk) -> Result<(String, Encoding)> {
        let format = &self.format;
        let path = chunk.provenance.heading_path.join(format.heading_separator);
        let head = if path.trim().is_empty() {
            String::new()
        } else {
            let heading = text::cut_to_tokens(
                &self.tokenizer,
                &path,
                format.max_heading_tokens - self.separator_tokens,
            )
            .map_err(self.fail())?;
            format!("{heading}{}", format.heading_text_separator)
        };
        let build = |text: &str| -> EncodeResult<Encoding> {
            text::encode(&self.tokenizer, (query, format!("{head}{text}")), true)
        };
        let (kept, encoding) = text::fit_text(&chunk.text, head.len(), 1, format.max_tokens, build)
            .map_err(self.fail())?;
        Ok((format!("{head}{kept}"), encoding))
    }

    fn run(&self, encodings: &[Encoding], cancel: &CancellationToken) -> Result<Vec<f32>> {
        let watched = Some(cancel).filter(|_| self.stop_running.load(Ordering::Relaxed));
        let control = RunControl::new(&self.id, watched, Some(cancel))?;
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
        if let Some(name) = self.format.token_type_ids {
            inputs.push((
                name,
                batch.tensor(vec![0; batch.ids.len()], &self.id)?.into_dyn(),
            ));
        }
        let mut session = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let outputs = session
            .run_with_options(inputs, &*control.options)
            .map_err(|e| control.error(&self.id, &e))?;
        let (_, logits) = outputs[self.format.output]
            .try_extract_tensor::<f32>()
            .map_err(|e| runtime::run_error(&self.id, &e))?;
        if logits.len() != batch.rows {
            return Err(Error::Model(format!(
                "model {}: output {} has {} values for {} pairs",
                self.id,
                self.format.output,
                logits.len(),
                batch.rows
            )));
        }
        logits.iter().map(|&logit| self.score(logit)).collect()
    }

    fn score(&self, logit: f32) -> Result<f32> {
        let score = match self.format.activation {
            Activation::Sigmoid => 1.0 / (1.0 + (-logit).exp()),
        };
        if score.is_finite() && (0.0..=1.0).contains(&score) {
            Ok(score)
        } else {
            Err(Error::Model(format!(
                "model {}: the graph returned a logit that is not a number",
                self.id
            )))
        }
    }

    fn rerank(
        &self,
        query: &str,
        chunks: &[Chunk],
        cancel: &CancellationToken,
    ) -> Result<Vec<f32>> {
        let query = self.cut_query(query)?;
        let mut scores = Vec::with_capacity(chunks.len());
        for batch in chunks.chunks(PAIR_BATCH) {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let encodings = batch
                .iter()
                .map(|c| self.encode_pair(&query, c).map(|(_, e)| e))
                .collect::<Result<Vec<_>>>()?;
            let permit = self.gate.acquire(RunKind::Document, Some(cancel))?;
            let batch_scores = self.run(&encodings, cancel);
            drop(permit);
            scores.extend(batch_scores?);
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        Ok(scores)
    }
}

#[async_trait]
impl Reranker for OnnxReranker {
    async fn rerank(
        &self,
        query: &str,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> Result<Vec<f32>> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if query.trim().is_empty() {
            return Err(Error::InvalidInput("empty query".into()));
        }
        if chunks.is_empty() {
            return Ok(Vec::new());
        }
        // Dropping the future stops the work after the running chunk.
        let stop = cancel.child_token();
        let _guard = stop.clone().drop_guard();
        let inner = Arc::clone(&self.inner);
        let query = query.to_owned();
        let chunks = chunks.to_vec();
        blocking(move || inner.rerank(&query, &chunks, &stop)).await
    }
}
