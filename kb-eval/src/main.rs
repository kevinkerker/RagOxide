//! `kb-eval`: the program. Wires the knowledge base and runs the library.
//!
//! Phase 1 (ADR 0226, ADR 0228): the knowledge base is built from the mocks of `kb-core`
//! (feature `mock`, never in a shipped build), after the model of `app/src/mock.rs`. The
//! files of the corpus folder are registered in `MockFiles` like `seeded_backend`
//! registers its demo folder; the mock parser only knows the seven test documents by
//! file name, so corpus files fail with `parse` (W1). The data lives in memory; per data
//! folder the components are kept for the life of the process while the folder is not
//! emptied, so that variants of a `--plan` share an ingest; as the store does not outlive
//! the process, every build sets `ui_language` of the run. The results say that they
//! were built with mocks. In Phase 2 the factory comes from the shared wiring crate.
//!
//! The build label (ADR 0233, W3) comes from the variable `KB_EVAL_BUILD_LABEL` at
//! compile time.
//!
//! Ctrl+C cancels the run (exit code 130, result marked incomplete); a second Ctrl+C
//! ends the process at once with 130.

use std::collections::HashMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use kb_core::mock::{
    MockAnswerer, MockChunker, MockEmbedder, MockFiles, MockGenerator, MockIndex, MockIngestor,
    MockParser, MockReranker, MockStore, MockTokenCounter,
};
use kb_core::{
    CancellationToken, Embedder, HardwareTier, Index, KnowledgeBase, ModelRole, PipelineConfig,
    Result, Store, TokenCounter, async_trait,
};
use kb_eval::report::{ModelDescription, Wiring};
use kb_eval::{BuildRequest, Built, Console, Environment, Factory};

/// Reply of the mock answer model, as in the app's mock wiring.
const REPLY: &str = "Jedes Gerät wird mindestens einmal jährlich geprüft [1]. Nach einem \
    Mangel folgt die erneute Prüfung innerhalb von vier Wochen [2].";

/// File in the data folder that marks the in-memory components as belonging to it; when
/// the folder is emptied, the components are built again.
const SENTINEL: &str = "mock-store.txt";

struct Components {
    files: Arc<MockFiles>,
    embedder: Arc<dyn Embedder>,
    index: Arc<dyn Index>,
    store: Arc<dyn Store>,
    chunk_max_tokens: u32,
}

#[derive(Default)]
struct MockFactory {
    cache: Mutex<HashMap<PathBuf, Arc<Components>>>,
}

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

impl MockFactory {
    fn components(&self, request: &BuildRequest) -> Arc<Components> {
        let sentinel = request.data_dir.join(SENTINEL);
        let mut cache = self
            .cache
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if sentinel.is_file()
            && let Some(found) = cache.get(&request.data_dir)
            && found.chunk_max_tokens == request.config.chunk_max_tokens
        {
            return Arc::clone(found);
        }
        let files = Arc::new(MockFiles::new());
        add_real_files(&files, &request.corpus_documents);
        let embedder: Arc<dyn Embedder> = Arc::new(MockEmbedder::default());
        let components = Arc::new(Components {
            index: Arc::new(MockIndex::new(
                embedder.space(),
                request.config.vector_weight,
            )),
            embedder,
            store: Arc::new(MockStore::new()),
            files,
            chunk_max_tokens: request.config.chunk_max_tokens,
        });
        let _ = std::fs::write(&sentinel, "in-memory mock store of kb-eval\n");
        cache.insert(request.data_dir.clone(), Arc::clone(&components));
        components
    }
}

#[async_trait]
impl Factory for MockFactory {
    async fn build(&self, request: BuildRequest, cancel: CancellationToken) -> Result<Built> {
        if cancel.is_cancelled() {
            return Err(kb_core::Error::Cancelled);
        }
        let c = self.components(&request);
        // The store lives in memory only: a new process starts with its defaults, so the
        // language of the run is set in every build, not only in a fresh data folder.
        let ui_language = request.ui_language;
        c.store
            .update_settings(Box::new(move |s| {
                s.ui_language = ui_language;
                Ok(())
            }))
            .await?;
        let config: PipelineConfig = request.config.clone();
        let tokens: Arc<dyn TokenCounter> = Arc::new(MockTokenCounter);
        let ingestor = Arc::new(MockIngestor::new(
            Arc::new(MockParser::new()),
            Arc::new(MockChunker::new(tokens, config.chunk_max_tokens as usize)),
            Arc::clone(&c.embedder),
            Arc::clone(&c.index),
            Arc::clone(&c.store),
            Arc::clone(&c.files),
        ));
        let answerer = Arc::new(MockAnswerer::new(
            Arc::clone(&c.embedder),
            Arc::clone(&c.index),
            Some(Arc::new(MockReranker)),
            Arc::new(MockGenerator::new(REPLY)),
            config,
        ));
        let models_file_sha256 = match &request.models {
            Some(path) => {
                let file = std::fs::File::open(path).map_err(|e| {
                    kb_core::Error::Config(format!("cannot read the model file: {e}"))
                })?;
                Some(kb_core::content_hash(std::io::BufReader::new(file))?)
            }
            None => None,
        };
        let model = |role, id: &str| ModelDescription {
            role,
            id: id.to_owned(),
            revision: None,
        };
        Ok(Built {
            knowledge_base: KnowledgeBase::new(ingestor, answerer, Arc::clone(&c.store)),
            wiring: Wiring {
                mock: true,
                models: vec![
                    model(ModelRole::Embedding, "mock-embedder"),
                    model(ModelRole::Reranker, "mock-reranker"),
                    model(ModelRole::Generator, "mock-generator"),
                ],
                models_file_sha256,
                hardware_tier: HardwareTier::Supported,
                reranker: true,
                build_label: option_env!("KB_EVAL_BUILD_LABEL").map(str::to_owned),
            },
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
            return ExitCode::from(kb_eval::exit_code::FAILURE);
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
                std::process::exit(i32::from(kb_eval::exit_code::CANCELLED));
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
    let factory = MockFactory::default();
    let code = runtime.block_on(kb_eval::run(std::env::args_os(), environment, &factory));
    runtime.shutdown_background();
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kb_core::UiLanguage;

    fn request(data_dir: &Path, ui_language: UiLanguage) -> BuildRequest {
        BuildRequest {
            data_dir: data_dir.to_path_buf(),
            config: PipelineConfig::default(),
            models: None,
            corpus_documents: data_dir.join("documents"),
            ui_language,
        }
    }

    async fn language(factory: &MockFactory, data_dir: &Path, wanted: UiLanguage) -> UiLanguage {
        let built = factory
            .build(request(data_dir, wanted), CancellationToken::new())
            .await
            .expect("built");
        built
            .knowledge_base
            .store()
            .settings()
            .await
            .expect("settings")
            .ui_language
    }

    /// A second process over the same data folder starts with a new store in memory; it
    /// still holds the language of the run (V7 of the first review).
    #[tokio::test(flavor = "multi_thread")]
    async fn every_build_sets_the_language_of_the_run() {
        let data = tempfile::tempdir().unwrap();
        // A new factory stands for a new process.
        for wanted in [UiLanguage::English, UiLanguage::German] {
            let got = language(&MockFactory::default(), data.path(), wanted).await;
            assert_eq!(got, wanted);
        }
        // Variants of a plan share the store of one factory.
        let shared = MockFactory::default();
        for wanted in [UiLanguage::English, UiLanguage::German] {
            assert_eq!(language(&shared, data.path(), wanted).await, wanted);
        }
    }
}
