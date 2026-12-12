//! The format table: how each model expects its input (ADR 0163, F-C12).
//!
//! This module is the only place in the crate that names model ids, and it names them
//! only together with their input format. File names, revisions, checksums and sources
//! stay in `models.toml`. A new model needs one row here (and a measurement); the rest
//! of the crate reads only the characteristics below and has no branch per id. An id
//! without a row is [`Error::Model`](kb_core::Error::Model) when the embedder or reranker
//! is built.

/// Placeholder for the title inside [`EmbeddingFormat::document_prefix`].
pub const TITLE_PLACEHOLDER: &str = "{title}";

/// A required float input of the embedding graph that text-only use fills with an empty
/// tensor of shape `[0, width]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeatureInput {
    /// Name of the graph input.
    pub name: &'static str,
    /// Second dimension of the empty tensor.
    pub width: usize,
}

/// Input format of an embedding model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbeddingFormat {
    /// Put in front of a query.
    pub query_prefix: &'static str,
    /// Put in front of a chunk text; contains [`TITLE_PLACEHOLDER`] where the title goes.
    pub document_prefix: &'static str,
    /// Title used when the heading path is empty.
    pub empty_title: &'static str,
    /// Joins the parts of the heading path into the title.
    pub heading_separator: &'static str,
    /// Name of the token id input (int64 `[batch, seq]`).
    pub input_ids: &'static str,
    /// Name of the attention mask input (int64 `[batch, seq]`).
    pub attention_mask: &'static str,
    /// Further required inputs, filled with empty tensors.
    pub feature_inputs: &'static [FeatureInput],
    /// Name of the output with the pooled, L2-normalised vector (float `[batch, dim]`).
    pub output: &'static str,
    /// Token id used for padding on the right.
    pub pad_id: i64,
    /// Special tokens the tokenizer adds around the input; they must exist in it.
    pub special_tokens: &'static [&'static str],
    /// Most tokens of one input, including prefix, title and special tokens (F-C5).
    pub max_tokens: usize,
    /// Most tokens of the title once the input is too long (F-C5).
    pub max_title_tokens: usize,
}

/// Shape of the reranker output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RerankerOutput {
    /// `[batch, 1]`: one logit per pair in a column.
    BatchByOne,
    /// `[batch]`: one logit per pair.
    Batch,
}

/// Turns the logit of the reranker into the score in `[0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    /// `1 / (1 + e^-x)`.
    Sigmoid,
}

/// Input format of a cross-encoder reranker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RerankerFormat {
    /// Name of the token id input (int64 `[batch, seq]`).
    pub input_ids: &'static str,
    /// Name of the attention mask input (int64 `[batch, seq]`).
    pub attention_mask: &'static str,
    /// Name of the token type input if the graph has one; it is filled with zeros.
    pub token_type_ids: Option<&'static str>,
    /// Name of the logit output.
    pub output: &'static str,
    /// Shape of the logit output.
    pub output_shape: RerankerOutput,
    /// Turns the logit into the score.
    pub activation: Activation,
    /// Token id used for padding on the right.
    pub pad_id: i64,
    /// Special tokens the tokenizer adds around the pair; they must exist in it.
    pub special_tokens: &'static [&'static str],
    /// Joins the parts of the heading path into the heading.
    pub heading_separator: &'static str,
    /// Stands between heading and text in the second sequence of the pair.
    pub heading_text_separator: &'static str,
    /// Most tokens of one pair, including special tokens (F-C4).
    pub max_tokens: usize,
    /// Most tokens of the query, cut at its end before the pair is built (F-C4).
    pub max_query_tokens: usize,
    /// Most tokens of the heading including the separator to the text, cut at the end of
    /// the heading before the pair is built (F-C4).
    pub max_heading_tokens: usize,
}

const GEMMA_FEATURES: &[FeatureInput] = &[
    FeatureInput {
        name: "image_features",
        width: 512,
    },
    FeatureInput {
        name: "video_features",
        width: 512,
    },
    FeatureInput {
        name: "audio_features",
        width: 512,
    },
];

/// The format of an embedding model by its `id` in `models.toml`, `None` for an id
/// without a row.
pub fn embedding_format(model_id: &str) -> Option<EmbeddingFormat> {
    match model_id {
        // Measured in docs/analyse/embedding-test.md ("Präfixe", row 2).
        "embeddinggemma-2" => Some(EmbeddingFormat {
            query_prefix: "task: search result | query: ",
            document_prefix: "title: {title} | text: ",
            empty_title: "none",
            heading_separator: " / ",
            input_ids: "input_ids",
            attention_mask: "attention_mask",
            feature_inputs: GEMMA_FEATURES,
            output: "sentence_embedding",
            pad_id: 0,
            special_tokens: &["<bos>", "<eos>"],
            max_tokens: 2048,
            max_title_tokens: 128,
        }),
        _ => None,
    }
}

/// The format of a reranker by its `id` in `models.toml`, `None` for an id without a
/// row.
pub fn reranker_format(model_id: &str) -> Option<RerankerFormat> {
    // Both are XLM-RoBERTa cross-encoders: pair `<s> A </s></s> B </s>`, pad id 1.
    let xlm_roberta = RerankerFormat {
        input_ids: "input_ids",
        attention_mask: "attention_mask",
        token_type_ids: None,
        output: "logits",
        output_shape: RerankerOutput::BatchByOne,
        activation: Activation::Sigmoid,
        pad_id: 1,
        special_tokens: &["<s>", "</s>"],
        heading_separator: " / ",
        heading_text_separator: "\n",
        max_tokens: 512,
        max_query_tokens: 128,
        max_heading_tokens: 64,
    };
    match model_id {
        // Measured in docs/analyse/embedding-test.md ("bge-reranker-v2-m3").
        "bge-reranker-v2-m3" => Some(xlm_roberta),
        // ADR 0183: type ids are all zero (type_vocab_size 1).
        "gte-multilingual-reranker-base" => Some(RerankerFormat {
            token_type_ids: Some("token_type_ids"),
            ..xlm_roberta
        }),
        _ => None,
    }
}
