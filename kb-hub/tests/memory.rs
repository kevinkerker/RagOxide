//! The memory does not grow with the file (D42). Its own test binary, so no other test
//! runs in the same process while it measures.

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use kb_core::{AnswerLevel, CancellationToken, HardwareTier, ModelHub};
use support::*;

const SUPPORTED: HardwareTier = HardwareTier::Supported;

/// Private bytes of the process (on Windows the commit charge, `PagefileUsage`).
fn private_bytes() -> u64 {
    memory_stats::memory_stats().unwrap().virtual_mem as u64
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn downloading_copying_and_hashing_2_gb_add_at_most_100_mb() {
    let server = Server::start();
    let mut models = standard_models();
    let big = Content::generated(2 << 30, 101);
    find(&mut models, "fast-test").file_mut("fast.gguf").content = big.clone();
    serve_models(&server, &models);
    let manifest = manifest(&models);
    let package = temp();
    write_models(package.path(), &models);

    // Warm up: runtime, client, server, buffers.
    let warm = temp();
    let mut small = models.clone();
    find(&mut small, "fast-test").file_mut("fast.gguf").content = Content::generated(8 << 20, 102);
    let small_server = Server::start();
    serve_models(&small_server, &small);
    support::hub(manifest_of(&small), warm.path(), &small_server)
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            Arc::new(|_| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();

    let baseline = private_bytes();
    let peak = Arc::new(AtomicU64::new(baseline));
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (peak, stop) = (Arc::clone(&peak), Arc::clone(&stop));
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                peak.fetch_max(private_bytes(), Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };

    // Download.
    let downloaded = temp();
    support::hub(manifest.clone(), downloaded.path(), &server)
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            None,
            Arc::new(|_| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let after_download = peak.load(Ordering::SeqCst);
    // Copy.
    let copied = temp();
    support::hub(manifest.clone(), copied.path(), &server)
        .provide(
            SUPPORTED,
            AnswerLevel::Fast,
            Some(package.path().to_owned()),
            Arc::new(|_| {}),
            CancellationToken::new(),
        )
        .await
        .unwrap();
    let after_copy = peak.load(Ordering::SeqCst);
    // Hash (a new instance without cache).
    std::fs::remove_file(copied.path().join("partial files").join("checksums.json")).unwrap();
    let hasher = support::hub(manifest.clone(), copied.path(), &server);
    assert!(
        hasher
            .missing(SUPPORTED, AnswerLevel::Fast)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(hasher.checksum_bytes_read() >= 2 << 30);

    stop.store(true, Ordering::SeqCst);
    sampler.join().unwrap();
    let peak = peak.load(Ordering::SeqCst);
    let mb = |b: u64| b.saturating_sub(baseline) as f64 / 1e6;
    eprintln!(
        "baseline {:.1} MB; growth: download {:.1} MB, copy {:.1} MB, all three {:.1} MB",
        baseline as f64 / 1e6,
        mb(after_download),
        mb(after_copy),
        mb(peak)
    );
    assert!(
        peak.saturating_sub(baseline) <= 100_000_000,
        "{:.1} MB",
        mb(peak)
    );
}

fn manifest_of(models: &[ModelDef]) -> kb_core::ModelManifest {
    manifest(models)
}
