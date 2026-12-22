//! Placeholder for answering until package I is merged (F-O1, stage 1 of ADR 0238).
//!
//! [`PendingAnswerer`] takes the same components as `kb_rag::RagAnswerer::new` and keeps
//! them, so that the wiring is complete and replacing it with the answerer of package I
//! is one line in `wiring.rs`. It never answers: `search`, `ask` and `ask_again` end with
//! `Error::Config` and [`NOT_WIRED`] before a stream exists. A build with this
//! placeholder is never a build to ship.

use std::sync::Arc;

use kb_core::{
    AnswerLevel, AnswerStream, Answerer, CancellationToken, ChatTurn, Embedder, Error, Generator,
    Index, PipelineConfig, Reranker, Result, SearchHit, SearchRequest, UiLanguage, async_trait,
};

/// Message of every call of the placeholder (F-O1).
pub const NOT_WIRED: &str = "answering is not wired yet";

/// The answerer of stage 1: holds the components, answers nothing.
pub struct PendingAnswerer {
    _embedder: Arc<dyn Embedder>,
    _index: Arc<dyn Index>,
    _reranker: Option<Arc<dyn Reranker>>,
    _generator: Arc<dyn Generator>,
    _config: PipelineConfig,
}

impl PendingAnswerer {
    /// Placeholder over the components of the answerer; checks `config` like the
    /// answerer of package I.
    pub fn new(
        embedder: Arc<dyn Embedder>,
        index: Arc<dyn Index>,
        reranker: Option<Arc<dyn Reranker>>,
        generator: Arc<dyn Generator>,
        config: PipelineConfig,
    ) -> Result<Self> {
        config.validate()?;
        Ok(Self {
            _embedder: embedder,
            _index: index,
            _reranker: reranker,
            _generator: generator,
            _config: config,
        })
    }
}

#[async_trait]
impl Answerer for PendingAnswerer {
    async fn search(
        &self,
        _request: &SearchRequest,
        _cancel: CancellationToken,
    ) -> Result<Vec<SearchHit>> {
        Err(Error::Config(NOT_WIRED.into()))
    }

    async fn ask(
        &self,
        _question: &str,
        _history: &[ChatTurn],
        _level: AnswerLevel,
        _language: UiLanguage,
        _cancel: CancellationToken,
    ) -> Result<AnswerStream> {
        Err(Error::Config(NOT_WIRED.into()))
    }
}
