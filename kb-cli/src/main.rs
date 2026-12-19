//! `kb-cli`: the program. Wires the knowledge base and runs the library.
//!
//! Phase 1 (ADR 0226, ADR 0228): the knowledge base is built from the mocks of `kb-core`
//! (feature `mock`, never in a shipped build), after the model of `app/src/mock.rs`.
//! The data lives in memory only. The mock ingestor sees the seven test documents in
//! `C:\Ablage` and, for `ingest`, the files of the folders given; only file names of the
//! test documents can be parsed. Before `search`, `ask` and `status` the test documents
//! are ingested, because a run starts with an empty knowledge base. In Phase 2 the
//! factory comes from the shared wiring crate.
//!
//! Ctrl+C cancels the run (exit code 130); a second Ctrl+C ends the process at once with
//! 130.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

use kb_cli::{BuildRequest, Built, CommandKind, Console, Environment, Factory};
use kb_core::mock::{
    MockAnswerer, MockChunker, MockEmbedder, MockFiles, MockGenerator, MockIndex, MockIngestor,
    MockParser, MockReranker, MockStore, MockTokenCounter,
};
use kb_core::{
    CancellationToken, Embedder, Index, KnowledgeBase, PipelineConfig, Result, Store, SyncMode,
    TokenCounter, async_trait,
};

/// Reply of the mock answer model; markers without a matching source are removed by the
/// answerer.
const REPLY: &str = "Jedes Gerät wird mindestens einmal jährlich geprüft [1]. Nach einem \
    Mangel folgt die erneute Prüfung innerhalb von vier Wochen [2].";

/// Builds a knowledge base from the mocks of `kb-core`.
struct MockFactory;

/// Adds the files below `folder` (all levels) to the mock file system, so that the mock
/// ingestor lists them. Unreadable entries are left out.
fn add_real_files(files: &MockFiles, folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => add_real_files(files, &path),
            Ok(kind) if kind.is_file() => {
                let _ = files.add_file(&path);
            }
            _ => {}
        }
    }
}

#[async_trait]
impl Factory for MockFactory {
    async fn build(&self, request: BuildRequest, cancel: CancellationToken) -> Result<Built> {
        let pipeline = PipelineConfig::default();
        let files = Arc::new(MockFiles::fixtures());
        for folder in &request.folders {
            add_real_files(&files, folder);
        }
        let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
        let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
        let index: Arc<dyn Index> =
            Arc::new(MockIndex::new(embedder.space(), pipeline.vector_weight));
        let store: Arc<dyn Store> = Arc::new(MockStore::new());
        let ingestor = Arc::new(MockIngestor::new(
            Arc::new(MockParser::new()),
            Arc::new(MockChunker::new(tokens, pipeline.chunk_max_tokens as usize)),
            Arc::clone(&embedder),
            Arc::clone(&index),
            Arc::clone(&store),
            files,
        ));
        let answerer = Arc::new(MockAnswerer::new(
            embedder,
            index,
            Some(Arc::new(MockReranker)),
            Arc::new(MockGenerator::new(REPLY)),
            pipeline,
        ));
        let knowledge_base = KnowledgeBase::new(ingestor, answerer, store);
        if request.command != CommandKind::Ingest {
            // Like `seeded_backend` in `app/src/mock.rs`: the test documents.
            knowledge_base
                .add_folder(Path::new(MockFiles::FIXTURE_FOLDER))
                .await?;
            knowledge_base
                .sync(Arc::new(|_| {}), Arc::new(|_| {}), SyncMode::Normal, cancel)
                .await?;
        }
        Ok(Built {
            knowledge_base,
            in_memory: true,
        })
    }
}

fn main() -> ExitCode {
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("error: io: cannot start the runtime: {error}");
            return ExitCode::from(kb_cli::exit_code::FAILURE);
        }
    };
    let cancel = CancellationToken::new();
    {
        let cancel = cancel.clone();
        runtime.spawn(async move {
            if tokio::signal::ctrl_c().await.is_err() {
                return;
            }
            cancel.cancel();
            if tokio::signal::ctrl_c().await.is_ok() {
                // Second Ctrl+C: end at once, without further output.
                std::process::exit(i32::from(kb_cli::exit_code::CANCELLED));
            }
        });
    }
    let environment = Environment {
        console: Console {
            stdout: Box::new(std::io::stdout()),
            stderr: Box::new(std::io::stderr()),
            stderr_is_terminal: std::io::stderr().is_terminal(),
        },
        current_dir: std::env::current_dir().unwrap_or_default(),
        cancel,
    };
    let code = runtime.block_on(kb_cli::run(std::env::args_os(), environment, &MockFactory));
    // Do not wait for the Ctrl+C listener.
    runtime.shutdown_background();
    ExitCode::from(code)
}
