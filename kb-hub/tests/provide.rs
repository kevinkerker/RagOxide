//! Providing models: order, result, events, files found, `missing` (D10 to D18, D29,
//! D30, D37).

mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use kb_core::mock::Gate;
use kb_core::{
    AnswerLevel, CancellationToken, Error, HardwareTier, ModelFileStatus, ModelHub, ModelRole,
    canonical_path,
};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;
const BELOW: HardwareTier = HardwareTier::BelowMinimum;

fn quiet() -> kb_core::ModelProgressCallback {
    Arc::new(|_| {})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn provide_returns_every_model_in_order_with_verified_files_and_a_clean_work_folder() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let manifest = manifest(&models);
    let dir = temp();
    let hub = support::hub(manifest.clone(), dir.path(), &server);
    let recorder = Recorder::default();

    let resolved = hub
        .provide(
            SUPPORTED,
            AnswerLevel::Balanced,
            None,
            recorder.callback(),
            CancellationToken::new(),
        )
        .await
        .unwrap();

    let expected = manifest
        .models_for(SUPPORTED, AnswerLevel::Balanced)
        .unwrap();
    assert_eq!(
        resolved.iter().map(|r| &r.entry).collect::<Vec<_>>(),
        expected.iter().collect::<Vec<_>>(),
        "same models, same order, in the form of on_tier"
    );
    let canonical = canonical_path(dir.path()).unwrap();
    for model in &resolved {
        assert_eq!(model.dir, canonical.join(&model.entry.id));
        for file in &model.entry.files {
            let path = file
                .path
                .split('/')
                .fold(model.dir.clone(), |p, s| p.join(s));
            assert_eq!(
                sha256_of_file(&path),
                file.sha256.clone().unwrap(),
                "{}",
                path.display()
            );
        }
    }
    // Nothing of these files is left in the work folder.
    let work = dir.path().join("partial files");
    let leftovers: Vec<_> = snapshot(&work)
        .into_iter()
        .filter(|(p, ..)| p.file_name().unwrap() != "checksums.json" && p.is_file())
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
    assert!(
        hub.missing(SUPPORTED, AnswerLevel::Balanced)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn events_come_file_by_file_verifying_then_transfer_then_one_ready() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let manifest = manifest(&models);
    let dir = temp();
    let hub = support::hub(manifest.clone(), dir.path(), &server);
    let recorder = Recorder::default();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Thorough,
        None,
        recorder.callback(),
        CancellationToken::new(),
    )
    .await
    .unwrap();

    let events = recorder.events();
    let order: Vec<(String, String, ModelRole)> = manifest
        .models_for(SUPPORTED, AnswerLevel::Thorough)
        .unwrap()
        .iter()
        .flat_map(|m| {
            m.files
                .iter()
                .map(move |f| (m.id.clone(), f.path.clone(), m.role))
        })
        .collect();
    let mut position = 0;
    for (id, path, role) in &order {
        let mine: Vec<_> = events[position..]
            .iter()
            .take_while(|e| &e.model_id == id && &e.file == path)
            .collect();
        assert!(mine.len() >= 3, "{id}/{path}: {mine:?}");
        assert!(mine.iter().all(|e| e.role == *role));
        assert_eq!(mine[0].status, ModelFileStatus::Verifying);
        assert!(matches!(
            mine[1].status,
            ModelFileStatus::Downloading { done_bytes: 0, .. }
        ));
        assert_eq!(mine.last().unwrap().status, ModelFileStatus::Ready);
        assert_eq!(
            mine.iter()
                .filter(|e| e.status == ModelFileStatus::Ready)
                .count(),
            1
        );
        position += mine.len();
    }
    assert_eq!(
        position,
        events.len(),
        "no event of another file in between"
    );

    // The role order of PROVIDE_ORDER: ingestion first, the answer models last.
    let roles: Vec<ModelRole> = order.iter().map(|(_, _, r)| *r).collect();
    let mut sorted = roles.clone();
    sorted.sort_by_key(|r| ModelRole::PROVIDE_ORDER.iter().position(|o| o == r));
    assert_eq!(roles, sorted);
    // The fast answer model comes before that of the level.
    let fast = order.iter().position(|(id, ..)| id == "fast-test").unwrap();
    let thorough = order
        .iter()
        .position(|(id, ..)| id == "thorough-test")
        .unwrap();
    assert!(fast < thorough);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ingestion_can_start_while_the_server_holds_the_reranker() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let gate = Gate::new();
    let reranker = models.iter().find(|m| m.id == "rerank-test").unwrap();
    server.file_with(
        &url_path("rerank-test", "model.onnx"),
        reranker.file("model.onnx").content.clone(),
        vec![Plan {
            pause_at: Some((1000, gate.clone())),
            ..Plan::default()
        }],
    );
    let dir = temp();
    let hub = Arc::new(hub_with(
        manifest(&models),
        dir.path(),
        server.network(),
        patient(),
        None,
    ));
    let recorder = Recorder::default();
    let call = {
        let hub = Arc::clone(&hub);
        let callback = recorder.callback();
        tokio::spawn(async move {
            hub.provide(
                SUPPORTED,
                AnswerLevel::Fast,
                None,
                callback,
                CancellationToken::new(),
            )
            .await
        })
    };
    assert!(
        wait_for(Duration::from_secs(20), || recorder
            .of("rerank-test", "model.onnx")
            .iter()
            .any(|s| matches!(s, ModelFileStatus::Downloading { .. })))
        .await
    );
    for model in models.iter().filter(|m| m.role.is_needed_for_ingestion()) {
        for file in &model.files {
            assert!(
                recorder.is_ready(&model.id, &file.path),
                "{}/{}",
                model.id,
                file.path
            );
        }
    }
    let missing = hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    assert!(!missing.is_empty());
    assert!(
        missing
            .iter()
            .all(|m| matches!(m.role, ModelRole::Reranker | ModelRole::Generator)),
        "{missing:?}"
    );
    gate.open();
    call.await.unwrap().unwrap();
    assert!(
        hub.missing(SUPPORTED, AnswerLevel::Fast)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn below_the_minimum_neither_reranker_nor_drafter_and_only_the_fast_level() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);

    let missing = hub.missing(BELOW, AnswerLevel::Fast).await.unwrap();
    assert!(missing.iter().all(|m| m.role != ModelRole::Reranker));
    assert!(missing.iter().all(|m| m.file != "mtp-fast.gguf"));

    let recorder = Recorder::default();
    let resolved = hub
        .provide(
            BELOW,
            AnswerLevel::Fast,
            None,
            recorder.callback(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    assert!(resolved.iter().all(|m| m.entry.role != ModelRole::Reranker));
    let fast = resolved.iter().find(|m| m.entry.id == "fast-test").unwrap();
    assert_eq!(fast.entry.mtp_draft, None);
    assert_eq!(fast.entry.files.len(), 1);
    assert!(
        recorder
            .events()
            .iter()
            .all(|e| e.model_id != "rerank-test" && e.file != "mtp-fast.gguf")
    );
    assert_eq!(server.count(&url_path("rerank-test", "model.onnx")), 0);
    assert_eq!(server.count(&url_path("fast-test", "mtp-fast.gguf")), 0);
    assert!(!target(dir.path(), "fast-test", "mtp-fast.gguf").exists());

    for level in [AnswerLevel::Balanced, AnswerLevel::Thorough] {
        assert!(matches!(
            hub.provide(BELOW, level, None, quiet(), CancellationToken::new())
                .await,
            Err(Error::InvalidInput(_))
        ));
        assert!(matches!(
            hub.missing(BELOW, level).await,
            Err(Error::InvalidInput(_))
        ));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn both_tiers_work_whatever_the_hardware() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    // The machine is what it is; both tiers are served.
    for tier in [SUPPORTED, BELOW] {
        hub.provide(
            tier,
            AnswerLevel::Fast,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert!(
            hub.missing(tier, AnswerLevel::Fast)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_matching_file_is_used_as_it_is_without_any_request() {
    let server = Server::start();
    let models = standard_models();
    // Nothing is served: every request would be a 404.
    let dir = temp();
    write_models(dir.path(), &models);
    let before = snapshot(dir.path());
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let recorder = Recorder::default();
    hub.provide(
        SUPPORTED,
        AnswerLevel::Thorough,
        None,
        recorder.callback(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(server.all_requests().is_empty());
    assert!(recorder.events().iter().all(|e| matches!(
        e.status,
        ModelFileStatus::Verifying | ModelFileStatus::Ready
    )));
    let after: Vec<_> = snapshot(dir.path())
        .into_iter()
        .filter(|(p, ..)| !p.starts_with(dir.path().join("partial files")))
        .collect();
    assert_eq!(before, after, "content and modification times unchanged");

    // Also with no server at all.
    drop(server);
    let hub = hub_with(
        manifest(&models),
        dir.path(),
        resolving_to(closed_port()),
        quick(),
        None,
    );
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        None,
        quiet(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_file_is_deleted_and_fetched_again() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let dir = temp();
    write_models(dir.path(), &models);
    let damaged = target(dir.path(), "embed-test", "tokenizer.json");
    std::fs::write(&damaged, b"damaged").unwrap();
    let hub = support::hub(manifest(&models), dir.path(), &server);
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
    let file = models[4].file("tokenizer.json");
    assert_eq!(sha256_of_file(&damaged), file.content.sha256());
    assert_eq!(server.count(&url_path("embed-test", "tokenizer.json")), 1);
    assert!(matches!(
        first_transfer(&recorder.of("embed-test", "tokenizer.json")),
        Some(ModelFileStatus::Downloading { done_bytes: 0, .. })
    ));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_damaged_file_without_a_source_ends_with_model_and_nothing_under_its_name() {
    let server = Server::start();
    let mut models = standard_models();
    find(&mut models, "embed-test")
        .file_mut("tokenizer.json")
        .source = false;
    serve_models(&server, &models);
    let dir = temp();
    write_models(dir.path(), &models);
    let damaged = target(dir.path(), "embed-test", "tokenizer.json");
    std::fs::write(&damaged, b"damaged").unwrap();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let result = hub
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await;
    match result {
        Err(Error::Model(message)) => {
            assert!(message.contains("embed-test/tokenizer.json"), "{message}")
        }
        other => panic!("{other:?}"),
    }
    assert!(!damaged.exists());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_file_without_checksum_is_model_even_if_present_and_missing_names_it() {
    let server = Server::start();
    let mut models = standard_models();
    find(&mut models, "table-test").file_mut("table.onnx").sha = Sha::Missing;
    serve_models(&server, &models);
    let dir = temp();
    write_models(dir.path(), &models);
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let recorder = Recorder::default();
    match hub
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            recorder.callback(),
            CancellationToken::new(),
        )
        .await
    {
        Err(Error::Model(message)) => {
            assert!(message.contains("table-test/table.onnx"), "{message}")
        }
        other => panic!("{other:?}"),
    }
    assert!(server.all_requests().is_empty());
    let missing = hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    assert_eq!(missing.len(), 1);
    assert_eq!(
        (missing[0].model_id.as_str(), missing[0].file.as_str()),
        ("table-test", "table.onnx")
    );
    // The file before it is ready and stays so.
    assert!(recorder.is_ready("layout-test", "layout.onnx"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_missing_file_without_a_source_is_model_and_earlier_files_stay_ready() {
    let server = Server::start();
    let mut models = standard_models();
    find(&mut models, "embed-test")
        .file_mut("tokenizer.json")
        .source = false;
    serve_models(&server, &models);
    let dir = temp();
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let recorder = Recorder::default();
    match hub
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            recorder.callback(),
            CancellationToken::new(),
        )
        .await
    {
        Err(Error::Model(message)) => {
            assert!(message.contains("embed-test/tokenizer.json"), "{message}")
        }
        other => panic!("{other:?}"),
    }
    for (id, path) in [
        ("layout-test", "layout.onnx"),
        ("embed-test", "onnx/model.onnx"),
    ] {
        assert!(recorder.is_ready(id, path));
        assert!(target(dir.path(), id, path).is_file());
    }
    let missing = hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    assert!(missing.iter().all(|m| m.model_id != "layout-test"));
}

/// D16 with the real `models.toml`: as long as the base equipment holds a file without
/// checksum or complete source (the parser models until the release `models-1`),
/// `provide` ends at the first one with `Model`, without any request.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_real_manifest_ends_at_its_first_open_file_without_a_request() {
    let manifest = real_manifest();
    let base = manifest.models_for(SUPPORTED, AnswerLevel::Fast).unwrap();
    let open: Vec<(String, String)> = base
        .iter()
        .flat_map(|m| {
            m.files
                .iter()
                .filter(|f| f.sha256.is_none() || f.url().is_none())
                .map(move |f| (m.id.clone(), f.path.clone()))
        })
        .collect();
    let Some((id, path)) = open.first().cloned() else {
        notice(
            "skipped: the base equipment of models.toml has no file without sha256 or complete source any more (ADR 0162)",
        );
        return;
    };
    let server = Server::start();
    let dir = temp();
    let hub = support::hub(manifest, dir.path(), &server);
    match hub
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await
    {
        Err(Error::Model(message)) => {
            assert!(message.contains(&format!("{id}/{path}")), "{message}")
        }
        other => panic!("{other:?}"),
    }
    assert!(server.all_requests().is_empty());
    assert_eq!(server.connections(), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn missing_lists_absent_damaged_and_unverifiable_files_in_order_and_changes_nothing() {
    let server = Server::start();
    let mut models = standard_models();
    find(&mut models, "ocr-rec-test").file_mut("rec.onnx").sha = Sha::Missing;
    serve_models(&server, &models);
    let dir = temp();
    write_models(dir.path(), &models);
    std::fs::remove_file(target(dir.path(), "table-test", "table.onnx")).unwrap();
    std::fs::write(target(dir.path(), "fast-test", "fast.gguf"), b"damaged").unwrap();
    let before = snapshot(dir.path());
    let hub = support::hub(manifest(&models), dir.path(), &server);
    let missing = hub.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    let names: Vec<_> = missing
        .iter()
        .map(|m| format!("{}/{}", m.model_id, m.file))
        .collect();
    assert_eq!(
        names,
        [
            "table-test/table.onnx",
            "ocr-rec-test/rec.onnx",
            "fast-test/fast.gguf"
        ]
    );
    assert_eq!(missing[2].role, ModelRole::Generator);
    assert!(server.all_requests().is_empty());
    let after: Vec<_> = snapshot(dir.path())
        .into_iter()
        .filter(|(p, ..)| !p.starts_with(dir.path().join("partial files")))
        .collect();
    assert_eq!(before, after, "missing changes nothing but the cache");
    let work: Vec<_> = snapshot(&dir.path().join("partial files"))
        .into_iter()
        .filter(|(p, ..)| p.is_file())
        .map(|(p, ..)| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    assert!(work.iter().all(|n| n == "checksums.json"), "{work:?}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn too_little_free_space_is_storage_full_before_anything_is_written() {
    let server = Server::start();
    let mut models = standard_models();
    // A size no disk has; sizes are only for the space check and progress.
    find(&mut models, "balanced-test")
        .file_mut("balanced.gguf")
        .size = Some(Some(u64::MAX / 4));
    serve_models(&server, &models);
    let dir = temp();
    let models_dir = dir.path().join("models");
    let hub = support::hub(manifest(&models), &models_dir, &server);
    let free = kb_core::ModelHub::storage(&hub).unwrap().free_bytes;
    match hub
        .provide(
            SUPPORTED,
            AnswerLevel::Balanced,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await
    {
        Err(Error::StorageFull(message)) => {
            assert!(message.contains("bytes needed"), "{message}");
            assert!(message.contains("bytes free"), "{message}");
            assert!(free > 0);
        }
        other => panic!("{other:?}"),
    }
    assert!(!models_dir.exists(), "nothing written");
    assert!(server.all_requests().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_path_longer_than_259_characters_is_model_before_anything_is_written() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let dir = temp();
    let base_len = dir.path().as_os_str().len();
    // The longest path is the partial file <dir>\<pad>\partial files\embed-test\onnx\model.onnx.
    let tail = r"\partial files\embed-test\onnx\model.onnx".len();
    let folder = |total: usize| dir.path().join("m".repeat(total - base_len - 1 - tail));

    // 259 characters: fine.
    let fits = folder(259);
    hub(manifest(&models), &fits, &server)
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await
        .unwrap();

    // 260 characters: Model naming the file, nothing written, nothing loaded.
    let server = Server::start();
    serve_models(&server, &models);
    let too_long = folder(260);
    let hub = support::hub(manifest(&models), &too_long, &server);
    match hub
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await
    {
        Err(Error::Model(message)) => {
            assert!(message.contains("259"), "{message}");
            assert!(message.contains("embed-test/onnx/model.onnx"), "{message}");
        }
        other => panic!("{other:?}"),
    }
    assert!(!too_long.exists());
    assert!(server.all_requests().is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_checksum_cache_avoids_hashing_again_and_survives_a_restart() {
    let server = Server::start();
    let mut models = standard_models();
    // Two large files of together over 1 GB.
    find(&mut models, "fast-test").file_mut("fast.gguf").content =
        Content::generated(600 << 20, 21);
    find(&mut models, "embed-test")
        .file_mut("onnx/model.onnx")
        .content = Content::generated(500 << 20, 22);
    let dir = temp();
    write_models(dir.path(), &models);
    let manifest = manifest(&models);

    let first = hub(manifest.clone(), dir.path(), &server);
    assert!(
        first
            .missing(SUPPORTED, AnswerLevel::Fast)
            .await
            .unwrap()
            .is_empty()
    );
    let hashed = first.checksum_bytes_read();
    assert!(hashed >= 1100 << 20, "the first check hashes: {hashed}");

    let started = Instant::now();
    assert!(
        first
            .missing(SUPPORTED, AnswerLevel::Fast)
            .await
            .unwrap()
            .is_empty()
    );
    first
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let took = started.elapsed();
    assert_eq!(
        first.checksum_bytes_read(),
        hashed,
        "no file content read again"
    );
    assert!(took < Duration::from_millis(100), "{took:?}");
    drop(first);

    // A new instance after a restart reads the cache from the work folder.
    let second = hub(manifest.clone(), dir.path(), &server);
    let started = Instant::now();
    assert!(
        second
            .missing(SUPPORTED, AnswerLevel::Fast)
            .await
            .unwrap()
            .is_empty()
    );
    second
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            quiet(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let took = started.elapsed();
    assert_eq!(second.checksum_bytes_read(), 0);
    assert!(took < Duration::from_millis(100), "{took:?}");

    // Changed modification time: hashed again; a changed byte with the same size and
    // time restored would pass, but a new time catches it.
    let path = target(dir.path(), "layout-test", "layout.onnx");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[0] ^= 1;
    std::fs::write(&path, &bytes).unwrap();
    let missing = second.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].file, "layout.onnx");
    assert!(second.checksum_bytes_read() > 0);

    // A damaged cache file: hashed again, no error.
    std::fs::write(
        dir.path().join("partial files").join("checksums.json"),
        b"{ not json",
    )
    .unwrap();
    let third = hub(manifest, dir.path(), &server);
    let missing = third.missing(SUPPORTED, AnswerLevel::Fast).await.unwrap();
    assert_eq!(missing.len(), 1);
    assert!(third.checksum_bytes_read() >= 1100 << 20);
}

/// F-D15 with F-D16-mac: an orphaned partial file that another handle holds (here the
/// test itself, as another process would) stays with its expected checksum; once it is
/// free, the next call removes it. On Windows deleting a held file fails anyway.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_orphaned_partial_file_held_by_another_process_is_not_deleted() {
    let server = Server::start();
    let models = standard_models();
    serve_models(&server, &models);
    let dir = temp();
    let orphan = partial(dir.path(), "gone-test", "gone.bin");
    let mut expected = orphan.clone().into_os_string();
    expected.push(" sha256");
    std::fs::create_dir_all(orphan.parent().unwrap()).unwrap();
    std::fs::write(&orphan, b"half").unwrap();
    std::fs::write(&expected, "0".repeat(64)).unwrap();
    let held = std::fs::File::open(&orphan).unwrap();
    held.try_lock().unwrap();

    let hub = support::hub(manifest(&models), dir.path(), &server);
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        None,
        quiet(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(orphan.is_file(), "held: the partial file stays");
    assert!(std::path::Path::new(&expected).is_file());

    drop(held);
    hub.provide(
        SUPPORTED,
        AnswerLevel::Fast,
        None,
        quiet(),
        CancellationToken::new(),
    )
    .await
    .unwrap();
    assert!(!orphan.exists(), "free: removed");
    assert!(!std::path::Path::new(&expected).exists());
}
