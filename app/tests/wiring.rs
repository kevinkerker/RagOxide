//! The real wiring (F-O2) without a window: an empty data folder (with umlauts and
//! spaces, O40), the small test models of package C, a test manifest and the stand-in for
//! `llama-server` (F-O14). Covers O07, O09, O10, O14 and O47 with real stand-ins.

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use kb_core::{AnswerLevel, CancellationToken, ErrorKind, SearchRequest, SyncMode};
use ragoxide_app::api::{AskArgs, FolderPurpose, OperationId};
use ragoxide_app::start_error::StartFailure;
use ragoxide_app::wiring::{Components, StartNotice, wire};

use common::{config, fake_server, no_events, test_models_in, tree_hashes};

fn search(text: &str) -> SearchRequest {
    SearchRequest::new(text, 5)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_app_starts_without_models_and_loads_them_after_providing() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("Jürgen Müller").join("Daten der App");
    let server = fake_server("the_app_starts_without_models_and_loads_them_after_providing");
    let wired = wire(
        config(&data, &models.manifest, server.clone()),
        Components::default(),
        no_events(),
    )
    .await
    .expect("wiring in an empty data folder");
    let backend = wired.backend.clone();

    // Folders of F-O6.
    for dir in ["work", "logs", "index"] {
        assert!(data.join(dir).is_dir(), "{dir}");
    }
    assert!(data.join("library.sqlite").is_file());

    // Without models: setup shows what is missing, the library works, nothing is built.
    let setup = backend.setup_state().await.unwrap();
    assert!(!setup.models_ready);
    assert!(!setup.missing.is_empty());
    assert!(backend.get_scope().await.unwrap().folders.is_empty());
    assert!(backend.list_documents().await.unwrap().is_empty());
    backend.get_settings().await.unwrap();
    let state = wired.models.state();
    assert!(!state.embedder_loaded && !state.reranker_loaded);
    assert!(!state.counter_built && !state.chunker_built);

    // Searching needs the embedder: `model_missing` before providing (answering, I).
    let error = backend.search(&search("Prüfintervall")).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::ModelMissing, "{}", error.message);
    // Asking in the fast level is refused while its answer model is missing.
    let error = backend
        .ask(
            AskArgs {
                op: OperationId("a0".into()),
                question: "Wie oft wird geprüft?".into(),
                chat: None,
                level: AnswerLevel::Fast,
            },
            |_| {},
        )
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::ModelMissing, "{}", error.message);
    // The real ingestor (H) runs: a synchronisation without folders ends empty.
    assert!(
        backend
            .sync(OperationId("s1".into()), SyncMode::Normal)
            .await
            .unwrap()
            .is_empty()
    );

    // A model call before providing ends with `model_missing`.
    let embedder = wired.models.embedder();
    let error = embedder.embed_query("Frage").await.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ModelMissing, "{error}");
    assert!(!wired.models.state().embedder_loaded);

    // Provide the base equipment from the offline package, without a restart.
    backend.allow_picked(FolderPurpose::OfflinePackage, &models.package);
    let levels = backend
        .offline_package_levels(models.package.clone())
        .await
        .unwrap();
    assert_eq!(levels, vec![AnswerLevel::Fast]);
    backend
        .provide_models(
            OperationId("p1".into()),
            AnswerLevel::Fast,
            Some(models.package.clone()),
        )
        .await
        .expect("provide from the offline package");
    assert!(backend.setup_state().await.unwrap().models_ready);

    let begun = Instant::now();
    let first = embedder.embed_query("Wie oft wird geprüft?").await.unwrap();
    common::report(&format!(
        "erstes Laden des Embedders (Testmodell): {} ms",
        begun.elapsed().as_millis()
    ));
    assert_eq!(first.len(), 768);
    assert!(wired.models.state().embedder_loaded);
    let counter = wired.models.token_counter();
    assert!(counter.count_tokens("eins zwei drei").await.unwrap() > 0);
    if wired.tier == kb_core::HardwareTier::Supported {
        let reranker = wired
            .models
            .reranker()
            .expect("reranker on the supported tier");
        let chunks = vec![kb_core_chunk("Geräte werden jährlich geprüft.")];
        let scores = reranker
            .rerank("Wie oft?", &chunks, CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(scores.len(), 1);
        assert!(wired.models.state().reranker_loaded);
    }

    // Search and answer after providing, without a restart: the library is empty, so
    // there are no hits and the answer says so without calling the answer model.
    assert!(
        backend
            .search(&search("Prüfintervall"))
            .await
            .unwrap()
            .is_empty()
    );
    let answer = backend
        .ask(
            AskArgs {
                op: OperationId("a1".into()),
                question: "Wie oft wird geprüft?".into(),
                chat: None,
                level: AnswerLevel::Fast,
            },
            |_| {},
        )
        .await
        .expect("answer after providing");
    assert!(answer.no_sources);

    // The answer model starts the stand-in with a model path below the data folder.
    if server.is_some() {
        let tokens = wired
            .generator
            .count_tokens(AnswerLevel::Fast, "eins zwei drei")
            .await
            .expect("count tokens through the stand-in");
        assert!(tokens >= 3);
    }

    drop(embedder);
    drop(backend);
    wired.shutdown().await;
    // The store is closed: it opens again in this process.
    drop(
        kb_store::SqliteStore::open(data.join("library.sqlite"))
            .await
            .unwrap(),
    );
}

