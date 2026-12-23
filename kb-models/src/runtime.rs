//! ONNX Runtime and tokenizer loading shared by embedder and reranker.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use kb_core::{CancellationToken, Error, ModelRole, ResolvedModel, Result};
use ort::environment::Environment;
use ort::ep;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::{RunOptions, Session};
use ort::value::Tensor;
use tokenizers::{Encoding, Tokenizer};

/// Extension of the graph file of a model entry (F-C1).
const GRAPH_EXTENSION: &str = "onnx";
/// Name of the tokenizer file of a model entry (F-C1).
const TOKENIZER_FILE: &str = "tokenizer.json";

/// The process-wide ONNX Runtime environment, telemetry off (F-C8).
fn environment() -> Result<&'static Environment> {
    static ENV: OnceLock<std::result::Result<Environment, String>> = OnceLock::new();
    ENV.get_or_init(|| {
        ort::init()
            .with_name("kb-models")
            .with_telemetry(false)
            .build()
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(|e| Error::Model(format!("ONNX Runtime environment: {e}")))
}

/// Graph and tokenizer of a model entry, as absolute paths.
#[derive(Debug)]
pub(crate) struct ModelFiles {
    pub(crate) graph: PathBuf,
    pub(crate) tokenizer: PathBuf,
}

/// Checks role and folder of `model` and finds its graph and tokenizer (F-C1).
pub(crate) fn locate(model: &ResolvedModel, role: ModelRole) -> Result<ModelFiles> {
    let entry = &model.entry;
    if entry.role != role {
        return Err(Error::InvalidInput(format!(
            "model {} has the role {:?}, expected {role:?}",
            entry.id, entry.role
        )));
    }
    if !model.dir.is_absolute() {
        return Err(Error::InvalidInput(format!(
            "model folder of {} is not absolute",
            entry.id
        )));
    }
    let graphs: Vec<&str> = entry
        .files
        .iter()
        .map(|f| f.path.as_str())
        .filter(|p| {
            Path::new(p)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(GRAPH_EXTENSION))
        })
        .collect();
    let graph = match graphs.as_slice() {
        [one] => *one,
        [] => {
            return Err(Error::Model(format!(
                "model {}: no graph file (.{GRAPH_EXTENSION}) in the entry",
                entry.id
            )));
        }
        many => {
            return Err(Error::Model(format!(
                "model {}: more than one graph file (.{GRAPH_EXTENSION}) in the entry: {}",
                entry.id,
                many.join(", ")
            )));
        }
    };
    let tokenizer = entry
        .files
        .iter()
        .map(|f| f.path.as_str())
        .find(|p| p.rsplit('/').next() == Some(TOKENIZER_FILE))
        .ok_or_else(|| {
            Error::Model(format!(
                "model {}: no {TOKENIZER_FILE} in the entry",
                entry.id
            ))
        })?;
    let files = ModelFiles {
        graph: join(&model.dir, graph),
        tokenizer: join(&model.dir, tokenizer),
    };
    for (path, name) in [(&files.graph, graph), (&files.tokenizer, tokenizer)] {
        if !path.is_file() {
            return Err(Error::Model(format!(
                "model {}: missing model file {name}",
                entry.id
            )));
        }
    }
    Ok(files)
}

/// `dir` joined with a manifest path (`/` separated), component by component, so that
/// verbatim folders (`\\?\`) work as well.
fn join(dir: &Path, path: &str) -> PathBuf {
    let mut joined = dir.to_path_buf();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        joined.push(part);
    }
    joined
}

/// Serialises the creation of sessions in the process. ONNX Runtime 1.31 mixes up the
/// paths of external weights (`model.onnx_data`) when two sessions are created at the
/// same time, and the load fails with a garbled path; `tests/parallel_load.rs` shows it.
static SESSION_CREATION: Mutex<()> = Mutex::new(());

/// Loads the graph from its path, so that ONNX Runtime finds external weights next to
/// it. One session per model, `threads` intra-op threads, one inter-op thread (F-C7),
/// the CPU memory arena of ONNX Runtime on or off after `arena`; no profiling and no
/// optimised model is written (F-C8). Only one session is created at a time in the
/// process ([`SESSION_CREATION`]); tokenizers still load in parallel.
pub(crate) fn load_session(id: &str, graph: &Path, threads: usize, arena: bool) -> Result<Session> {
    if threads == 0 {
        return Err(Error::InvalidInput(format!(
            "model {id}: the number of threads must be at least 1"
        )));
    }
    let name = file_name(graph);
    let fail = |e: String| Error::Model(format!("model {id}: cannot load {name}: {e}"));
    let mut builder = Session::builder(environment()?)
        .map_err(|e| fail(e.to_string()))?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| fail(e.to_string()))?
        .with_intra_threads(threads)
        .map_err(|e| fail(e.to_string()))?
        .with_inter_threads(1)
        .map_err(|e| fail(e.to_string()))?
        .with_execution_providers([ep::CPU::default().with_arena_allocator(arena).build()])
        .map_err(|e| fail(e.to_string()))?;
    // A panic while the lock is held leaves no state behind that a later load could see.
    let _creation = SESSION_CREATION
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    builder
        .commit_from_file(graph)
        .map_err(|e| fail(e.to_string()))
}

