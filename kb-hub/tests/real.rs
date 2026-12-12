//! Tests with real hosts and real files, only on request (F-D11, D44, D51). Without
//! their variable each reports "skipped" with the name of the variable.
//!
//! - `RAGOXIDE_TEST_NETWORK=1`: downloads `tokenizer.json` of `bge-reranker-v2-m3`
//!   (17 MB) from Hugging Face, breaks off after about 5 MB and resumes.
//! - `RAGOXIDE_TEST_APP_MODELS_DIR=<folder>`: checks the files in that folder (layout
//!   `<id>/<path>`) as a pre-filled model folder, through hard links in a folder of its
//!   own; the folder itself is never written.
//! - `RAGOXIDE_TEST_RELEASE_DOWNLOAD=1`: downloads the whole base equipment of the real
//!   `models.toml` into the fixed folder `ragoxide-d51-models` in the temp folder of the
//!   system, emptied before and kept afterwards as a model folder for other packages
//!   (D51, run by the reviewer).

mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use kb_core::{
    AnswerLevel, CancellationToken, HardwareTier, ModelFileStatus, ModelHub, ModelManifest,
    ModelRole,
};
use kb_hub::{LocalModelHub, TestOptions, Timings};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;

fn wanted(variable: &str) -> Option<String> {
    match std::env::var(variable) {
        Ok(value) if !value.is_empty() => Some(value),
        _ => {
            notice(&format!("skipped: {variable} is not set"));
            None
        }
    }
}

