//! Start and ingestion over the real wiring: a missing parse worker (O10), reading in
//! again after the index was rebuilt (F-O5), the length of the data folder (O40) and the
//! language of the start dialog (F-O5, F-O5-mac).

mod common;

use std::path::{Path, PathBuf};

use kb_core::{
    AnswerLevel, ColorScheme, ErrorKind, FileStatus, ModelManifest, SearchRequest, SyncMode,
    UiLanguage,
};
use ragoxide_app::api::{FolderPurpose, OperationId, SettingsChange};
use ragoxide_app::paths::max_data_dir_chars;
use ragoxide_app::start_error::StartFailure;
use ragoxide_app::wiring::{Components, StartNotice, Wired, wire};

use common::{config, no_events, test_models_in};

/// Wires over `data` with `worker` as parse worker, provides the models and registers
/// `folder`.
async fn wired_with_folder(
    data: &Path,
    manifest: &str,
    package: &Path,
    worker: PathBuf,
    folder: &Path,
) -> Wired {
    let mut config = config(data, manifest, None);
    config.programs.parse_worker = worker;
    let wired = wire(config, Components::default(), no_events())
        .await
        .unwrap();
    let backend = &wired.backend;
    backend.allow_picked(FolderPurpose::OfflinePackage, package);
    backend
        .provide_models(
            OperationId("p".into()),
            AnswerLevel::Fast,
            Some(package.to_path_buf()),
        )
        .await
        .unwrap();
    backend.allow_picked(FolderPurpose::Watch, folder);
    backend.add_folder(folder).await.unwrap();
    wired
}

/// The status of `file` after one synchronisation.
async fn synced(wired: &Wired, op: &str, file: &Path) -> FileStatus {
    let results = wired
        .backend
        .sync(OperationId(op.into()), SyncMode::Normal)
        .await
        .unwrap();
    let file = kb_core::canonical_path(file).unwrap();
    match results.into_iter().find(|r| r.path == file) {
        Some(result) => result.status,
        // Already handled by the restarted folder watcher: the record tells.
        None => {
            let record = wired
                .backend
                .list_documents()
                .await
                .unwrap()
                .into_iter()
                .find(|r| r.path == file)
                .expect("a record of the file");
            match record.status {
                kb_core::DocumentStatus::Indexed { chunks } => FileStatus::Indexed {
                    document_id: record.id,
                    chunks,
                },
                kb_core::DocumentStatus::Failed { kind, message } => {
                    FileStatus::Failed { kind, message }
                }
                kb_core::DocumentStatus::Queued => FileStatus::Queued,
            }
        }
    }
}