/// A chunk with `text` (without the fixtures of the mock feature).
fn kb_core_chunk(text: &str) -> kb_core::Chunk {
    serde_json::from_value(serde_json::json!({
        "id": "doc-1#0",
        "text": text,
        "language": "de",
        "provenance": {
            "source": {
                "document_id": "doc-1",
                "path": "/Ablage/a.md",
                "name": "a.md",
                "content_hash": "0"
            },
            "heading_path": ["Prüfung"],
            "anchors": [{ "type": "paragraph", "element": 0 }]
        }
    }))
    .unwrap_or_else(|e| panic!("chunk json: {e}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn models_unload_when_idle_and_load_again() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data");
    let mut config = config(&data, &models.manifest, None);
    config.idle_unload = Duration::from_millis(300);
    let wired = wire(config, Components::default(), no_events())
        .await
        .unwrap();
    wired
        .backend
        .allow_picked(FolderPurpose::OfflinePackage, &models.package);
    wired
        .backend
        .provide_models(
            OperationId("p".into()),
            AnswerLevel::Fast,
            Some(models.package.clone()),
        )
        .await
        .unwrap();
    let embedder = wired.models.embedder();
    let before = embedder.embed_query("Frage").await.unwrap();
    assert!(wired.models.state().embedder_loaded);
    tokio::time::sleep(Duration::from_millis(900)).await;
    let state = wired.models.state();
    assert!(!state.embedder_loaded, "{state:?}");
    assert_eq!(state.embedder_unloads, 1);
    // The counter keeps the tokenizer; it was not built, so it is not counted here.
    let begun = Instant::now();
    let after = embedder.embed_query("Frage").await.unwrap();
    common::report(&format!(
        "erneutes Laden nach dem Entladen (Testmodell): {} ms",
        begun.elapsed().as_millis()
    ));
    assert_eq!(before, after);
    assert_eq!(wired.models.state().embedder_loads, 2);
    wired.shutdown().await;
}

/// SQLite keeps `user_version` at offset 60 of the header, big-endian.
fn set_user_version(database: &Path, version: u32) {
    let mut bytes = std::fs::read(database).unwrap();
    bytes[60..64].copy_from_slice(&version.to_be_bytes());
    std::fs::write(database, bytes).unwrap();
}

async fn wired_once(data: &Path, manifest: &str) {
    let wired = wire(
        config(data, manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    .unwrap();
    wired.shutdown().await;
}

async fn start_fails(data: &Path, manifest: &str) -> StartFailure {
    match wire(
        config(data, manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    {
        Ok(_) => panic!("the start must fail"),
        Err(error) => {
            assert_ne!(error.exit_code(), 0);
            error.failure
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_database_of_a_newer_version_ends_the_start_and_stays_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data");
    wired_once(&data, &models.manifest).await;
    set_user_version(&data.join("library.sqlite"), 999);
    let before = tree_hashes(&data);
    assert_eq!(
        start_fails(&data, &models.manifest).await,
        StartFailure::DatabaseNewer
    );
    assert_eq!(tree_hashes(&data), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_read_only_database_ends_the_start_and_stays_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data");
    wired_once(&data, &models.manifest).await;
    let database = data.join("library.sqlite");
    let set_read_only = |read_only: bool| {
        let mut permissions = std::fs::metadata(&database).unwrap().permissions();
        permissions.set_readonly(read_only);
        std::fs::set_permissions(&database, permissions).unwrap();
    };
    set_read_only(true);
    let before = tree_hashes(&data);
    assert_eq!(
        start_fails(&data, &models.manifest).await,
        StartFailure::DatabaseReadOnly
    );
    assert_eq!(tree_hashes(&data), before);
    #[allow(clippy::permissions_set_readonly_false)]
    set_read_only(false);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_data_folder_that_cannot_be_created_ends_the_start() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let blocker = root.path().join("a file");
    std::fs::write(&blocker, b"not a folder").unwrap();
    assert_eq!(
        start_fails(&blocker.join("data"), &models.manifest).await,
        StartFailure::DataFolder
    );
    assert_eq!(std::fs::read(&blocker).unwrap(), b"not a folder");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unreadable_index_ends_the_start_and_stays_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data");
    wired_once(&data, &models.manifest).await;
    std::fs::write(data.join("index").join(kb_index::META_FILE), b"{ damaged").unwrap();
    let before = tree_hashes(&data);
    assert_eq!(
        start_fails(&data, &models.manifest).await,
        StartFailure::IndexUnreadable
    );
    assert_eq!(tree_hashes(&data), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_index_of_another_embedding_is_renamed_and_built_again() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data");
    wired_once(&data, &models.manifest).await;
    let old_meta = std::fs::read(data.join("index").join(kb_index::META_FILE)).unwrap();
    // Same model, other dimension: another embedding space.
    let other = test_models_in(&root.path().join("other"), 512);
    let wired = wire(
        config(&data, &other.manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    .expect("a mismatching index does not end the start");
    let [StartNotice::IndexRebuilt { old }] = wired.notices.as_slice() else {
        panic!("notice expected: {:?}", wired.notices);
    };
    assert_eq!(
        std::fs::read(old.join(kb_index::META_FILE)).unwrap(),
        old_meta
    );
    assert!(data.join("index").join(kb_index::META_FILE).is_file());
    assert_eq!(wired.models.embedder().space().dimension, 512);
    wired.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_programs_do_not_end_the_start() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data");
    let wired = wire(
        config(&data, &models.manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    .expect("no worker and no llama-server: the app starts");
    wired
        .backend
        .allow_picked(FolderPurpose::OfflinePackage, &models.package);
    wired
        .backend
        .provide_models(
            OperationId("p".into()),
            AnswerLevel::Fast,
            Some(models.package.clone()),
        )
        .await
        .unwrap();
    // The answer model fails with `generator` when it is needed.
    let error = wired
        .generator
        .count_tokens(AnswerLevel::Fast, "eins")
        .await
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Generator, "{error}");
    wired.shutdown().await;
}

/// F-O7-mac, ADR 0303: the answer model gets `llama-server` and, outside Windows, the
/// watchdog of the package; without it the server would outlive a hard kill of the app.
#[test]
fn the_answer_model_runs_under_the_watchdog_of_the_package() {
    use ragoxide_app::paths::{AppPaths, Programs};
    let manifest =
        kb_core::ModelManifest::from_toml_str(ragoxide_app::wiring::MODELS_TOML).unwrap();
    let paths = AppPaths::new("data");
    let contents = Path::new("RagOxide.app").join("Contents");
    let programs = Programs::for_os(&contents.join("MacOS"), "macos");
    let config = ragoxide_app::wiring::generator_config(
        &manifest,
        &paths,
        &programs,
        kb_core::HardwareTier::Supported,
        5120,
        4,
    );
    assert_eq!(config.server, programs.llama_server);
    assert_eq!(
        config.watchdog.as_deref(),
        Some(contents.join("MacOS").join("kb-llm-watchdog").as_path())
    );
    assert_eq!(config.model_dir, paths.models_dir);
    assert_eq!(config.threads, 4);

    // The package of the platform this test runs on.
    let here = Programs::in_folder(Path::new("prog"));
    let config = ragoxide_app::wiring::generator_config(
        &manifest,
        &paths,
        &here,
        kb_core::HardwareTier::Supported,
        5120,
        4,
    );
    assert_eq!(config.watchdog.is_some(), !cfg!(windows));
}

/// Whether a process runs whose command line names `marker` (the stand-in for
/// `llama-server` gets its model path below the data folder).
#[cfg(unix)]
fn process_with(marker: &Path) -> bool {
    let output = std::process::Command::new("ps")
        .args(["-axww", "-o", "command="])
        .output()
        .expect("ps");
    let marker = marker.to_string_lossy();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.contains(marker.as_ref()))
}

#[tokio::test(flavor = "multi_thread")]
async fn the_end_releases_the_answer_model_and_its_server() {
    let Some(server) = fake_server("the_end_releases_the_answer_model_and_its_server") else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data-end");
    let wired = wire(
        config(&data, &models.manifest, Some(server)),
        Components::default(),
        no_events(),
    )
    .await
    .unwrap();
    wired
        .backend
        .allow_picked(FolderPurpose::OfflinePackage, &models.package);
    wired
        .backend
        .provide_models(
            OperationId("p".into()),
            AnswerLevel::Fast,
            Some(models.package.clone()),
        )
        .await
        .unwrap();
    // The answer model runs its server.
    wired
        .generator
        .count_tokens(AnswerLevel::Fast, "eins zwei drei")
        .await
        .expect("count tokens through the stand-in");
    #[cfg(unix)]
    assert!(process_with(&data), "the stand-in runs before the end");

    let generator = std::sync::Arc::downgrade(&wired.generator);
    wired.shutdown().await;
    // Nothing holds the answer model after the end, so it was dropped …
    assert!(
        generator.upgrade().is_none(),
        "the answer model is still held after the end"
    );
    // … and its server ended (F-O9, O16-mac: no `llama-server` after the end).
    #[cfg(unix)]
    {
        let begun = Instant::now();
        while process_with(&data) {
            assert!(
                begun.elapsed() < Duration::from_secs(5),
                "the stand-in still runs 5 s after the end"
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}
