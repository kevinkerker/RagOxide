//! Embedding and reranking on the CPU via ONNX Runtime (package C, implements
//! `kb_core::Embedder`, `kb_core::Reranker` and a `kb_core::TokenCounter` for the embedding
//! model).
//!
//! - [`OnnxEmbedder`] embeds queries and chunks with the input format of its model and
//!   cuts vectors to the dimension of its entry (Matryoshka). Its
//!   [`token_counter`](OnnxEmbedder::token_counter) counts tokens with the same tokenizer.
//! - [`OnnxReranker`] scores chunks for a query, one chunk per run.
//! - [`format`](mod@format) holds the input format of every supported model, one row per id
//!   (ADR 0163).
//!
//! Both are built from a [`kb_core::ResolvedModel`] and a number of threads. The graph is
//! the one file of the entry with the extension `.onnx`, the tokenizer the file named
//! `tokenizer.json`; external weights are found by ONNX Runtime next to the graph. Model
//! runs and long token counts happen on blocking threads of the tokio runtime of the
//! caller, never on the async executor. ONNX Runtime runs without telemetry, writes no
//! files and opens no connection.

pub mod format;

mod embedder;
mod gate;
mod reranker;
mod runtime;
mod text;

pub use embedder::{EmbeddingTokenCounter, OnnxEmbedder};
pub use gate::{RunHold, RunKind};
pub use reranker::OnnxReranker;

use tokenizers::Encoding;

/// Only for tests and measurement. The input of one model run as the graph receives
/// it, from `OnnxEmbedder::query_input`, `OnnxEmbedder::document_input` and
/// `OnnxReranker::pair_input`.
#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInput {
    /// The text given to the tokenizer: prefix and text for the embedder, the (cut)
    /// query for the reranker.
    pub first: String,
    /// Reranker only: the second sequence of the pair, heading and (cut) text.
    pub second: Option<String>,
    /// Token ids including special tokens, without padding.
    pub input_ids: Vec<i64>,
    /// Attention mask, all ones.
    pub attention_mask: Vec<i64>,
    /// Token type ids if the graph has that input (all zero).
    pub token_type_ids: Option<Vec<i64>>,
}

impl ModelInput {
    fn single(first: String, encoding: &Encoding) -> Self {
        Self {
            first,
            second: None,
            input_ids: encoding.get_ids().iter().map(|&id| i64::from(id)).collect(),
            attention_mask: vec![1; encoding.len()],
            token_type_ids: None,
        }
    }
}