/// The test models with the reranker replaced by `tokenizer.json` of the real
/// `bge-reranker-v2-m3` (address, checksum and size from `models.toml`).
fn with_real_tokenizer() -> (Vec<ModelDef>, ModelManifest) {
    let real = real_manifest();
    let bge = real
        .models
        .iter()
        .find(|m| m.role == ModelRole::Reranker && m.preference == 1)
        .unwrap()
        .clone();
    let tokenizer = bge
        .files
        .iter()
        .find(|f| f.path == "tokenizer.json")
        .unwrap()
        .clone();
    let mut models = standard_models();
    models.retain(|m| m.role != ModelRole::Reranker);
    let mut manifest = manifest(&models);
    let mut entry = bge;
    entry.files = vec![tokenizer];
    let position = manifest
        .models
        .iter()
        .position(|m| m.role == ModelRole::Generator)
        .unwrap();
    manifest.models.insert(position, entry);
    manifest.validate().unwrap();
    (models, manifest)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_reranker_tokenizer_comes_from_hugging_face_with_redirect_and_resume() {
    if wanted("RAGOXIDE_TEST_NETWORK").as_deref() != Some("1") {
        return;
    }
    let (models, manifest) = with_real_tokenizer();
    let bge = manifest
        .models
        .iter()
        .find(|m| m.role == ModelRole::Reranker)
        .unwrap()
        .clone();
    let file = &bge.files[0];
    let url = file.url().unwrap();

    // Where Hugging Face sends the request (for the report).
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let response = client.get(&url).send().await.unwrap();
    let location = response
        .headers()
        .get("location")
        .and_then(|l| l.to_str().ok())
        .map(|l| {
            reqwest::Url::parse(l)
                .or_else(|_| reqwest::Url::parse(&url).unwrap().join(l))
                .unwrap()
        });
    notice(&format!(
        "HTTP {} from huggingface.co, redirect to host {:?}",
        response.status().as_u16(),
        location
            .as_ref()
            .and_then(|l| l.host_str().map(str::to_owned))
    ));
    assert!(response.status().is_redirection());

    let dir = temp();
    write_models(dir.path(), &models);
    let hub = Arc::new(LocalModelHub::new(manifest.clone(), dir.path().to_owned()).unwrap());
    let part = partial(dir.path(), &bge.id, "tokenizer.json");
    let cancel = CancellationToken::new();
    let started = Instant::now();
    let call = {
        let hub = Arc::clone(&hub);
        let cancel = cancel.clone();
        tokio::spawn(async move {
            hub.provide(SUPPORTED, AnswerLevel::Fast, None, Arc::new(|_| {}), cancel)
                .await
        })
    };
    let watched = part.clone();
    assert!(
        wait_for(Duration::from_secs(120), move || std::fs::metadata(
            &watched
        )
        .is_ok_and(|m| m.len() >= 5_000_000))
        .await
    );
    cancel.cancel();
    assert!(call.await.unwrap().is_err());
    let kept = std::fs::metadata(&part).unwrap().len();
    assert!(
        kept >= 5_000_000 && kept < file.size_bytes.unwrap(),
        "{kept}"
    );

    let recorder = Recorder::default();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        None,
        recorder.callback(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    let took = started.elapsed();
    let first = first_transfer(&recorder.of(&bge.id, "tokenizer.json")).unwrap();
    assert!(
        matches!(first, ModelFileStatus::Downloading { done_bytes, .. } if done_bytes == kept),
        "{first:?}"
    );
    // Hugging Face served the range (206): done_bytes never fell back to 0.
    let done: Vec<u64> = recorder
        .of(&bge.id, "tokenizer.json")
        .iter()
        .filter_map(done_bytes)
        .collect();
    assert!(done.iter().all(|d| *d >= kept), "{done:?}");
    assert!(done.windows(2).all(|w| w[1] >= w[0]), "{done:?}");
    let target = target(dir.path(), &bge.id, "tokenizer.json");
    assert_eq!(sha256_of_file(&target), file.sha256.clone().unwrap());
    let size = file.size_bytes.unwrap();
    notice(&format!(
        "downloaded {size} bytes in {took:?} with a resume at {kept} bytes: {:.1} MB/s",
        size as f64 / 1e6 / took.as_secs_f64()
    ));
}

/// Hard links (or copies on another drive) of `shared` into `own`, file by file, for the
/// files of `manifest`.
fn link_models(shared: &Path, own: &Path, manifest: &ModelManifest) -> Vec<(String, String)> {
    let mut linked = Vec::new();
    for model in &manifest.models {
        for file in &model.files {
            let from = target(shared, &model.id, &file.path);
            if !from.is_file() {
                continue;
            }
            let to = target(own, &model.id, &file.path);
            std::fs::create_dir_all(to.parent().unwrap()).unwrap();
            if std::fs::hard_link(&from, &to).is_err() {
                std::fs::copy(&from, &to).unwrap();
            }
            linked.push((model.id.clone(), file.path.clone()));
        }
    }
    linked
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_shared_model_folder_works_as_a_pre_filled_folder() {
    let Some(shared) = wanted("RAGOXIDE_TEST_APP_MODELS_DIR") else {
        return;
    };
    let shared = PathBuf::from(shared);
    let before = snapshot(&shared);
    let manifest = real_manifest();
    let own = temp();
    let linked = link_models(&shared, own.path(), &manifest);
    assert!(!linked.is_empty(), "no model file in {}", shared.display());

    // No network: every host resolves to a closed port, and the lookups are counted.
    let refused = closed_port();
    let (network, lookups) = counting(move |_| Some(vec![refused]));
    let hub = LocalModelHub::with_test_options(
        manifest.clone(),
        own.path().to_owned(),
        TestOptions {
            timings: Timings::STANDARD,
            network: Some(network),
            write_fault: None,
            follow_delay: None,
        },
    )
    .unwrap();
    for level in manifest.levels(SUPPORTED) {
        let started = Instant::now();
        let missing = hub.missing(SUPPORTED, level).await.unwrap();
        let first = started.elapsed();
        let started = Instant::now();
        let again = hub.missing(SUPPORTED, level).await.unwrap();
        let second = started.elapsed();
        assert_eq!(missing, again);
        notice(&format!(
            "missing(Supported, {level:?}): {first:?} first, {second:?} with the cache"
        ));
        for entry in manifest.models_for(SUPPORTED, level).unwrap() {
            for file in &entry.files {
                let present = linked.contains(&(entry.id.clone(), file.path.clone()));
                let listed = missing
                    .iter()
                    .any(|m| m.model_id == entry.id && m.file == file.path);
                let expected = !present || file.sha256.is_none();
                assert_eq!(listed, expected, "{}/{}", entry.id, file.path);
            }
        }
    }
    assert_eq!(lookups.load(Ordering::SeqCst), 0, "nothing downloaded");
    notice(&format!(
        "read for checksums: {} bytes",
        hub.checksum_bytes_read()
    ));
    drop(hub);
    drop(own);
    assert_eq!(snapshot(&shared), before, "the shared folder is unchanged");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_base_equipment_comes_from_the_release_and_hugging_face() {
    if wanted("RAGOXIDE_TEST_RELEASE_DOWNLOAD").as_deref() != Some("1") {
        return;
    }
    let manifest = real_manifest();
    // A fixed folder of its own, emptied first and kept afterwards (model folder for C40).
    let dir = std::env::temp_dir().join("ragoxide-d51-models");
    if dir.exists() {
        std::fs::remove_dir_all(&dir).unwrap();
    }
    notice(&format!("model folder: {}", dir.display()));
    let hub = Arc::new(LocalModelHub::new(manifest.clone(), dir.clone()).unwrap());
    let started = Instant::now();

    // A cancel in the middle of a file, then the rest with a resume.
    let cancel = CancellationToken::new();
    let recorder = Recorder::default();
    let call = {
        let hub = Arc::clone(&hub);
        let cancel = cancel.clone();
        let callback = recorder.callback();
        tokio::spawn(async move {
            hub.provide(SUPPORTED, AnswerLevel::Fast, None, callback, cancel)
                .await
        })
    };
    let probe = recorder.clone();
    assert!(
        wait_for(Duration::from_secs(1800), move || probe
            .events()
            .iter()
            .any(|e| matches!(
                e.status,
                ModelFileStatus::Downloading { done_bytes, .. } if done_bytes > 20_000_000
            )))
        .await
    );
    cancel.cancel();
    let _ = call.await.unwrap();
    let resumed = Recorder::default();
    let models = hub
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            resumed.callback(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let took = started.elapsed();
    assert!(
        resumed.events().iter().any(|e| matches!(
            e.status,
            ModelFileStatus::Downloading { done_bytes, .. } if done_bytes > 20_000_000
        )),
        "one file resumed"
    );
    let mut bytes = 0;
    for model in &models {
        for file in &model.entry.files {
            let path = target(&dir, &model.entry.id, &file.path);
            assert_eq!(
                sha256_of_file(&path),
                file.sha256.clone().unwrap(),
                "{}",
                path.display()
            );
            bytes += std::fs::metadata(&path).unwrap().len();
        }
    }
    assert!(
        hub.missing(SUPPORTED, AnswerLevel::Fast)
            .await
            .unwrap()
            .is_empty()
    );
    let again = Recorder::default();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        None,
        again.callback(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(again.events().iter().all(|e| matches!(
        e.status,
        ModelFileStatus::Verifying | ModelFileStatus::Ready
    )));
    notice(&format!(
        "{bytes} bytes in {took:?}: {:.1} MB/s; the models stay in {}",
        bytes as f64 / 1e6 / took.as_secs_f64(),
        dir.display()
    ));
}