fn document_folder(root: &Path) -> (PathBuf, PathBuf) {
    let folder = root.join("Dokumente");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("pruefung.md");
    std::fs::write(
        &file,
        "# Prüfintervall\n\nOrtsveränderliche Geräte prüft eine Elektrofachkraft jedes Jahr.\n",
    )
    .unwrap();
    (folder, file)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missing_parse_worker_fails_the_file_with_parse() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let (folder, file) = document_folder(root.path());
    let wired = wired_with_folder(
        &root.path().join("data"),
        &models.manifest,
        &models.package,
        root.path().join("no-worker-here"),
        &folder,
    )
    .await;
    // The folder watcher may have handled the file first; then it is not in the results
    // of this run, and the record tells.
    let status = synced(&wired, "s", &file).await;
    let FileStatus::Failed { kind, message } = status else {
        panic!("the file must fail: {status:?}");
    };
    assert_eq!(kind, ErrorKind::Parse, "{message}");
    assert!(message.contains("parse worker"), "{message}");
    wired.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_rebuilding_the_index_every_document_is_read_in_again() {
    let Some(worker) =
        common::parse_worker("after_rebuilding_the_index_every_document_is_read_in_again")
    else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let other = test_models_in(&root.path().join("other"), 512);
    let (folder, file) = document_folder(root.path());
    let data = root.path().join("data");
    let query = SearchRequest::new("Elektrofachkraft", 5);

    let first = wired_with_folder(
        &data,
        &models.manifest,
        &models.package,
        worker.clone(),
        &folder,
    )
    .await;
    let status = synced(&first, "s1", &file).await;
    assert!(
        matches!(
            status,
            FileStatus::Indexed { .. } | FileStatus::Unchanged { .. }
        ),
        "{status:?}"
    );
    assert!(!first.backend.search(&query).await.unwrap().is_empty());
    first.shutdown().await;

    // Another embedding space: the index is renamed and built again.
    let mut config = config(&data, &other.manifest, None);
    config.programs.parse_worker = worker;
    let second = wire(config, Components::default(), no_events())
        .await
        .unwrap();
    assert!(matches!(
        second.notices.as_slice(),
        [StartNotice::IndexRebuilt { .. }]
    ));
    let status = synced(&second, "s2", &file).await;
    assert!(
        matches!(status, FileStatus::Indexed { .. }),
        "the document must be read in again, not left unchanged: {status:?}"
    );
    assert!(
        !second.backend.search(&query).await.unwrap().is_empty(),
        "the document is in the new index"
    );
    second.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_data_folder_over_the_path_limit_ends_the_start_with_its_own_message() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let max = max_data_dir_chars(&ModelManifest::from_toml_str(&models.manifest).unwrap());
    let base = std::path::absolute(root.path()).unwrap();
    let base_chars = ragoxide_app::paths::path_chars(&base);
    // A data folder of exactly `max` characters works, one more does not.
    let folder_of = |length: usize| base.join("d".repeat(length - base_chars - 1));

    let too_long = folder_of(max + 1);
    let error = match wire(
        config(&too_long, &models.manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    {
        Ok(_) => panic!("the start must fail"),
        Err(error) => error,
    };
    assert_eq!(
        error.failure,
        StartFailure::DataFolderTooLong {
            length: max + 1,
            max
        }
    );
    assert_ne!(error.exit_code(), 0);
    let (_, message) = error.dialog(UiLanguage::German);
    assert!(message.contains(&max.to_string()), "{message}");
    assert!(!too_long.exists(), "nothing is created");

    // On Windows the index (LanceDB) does not open below a data folder of this length:
    // its own file paths pass the limit of Win32 paths first (open: Windows, ADR 0300).
    // On macOS the limit of the model hub is the only one.
    if cfg!(windows) {
        return;
    }
    let fits = folder_of(max);
    let wired = wire(
        config(&fits, &models.manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    .expect("a data folder of the largest length starts");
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
        .expect("the model hub accepts every model file below it");
    wired.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_start_dialog_speaks_the_language_of_the_settings() {
    let root = tempfile::tempdir().unwrap();
    let models = test_models_in(root.path(), 768);
    let data = root.path().join("data");
    let wired = wire(
        config(&data, &models.manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    .unwrap();
    wired
        .backend
        .update_settings(SettingsChange {
            ui_language: UiLanguage::English,
            color_scheme: ColorScheme::System,
        })
        .await
        .unwrap();
    wired.shutdown().await;
    std::fs::write(data.join("index").join(kb_index::META_FILE), b"{ damaged").unwrap();
    let error = match wire(
        config(&data, &models.manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    {
        Ok(_) => panic!("the start must fail"),
        Err(error) => error,
    };
    assert_eq!(error.failure, StartFailure::IndexUnreadable);
    assert_eq!(error.language, Some(UiLanguage::English));
    assert_eq!(error.dialog_language(), UiLanguage::English);
    let (title, _) = error.dialog(error.dialog_language());
    assert_eq!(title, "RagOxide cannot start");

    // Before the store is open there are no settings: the language of the system.
    let blocker = root.path().join("a file");
    std::fs::write(&blocker, b"x").unwrap();
    let error = match wire(
        config(&blocker.join("data"), &models.manifest, None),
        Components::default(),
        no_events(),
    )
    .await
    {
        Ok(_) => panic!("the start must fail"),
        Err(error) => error,
    };
    assert_eq!(error.language, None);
    assert_eq!(
        error.dialog_language(),
        ragoxide_app::start_error::system_language()
    );
}
