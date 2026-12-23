//! The checksum cache (D18). Its own test binary, so no other test runs in the same
//! process while it measures its 100 ms: next to the other tests of `provide.rs`, which
//! generate, hash and write files of up to 1 GB at the same time, the calls under test
//! took 260 to 720 ms in the CI on Windows.

mod support;

use std::sync::Arc;
use std::time::{Duration, Instant};

use kb_core::{AnswerLevel, CancellationToken, HardwareTier, ModelHub};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;

fn quiet() -> kb_core::ModelProgressCallback {
    Arc::new(|_| {})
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
