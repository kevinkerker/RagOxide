//! The MCP server over stdio on the mock knowledge base of `kb-core` with its test data
//! (F-J13, ADR 0213): for the end-to-end tests and, in Phase 2, for the MCP Inspector.
//! Never part of a shipped build.
//!
//! Two environment variables serve tests only: [`DELAY_VARIABLE`] (milliseconds) delays
//! every item of the answer model, so that a test can cancel a running `ask`, and
//! [`PANIC_VARIABLE`] names a search text whose query embedding panics, so that a test
//! can check that a panic leaves stdout intact.

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use kb_core::mock::{
    MockAnswerer, MockChunker, MockEmbedder, MockFiles, MockGenerator, MockIndex, MockIngestor,
    MockParser, MockReranker, MockStore, MockTokenCounter,
};
use kb_core::{
    AnswerLevel, CancellationToken, Chunk, Embedder, Embedding, EmbeddingSpace, GenerationRequest,
    GenerationStream, Generator, Index, KnowledgeBase, PipelineConfig, Store, SyncMode,
    TokenCounter, async_trait,
};
use kb_mcp::McpServer;

/// Delay in milliseconds before every item of the answer model (tests only).
const DELAY_VARIABLE: &str = "RAGOXIDE_MCP_EXAMPLE_DELAY_MS";

/// Search text whose query embedding panics (tests only).
const PANIC_VARIABLE: &str = "RAGOXIDE_MCP_EXAMPLE_PANIC";

/// Reply of the mock answer model, citing the first two sources.
const REPLY: &str = "Jedes Gerät wird mindestens einmal jährlich geprüft [1]. Nach einem \
    Mangel folgt die erneute Prüfung innerhalb von vier Wochen [2].";

/// [`Generator`] that waits before every item of the inner one.
struct Delayed {
    inner: Arc<dyn Generator>,
    delay: Duration,
}

#[async_trait]
impl Generator for Delayed {
    fn check_level(&self, level: AnswerLevel) -> kb_core::Result<()> {
        self.inner.check_level(level)
    }

    async fn count_tokens(&self, level: AnswerLevel, text: &str) -> kb_core::Result<usize> {
        self.inner.count_tokens(level, text).await
    }

    async fn generate(
        &self,
        request: GenerationRequest,
        cancel: CancellationToken,
    ) -> kb_core::Result<GenerationStream> {
        let delay = self.delay;
        let inner = self.inner.generate(request, cancel).await?;
        Ok(inner
            .then(move |item| async move {
                tokio::time::sleep(delay).await;
                item
            })
            .boxed())
    }
}

/// [`Embedder`] that panics for one query text and otherwise embeds like the inner one.
struct Panicking {
    inner: Arc<dyn Embedder>,
    text: String,
}

#[async_trait]
impl Embedder for Panicking {
    fn space(&self) -> EmbeddingSpace {
        self.inner.space()
    }

    async fn embed_query(&self, query: &str) -> kb_core::Result<Embedding> {
        assert!(query != self.text, "query embedding failed on purpose");
        self.inner.embed_query(query).await
    }

    async fn embed_documents(
        &self,
        chunks: &[Chunk],
        cancel: CancellationToken,
    ) -> kb_core::Result<Vec<Embedding>> {
        self.inner.embed_documents(chunks, cancel).await
    }
}

async fn knowledge_base() -> kb_core::Result<KnowledgeBase> {
    let pipeline = PipelineConfig::default();
    let files = Arc::new(MockFiles::fixtures());
    let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
    let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
    let index: Arc<dyn Index> = Arc::new(MockIndex::new(embedder.space(), pipeline.vector_weight));
    let store: Arc<dyn Store> = Arc::new(MockStore::new());
    let ingestor = Arc::new(MockIngestor::new(
        Arc::new(MockParser::new()),
        Arc::new(MockChunker::new(tokens, pipeline.chunk_max_tokens as usize)),
        Arc::clone(&embedder),
        Arc::clone(&index),
        Arc::clone(&store),
        files,
    ));
    let mut generator: Arc<dyn Generator> = Arc::new(MockGenerator::new(REPLY));
    let delay = std::env::var(DELAY_VARIABLE)
        .ok()
        .and_then(|ms| ms.parse::<u64>().ok())
        .unwrap_or(0);
    if delay > 0 {
        generator = Arc::new(Delayed {
            inner: generator,
            delay: Duration::from_millis(delay),
        });
    }
    let query_embedder: Arc<dyn Embedder> = match std::env::var(PANIC_VARIABLE) {
        Ok(text) if !text.is_empty() => Arc::new(Panicking {
            inner: Arc::clone(&embedder),
            text,
        }),
        _ => Arc::clone(&embedder),
    };
    let answerer = Arc::new(MockAnswerer::new(
        query_embedder,
        index,
        Some(Arc::new(MockReranker)),
        generator,
        pipeline,
    ));
    let kb = KnowledgeBase::new(ingestor, answerer, store);
    kb.add_folder(Path::new(MockFiles::FIXTURE_FOLDER)).await?;
    kb.sync(
        Arc::new(|_| {}),
        Arc::new(|_| {}),
        SyncMode::Normal,
        CancellationToken::new(),
    )
    .await?;
    Ok(kb)
}

fn main() -> ExitCode {
    // stdout belongs to the protocol: a panic reports only its place, on stderr.
    std::panic::set_hook(Box::new(|info| {
        let place = info
            .location()
            .map(|location| {
                let file = Path::new(location.file())
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!("{file}:{}", location.line())
            })
            .unwrap_or_default();
        eprintln!("mock_server: internal error at {place}");
    }));
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("mock_server: cannot start: {:?}", error.kind());
            return ExitCode::FAILURE;
        }
    };
    let result = runtime.block_on(async {
        let kb = knowledge_base()
            .await
            .map_err(|error| std::io::Error::other(error.to_string()))?;
        McpServer::new(kb).serve_stdio().await
    });
    let code = match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("mock_server: {error}");
            1
        }
    };
    // The blocking reader of stdin must not delay the end of the process.
    std::process::exit(code)
}