/// Loads `tokenizer.json` without truncation and padding: both are done by this crate.
pub(crate) fn load_tokenizer(id: &str, path: &Path) -> Result<Tokenizer> {
    let fail =
        |e: String| Error::Model(format!("model {id}: cannot read {}: {e}", file_name(path)));
    let mut tokenizer = Tokenizer::from_file(path).map_err(|e| fail(e.to_string()))?;
    tokenizer
        .with_truncation(None)
        .map_err(|e| fail(e.to_string()))?;
    tokenizer.with_padding(None);
    Ok(tokenizer)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Checks that every name in `special` is a token of `tokenizer`.
pub(crate) fn check_special_tokens(
    id: &str,
    tokenizer: &Tokenizer,
    special: &[&str],
) -> Result<()> {
    for token in special {
        if tokenizer.token_to_id(token).is_none() {
            return Err(Error::Model(format!(
                "model {id}: {TOKENIZER_FILE} lacks the special token {token}"
            )));
        }
    }
    Ok(())
}

/// Checks that the graph has exactly the inputs `inputs` and at least the outputs
/// `outputs`.
pub(crate) fn check_io(
    id: &str,
    session: &Session,
    inputs: &[&str],
    outputs: &[&str],
) -> Result<()> {
    for name in inputs {
        if !session.inputs().iter().any(|i| i.name() == *name) {
            return Err(Error::Model(format!(
                "model {id}: the graph has no input {name}"
            )));
        }
    }
    for input in session.inputs() {
        if !inputs.contains(&input.name()) {
            return Err(Error::Model(format!(
                "model {id}: the graph has the unexpected input {}",
                input.name()
            )));
        }
    }
    for name in outputs {
        if !session.outputs().iter().any(|o| o.name() == *name) {
            return Err(Error::Model(format!(
                "model {id}: the graph has no output {name}"
            )));
        }
    }
    Ok(())
}

/// Shape of output `name` as declared by the graph; `-1` for a dynamic dimension.
pub(crate) fn output_shape(session: &Session, name: &str) -> Option<Vec<i64>> {
    session
        .outputs()
        .iter()
        .find(|o| o.name() == name)
        .and_then(|o| o.dtype().tensor_shape())
        .map(|s| s.iter().copied().collect())
}

/// Token ids and attention mask of `encodings`, padded on the right with `pad_id` to the
/// longest one.
pub(crate) struct Batch {
    pub(crate) rows: usize,
    pub(crate) len: usize,
    pub(crate) ids: Vec<i64>,
    pub(crate) mask: Vec<i64>,
}

impl Batch {
    pub(crate) fn new(encodings: &[Encoding], pad_id: i64) -> Self {
        let rows = encodings.len();
        let len = encodings.iter().map(Encoding::len).max().unwrap_or(0);
        let mut ids = vec![pad_id; rows * len];
        let mut mask = vec![0_i64; rows * len];
        for (row, encoding) in encodings.iter().enumerate() {
            for (col, &id) in encoding.get_ids().iter().enumerate() {
                ids[row * len + col] = i64::from(id);
                mask[row * len + col] = 1;
            }
        }
        Self {
            rows,
            len,
            ids,
            mask,
        }
    }

    pub(crate) fn tensor(&self, values: Vec<i64>, id: &str) -> Result<Tensor<i64>> {
        Tensor::from_array(([self.rows, self.len], values)).map_err(|e| run_error(id, &e))
    }
}

/// Options of one model run that stop the run inside ONNX Runtime as soon as `cancel`
/// fires, so a cancel does not wait for the end of a long run. A task on the tokio
/// runtime of the caller watches the token while the run lasts; without a runtime the
/// run is only stopped between runs.
pub(crate) struct RunControl {
    pub(crate) options: Arc<RunOptions>,
    cancel: Option<CancellationToken>,
    done: CancellationToken,
}

impl RunControl {
    /// `watched` is the token whose cancel stops the run inside ONNX Runtime (`None`
    /// switches that off); `cancel` decides whether a failed run counts as cancelled.
    pub(crate) fn new(
        id: &str,
        watched: Option<&CancellationToken>,
        cancel: Option<&CancellationToken>,
    ) -> Result<Self> {
        let options = Arc::new(RunOptions::new().map_err(|e| run_error(id, &e))?);
        let done = CancellationToken::new();
        if let (Some(cancel), Ok(handle)) = (watched, tokio::runtime::Handle::try_current()) {
            let (stop, finished, watched) = (cancel.clone(), done.clone(), Arc::clone(&options));
            handle.spawn(async move {
                if finished
                    .run_until_cancelled(stop.cancelled())
                    .await
                    .is_some()
                {
                    let _ = watched.terminate();
                }
            });
        }
        Ok(Self {
            options,
            cancel: cancel.cloned(),
            done,
        })
    }

    /// The error of a failed run: `Cancelled` if the token fired, else [`run_error`].
    pub(crate) fn error(&self, id: &str, error: &ort::Error) -> Error {
        if self
            .cancel
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            Error::Cancelled
        } else {
            run_error(id, error)
        }
    }
}

impl Drop for RunControl {
    fn drop(&mut self) {
        self.done.cancel();
    }
}

/// An error of ONNX Runtime during a run, as [`Error::Model`]. The message of ONNX
/// Runtime names nodes and shapes, never input text.
pub(crate) fn run_error(id: &str, error: &ort::Error) -> Error {
    Error::Model(format!("model {id}: ONNX Runtime error: {error}"))
}

/// An error of the tokenizer during a call, as [`Error::Model`].
pub(crate) fn tokenizer_error(id: &str, error: &dyn std::fmt::Display) -> Error {
    Error::Model(format!("model {id}: tokenizer error: {error}"))
}
