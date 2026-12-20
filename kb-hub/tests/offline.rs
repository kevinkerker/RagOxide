//! Offline package: copy, fall back to download, damaged file in the package, resume
//! between copy and download (D19 to D22).

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use kb_core::{AnswerLevel, CancellationToken, Error, HardwareTier, ModelFileStatus, ModelHub};
use kb_hub::LocalModelHub;
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const FAST: AnswerLevel = AnswerLevel::Fast;

fn set_readonly(dir: &Path, readonly: bool) {
    for (path, ..) in snapshot(dir) {
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(readonly);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
}

/// `path` written with `/`, a trailing separator, the `\\?\` prefix or a small drive
/// letter.
fn odd_forms(path: &Path) -> Vec<PathBuf> {
    let text = path.to_string_lossy().into_owned();
    let lower = format!("{}{}", text[..1].to_lowercase(), &text[1..]);
    let mut forms = vec![PathBuf::from(text.replace('\\', "/")), PathBuf::from(lower)];
    // A trailing backslash and the verbatim prefix are Windows spellings; elsewhere
    // they are part of a name or make the path relative.
    if cfg!(windows) {
        forms.push(PathBuf::from(format!("{text}\\")));
        forms.push(PathBuf::from(format!(r"\\?\{text}")));
    }
    forms
}

async fn provide(
    hub: &LocalModelHub,
    source: Option<PathBuf>,
    recorder: &Recorder,
) -> kb_core::Result<Vec<kb_core::ResolvedModel>> {
    hub.provide(
        SUPPORTED,
        FAST,
        source,
        recorder.callback(),
        CancellationToken::new(),
    )
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn files_of_the_package_are_copied_without_any_request_and_the_package_stays_unchanged() {
    let server = Server::start();
    let models = standard_models();
    let package = temp();
    write_models(package.path(), &models);
    set_readonly(package.path(), true);
    let before = snapshot(package.path());

    for (round, form) in odd_forms(package.path()).into_iter().enumerate() {
        let dir = temp();
        let hub = support::hub(manifest(&models), dir.path(), &server);
        let recorder = Recorder::default();
        provide(&hub, Some(form.clone()), &recorder)
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", form.display()));
        assert!(hub.missing(SUPPORTED, FAST).await.unwrap().is_empty());
        for event in recorder.events() {
            assert!(
                !matches!(event.status, ModelFileStatus::Downloading { .. }),
                "{round}: {event:?}"
            );
        }
        let copying = recorder
            .events()
            .iter()
            .filter(|e| matches!(e.status, ModelFileStatus::Copying { done_bytes: 0, .. }))
            .count();
        assert_eq!(copying, 10, "every file of the base equipment is copied");
    }
    assert!(server.all_requests().is_empty());
    assert_eq!(
        snapshot(package.path()),
        before,
        "content, times and attributes unchanged"
    );
    for (path, ..) in &before {
        let relative = path.strip_prefix(package.path()).unwrap();
        let model = relative
            .components()
            .next()
            .unwrap()
            .as_os_str()
            .to_string_lossy()
            .into_owned();
        let file = relative
            .components()
            .skip(1)
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let content = &models
            .iter()
            .find(|m| m.id == model)
            .unwrap()
            .file(&file)
            .content;
        assert_eq!(sha256_of_file(path), content.sha256());
    }
    set_readonly(package.path(), false);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_missing_in_the_package_is_downloaded() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let package = temp();
    write_models(package.path(), &models);
    std::fs::remove_file(target(package.path(), "embed-test", "tokenizer.json")).unwrap();
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let recorder = Recorder::default();
    provide(&hub, Some(package.path().to_owned()), &recorder)
        .await
        .unwrap();
    let tokenizer = recorder.of("embed-test", "tokenizer.json");
    assert!(
        tokenizer
            .iter()
            .any(|s| matches!(s, ModelFileStatus::Downloading { .. }))
    );
    assert!(
        !tokenizer
            .iter()
            .any(|s| matches!(s, ModelFileStatus::Copying { .. }))
    );
    assert_eq!(server.all_requests().len(), 1);
    assert_eq!(server.count(&url_path("embed-test", "tokenizer.json")), 1);
    assert!(hub.missing(SUPPORTED, FAST).await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_file_in_the_package_is_checksum_mismatch_and_never_downloaded() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let package = temp();
    write_models(package.path(), &models);
    let damaged = target(package.path(), "embed-test", "onnx/model.onnx");
    std::fs::write(&damaged, vec![7u8; 4581]).unwrap();
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);

    for _ in 0..2 {
        match provide(&hub, Some(package.path().to_owned()), &Recorder::default()).await {
            Err(Error::ChecksumMismatch(message)) => {
                assert!(message.contains("embed-test/onnx/model.onnx"), "{message}");
                assert!(message.contains("offline package"), "{message}");
                assert!(
                    message.contains(&damaged.display().to_string()),
                    "{message}"
                );
            }
            other => panic!("{other:?}"),
        }
        assert!(!partial(dir.path(), "embed-test", "onnx/model.onnx").exists());
        assert!(!target(dir.path(), "embed-test", "onnx/model.onnx").exists());
        assert!(
            server.all_requests().is_empty(),
            "not downloaded, not even automatically"
        );
    }

    // Without the package the file comes from the network.
    provide(&hub, None, &Recorder::default()).await.unwrap();
    assert_eq!(server.count(&url_path("embed-test", "onnx/model.onnx")), 1);
    assert!(hub.missing(SUPPORTED, FAST).await.unwrap().is_empty());
}

async fn cancel_while_copying(hub: &Arc<LocalModelHub>, package: &Path, dir: &Path) -> u64 {
    let cancel = CancellationToken::new();
    let call = {
        let hub = Arc::clone(hub);
        let cancel = cancel.clone();
        let package = package.to_owned();
        tokio::spawn(async move {
            hub.provide(SUPPORTED, FAST, Some(package), Arc::new(|_| {}), cancel)
                .await
        })
    };
    let part = partial(dir, "fast-test", "fast.gguf");
    let start = std::fs::metadata(&part).map_or(0, |m| m.len());
    assert!(
        wait_for(Duration::from_secs(60), || std::fs::metadata(&part)
            .is_ok_and(|m| m.len() >= start + (20 << 20)))
        .await
    );
    cancel.cancel();
    assert!(matches!(call.await.unwrap(), Err(Error::Cancelled)));
    // The copy task writes its last chunk after the call returned; wait until it rests.
    let mut left = std::fs::metadata(&part).unwrap().len();
    loop {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let now = std::fs::metadata(&part).unwrap().len();
        if now == left {
            break;
        }
        left = now;
    }
    assert!(left > start && left < 400 << 20, "{left}");
    left
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_cancelled_copy_resumes_by_download_or_by_copy_from_its_part() {
    let server = Server::start();
    let mut models = standard_models();
    find(&mut models, "fast-test").file_mut("fast.gguf").content =
        Content::generated(400 << 20, 31);
    serve_models(&server, &models);
    let package = temp();
    write_models(package.path(), &models);
    let manifest = manifest(&models);

    // Resumed by a download from the length of the part.
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest.clone(),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let part = cancel_while_copying(&hub, package.path(), dir.path()).await;
    let recorder = Recorder::default();
    provide(&hub, None, &recorder).await.unwrap();
    let first = first_transfer(&recorder.of("fast-test", "fast.gguf")).unwrap();
    assert!(matches!(first, ModelFileStatus::Downloading { done_bytes, .. } if done_bytes == part));
    let path = url_path("fast-test", "fast.gguf");
    assert_eq!(
        server.requests(&path)[0].range,
        Some(format!("bytes={part}-"))
    );
    assert_eq!(
        sha256_of_file(&target(dir.path(), "fast-test", "fast.gguf")),
        models[6].file("fast.gguf").content.sha256()
    );

    // Resumed by a copy from the length of the part.
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest,
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let part = cancel_while_copying(&hub, package.path(), dir.path()).await;
    let recorder = Recorder::default();
    provide(&hub, Some(package.path().to_owned()), &recorder)
        .await
        .unwrap();
    let first = first_transfer(&recorder.of("fast-test", "fast.gguf")).unwrap();
    assert!(matches!(first, ModelFileStatus::Copying { done_bytes, .. } if done_bytes == part));
    assert_eq!(server.count(&path), 1, "the copy needed no download");
    assert_eq!(
        sha256_of_file(&target(dir.path(), "fast-test", "fast.gguf")),
        models[6].file("fast.gguf").content.sha256()
    );
}

/// A hub whose calls look at the progress of a fetch only after `late` (test tool): by
/// then a small file is fetched completely.
fn late_hub(models: &[ModelDef], dir: &Path, server: &Server, late: Duration) -> LocalModelHub {
    LocalModelHub::with_test_options(
        manifest(models),
        dir.to_owned(),
        kb_hub::TestOptions {
            timings: quick(),
            network: Some(server.network()),
            write_fault: None,
            follow_delay: Some(late),
        },
    )
    .unwrap()
}

/// Writes the first `bytes` of a file as its partial file, with its expected checksum.
fn leave_part(dir: &Path, model: &ModelDef, path: &str, bytes: usize) {
    let file = model.file(path);
    let part = partial(dir, &model.id, path);
    std::fs::create_dir_all(part.parent().unwrap()).unwrap();
    std::fs::write(&part, &file.content.to_vec()[..bytes]).unwrap();
    let mut expected = part.into_os_string();
    expected.push(" sha256");
    std::fs::write(expected, file.content.sha256()).unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_fetch_that_ends_before_its_caller_looks_still_reports_its_transfer() {
    // Every file is fetched completely while the call waits (follow_delay); the call
    // still reports Verifying, Copying or Downloading with the part, and Ready.
    let server = Server::start();
    let mut models = standard_models();
    find(&mut models, "embed-test")
        .file_mut("tokenizer.json")
        .content = Content::generated(300_000, 81);
    serve_models(&server, &models);
    let package = temp();
    write_models(package.path(), &models);
    let late = Duration::from_millis(200);
    let embed = models
        .iter()
        .find(|m| m.id == "embed-test")
        .unwrap()
        .clone();

    for copy in [true, false] {
        // Fresh: every file starts at 0.
        let dir = temp();
        let hub = late_hub(&models, dir.path(), &server, late);
        let source = copy.then(|| package.path().to_owned());
        let recorder = Recorder::default();
        provide(&hub, source.clone(), &recorder).await.unwrap();
        for model in models
            .iter()
            .filter(|m| m.role != kb_core::ModelRole::Generator || m.id == "fast-test")
        {
            for file in &model.files {
                let statuses = recorder.of(&model.id, &file.path);
                let first = first_transfer(&statuses);
                let ok = match first {
                    Some(ModelFileStatus::Copying { done_bytes: 0, .. }) => copy,
                    Some(ModelFileStatus::Downloading { done_bytes: 0, .. }) => !copy,
                    _ => false,
                };
                assert!(ok, "{}/{} ({copy}): {statuses:?}", model.id, file.path);
                assert_eq!(statuses.first(), Some(&ModelFileStatus::Verifying));
                assert_eq!(statuses.last(), Some(&ModelFileStatus::Ready));
            }
        }

        // Resumed (D22, D24): the first event names the part already there.
        let dir = temp();
        leave_part(dir.path(), &embed, "tokenizer.json", 200_000);
        let hub = late_hub(&models, dir.path(), &server, late);
        let recorder = Recorder::default();
        provide(&hub, source, &recorder).await.unwrap();
        let statuses = recorder.of("embed-test", "tokenizer.json");
        let first = first_transfer(&statuses);
        let ok = match first {
            Some(ModelFileStatus::Copying {
                done_bytes: 200_000,
                ..
            }) => copy,
            Some(ModelFileStatus::Downloading {
                done_bytes: 200_000,
                ..
            }) => !copy,
            _ => false,
        };
        assert!(ok, "resumed ({copy}): {statuses:?}");
        assert_eq!(
            sha256_of_file(&target(dir.path(), "embed-test", "tokenizer.json")),
            embed.file("tokenizer.json").content.sha256()
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_part_longer_than_the_package_file_starts_over_and_a_joining_call_starts_at_zero() {
    let server = Server::start();
    let mut models = standard_models();
    let size: usize = 200 << 20;
    let content = Content::generated(size as u64, 82);
    find(&mut models, "layout-test")
        .file_mut("layout.onnx")
        .content = content.clone();
    serve_models(&server, &models);
    let package = temp();
    write_models(package.path(), &models);
    let dir = temp();
    // A partial file longer than the file in the package, with the right expected
    // checksum: the copy starts over.
    let layout = models[0].clone();
    let part = partial(dir.path(), "layout-test", "layout.onnx");
    std::fs::create_dir_all(part.parent().unwrap()).unwrap();
    Content::generated(size as u64 + (1 << 20), 83).write_to(&part);
    let mut expected = part.clone().into_os_string();
    expected.push(" sha256");
    std::fs::write(expected, layout.file("layout.onnx").content.sha256()).unwrap();

    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let start = |recorder: &Recorder| {
        let hub = Arc::clone(&hub);
        let callback = recorder.callback();
        let package = package.path().to_owned();
        tokio::spawn(async move {
            hub.provide(
                SUPPORTED,
                FAST,
                Some(package),
                callback,
                CancellationToken::new(),
            )
            .await
        })
    };
    let first = Recorder::default();
    let a = start(&first);
    // The part was longer than the file; this length is only reached after the start over.
    let watched = part.clone();
    assert!(
        wait_for(Duration::from_secs(60), move || {
            std::fs::metadata(&watched)
                .is_ok_and(|m| m.len() >= 4 << 20 && m.len() < (size as u64) / 2)
        })
        .await,
        "the start over was not seen in time"
    );
    let joined = Recorder::default();
    let b = start(&joined);
    a.await.unwrap().unwrap();
    b.await.unwrap().unwrap();

    let before: Vec<u64> = first
        .of("layout-test", "layout.onnx")
        .iter()
        .filter_map(done_bytes)
        .collect();
    assert_eq!(
        before.first(),
        Some(&(size as u64 + (1 << 20))),
        "{before:?}"
    );
    assert_eq!(
        before.windows(2).filter(|w| w[1] < w[0]).count(),
        1,
        "{before:?}"
    );
    let done: Vec<u64> = joined
        .of("layout-test", "layout.onnx")
        .iter()
        .filter_map(done_bytes)
        .collect();
    assert_eq!(done.first(), Some(&0), "{done:?}");
    assert!(done.windows(2).all(|w| w[1] >= w[0]), "{done:?}");
    assert_eq!(
        sha256_of_file(&target(dir.path(), "layout-test", "layout.onnx")),
        content.sha256()
    );
}
